//! Phone pad helpers (s11): dead zone maths, stick curves, sensitivity,
//! rumble scheduling and the Controller tab pad picture.
//!
//! All logic here is pure or atomic so it can be tested on the desktop. The
//! window applies the results to the live pad; the touch overlay draws the pad
//! picture and lights the buttons that are pressed.

use crate::{
    game_input::GameInput,
    phone_pages::{PadAction, PadSettings},
    settings::controller::{AnalogButton, Axis, Button, ControllerSettings},
};
use gilrs::{Axis as GilAxis, Button as GilButton};
use std::sync::atomic::{AtomicU32, Ordering};

/// One pad event in the shared form used by both the desktop gilrs path and
/// the Android InputManager bridge (s12). The window maps it into game or menu
/// input exactly the same way for both.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PadInput {
    Button { button: GilButton, code: u32, pressed: bool },
    ButtonChanged { button: GilButton, value: f32, code: u32 },
    AxisChanged { axis: GilAxis, value: f32, code: u32 },
}

/// Pad button name used by the Controller tab (`PAD_BUTTON_OPTIONS`).
pub fn gil_button_name(button: GilButton) -> Option<&'static str> {
    Some(match button {
        GilButton::South => "A",
        GilButton::East => "B",
        GilButton::West => "X",
        GilButton::North => "Y",
        GilButton::LeftTrigger => "LB",
        GilButton::RightTrigger => "RB",
        GilButton::LeftTrigger2 => "LT",
        GilButton::RightTrigger2 => "RT",
        GilButton::LeftThumb => "LS",
        GilButton::RightThumb => "RS",
        GilButton::DPadUp => "DpadUp",
        GilButton::DPadDown => "DpadDown",
        GilButton::DPadLeft => "DpadLeft",
        GilButton::DPadRight => "DpadRight",
        GilButton::Start => "Start",
        GilButton::Select => "Back",
        _ => return None,
    })
}

/// Inverse of `gil_button_name`: Controller tab name to gilrs button.
pub fn gil_button_from_name(name: &str) -> Option<GilButton> {
    Some(match name {
        "A" => GilButton::South,
        "B" => GilButton::East,
        "X" => GilButton::West,
        "Y" => GilButton::North,
        "LB" => GilButton::LeftTrigger,
        "RB" => GilButton::RightTrigger,
        "LT" => GilButton::LeftTrigger2,
        "RT" => GilButton::RightTrigger2,
        "LS" => GilButton::LeftThumb,
        "RS" => GilButton::RightThumb,
        "DpadUp" => GilButton::DPadUp,
        "DpadDown" => GilButton::DPadDown,
        "DpadLeft" => GilButton::DPadLeft,
        "DpadRight" => GilButton::DPadRight,
        "Start" => GilButton::Start,
        "Back" => GilButton::Select,
        _ => return None,
    })
}

/// Bit for a gilrs button in the Controller tab pressed mask (0 if the button
/// is not shown on the picture).
pub fn gil_button_bit(button: GilButton) -> u32 {
    gil_button_name(button).and_then(pad_button_bit).unwrap_or(0)
}

/// Map a pad button to the controller settings button. Known buttons use the
/// simple form; unknown ones keep their raw event code (desktop only).
pub fn button_from_pad(button: GilButton, code: u32) -> Button {
    if button == GilButton::Unknown {
        Button::EventCode(code)
    } else {
        Button::Simple(button)
    }
}

pub fn analog_button_from_pad(button: GilButton, code: u32) -> AnalogButton {
    if button == GilButton::Unknown {
        AnalogButton::EventCode(code)
    } else {
        AnalogButton::Simple(button)
    }
}

pub fn axis_from_pad(axis: GilAxis, code: u32) -> Axis {
    if axis == GilAxis::Unknown {
        Axis::EventCode(code)
    } else {
        Axis::Simple(axis)
    }
}

