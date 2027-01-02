package com.amalgam.shatteredrealms;

import android.app.NativeActivity;
import android.content.Context;
import android.graphics.Color;
import android.hardware.input.InputManager;
import android.os.Bundle;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.util.SparseArray;
import android.view.Gravity;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.FrameLayout;

/**
 * Native activity with a small JNI pad bridge (s12).
 *
 * Registers for InputManager device add/remove events and forwards joystick
 * key and motion events to Rust (see voxygen/android/glue/src/lib.rs and
 * voxygen/src/android_pad.rs). The Rust side maps them into the shared pad
 * layer and drains the queue once a frame on the app thread.
 *
 * Also does the short pad rumble: the pad vibrator when the pad has one, else
 * the phone vibrator. No runtime permission is asked; VIBRATE is a normal
 * permission granted at install.
 *
 * s13: phone keyboard bridge. A hidden focusable EditText receives the system
 * keyboard typing and sends the full text to Rust; the window uses
 * SOFT_INPUT_ADJUST_NOTHING so the game view never resizes or shifts when the
 * keyboard opens or closes. Used for the character name field, the chat box
 * and the phone bag/recipes search box.
 */
public class AmalgamActivity extends NativeActivity {
    private static native void nativePadDeviceAdded(String name, boolean hasVibrator);
    private static native void nativePadDeviceRemoved();
    private static native void nativePadKey(int keycode, boolean pressed);
    private static native void nativePadAxis(int axis, float value);
    private static native void nativeKeyboardText(String text);
    private static native void nativeKeyboardDone(String text);
    private static native void nativeKeyboardCancel();

    private EditText keyboardEdit;
    private volatile boolean keyboardOpen;
    private volatile boolean keyboardUpdating;
    private int keyboardKind;

    private InputManager inputManager;
    // Connected gamepads/joysticks by device id. The native layer is told when
    // the first pad arrives and when the last one leaves.
    private final SparseArray<InputDevice> pads = new SparseArray<>();
    // Vibrator of the connected pad (or null), safe to read from the game
    // thread in padRumble.
    private volatile Vibrator activePadVibrator;

    private final InputManager.InputDeviceListener deviceListener =
        new InputManager.InputDeviceListener() {
            @Override
            public void onInputDeviceAdded(int deviceId) {
                InputDevice device = lookupDevice(deviceId);
                if (isPad(device)) {
                    addPad(deviceId, device);
                }
            }

            @Override
            public void onInputDeviceRemoved(int deviceId) {
                removePad(deviceId);
            }

            @Override
            public void onInputDeviceChanged(int deviceId) {
                InputDevice device = lookupDevice(deviceId);
                if (isPad(device)) {
                    addPad(deviceId, device);
                } else {
                    removePad(deviceId);
                }
            }
        };

    private InputManager getInputManager() {
        if (inputManager == null) {
            inputManager = (InputManager) getSystemService(Context.INPUT_SERVICE);
        }
        return inputManager;
    }

    private InputDevice lookupDevice(int deviceId) {
        if (getInputManager() == null) {
            return null;
        }
        return InputDevice.getDevice(deviceId);
    }

    private static boolean isPad(InputDevice device) {
        if (device == null) {
            return false;
        }
        return isPadSource(device.getSources());
    }

    private static boolean isPadSource(int source) {
        return (source & (InputDevice.SOURCE_GAMEPAD | InputDevice.SOURCE_JOYSTICK)) != 0;
    }

    private static boolean hasVibrator(InputDevice device) {
        if (device == null) {
            return false;
        }
        Vibrator vibrator = device.getVibrator();
        return vibrator != null && vibrator.hasVibrator();
    }

    private void refreshActivePadVibrator() {
        InputDevice pad = pads.size() > 0 ? pads.valueAt(0) : null;
        Vibrator vibrator = pad == null ? null : pad.getVibrator();
        activePadVibrator =
            (vibrator != null && vibrator.hasVibrator()) ? vibrator : null;
    }

