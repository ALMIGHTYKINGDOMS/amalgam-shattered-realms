//! Android gamepad bridge (s12).
//!
//! The Activity's InputManager listener sends raw joystick key and motion
//! events (plus device add/remove) over JNI into a small queue. On the app
//! thread, once per frame, the window drains the queue. This module maps the
//! raw Android codes to the same `PadInput` events the desktop gilrs path
//! produces, so the Controller tab, remaps, dead zones, curves, keybind
//! editor and touch hide all work unchanged on the phone.
//!
//! All mapping and edge logic is pure and tested on the desktop. The JNI entry
//! points are in the Android glue crate; vibration calls into the Activity.

use crate::pad::PadInput;
use gilrs::{Axis as GilAxis, Button as GilButton};
use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

// android.view.KeyEvent codes used by phone clip-on pads.
pub const KEYCODE_BACK: i32 = 4;
pub const KEYCODE_DPAD_UP: i32 = 19;
pub const KEYCODE_DPAD_DOWN: i32 = 20;
pub const KEYCODE_DPAD_LEFT: i32 = 21;
pub const KEYCODE_DPAD_RIGHT: i32 = 22;
pub const KEYCODE_BUTTON_A: i32 = 96;
pub const KEYCODE_BUTTON_B: i32 = 97;
pub const KEYCODE_BUTTON_X: i32 = 99;
pub const KEYCODE_BUTTON_Y: i32 = 100;
pub const KEYCODE_BUTTON_L1: i32 = 102;
pub const KEYCODE_BUTTON_R1: i32 = 103;
pub const KEYCODE_BUTTON_L2: i32 = 104;
pub const KEYCODE_BUTTON_R2: i32 = 105;
pub const KEYCODE_BUTTON_THUMBL: i32 = 106;
pub const KEYCODE_BUTTON_THUMBR: i32 = 107;
pub const KEYCODE_BUTTON_START: i32 = 108;
pub const KEYCODE_BUTTON_SELECT: i32 = 109;
pub const KEYCODE_BUTTON_MODE: i32 = 110;

// android.view.MotionEvent axis codes.
pub const AXIS_X: i32 = 0;
pub const AXIS_Y: i32 = 1;
pub const AXIS_Z: i32 = 11;
pub const AXIS_RX: i32 = 12;
pub const AXIS_RY: i32 = 13;
pub const AXIS_RZ: i32 = 14;
pub const AXIS_HAT_X: i32 = 15;
pub const AXIS_HAT_Y: i32 = 16;
pub const AXIS_LTRIGGER: i32 = 17;
pub const AXIS_RTRIGGER: i32 = 18;
pub const AXIS_GAS: i32 = 22;
pub const AXIS_BRAKE: i32 = 23;

/// Android key code to pad button.
pub fn map_android_keycode(keycode: i32) -> Option<GilButton> {
    Some(match keycode {
        KEYCODE_BUTTON_A => GilButton::South,
        KEYCODE_BUTTON_B => GilButton::East,
        KEYCODE_BUTTON_X => GilButton::West,
        KEYCODE_BUTTON_Y => GilButton::North,
        KEYCODE_BUTTON_L1 => GilButton::LeftTrigger,
        KEYCODE_BUTTON_R1 => GilButton::RightTrigger,
        KEYCODE_BUTTON_L2 => GilButton::LeftTrigger2,
        KEYCODE_BUTTON_R2 => GilButton::RightTrigger2,
        KEYCODE_BUTTON_THUMBL => GilButton::LeftThumb,
        KEYCODE_BUTTON_THUMBR => GilButton::RightThumb,
        KEYCODE_BUTTON_START => GilButton::Start,
        KEYCODE_BUTTON_SELECT | KEYCODE_BACK => GilButton::Select,
        KEYCODE_BUTTON_MODE => GilButton::Mode,
        KEYCODE_DPAD_UP => GilButton::DPadUp,
        KEYCODE_DPAD_DOWN => GilButton::DPadDown,
        KEYCODE_DPAD_LEFT => GilButton::DPadLeft,
        KEYCODE_DPAD_RIGHT => GilButton::DPadRight,
        _ => return None,
    })
}

/// Meaning of an Android joystick axis on a pad.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AndroidAxis {
    LeftStickX,
    LeftStickY,
    RightStickX,
    RightStickY,
    /// Right stick reported on RX/RY instead of Z/RZ (used only when the pad
    /// sends no Z/RZ).
    AltRightStickX,
    AltRightStickY,
    HatX,
    HatY,
    LeftTrigger,
    RightTrigger,
}

/// Android axis code to its pad axis. Y axes keep the Android sign here
/// (down positive); `AndroidPadMapper` flips them to up-positive pad values.
pub fn map_android_axis(axis: i32) -> Option<AndroidAxis> {
    Some(match axis {
        AXIS_X => AndroidAxis::LeftStickX,
        AXIS_Y => AndroidAxis::LeftStickY,
        AXIS_Z => AndroidAxis::RightStickX,
        AXIS_RZ => AndroidAxis::RightStickY,
        AXIS_RX => AndroidAxis::AltRightStickX,
        AXIS_RY => AndroidAxis::AltRightStickY,
        AXIS_HAT_X => AndroidAxis::HatX,
        AXIS_HAT_Y => AndroidAxis::HatY,
        AXIS_LTRIGGER | AXIS_BRAKE => AndroidAxis::LeftTrigger,
        AXIS_RTRIGGER | AXIS_GAS => AndroidAxis::RightTrigger,
        _ => return None,
    })
}

