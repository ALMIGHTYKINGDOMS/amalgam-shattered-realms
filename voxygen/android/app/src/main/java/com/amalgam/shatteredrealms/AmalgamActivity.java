package com.amalgam.shatteredrealms;

import android.app.NativeActivity;
import android.content.Context;
import android.hardware.input.InputManager;
import android.os.Bundle;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.util.SparseArray;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.MotionEvent;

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
 */
public class AmalgamActivity extends NativeActivity {
    private static native void nativePadDeviceAdded(String name, boolean hasVibrator);
    private static native void nativePadDeviceRemoved();
    private static native void nativePadKey(int keycode, boolean pressed);
    private static native void nativePadAxis(int axis, float value);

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

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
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
