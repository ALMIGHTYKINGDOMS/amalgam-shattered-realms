//! Input device layer, first half: gamepad recognition, hot plug in and out,
//! and the touch/controller switch rule, behind one interface.
//!
//! The platform event source (gilrs on desktop, Android input, iOS
//! GameController) is not connected yet. This module is the interface and the
//! rules it runs; it compiles and is tested on the build PC with no pad.
//!
//! Not in this half: the remap page and button-binding storage.

/// Pad family, recognized by vendor/product id or by name text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GamepadKind {
    Xbox,
    PlayStation,
    /// Any other pad that speaks the standard gamepad layout.
    Generic,
}

impl GamepadKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Xbox => "xbox",
            Self::PlayStation => "playstation",
            Self::Generic => "generic",
        }
    }
}

/// Input mode that owns the player controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputMode {
    Touch,
    Controller,
    KeyboardMouse,
}

/// Stable pad id from the platform event source (gilrs id, Android device id).
pub type GamepadId = u32;

/// One pad description from the platform layer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GamepadInfo {
    pub id: GamepadId,
    pub vendor: u16,
    pub product: u16,
    pub name: String,
}

/// Recognize the pad family. Vendor ids are USB vendor ids:
/// 0x045e = Microsoft (Xbox), 0x054c = Sony (PlayStation),
/// 0x057e = Nintendo, 0x2dc8/0x20d6/0x28de = common third-party pads.
pub fn recognize_gamepad(info: &GamepadInfo) -> GamepadKind {
    let name = info.name.to_ascii_lowercase();
    match info.vendor {
        0x045e => GamepadKind::Xbox,
        0x054c => GamepadKind::PlayStation,
        _ => {
            if name.contains("xbox") || name.contains("xinput") || name.contains("microsoft") {
                GamepadKind::Xbox
            } else if name.contains("playstation")
                || name.contains("dualshock")
                || name.contains("dualsense")
                || name.contains("sony")
            {
                GamepadKind::PlayStation
            } else {
                GamepadKind::Generic
            }
        },
    }
}

/// A device event from the platform layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceEvent {
    Connected,
    Disconnected,
}

/// One change to the connected pad list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PadChange {
    Added { id: GamepadId, kind: GamepadKind },
    Removed { id: GamepadId, kind: GamepadKind },
}

/// Connected pads and the current input mode.
#[derive(Clone, Debug, Default)]
pub struct InputDevices {
    pads: Vec<(GamepadId, GamepadKind)>,
    mode: Option<InputMode>,
    last_was_touch: bool,
    last_was_pad: bool,
}

impl InputDevices {
    pub fn new() -> Self { Self::default() }

    /// Handle a pad plug-in or unplug. Returns the change to apply to the UI.
    pub fn handle_event(&mut self, info: &GamepadInfo, event: DeviceEvent) -> Option<PadChange> {
        match event {
            DeviceEvent::Connected => {
                let kind = recognize_gamepad(info);
                if self.pads.iter().any(|(id, _)| *id == info.id) {
                    return None;
                }
                self.pads.push((info.id, kind));
                self.pads.sort_by_key(|(id, _)| *id);
                Some(PadChange::Added { id: info.id, kind })
            },
            DeviceEvent::Disconnected => {
                let pos = self.pads.iter().position(|(id, _)| *id == info.id)?;
                let (id, kind) = self.pads.remove(pos);
                // With no pad left, control returns to touch on a phone and to
                // keyboard/mouse on a desktop.
                if self.pads.is_empty() {
                    self.mode = None;
                    self.last_was_pad = false;
                }
                Some(PadChange::Removed { id, kind })
            },
        }
    }

    /// Connected pads in id order.
    pub fn pads(&self) -> &[(GamepadId, GamepadKind)] {
        &self.pads
    }

    pub fn connected_count(&self) -> usize { self.pads.len() }