/// Raw event from the Android Activity (or a test).
#[derive(Clone, Debug, PartialEq)]
pub enum RawPadEvent {
    DeviceAdded { name: String, has_vibrator: bool },
    DeviceRemoved,
    Key { keycode: i32, pressed: bool },
    Axis { axis: i32, value: f32 },
}

/// Pad connection state reported to the window.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PadConnection {
    pub connected: bool,
    pub name: String,
    pub has_vibrator: bool,
}

/// Everything that happened in one frame: optional connection change plus the
/// pad inputs to feed into the shared pad layer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AndroidPadFrame {
    pub connection: Option<PadConnection>,
    pub inputs: Vec<PadInput>,
}

const DPAD_UP: usize = 0;
const DPAD_DOWN: usize = 1;
const DPAD_LEFT: usize = 2;
const DPAD_RIGHT: usize = 3;
const DPAD_BUTTONS: [GilButton; 4] = [
    GilButton::DPadUp,
    GilButton::DPadDown,
    GilButton::DPadLeft,
    GilButton::DPadRight,
];

fn trigger_button(idx: usize) -> GilButton {
    if idx == 0 {
        GilButton::LeftTrigger2
    } else {
        GilButton::RightTrigger2
    }
}

/// Maps raw Android pad events to pad inputs, with edge tracking for the dpad
/// hat, trigger thresholds and disconnect releases.
#[derive(Clone, Debug)]
pub struct AndroidPadMapper {
    connected: bool,
    name: String,
    has_vibrator: bool,
    held_bits: u32,
    dpad_keys: [bool; 4],
    dpad_hat: [bool; 4],
    trigger_key: [bool; 2],
    trigger_axis: [bool; 2],
    trigger_axis_value: [f32; 2],
    seen_right_z: bool,
}

impl Default for AndroidPadMapper {
    fn default() -> Self {
        Self {
            connected: false,
            name: String::new(),
            has_vibrator: false,
            held_bits: 0,
            dpad_keys: [false; 4],
            dpad_hat: [false; 4],
            trigger_key: [false; 2],
            trigger_axis: [false; 2],
            trigger_axis_value: [0.0; 2],
            seen_right_z: false,
        }
    }
}

impl AndroidPadMapper {
    pub fn new() -> Self { Self::default() }

    pub fn connected(&self) -> bool { self.connected }
    pub fn name(&self) -> &str { &self.name }
    pub fn has_vibrator(&self) -> bool { self.has_vibrator }

    fn reset_state(&mut self) {
        self.held_bits = 0;
        self.dpad_keys = [false; 4];
        self.dpad_hat = [false; 4];
        self.trigger_key = [false; 2];
        self.trigger_axis = [false; 2];
        self.trigger_axis_value = [0.0; 2];
        self.seen_right_z = false;
    }

    fn emit_button(&mut self, button: GilButton, pressed: bool, out: &mut Vec<PadInput>) {
        let bit = crate::pad::gil_button_bit(button);
        if bit != 0 {
            let down = self.held_bits & bit != 0;
            if down == pressed {
                return;
            }
            if pressed {
                self.held_bits |= bit;
            } else {
                self.held_bits &= !bit;
            }
        } else if !pressed {
            return;
        }
        out.push(PadInput::Button {
            button,
            code: 0,
            pressed,
        });
    }

    fn sync_dpad(&mut self, dir: usize, out: &mut Vec<PadInput>) {
        let pressed = self.dpad_keys[dir] || self.dpad_hat[dir];
        self.emit_button(DPAD_BUTTONS[dir], pressed, out);
    }

    fn update_trigger(&mut self, idx: usize, out: &mut Vec<PadInput>) {
        let pressed = self.trigger_key[idx] || self.trigger_axis[idx];
        self.emit_button(trigger_button(idx), pressed, out);
    }

    fn release_all(&mut self, out: &mut Vec<PadInput>) {
        let bits = self.held_bits;
        for name in crate::phone_pages::PAD_BUTTON_OPTIONS {
            let Some(bit) = crate::pad::pad_button_bit(name) else {
                continue;
            };
            if bits & bit == 0 {
                continue;
            }
            if let Some(button) = crate::pad::gil_button_from_name(name) {
                out.push(PadInput::Button {
                    button,
                    code: 0,
                    pressed: false,
                });
            }
        }
        // Stop movement and look so a held stick does not keep moving after
        // the pad is gone.
        for axis in [
            GilAxis::LeftStickX,
            GilAxis::LeftStickY,
            GilAxis::RightStickX,
            GilAxis::RightStickY,
        ] {
            out.push(PadInput::AxisChanged {
                axis,
                value: 0.0,
                code: 0,
            });
        }
        self.reset_state();
    }