/// Apply the Controller tab pad settings (remaps, dead zones on both sticks,
/// look inversion) to the live controller settings. Used on the phone and in
/// the headless s12 test that checks a save/reload round trip.
pub fn apply_pad_to_controller(controller: &mut ControllerSettings, pad: &PadSettings) {
    let axis = |a: GilAxis| Axis::Simple(a);
    controller.axis_deadzones.insert(axis(GilAxis::LeftStickX), pad.deadzone);
    controller.axis_deadzones.insert(axis(GilAxis::LeftStickY), pad.deadzone);
    controller.axis_deadzones.insert(axis(GilAxis::RightStickX), pad.look_deadzone);
    controller.axis_deadzones.insert(axis(GilAxis::RightStickY), pad.look_deadzone);
    controller.inverted_axes.retain(|a| {
        !matches!(
            a,
            Axis::Simple(GilAxis::RightStickX) | Axis::Simple(GilAxis::RightStickY)
        )
    });
    if pad.invert_look {
        controller.inverted_axes.push(axis(GilAxis::RightStickX));
        controller.inverted_axes.push(axis(GilAxis::RightStickY));
    }
    let map = |c: &mut ControllerSettings, action: PadAction, input: GameInput| {
        if let Some(b) = gil_button_from_name(pad.button_for(action)) {
            c.modify_button_binding(input, Button::Simple(b));
        }
    };
    map(controller, PadAction::Jump, GameInput::Jump);
    map(controller, PadAction::Attack, GameInput::Primary);
    map(controller, PadAction::Use, GameInput::Interact);
    map(controller, PadAction::Block, GameInput::Block);
    map(controller, PadAction::Inventory, GameInput::Inventory);
    map(controller, PadAction::Map, GameInput::Map);
    map(controller, PadAction::Quests, GameInput::Diary);
    map(controller, PadAction::Chat, GameInput::Chat);
    map(controller, PadAction::Pause, GameInput::Escape);
}

/// Turn a gilrs motor magnitude (0..65535) into an Android vibrator amplitude
/// (1..255). Never zero so a requested pulse always has a real strength.
pub fn android_amplitude(strong: u16) -> u8 {
    (((strong as u32 * 255 + 32_767) / 65_535).clamp(1, 255)) as u8
}

/// True when enough time has passed since the last rumble (None = never).
pub fn rumble_ready(since_last_secs: Option<f32>) -> bool {
    since_last_secs.is_none_or(|s| s >= RUMBLE_MIN_GAP_SECS)
}

/// Touch controls are hidden exactly while a pad is connected, and come back
/// when it disconnects.
pub fn touch_controls_visible(pad_connected: bool) -> bool { !pad_connected }

/// Bit for a button name, in the same order as `phone_pages::PAD_BUTTON_OPTIONS`.
/// Bit `i` of the pressed mask is set while that button is held.
pub fn pad_button_bit(name: &str) -> Option<u32> {
    Some(match name {
        "A" => 1 << 0,
        "B" => 1 << 1,
        "X" => 1 << 2,
        "Y" => 1 << 3,
        "LB" => 1 << 4,
        "RB" => 1 << 5,
        "LT" => 1 << 6,
        "RT" => 1 << 7,
        "LS" => 1 << 8,
        "RS" => 1 << 9,
        "DpadUp" => 1 << 10,
        "DpadDown" => 1 << 11,
        "DpadLeft" => 1 << 12,
        "DpadRight" => 1 << 13,
        "Start" => 1 << 14,
        "Back" => 1 << 15,
        _ => return None,
    })
}

pub const PAD_BUTTON_COUNT: usize = 16;

/// Pad family from the pad name. Xbox, PlayStation and generic pads use the
/// same button positions; the name is only shown on the Controller tab.
pub fn pad_kind_from_name(name: &str) -> &'static str {
    let n = name.to_ascii_lowercase();
    if n.is_empty() {
        "No pad"
    } else if n.contains("xbox") || n.contains("x-box") || n.contains("xinput") {
        "Xbox"
    } else if n.contains("playstation")
        || n.contains("dualsense")
        || n.contains("dualshock")
        || n.contains("sony")
        || n.contains("wireless controller")
    {
        "PlayStation"
    } else {
        "Generic"
    }
}

/// Per-axis dead zone with a rescale to the full range: values inside the
/// zone give 0, the edge of the zone gives 0 and full tilt gives 1.
pub fn apply_deadzone(value: f32, deadzone: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let dz = deadzone.clamp(0.0, 0.95);
    let v = value.clamp(-1.0, 1.0);
    let mag = v.abs();
    if mag <= dz {
        0.0
    } else {
        ((mag - dz) / (1.0 - dz)) * v.signum()
    }
}

