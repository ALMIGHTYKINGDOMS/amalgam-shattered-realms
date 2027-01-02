//! On-screen touch controls for Android.
//!
//! Only compiled for Android. Desktop input is unchanged.
//!
//! The layout maths lives in `crate::hud_layout`, which is tested on desktop.
//! Everything here draws and maps touches using that layout, so every button
//! stays inside the window safe area and at least 48 dp wide.

use crate::{
    game_input::GameInput,
    hud_layout::{
        BTN_ATTACK, BTN_BAG, BTN_BLOCK, BTN_COUNT, BTN_DROP, BTN_JUMP, BTN_KEYBOARD, BTN_MAP,
        BTN_MENU, BTN_QUESTS, BTN_SLOT, BTN_SNEAK, BTN_USE, BUTTON_LABELS, HudLayout, Insets,
        KeyKind, LayoutConfig,
    },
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

const BUTTON_COLORS: [[f32; 3]; BTN_COUNT] = [
    [0.55, 0.18, 0.16], // Attack
    [0.18, 0.50, 0.20], // Jump
    [0.16, 0.32, 0.58], // Use
    [0.55, 0.45, 0.14], // Hotbar picker
    [0.42, 0.30, 0.48], // Bag
    [0.36, 0.36, 0.40], // Menu / Escape
    [0.24, 0.42, 0.46], // Text keyboard / chat
    [0.30, 0.26, 0.40], // Sneak
    [0.50, 0.30, 0.16], // Drop
    [0.50, 0.22, 0.30], // Block (separate from sneak)
    [0.16, 0.42, 0.46], // Map
    [0.40, 0.36, 0.18], // Quests
];

/// Touch control settings, copied from settings.ron each frame.
#[derive(Clone, Copy, Debug)]
pub struct TouchConfig {
    pub button_scale: f32,
    pub stick_scale: f32,
    pub left_handed: bool,
    pub look_sensitivity: f32,
    pub hud_scale: f32,
    pub hide_hud: bool,
}

impl Default for TouchConfig {
    fn default() -> Self {
        Self {
            button_scale: 1.0,
            stick_scale: 1.0,
            left_handed: false,
            look_sensitivity: 1.0,
            hud_scale: 1.0,
            hide_hud: false,
        }
    }
}

/// State of one start-up check.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum CheckState {
    #[default]
    Pending,
    Ok,
    Failed,
}

/// Start-up readiness checks shown on the loading screen. The world is not
/// entered until all four pass.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct StartupChecks {
    pub settings: CheckState,
    pub graphics: CheckState,
    pub assets: CheckState,
    pub save: CheckState,
}

impl Default for StartupChecks {
    fn default() -> Self {
        Self {
            settings: CheckState::Pending,
            graphics: CheckState::Pending,
            assets: CheckState::Pending,
            save: CheckState::Pending,
        }
    }
}

impl StartupChecks {
    pub const NAMES: [&'static str; 4] = ["SETTINGS", "GRAPHICS", "ASSETS", "SAVE FOLDER"];

    pub fn states(&self) -> [CheckState; 4] {
        [self.settings, self.graphics, self.assets, self.save]
    }

    pub fn all_ok(&self) -> bool { self.states().iter().all(|s| *s == CheckState::Ok) }

    /// Name of the first check that failed, or of the first one not yet done.
    pub fn first_failed(&self) -> Option<&'static str> {
        self.states()
            .iter()
            .zip(Self::NAMES.iter())
            .find(|(s, _)| **s == CheckState::Failed)
            .map(|(_, name)| *name)
    }
}

/// Per-frame world data for the phone HUD (bars, compass, readout).
#[derive(Clone, Debug)]
pub struct PhoneHud {
    pub in_world: bool,
    pub health: f32,
    pub energy: f32,
    pub xp: f32,
    /// Camera yaw in radians (0 = north).
    pub yaw: f32,
    pub fps: u32,
    pub quality: &'static str,
    pub show_readout: bool,
}

impl Default for PhoneHud {
    fn default() -> Self {
        Self {
            in_world: false,
            health: 1.0,
            energy: 1.0,
            xp: 0.0,
            yaw: 0.0,
            fps: 0,
            quality: "",
            show_readout: true,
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
        ':' => [0b00000, 0b00100, 0b00000, 0b00000, 0b00000, 0b00100, 0b00000],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00110, 0b00110],
        '!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100],
        _ => [0; 7],
    }
}

/// Screen-space layout and state of the touch overlay, in physical pixels.
#[derive(Clone, Debug)]
pub struct TouchVisual {
    pub layout: HudLayout,
    pub stick_offset: Vec2<f32>,
    pub pressed: [bool; BTN_COUNT],
    pub keyboard_open: bool,
    pub shift: bool,
    pub slot_picker: bool,
    pub splash: bool,
    pub hide_hud: bool,
    /// Crash log from the previous run, shown on a full-screen "share" screen.
    pub crash: Option<String>,
    /// Start-up checks shown on the loading screen.
    pub checks: StartupChecks,
    /// Short highlight on the block under the crosshair after a tap.
    pub highlight_until: Option<Instant>,
    /// Touch keybinds editor page is open.
    pub keybinds_open: bool,
    /// Spots shown on the keybinds editor page.
    pub keybinds_spots: Vec<crate::phone_pages::KeybindSpot>,
    /// Selected spot on the keybinds editor page.
    pub keybinds_selected: usize,
    /// True while a physical controller is connected (on-screen controls hide).
    pub pad_connected: bool,
    /// Bit mask of pad buttons held now, for the Controller tab pad picture.
    pub pad_pressed: u32,
    /// Name of the connected pad, shown on the Controller tab.
    pub pad_name: String,
    /// Keybinds editor shows the Controller tab instead of the Touch tab.
    pub keybinds_tab_controller: bool,
    /// Selected row on the Controller tab (0..12).
    pub pad_selected: usize,
    /// Phone pad mapping, dead zones and look inversion.
    pub pad: crate::phone_pages::PadSettings,
}

impl TouchVisual {
    fn new(size: Vec2<f32>, insets: Insets, density: f32, config: TouchConfig) -> Self {
        let layout = HudLayout::from_config(size, insets, density, config);
        Self {
            layout,
            stick_offset: Vec2::zero(),
            pressed: [false; BTN_COUNT],
            keyboard_open: false,
            shift: false,
            slot_picker: false,
            splash: false,
            hide_hud: config.hide_hud,
            crash: None,
            checks: StartupChecks::default(),
            highlight_until: None,
            keybinds_open: false,
            keybinds_spots: crate::phone_pages::default_keybinds(),
            keybinds_selected: 0,
            pad_connected: false,
            pad_pressed: 0,
            pad_name: String::new(),
            keybinds_tab_controller: false,
            pad_selected: 0,
            pad: crate::phone_pages::PadSettings::default(),
        }
    }
}