    /// Feed one raw event; returns the pad inputs it caused.
    pub fn handle(&mut self, event: RawPadEvent) -> Vec<PadInput> {
        let mut out = Vec::new();
        match event {
            RawPadEvent::DeviceAdded {
                name,
                has_vibrator,
            } => {
                if !self.connected {
                    self.reset_state();
                    self.connected = true;
                    self.name = name;
                    self.has_vibrator = has_vibrator;
                } else {
                    self.name = name;
                    self.has_vibrator = has_vibrator;
                }
            }
            RawPadEvent::DeviceRemoved => {
                if self.connected {
                    self.release_all(&mut out);
                    self.connected = false;
                    self.name.clear();
                    self.has_vibrator = false;
                }
            }
            RawPadEvent::Key { keycode, pressed } => {
                if !self.connected {
                    return out;
                }
                let Some(button) = map_android_keycode(keycode) else {
                    return out;
                };
                match button {
                    GilButton::DPadUp | GilButton::DPadDown | GilButton::DPadLeft
                    | GilButton::DPadRight => {
                        let dir = match button {
                            GilButton::DPadUp => DPAD_UP,
                            GilButton::DPadDown => DPAD_DOWN,
                            GilButton::DPadLeft => DPAD_LEFT,
                            _ => DPAD_RIGHT,
                        };
                        self.dpad_keys[dir] = pressed;
                        self.sync_dpad(dir, &mut out);
                    }
                    GilButton::LeftTrigger2 | GilButton::RightTrigger2 => {
                        let idx = usize::from(button == GilButton::RightTrigger2);
                        self.trigger_key[idx] = pressed;
                        self.update_trigger(idx, &mut out);
                    }
                    other => self.emit_button(other, pressed, &mut out),
                }
            }
            RawPadEvent::Axis { axis, value } => {
                if !self.connected {
                    return out;
                }
                let value = if value.is_finite() {
                    value.clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                let Some(axis) = map_android_axis(axis) else {
                    return out;
                };
                match axis {
                    AndroidAxis::LeftStickX => out.push(PadInput::AxisChanged {
                        axis: GilAxis::LeftStickX,
                        value,
                        code: 0,
                    }),
                    AndroidAxis::LeftStickY => out.push(PadInput::AxisChanged {
                        axis: GilAxis::LeftStickY,
                        // Android Y is down-positive; pad Y is up-positive.
                        value: -value,
                        code: 0,
                    }),
                    AndroidAxis::RightStickX => {
                        self.seen_right_z = true;
                        out.push(PadInput::AxisChanged {
                            axis: GilAxis::RightStickX,
                            value,
                            code: 0,
                        });
                    }
                    AndroidAxis::RightStickY => {
                        self.seen_right_z = true;
                        out.push(PadInput::AxisChanged {
                            axis: GilAxis::RightStickY,
                            value: -value,
                            code: 0,
                        });
                    }
                    AndroidAxis::AltRightStickX => {
                        if !self.seen_right_z {
                            out.push(PadInput::AxisChanged {
                                axis: GilAxis::RightStickX,
                                value,
                                code: 0,
                            });
                        }
                    }
                    AndroidAxis::AltRightStickY => {
                        if !self.seen_right_z {
                            out.push(PadInput::AxisChanged {
                                axis: GilAxis::RightStickY,
                                value: -value,
                                code: 0,
                            });
                        }
                    }
                    AndroidAxis::HatX => {
                        self.dpad_hat[DPAD_LEFT] = value < -0.5;
                        self.dpad_hat[DPAD_RIGHT] = value > 0.5;
                        self.sync_dpad(DPAD_LEFT, &mut out);
                        self.sync_dpad(DPAD_RIGHT, &mut out);
                    }
                    AndroidAxis::HatY => {
                        // Android hat Y: -1 is up, +1 is down.
                        self.dpad_hat[DPAD_UP] = value < -0.5;
                        self.dpad_hat[DPAD_DOWN] = value > 0.5;
                        self.sync_dpad(DPAD_UP, &mut out);
                        self.sync_dpad(DPAD_DOWN, &mut out);
                    }
                    AndroidAxis::LeftTrigger | AndroidAxis::RightTrigger => {
                        let idx = usize::from(axis == AndroidAxis::RightTrigger);
                        let button = trigger_button(idx);
                        let v = value.clamp(0.0, 1.0);
                        if (v - self.trigger_axis_value[idx]).abs() > 0.001 || v == 0.0 && self.trigger_axis_value[idx] != 0.0 {
                            self.trigger_axis_value[idx] = v;
                            out.push(PadInput::ButtonChanged {
                                button,
                                value: v,
                                code: 0,
                            });
                        }
                        let pressed = v > 0.5;
                        if pressed != self.trigger_axis[idx] {
                            self.trigger_axis[idx] = pressed;
                            self.update_trigger(idx, &mut out);
                        }
                    }
                }
            }
        }
        out
    }
}

/// The global Android pad state: raw events pushed from JNI, drained once per
/// frame by the window on the app thread.
pub struct AndroidPadState {
    mapper: AndroidPadMapper,
    raw: VecDeque<RawPadEvent>,
    last_connection: PadConnection,
}

impl Default for AndroidPadState {
    fn default() -> Self { Self::new() }
}

impl AndroidPadState {
    pub fn new() -> Self {
        Self {
            mapper: AndroidPadMapper::new(),
            raw: VecDeque::new(),
            last_connection: PadConnection::default(),
        }
    }

    pub fn push(&mut self, event: RawPadEvent) { self.raw.push_back(event); }

    pub fn mapper(&self) -> &AndroidPadMapper { &self.mapper }