/// Response curve: keeps the sign and raises the magnitude to `expo`.
/// `expo` 1.0 is linear; 2.0 gives fine control near the centre.
pub fn apply_curve(value: f32, expo: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let v = value.clamp(-1.0, 1.0);
    let expo = expo.clamp(1.0, 4.0);
    v.signum() * v.abs().powf(expo)
}

/// Full stick shaping: dead zone, curve, then sensitivity. The result stays
/// in -1..1 so the game never sees more than full tilt.
pub fn shape_stick(value: f32, deadzone: f32, expo: f32, sensitivity: f32) -> f32 {
    let v = apply_curve(apply_deadzone(value, deadzone), expo);
    (v * sensitivity.clamp(0.2, 3.0)).clamp(-1.0, 1.0)
}

/// Curve exponents for the two sticks. Movement ramps up gently; look is
/// finer near the centre so aiming stays steady.
pub const MOVE_CURVE: f32 = 1.5;
pub const LOOK_CURVE: f32 = 2.0;

/// Active pad buttons as a bit mask (`pad_button_bit`), set by the window and
/// read by the Controller tab picture.
static PRESSED_MASK: AtomicU32 = AtomicU32::new(0);

pub fn set_pressed_mask(mask: u32) {
    PRESSED_MASK.store(mask, Ordering::Relaxed);
}

pub fn pressed_mask() -> u32 {
    PRESSED_MASK.load(Ordering::Relaxed)
}

/// A short rumble for one event. Strong is the heavy motor, weak the light one.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RumbleKind {
    Hit,
    Block,
    Damage,
}

impl RumbleKind {
    /// (strong, weak, milliseconds) for this event.
    pub fn plan(self) -> (u16, u16, u32) {
        match self {
            RumbleKind::Hit => (22_000, 12_000, 70),
            RumbleKind::Block => (30_000, 10_000, 90),
            RumbleKind::Damage => (36_000, 22_000, 130),
        }
    }

    pub fn priority(self) -> u8 {
        match self {
            RumbleKind::Hit => 1,
            RumbleKind::Block => 2,
            RumbleKind::Damage => 3,
        }
    }
}

static RUMBLE_REQUEST: AtomicU32 = AtomicU32::new(0);

fn rumble_bit(kind: RumbleKind) -> u32 {
    1 << (kind.priority() - 1)
}

/// Ask for a rumble on the next frame. Requests in the same frame merge and
/// the highest priority one wins.
pub fn request_rumble(kind: RumbleKind) {
    RUMBLE_REQUEST.fetch_or(rumble_bit(kind), Ordering::Relaxed);
}

/// Take the highest priority pending request since the last call.
pub fn take_rumble_request() -> Option<RumbleKind> {
    let bits = RUMBLE_REQUEST.swap(0, Ordering::Relaxed);
    if bits == 0 {
        None
    } else if bits & rumble_bit(RumbleKind::Damage) != 0 {
        Some(RumbleKind::Damage)
    } else if bits & rumble_bit(RumbleKind::Block) != 0 {
        Some(RumbleKind::Block)
    } else {
        Some(RumbleKind::Hit)
    }
}

/// Minimum time between two rumbles so a fast fight does not buzz non-stop.
pub const RUMBLE_MIN_GAP_SECS: f32 = 0.08;

/// Short label for a button on the Controller tab pad picture.
pub fn pad_visual_label(name: &str) -> &'static str {
    match name {
        "DpadUp" => "UP",
        "DpadDown" => "DN",
        "DpadLeft" => "DL",
        "DpadRight" => "DR",
        "Start" => "ST",
        "Back" => "BK",
        "A" => "A",
        "B" => "B",
        "X" => "X",
        "Y" => "Y",
        "LB" => "LB",
        "RB" => "RB",
        "LT" => "LT",
        "RT" => "RT",
        "LS" => "LS",
        "RS" => "RS",
        _ => "?",
    }
}

/// One button on the Controller tab pad picture, in 0..1 of the picture box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PadVisualButton {
    pub name: &'static str,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl PadVisualButton {
    /// (min, max) corners inside the picture box.
    pub fn corners(&self) -> ((f32, f32), (f32, f32)) {
        ((self.x, self.y), (self.x + self.w, self.y + self.h))
    }
}

