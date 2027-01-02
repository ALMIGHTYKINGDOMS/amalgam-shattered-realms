//! On-screen touch controls for Android.
//!
//! Only compiled for Android. Desktop input is unchanged.

use crate::{
    game_input::GameInput,
    render::{
        DynamicModel, Mesh, Renderer, UiBoundLocals, UiDrawer, UiLocals, UiMode, UiTextureBindGroup,
        UiVertex, create_ui_quad,
    },
    window::{AnalogGameInput, Event},
};
use hashbrown::HashMap;
use std::time::Instant;
use vek::*;
use winit::event::{Touch, TouchPhase};

pub const BUTTON_COUNT: usize = 6;
pub const BTN_ATTACK: usize = 0;
pub const BTN_JUMP: usize = 1;
pub const BTN_USE: usize = 2;
pub const BTN_HOTBAR: usize = 3;
pub const BTN_MENU: usize = 4;
pub const BTN_KEYBOARD: usize = 5;

const BUTTON_COLORS: [[f32; 3]; BUTTON_COUNT] = [
    [0.55, 0.18, 0.16], // Attack
    [0.18, 0.50, 0.20], // Jump
    [0.16, 0.32, 0.58], // Use
    [0.55, 0.45, 0.14], // Hotbar picker
    [0.36, 0.36, 0.40], // Menu / Escape
    [0.24, 0.42, 0.46], // Text keyboard
];

const BUTTON_LABELS: [&str; BUTTON_COUNT] = ["ATK", "JMP", "USE", "SLOT", "MENU", "TXT"];

/// Touch control settings, copied from settings.ron each frame.
#[derive(Clone, Copy, Debug)]
pub struct TouchConfig {
    pub button_scale: f32,
    pub stick_scale: f32,
    pub left_handed: bool,
    pub look_sensitivity: f32,
}

impl Default for TouchConfig {
    fn default() -> Self {
        Self {
            button_scale: 1.0,
            stick_scale: 1.0,
            left_handed: false,
            look_sensitivity: 1.0,
        }
    }
}