impl HudLayout {
    fn from_config(size: Vec2<f32>, insets: Insets, density: f32, config: TouchConfig) -> Self {
        crate::hud_layout::compute_layout(
            size,
            insets,
            LayoutConfig {
                density,
                button_scale: config.button_scale,
                stick_scale: config.stick_scale,
                hud_scale: config.hud_scale,
                left_handed: config.left_handed,
            },
        )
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

#[derive(Clone, Copy)]
struct Metrics {
    size: Vec2<u32>,
    insets: Insets,
    density: f32,
}

pub struct TouchInput {
    visual: TouchVisual,
    config: TouchConfig,
    metrics: Metrics,
    move_id: Option<u64>,
    move_origin: Vec2<f32>,
    look_id: Option<u64>,
    look_last: Vec2<f32>,
    button_touches: HashMap<u64, usize>,
    ui_touches: HashMap<u64, UiTouch>,
    hotbar_slot: usize,
    world: String,
    kb_drag: Option<(usize, crate::phone_pages::DragMode, Vec2<f32>)>,
    hud_scale: Option<f32>,
}

impl TouchInput {
    pub fn new(window_size: Vec2<u32>) -> Self {
        let config = TouchConfig::default();
        let metrics = Metrics {
            size: window_size,
            insets: Insets::default(),
            density: 2.0,
        };
        let visual = TouchVisual::new(
            Vec2::new(window_size.x as f32, window_size.y as f32),
            metrics.insets,
            metrics.density,
            config,
        );
        Self {
            visual,
            config,
            metrics,
            move_id: None,
            move_origin: Vec2::zero(),
            look_id: None,
            look_last: Vec2::zero(),
            button_touches: HashMap::new(),
            ui_touches: HashMap::new(),
            hotbar_slot: 0,
            world: String::new(),
            kb_drag: None,
            hud_scale: None,
        }
    }

    pub fn visual(&self) -> &TouchVisual { &self.visual }

    /// Close the on-screen keyboard (Done key or the system Back key).
    /// Returns true when it was open.
    pub fn close_keyboard(&mut self) -> bool {
        if self.visual.keyboard_open {
            self.visual.keyboard_open = false;
            self.visual.shift = false;
            true
        } else {
            false
        }
    }

    /// Show or hide the short resume splash shown while the world reloads.
    pub fn set_splash(&mut self, on: bool) { self.visual.splash = on; }

    /// Show the "last run crashed" screen with the crash log text, or clear it.
    pub fn set_crash(&mut self, text: Option<String>) { self.visual.crash = text; }

    /// Update the start-up check lines on the loading screen.
    pub fn set_checks(&mut self, checks: StartupChecks) { self.visual.checks = checks; }

    pub fn open_keyboard(&mut self) {
        self.visual.keyboard_open = true;
        self.visual.shift = false;
    }

    pub fn set_world(&mut self, world: &str) {
        self.world = world.to_owned();
        // Fresh install: save the default touch layout for this world so the
        // phone starts from the s11 defaults.
        let dir = self.keybind_dir();
        let key = self.world_key();
        crate::phone_pages::ensure_default_keybinds(&dir, &key);
        self.visual.keybinds_spots = self.saved_keybinds();
        self.hud_scale = Some(crate::phone_pages::load_hud_scale(&self.keybind_dir(), &self.world_key()));
        self.rebuild();
    }

    /// Per-world HUD scale (0.8..1.3). Returns the saved scale or the global one.
    pub fn hud_scale(&self) -> f32 {
        self.hud_scale.unwrap_or(self.config.hud_scale).clamp(0.8, 1.3)
    }

    /// Set and save the HUD scale for the current world.
    pub fn set_hud_scale(&mut self, scale: f32) {
        let scale = crate::phone_pages::clamp_hud_scale(scale);
        self.hud_scale = Some(scale);
        if !self.world.is_empty() {
            let _ = crate::phone_pages::save_hud_scale(&self.keybind_dir(), &self.world_key(), scale);
        }
        self.rebuild();
    }

    /// Hide the touch controls while a pad is connected, and show them again
    /// when it disconnects.
    pub fn set_controller_connected(&mut self, connected: bool) {
        self.visual.pad_connected = connected;
        if !connected {
            self.visual.pad_pressed = 0;
            self.visual.pad_name.clear();
        }
    }

    /// Update the Controller tab pad picture: connected flag, pressed mask and
    /// the connected pad name.
    pub fn set_pad_state(&mut self, connected: bool, pressed_mask: u32, name: &str) {
        self.visual.pad_connected = connected;
        self.visual.pad_pressed = if connected { pressed_mask } else { 0 };
        if connected {
            self.visual.pad_name = name.to_owned();
        } else {
            self.visual.pad_name.clear();
        }
    }

    pub fn world_key(&self) -> String { self.world.clone() }

    fn keybind_dir(&self) -> std::path::PathBuf {
        common_base::userdata_dir().join("amalgam")
    }

    fn saved_keybinds(&self) -> Vec<crate::phone_pages::KeybindSpot> {
        crate::phone_pages::load_keybinds(&self.keybind_dir(), &self.world_key())
    }

    /// Open the touch keybinds editor page with this world's saved layout.
    pub fn open_keybinds(&mut self) {
        self.visual.keybinds_spots = self.saved_keybinds();
        self.visual.keybinds_open = true;
        self.visual.keybinds_selected = 0;
        self.visual.pad = crate::phone_pages::PadSettings::load(&self.keybind_dir());
        self.visual.keybinds_tab_controller = false;
        self.visual.pad_selected = 0;
        self.visual.keyboard_open = false;
        self.kb_drag = None;
    }

    pub fn keybinds_open(&self) -> bool { self.visual.keybinds_open }

    /// Update the window metrics (size, safe-area insets, density) and rebuild
    /// the layout when anything changed.
    pub fn set_layout_metrics(&mut self, size: Vec2<u32>, insets: Insets, density: f32) {
        let density = density.clamp(0.5, 5.0);
        let changed = self.metrics.size != size
            || (self.metrics.insets.left - insets.left).abs() > 0.5
            || (self.metrics.insets.top - insets.top).abs() > 0.5
            || (self.metrics.insets.right - insets.right).abs() > 0.5
            || (self.metrics.insets.bottom - insets.bottom).abs() > 0.5
            || (self.metrics.density - density).abs() > 0.001;
        self.metrics = Metrics {
            size,
            insets,
            density,
        };
        if changed {
            self.rebuild();
        }
    }

    /// Read touch settings. Layout is rebuilt when a value changes.
    pub fn set_config(&mut self, config: TouchConfig) {
        let changed = (self.config.button_scale - config.button_scale).abs() > 0.001
            || (self.config.stick_scale - config.stick_scale).abs() > 0.001
            || (self.config.hud_scale - config.hud_scale).abs() > 0.001
            || self.config.left_handed != config.left_handed;
        self.config = config;
        if changed {
            self.rebuild();
        } else {
            self.visual.hide_hud = config.hide_hud;
        }
    }

    fn rebuild(&mut self) {
        if self.metrics.size.x == 0 || self.metrics.size.y == 0 {
            return;
        }
        let old = self.visual.clone();
        let mut cfg = self.config;
        cfg.hud_scale = self.hud_scale.unwrap_or(cfg.hud_scale).clamp(0.8, 1.3);
        let mut fresh = TouchVisual::new(
            Vec2::new(self.metrics.size.x as f32, self.metrics.size.y as f32),
            self.metrics.insets,
            self.metrics.density,
            cfg,
        );
        fresh.stick_offset = old.stick_offset;
        fresh.keyboard_open = old.keyboard_open;
        fresh.shift = old.shift;
        fresh.slot_picker = old.slot_picker;
        fresh.splash = old.splash;
        fresh.crash = old.crash;
        fresh.checks = old.checks;
        fresh.highlight_until = old.highlight_until;
        fresh.keybinds_open = old.keybinds_open;
        fresh.keybinds_spots = old.keybinds_spots;
        fresh.keybinds_selected = old.keybinds_selected;
        fresh.pad_connected = old.pad_connected;
        fresh.pad_pressed = old.pad_pressed;
        fresh.pad_name = old.pad_name;
        fresh.keybinds_tab_controller = old.keybinds_tab_controller;
        fresh.pad_selected = old.pad_selected;
        fresh.pad = old.pad;
        self.visual = fresh;
        self.apply_keybinds();
    }

    /// Move and resize the live HUD buttons and stick from the keybinds layout.
    fn apply_keybinds(&mut self) {
        use crate::phone_pages::TouchControl;
        let layout = &mut self.visual.layout;
        let size = layout.size;
        let d = layout.density.max(0.5);
        if size.x < 1.0 || size.y < 1.0 {
            return;
        }
        let safe = layout.safe;
        let spots = self.visual.keybinds_spots.clone();
        for spot in spots {
            let half = (spot.size * size.x * 0.5).max(24.0 * d);
            let cx = (spot.x * size.x).clamp(safe.min.x + half, safe.max.x - half);
            let cy = (spot.y * size.y).clamp(safe.min.y + half, safe.max.y - half);
            match spot.control {
                TouchControl::MoveStick => {
                    layout.stick_center = Vec2::new(cx, cy);
                    layout.stick_radius = half.clamp(30.0 * d, 120.0 * d);
                },
                TouchControl::Jump => {
                    layout.button_centers[crate::hud_layout::BTN_JUMP] = Vec2::new(cx, cy);
                    layout.button_radii[crate::hud_layout::BTN_JUMP] = half.clamp(24.0 * d, 80.0 * d);
                },
                TouchControl::Attack => {
                    layout.button_centers[crate::hud_layout::BTN_ATTACK] = Vec2::new(cx, cy);
                    layout.button_radii[crate::hud_layout::BTN_ATTACK] = half.clamp(24.0 * d, 80.0 * d);
                },
                TouchControl::Use => {
                    layout.button_centers[crate::hud_layout::BTN_USE] = Vec2::new(cx, cy);
                    layout.button_radii[crate::hud_layout::BTN_USE] = half.clamp(24.0 * d, 80.0 * d);
                },
                TouchControl::Block => {
                    layout.button_centers[crate::hud_layout::BTN_BLOCK] = Vec2::new(cx, cy);
                    layout.button_radii[crate::hud_layout::BTN_BLOCK] = half.clamp(24.0 * d, 80.0 * d);
                },
                TouchControl::Inventory => {
                    layout.button_centers[crate::hud_layout::BTN_BAG] = Vec2::new(cx, cy);
                    layout.button_radii[crate::hud_layout::BTN_BAG] = half.clamp(24.0 * d, 80.0 * d);
                },
                TouchControl::Chat => {
                    layout.button_centers[crate::hud_layout::BTN_KEYBOARD] = Vec2::new(cx, cy);
                    layout.button_radii[crate::hud_layout::BTN_KEYBOARD] = half.clamp(24.0 * d, 80.0 * d);
                },
                TouchControl::Pause => {
                    layout.button_centers[crate::hud_layout::BTN_MENU] = Vec2::new(cx, cy);
                    layout.button_radii[crate::hud_layout::BTN_MENU] = half.clamp(24.0 * d, 80.0 * d);
                },
                TouchControl::Map => {
                    layout.button_centers[crate::hud_layout::BTN_MAP] = Vec2::new(cx, cy);
                    layout.button_radii[crate::hud_layout::BTN_MAP] = half.clamp(24.0 * d, 80.0 * d);
                }
                TouchControl::Quests => {
                    layout.button_centers[crate::hud_layout::BTN_QUESTS] = Vec2::new(cx, cy);
                    layout.button_radii[crate::hud_layout::BTN_QUESTS] = half.clamp(24.0 * d, 80.0 * d);
                }
            }
        }
    }

    fn keybind_ui(size: Vec2<f32>) -> (crate::hud_layout::Rect, [crate::hud_layout::Rect; 3], Vec<crate::hud_layout::Rect>) {
        use crate::hud_layout::Rect;
        let h = size.y * 0.86;
        let w = h * 9.0 / 16.0;
        let diagram = Rect::new(size.x * 0.03, size.y * 0.07, size.x * 0.03 + w, size.y * 0.07 + h);
        let panel_x = diagram.max.x + size.x * 0.02;
        let panel_w = (size.x - panel_x - size.x * 0.02).max(120.0);
        let btn_y = size.y * 0.84;
        let btn_h = size.y * 0.10;
        let gap = panel_w * 0.02;
        let bw = (panel_w - gap * 2.0) / 3.0;
        let btns = [
            Rect::new(panel_x, btn_y, panel_x + bw, btn_y + btn_h),
            Rect::new(panel_x + bw + gap, btn_y, panel_x + 2.0 * bw + gap, btn_y + btn_h),
            Rect::new(panel_x + 2.0 * (bw + gap), btn_y, panel_x + panel_w, btn_y + btn_h),
        ];
        let mut list = Vec::new();
        let top = size.y * 0.19;
        let row_h = ((btn_y - top) / 5.0 - 4.0).max(20.0);
        let col_w = (panel_w - gap) / 2.0;
        for i in 0..10 {
            let col = i / 5;
            let row = i % 5;
            let x = panel_x + col as f32 * (col_w + gap);
            let y = top + row as f32 * (row_h + 4.0);
            list.push(Rect::new(x, y, x + col_w, y + row_h));
        }
        (diagram, btns, list)
    }

    /// Controller tab rows (s11): 14 rows in two columns of seven on the
    /// right, so the left side is free for the pad picture.
    fn pad_row_rects(size: Vec2<f32>) -> Vec<crate::hud_layout::Rect> {
        use crate::hud_layout::Rect;
        let h = size.y * 0.86;
        let w = h * 9.0 / 16.0;
        let panel_x = (size.x * 0.03 + w).min(size.x * 0.45) + size.x * 0.02;
        let panel_w = (size.x - panel_x - size.x * 0.03).max(120.0);
        let top = size.y * 0.17;
        let bottom = size.y * 0.82;
        let gap = 4.0f32;
        let row_h = ((bottom - top) / 7.0 - gap).max(18.0);
        let col_w = (panel_w - gap) / 2.0;
        let mut out = Vec::new();
        for i in 0..14 {
            let col = i / 7;
            let row = i % 7;
            let x = panel_x + col as f32 * (col_w + gap);
            let y = top + row as f32 * (row_h + gap);
            out.push(Rect::new(x, y, x + col_w, y + row_h));
        }
        out
    }

    /// Area of the pad picture on the Controller tab (left side).
    fn pad_picture_rect(size: Vec2<f32>) -> crate::hud_layout::Rect {
        use crate::hud_layout::Rect;
        let h = size.y * 0.86;
        let w = h * 9.0 / 16.0;
        let right = (size.x * 0.03 + w).min(size.x * 0.45);
        Rect::new(size.x * 0.03, size.y * 0.17, right, size.y * 0.82)
    }

    fn handle_keybinds_touch(&mut self, touch: Touch, size: Vec2<f32>, result: &mut TouchResult) {
        use crate::phone_pages::{DragMode, TouchControl};
        let pos = Vec2::new(touch.location.x as f32, touch.location.y as f32);
        let (diagram, btns, list) = Self::keybind_ui(size);
        let tab_rect = crate::hud_layout::Rect::new(size.x * 0.55, size.y * 0.02, size.x * 0.97, size.y * 0.11);
        let pad_rows = Self::pad_row_rects(size);
        match touch.phase {
            TouchPhase::Started => {
                if btns[0].contains(pos) {
                    if self.visual.keybinds_tab_controller {
                        self.visual.pad = crate::phone_pages::PadSettings::default();
                    } else {
                        self.visual.keybinds_spots = crate::phone_pages::default_keybinds();
                        self.visual.keybinds_selected = 0;
                    }
                    self.rebuild();
                } else if btns[1].contains(pos) {
                    if self.visual.keybinds_tab_controller {
                        let _ = self.visual.pad.save(&self.keybind_dir());
                    } else {
                        let _ = crate::phone_pages::save_keybinds(
                            &self.keybind_dir(),
                            &self.world_key(),
                            &self.visual.keybinds_spots,
                        );
                    }
                } else if btns[2].contains(pos) {
                    self.visual.keybinds_open = false;
                    self.kb_drag = None;
                } else if tab_rect.contains(pos) {
                    self.visual.keybinds_tab_controller = !self.visual.keybinds_tab_controller;
                    self.kb_drag = None;
                } else if self.visual.keybinds_tab_controller {
                    if let Some(i) = pad_rows.iter().position(|r| r.contains(pos)) {
                        self.visual.pad_selected = i;
                        use crate::phone_pages::PadAction;
                        match i {
                            0..=8 => self.visual.pad.cycle_button(PadAction::ALL[i], true),
                            9 => self.visual.pad.deadzone = (self.visual.pad.deadzone + 0.05).clamp(0.05, 0.50),
                            10 => self.visual.pad.look_deadzone = (self.visual.pad.look_deadzone + 0.02).clamp(0.02, 0.40),
                            11 => self.visual.pad.move_sensitivity = crate::phone_pages::step_pad_sensitivity(self.visual.pad.move_sensitivity),
                            12 => self.visual.pad.look_sensitivity = crate::phone_pages::step_pad_sensitivity(self.visual.pad.look_sensitivity),
                            _ => self.visual.pad.invert_look = !self.visual.pad.invert_look,
                        }
                    }
                } else if let Some(i) = list.iter().position(|r| r.contains(pos)) {
                    self.visual.keybinds_selected = i;
                } else if diagram.contains(pos) {
                    let spots = self.visual.keybinds_spots.clone();
                    let mut hit = None;
                    for (i, s) in spots.iter().enumerate().rev() {
                        let w = s.size * diagram.width();
                        let c = Vec2::new(diagram.min.x + s.x * diagram.width(), diagram.min.y + s.y * diagram.height());
                        let half = w * 0.5;
                        if (pos.x - c.x).abs() <= half && (pos.y - c.y).abs() <= half {
                            let corner = pos.x > c.x + half * 0.45 && pos.y > c.y + half * 0.45;
                            hit = Some((i, if corner { DragMode::Resize } else { DragMode::Move }));
                            break;
                        }
                    }
                    if let Some((i, mode)) = hit {
                        self.visual.keybinds_selected = i;
                        self.kb_drag = Some((i, mode, pos));
                    }
                }
                result.events.push(Event::TouchState(self.visual.clone()));
            },
            TouchPhase::Moved => {
                if let Some((idx, mode, last)) = self.kb_drag {
                    let delta = pos - last;
                    let dx = delta.x / diagram.width().max(1.0);
                    let dy = delta.y / diagram.height().max(1.0);
                    let mut spots = self.visual.keybinds_spots.clone();
                    crate::phone_pages::drag_spot(&mut spots, idx, dx, dy, mode);
                    self.visual.keybinds_spots = spots;
                    self.kb_drag = Some((idx, mode, pos));
                    self.rebuild();
                    result.events.push(Event::TouchState(self.visual.clone()));
                }
            },
            TouchPhase::Ended | TouchPhase::Cancelled => {
                if self.kb_drag.take().is_some() {
                    let _ = TouchControl::ALL;
                    self.rebuild();
                    result.events.push(Event::TouchState(self.visual.clone()));
                }
            },
        }
    }

    pub fn handle_touch(
        &mut self,
        touch: Touch,
        window_size: Vec2<u32>,
        ingame: bool,
        pan_sensitivity: u32,
    ) -> TouchResult {
        if self.metrics.size != window_size {
            self.metrics.size = window_size;
            self.rebuild();
        }
        let size = Vec2::new(window_size.x as f32, window_size.y as f32);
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

        if self.visual.splash || size.x < 1.0 || size.y < 1.0 {
            return result;
        }
        if self.visual.keybinds_open {
            self.handle_keybinds_touch(touch, size, &mut result);
            return result;
        }
        let pos = Vec2::new(touch.location.x as f32, touch.location.y as f32);
        let bag_phase = match touch.phase {
            TouchPhase::Started => crate::touch_bag::TouchPress::Start,
            TouchPhase::Moved => crate::touch_bag::TouchPress::Move,
            TouchPhase::Ended => crate::touch_bag::TouchPress::End,
            TouchPhase::Cancelled => crate::touch_bag::TouchPress::Cancel,
        };
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        // s13 phone settings page: takes every touch while open.
        if crate::phone_settings_touch::is_open() {
            use crate::phone_settings_touch::SettingsAction;
            let actions = crate::phone_settings_touch::handle_touch(
                touch.id,
                match touch.phase {
                    TouchPhase::Started => crate::phone_settings_touch::TouchPress::Start,
                    TouchPhase::Moved => crate::phone_settings_touch::TouchPress::Move,
                    TouchPhase::Ended => crate::phone_settings_touch::TouchPress::End,
                    TouchPhase::Cancelled => crate::phone_settings_touch::TouchPress::Cancel,
                },
                pos,
                size,
                self.metrics.insets,
                self.metrics.density,
            );
            for action in actions {
                match action {
                    SettingsAction::OpenSearch => {
                        let text = crate::phone_settings_touch::current().1.search;
                        crate::android_keyboard::show_keyboard(
                            crate::android_keyboard::KeyboardTarget::Search,
                            &text,
                        );
                    }
                    SettingsAction::Close
                    | SettingsAction::Tab(_)
                    | SettingsAction::OpenKeybinds
                    | SettingsAction::CloseSearch => {
                        if crate::android_keyboard::target()
                            == Some(crate::android_keyboard::KeyboardTarget::Search)
                        {
                            crate::android_keyboard::hide_keyboard();
                        }
                    }
                    _ => {},
                }
            }
            result.events.push(Event::TouchState(self.visual.clone()));
            return result;
        }
        // s13 phone bag overlay: takes every touch while open.
        if crate::touch_bag::is_open() {
            use crate::touch_bag::BagAction;
            let actions = crate::touch_bag::handle_touch(
                touch.id,
                bag_phase,
                pos,
                now_ms,
                size,
                self.metrics.insets,
                self.metrics.density,
            );
            for action in actions {
                match action {
                    BagAction::OpenSearch { .. } => {
                        let text = crate::touch_bag::current().1.search;
                        crate::android_keyboard::show_keyboard(
                            crate::android_keyboard::KeyboardTarget::Search,
                            &text,
                        );
                    }
                    BagAction::Close | BagAction::Tab(_) | BagAction::CloseSearch => {
                        if crate::android_keyboard::target()
                            == Some(crate::android_keyboard::KeyboardTarget::Search)
                        {
                            crate::android_keyboard::hide_keyboard();
                        }
                    }
                    _ => {},
                }
            }
            result.events.push(Event::TouchState(self.visual.clone()));
            return result;
        }
        if self.visual.pad_connected {
            return result;
        }
        let layout = self.visual.layout.clone();

        // On-screen keyboard captures taps on its keys.
        if self.visual.keyboard_open && !crate::android_keyboard::is_open() && matches!(touch.phase, TouchPhase::Started) {
            if let Some(key) = layout.keyboard_at(pos) {
                let kind = key.kind;
                match kind {
                    KeyKind::Shift => self.visual.shift = !self.visual.shift,
                    KeyKind::Back => result.synth_keys.push(SynthKey::Backspace),
                    KeyKind::Enter => result.synth_keys.push(SynthKey::Enter),
                    KeyKind::Close => {
                        self.visual.keyboard_open = false;
                        self.visual.shift = false;
                        result.synth_keys.push(SynthKey::Close);
                    }
                    KeyKind::Space => result.synth_keys.push(SynthKey::Char(' ')),
                    KeyKind::Char(c) => {
                        let ch = if self.visual.shift {
                            c.to_ascii_uppercase()
                        } else {
                            c
                        };
                        result.synth_keys.push(SynthKey::Char(ch));
                        self.visual.shift = false;
                    }
                }
                result.events.push(Event::TouchState(self.visual.clone()));
                return result;
            }
        }

        // Slot picker captures taps on its ten slot buttons.
        if self.visual.slot_picker && matches!(touch.phase, TouchPhase::Started) {
            if let Some(slot) = layout.slot_at(pos) {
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
                        // s13: the text button opens the Android system keyboard
                        // for the focused text field (character name).
                        if crate::android_keyboard::is_open() {
                            crate::android_keyboard::hide_keyboard();
                        } else {
                            crate::android_keyboard::show_keyboard(
                                crate::android_keyboard::KeyboardTarget::Name,
                                "",
                            );
                        }
                        self.visual.pressed[idx] = true;
                        result.events.push(Event::TouchState(self.visual.clone()));
                        return result;
                    }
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
                } else if let Some(idx) = layout.button_at(pos) {
                    // When the HUD is hidden only MENU stays active.
                    if self.visual.hide_hud && idx != BTN_MENU {
                        return result;
                    }
                    self.button_touches.insert(touch.id, idx);
                    self.press_button(idx, true, &mut result.events);
                    self.visual.pressed[idx] = true;
                } else if self.visual.hide_hud {
                    return result;
                } else if layout.is_stick_area(pos) {
                    self.move_id = Some(touch.id);
                    self.move_origin = pos;
                    self.visual.stick_offset = Vec2::zero();
                    result
                        .events
                        .push(Event::AnalogGameInput(AnalogGameInput::MovementX(0.0)));
                    result
                        .events
                        .push(Event::AnalogGameInput(AnalogGameInput::MovementY(0.0)));
                } else if self.visual.keyboard_open
                    || crate::android_keyboard::is_open()
                    || layout.is_hotbar_area(pos)
                {
                    // Chat input or the hotbar: pass the tap to the UI.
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
                } else {
                    self.look_id = Some(touch.id);
                    self.look_last = pos;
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
                    let dy = pos.y - ui.last_pos.y;
                    ui.last_pos = pos;
                    ui.last_move = Instant::now();
                    if pos.distance(ui.press_pos) > 18.0 * self.metrics.density / 2.0 {
                        ui.moved = true;
                    }
                    if dy.abs() > 0.5 {
                        // One-finger drag scrolls the conrod page.
                        result.events.push(Event::Ui(crate::ui::Event(
                            conrod_core::event::Input::Motion(conrod_core::input::Motion::Scroll {
                                x: 0.0,
                                y: -(dy as f64),
                            }),
                        )));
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
                    result
                        .events
                        .push(Event::AnalogGameInput(AnalogGameInput::MovementX(0.0)));
                    result
                        .events
                        .push(Event::AnalogGameInput(AnalogGameInput::MovementY(0.0)));
                }
                if self.look_id == Some(touch.id) {
                    self.look_id = None;
                }
                if let Some(idx) = self.button_touches.remove(&touch.id) {
                    self.visual.pressed[idx] = false;
                    self.press_button(idx, false, &mut result.events);
                }
                if let Some(ui) = self.ui_touches.remove(&touch.id) {
                    // Two long presses:
                    //  - drag an item, hold it still on the target, then let go:
                    //    splits the stack.
                    //  - press and hold on one slot without moving: shows the
                    //    item menu (use or drop).
                    let held = ui.last_move.elapsed().as_millis() >= 550;
                    let long_press = touch.phase == TouchPhase::Ended
                        && (ui.moved || pos.distance(ui.press_pos) <= 18.0)
                        && held
                        && (ui.moved || ui.last_move.elapsed().as_millis() >= 600);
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
            BTN_ATTACK => {
                if state {
                    self.visual.highlight_until = Some(Instant::now());
                }
                events.push(Event::InputUpdate(GameInput::Primary, state));
            },
            BTN_USE => {
                if state {
                    self.visual.highlight_until = Some(Instant::now());
                }
                events.push(Event::InputUpdate(GameInput::Interact, state));
            },
            BTN_JUMP => events.push(Event::InputUpdate(GameInput::Jump, state)),
            BTN_SNEAK => events.push(Event::InputUpdate(GameInput::Sneak, state)),
            BTN_BLOCK => events.push(Event::InputUpdate(GameInput::Block, state)),
            BTN_MAP if state => {
                events.push(Event::InputUpdate(GameInput::Map, true));
                events.push(Event::InputUpdate(GameInput::Map, false));
            }
            BTN_QUESTS if state => {
                events.push(Event::InputUpdate(GameInput::Diary, true));
                events.push(Event::InputUpdate(GameInput::Diary, false));
            }
            BTN_DROP if state => {
                events.push(Event::DropActiveItem);
            },
            BTN_SLOT if state => {
                self.visual.slot_picker = !self.visual.slot_picker;
            },
            BTN_BAG if state => {
                events.push(Event::InputUpdate(GameInput::Inventory, true));
                events.push(Event::InputUpdate(GameInput::Inventory, false));
            },
            BTN_KEYBOARD if state => {
                // s13: focus the chat box and open the Android system keyboard.
                if crate::android_keyboard::is_open() {
                    crate::android_keyboard::hide_keyboard();
                } else {
                    crate::android_keyboard::show_keyboard(
                        crate::android_keyboard::KeyboardTarget::Chat,
                        "",
                    );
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

fn push_pixel_rect(
    mesh: &mut Mesh<UiVertex>,
    size: Vec2<f32>,
    min: Vec2<f32>,
    max: Vec2<f32>,
    color: Rgba<f32>,
) {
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

fn draw_label_left(
    mesh: &mut Mesh<UiVertex>,
    size: Vec2<f32>,
    label: &str,
    top_left: Vec2<f32>,
    px: f32,
    color: Rgba<f32>,
) {
    for (ci, ch) in label.chars().enumerate() {
        let g = glyph(ch);
        for (row, bits) in g.iter().enumerate() {
            for col in 0..5 {
                if bits & (1 << (4 - col)) != 0 {
                    let p = top_left
                        + Vec2::new((ci as f32 * 6.0 + col as f32) * px, row as f32 * px);
                    push_pixel_rect(mesh, size, p, p + Vec2::broadcast(px), color);
                }
            }
        }
    }
}

fn draw_bar(
    mesh: &mut Mesh<UiVertex>,
    size: Vec2<f32>,
    min: Vec2<f32>,
    width: f32,
    height: f32,
    fill: f32,
    color: Rgba<f32>,
) {
    let border = height * 0.28;
    push_pixel_rect(
        mesh,
        size,
        min - Vec2::broadcast(border),
        Vec2::new(min.x + width + border, min.y + height + border),
        Rgba::new(0.02, 0.02, 0.03, 0.78),
    );
    let f = fill.clamp(0.0, 1.0);
    if f > 0.005 {
        push_pixel_rect(
            mesh,
            size,
            min,
            Vec2::new(min.x + width * f, min.y + height),
            color,
        );
    }
}

fn label_px(text: &str, max_w: f32, max_h: f32, cap: f32) -> f32 {
    let cols = (text.chars().count() as f32 * 6.0 - 1.0).max(1.0);
    (max_w / cols).min(max_h / 7.0).min(cap).max(1.0)
}

fn clip_rect(r: crate::hud_layout::Rect, clip: crate::hud_layout::Rect) -> Option<crate::hud_layout::Rect> {
    let min = Vec2::new(r.min.x.max(clip.min.x), r.min.y.max(clip.min.y));
    let max = Vec2::new(r.max.x.min(clip.max.x), r.max.y.min(clip.max.y));
    (max.x > min.x + 0.5 && max.y > min.y + 0.5).then_some(crate::hud_layout::Rect::new(min.x, min.y, max.x, max.y))
}

fn visual_insets(visual: &TouchVisual, size: Vec2<f32>) -> Insets {
    let safe = visual.layout.safe;
    Insets::new(
        safe.min.x.max(0.0),
        safe.min.y.max(0.0),
        (size.x - safe.max.x).max(0.0),
        (size.y - safe.max.y).max(0.0),
    )
}

/// Draws the on-screen controls and the phone HUD into the HUD UI pass.
pub struct TouchOverlay {
    model: DynamicModel<UiVertex>,
    locals: UiBoundLocals,
    texture: UiTextureBindGroup,
    scissor: Aabr<u16>,
    mesh: Mesh<UiVertex>,
}

impl TouchOverlay {
    fn pad_row_rects(size: Vec2<f32>) -> Vec<crate::hud_layout::Rect> {
        TouchInput::pad_row_rects(size)
    }

    fn pad_picture_rect(size: Vec2<f32>) -> crate::hud_layout::Rect {
        TouchInput::pad_picture_rect(size)
    }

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
        overlay.update(renderer, visual, &PhoneHud::default());
        overlay
    }

    pub fn update(&mut self, renderer: &mut Renderer, visual: &TouchVisual, hud: &PhoneHud) {
        let resolution = renderer.resolution();
        self.scissor = Aabr {
            min: Vec2::zero(),
            max: Vec2::new(resolution.x as u16, resolution.y as u16),
        };
        let size = Vec2::new(resolution.x as f32, resolution.y as f32);
        let mut mesh = Mesh::new();
        let layout = &visual.layout;
        if layout.size.x < 1.0 || layout.size.y < 1.0 {
            self.mesh = mesh;
            return;
        }

        // Touch keybinds editor page (s9).
        if visual.keybinds_open {
            use crate::phone_pages::TouchControl;
            let (diagram, btns, list) = TouchInput::keybind_ui(size);
            push_pixel_rect(&mut mesh, size, diagram.min, diagram.max, Rgba::new(0.04, 0.06, 0.09, 0.55));
            let border = (size.x.min(size.y) * 0.006).max(2.0);
            for (a, b) in [
                (diagram.min, Vec2::new(diagram.max.x, diagram.min.y + border)),
                (Vec2::new(diagram.min.x, diagram.max.y - border), diagram.max),
                (diagram.min, Vec2::new(diagram.min.x + border, diagram.max.y)),
                (Vec2::new(diagram.max.x - border, diagram.min.y), diagram.max),
            ] {
                push_pixel_rect(&mut mesh, size, a, b, Rgba::new(0.95, 0.78, 0.35, 0.9));
            }
            let controller_tab = visual.keybinds_tab_controller;
            if controller_tab {
                // Pad picture: every pressed button lights up, so a pad can be
                // checked on the phone without guessing.
                let pic = Self::pad_picture_rect(size);
                push_pixel_rect(&mut mesh, size, pic.min, pic.max, Rgba::new(0.07, 0.09, 0.13, 0.88));
                let border = (size.x.min(size.y) * 0.004).max(1.5);
                for (a, b) in [
                    (pic.min, Vec2::new(pic.max.x, pic.min.y + border)),
                    (Vec2::new(pic.min.x, pic.max.y - border), pic.max),
                    (pic.min, Vec2::new(pic.min.x + border, pic.max.y)),
                    (Vec2::new(pic.max.x - border, pic.min.y), pic.max),
                ] {
                    push_pixel_rect(&mut mesh, size, a, b, Rgba::new(0.55, 0.62, 0.72, 0.85));
                }
                let mask = crate::pad::pressed_mask() | visual.pad_pressed;
                for b in crate::pad::pad_visual_layout() {
                    let lit = mask & crate::pad::pad_button_bit(b.name).unwrap_or(0) != 0;
                    let p0 = Vec2::new(pic.min.x + b.x * pic.width(), pic.min.y + b.y * pic.height());
                    let p1 = Vec2::new(p0.x + b.w * pic.width(), p0.y + b.h * pic.height());
                    let fill = if lit {
                        Rgba::new(0.95, 0.78, 0.35, 0.98)
                    } else {
                        Rgba::new(0.16, 0.24, 0.32, 0.92)
                    };
                    push_pixel_rect(&mut mesh, size, p0, p1, fill);
                    let label = crate::pad::pad_visual_label(b.name);
                    let px = ((p1.y - p0.y) * 0.50)
                        .min((p1.x - p0.x) * 0.85 / (label.len() as f32 * 6.0).max(1.0))
                        .max(1.2);
                    draw_label(
                        &mut mesh,
                        size,
                        label,
                        (p0 + p1) * 0.5,
                        px,
                        if lit {
                            Rgba::new(0.10, 0.08, 0.04, 0.98)
                        } else {
                            Rgba::new(0.90, 0.94, 0.98, 0.92)
                        },
                    );
                }
                let status = crate::android_pad::pad_status_text(visual.pad_connected, &visual.pad_name);
                let px = (size.y * 0.022)
                    .max(1.2)
                    .min(pic.width() * 0.95 / (status.len() as f32 * 6.0).max(1.0));
                draw_label(
                    &mut mesh,
                    size,
                    &status,
                    Vec2::new(pic.center().x, pic.min.y - size.y * 0.035),
                    px,
                    Rgba::new(0.85, 0.95, 0.98, 0.95),
                );
            } else {
                for (i, s) in visual.keybinds_spots.iter().enumerate() {
                    let w = s.size * diagram.width();
                    let c = Vec2::new(diagram.min.x + s.x * diagram.width(), diagram.min.y + s.y * diagram.height());
                    let selected = i == visual.keybinds_selected;
                    let fill = if selected {
                        Rgba::new(0.95, 0.78, 0.35, 0.85)
                    } else {
                        Rgba::new(0.20, 0.55, 0.58, 0.72)
                    };
                    push_pixel_rect(&mut mesh, size, c - Vec2::broadcast(w * 0.5), c + Vec2::broadcast(w * 0.5), fill);
                    if selected {
                        let h = w * 0.22;
                        push_pixel_rect(
                            &mut mesh,
                            size,
                            c + Vec2::new(w * 0.5 - h, w * 0.5 - h),
                            c + Vec2::broadcast(w * 0.5),
                            Rgba::new(1.0, 1.0, 1.0, 0.95),
                        );
                    }
                    let label: String = s.control.label().to_uppercase();
                    let px = (w * 0.85 / (label.len() as f32 * 6.0).max(1.0)).min(w * 0.16).max(1.2);
                    draw_label(&mut mesh, size, &label, c, px, Rgba::new(1.0, 0.98, 0.92, 0.95));
                }
            }
            let panel_x = if controller_tab {
                Self::pad_row_rects(size)
                    .first()
                    .map(|r| r.min.x)
                    .unwrap_or(diagram.max.x + size.x * 0.02)
            } else {
                diagram.max.x + size.x * 0.02
            };
            let title_px = (size.y * 0.045).max(2.0);
            draw_label_left(
                &mut mesh,
                size,
                "KEYBINDS",
                Vec2::new(panel_x, size.y * 0.04),
                title_px,
                Rgba::new(1.0, 0.86, 0.45, 0.98),
            );
            if controller_tab {
                let rows = Self::pad_row_rects(size);
                for (i, r) in rows.iter().enumerate() {
                    let active = i == visual.pad_selected;
                    let col = if active { Rgba::new(0.55, 0.40, 0.16, 0.92) } else { Rgba::new(0.12, 0.20, 0.24, 0.88) };
                    push_pixel_rect(&mut mesh, size, r.min, r.max, col);
                    let text = match i {
                        0..=8 => format!("{}: {}", crate::phone_pages::PadAction::ALL[i].label().to_uppercase(), visual.pad.button_for(crate::phone_pages::PadAction::ALL[i])),
                        9 => format!("STICK DEADZONE: {:.2}", visual.pad.deadzone),
                        10 => format!("LOOK DEADZONE: {:.2}", visual.pad.look_deadzone),
                        11 => format!("MOVE SENSITIVITY: {:.1}", visual.pad.move_sensitivity),
                        12 => format!("LOOK SENSITIVITY: {:.1}", visual.pad.look_sensitivity),
                        _ => format!("INVERT LOOK: {}", if visual.pad.invert_look { "ON" } else { "OFF" }),
                    };
                    let px = (r.height() * 0.40).min(r.width() * 0.9 / (text.len() as f32 * 6.0).max(1.0)).max(1.2);
                    draw_label(&mut mesh, size, &text, r.center(), px, Rgba::new(1.0, 0.97, 0.9, 0.95));
                }
                draw_label(&mut mesh, size, "TAP A ROW TO CHANGE. TOUCH TAB IS TOP RIGHT.", Vec2::new(panel_x, size.y * 0.115), (size.y * 0.022).max(1.2), Rgba::new(0.85, 0.95, 0.98, 0.95));
            } else {
                let sel = visual.keybinds_spots.get(visual.keybinds_selected).map(|s| s.control.label()).unwrap_or("NONE");
                draw_label_left(
                    &mut mesh,
                    size,
                    &format!("SELECTED: {}", sel.to_uppercase()),
                    Vec2::new(panel_x, size.y * 0.115),
                    (size.y * 0.024).max(1.5),
                    Rgba::new(0.85, 0.95, 0.98, 0.95),
                );
                for (i, r) in list.iter().enumerate() {
                    let active = i == visual.keybinds_selected;
                    let col = if active {
                        Rgba::new(0.55, 0.40, 0.16, 0.92)
                    } else {
                        Rgba::new(0.12, 0.20, 0.24, 0.88)
                    };
                    push_pixel_rect(&mut mesh, size, r.min, r.max, col);
                    let label = TouchControl::ALL[i].label().to_uppercase();
                    let px = (r.height() * 0.42).min(r.width() * 0.85 / (label.len() as f32 * 6.0).max(1.0)).max(1.2);
                    draw_label(&mut mesh, size, &label, r.center(), px, Rgba::new(1.0, 0.97, 0.9, 0.95));
                }
            }
            draw_label(&mut mesh, size, if visual.keybinds_tab_controller { "CONTROLLER" } else { "TOUCH TAB" }, Vec2::new(size.x * 0.76, size.y * 0.065), (size.y * 0.035).max(1.5), Rgba::new(1.0, 0.86, 0.45, 0.98));
            let names = ["RESET", "SAVE", "BACK"];
            for (i, b) in btns.iter().enumerate() {
                let col = if i == 1 {
                    Rgba::new(0.20, 0.52, 0.55, 0.92)
                } else if i == 2 {
                    Rgba::new(0.50, 0.24, 0.22, 0.92)
                } else {
                    Rgba::new(0.35, 0.30, 0.16, 0.92)
                };
                push_pixel_rect(&mut mesh, size, b.min, b.max, col);
                let px = (b.height() * 0.42).min(b.width() * 0.85 / (names[i].len() as f32 * 6.0).max(1.0)).max(1.5);
                draw_label(&mut mesh, size, names[i], b.center(), px, Rgba::new(1.0, 0.98, 0.9, 0.98));
            }
            if self.model.len() < mesh.vertices().len() {
                self.model = renderer.create_dynamic_model(mesh.vertices().len() * 2);
            }
            renderer.update_model(&self.model, &mesh, 0);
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

        // Loading / resume screen with the start-up checks.
        if visual.splash {
            push_pixel_rect(
                &mut mesh,
                size,
                Vec2::zero(),
                size,
                Rgba::new(0.04, 0.05, 0.08, 0.92),
            );
            // Font dot size: big enough to read on a 720 px high screen.
            let px = (size.x.min(size.y) * 0.024).max(4.0);
            draw_label(
                &mut mesh,
                size,
                "LOADING WORLD",
                Vec2::new(size.x * 0.5, size.y * 0.16),
                px * 0.85,
                Rgba::new(0.95, 0.90, 0.75, 0.98),
            );
            let states = visual.checks.states();
            let line_px = px * 0.62;
            for (i, state) in states.iter().enumerate() {
                let name = StartupChecks::NAMES[i];
                let (text, color) = match state {
                    CheckState::Pending => (format!("{name} ..."), Rgba::new(0.75, 0.75, 0.80, 0.9)),
                    CheckState::Ok => (format!("{name} OK"), Rgba::new(0.60, 0.95, 0.65, 0.95)),
                    CheckState::Failed => (format!("{name} FAILED"), Rgba::new(1.0, 0.45, 0.40, 0.98)),
                };
                draw_label(
                    &mut mesh,
                    size,
                    &text,
                    Vec2::new(size.x * 0.5, size.y * (0.36 + i as f32 * 0.07)),
                    line_px,
                    color,
                );
            }
            // Live start-up step, elapsed time and progress bar. After 30 s the
            // watchdog text says the app is still working on the slow step.
            let (step, secs, over_30s) = crate::android::current_step_info();
            if !step.is_empty() {
                let line = if over_30s {
                    format!("{} - STILL WORKING {} S", step.to_uppercase(), secs)
                } else {
                    format!("{} {} S", step.to_uppercase(), secs)
                };
                draw_label(
                    &mut mesh,
                    size,
                    &line,
                    Vec2::new(size.x * 0.5, size.y * 0.68),
                    line_px * 0.62,
                    if over_30s {
                        Rgba::new(1.0, 0.72, 0.35, 0.98)
                    } else {
                        Rgba::new(0.80, 0.86, 0.95, 0.95)
                    },
                );
            }
            let pct = crate::android::loading_progress_get() as f32 / 100.0;
            let bar_w = size.x * 0.62;
            let bar_h = (size.y * 0.028).max(10.0);
            let bar_x = (size.x - bar_w) * 0.5;
            let bar_y = size.y * 0.80;
            push_pixel_rect(
                &mut mesh,
                size,
                Vec2::new(bar_x, bar_y),
                Vec2::new(bar_w, bar_h),
                Rgba::new(0.20, 0.24, 0.32, 0.95),
            );
            push_pixel_rect(
                &mut mesh,
                size,
                Vec2::new(bar_x, bar_y),
                Vec2::new(bar_w * pct.clamp(0.0, 1.0), bar_h),
                Rgba::new(0.95, 0.80, 0.35, 0.98),
            );
            let msg = if let Some(failed) = visual.checks.first_failed() {
                format!("STARTUP FAILED: {failed} - NOT ENTERING WORLD")
            } else if visual.checks.all_ok() {
                "PLEASE WAIT".to_owned()
            } else {
                "CHECKING STARTUP".to_owned()
            };
            draw_label(
                &mut mesh,
                size,
                &msg,
                Vec2::new(size.x * 0.5, size.y * 0.92),
                line_px * 0.60,
                Rgba::new(0.95, 0.80, 0.55, 0.95),
            );
            if self.model.len() < mesh.vertices().len() {
                self.model = renderer.create_dynamic_model(mesh.vertices().len() * 2);
            }
            renderer.update_model(&self.model, &mesh, 0);
            self.mesh = mesh;
            return;
        }

        // s13 touch settings page (five tabs, search, scroll, toggles, sliders).
        if crate::phone_settings_touch::is_open() {
            use crate::phone_pages::PhoneTab;
            let (data, ui) = crate::phone_settings_touch::current();
            let insets = visual_insets(visual, size);
            let l = crate::phone_settings_touch::SettingsLayout::compute(
                size,
                insets,
                layout.density.max(1.0),
            );
            push_pixel_rect(&mut mesh, size, Vec2::zero(), size, Rgba::new(0.02, 0.03, 0.05, 0.95));
            // Header title and close button.
            let title = "SETTINGS";
            let title_px = label_px(title, (l.close.min.x - l.safe.min.x) * 0.8, l.touch * 0.55, l.touch * 0.32);
            draw_label(
                &mut mesh,
                size,
                title,
                Vec2::new((l.safe.min.x + l.close.min.x) * 0.5, l.close.center().y),
                title_px,
                Rgba::new(1.0, 0.86, 0.45, 0.98),
            );
            push_pixel_rect(&mut mesh, size, l.close.min, l.close.max, Rgba::new(0.55, 0.22, 0.20, 0.96));
            draw_label(&mut mesh, size, "X", l.close.center(), l.touch * 0.32, Rgba::new(1.0, 0.96, 0.90, 0.98));
            // Five tabs.
            for (i, tab) in PhoneTab::ALL.iter().enumerate() {
                let r = l.tabs[i];
                let active = ui.tab == *tab;
                push_pixel_rect(
                    &mut mesh,
                    size,
                    r.min,
                    r.max,
                    if active { Rgba::new(0.62, 0.45, 0.18, 0.96) } else { Rgba::new(0.12, 0.16, 0.20, 0.94) },
                );
                let label = tab.label().to_uppercase();
                let px = label_px(&label, r.width() * 0.86, r.height() * 0.42, r.height() * 0.24);
                draw_label(&mut mesh, size, &label, r.center(), px, Rgba::new(1.0, 0.97, 0.90, 0.96));
            }
            // Search box.
            push_pixel_rect(&mut mesh, size, l.search.min, l.search.max, Rgba::new(0.10, 0.14, 0.18, 0.96));
            let border = (l.row_gap * 0.4).max(1.5);
            let sb = if ui.search_focus { Rgba::new(0.98, 0.82, 0.38, 0.95) } else { Rgba::new(0.42, 0.50, 0.58, 0.85) };
            for (a, b) in [
                (l.search.min, Vec2::new(l.search.max.x, l.search.min.y + border)),
                (Vec2::new(l.search.min.x, l.search.max.y - border), l.search.max),
                (l.search.min, Vec2::new(l.search.min.x + border, l.search.max.y)),
                (Vec2::new(l.search.max.x - border, l.search.min.y), l.search.max),
            ] {
                push_pixel_rect(&mut mesh, size, a, b, sb);
            }
            let search_text = if ui.search.is_empty() {
                if ui.search_focus { "TYPE TO SEARCH".to_owned() } else { "SEARCH SETTINGS".to_owned() }
            } else {
                format!("SEARCH: {}", ui.search.to_uppercase())
            };
            let spx = label_px(&search_text, l.search.width() * 0.9, l.search.height() * 0.42, l.search.height() * 0.24);
            draw_label(&mut mesh, size, &search_text, l.search.center(), spx, Rgba::new(0.90, 0.94, 0.98, 0.95));
            // Rows.
            let tab_data = &data.tabs[ui.tab as usize];
            let visible = ui.visible_rows(tab_data);
            for (vis_i, row_i) in visible.iter().enumerate() {
                let row = &tab_data.rows[*row_i];
                let r = l.row_rect(vis_i, ui.scroll);
                let Some(clipped) = clip_rect(r, l.viewport) else {
                    continue;
                };
                let row_bg = if vis_i % 2 == 0 { Rgba::new(0.10, 0.13, 0.17, 0.95) } else { Rgba::new(0.12, 0.15, 0.20, 0.95) };
                push_pixel_rect(&mut mesh, size, clipped.min, clipped.max, row_bg);
                if !(r.min.y >= l.viewport.min.y - 0.5 && r.max.y <= l.viewport.max.y + 0.5) {
                    continue;
                }
                let label = row.label.to_uppercase();
                let lpx = label_px(&label, r.width() * 0.44, l.row_h * 0.36, l.row_h * 0.18);
                draw_label(
                    &mut mesh,
                    size,
                    &label,
                    Vec2::new(r.min.x + r.width() * 0.24, r.center().y),
                    lpx,
                    Rgba::new(1.0, 0.97, 0.90, 0.96),
                );
                let value = row.value.to_uppercase();
                if crate::phone_settings_touch::is_slider(row.key) {
                    let track = l.slider_rect(vis_i, ui.scroll);
                    let frac = tab_data.fractions.get(*row_i).and_then(|f| *f).unwrap_or(0.0).clamp(0.0, 1.0);
                    let val_px = label_px(&value, track.width(), l.row_h * 0.20, l.row_h * 0.14);
                    draw_label(
                        &mut mesh,
                        size,
                        &value,
                        Vec2::new(track.center().x, r.min.y + l.row_h * 0.16),
                        val_px,
                        Rgba::new(0.95, 0.86, 0.62, 0.96),
                    );
                    push_pixel_rect(&mut mesh, size, track.min, track.max, Rgba::new(0.20, 0.26, 0.32, 0.96));
                    let fill_max = Vec2::new(track.min.x + track.width() * frac, track.max.y);
                    push_pixel_rect(&mut mesh, size, track.min, fill_max, Rgba::new(0.85, 0.66, 0.28, 0.96));
                    let knob_h = (track.height() * 0.5).max(4.0);
                    let knob_w = (l.touch * 0.14).max(4.0);
                    let kx = (track.min.x + track.width() * frac).clamp(track.min.x, track.max.x - knob_w);
                    push_pixel_rect(
                        &mut mesh,
                        size,
                        Vec2::new(kx, track.center().y - knob_h * 0.5),
                        Vec2::new(kx + knob_w, track.center().y + knob_h * 0.5),
                        Rgba::new(1.0, 0.94, 0.78, 0.98),
                    );
                } else if crate::phone_settings_touch::is_toggle(row.key) || row.key == "edit_keybinds" {
                    let t = l.toggle_rect(vis_i, ui.scroll);
                    push_pixel_rect(&mut mesh, size, t.min, t.max, Rgba::new(0.20, 0.42, 0.44, 0.92));
                    let text = if row.key == "edit_keybinds" { "OPEN".to_owned() } else { value };
                    let px = label_px(&text, t.width() * 0.86, t.height() * 0.42, t.height() * 0.26);
                    draw_label(&mut mesh, size, &text, t.center(), px, Rgba::new(0.95, 0.98, 0.92, 0.98));
                } else if crate::phone_settings_touch::is_stepper(row.key) {
                    let (minus, plus) = l.step_rects(vis_i, ui.scroll);
                    for (b, lbl) in [(minus, "<"), (plus, ">")] {
                        push_pixel_rect(&mut mesh, size, b.min, b.max, Rgba::new(0.22, 0.27, 0.32, 0.94));
                        draw_label(&mut mesh, size, lbl, b.center(), b.height() * 0.26, Rgba::new(1.0, 0.96, 0.86, 0.96));
                    }
                    let vx = (r.min.x + r.width() * 0.50 + minus.min.x) * 0.5;
                    let px = label_px(&value, (minus.min.x - r.min.x - r.width() * 0.48) * 0.9, l.row_h * 0.34, l.row_h * 0.20);
                    draw_label(
                        &mut mesh,
                        size,
                        &value,
                        Vec2::new(vx, r.center().y),
                        px,
                        Rgba::new(0.95, 0.86, 0.62, 0.96),
                    );
                } else {
                    let vx = r.min.x + r.width() * 0.72;
                    let px = label_px(&value, r.width() * 0.46, l.row_h * 0.34, l.row_h * 0.17);
                    draw_label(
                        &mut mesh,
                        size,
                        &value,
                        Vec2::new(vx, r.center().y),
                        px,
                        Rgba::new(0.85, 0.88, 0.92, 0.92),
                    );
                }
            }
            // Scroll bar.
            let len = visible.len();
            let content_h = l.content_height(len);
            let max_scroll = l.max_scroll(len);
            let rail_x = l.viewport.max.x + l.row_gap * 0.5;
            push_pixel_rect(
                &mut mesh,
                size,
                Vec2::new(rail_x, l.viewport.min.y),
                Vec2::new(rail_x + l.scrollbar_w, l.viewport.max.y),
                Rgba::new(0.18, 0.22, 0.28, 0.60),
            );
            let (top, thumb_h) = l.scroll_thumb(ui.scroll, max_scroll, content_h);
            push_pixel_rect(
                &mut mesh,
                size,
                Vec2::new(rail_x, top),
                Vec2::new(rail_x + l.scrollbar_w, top + thumb_h),
                Rgba::new(0.92, 0.76, 0.38, 0.92),
            );
            // Bottom hint: number of visible rows.
            let hint = format!("{} SETTINGS", len);
            draw_label(
                &mut mesh,
                size,
                &hint,
                Vec2::new(l.viewport.center().x, l.safe.max.y - l.row_gap * 2.0),
                label_px(&hint, l.viewport.width() * 0.6, l.touch * 0.3, l.touch * 0.16),
                Rgba::new(0.65, 0.72, 0.80, 0.85),
            );
            if self.model.len() < mesh.vertices().len() {
                self.model = renderer.create_dynamic_model(mesh.vertices().len() * 2);
            }
            renderer.update_model(&self.model, &mesh, 0);
            self.mesh = mesh;
            return;
        }

        // s13 phone bag overlay (eight tabs, slots, recipes, search).
        if crate::touch_bag::is_open() {
            use crate::touch_bag::{BagLayout, BagTab};
            let (data, ui) = crate::touch_bag::current();
            let insets = visual_insets(visual, size);
            let l = BagLayout::compute(size, insets, layout.density.max(1.0), ui.tab);
            push_pixel_rect(&mut mesh, size, Vec2::zero(), size, Rgba::new(0.02, 0.03, 0.05, 0.95));
            let title = format!("BAG - {}", ui.tab.label().to_uppercase());
            let title_px = label_px(&title, (l.close.min.x - l.safe.min.x) * 0.8, l.touch * 0.48, l.touch * 0.26);
            draw_label(
                &mut mesh,
                size,
                &title,
                Vec2::new((l.safe.min.x + l.close.min.x) * 0.5, l.close.center().y),
                title_px,
                Rgba::new(1.0, 0.86, 0.45, 0.98),
            );
            push_pixel_rect(&mut mesh, size, l.close.min, l.close.max, Rgba::new(0.55, 0.22, 0.20, 0.96));
            draw_label(&mut mesh, size, "X", l.close.center(), l.touch * 0.32, Rgba::new(1.0, 0.96, 0.90, 0.98));
            // Eight tabs in two rows of four.
            for (i, tab) in BagTab::ALL.iter().enumerate() {
                let r = l.tabs[i];
                let active = ui.tab == *tab;
                push_pixel_rect(
                    &mut mesh,
                    size,
                    r.min,
                    r.max,
                    if active { Rgba::new(0.62, 0.45, 0.18, 0.96) } else { Rgba::new(0.12, 0.16, 0.20, 0.94) },
                );
                let label = tab.label().to_uppercase();
                let px = label_px(&label, r.width() * 0.86, r.height() * 0.42, r.height() * 0.24);
                draw_label(&mut mesh, size, &label, r.center(), px, Rgba::new(1.0, 0.97, 0.90, 0.96));
            }
            // Search box on Craft and Recipes.
            if let Some(s) = l.search {
                push_pixel_rect(&mut mesh, size, s.min, s.max, Rgba::new(0.10, 0.14, 0.18, 0.96));
                let border = (l.slot_gap * 0.4).max(1.5);
                let sb = if ui.search_focus { Rgba::new(0.98, 0.82, 0.38, 0.95) } else { Rgba::new(0.42, 0.50, 0.58, 0.85) };
                for (a, b) in [
                    (s.min, Vec2::new(s.max.x, s.min.y + border)),
                    (Vec2::new(s.min.x, s.max.y - border), s.max),
                    (s.min, Vec2::new(s.min.x + border, s.max.y)),
                    (Vec2::new(s.max.x - border, s.min.y), s.max),
                ] {
                    push_pixel_rect(&mut mesh, size, a, b, sb);
                }
                let search_text = if ui.search.is_empty() {
                    if ui.search_focus { "TYPE TO SEARCH".to_owned() } else { "SEARCH RECIPES".to_owned() }
                } else {
                    format!("SEARCH: {}", ui.search.to_uppercase())
                };
                let spx = label_px(&search_text, s.width() * 0.9, s.height() * 0.42, s.height() * 0.24);
                draw_label(&mut mesh, size, &search_text, s.center(), spx, Rgba::new(0.90, 0.94, 0.98, 0.95));
            }
            // Viewport background.
            push_pixel_rect(&mut mesh, size, l.viewport.min, l.viewport.max, Rgba::new(0.05, 0.07, 0.10, 0.85));
            let mut content_h = 0.0f32;
            let mut max_scroll = 0.0f32;
            if ui.tab.has_slots() {
                content_h = l.content_height(data.slots.len());
                max_scroll = l.max_scroll(data.slots.len());
                for (idx, slot) in data.slots.iter().enumerate() {
                    let r = l.slot_rect(idx, ui.scroll);
                    let Some(clipped) = clip_rect(r, l.viewport) else {
                        continue;
                    };
                    let is_selected = ui.selected == Some(idx);
                    let is_picked = ui.picked.as_ref().is_some_and(|p| p.from == idx);
                    let is_target = ui.drag_target == Some(idx);
                    let fill = if is_target {
                        Rgba::new(0.42, 0.55, 0.30, 0.95)
                    } else if is_selected || is_picked {
                        Rgba::new(0.54, 0.42, 0.18, 0.95)
                    } else if slot.is_empty() {
                        Rgba::new(0.09, 0.11, 0.14, 0.90)
                    } else {
                        Rgba::new(0.16, 0.24, 0.32, 0.95)
                    };
                    push_pixel_rect(&mut mesh, size, clipped.min, clipped.max, fill);
                    if slot.is_empty() || !(r.min.y >= l.viewport.min.y - 0.5 && r.max.y <= l.viewport.max.y + 0.5) {
                        continue;
                    }
                    let label: String = slot.label.chars().take(12).collect();
                    let px = label_px(&label, r.width() * 0.84, r.height() * 0.24, r.width() * 0.10);
                    draw_label(
                        &mut mesh,
                        size,
                        &label,
                        Vec2::new(r.center().x, r.center().y - r.height() * 0.12),
                        px,
                        Rgba::new(1.0, 0.96, 0.88, 0.96),
                    );
                    let count = format!("x{}", slot.count);
                    draw_label(
                        &mut mesh,
                        size,
                        &count,
                        Vec2::new(r.center().x, r.center().y + r.height() * 0.22),
                        px * 0.9,
                        Rgba::new(0.95, 0.84, 0.48, 0.96),
                    );
                }
            } else if matches!(ui.tab, BagTab::Craft | BagTab::Recipes) {
                let list: Vec<usize> = ui.visible_recipes(&data);
                content_h = list.len() as f32 * (l.row_h + l.slot_gap);
                max_scroll = l.max_scroll_rows(list.len());
                if list.is_empty() {
                    let msg = "NO RECIPES MATCH";
                    draw_label(
                        &mut mesh,
                        size,
                        msg,
                        l.viewport.center(),
                        label_px(msg, l.viewport.width() * 0.8, l.touch * 0.3, l.touch * 0.18),
                        Rgba::new(0.80, 0.84, 0.88, 0.90),
                    );
                }
                for (row_i, recipe_i) in list.iter().enumerate() {
                    let r = l.recipe_rect(row_i, ui.scroll);
                    let Some(clipped) = clip_rect(r, l.viewport) else {
                        continue;
                    };
                    let selected = ui.selected_recipe == Some(*recipe_i);
                    push_pixel_rect(
                        &mut mesh,
                        size,
                        clipped.min,
                        clipped.max,
                        if selected { Rgba::new(0.50, 0.38, 0.16, 0.95) } else { Rgba::new(0.12, 0.16, 0.21, 0.94) },
                    );
                    if !(r.min.y >= l.viewport.min.y - 0.5 && r.max.y <= l.viewport.max.y + 0.5) {
                        continue;
                    }
                    let recipe = &data.recipes[*recipe_i];
                    let px = label_px(&recipe.name, r.width() * 0.46, r.height() * 0.42, r.height() * 0.24);
                    draw_label(
                        &mut mesh,
                        size,
                        &recipe.name.chars().take(20).collect::<String>(),
                        Vec2::new(r.min.x + r.width() * 0.25, r.center().y),
                        px,
                        Rgba::new(1.0, 0.97, 0.90, 0.96),
                    );
                    let out = recipe.output.to_uppercase();
                    let opx = label_px(&out, r.width() * 0.48, r.height() * 0.36, r.height() * 0.17);
                    draw_label(
                        &mut mesh,
                        size,
                        &out.chars().take(24).collect::<String>(),
                        Vec2::new(r.min.x + r.width() * 0.75, r.center().y),
                        opx,
                        Rgba::new(0.85, 0.88, 0.92, 0.90),
                    );
                }
            } else {
                let rows: &[&str] = match ui.tab {
                    BagTab::Skills => &["COMBAT", "MINING", "CRAFTING", "EXPLORATION", "SOCIAL", "CLASS PATH"],
                    BagTab::Map => &["WORLD MAP - OPEN THE MAP TAB"],
                    BagTab::Mods => &["NO MODS INSTALLED", "MOD FOLDER: USERDATA/MODS"],
                    BagTab::Setup => &["TOUCH KEYBINDS", "TOUCH SETTINGS", "GRAPHICS", "AUDIO"],
                    _ => &[],
                };
                let len = rows.len().max(ui.list_len(ui.tab));
                content_h = len as f32 * (l.row_h + l.slot_gap);
                max_scroll = l.max_scroll_rows(len);
                for (row_i, text) in rows.iter().enumerate() {
                    let r = l.recipe_rect(row_i, ui.scroll);
                    let Some(clipped) = clip_rect(r, l.viewport) else {
                        continue;
                    };
                    push_pixel_rect(&mut mesh, size, clipped.min, clipped.max, Rgba::new(0.11, 0.15, 0.20, 0.94));
                    if !(r.min.y >= l.viewport.min.y - 0.5 && r.max.y <= l.viewport.max.y + 0.5) {
                        continue;
                    }
                    let px = label_px(text, r.width() * 0.88, r.height() * 0.42, r.height() * 0.24);
                    draw_label(&mut mesh, size, text, r.center(), px, Rgba::new(0.95, 0.93, 0.86, 0.95));
                }
            }
            // Scroll bar.
            let rail_x = l.viewport.max.x + l.slot_gap;
            push_pixel_rect(
                &mut mesh,
                size,
                Vec2::new(rail_x, l.viewport.min.y),
                Vec2::new(rail_x + l.scrollbar_w, l.viewport.max.y),
                Rgba::new(0.18, 0.22, 0.28, 0.60),
            );
            let (top, thumb_h) = l.scroll_thumb(ui.scroll, max_scroll, content_h);
            push_pixel_rect(
                &mut mesh,
                size,
                Vec2::new(rail_x, top),
                Vec2::new(rail_x + l.scrollbar_w, top + thumb_h),
                Rgba::new(0.92, 0.76, 0.38, 0.92),
            );
            // Bottom bar: drop button and hint.
            push_pixel_rect(&mut mesh, size, l.drop.min, l.drop.max, Rgba::new(0.52, 0.22, 0.20, 0.96));
            draw_label(
                &mut mesh,
                size,
                "DROP",
                l.drop.center(),
                label_px("DROP", l.drop.width() * 0.7, l.drop.height() * 0.42, l.drop.height() * 0.28),
                Rgba::new(1.0, 0.96, 0.90, 0.98),
            );
            let hint = if let Some(picked) = &ui.picked {
                format!("HOLDING HALF x{} - TAP A SLOT", picked.amount)
            } else if ui.selected.is_some() {
                "SELECTED - TAP DROP OR DRAG".to_owned()
            } else {
                "DRAG TO MOVE - HOLD TO SPLIT".to_owned()
            };
            let hint_x0 = l.drop.max.x + l.slot_gap;
            let hint_w = (l.bottom.max.x - hint_x0).max(1.0);
            let hpx = label_px(&hint, hint_w * 0.95, l.bottom.height() * 0.38, l.bottom.height() * 0.18);
            draw_label(
                &mut mesh,
                size,
                &hint,
                Vec2::new(hint_x0 + hint_w * 0.5, l.bottom.center().y),
                hpx,
                Rgba::new(0.85, 0.90, 0.95, 0.92),
            );
            if self.model.len() < mesh.vertices().len() {
                self.model = renderer.create_dynamic_model(mesh.vertices().len() * 2);
            }
            renderer.update_model(&self.model, &mesh, 0);
            self.mesh = mesh;
            return;
        }

        // Draw the on-screen buttons. When the HUD is hidden only MENU stays so
        // the player can open Settings and turn it back on.
        if visual.pad_connected {
            let safe = layout.safe;
            let d = layout.density;
            draw_label(
                &mut mesh,
                size,
                "CONTROLLER CONNECTED",
                Vec2::new(size.x * 0.5, safe.min.y + 22.0 * d),
                (8.5 * d).max(1.5),
                Rgba::new(0.75, 0.95, 0.80, 0.95),
            );
        }
        for i in 0..BTN_COUNT {
            if visual.pad_connected || (visual.hide_hud && i != BTN_MENU) {
                continue;
            }
            let r = layout.button_radii[i];
            let center = layout.button_centers[i];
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

        if !visual.hide_hud && !visual.pad_connected {
            // Joystick base and knob.
            let c = layout.stick_center;
            let r = layout.stick_radius;
            push_pixel_rect(
                &mut mesh,
                size,
                c - Vec2::broadcast(r),
                c + Vec2::broadcast(r),
                Rgba::new(0.45, 0.55, 0.75, 0.22),
            );
            let knob_c = c + visual.stick_offset;
            let knob_half = Vec2::broadcast(r * 0.42);
            push_pixel_rect(
                &mut mesh,
                size,
                knob_c - knob_half,
                knob_c + knob_half,
                Rgba::new(0.75, 0.85, 1.0, 0.55),
            );
        }

        // Phone HUD in the world: bars, compass, minimap, crosshair, readout.
        if hud.in_world && !visual.hide_hud && !visual.pad_connected {
            let safe = layout.safe;
            let d = layout.density;
            // Health, stamina and XP bars, top-left inside the safe area.
            let bar_x = safe.min.x + 10.0 * d;
            let bar_y = safe.min.y + 10.0 * d;
            let bar_w = (safe.width() * 0.24).clamp(70.0 * d, 190.0 * d);
            let bar_h = 5.0 * d;
            let gap = 9.0 * d;
            let bar_border = bar_h * 0.28;
            draw_label_left(
                &mut mesh,
                size,
                "HP",
                Vec2::new(bar_x, bar_y + bar_border),
                1.3 * d,
                Rgba::new(1.0, 0.85, 0.85, 0.9),
            );
            draw_bar(
                &mut mesh,
                size,
                Vec2::new(bar_x + 13.0 * d, bar_y),
                bar_w,
                bar_h,
                hud.health,
                Rgba::new(0.85, 0.18, 0.18, 0.95),
            );
            draw_bar(
                &mut mesh,
                size,
                Vec2::new(bar_x + 13.0 * d, bar_y + bar_h + gap),
                bar_w,
                bar_h,
                hud.energy,
                Rgba::new(0.92, 0.78, 0.22, 0.95),
            );
            draw_bar(
                &mut mesh,
                size,
                Vec2::new(bar_x + 13.0 * d, bar_y + 2.0 * (bar_h + gap)),
                bar_w,
                bar_h,
                hud.xp,
                Rgba::new(0.30, 0.60, 0.95, 0.95),
            );
            // Corner readout: tier and frame rate (can be turned off).
            if hud.show_readout {
                let px = 1.5 * d;
                let text = if hud.fps > 0 {
                    format!("{} {} FPS", hud.quality, hud.fps)
                } else {
                    format!("{}", hud.quality)
                };
                draw_label_left(
                    &mut mesh,
                    size,
                    &text,
                    Vec2::new(bar_x, bar_y + 3.0 * (bar_h + gap) + 3.0 * d),
                    px,
                    Rgba::new(0.90, 0.92, 0.98, 0.82),
                );
            }
            // Compass strip, top centre.
            let comp_w = (safe.width() * 0.26).clamp(110.0 * d, 220.0 * d);
            let comp_h = 16.0 * d;
            let comp_cx = safe.center().x;
            let comp_y = safe.min.y + 8.0 * d;
            push_pixel_rect(
                &mut mesh,
                size,
                Vec2::new(comp_cx - comp_w * 0.5, comp_y),
                Vec2::new(comp_cx + comp_w * 0.5, comp_y + comp_h),
                Rgba::new(0.04, 0.05, 0.08, 0.45),
            );
            let deg = hud.yaw.to_degrees().rem_euclid(360.0);
            let cardinals = ["N", "E", "S", "W"];
            let idx = (((deg + 45.0) / 90.0).floor() as usize) % 4;
            draw_label(
                &mut mesh,
                size,
                cardinals[idx],
                Vec2::new(comp_cx, comp_y + comp_h * 0.5),
                (comp_h * 0.52 / 7.0).max(1.2),
                Rgba::new(1.0, 0.92, 0.65, 0.95),
            );
            let marker_x = comp_cx + ((deg + 180.0).rem_euclid(360.0) - 180.0) / 180.0 * comp_w * 0.42;
            push_pixel_rect(
                &mut mesh,
                size,
                Vec2::new(marker_x - 1.0 * d, comp_y + comp_h),
                Vec2::new(marker_x + 1.0 * d, comp_y + comp_h + 3.0 * d),
                Rgba::new(1.0, 0.92, 0.65, 0.9),
            );
            // Minimap panel, top-right: frame, N marker, player dot, heading.
            let map = (safe.height() * 0.20).clamp(56.0 * d, 100.0 * d);
            let map_x1 = safe.max.x - 10.0 * d;
            let map_y0 = safe.min.y + 8.0 * d;
            let map_x0 = map_x1 - map;
            push_pixel_rect(
                &mut mesh,
                size,
                Vec2::new(map_x0, map_y0),
                Vec2::new(map_x1, map_y0 + map),
                Rgba::new(0.03, 0.05, 0.07, 0.62),
            );
            let edge = 1.2 * d;
            for (a, b) in [
                (Vec2::new(map_x0, map_y0), Vec2::new(map_x1, map_y0 + edge)),
                (Vec2::new(map_x0, map_y0 + map - edge), Vec2::new(map_x1, map_y0 + map)),
                (Vec2::new(map_x0, map_y0), Vec2::new(map_x0 + edge, map_y0 + map)),
                (Vec2::new(map_x1 - edge, map_y0), Vec2::new(map_x1, map_y0 + map)),
            ] {
                push_pixel_rect(&mut mesh, size, a, b, Rgba::new(0.72, 0.66, 0.42, 0.85));
            }
            draw_label(
                &mut mesh,
                size,
                "N",
                Vec2::new((map_x0 + map_x1) * 0.5, map_y0 + 5.0 * d),
                1.2 * d,
                Rgba::new(1.0, 0.92, 0.65, 0.9),
            );
            let map_c = Vec2::new((map_x0 + map_x1) * 0.5, (map_y0 + map_y0 + map) * 0.5);
            push_pixel_rect(
                &mut mesh,
                size,
                map_c - Vec2::broadcast(2.0 * d),
                map_c + Vec2::broadcast(2.0 * d),
                Rgba::new(0.35, 0.95, 0.55, 0.98),
            );
            let dir = Vec2::new(deg.to_radians().sin(), -deg.to_radians().cos());
            let tip = map_c + dir * map * 0.32;
            push_pixel_rect(
                &mut mesh,
                size,
                tip - Vec2::broadcast(1.5 * d),
                tip + Vec2::broadcast(1.5 * d),
                Rgba::new(1.0, 0.95, 0.75, 0.95),
            );
            // Crosshair, centre of the screen.
            let center = Vec2::new(size.x * 0.5, size.y * 0.5);
            let hl = visual
                .highlight_until
                .and_then(|t| t.elapsed().checked_sub(std::time::Duration::from_millis(0)))
                .map(|e| e < std::time::Duration::from_millis(260))
                .unwrap_or(false);
            let (ch_len, ch_thick, ch_col) = if hl {
                (8.0 * d, 2.0 * d, Rgba::new(1.0, 0.88, 0.45, 0.95))
            } else {
                (6.0 * d, 1.2 * d, Rgba::new(1.0, 1.0, 1.0, 0.80))
            };
            push_pixel_rect(
                &mut mesh,
                size,
                Vec2::new(center.x - ch_len, center.y - ch_thick * 0.5),
                Vec2::new(center.x - 2.0 * d, center.y + ch_thick * 0.5),
                ch_col,
            );
            push_pixel_rect(
                &mut mesh,
                size,
                Vec2::new(center.x + 2.0 * d, center.y - ch_thick * 0.5),
                Vec2::new(center.x + ch_len, center.y + ch_thick * 0.5),
                ch_col,
            );
            push_pixel_rect(
                &mut mesh,
                size,
                Vec2::new(center.x - ch_thick * 0.5, center.y - ch_len),
                Vec2::new(center.x + ch_thick * 0.5, center.y - 2.0 * d),
                ch_col,
            );
            push_pixel_rect(
                &mut mesh,
                size,
                Vec2::new(center.x - ch_thick * 0.5, center.y + 2.0 * d),
                Vec2::new(center.x + ch_thick * 0.5, center.y + ch_len),
                ch_col,
            );
            if hl {
                // Short block highlight: a frame around the crosshair.
                let s = 11.0 * d;
                let b = 1.8 * d;
                for (a, c) in [
                    (Vec2::new(center.x - s, center.y - s), Vec2::new(center.x + s, center.y - s + b)),
                    (Vec2::new(center.x - s, center.y + s - b), Vec2::new(center.x + s, center.y + s)),
                    (Vec2::new(center.x - s, center.y - s), Vec2::new(center.x - s + b, center.y + s)),
                    (Vec2::new(center.x + s - b, center.y - s), Vec2::new(center.x + s, center.y + s)),
                ] {
                    push_pixel_rect(&mut mesh, size, a, c, Rgba::new(1.0, 0.88, 0.45, 0.85));
                }
            }
        }

        // Hotbar slot picker.
        if !visual.hide_hud && !visual.pad_connected && visual.slot_picker {
            for (i, rect) in layout.slot_picker.iter().enumerate() {
                let (min, max) = (rect.min, rect.max);
                push_pixel_rect(&mut mesh, size, min, max, Rgba::new(0.10, 0.10, 0.14, 0.82));
                let border = size.x.min(size.y) * 0.004;
                let c = rect.center();
                let dim = rect;
                for (bmin, bmax) in [
                    (min, Vec2::new(max.x, min.y + border)),
                    (Vec2::new(min.x, max.y - border), max),
                    (min, Vec2::new(min.x + border, max.y)),
                    (Vec2::new(max.x - border, min.y), max),
                ] {
                    push_pixel_rect(&mut mesh, size, bmin, bmax, Rgba::new(0.85, 0.78, 0.45, 0.9));
                }
                let label = format!("{}", i + 1);
                let px = (dim.width() * 0.45 / (label.len() as f32 * 6.0))
                    .min(dim.height() * 0.55 / 7.0);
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
        if !visual.hide_hud && !visual.pad_connected && visual.keyboard_open {
            for key in &layout.keyboard {
                let (min, max) = (key.rect.min, key.rect.max);
                let active = matches!(key.kind, KeyKind::Shift) && visual.shift;
                let color = if active {
                    Rgba::new(0.45, 0.62, 0.36, 0.92)
                } else if matches!(key.kind, KeyKind::Close) {
                    Rgba::new(0.50, 0.22, 0.22, 0.88)
                } else if matches!(key.kind, KeyKind::Enter) {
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
                let dim = key.rect;
                let center = dim.center();
                let px = (dim.width() * 0.78 / (key.label.len() as f32 * 6.0 - 1.0).max(1.0))
                    .min(dim.height() * 0.50 / 7.0)
                    .max(1.5);
                draw_label(
                    &mut mesh,
                    size,
                    &key.label,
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