/// Layout of the 16 pad buttons on the Controller tab picture: shoulders on
/// top, sticks and dpad on the left, face buttons on the right. The picture
/// lights the buttons that are pressed so a pad can be checked without
/// guessing.
pub fn pad_visual_layout() -> [PadVisualButton; PAD_BUTTON_COUNT] {
    use PadVisualButton as B;
    [
        B { name: "A", x: 0.74, y: 0.76, w: 0.10, h: 0.12 },
        B { name: "B", x: 0.85, y: 0.65, w: 0.10, h: 0.12 },
        B { name: "X", x: 0.63, y: 0.65, w: 0.10, h: 0.12 },
        B { name: "Y", x: 0.74, y: 0.54, w: 0.10, h: 0.12 },
        B { name: "LB", x: 0.15, y: 0.03, w: 0.13, h: 0.10 },
        B { name: "RB", x: 0.72, y: 0.03, w: 0.13, h: 0.10 },
        B { name: "LT", x: 0.02, y: 0.03, w: 0.11, h: 0.10 },
        B { name: "RT", x: 0.87, y: 0.03, w: 0.11, h: 0.10 },
        B { name: "LS", x: 0.20, y: 0.26, w: 0.13, h: 0.14 },
        B { name: "RS", x: 0.66, y: 0.26, w: 0.13, h: 0.14 },
        B { name: "DpadUp", x: 0.10, y: 0.48, w: 0.09, h: 0.10 },
        B { name: "DpadDown", x: 0.10, y: 0.72, w: 0.09, h: 0.10 },
        B { name: "DpadLeft", x: 0.02, y: 0.60, w: 0.09, h: 0.10 },
        B { name: "DpadRight", x: 0.18, y: 0.60, w: 0.09, h: 0.10 },
        B { name: "Start", x: 0.51, y: 0.46, w: 0.10, h: 0.08 },
        B { name: "Back", x: 0.40, y: 0.46, w: 0.10, h: 0.08 },
    ]
}

#[cfg(test)]
mod s11_tests {
    use super::*;

    #[test]
    fn dead_zone_maths_zero_inside_and_full_at_edge() {
        // Inside the zone gives exactly zero.
        assert_eq!(apply_deadzone(0.0, 0.2), 0.0);
        assert_eq!(apply_deadzone(0.1, 0.2), 0.0);
        assert_eq!(apply_deadzone(-0.2, 0.2), 0.0);
        // The edge of the zone gives 0 and full tilt gives 1, both directions.
        assert!(apply_deadzone(0.2001, 0.2).abs() < 0.01);
        assert!((apply_deadzone(1.0, 0.2) - 1.0).abs() < 1e-5);
        assert!((apply_deadzone(-1.0, 0.2) + 1.0).abs() < 1e-5);
        // Mid-way past the zone is mid-way after the rescale.
        assert!((apply_deadzone(0.6, 0.2) - 0.5).abs() < 1e-5);
        // Nonsense input stays safe.
        assert_eq!(apply_deadzone(f32::NAN, 0.2), 0.0);
        assert_eq!(apply_deadzone(5.0, 0.2), 1.0);
        assert_eq!(apply_deadzone(0.5, 0.99), 0.0);
    }

    #[test]
    fn curves_and_sensitivity_shape_both_sticks() {
        // A curve keeps the sign and stays in range.
        for v in [-1.0f32, -0.5, 0.0, 0.25, 0.5, 1.0] {
            let c = apply_curve(v, LOOK_CURVE);
            assert_eq!(c.signum(), if v == 0.0 { 1.0 } else { v.signum() });
            assert!(c.abs() <= 1.0);
            if v.abs() < 1.0 {
                assert!(c.abs() <= v.abs() + 1e-6);
            }
        }
        assert!((apply_curve(0.5, 2.0) - 0.25).abs() < 1e-5);
        // Movement curve is gentler than the look curve near the centre.
        assert!(apply_curve(0.4, MOVE_CURVE) > apply_curve(0.4, LOOK_CURVE));
        // Sensitivity scales the shaped value and clamps at full tilt.
        let base = shape_stick(0.7, 0.15, MOVE_CURVE, 1.0);
        let half = shape_stick(0.7, 0.15, MOVE_CURVE, 0.5);
        assert!((half - base * 0.5).abs() < 1e-5);
        assert_eq!(shape_stick(1.0, 0.15, MOVE_CURVE, 2.0), 1.0);
        assert_eq!(shape_stick(0.1, 0.15, LOOK_CURVE, 2.0), 0.0);
        // Negative tilt mirrors the positive one.
        assert!((shape_stick(-0.7, 0.15, MOVE_CURVE, 1.0) + base).abs() < 1e-5);
        // Look and move sensitivity with the same dead zone differ.
        assert!(shape_stick(0.6, 0.1, LOOK_CURVE, 1.5) != shape_stick(0.6, 0.1, LOOK_CURVE, 0.8));
    }