    /// Process queued raw events and return this frame's connection change
    /// (if any) and pad inputs.
    pub fn drain_frame(&mut self) -> AndroidPadFrame {
        let mut inputs = Vec::new();
        while let Some(raw) = self.raw.pop_front() {
            inputs.extend(self.mapper.handle(raw));
        }
        let now = PadConnection {
            connected: self.mapper.connected,
            name: self.mapper.name.clone(),
            has_vibrator: self.mapper.has_vibrator,
        };
        let connection = if now != self.last_connection {
            self.last_connection = now.clone();
            Some(now)
        } else {
            None
        };
        AndroidPadFrame { connection, inputs }
    }
}

static GLOBAL: OnceLock<Mutex<AndroidPadState>> = OnceLock::new();

fn global() -> &'static Mutex<AndroidPadState> {
    GLOBAL.get_or_init(|| Mutex::new(AndroidPadState::new()))
}

fn push_event(event: RawPadEvent) {
    let mut state = global().lock().unwrap_or_else(|e| e.into_inner());
    state.push(event);
}

/// Called from the Android Activity (through JNI) when a pad connects.
pub fn on_device_added(name: &str, has_vibrator: bool) {
    push_event(RawPadEvent::DeviceAdded {
        name: name.to_owned(),
        has_vibrator,
    });
}

/// Called from the Android Activity (through JNI) when the last pad goes.
pub fn on_device_removed() { push_event(RawPadEvent::DeviceRemoved); }

/// Called from the Android Activity (through JNI) for a pad key event.
pub fn on_key(keycode: i32, pressed: bool) {
    push_event(RawPadEvent::Key { keycode, pressed });
}

/// Called from the Android Activity (through JNI) for a joystick motion axis.
pub fn on_axis(axis: i32, value: f32) { push_event(RawPadEvent::Axis { axis, value }); }

/// Drain the queued Android pad events. Called on the app thread once a frame
/// from `Window::fetch_events` (Android only).
pub fn drain_frame() -> AndroidPadFrame {
    let mut state = global().lock().unwrap_or_else(|e| e.into_inner());
    state.drain_frame()
}

/// True when a pad is connected on Android.
pub fn pad_connected() -> bool {
    let state = global().lock().unwrap_or_else(|e| e.into_inner());
    state.mapper().connected()
}

/// Name of the connected pad, or an empty string when no pad is connected.
pub fn pad_name() -> String {
    let state = global().lock().unwrap_or_else(|e| e.into_inner());
    state.mapper().name().to_owned()
}

/// Apply the button inputs of one drained frame to a pressed-button mask, the
/// same way the window does (buttons and analog triggers past halfway).
pub fn apply_frame_mask(mut mask: u32, inputs: &[PadInput]) -> u32 {
    for input in inputs {
        match input {
            PadInput::Button {
                button, pressed, ..
            } => {
                let bit = crate::pad::gil_button_bit(*button);
                if bit != 0 {
                    if *pressed {
                        mask |= bit;
                    } else {
                        mask &= !bit;
                    }
                }
            }
            PadInput::ButtonChanged {
                button, value, ..
            } => {
                let bit = crate::pad::gil_button_bit(*button);
                if bit != 0 {
                    if *value > 0.5 {
                        mask |= bit;
                    } else {
                        mask &= !bit;
                    }
                }
            }
            _ => {},
        }
    }
    mask
}

/// Status line for the Controller tab pad picture: shows the connected pad
/// name in the pixel font's alphabet, or a connect hint.
pub fn pad_status_text(connected: bool, name: &str) -> String {
    if !connected {
        return "NO PAD CONNECTED: PAIR ONE IN BLUETOOTH".to_owned();
    }
    let clean: String = name
        .chars()
        .map(|c| {
            let u = c.to_ascii_uppercase();
            if u.is_ascii_alphanumeric() { u } else { ' ' }
        })
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean: String = clean.chars().take(24).collect();
    if clean.is_empty() {
        "PAD CONNECTED: HOLD A BUTTON TO LIGHT IT".to_owned()
    } else {
        format!("PAD: {clean} - HOLD BTN")
    }
}

/// Buttons of the Controller tab picture lit by `mask`, as their names.
pub fn lit_pad_buttons(mask: u32) -> Vec<&'static str> {
    crate::pad::pad_visual_layout()
        .iter()
        .filter(|b| {
            let bit = crate::pad::pad_button_bit(b.name).unwrap_or(0);
            bit != 0 && mask & bit != 0
        })
        .map(|b| b.name)
        .collect()
}

/// Short pad rumble on Android: uses the pad vibrator when it has one, else
/// the phone vibrator (in the Activity). Does nothing with no pad connected,
/// so a phone without a pad behaves exactly like s11.
#[cfg(target_os = "android")]
pub fn vibrate(ms: u32, amplitude: u8) -> bool {
    if !pad_connected() {
        return false;
    }
    crate::android::pad_rumble(i64::from(ms), i32::from(amplitude))
}

#[cfg(test)]
mod s12_tests {
    use super::*;
    use crate::{
        pad::{
            MOVE_CURVE, apply_deadzone, apply_pad_to_controller, gil_button_name,
            pad_button_bit, shape_stick, touch_controls_visible,
        },
        phone_pages::PadSettings,
        settings::controller::{Axis, ControllerSettings},
    };