    private void addPad(int deviceId, InputDevice device) {
        boolean wasEmpty = pads.size() == 0;
        pads.put(deviceId, device);
        refreshActivePadVibrator();
        if (wasEmpty) {
            nativePadDeviceAdded(
                device.getName() == null ? "Gamepad" : device.getName(),
                hasVibrator(device));
        }
    }

    private void removePad(int deviceId) {
        if (pads.get(deviceId) == null) {
            return;
        }
        pads.remove(deviceId);
        refreshActivePadVibrator();
        if (pads.size() == 0) {
            nativePadDeviceRemoved();
        }
    }

    private void setupKeyboardBridge() {
        // Keep the game view the same size while the keyboard is open or closed.
        getWindow().setSoftInputMode(
            WindowManager.LayoutParams.SOFT_INPUT_ADJUST_NOTHING
                | WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_HIDDEN);
        keyboardEdit = new EditText(this);
        keyboardEdit.setSingleLine(true);
        keyboardEdit.setBackgroundColor(Color.TRANSPARENT);
        keyboardEdit.setTextColor(Color.TRANSPARENT);
        keyboardEdit.setAlpha(0.01f);
        keyboardEdit.setInputType(
            InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        keyboardEdit.setImeOptions(EditorInfo.IME_ACTION_DONE);
        keyboardEdit.setVisibility(View.VISIBLE);
        keyboardEdit.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence s, int start, int count, int after) {}

            @Override
            public void onTextChanged(CharSequence s, int start, int before, int count) {}

            @Override
            public void afterTextChanged(Editable s) {
                if (keyboardOpen && !keyboardUpdating) {
                    nativeKeyboardText(s.toString());
                }
            }
        });
        keyboardEdit.setOnEditorActionListener((v, actionId, event) -> {
            if (!keyboardOpen) {
                return false;
            }
            if (actionId == EditorInfo.IME_ACTION_DONE
                || actionId == EditorInfo.IME_ACTION_SEND
                || actionId == EditorInfo.IME_ACTION_GO
                || actionId == EditorInfo.IME_ACTION_UNSPECIFIED
                || (event != null && event.getKeyCode() == KeyEvent.KEYCODE_ENTER
                    && event.getAction() == KeyEvent.ACTION_DOWN)) {
                finishKeyboard(true);
                return true;
            }
            return false;
        });
        FrameLayout.LayoutParams params = new FrameLayout.LayoutParams(1, 1);
        params.gravity = Gravity.BOTTOM | Gravity.START;
        addContentView(keyboardEdit, params);
    }

    /** Show the system keyboard with the current field text (called from Rust). */
    public void showKeyboard(final String text, final int kind) {
        runOnUiThread(() -> {
            if (keyboardEdit == null) {
                return;
            }
            keyboardKind = kind;
            keyboardUpdating = true;
            keyboardEdit.setText(text == null ? "" : text);
            keyboardEdit.setSelection(keyboardEdit.getText().length());
            keyboardUpdating = false;
            int imeAction = kind == 1 ? EditorInfo.IME_ACTION_SEND : EditorInfo.IME_ACTION_DONE;
            int inputType = InputType.TYPE_CLASS_TEXT
                | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS;
            if (kind == 0) {
                inputType |= InputType.TYPE_TEXT_FLAG_CAP_WORDS;
            } else {
                inputType |= InputType.TYPE_TEXT_FLAG_CAP_SENTENCES;
            }
            keyboardEdit.setInputType(inputType);
            keyboardEdit.setImeOptions(imeAction);
            keyboardOpen = true;
            keyboardEdit.setVisibility(View.VISIBLE);
            keyboardEdit.requestFocus();
            InputMethodManager imm =
                (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
            if (imm != null) {
                imm.showSoftInput(keyboardEdit, InputMethodManager.SHOW_IMPLICIT);
            }
        });
    }

    /** Hide the system keyboard without sending edits (called from Rust). */
    public void hideKeyboard() {
        runOnUiThread(() -> {
            if (keyboardEdit == null || !keyboardOpen) {
                return;
            }
            keyboardOpen = false;
            InputMethodManager imm =
                (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
            if (imm != null) {
                imm.hideSoftInputFromWindow(keyboardEdit.getWindowToken(), 0);
            }
            keyboardEdit.clearFocus();
            keyboardUpdating = true;
            keyboardEdit.setText("");
            keyboardUpdating = false;
        });
    }

    private void finishKeyboard(boolean done) {
        if (!keyboardOpen || keyboardEdit == null) {
            return;
        }
        final String text = keyboardEdit.getText().toString();
        keyboardOpen = false;
        InputMethodManager imm =
            (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
        if (imm != null) {
            imm.hideSoftInputFromWindow(keyboardEdit.getWindowToken(), 0);
        }
        keyboardEdit.clearFocus();
        if (done) {
            nativeKeyboardDone(text);
        } else {
            nativeKeyboardCancel();
        }
        keyboardUpdating = true;
        keyboardEdit.setText("");
        keyboardUpdating = false;
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        setupKeyboardBridge();
        InputManager manager = getInputManager();
        if (manager != null) {
            manager.registerInputDeviceListener(deviceListener, null);
            int[] ids = manager.getInputDeviceIds();
            if (ids != null) {
                for (int id : ids) {
                    InputDevice device = lookupDevice(id);
                    if (isPad(device)) {
                        addPad(id, device);
                    }
                }
            }
        }
    }

    @Override
    protected void onDestroy() {
        InputManager manager = getInputManager();
        if (manager != null) {
            manager.unregisterInputDeviceListener(deviceListener);
        }
        pads.clear();
        activePadVibrator = null;
        nativePadDeviceRemoved();
        super.onDestroy();
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        if (keyboardOpen && event.getKeyCode() == KeyEvent.KEYCODE_BACK) {
            if (event.getAction() == KeyEvent.ACTION_DOWN) {
                finishKeyboard(false);
            }
            return true;
        }
        if (isPadSource(event.getSource())) {
            int action = event.getAction();
            if (action == KeyEvent.ACTION_DOWN) {
                if (event.getRepeatCount() == 0) {
                    nativePadKey(event.getKeyCode(), true);
                }
                return true;
            } else if (action == KeyEvent.ACTION_UP) {
                nativePadKey(event.getKeyCode(), false);
                return true;
            }
        }
        return super.dispatchKeyEvent(event);
    }

    private static final int[] PAD_AXES = new int[] {
        MotionEvent.AXIS_X,
        MotionEvent.AXIS_Y,
        MotionEvent.AXIS_Z,
        MotionEvent.AXIS_RZ,
        MotionEvent.AXIS_RX,
        MotionEvent.AXIS_RY,
        MotionEvent.AXIS_HAT_X,
        MotionEvent.AXIS_HAT_Y,
        MotionEvent.AXIS_LTRIGGER,
        MotionEvent.AXIS_RTRIGGER,
        MotionEvent.AXIS_GAS,
        MotionEvent.AXIS_BRAKE,
    };

    @Override
    public boolean dispatchGenericMotionEvent(MotionEvent event) {
        int source = event.getSource();
        if (isPadSource(source) && event.getActionMasked() == MotionEvent.ACTION_MOVE) {
            InputDevice device = event.getDevice();
            for (int axis : PAD_AXES) {
                if (device == null || device.getMotionRange(axis, source) != null) {
                    nativePadAxis(axis, event.getAxisValue(axis));
                }
            }
            return true;
        }
        return super.dispatchGenericMotionEvent(event);
    }

    /**
     * Short rumble: pad vibrator when the connected pad has one, else the
     * phone vibrator. Returns true when a pulse started.
     */
    public boolean padRumble(long milliseconds, int amplitude) {
        long ms = Math.max(10L, Math.min(milliseconds, 400L));
        int amp = Math.max(1, Math.min(amplitude, 255));
        Vibrator target = activePadVibrator;
        if (target != null && !target.hasVibrator()) {
            target = null;
        }
        if (target == null) {
            Vibrator phone = (Vibrator) getSystemService(Context.VIBRATOR_SERVICE);
            if (phone != null && phone.hasVibrator()) {
                target = phone;
            }
        }
        if (target == null) {
            return false;
        }
        try {
            target.vibrate(VibrationEffect.createOneShot(ms, amp));
            return true;
        } catch (Throwable error) {
            return false;
        }
    }
}