    #[test]
    fn rumble_requests_merge_and_plan_is_short() {
        // Start clean.
        let _ = take_rumble_request();
        assert_eq!(take_rumble_request(), None);
        request_rumble(RumbleKind::Hit);
        assert_eq!(take_rumble_request(), Some(RumbleKind::Hit));
        assert_eq!(take_rumble_request(), None);
        // Several requests in one frame: the strongest wins.
        request_rumble(RumbleKind::Hit);
        request_rumble(RumbleKind::Damage);
        request_rumble(RumbleKind::Block);
        assert_eq!(take_rumble_request(), Some(RumbleKind::Damage));
        assert_eq!(take_rumble_request(), None);
        request_rumble(RumbleKind::Hit);
        request_rumble(RumbleKind::Block);
        assert_eq!(take_rumble_request(), Some(RumbleKind::Block));
        // Every plan is a short burst with a real magnitude.
        for kind in [RumbleKind::Hit, RumbleKind::Block, RumbleKind::Damage] {
            let (strong, weak, ms) = kind.plan();
            assert!(strong > 0 && weak > 0);
            assert!(strong >= weak);
            assert!((20..=250).contains(&ms));
        }
        assert!(RUMBLE_MIN_GAP_SECS > 0.0 && RUMBLE_MIN_GAP_SECS < 0.5);
    }

    #[test]
    fn pad_visual_has_all_sixteen_buttons_inside_the_box() {
        let layout = pad_visual_layout();
        assert_eq!(layout.len(), PAD_BUTTON_COUNT);
        let mut seen = 0u32;
        for b in layout {
            let bit = pad_button_bit(b.name).unwrap_or_else(|| panic!("unknown {}", b.name));
            assert_eq!(seen & bit, 0, "duplicate {}", b.name);
            seen |= bit;
            assert!(b.x >= 0.0 && b.y >= 0.0, "{} outside", b.name);
            assert!(b.x + b.w <= 1.0 && b.y + b.h <= 1.0, "{} outside", b.name);
            assert!(b.w >= 0.08 && b.h >= 0.08, "{} too small", b.name);
        }
        assert_eq!(seen.count_ones() as usize, PAD_BUTTON_COUNT);
        assert_eq!(pad_button_bit("Nope"), None);
        // Pressed mask round trip.
        set_pressed_mask(pad_button_bit("A").unwrap() | pad_button_bit("RT").unwrap());
        assert_eq!(pressed_mask() & pad_button_bit("A").unwrap(), pad_button_bit("A").unwrap());
        assert_eq!(pressed_mask() & pad_button_bit("B").unwrap(), 0);
        set_pressed_mask(0);
    }

    #[test]
    fn pad_kinds_cover_xbox_playstation_and_generic() {
        assert_eq!(pad_kind_from_name("Xbox Wireless Controller"), "Xbox");
        assert_eq!(pad_kind_from_name("DualSense Wireless Controller"), "PlayStation");
        assert_eq!(pad_kind_from_name("Sony PS4 Controller"), "PlayStation");
        assert_eq!(pad_kind_from_name("mojibake generic pad"), "Generic");
        assert_eq!(pad_kind_from_name(""), "No pad");
    }

    #[test]
    fn pad_visual_labels_are_short_and_present() {
        for b in pad_visual_layout() {
            let l = pad_visual_label(b.name);
            assert!(!l.is_empty() && l.len() <= 2, "label for {} is {l}", b.name);
        }
        assert_eq!(pad_visual_label("DpadLeft"), "DL");
        assert_eq!(pad_visual_label("Start"), "ST");
    }
}

#[cfg(test)]
mod s12_tests {
    use super::*;