    fn connected_state() -> AndroidPadState {
        let mut state = AndroidPadState::new();
        state.push(RawPadEvent::DeviceAdded {
            name: "Xbox Wireless Controller".into(),
            has_vibrator: true,
        });
        let frame = state.drain_frame();
        let conn = frame.connection.expect("connect event");
        assert!(conn.connected);
        assert_eq!(conn.name, "Xbox Wireless Controller");
        assert!(conn.has_vibrator);
        assert!(frame.inputs.is_empty());
        state
    }

    fn key(state: &mut AndroidPadState, keycode: i32, pressed: bool) -> Vec<PadInput> {
        state.push(RawPadEvent::Key { keycode, pressed });
        state.drain_frame().inputs
    }

    fn axis(state: &mut AndroidPadState, axis: i32, value: f32) -> Vec<PadInput> {
        state.push(RawPadEvent::Axis { axis, value });
        state.drain_frame().inputs
    }

    #[test]
    fn every_pad_button_maps_from_its_android_keycode() {
        // All 16 buttons on the Controller tab picture, with their Android
        // key codes and the name used by the picture and remap list.
        let table = [
            (KEYCODE_BUTTON_A, GilButton::South, "A"),
            (KEYCODE_BUTTON_B, GilButton::East, "B"),
            (KEYCODE_BUTTON_X, GilButton::West, "X"),
            (KEYCODE_BUTTON_Y, GilButton::North, "Y"),
            (KEYCODE_BUTTON_L1, GilButton::LeftTrigger, "LB"),
            (KEYCODE_BUTTON_R1, GilButton::RightTrigger, "RB"),
            (KEYCODE_BUTTON_L2, GilButton::LeftTrigger2, "LT"),
            (KEYCODE_BUTTON_R2, GilButton::RightTrigger2, "RT"),
            (KEYCODE_BUTTON_THUMBL, GilButton::LeftThumb, "LS"),
            (KEYCODE_BUTTON_THUMBR, GilButton::RightThumb, "RS"),
            (KEYCODE_DPAD_UP, GilButton::DPadUp, "DpadUp"),
            (KEYCODE_DPAD_DOWN, GilButton::DPadDown, "DpadDown"),
            (KEYCODE_DPAD_LEFT, GilButton::DPadLeft, "DpadLeft"),
            (KEYCODE_DPAD_RIGHT, GilButton::DPadRight, "DpadRight"),
            (KEYCODE_BUTTON_START, GilButton::Start, "Start"),
            (KEYCODE_BUTTON_SELECT, GilButton::Select, "Back"),
        ];
        for (code, button, name) in table {
            assert_eq!(map_android_keycode(code), Some(button), "code {code}");
            assert_eq!(gil_button_name(button), Some(name));
            assert!(pad_button_bit(name).is_some(), "no picture bit for {name}");
            let mut state = connected_state();
            let down = key(&mut state, code, true);
            assert_eq!(
                down,
                vec![PadInput::Button {
                    button,
                    code: 0,
                    pressed: true
                }],
                "press for {name}"
            );
            let up = key(&mut state, code, false);
            assert_eq!(
                up,
                vec![PadInput::Button {
                    button,
                    code: 0,
                    pressed: false
                }],
                "release for {name}"
            );
        }
        // Android back key from a pad also means Back.
        assert_eq!(map_android_keycode(KEYCODE_BACK), Some(GilButton::Select));
        // Unknown codes are ignored, also when pressed.
        assert_eq!(map_android_keycode(12345), None);
        let mut state = connected_state();
        assert!(key(&mut state, 12345, true).is_empty());
        // Repeated down events do not emit a second press.
        let mut state = connected_state();
        assert_eq!(key(&mut state, KEYCODE_BUTTON_A, true).len(), 1);
        assert!(key(&mut state, KEYCODE_BUTTON_A, true).is_empty());
    }

    #[test]
    fn dpad_maps_from_hat_axes_and_keycodes() {
        let mut state = connected_state();
        // Hat right.
        assert_eq!(
            axis(&mut state, AXIS_HAT_X, 1.0),
            vec![PadInput::Button {
                button: GilButton::DPadRight,
                code: 0,
                pressed: true
            }]
        );
        // Hat goes from right to left: right releases, left presses.
        assert_eq!(
            axis(&mut state, AXIS_HAT_X, -1.0),
            vec![
                PadInput::Button {
                    button: GilButton::DPadLeft,
                    code: 0,
                    pressed: true
                },
                PadInput::Button {
                    button: GilButton::DPadRight,
                    code: 0,
                    pressed: false
                },
            ]
        );
        // Hat centre releases left.
        assert_eq!(
            axis(&mut state, AXIS_HAT_X, 0.0),
            vec![PadInput::Button {
                button: GilButton::DPadLeft,
                code: 0,
                pressed: false
            }]
        );
        // Hat up (Android hat Y: -1 is up).
        assert_eq!(
            axis(&mut state, AXIS_HAT_Y, -1.0),
            vec![PadInput::Button {
                button: GilButton::DPadUp,
                code: 0,
                pressed: true
            }]
        );
        // Hat down releases up and presses down.
        assert_eq!(
            axis(&mut state, AXIS_HAT_Y, 1.0),
            vec![
                PadInput::Button {
                    button: GilButton::DPadUp,
                    code: 0,
                    pressed: false
                },
                PadInput::Button {
                    button: GilButton::DPadDown,
                    code: 0,
                    pressed: true
                },
            ]
        );
        assert_eq!(
            axis(&mut state, AXIS_HAT_Y, 0.0),
            vec![PadInput::Button {
                button: GilButton::DPadDown,
                code: 0,
                pressed: false
            }]
        );
        // Dpad as key codes (some pads send keys, not a hat).
        assert_eq!(
            key(&mut state, KEYCODE_DPAD_LEFT, true),
            vec![PadInput::Button {
                button: GilButton::DPadLeft,
                code: 0,
                pressed: true
            }]
        );
        assert_eq!(
            key(&mut state, KEYCODE_DPAD_LEFT, false),
            vec![PadInput::Button {
                button: GilButton::DPadLeft,
                code: 0,
                pressed: false
            }]
        );
        // A small hat wobble inside the threshold does nothing.
        assert!(axis(&mut state, AXIS_HAT_X, 0.4).is_empty());
    }