// Tiny 5x7 pixel font for the touch labels (rows are 5-bit masks).
fn glyph(c: char) -> [u8; 7] {
    match c {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b11111],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
        _ => [0; 7],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyAction {
    Char(char),
    Shift,
    Back,
    Space,
    Enter,
    Close,
}

/// Screen-space layout and state of the touch overlay, in physical pixels.
#[derive(Clone, Debug)]
pub struct TouchVisual {
    pub size: Vec2<f32>,
    pub stick_center: Vec2<f32>,
    pub stick_radius: f32,
    pub stick_offset: Vec2<f32>,
    pub button_centers: [Vec2<f32>; BUTTON_COUNT],
    pub button_radii: [f32; BUTTON_COUNT],
    pub pressed: [bool; BUTTON_COUNT],
    pub keyboard_open: bool,
    pub shift: bool,
    pub slot_picker: bool,
    pub left_handed: bool,
    pub splash: bool,
    /// Crash log from the previous run, shown on a full-screen "share" screen.
    pub crash: Option<String>,
}

impl TouchVisual {
    pub fn new(size: Vec2<f32>, config: TouchConfig) -> Self {
        let m = size.x.min(size.y).max(1.0);
        let btn = m * config.button_scale.clamp(0.6, 1.8);
        let stick_radius = m * 0.15 * config.stick_scale.clamp(0.6, 1.8);
        let mirror = |x: f32| if config.left_handed { size.x - x } else { x };
        let stick_center = Vec2::new(mirror(m * 0.24), size.y - m * 0.24);
        let button_centers = [
            Vec2::new(mirror(size.x - m * 0.21), size.y - m * 0.21), // Attack (large)
            Vec2::new(mirror(size.x - m * 0.21), size.y - m * 0.48), // Jump
            Vec2::new(mirror(size.x - m * 0.46), size.y - m * 0.22), // Use
            Vec2::new(mirror(size.x - m * 0.46), size.y - m * 0.48), // Slot picker
            Vec2::new(mirror(size.x - m * 0.09), m * 0.11),          // Menu
            Vec2::new(mirror(size.x - m * 0.21), m * 0.11),          // Text keyboard
        ];
        let button_radii = [
            btn * 0.10,
            btn * 0.07,
            btn * 0.07,
            btn * 0.07,
            btn * 0.055,
            btn * 0.055,
        ];
        Self {
            size,
            stick_center,
            stick_radius,
            stick_offset: Vec2::zero(),
            button_centers,
            button_radii,
            pressed: [false; BUTTON_COUNT],
            keyboard_open: false,
            shift: false,
            slot_picker: false,
            left_handed: config.left_handed,
            splash: false,
            crash: None,
        }
    }

    fn button_at(&self, pos: Vec2<f32>) -> Option<usize> {
        (0..BUTTON_COUNT).find(|&i| {
            pos.distance(self.button_centers[i]) <= self.button_radii[i] * 1.15
        })
    }

    fn is_stick_area(&self, pos: Vec2<f32>) -> bool {
        let left = pos.x < self.size.x * 0.40 && pos.y > self.size.y * 0.30;
        let right = pos.x > self.size.x * 0.60 && pos.y > self.size.y * 0.30;
        if self.left_handed { right } else { left }
    }

    fn is_hotbar_area(&self, pos: Vec2<f32>) -> bool {
        pos.x > self.size.x * 0.28
            && pos.x < self.size.x * 0.72
            && pos.y > self.size.y * 0.80
    }
}

/// Synthetic mouse event for UI taps (menus and HUD buttons).
#[derive(Clone, Debug)]
pub enum SynthMouse {
    Move(Vec2<f64>),
    Press,
    Release,
    RightPress,
    RightRelease,
}

/// Synthetic text/keyboard action for the on-screen keyboard.
#[derive(Clone, Debug)]
pub enum SynthKey {
    Char(char),
    Backspace,
    Enter,
    Close,
}

pub struct TouchResult {
    pub events: Vec<Event>,
    pub synth_mouse: Vec<SynthMouse>,
    pub synth_keys: Vec<SynthKey>,
}

#[derive(Clone, Copy)]
struct UiTouch {
    last_pos: Vec2<f32>,
    press_pos: Vec2<f32>,
    last_move: Instant,
    moved: bool,
}

pub struct TouchInput {
    visual: TouchVisual,
    config: TouchConfig,
    move_id: Option<u64>,
    move_origin: Vec2<f32>,
    look_id: Option<u64>,
    look_last: Vec2<f32>,
    button_touches: HashMap<u64, usize>,
    ui_touches: HashMap<u64, UiTouch>,
    hotbar_slot: usize,
}

impl TouchInput {
    pub fn new(window_size: Vec2<u32>) -> Self {
        let config = TouchConfig::default();
        Self {
            visual: TouchVisual::new(
                Vec2::new(window_size.x as f32, window_size.y as f32),
                config,
            ),
            config,
            move_id: None,
            move_origin: Vec2::zero(),
            look_id: None,
            look_last: Vec2::zero(),
            button_touches: HashMap::new(),
            ui_touches: HashMap::new(),
            hotbar_slot: 0,
        }
    }

    pub fn visual(&self) -> &TouchVisual { &self.visual }

    /// Show or hide the short resume splash shown while the world reloads.
    pub fn set_splash(&mut self, on: bool) { self.visual.splash = on; }

    /// Show the "last run crashed" screen with the crash log text, or clear it.
    pub fn set_crash(&mut self, text: Option<String>) { self.visual.crash = text; }

    /// Read touch settings. Layout is rebuilt when a value changes.
    pub fn set_config(&mut self, config: TouchConfig) {
        let changed = (self.config.button_scale - config.button_scale).abs() > 0.001
            || (self.config.stick_scale - config.stick_scale).abs() > 0.001
            || self.config.left_handed != config.left_handed;
        self.config = config;
        if changed && self.visual.size.x > 1.0 && self.visual.size.y > 1.0 {
            let old = self.visual.clone();
            let mut fresh = TouchVisual::new(old.size, config);
            fresh.pressed = old.pressed;
            fresh.stick_offset = old.stick_offset;
            fresh.keyboard_open = old.keyboard_open;
            fresh.shift = old.shift;
            fresh.slot_picker = old.slot_picker;
            fresh.splash = old.splash;
            fresh.crash = old.crash;
            self.visual = fresh;
        } else {
            self.visual.left_handed = config.left_handed;
        }
    }

    pub fn handle_touch(
        &mut self,
        touch: Touch,
        window_size: Vec2<u32>,
        ingame: bool,
        pan_sensitivity: u32,
    ) -> TouchResult {
        let size = Vec2::new(window_size.x as f32, window_size.y as f32);
        if self.visual.size != size && size.x > 1.0 && size.y > 1.0 {
            let old = self.visual.clone();
            let mut fresh = TouchVisual::new(size, self.config);
            fresh.pressed = old.pressed;
            fresh.stick_offset = old.stick_offset;
            fresh.keyboard_open = old.keyboard_open;
            fresh.shift = old.shift;
            fresh.slot_picker = old.slot_picker;
            fresh.splash = old.splash;
            fresh.crash = old.crash;
            self.visual = fresh;
        }
        let layout = self.visual.clone();
        let pos = Vec2::new(touch.location.x as f32, touch.location.y as f32);
        let mut result = TouchResult {
            events: Vec::new(),
            synth_mouse: Vec::new(),
            synth_keys: Vec::new(),
        };

        // "Last run crashed" screen: any tap shares the log and closes it.
        if let Some(text) = self.visual.crash.clone() {
            if matches!(touch.phase, TouchPhase::Started) {
                crate::android::share_text(&text);
                let _ = std::fs::remove_file(crate::android::crash_pending_path());
                self.visual.crash = None;
                result.events.push(Event::TouchState(self.visual.clone()));
            }
            return result;
        }

        // On-screen keyboard captures taps on its keys.
        if self.visual.keyboard_open && matches!(touch.phase, TouchPhase::Started) {
            if let Some((action, _, _, _)) = keyboard_keys(size)
                .into_iter()
                .find(|(_, _, min, max)| {
                    pos.x >= min.x && pos.x <= max.x && pos.y >= min.y && pos.y <= max.y
                })
            {
                match action {
                    KeyAction::Shift => self.visual.shift = !self.visual.shift,
                    KeyAction::Back => result.synth_keys.push(SynthKey::Backspace),
                    KeyAction::Enter => result.synth_keys.push(SynthKey::Enter),
                    KeyAction::Close => {
                        self.visual.keyboard_open = false;
                        self.visual.shift = false;
                        result.synth_keys.push(SynthKey::Close);
                    },
                    KeyAction::Space => result.synth_keys.push(SynthKey::Char(' ')),
                    KeyAction::Char(c) => {
                        let ch = if self.visual.shift {
                            c.to_ascii_uppercase()
                        } else {
                            c
                        };
                        result.synth_keys.push(SynthKey::Char(ch));
                        self.visual.shift = false;
                    },
                }
                result.events.push(Event::TouchState(self.visual.clone()));
                return result;
            }
        }

        // Slot picker captures taps on its ten slot buttons.
        if self.visual.slot_picker && matches!(touch.phase, TouchPhase::Started) {
            if let Some(slot) = slot_picker_at(size, pos) {
                self.select_hotbar_slot(slot, &mut result.events);
                self.visual.slot_picker = false;
                result.events.push(Event::TouchState(self.visual.clone()));
                return result;
            }
            self.visual.slot_picker = false;
        }

        match touch.phase {
            TouchPhase::Started => {
                // The text button also works outside gameplay (menus, naming fields).
                if !ingame {
                    if let Some(idx) = layout.button_at(pos)
                        && idx == BTN_KEYBOARD
                    {
                        self.visual.keyboard_open = !self.visual.keyboard_open;
                        if !self.visual.keyboard_open {
                            self.visual.shift = false;
                        }
                        self.visual.pressed[idx] = true;
                        result.events.push(Event::TouchState(self.visual.clone()));
                        return result;
                    }
                }
                if ingame {
                    if let Some(idx) = layout.button_at(pos) {
                        self.button_touches.insert(touch.id, idx);
                        self.press_button(idx, true, &mut result.events);
                        self.visual.pressed[idx] = true;
                    } else if layout.is_stick_area(pos) {
                        self.move_id = Some(touch.id);
                        self.move_origin = pos;
                        self.visual.stick_offset = Vec2::zero();
                        result.events.push(Event::AnalogGameInput(AnalogGameInput::MovementX(0.0)));
                        result.events.push(Event::AnalogGameInput(AnalogGameInput::MovementY(0.0)));
                    } else if self.visual.keyboard_open {
                        // Chat is open: do not turn the camera with taps.
                        let now = Instant::now();
                        self.ui_touches.insert(
                            touch.id,
                            UiTouch {
                                last_pos: pos,
                                press_pos: pos,
                                last_move: now,
                                moved: false,
                            },
                        );
                        result.synth_mouse.push(SynthMouse::Move(Vec2::new(
                            pos.x as f64,
                            pos.y as f64,
                        )));
                        result.synth_mouse.push(SynthMouse::Press);
                    } else if layout.is_hotbar_area(pos) {
                        let now = Instant::now();
                        self.ui_touches.insert(
                            touch.id,
                            UiTouch {
                                last_pos: pos,
                                press_pos: pos,
                                last_move: now,
                                moved: false,
                            },
                        );
                        result.synth_mouse.push(SynthMouse::Move(Vec2::new(
                            pos.x as f64,
                            pos.y as f64,
                        )));
                        result.synth_mouse.push(SynthMouse::Press);
                    } else {
                        self.look_id = Some(touch.id);
                        self.look_last = pos;
                    }
                } else {
                    let now = Instant::now();
                    self.ui_touches.insert(
                        touch.id,
                        UiTouch {
                            last_pos: pos,
                            press_pos: pos,
                            last_move: now,
                            moved: false,
                        },
                    );
                    result
                        .synth_mouse
                        .push(SynthMouse::Move(Vec2::new(pos.x as f64, pos.y as f64)));
                    result.synth_mouse.push(SynthMouse::Press);
                }
            },
            TouchPhase::Moved => {
                if self.move_id == Some(touch.id) {
                    let mut offset = pos - self.move_origin;
                    let len = offset.magnitude();
                    if len > layout.stick_radius {
                        offset *= layout.stick_radius / len;
                    }
                    self.visual.stick_offset = offset;
                    let mut norm = offset / layout.stick_radius;
                    if norm.magnitude() < 0.15 {
                        norm = Vec2::zero();
                    }
                    // Screen y points down; game forward is positive y.
                    result
                        .events
                        .push(Event::AnalogGameInput(AnalogGameInput::MovementX(norm.x)));
                    result
                        .events
                        .push(Event::AnalogGameInput(AnalogGameInput::MovementY(-norm.y)));
                } else if self.look_id == Some(touch.id) {
                    let delta = pos - self.look_last;
                    self.look_last = pos;
                    let sensitivity = pan_sensitivity as f32 / 100.0
                        * 0.5
                        * self.config.look_sensitivity.clamp(0.2, 3.0);
                    result
                        .events
                        .push(Event::CursorPan(Vec2::new(delta.x, delta.y) * sensitivity));
                } else if let Some(ui) = self.ui_touches.get_mut(&touch.id) {
                    ui.last_pos = pos;
                    ui.last_move = Instant::now();
                    if pos.distance(ui.press_pos) > 18.0 {
                        ui.moved = true;
                    }
                    result
                        .synth_mouse
                        .push(SynthMouse::Move(Vec2::new(pos.x as f64, pos.y as f64)));
                }
            },
            TouchPhase::Ended | TouchPhase::Cancelled => {
                if self.move_id == Some(touch.id) {
                    self.move_id = None;
                    self.visual.stick_offset = Vec2::zero();
                    result.events.push(Event::AnalogGameInput(AnalogGameInput::MovementX(0.0)));
                    result.events.push(Event::AnalogGameInput(AnalogGameInput::MovementY(0.0)));
                }
                if self.look_id == Some(touch.id) {
                    self.look_id = None;
                }
                if let Some(idx) = self.button_touches.remove(&touch.id) {
                    self.visual.pressed[idx] = false;
                    self.press_button(idx, false, &mut result.events);
                }
                if let Some(ui) = self.ui_touches.remove(&touch.id) {
                    // Drag an item, hold it still on the target, then let go:
                    // this is the long press that splits a stack.
                    let long_press = touch.phase == TouchPhase::Ended
                        && ui.moved
                        && ui.last_move.elapsed().as_millis() >= 550;
                    result
                        .synth_mouse
                        .push(SynthMouse::Move(Vec2::new(pos.x as f64, pos.y as f64)));
                    if long_press {
                        result.synth_mouse.push(SynthMouse::RightPress);
                        result.synth_mouse.push(SynthMouse::RightRelease);
                    }
                    result.synth_mouse.push(SynthMouse::Release);
                }
            },
        }

        // Keep the overlay in sync with state changes.
        result.events.push(Event::TouchState(self.visual.clone()));
        result
    }

    fn select_hotbar_slot(&mut self, slot_idx: usize, events: &mut Vec<Event>) {
        self.hotbar_slot = slot_idx % 10;
        let slot = match self.hotbar_slot {
            0 => GameInput::Slot1,
            1 => GameInput::Slot2,
            2 => GameInput::Slot3,
            3 => GameInput::Slot4,
            4 => GameInput::Slot5,
            5 => GameInput::Slot6,
            6 => GameInput::Slot7,
            7 => GameInput::Slot8,
            8 => GameInput::Slot9,
            _ => GameInput::Slot10,
        };
        events.push(Event::InputUpdate(slot, true));
        events.push(Event::InputUpdate(slot, false));
    }

    fn press_button(&mut self, idx: usize, state: bool, events: &mut Vec<Event>) {
        match idx {
            BTN_ATTACK => events.push(Event::InputUpdate(GameInput::Primary, state)),
            BTN_JUMP => events.push(Event::InputUpdate(GameInput::Jump, state)),
            BTN_USE => events.push(Event::InputUpdate(GameInput::Interact, state)),
            BTN_HOTBAR if state => {
                self.visual.slot_picker = !self.visual.slot_picker;
            },
            BTN_KEYBOARD if state => {
                self.visual.keyboard_open = !self.visual.keyboard_open;
                if !self.visual.keyboard_open {
                    self.visual.shift = false;
                } else {
                    // Focus the chat input and open the on-screen keyboard.
                    events.push(Event::InputUpdate(GameInput::Chat, true));
                }
            },
            BTN_MENU if state => {
                events.push(Event::InputUpdate(GameInput::Escape, true));
                events.push(Event::InputUpdate(GameInput::Escape, false));
            },
            _ => {},
        }
    }
}

fn keyboard_keys(size: Vec2<f32>) -> Vec<(KeyAction, String, Vec2<f32>, Vec2<f32>)> {
    let margin = size.x * 0.015;
    let gap = margin * 0.45;
    let top = size.y * 0.44;
    let bottom = size.y * 0.995;
    let row_h = (bottom - top) / 4.0 - gap;
    let mut out = Vec::new();
    let width = size.x - margin * 2.0;
    let mut add_row = |y: f32, keys: Vec<(KeyAction, String, f32)>| {
        let total_w: f32 = keys.iter().map(|k| k.2).sum();
        let unit = (width - gap * (keys.len() as f32 - 1.0)) / total_w;
        let mut x = margin;
        for (action, label, weight) in keys {
            let w = unit * weight;
            out.push((
                action,
                label,
                Vec2::new(x, y),
                Vec2::new(x + w, y + row_h),
            ));
            x += w + gap;
        }
    };
    let letter = |c: char| -> (KeyAction, String, f32) {
        (
            KeyAction::Char(c.to_ascii_lowercase()),
            c.to_ascii_uppercase().to_string(),
            1.0,
        )
    };
    for (row_idx, row) in ["QWERTYUIOP", "ASDFGHJKL"].iter().enumerate() {
        let y = top + row_idx as f32 * (row_h + gap);
        add_row(y, row.chars().map(letter).collect());
    }
    let y = top + 2.0 * (row_h + gap);
    let mut row3 = vec![(KeyAction::Shift, "SHIFT".to_owned(), 1.5)];
    row3.extend("ZXCVBNM".chars().map(letter));
    row3.push((KeyAction::Back, "DEL".to_owned(), 1.5));
    add_row(y, row3);
    let y = top + 3.0 * (row_h + gap);
    add_row(
        y,
        vec![
            (KeyAction::Space, "SPACE".to_owned(), 5.0),
            (KeyAction::Enter, "OK".to_owned(), 2.0),
            (KeyAction::Close, "HIDE".to_owned(), 1.8),
        ],
    );
    out
}

fn slot_picker_rects(size: Vec2<f32>) -> Vec<(usize, Vec2<f32>, Vec2<f32>)> {
    let w = size.x * 0.58;
    let x0 = (size.x - w) * 0.5;
    let gap = size.x * 0.008;
    let cell_w = (w - gap * 4.0) / 5.0;
    let cell_h = cell_w * 0.75;
    let y0 = size.y * 0.56;
    let mut out = Vec::new();
    for i in 0..10 {
        let row = i / 5;
        let col = i % 5;
        let x = x0 + col as f32 * (cell_w + gap);
        let y = y0 + row as f32 * (cell_h + gap);
        out.push((i, Vec2::new(x, y), Vec2::new(x + cell_w, y + cell_h)));
    }
    out
}

fn slot_picker_at(size: Vec2<f32>, pos: Vec2<f32>) -> Option<usize> {
    slot_picker_rects(size)
        .into_iter()
        .find(|(_, min, max)| {
            pos.x >= min.x && pos.x <= max.x && pos.y >= min.y && pos.y <= max.y
        })
        .map(|(i, _, _)| i)
}

fn push_pixel_rect(mesh: &mut Mesh<UiVertex>, size: Vec2<f32>, min: Vec2<f32>, max: Vec2<f32>, color: Rgba<f32>) {
    let w = size.x.max(1.0);
    let h = size.y.max(1.0);
    let rect = Aabr {
        min: Vec2::new(min.x / w * 2.0 - 1.0, 1.0 - max.y / h * 2.0),
        max: Vec2::new(max.x / w * 2.0 - 1.0, 1.0 - min.y / h * 2.0),
    };
    mesh.push_quad(create_ui_quad(
        rect,
        Aabr {
            min: Vec2::zero(),
            max: Vec2::zero(),
        },
        color,
        UiMode::Geometry,
    ));
}

fn draw_label(
    mesh: &mut Mesh<UiVertex>,
    size: Vec2<f32>,
    label: &str,
    center: Vec2<f32>,
    px: f32,
    color: Rgba<f32>,
) {
    let cols = (label.len() as f32 * 6.0 - 1.0).max(1.0);
    let width = cols * px;
    let height = 7.0 * px;
    let origin = Vec2::new(center.x - width * 0.5, center.y - height * 0.5);
    for (ci, ch) in label.chars().enumerate() {
        let g = glyph(ch);
        for (row, bits) in g.iter().enumerate() {
            for col in 0..5 {
                if bits & (1 << (4 - col)) != 0 {
                    let p = origin
                        + Vec2::new((ci as f32 * 6.0 + col as f32) * px, row as f32 * px);
                    push_pixel_rect(mesh, size, p, p + Vec2::broadcast(px), color);
                }
            }
        }
    }
}

/// Draws the on-screen controls into the existing HUD UI pass.
pub struct TouchOverlay {
    model: DynamicModel<UiVertex>,
    locals: UiBoundLocals,
    texture: UiTextureBindGroup,
    scissor: Aabr<u16>,
    mesh: Mesh<UiVertex>,
}

impl TouchOverlay {
    pub fn new(renderer: &mut Renderer, visual: &TouchVisual) -> Self {
        let resolution = renderer.resolution();
        let texture = {
            let tex = renderer.create_dynamic_texture(Vec2::new(1, 1));
            renderer.ui_bind_texture(&tex)
        };
        let mut overlay = Self {
            model: renderer.create_dynamic_model(256),
            locals: renderer.create_ui_bound_locals(&[UiLocals::default()]),
            texture,
            scissor: Aabr {
                min: Vec2::zero(),
                max: Vec2::new(resolution.x as u16, resolution.y as u16),
            },
            mesh: Mesh::new(),
        };
        overlay.update(renderer, visual);
        overlay
    }

    pub fn update(&mut self, renderer: &mut Renderer, visual: &TouchVisual) {
        let resolution = renderer.resolution();
        self.scissor = Aabr {
            min: Vec2::zero(),
            max: Vec2::new(resolution.x as u16, resolution.y as u16),
        };
        let size = Vec2::new(resolution.x as f32, resolution.y as f32);
        let mut mesh = Mesh::new();
        if visual.size.x < 1.0 || visual.size.y < 1.0 {
            self.mesh = mesh;
            return;
        }

        // "Last run crashed" screen: dark cover, tap anywhere to share the log.
        if visual.crash.is_some() {
            push_pixel_rect(
                &mut mesh,
                size,
                Vec2::zero(),
                size,
                Rgba::new(0.10, 0.03, 0.03, 0.96),
            );
            let px = (size.x.min(size.y) * 0.011).max(2.0);
            draw_label(
                &mut mesh,
                size,
                "LAST RUN CRASHED",
                Vec2::new(size.x * 0.5, size.y * 0.40),
                px,
                Rgba::new(1.0, 0.85, 0.70, 0.98),
            );
            draw_label(
                &mut mesh,
                size,
                "TAP TO SEND THE LOG",
                Vec2::new(size.x * 0.5, size.y * 0.50),
                px * 0.6,
                Rgba::new(0.95, 0.95, 0.95, 0.95),
            );
            draw_label(
                &mut mesh,
                size,
                "THEN PLAY NORMALLY",
                Vec2::new(size.x * 0.5, size.y * 0.57),
                px * 0.45,
                Rgba::new(0.80, 0.80, 0.85, 0.90),
            );
            if self.model.len() < mesh.vertices().len() {
                self.model = renderer.create_dynamic_model(mesh.vertices().len() * 2);
            }
            renderer.update_model(&self.model, &mesh, 0);
            self.mesh = mesh;
            return;
        }

        // Short resume splash: dark cover with a centred message.
        if visual.splash {
            push_pixel_rect(
                &mut mesh,
                size,
                Vec2::zero(),
                size,
                Rgba::new(0.04, 0.05, 0.08, 0.92),
            );
            let px = (size.x.min(size.y) * 0.011).max(2.0);
            draw_label(
                &mut mesh,
                size,
                "LOADING WORLD",
                Vec2::new(size.x * 0.5, size.y * 0.46),
                px,
                Rgba::new(0.95, 0.90, 0.75, 0.98),
            );
            draw_label(
                &mut mesh,
                size,
                "PLEASE WAIT",
                Vec2::new(size.x * 0.5, size.y * 0.54),
                px * 0.55,
                Rgba::new(0.80, 0.80, 0.85, 0.90),
            );
            if self.model.len() < mesh.vertices().len() {
                self.model = renderer.create_dynamic_model(mesh.vertices().len() * 2);
            }
            renderer.update_model(&self.model, &mesh, 0);
            self.mesh = mesh;
            return;
        }

        // Joystick base and knob.
        let base_half = Vec2::broadcast(visual.stick_radius);
        let c = visual.stick_center;
        push_pixel_rect(
            &mut mesh,
            size,
            c - base_half,
            c + base_half,
            Rgba::new(0.45, 0.55, 0.75, 0.22),
        );
        let knob_c = c + visual.stick_offset;
        let knob_half = Vec2::broadcast(visual.stick_radius * 0.42);
        push_pixel_rect(
            &mut mesh,
            size,
            knob_c - knob_half,
            knob_c + knob_half,
            Rgba::new(0.75, 0.85, 1.0, 0.55),
        );

        // On-screen buttons.
        for i in 0..BUTTON_COUNT {
            let r = visual.button_radii[i];
            let center = visual.button_centers[i];
            let rgb = BUTTON_COLORS[i];
            let alpha = if visual.pressed[i] { 0.72 } else { 0.42 };
            push_pixel_rect(
                &mut mesh,
                size,
                center - Vec2::broadcast(r),
                center + Vec2::broadcast(r),
                Rgba::new(rgb[0], rgb[1], rgb[2], alpha),
            );
            let label = BUTTON_LABELS[i];
            let cols = (label.len() as f32 * 6.0 - 1.0).max(1.0);
            let px = (r * 1.45 / cols).min(r * 0.16).max(1.0);
            draw_label(
                &mut mesh,
                size,
                label,
                center,
                px,
                Rgba::new(1.0, 0.98, 0.92, 0.90),
            );
        }

        // Hotbar slot picker.
        if visual.slot_picker {
            for (i, min, max) in slot_picker_rects(size) {
                push_pixel_rect(&mut mesh, size, min, max, Rgba::new(0.10, 0.10, 0.14, 0.82));
                let border = size.x.min(size.y) * 0.004;
                let c = (min + max) * 0.5;
                let dim = max - min;
                for (bmin, bmax) in [
                    (min, Vec2::new(max.x, min.y + border)),
                    (Vec2::new(min.x, max.y - border), max),
                    (min, Vec2::new(min.x + border, max.y)),
                    (Vec2::new(max.x - border, min.y), max),
                ] {
                    push_pixel_rect(&mut mesh, size, bmin, bmax, Rgba::new(0.85, 0.78, 0.45, 0.9));
                }
                let label = format!("{}", i + 1);
                let px = (dim.x * 0.45 / (label.len() as f32 * 6.0)).min(dim.y * 0.55 / 7.0);
                draw_label(
                    &mut mesh,
                    size,
                    &label,
                    c,
                    px.max(2.0),
                    Rgba::new(1.0, 0.98, 0.92, 0.95),
                );
            }
        }

        // On-screen keyboard.
        if visual.keyboard_open {
            for (action, label, min, max) in keyboard_keys(size) {
                let active = matches!(action, KeyAction::Shift) && visual.shift;
                let color = if active {
                    Rgba::new(0.45, 0.62, 0.36, 0.92)
                } else if matches!(action, KeyAction::Close) {
                    Rgba::new(0.50, 0.22, 0.22, 0.88)
                } else if matches!(action, KeyAction::Enter) {
                    Rgba::new(0.22, 0.42, 0.52, 0.88)
                } else {
                    Rgba::new(0.14, 0.14, 0.18, 0.88)
                };
                push_pixel_rect(&mut mesh, size, min, max, color);
                let border = size.x.min(size.y) * 0.003;
                push_pixel_rect(
                    &mut mesh,
                    size,
                    Vec2::new(min.x, max.y - border),
                    max,
                    Rgba::new(0.55, 0.55, 0.62, 0.9),
                );
                let dim = max - min;
                let center = (min + max) * 0.5;
                let px = (dim.x * 0.78 / (label.len() as f32 * 6.0 - 1.0).max(1.0))
                    .min(dim.y * 0.50 / 7.0)
                    .max(1.5);
                draw_label(
                    &mut mesh,
                    size,
                    &label,
                    center,
                    px,
                    Rgba::new(1.0, 0.98, 0.92, 0.95),
                );
            }
        }

        if self.model.len() < mesh.vertices().len() {
            self.model = renderer.create_dynamic_model(mesh.vertices().len() * 2);
        }
        renderer.update_model(&self.model, &mesh, 0);
        self.mesh = mesh;
    }

    pub fn render<'pass, 'data: 'pass>(&'data self, drawer: &mut UiDrawer<'_, 'pass>) {
        if self.mesh.vertices().is_empty() {
            return;
        }
        let mut drawer = drawer.prepare(&self.locals, &self.model, self.scissor);
        drawer.draw(&self.texture, 0..self.mesh.vertices().len() as u32);
    }
}