    pub fn kind_of(&self, id: GamepadId) -> Option<GamepadKind> {
        self.pads
            .iter()
            .find(|(pad, _)| *pad == id)
            .map(|(_, kind)| *kind)
    }

    /// Note the last kind of input that arrived.
    pub fn note_input(&mut self, mode: InputMode) {
        match mode {
            InputMode::Touch => self.last_was_touch = true,
            InputMode::Controller => self.last_was_pad = true,
            InputMode::KeyboardMouse => {},
        }
    }

    /// The touch/controller switch rule:
    /// - a touch while a pad is connected switches to Touch (touch wins while
    ///   the player is touching the screen);
    /// - any pad button or stick input switches back to Controller, and it
    ///   takes the lead again only after a short quiet time on touch (the
    ///   caller passes `touch_quiet` = no touch for SWITCH_QUIET_FRAMES);
    /// - a controller without touch input stays in Controller;
    /// - with no pad connected the rule never picks Controller.
    pub fn resolve_mode(
        &mut self,
        mobile: bool,
        touch_active: bool,
        touch_quiet: bool,
        pad_input: bool,
    ) -> InputMode {
        if pad_input && !self.pads.is_empty() {
            self.last_was_pad = true;
            self.last_was_touch = false;
            self.mode = Some(InputMode::Controller);
            return InputMode::Controller;
        }
        if touch_active && mobile {
            self.last_was_touch = true;
            self.last_was_pad = false;
            self.mode = Some(InputMode::Touch);
            return InputMode::Touch;
        }
        if self.pads.is_empty() {
            let fallback = if mobile { InputMode::Touch } else { InputMode::KeyboardMouse };
            self.mode = Some(fallback);
            return fallback;
        }
        // Pad connected, no new input: keep current mode if it still applies.
        match self.mode {
            Some(InputMode::Touch) if !touch_quiet => InputMode::Touch,
            Some(InputMode::Controller) => InputMode::Controller,
            Some(InputMode::KeyboardMouse) => InputMode::KeyboardMouse,
            _ => {
                // After touch goes quiet, the connected pad takes over on mobile;
                // on desktop keyboard/mouse stays until the pad is used.
                let next = if mobile && touch_quiet {
                    InputMode::Controller
                } else if mobile {
                    InputMode::Touch
                } else {
                    InputMode::KeyboardMouse
                };
                self.mode = Some(next);
                next
            },
        }
    }

    pub fn mode(&self) -> Option<InputMode> { self.mode }
}

/// Touch must be quiet for this many frames before a connected pad takes over.
pub const SWITCH_QUIET_FRAMES: u32 = 15;

#[cfg(test)]
mod tests {
    use super::*;

    fn pad(id: u32, vendor: u16, name: &str) -> GamepadInfo {
        GamepadInfo {
            id,
            vendor,
            product: 0,
            name: name.to_string(),
        }
    }

    #[test]
    fn recognizes_xbox_playstation_and_generic_pads() {
        assert_eq!(recognize_gamepad(&pad(1, 0x045e, "Controller")), GamepadKind::Xbox);
        assert_eq!(recognize_gamepad(&pad(2, 0x054c, "Wireless Controller")), GamepadKind::PlayStation);
        assert_eq!(recognize_gamepad(&pad(3, 0x1234, "8BitDo Pro 2")), GamepadKind::Generic);
        // Vendor unknown or 0: name decides.
        assert_eq!(recognize_gamepad(&pad(4, 0, "Xbox Wireless Controller")), GamepadKind::Xbox);
        assert_eq!(recognize_gamepad(&pad(5, 0, "DualSense Wireless Controller")), GamepadKind::PlayStation);
        assert_eq!(recognize_gamepad(&pad(6, 0, "DualShock 4")), GamepadKind::PlayStation);
        assert_eq!(recognize_gamepad(&pad(7, 0, "Some Gamepad")), GamepadKind::Generic);
        assert_eq!(GamepadKind::Xbox.name(), "xbox");
        assert_eq!(GamepadKind::PlayStation.name(), "playstation");
        assert_eq!(GamepadKind::Generic.name(), "generic");
    }