    #[test]
    fn both_sticks_map_and_keep_dead_zone_and_curve() {
        let mut state = connected_state();
        // Raw axis values become pad axes. Android Y is down-positive, so the
        // pad sees up as positive on both sticks.
        assert_eq!(
            axis(&mut state, AXIS_X, 0.6),
            vec![PadInput::AxisChanged {
                axis: GilAxis::LeftStickX,
                value: 0.6,
                code: 0
            }]
        );
        assert_eq!(
            axis(&mut state, AXIS_Y, 0.6),
            vec![PadInput::AxisChanged {
                axis: GilAxis::LeftStickY,
                value: -0.6,
                code: 0
            }]
        );
        assert_eq!(
            axis(&mut state, AXIS_Z, -0.4),
            vec![PadInput::AxisChanged {
                axis: GilAxis::RightStickX,
                value: -0.4,
                code: 0
            }]
        );
        assert_eq!(
            axis(&mut state, AXIS_RZ, 0.5),
            vec![PadInput::AxisChanged {
                axis: GilAxis::RightStickY,
                value: -0.5,
                code: 0
            }]
        );
        // Unknown axes and NaN are ignored safely.
        assert!(axis(&mut state, 99, 0.5).is_empty());
        assert_eq!(
            axis(&mut state, AXIS_X, f32::NAN),
            vec![PadInput::AxisChanged {
                axis: GilAxis::LeftStickX,
                value: 0.0,
                code: 0
            }]
        );

        // The window applies the Controller tab dead zones (stored on the
        // controller settings) and then the move/look curves and sensitivity.
        let pad = PadSettings::default();
        let mut controller = ControllerSettings::default();
        apply_pad_to_controller(&mut controller, &pad);
        let left = Axis::Simple(GilAxis::LeftStickX);
        let right = Axis::Simple(GilAxis::RightStickX);
        // Inside the dead zone (0.15 move, 0.10 look) both sticks give zero.
        let l_small = controller.apply_axis_deadzone(&left, 0.12);
        assert_eq!(shape_stick(l_small, 0.0, MOVE_CURVE, pad.move_sensitivity), 0.0);
        let r_small = controller.apply_axis_deadzone(&right, 0.08);
        assert_eq!(shape_stick(r_small, 0.0, crate::pad::LOOK_CURVE, pad.look_sensitivity), 0.0);
        // Past the dead zone the value is rescaled, then curved.
        let l_raw = 0.6;
        let l_dz = controller.apply_axis_deadzone(&left, l_raw);
        assert!((l_dz - (0.6 - 0.15) / 0.85).abs() < 1e-5);
        let l_shaped = shape_stick(l_dz, 0.0, MOVE_CURVE, pad.move_sensitivity);
        let l_linear = (0.6 - 0.15) / 0.85;
        assert!(l_shaped > 0.0 && l_shaped < l_linear, "move curve must soften small pushes");
        // Right stick uses the look dead zone and the stronger look curve.
        let r_dz = controller.apply_axis_deadzone(&right, 0.5);
        assert!((r_dz - (0.5 - 0.10) / 0.90).abs() < 1e-5);
        let r_shaped = shape_stick(r_dz, 0.0, crate::pad::LOOK_CURVE, pad.look_sensitivity);
        assert!((r_shaped - (r_dz * r_dz)).abs() < 1e-5);
        assert!(r_shaped < l_shaped.max(0.5));
        // Sensitivity scales the result (1.5 move sensitivity).
        let l_fast = shape_stick(l_dz, 0.0, MOVE_CURVE, 1.5);
        assert!((l_fast - (l_shaped * 1.5).min(1.0)).abs() < 1e-5);
        // Full tilt stays full tilt.
        assert_eq!(
            shape_stick(controller.apply_axis_deadzone(&left, 1.0), 0.0, MOVE_CURVE, 1.5),
            1.0
        );

        // RX/RY fall back to the right stick when the pad sends no Z/RZ.
        let mut state = connected_state();
        assert_eq!(
            axis(&mut state, AXIS_RX, 0.5),
            vec![PadInput::AxisChanged {
                axis: GilAxis::RightStickX,
                value: 0.5,
                code: 0
            }]
        );
        assert_eq!(
            axis(&mut state, AXIS_RY, 0.5),
            vec![PadInput::AxisChanged {
                axis: GilAxis::RightStickY,
                value: -0.5,
                code: 0
            }]
        );
        // Once Z/RZ is present, later RX/RY values are ignored.
        assert_eq!(
            axis(&mut state, AXIS_Z, 0.2),
            vec![PadInput::AxisChanged {
                axis: GilAxis::RightStickX,
                value: 0.2,
                code: 0
            }]
        );
        assert!(axis(&mut state, AXIS_RX, 0.9).is_empty());
    }