    #[test]
    fn android_rumble_guard_and_amplitude() {
        // Same 80 ms guard on the phone path as on the desktop path.
        assert!(rumble_ready(None));
        assert!(!rumble_ready(Some(0.0)));
        assert!(!rumble_ready(Some(RUMBLE_MIN_GAP_SECS - 0.001)));
        assert!(rumble_ready(Some(RUMBLE_MIN_GAP_SECS)));
        assert!(rumble_ready(Some(1.0)));
        // Hit, block and damage amplitudes grow and stay inside 1..=255.
        let a = [RumbleKind::Hit, RumbleKind::Block, RumbleKind::Damage]
            .map(|k| android_amplitude(k.plan().0));
        assert!(a[0] >= 1 && a[0] < a[1] && a[1] < a[2] && a[2] <= 255);
        assert_eq!(android_amplitude(0), 1);
        assert_eq!(android_amplitude(u16::MAX), 255);
    }

    #[test]
    fn pad_settings_survive_save_and_reload_on_phone_path() {
        let dir = std::env::temp_dir().join(format!("amalgam_s12_pad_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // The Controller tab edits PadSettings and saves it to the same file the
        // phone window reloads every 30 frames.
        let mut pad = PadSettings::default();
        pad.cycle_button(PadAction::Jump, true); // A -> B (free button)
        pad.cycle_button(PadAction::Block, true); // LB -> RB (free button)
        pad.deadzone = 0.30;
        pad.look_deadzone = 0.22;
        pad.move_sensitivity = 1.6;
        pad.look_sensitivity = 0.8;
        pad.invert_look = true;
        pad.save(&dir).unwrap();
        let path = crate::phone_pages::pad_settings_path(&dir);
        assert!(path.exists());
        assert_eq!(path.file_name().unwrap(), "controller_pad.txt");

        // Reload from disk exactly like the phone Controller tab and Window do.
        let reloaded = PadSettings::load(&dir);
        assert_eq!(reloaded.buttons, pad.buttons);
        assert_eq!(reloaded.invert_look, true);
        assert!((reloaded.deadzone - 0.30).abs() < 1e-3);
        assert!((reloaded.look_deadzone - 0.22).abs() < 1e-3);
        assert!((reloaded.move_sensitivity - 1.6).abs() < 1e-3);
        assert!((reloaded.look_sensitivity - 0.8).abs() < 1e-3);

        // Apply it to the live controller settings like the phone does.
        let mut controller = ControllerSettings::default();
        apply_pad_to_controller(&mut controller, &reloaded);
        let dz = |a: GilAxis| *controller.axis_deadzones.get(&Axis::Simple(a)).unwrap();
        assert!((dz(GilAxis::LeftStickX) - 0.30).abs() < 1e-3);
        assert!((dz(GilAxis::LeftStickY) - 0.30).abs() < 1e-3);
        assert!((dz(GilAxis::RightStickX) - 0.22).abs() < 1e-3);
        assert!((dz(GilAxis::RightStickY) - 0.22).abs() < 1e-3);
        assert!(controller
            .inverted_axes
            .contains(&Axis::Simple(GilAxis::RightStickX)));
        assert!(controller
            .inverted_axes
            .contains(&Axis::Simple(GilAxis::RightStickY)));
        // Remap A -> B for Jump took effect, and A no longer jumps.
        let b = Button::Simple(gil_button_from_name(reloaded.button_for(PadAction::Jump)).unwrap());
        assert_eq!(b, Button::Simple(GilButton::East));
        assert!(controller
            .get_associated_game_button_inputs(&b)
            .is_some_and(|set| set.contains(&GameInput::Jump)));
        assert!(!controller
            .get_associated_game_button_inputs(&Button::Simple(GilButton::South))
            .is_some_and(|set| set.contains(&GameInput::Jump)));
        // Remap LB -> RB for Block took effect, and LB no longer blocks.
        assert!(controller
            .get_associated_game_button_inputs(&Button::Simple(GilButton::RightTrigger))
            .is_some_and(|set| set.contains(&GameInput::Block)));
        assert!(!controller
            .get_associated_game_button_inputs(&Button::Simple(GilButton::LeftTrigger))
            .is_some_and(|set| set.contains(&GameInput::Block)));

        // A second save/load keeps the same values (the file is stable).
        reloaded.save(&dir).unwrap();
        let again = PadSettings::load(&dir);
        assert_eq!(again.buttons, pad.buttons);
        assert_eq!(again.invert_look, true);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn touch_controls_are_hidden_only_while_a_pad_is_connected() {
        assert!(touch_controls_visible(false));
        assert!(!touch_controls_visible(true));
    }
}