    #[test]
    fn hot_plug_in_and_out_updates_the_pad_list() {
        let mut devices = InputDevices::new();
        let xbox = pad(1, 0x045e, "Xbox Controller");
        let ps = pad(2, 0x054c, "DualSense");
        assert_eq!(devices.connected_count(), 0);
        assert_eq!(
            devices.handle_event(&xbox, DeviceEvent::Connected),
            Some(PadChange::Added { id: 1, kind: GamepadKind::Xbox })
        );
        // Plugging the same id again is ignored.
        assert_eq!(devices.handle_event(&xbox, DeviceEvent::Connected), None);
        assert_eq!(devices.connected_count(), 1);
        assert_eq!(
            devices.handle_event(&ps, DeviceEvent::Connected),
            Some(PadChange::Added { id: 2, kind: GamepadKind::PlayStation })
        );
        assert_eq!(devices.connected_count(), 2);
        assert_eq!(devices.pads()[0], (1, GamepadKind::Xbox));
        assert_eq!(devices.pads()[1], (2, GamepadKind::PlayStation));
        assert_eq!(devices.kind_of(2), Some(GamepadKind::PlayStation));
        // Unplug the first pad; the second stays.
        assert_eq!(
            devices.handle_event(&xbox, DeviceEvent::Disconnected),
            Some(PadChange::Removed { id: 1, kind: GamepadKind::Xbox })
        );
        assert_eq!(devices.connected_count(), 1);
        assert_eq!(devices.kind_of(1), None);
        // Unknown pad unplug gives no change.
        assert_eq!(devices.handle_event(&xbox, DeviceEvent::Disconnected), None);
        // Unplug the last pad clears controller mode.
        devices.note_input(InputMode::Controller);
        assert_eq!(devices.resolve_mode(true, false, true, true), InputMode::Controller);
        assert!(devices.handle_event(&ps, DeviceEvent::Disconnected).is_some());
        assert_eq!(devices.connected_count(), 0);
        assert_eq!(devices.resolve_mode(true, false, false, true), InputMode::Touch);
        assert_eq!(devices.resolve_mode(false, false, false, true), InputMode::KeyboardMouse);
    }

    #[test]
    fn touch_and_controller_switch_rule() {
        let mut devices = InputDevices::new();
        let xbox = pad(1, 0x045e, "Xbox Controller");
        // A controller with no pad connected cannot take control.
        assert_eq!(devices.resolve_mode(true, false, false, true), InputMode::Touch);
        assert_eq!(devices.resolve_mode(false, false, false, true), InputMode::KeyboardMouse);
        devices.handle_event(&xbox, DeviceEvent::Connected);
        // On a phone with a pad: first pad input selects Controller.
        assert_eq!(devices.resolve_mode(true, false, false, true), InputMode::Controller);
        // A touch switches to Touch.
        assert_eq!(devices.resolve_mode(true, true, false, false), InputMode::Touch);
        // Touch still active: stays Touch even if the pad is connected.
        assert_eq!(devices.resolve_mode(true, true, false, false), InputMode::Touch);
        // After touch goes quiet (quiet frames passed), the pad takes over on mobile.
        assert_eq!(devices.resolve_mode(true, false, true, false), InputMode::Controller);
        // Pad input always wins at once.
        assert_eq!(devices.resolve_mode(true, true, false, true), InputMode::Controller);
        // On desktop, pad input selects Controller; otherwise keyboard/mouse stays.
        let mut desktop = InputDevices::new();
        desktop.handle_event(&xbox, DeviceEvent::Connected);
        assert_eq!(desktop.resolve_mode(false, false, false, false), InputMode::KeyboardMouse);
        assert_eq!(desktop.resolve_mode(false, false, false, true), InputMode::Controller);
        assert_eq!(desktop.resolve_mode(false, true, false, false), InputMode::Controller);
        assert!(SWITCH_QUIET_FRAMES > 0);
    }
}