    #[test]
    fn triggers_map_from_axes_and_buttons() {
        let mut state = connected_state();
        // Analog trigger axis crosses halfway: ButtonChanged always, press on
        // the crossing.
        let ev = axis(&mut state, AXIS_LTRIGGER, 0.8);
        assert_eq!(
            ev,
            vec![
                PadInput::ButtonChanged {
                    button: GilButton::LeftTrigger2,
                    value: 0.8,
                    code: 0
                },
                PadInput::Button {
                    button: GilButton::LeftTrigger2,
                    code: 0,
                    pressed: true
                },
            ]
        );
        // Below halfway releases.
        let ev = axis(&mut state, AXIS_LTRIGGER, 0.2);
        assert_eq!(
            ev,
            vec![
                PadInput::ButtonChanged {
                    button: GilButton::LeftTrigger2,
                    value: 0.2,
                    code: 0
                },
                PadInput::Button {
                    button: GilButton::LeftTrigger2,
                    code: 0,
                    pressed: false
                },
            ]
        );
        // GAS and BRAKE work as right and left trigger too.
        let ev = axis(&mut state, AXIS_GAS, 0.9);
        assert!(ev.contains(&PadInput::Button {
            button: GilButton::RightTrigger2,
            code: 0,
            pressed: true
        }));
        let ev = axis(&mut state, AXIS_BRAKE, 0.9);
        assert!(ev.contains(&PadInput::Button {
            button: GilButton::LeftTrigger2,
            code: 0,
            pressed: true
        }));
        // Digital L2/R2 buttons (already in the button table) also press.
        let mut state = connected_state();
        assert_eq!(
            key(&mut state, KEYCODE_BUTTON_R2, true),
            vec![PadInput::Button {
                button: GilButton::RightTrigger2,
                code: 0,
                pressed: true
            }]
        );
    }

    #[test]
    fn disconnect_releases_buttons_and_shows_touch_controls_again() {
        let mut state = connected_state();
        assert!(!touch_controls_visible(true), "touch hidden while pad connected");
        // Hold A and tilt the left stick.
        let pressed = key(&mut state, KEYCODE_BUTTON_A, true);
        assert!(pressed.contains(&PadInput::Button {
            button: GilButton::South,
            code: 0,
            pressed: true
        }));
        let mut mask = 0u32;
        for input in pressed {
            if let PadInput::Button {
                button, pressed, ..
            } = input
            {
                let bit = crate::pad::gil_button_bit(button);
                if pressed {
                    mask |= bit;
                } else {
                    mask &= !bit;
                }
            }
        }
        assert_eq!(mask, pad_button_bit("A").unwrap());
        let _ = axis(&mut state, AXIS_X, 0.8);

        // Pad goes away: the frame reports the disconnect and releases every
        // held button, plus zeroes the sticks so movement stops.
        state.push(RawPadEvent::DeviceRemoved);
        let frame = state.drain_frame();
        let conn = frame.connection.expect("disconnect event");
        assert!(!conn.connected);
        assert_eq!(conn.name, "");
        assert!(!conn.has_vibrator);
        assert!(frame.inputs.contains(&PadInput::Button {
            button: GilButton::South,
            code: 0,
            pressed: false
        }));
        for axis in [
            GilAxis::LeftStickX,
            GilAxis::LeftStickY,
            GilAxis::RightStickX,
            GilAxis::RightStickY,
        ] {
            assert!(frame.inputs.contains(&PadInput::AxisChanged {
                axis,
                value: 0.0,
                code: 0
            }));
        }
        // Apply the releases: the pressed mask is zero and touch controls are
        // visible again (the window calls touch.set_pad_state(false, 0)).
        for input in frame.inputs {
            if let PadInput::Button {
                button,
                pressed: false,
                ..
            } = input
            {
                mask &= !crate::pad::gil_button_bit(button);
            }
        }
        assert_eq!(mask, 0);
        assert!(touch_controls_visible(false));
        assert!(!state.mapper().connected());

        // Events with no pad are ignored and produce no further connection
        // change; when a pad returns, buttons work again.
        let quiet = state.drain_frame();
        assert!(quiet.connection.is_none() && quiet.inputs.is_empty());
        assert!(key(&mut state, KEYCODE_BUTTON_B, true).is_empty());
        assert!(axis(&mut state, AXIS_X, 0.9).is_empty());
        state.push(RawPadEvent::DeviceAdded {
            name: "Generic Pad".into(),
            has_vibrator: false,
        });
        let frame = state.drain_frame();
        let conn = frame.connection.expect("reconnect event");
        assert!(conn.connected);
        assert_eq!(conn.name, "Generic Pad");
        assert!(!conn.has_vibrator);
        assert_eq!(
            key(&mut state, KEYCODE_BUTTON_B, true),
            vec![PadInput::Button {
                button: GilButton::East,
                code: 0,
                pressed: true
            }]
        );
    }

    #[test]
    fn trigger_axis_and_key_combine_without_double_events() {
        // A pad that sends both the L2 key and the trigger axis must emit one
        // press and one release, and stay pressed while either is held.
        let mut state = connected_state();
        let ev = key(&mut state, KEYCODE_BUTTON_L2, true);
        assert_eq!(
            ev,
            vec![PadInput::Button {
                button: GilButton::LeftTrigger2,
                code: 0,
                pressed: true
            }]
        );
        let ev = axis(&mut state, AXIS_LTRIGGER, 0.9);
        assert!(ev.contains(&PadInput::ButtonChanged {
            button: GilButton::LeftTrigger2,
            value: 0.9,
            code: 0
        }));
        assert!(!ev.contains(&PadInput::Button {
            button: GilButton::LeftTrigger2,
            code: 0,
            pressed: true
        }));
        let ev = key(&mut state, KEYCODE_BUTTON_L2, false);
        assert!(ev.is_empty(), "axis still holds the trigger");
        let ev = axis(&mut state, AXIS_LTRIGGER, 0.1);
        assert!(ev.contains(&PadInput::Button {
            button: GilButton::LeftTrigger2,
            code: 0,
            pressed: false
        }));
    }

    #[test]
    fn dead_zone_helper_matches_pad_maths() {
        // The shared dead zone function used by the controller settings is the
        // same one the headless s11 tests cover.
        assert_eq!(apply_deadzone(0.1, 0.15), 0.0);
        assert!((apply_deadzone(0.8, 0.15) - (0.8 - 0.15) / 0.85).abs() < 1e-5);
    }
}

#[cfg(test)]
mod s13_tests {
    use super::*;

    #[test]
    fn connect_event_lights_the_pressed_button_and_shows_pad_name() {
        let mut state = AndroidPadState::new();
        // A real Android connect event: device added, then the A button pressed.
        state.push(RawPadEvent::DeviceAdded {
            name: "Xbox Wireless Controller".into(),
            has_vibrator: true,
        });
        let frame = state.drain_frame();
        let conn = frame.connection.as_ref().expect("connect event");
        assert!(conn.connected);
        assert_eq!(conn.name, "Xbox Wireless Controller");
        assert!(frame.inputs.is_empty());
        let mut mask = apply_frame_mask(0, &frame.inputs);
        assert_eq!(mask, 0, "nothing held at connect time");
        // No button is lit yet, and the Controller tab shows the pad name.
        assert!(lit_pad_buttons(mask).is_empty());
        let status = pad_status_text(conn.connected, &conn.name);
        assert!(status.contains("XBOX WIRELESS CONTROLLER"), "{status}");

        // Press A on the freshly connected pad: the next frame maps it to the
        // South button and the picture lights exactly the A button.
        state.push(RawPadEvent::Key {
            keycode: KEYCODE_BUTTON_A,
            pressed: true,
        });
        let frame = state.drain_frame();
        assert!(frame.connection.is_none(), "already connected");
        assert!(frame.inputs.contains(&PadInput::Button {
            button: GilButton::South,
            code: 0,
            pressed: true,
        }));
        mask = apply_frame_mask(mask, &frame.inputs);
        assert_eq!(lit_pad_buttons(mask), vec!["A"]);
        assert_eq!(
            mask & crate::pad::pad_button_bit("A").unwrap(),
            crate::pad::pad_button_bit("A").unwrap()
        );
        // The name stays on screen while the button is held.
        assert!(pad_status_text(true, "Xbox Wireless Controller").contains("XBOX"));

        // Release A: the light goes off.
        state.push(RawPadEvent::Key {
            keycode: KEYCODE_BUTTON_A,
            pressed: false,
        });
        let frame = state.drain_frame();
        mask = apply_frame_mask(mask, &frame.inputs);
        assert_eq!(lit_pad_buttons(mask), Vec::<&str>::new());

        // A second button lights only itself.
        state.push(RawPadEvent::Key {
            keycode: KEYCODE_BUTTON_X,
            pressed: true,
        });
        let frame = state.drain_frame();
        mask = apply_frame_mask(mask, &frame.inputs);
        assert_eq!(lit_pad_buttons(mask), vec!["X"]);

        // Disconnect clears the mask and the name.
        state.push(RawPadEvent::DeviceRemoved);
        let frame = state.drain_frame();
        let conn = frame.connection.as_ref().expect("disconnect event");
        assert!(!conn.connected);
        mask = apply_frame_mask(mask, &frame.inputs);
        assert_eq!(mask, 0);
        assert!(pad_status_text(false, "").contains("NO PAD CONNECTED"));
    }

    #[test]
    fn pad_status_text_uses_pixel_font_characters() {
        let status = pad_status_text(true, "8BitDo Pro 2 (BT)");
        assert!(status.starts_with("PAD: 8BITDO PRO 2 BT"), "{status}");
        let allowed = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || matches!(c, ':' | '-' | '.' | '!' | ' ');
        assert!(status.chars().all(allowed), "{status}");
        assert!(pad_status_text(true, "").contains("HOLD A BUTTON"));
        // Very long names are shortened instead of running off the panel.
        let long = pad_status_text(true, "Very Long Bluetooth Gamepad Name From Vendor");
        assert!(long.chars().count() <= 40, "{long}");
    }
}
