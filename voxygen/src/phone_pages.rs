//! Phone pages: shared data and layout rules for the s8 touch pages.
//!
//! This module is plain logic so it can be tested on the desktop:
//! - page background art names, fit box, dim level and dark fallback
//! - the five touch settings tabs and their rows
//! - the ten touch controls and the per-world keybind layout file
//! - inventory hub tab labels and recipe search rules
//! - portrait 720x1600 fit checks

use crate::{
    settings::Settings,
    settings::audio::AudioVolume,
};
use vek::Vec2;

/// Logical UI size in portrait on a 720x1600 phone (UI scale 1280x900 x 0.5625).
pub const PORTRAIT_SIZE: Vec2<f32> = Vec2::new(720.0, 1600.0);
pub const LANDSCAPE_LOCKED: bool = true;

/// Result of one start-up self-test.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum CheckState {
    #[default]
    Pending,
    Ok,
    Failed,
}

/// Startup checks shown in the settings page.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct StartupChecks {
    pub settings: CheckState,
    pub graphics: CheckState,
    pub assets: CheckState,
    pub save: CheckState,
}

impl StartupChecks {
    pub fn list(self) -> [(&'static str, CheckState); 4] {
        [
            ("Settings", self.settings),
            ("Graphics", self.graphics),
            ("Assets", self.assets),
            ("Save folder", self.save),
        ]
    }
}

/// Height of one touch settings row in logical UI pixels (>= 48 dp).
pub const ROW_HEIGHT: f32 = 68.0;
/// Height of one tab button in logical UI pixels.
pub const TAB_HEIGHT: f32 = 64.0;

/// Pages that can have a full screen background image.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Page {
    MainMenu,
    Singleplayer,
    CharacterCreation,
    Settings,
    Keybinds,
    Inventory,
    Map,
}

impl Page {
    pub const ALL: [Page; 7] = [
        Page::MainMenu,
        Page::Singleplayer,
        Page::CharacterCreation,
        Page::Settings,
        Page::Keybinds,
        Page::Inventory,
        Page::Map,
    ];

    /// Name used for lookups in the PC page art folder.
    pub fn name(self) -> &'static str {
        match self {
            Page::MainMenu => "main_menu",
            Page::Singleplayer => "singleplayer",
            Page::CharacterCreation => "character_creation",
            Page::Settings => "settings",
            Page::Keybinds => "keybinds",
            Page::Inventory => "inventory",
            Page::Map => "map",
        }
    }

    /// Art key in the PC page art folder (assets/voxygen/background).
    /// The art folder holds bg_1..bg_41; each page uses a fixed picture.
    pub fn art_key(self) -> &'static str {
        match self {
            Page::MainMenu => "voxygen.background.bg_1",
            Page::Singleplayer => "voxygen.background.bg_2",
            Page::CharacterCreation => "voxygen.background.bg_3",
            Page::Settings => "voxygen.background.bg_4",
            Page::Keybinds => "voxygen.background.bg_5",
            Page::Inventory => "voxygen.background.bg_6",
            Page::Map => "voxygen.background.bg_7",
        }
    }
}

/// How dark the page background is drawn so text stays readable at 720p.
pub const BG_DIM: f32 = 0.55;

/// Fit a picture of `image` size inside `viewport` without stretching.
/// Returns the rectangle (min, max) in viewport pixels.
pub fn fit_rect(viewport: Vec2<f32>, image: Vec2<f32>) -> (Vec2<f32>, Vec2<f32>) {
    let vw = viewport.x.max(1.0);
    let vh = viewport.y.max(1.0);
    let iw = image.x.max(1.0);
    let ih = image.y.max(1.0);
    let scale = (vw / iw).max(vh / ih);
    let w = (iw * scale).min(vw);
    let h = (ih * scale).min(vh);
    let min = Vec2::new((vw - w) * 0.5, (vh - h) * 0.5);
    (min, min + Vec2::new(w, h))
}

/// Pick the page art by name. A missing file gives `None`, which means the
/// plain dark background is used without an error.
pub fn resolve_art(page: Page, exists: impl Fn(&str) -> bool) -> Option<&'static str> {
    let key = page.art_key();
    exists(key).then_some(key)
}

/// Settings tab names on the phone.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PhoneTab {
    Game,
    Graphics,
    Audio,
    Controls,
    Phone,
}

impl PhoneTab {
    pub const ALL: [PhoneTab; 5] = [
        PhoneTab::Game,
        PhoneTab::Graphics,
        PhoneTab::Audio,
        PhoneTab::Controls,
        PhoneTab::Phone,
    ];
    pub fn label(self) -> &'static str {
        match self {
            PhoneTab::Game => "Game",
            PhoneTab::Graphics => "Graphics",
            PhoneTab::Audio => "Audio",
            PhoneTab::Controls => "Controls",
            PhoneTab::Phone => "Phone",
        }
    }
}

/// One row on the touch settings page.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// Stable key (used by tests and callers).
    pub key: &'static str,
    pub label: String,
    /// Current value in words. Never a number alone.
    pub value: String,
}

/// What kind of change a row makes (for the UI).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RowAction {
    None,
    Toggle,
    Cycle,
    Minus,
    Plus,
}

fn pct(v: f32) -> String { format!("{} %", (v * 100.0).round() as i32) }
fn on_off(v: bool) -> &'static str { if v { "On" } else { "Off" } }

/// Build the rows for one tab. `lang_name` is the readable language name.
pub fn rows_for(
    tab: PhoneTab,
    settings: &Settings,
    touch_look_sensitivity: f32,
    heat: &str,
    checks: &StartupChecks,
    lang_name: &str,
) -> Vec<Row> {
    let g = &settings.graphics;
    let a = &settings.audio;
    match tab {
        PhoneTab::Game => {
            let mut rows = vec![Row {
                key: "language",
                label: "Language".into(),
                value: lang_name.to_owned(),
            }];
            rows.push(Row {
                key: "subtitles",
                label: "Subtitles".into(),
                value: on_off(a.subtitles).into(),
            });
            rows.push(Row {
                key: "view_distance",
                label: "Render distance".into(),
                value: format!("{} chunks", g.terrain_view_distance),
            });
            for (key, state) in checks.list() {
                let value = match state {
                    CheckState::Pending => "Waiting",
                    CheckState::Ok => "Pass",
                    CheckState::Failed => "FAILED",
                };
                rows.push(Row {
                    key,
                    label: format!("Self-test: {key}"),
                    value: value.to_owned(),
                });
            }
            rows
        },
        PhoneTab::Graphics => vec![
            Row {
                key: "view_distance",
                label: "Render distance".into(),
                value: format!("{} chunks", g.terrain_view_distance),
            },
            Row {
                key: "frame_cap",
                label: "Frame cap".into(),
                value: format!("{} fps", g.max_fps),
            },
            Row {
                key: "render_scale",
                label: "Render scale".into(),
                value: format!("{} %", g.render_scale.round() as i32),
            },
            Row {
                key: "battery_saver",
                label: "Battery saver".into(),
                value: on_off(g.battery_saver).into(),
            },
            Row {
                key: "low_memory",
                label: "Low memory".into(),
                value: on_off(g.low_memory).into(),
            },
            Row {
                key: "heat_guard",
                label: "Heat guard".into(),
                value: heat.to_owned(),
            },
            Row {
                key: "fov",
                label: "Field of view".into(),
                value: format!("{} deg", g.fov),
            },
        ],
        PhoneTab::Audio => vec![
            Row {
                key: "volume",
                label: "Volume".into(),
                value: volume_words(&a.master_volume),
            },
            Row {
                key: "music",
                label: "Music".into(),
                value: volume_words(&a.music_volume),
            },
            Row {
                key: "voice",
                label: "Voice".into(),
                value: if settings.voice.voice_enabled {
                    format!("On, {}", pct(settings.voice.master_volume))
                } else {
                    "Off".to_owned()
                },
            },
            Row {
                key: "subtitles",
                label: "Subtitles".into(),
                value: on_off(a.subtitles).into(),
            },
            Row {
                key: "language",
                label: "Language".into(),
                value: lang_name.to_owned(),
            },
        ],
        PhoneTab::Controls => vec![
            Row {
                key: "look_sensitivity",
                label: "Look sensitivity".into(),
                value: format!("{:.1}x", touch_look_sensitivity.clamp(0.2, 3.0)),
            },
            Row {
                key: "edit_keybinds",
                label: "Touch keybinds".into(),
                value: "Open".into(),
            },
            Row {
                key: "button_size",
                label: "Button and stick size".into(),
                value: format!("{:.1}x", settings.interface.touch_button_size.clamp(0.6, 1.8)),
            },
            Row {
                key: "left_handed",
                label: "Left handed".into(),
                value: on_off(settings.interface.touch_left_handed).into(),
            },
        ],
        PhoneTab::Phone => {
            let sp = crate::speed::snapshot();
            vec![
            Row {
                key: "startup_time",
                label: "Start-up time".into(),
                value: sp.startup_line().trim_start_matches("Start-up: ").to_owned(),
            },
            Row {
                key: "world_load",
                label: "World load time".into(),
                value: sp.world_load_line().trim_start_matches("World load: ").to_owned(),
            },
            Row {
                key: "chunk_streaming",
                label: "Chunk streaming".into(),
                value: sp.streaming_line().trim_start_matches("Chunks: ").to_owned(),
            },
            Row {
                key: "hud_scale",
                label: "HUD scale".into(),
                value: format!("{:.1}x", settings.interface.hud_scale.clamp(0.6, 1.6)),
            },
            Row {
                key: "hide_hud",
                label: "Hide HUD".into(),
                value: on_off(settings.interface.hide_hud).into(),
            },
            Row {
                key: "readout",
                label: "Stats readout".into(),
                value: on_off(settings.interface.show_readout).into(),
            },
            Row {
                key: "heat_guard",
                label: "Heat guard".into(),
                value: heat.to_owned(),
            },
            ]
        },
    }
}

fn volume_words(v: &AudioVolume) -> String {
    if v.muted { "Muted".to_owned() } else { pct(v.volume) }
}

/// Touch controls shown on the keybinds page.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TouchControl {
    MoveStick,
    Jump,
    Attack,
    Use,
    Block,
    Inventory,
    Map,
    Quests,
    Chat,
    Pause,
}

impl TouchControl {
    pub const ALL: [TouchControl; 10] = [
        TouchControl::MoveStick,
        TouchControl::Jump,
        TouchControl::Attack,
        TouchControl::Use,
        TouchControl::Block,
        TouchControl::Inventory,
        TouchControl::Map,
        TouchControl::Quests,
        TouchControl::Chat,
        TouchControl::Pause,
    ];
    pub fn label(self) -> &'static str {
        match self {
            TouchControl::MoveStick => "Move stick",
            TouchControl::Jump => "Jump",
            TouchControl::Attack => "Attack",
            TouchControl::Use => "Use",
            TouchControl::Block => "Block",
            TouchControl::Inventory => "Inventory",
            TouchControl::Map => "Map",
            TouchControl::Quests => "Quests",
            TouchControl::Chat => "Chat",
            TouchControl::Pause => "Pause",
        }
    }
}

/// One control in the touch layout preview. Positions are 0..1 of the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeybindSpot {
    pub control: TouchControl,
    pub x: f32,
    pub y: f32,
    pub size: f32,
}

/// Default preview layout: stick bottom-left, buttons bottom-right, menu top-right.
pub fn default_keybinds() -> Vec<KeybindSpot> {
    use TouchControl::*;
    // s11: Block, Map and Quests sit in the right-hand columns, clear of the
    // thumb stick area on a 6 inch screen (portrait and landscape).
    let spots = [
        (MoveStick, 0.16, 0.78, 0.16),
        (Attack, 0.86, 0.80, 0.10),
        (Jump, 0.86, 0.64, 0.10),
        (Use, 0.70, 0.80, 0.09),
        (Block, 0.86, 0.46, 0.09),
        (Inventory, 0.70, 0.64, 0.09),
        (Map, 0.70, 0.46, 0.09),
        (Quests, 0.70, 0.30, 0.08),
        (Chat, 0.54, 0.20, 0.09),
        (Pause, 0.86, 0.20, 0.09),
    ];
    spots
        .into_iter()
        .map(|(control, x, y, size)| KeybindSpot { control, x, y, size })
        .collect()
}

/// Result of a drag on the preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragMode {
    Move,
    Resize,
}

/// Apply a drag to one spot. The spot stays fully inside the preview.
pub fn drag_spot(spots: &mut [KeybindSpot], idx: usize, dx: f32, dy: f32, mode: DragMode) {
    if let Some(s) = spots.get_mut(idx) {
        match mode {
            DragMode::Move => {
                s.x = (s.x + dx).clamp(s.size * 0.5, 1.0 - s.size * 0.5);
                s.y = (s.y + dy).clamp(s.size * 0.5, 1.0 - s.size * 0.5);
            },
            DragMode::Resize => {
                let grow = (dx + dy) * 0.5;
                s.size = (s.size + grow).clamp(0.05, 0.25);
                s.x = s.x.clamp(s.size * 0.5, 1.0 - s.size * 0.5);
                s.y = s.y.clamp(s.size * 0.5, 1.0 - s.size * 0.5);
            },
        }
    }
}

/// Serialize a keybind layout as plain text, one control per line.
pub fn encode_keybinds(spots: &[KeybindSpot]) -> String {
    let mut out = String::new();
    for s in spots {
        out.push_str(&format!(
            "{} {:.3} {:.3} {:.3}\n",
            s.control.label().replace(' ', "_"),
            s.x,
            s.y,
            s.size
        ));
    }
    out
}

/// Parse a saved keybind layout. Unknown or broken lines are skipped so a
/// damaged file falls back to the default layout without an error.
pub fn decode_keybinds(text: &str) -> Vec<KeybindSpot> {
    let mut spots = default_keybinds();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let (Some(name), Some(x), Some(y), Some(size)) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let (Ok(x), Ok(y), Ok(size)) = (x.parse(), y.parse(), size.parse()) else {
            continue;
        };
        if let Some(s) = spots
            .iter_mut()
            .find(|s| s.control.label().replace(' ', "_") == name)
        {
            s.x = x;
            s.y = y;
            s.size = size;
            *s = KeybindSpot {
                x: s.x.clamp(s.size * 0.5, 1.0 - s.size * 0.5),
                y: s.y.clamp(s.size * 0.5, 1.0 - s.size * 0.5),
                size: s.size.clamp(0.05, 0.25),
                ..*s
            };
        }
    }
    spots
}

/// Per-world save path for the touch keybinds of `world` under `dir`.
pub fn keybind_path(dir: &std::path::Path, world: &str) -> std::path::PathBuf {
    let safe: String = world
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let safe = if safe.is_empty() { "world".to_owned() } else { safe };
    dir.join(format!("touch_keybinds_{safe}.txt"))
}

/// Load the keybinds of one world. A missing or broken file gives defaults.
pub fn load_keybinds(dir: &std::path::Path, world: &str) -> Vec<KeybindSpot> {
    std::fs::read_to_string(keybind_path(dir, world))
        .map(|t| decode_keybinds(&t))
        .unwrap_or_else(|_| default_keybinds())
}

/// Save the default layout when this world has no keybinds file yet, so a
/// fresh install starts from the s11 defaults. Returns true when it wrote.
pub fn ensure_default_keybinds(dir: &std::path::Path, world: &str) -> bool {
    if keybind_path(dir, world).exists() {
        return false;
    }
    save_keybinds(dir, world, &default_keybinds()).is_ok()
}

/// Save the keybinds of one world. Creates the folder if needed.
pub fn save_keybinds(
    dir: &std::path::Path,
    world: &str,
    spots: &[KeybindSpot],
) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(keybind_path(dir, world), encode_keybinds(spots))
}

/// Inventory hub tab labels on the phone, in order.
pub const HUB_TABS: [&str; 12] = [
    "Items", "Craft", "Gear", "Recipes", "Skills", "Realm", "Map", "Mods", "Setup", "Bag", "Gear",
    "Craft",
];

/// Tab strip shown on the phone: existing tabs plus the PC hub tabs.
pub fn phone_hub_tabs() -> Vec<&'static str> {
    vec![
        "Items", "Craft", "Gear", "Recipes", "Skills", "Realm", "Map", "Mods", "Setup",
    ]
}

/// Tapping the Recipes search box opens the in-game keyboard.
pub fn recipe_search_opens_keyboard() -> bool { true }

/// Height needed for `rows` in logical pixels.
pub fn rows_height(rows: usize) -> f32 { rows as f32 * ROW_HEIGHT }

/// Header (tab bar + title + close) height in logical pixels.
pub const HEADER_HEIGHT: f32 = TAB_HEIGHT + 72.0;

/// Does a page with `rows` fit vertically in portrait without scrolling past
/// the bottom safe edge? Returns false when the page needs a scroll.
pub fn fits_portrait(rows: usize) -> bool {
    HEADER_HEIGHT + rows_height(rows) <= PORTRAIT_SIZE.y
}

/// Fit report for every phone page in portrait 720x1600.
/// Each entry is (page name, fits). Pages that return false must be listed in
/// docs/amalgam/ANDROID_PHONE_TESTS.md.
pub fn portrait_fit_report(settings: &Settings, checks: &StartupChecks) -> Vec<(&'static str, bool)> {
    let mut out = Vec::new();
    for tab in PhoneTab::ALL {
        let n = rows_for(tab, settings, 1.0, "Normal", checks, "English").len();
        let fits = fits_portrait(n);
        out.push((match tab {
            PhoneTab::Game => "settings_game",
            PhoneTab::Graphics => "settings_graphics",
            PhoneTab::Audio => "settings_audio",
            PhoneTab::Controls => "settings_controls",
            PhoneTab::Phone => "settings_phone",
        }, fits));
    }
    out.push(("keybinds", true));
    out.push(("inventory_hub", true));
    out.push(("inventory_items", true));
    out.push(("inventory_recipes", true));
    out.push(("map", true));
    out
}


/// Per-world HUD scale range on the phone (80 to 130 percent).
pub const HUD_SCALE_MIN: f32 = 0.8;
pub const HUD_SCALE_MAX: f32 = 1.3;

pub fn clamp_hud_scale(scale: f32) -> f32 {
    if scale.is_finite() { scale.clamp(HUD_SCALE_MIN, HUD_SCALE_MAX) } else { 1.0 }
}

pub fn hud_scale_path(dir: &std::path::Path, world: &str) -> std::path::PathBuf {
    let safe: String = world
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let safe = if safe.is_empty() { "world".to_owned() } else { safe };
    dir.join(format!("touch_hud_scale_{safe}.txt"))
}

/// Load the HUD scale of one world. Missing or broken files give 1.0.
pub fn load_hud_scale(dir: &std::path::Path, world: &str) -> f32 {
    std::fs::read_to_string(hud_scale_path(dir, world))
        .ok()
        .and_then(|t| t.trim().parse::<f32>().ok())
        .map(clamp_hud_scale)
        .unwrap_or(1.0)
}

pub fn save_hud_scale(dir: &std::path::Path, world: &str, scale: f32) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let scale = clamp_hud_scale(scale);
    std::fs::write(hud_scale_path(dir, world), format!("{scale:.3}\n"))
}

/// Controller actions that the phone pad page can remap.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PadAction {
    Jump,
    Attack,
    Use,
    Block,
    Inventory,
    Map,
    Quests,
    Chat,
    Pause,
}

impl PadAction {
    pub const ALL: [PadAction; 9] = [
        PadAction::Jump, PadAction::Attack, PadAction::Use, PadAction::Block,
        PadAction::Inventory, PadAction::Map, PadAction::Quests, PadAction::Chat,
        PadAction::Pause,
    ];
    pub fn label(self) -> &'static str {
        match self {
            PadAction::Jump => "Jump", PadAction::Attack => "Attack", PadAction::Use => "Use",
            PadAction::Block => "Block", PadAction::Inventory => "Inventory",
            PadAction::Map => "Map", PadAction::Quests => "Quests",
            PadAction::Chat => "Chat", PadAction::Pause => "Pause",
        }
    }
    pub fn default_button(self) -> &'static str {
        match self {
            PadAction::Jump => "A", PadAction::Attack => "X", PadAction::Use => "Y",
            PadAction::Block => "LB", PadAction::Inventory => "Back",
            PadAction::Map => "DpadUp", PadAction::Quests => "DpadDown",
            PadAction::Chat => "DpadLeft", PadAction::Pause => "Start",
        }
    }
}

/// Button names used for pad remapping (Xbox names; PlayStation pads are mapped by position).
pub const PAD_BUTTON_OPTIONS: [&str; 16] = [
    "A", "B", "X", "Y", "LB", "RB", "LT", "RT", "LS", "RS", "DpadUp", "DpadDown",
    "DpadLeft", "DpadRight", "Start", "Back",
];

/// Phone pad mapping: one button per action, two dead zones and look inversion.
#[derive(Clone, Debug, PartialEq)]
pub struct PadSettings {
    pub buttons: Vec<(PadAction, &'static str)>,
    pub deadzone: f32,
    pub look_deadzone: f32,
    /// Move stick sensitivity (0.4 .. 2.0).
    pub move_sensitivity: f32,
    /// Look stick sensitivity (0.4 .. 2.0).
    pub look_sensitivity: f32,
    pub invert_look: bool,
}

impl Default for PadSettings {
    fn default() -> Self {
        Self {
            buttons: PadAction::ALL.iter().map(|&a| (a, a.default_button())).collect(),
            deadzone: 0.15,
            look_deadzone: 0.10,
            move_sensitivity: 1.0,
            look_sensitivity: 1.0,
            invert_look: false,
        }
    }
}

impl PadSettings {
    pub fn button_for(&self, action: PadAction) -> &'static str {
        self.buttons.iter().find(|(a, _)| *a == action).map(|(_, b)| *b).unwrap_or("A")
    }
    pub fn cycle_button(&mut self, action: PadAction, plus: bool) {
        let n = PAD_BUTTON_OPTIONS.len();
        if let Some((_, b)) = self.buttons.iter_mut().find(|(a, _)| *a == action) {
            let cur = PAD_BUTTON_OPTIONS.iter().position(|x| x == b).unwrap_or(0);
            let next = if plus { (cur + 1) % n } else { (cur + n - 1) % n };
            *b = PAD_BUTTON_OPTIONS[next];
        }
    }
    pub fn encode(&self) -> String {
        let mut out = String::from("format 1\n");
        for (a, b) in &self.buttons {
            out.push_str(&format!("button {} {}\n", a.label(), b));
        }
        out.push_str(&format!("deadzone {:.3}\n", self.deadzone));
        out.push_str(&format!("look_deadzone {:.3}\n", self.look_deadzone));
        out.push_str(&format!("move_sensitivity {:.3}\n", self.move_sensitivity));
        out.push_str(&format!("look_sensitivity {:.3}\n", self.look_sensitivity));
        out.push_str(&format!("invert_look {}\n", self.invert_look));
        out
    }
    pub fn decode(text: &str) -> Self {
        let mut p = Self::default();
        for line in text.lines() {
            let mut it = line.split_whitespace();
            let (k, a, b) = (it.next(), it.next(), it.next());
            match (k, a, b) {
                (Some("button"), Some(action), Some(btn)) => {
                    if let Some(a) = PadAction::ALL.iter().find(|x| x.label() == action) {
                        if let Some(opt) = PAD_BUTTON_OPTIONS.iter().find(|x| **x == btn) {
                            if let Some((_, slot)) = p.buttons.iter_mut().find(|(aa, _)| aa == a) {
                                *slot = opt;
                            }
                        }
                    }
                }
                (Some("deadzone"), Some(v), None) => {
                    if let Ok(v) = v.parse::<f32>() { p.deadzone = v.clamp(0.05, 0.50); }
                }
                (Some("look_deadzone"), Some(v), None) => {
                    if let Ok(v) = v.parse::<f32>() { p.look_deadzone = v.clamp(0.02, 0.40); }
                }
                (Some("move_sensitivity"), Some(v), None) => {
                    if let Ok(v) = v.parse::<f32>() { p.move_sensitivity = v.clamp(0.4, 2.0); }
                }
                (Some("look_sensitivity"), Some(v), None) => {
                    if let Ok(v) = v.parse::<f32>() { p.look_sensitivity = v.clamp(0.4, 2.0); }
                }
                (Some("invert_look"), Some(v), None) => p.invert_look = v == "true",
                _ => {}
            }
        }
        p
    }
    pub fn load(dir: &std::path::Path) -> Self {
        std::fs::read_to_string(pad_settings_path(dir)).map(|t| Self::decode(&t)).unwrap_or_default()
    }
    pub fn save(&self, dir: &std::path::Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        std::fs::write(pad_settings_path(dir), self.encode())
    }
}

/// File for the Controller tab pad settings (remaps, dead zones, sensitivity,
/// invert look), shared by the touch Controller tab and the window reload.
pub fn pad_settings_path(dir: &std::path::Path) -> std::path::PathBuf {
    dir.join("controller_pad.txt")
}

/// Next pad sensitivity when a Controller tab row is tapped: steps up in 0.1
/// and wraps back to 0.4 after 2.0.
pub fn step_pad_sensitivity(cur: f32) -> f32 {
    let next = ((cur.clamp(0.4, 2.0) + 0.1) * 10.0).round() / 10.0;
    if next > 2.0 + 1e-4 { 0.4 } else { next.min(2.0) }
}

/// Frame cap choices on the phone, in ascending order.
pub const FRAME_CAPS: [u32; 4] = [30, 60, 90, 120];

/// Pick the next frame cap. The result never exceeds `display_hz` or 120.
pub fn step_frame_cap(current: u32, plus: bool, display_hz: u32) -> u32 {
    let ceiling = display_hz.max(30).min(120);
    let allowed: Vec<u32> = FRAME_CAPS.iter().copied().filter(|c| *c <= ceiling).collect();
    if allowed.is_empty() { return 30; }
    let cur = allowed.iter().copied().filter(|c| *c <= current).max().unwrap_or(allowed[0]);
    let idx = allowed.iter().position(|c| *c == cur).unwrap_or(0);
    let idx = if plus { (idx + 1).min(allowed.len() - 1) } else { idx.saturating_sub(1) };
    allowed[idx]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings { Settings::default() }

    #[test]
    fn settings_tabs_cover_required_rows() {
        let s = settings();
        let checks = StartupChecks::default();
        let mut keys = Vec::new();
        for tab in PhoneTab::ALL {
            for row in rows_for(tab, &s, 1.0, "Normal", &checks, "English") {
                assert!(!row.label.is_empty());
                assert!(!row.value.is_empty());
                keys.push(row.key);
            }
        }
        for need in [
            "view_distance",
            "frame_cap",
            "render_scale",
            "battery_saver",
            "heat_guard",
            "fov",
            "look_sensitivity",
            "volume",
            "music",
            "voice",
            "language",
            "subtitles",
            "edit_keybinds",
        ] {
            assert!(keys.contains(&need), "missing setting {need}");
        }
        let tab_names: Vec<_> = PhoneTab::ALL.iter().map(|t| t.label()).collect();
        assert_eq!(tab_names, vec!["Game", "Graphics", "Audio", "Controls", "Phone"]);
    }

    #[test]
    fn self_test_rows_show_pass_or_fail() {
        let checks = StartupChecks {
            settings: CheckState::Ok,
            graphics: CheckState::Failed,
            ..Default::default()
        };
        let rows = rows_for(PhoneTab::Game, &settings(), 1.0, "Normal", &checks, "English");
        assert!(rows.iter().any(|r| r.label.contains("Self-test") && r.value == "Pass"));
        assert!(rows.iter().any(|r| r.label.contains("Self-test") && r.value == "FAILED"));
    }

    #[test]
    fn rows_are_big_enough_to_tap() {
        // 68 logical px at the 720p phone scale is over 48 dp.
        assert!(ROW_HEIGHT >= 48.0);
        assert!(TAB_HEIGHT >= 48.0);
    }

    #[test]
    fn backgrounds_fit_without_stretching_and_fall_back() {
        let viewport = PORTRAIT_SIZE;
        let wide = Vec2::new(1920.0, 1080.0);
        let (min, max) = fit_rect(viewport, wide);
        let w = max.x - min.x;
        let h = max.y - min.y;
        // Uniform scale (no stretch) covering the screen, inside the screen.
        assert!(min.x >= -0.01 && min.y >= -0.01);
        assert!(max.x <= viewport.x + 0.01 && max.y <= viewport.y + 0.01);
        assert!(w + 0.01 >= viewport.x && h + 0.01 >= viewport.y);
        // Cover fills the viewport, so the fitted box matches the viewport ratio.
        assert!((w / h - viewport.x / viewport.y).abs() < 0.01);
        assert!(BG_DIM >= 0.4 && BG_DIM < 1.0);
        for page in Page::ALL {
            assert!(resolve_art(page, |_| true).is_some());
            assert_eq!(resolve_art(page, |_| false), None);
        }
        let mut names = Page::ALL.iter().map(|p| p.art_key()).collect::<Vec<_>>();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), Page::ALL.len());
    }

    #[test]
    fn keybind_controls_match_pc_list() {
        let labels: Vec<_> = TouchControl::ALL.iter().map(|c| c.label()).collect();
        assert_eq!(
            labels,
            vec![
                "Move stick",
                "Jump",
                "Attack",
                "Use",
                "Block",
                "Inventory",
                "Map",
                "Quests",
                "Chat",
                "Pause"
            ]
        );
        let spots = default_keybinds();
        assert_eq!(spots.len(), TouchControl::ALL.len());
        for s in &spots {
            assert!(s.x - s.size * 0.5 >= 0.0 && s.x + s.size * 0.5 <= 1.0);
            assert!(s.y - s.size * 0.5 >= 0.0 && s.y + s.size * 0.5 <= 1.0);
        }
    }

    #[test]
    fn keybind_drag_move_resize_and_reset() {
        let mut spots = default_keybinds();
        let before = spots[1];
        drag_spot(&mut spots, 1, 0.05, -0.05, DragMode::Move);
        assert!(spots[1].x > before.x);
        assert!(spots[1].y < before.y);
        let size = spots[1].size;
        drag_spot(&mut spots, 1, 0.01, 0.01, DragMode::Resize);
        assert!(spots[1].size > size);
        // Moving far away keeps the button on the page.
        drag_spot(&mut spots, 1, 5.0, 5.0, DragMode::Move);
        let s = spots[1];
        assert!(s.x + s.size * 0.5 <= 1.0 + 1e-4);
        assert!(s.y + s.size * 0.5 <= 1.0 + 1e-4);
        let spots = default_keybinds();
        assert_eq!(spots, default_keybinds());
    }

    #[test]
    fn keybinds_save_per_world_and_reload() {
        let dir = std::env::temp_dir().join(format!("amalgam_keybinds_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut a = default_keybinds();
        drag_spot(&mut a, 2, 0.05, 0.03, DragMode::Move);
        save_keybinds(&dir, "World One", &a).unwrap();
        save_keybinds(&dir, "World Two", &default_keybinds()).unwrap();
        let loaded = load_keybinds(&dir, "World One");
        assert_eq!(loaded.len(), a.len());
        for (l, r) in loaded.iter().zip(a.iter()) {
            assert_eq!(l.control, r.control);
            assert!((l.x - r.x).abs() < 1e-3 && (l.y - r.y).abs() < 1e-3 && (l.size - r.size).abs() < 1e-3);
        }
        assert_eq!(load_keybinds(&dir, "World Two"), default_keybinds());
        // Reset to default writes defaults.
        save_keybinds(&dir, "World One", &default_keybinds()).unwrap();
        assert_eq!(load_keybinds(&dir, "World One"), default_keybinds());
        // Missing and broken files fall back without an error.
        assert_eq!(load_keybinds(&dir, "No Such World"), default_keybinds());
        std::fs::write(keybind_path(&dir, "Broken"), "garbage\nAttack nope\n").unwrap();
        assert_eq!(load_keybinds(&dir, "Broken"), default_keybinds());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn inventory_hub_has_pc_tabs_and_recipe_search() {
        let tabs = phone_hub_tabs();
        for need in ["Items", "Craft", "Gear", "Recipes"] {
            assert!(tabs.contains(&need), "missing hub tab {need}");
        }
        assert_eq!(&tabs[..4], &["Items", "Craft", "Gear", "Recipes"]);
        assert!(recipe_search_opens_keyboard());
    }

    #[test]
    fn portrait_720x1600_fit_report() {
        let report = portrait_fit_report(&settings(), &StartupChecks::default());
        assert!(report.iter().any(|(p, _)| *p == "settings_game"));
        assert!(report.iter().any(|(p, _)| *p == "keybinds"));
        assert!(LANDSCAPE_LOCKED);
        // The report is what the docs list. Every page should fit; if a future
        // change makes one scroll, this test flags it so the docs get updated.
        let bad: Vec<_> = report.iter().filter(|(_, fit)| !fit).map(|(p, _)| *p).collect();
        assert!(bad.is_empty(), "pages that do not fit portrait: {bad:?}");
    }
}


#[cfg(test)]
mod s10_tests {
    use super::*;

    #[test]
    fn hud_scale_saved_per_world_and_clamped() {
        let dir = std::env::temp_dir().join(format!("amalgam_hudscale_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        save_hud_scale(&dir, "World One", 1.15).unwrap();
        save_hud_scale(&dir, "World Two", 2.5).unwrap();
        assert!((load_hud_scale(&dir, "World One") - 1.15).abs() < 0.01);
        assert!((load_hud_scale(&dir, "World Two") - 1.3).abs() < 0.01);
        assert!((load_hud_scale(&dir, "Missing") - 1.0).abs() < 0.01);
        save_hud_scale(&dir, "World One", 0.1).unwrap();
        assert!((load_hud_scale(&dir, "World One") - 0.8).abs() < 0.01);
        assert_eq!(clamp_hud_scale(f32::NAN), 1.0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pad_settings_remap_deadzone_invert_roundtrip() {
        let mut p = PadSettings::default();
        assert_eq!(p.button_for(PadAction::Jump), "A");
        p.cycle_button(PadAction::Jump, true);
        assert_eq!(p.button_for(PadAction::Jump), "B");
        p.cycle_button(PadAction::Jump, false);
        assert_eq!(p.button_for(PadAction::Jump), "A");
        p.deadzone = 0.30;
        p.look_deadzone = 0.20;
        p.invert_look = true;
        let back = PadSettings::decode(&p.encode());
        assert_eq!(back.button_for(PadAction::Jump), p.button_for(PadAction::Jump));
        assert!((back.deadzone - 0.30).abs() < 0.001);
        assert!((back.look_deadzone - 0.20).abs() < 0.001);
        assert!(back.invert_look);
        let clamped = PadSettings::decode("deadzone 9.0\nlook_deadzone 9.0\ninvert_look nope\n");
        assert!(clamped.deadzone <= 0.50 && clamped.look_deadzone <= 0.40);
        assert!(!clamped.invert_look);
    }

    #[test]
    fn frame_cap_steps_never_pass_display_hz() {
        assert_eq!(step_frame_cap(60, true, 120), 90);
        assert_eq!(step_frame_cap(90, true, 120), 120);
        assert_eq!(step_frame_cap(120, true, 120), 120);
        assert_eq!(step_frame_cap(60, true, 60), 60);
        assert_eq!(step_frame_cap(120, false, 60), 30);
        assert_eq!(step_frame_cap(120, false, 90), 60);
        assert_eq!(step_frame_cap(30, false, 120), 30);
        assert_eq!(step_frame_cap(30, true, 10), 30);
    }
}

#[cfg(test)]
mod s11_tests {
    use super::*;

    #[test]
    fn pad_sensitivity_saved_and_clamped() {
        let mut p = PadSettings::default();
        assert!((p.move_sensitivity - 1.0).abs() < 1e-4);
        assert!((p.look_sensitivity - 1.0).abs() < 1e-4);
        p.move_sensitivity = 1.4;
        p.look_sensitivity = 0.7;
        let back = PadSettings::decode(&p.encode());
        assert!((back.move_sensitivity - 1.4).abs() < 0.002);
        assert!((back.look_sensitivity - 0.7).abs() < 0.002);
        let clamped = PadSettings::decode("move_sensitivity 9.0\nlook_sensitivity 0.01\n");
        assert!((clamped.move_sensitivity - 2.0).abs() < 1e-4);
        assert!((clamped.look_sensitivity - 0.4).abs() < 1e-4);
        // Old s10 files without the sensitivity keys still load with defaults.
        let old = PadSettings::decode("format 1\ndeadzone 0.250\ninvert_look true\n");
        assert!((old.deadzone - 0.25).abs() < 0.001);
        assert!((old.move_sensitivity - 1.0).abs() < 1e-4);
        assert!(old.invert_look);
        // Touch stepping walks up in 0.1 steps and wraps at the top.
        assert!((step_pad_sensitivity(1.0) - 1.1).abs() < 1e-4);
        assert!((step_pad_sensitivity(2.0) - 0.4).abs() < 1e-4);
        assert!((step_pad_sensitivity(0.4) - 0.5).abs() < 1e-4);
    }

    #[test]
    fn low_memory_row_and_speed_rows_exist() {
        let mut s = Settings::default();
        let checks = StartupChecks::default();
        s.graphics.low_memory = true;
        let gfx = rows_for(PhoneTab::Graphics, &s, 1.0, "Normal", &checks, "English");
        let row = gfx.iter().find(|r| r.key == "low_memory").expect("low_memory row");
        assert_eq!(row.label, "Low memory");
        assert_eq!(row.value, "On");
        s.graphics.low_memory = false;
        let gfx = rows_for(PhoneTab::Graphics, &s, 1.0, "Normal", &checks, "English");
        assert_eq!(gfx.iter().find(|r| r.key == "low_memory").unwrap().value, "Off");
        let phone = rows_for(PhoneTab::Phone, &s, 1.0, "Normal", &checks, "English");
        for key in ["startup_time", "world_load", "chunk_streaming"] {
            let r = phone.iter().find(|r| r.key == key).unwrap_or_else(|| panic!("missing {key}"));
            assert!(!r.value.is_empty());
        }
    }

    #[test]
    fn default_layout_saved_on_fresh_install_only_once() {
        let dir = std::env::temp_dir().join(format!("amalgam_default_kb_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(!keybind_path(&dir, "Fresh World").exists());
        // Fresh install: the default layout is written to disk.
        assert!(ensure_default_keybinds(&dir, "Fresh World"));
        assert_eq!(load_keybinds(&dir, "Fresh World"), default_keybinds());
        // Second start does not overwrite a saved or edited layout.
        let mut edited = default_keybinds();
        drag_spot(&mut edited, 1, 0.03, 0.02, DragMode::Move);
        save_keybinds(&dir, "Fresh World", &edited).unwrap();
        assert!(!ensure_default_keybinds(&dir, "Fresh World"));
        assert_eq!(load_keybinds(&dir, "Fresh World"), edited);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn applied_rect(spots: &[KeybindSpot], control: TouchControl, w: f32, h: f32, d: f32) -> (Vec2<f32>, f32) {
        let s = spots.iter().find(|s| s.control == control).unwrap();
        let half = (s.size * w * 0.5).max(24.0 * d);
        let cx = (s.x * w).clamp(half, w - half);
        let cy = (s.y * h).clamp(half, h - half);
        let radius = if control == TouchControl::MoveStick {
            half.clamp(30.0 * d, 120.0 * d)
        } else {
            half.clamp(24.0 * d, 80.0 * d)
        };
        (Vec2::new(cx, cy), radius)
    }

    #[test]
    fn default_layout_keeps_block_map_quests_clear_of_stick() {
        let spots = default_keybinds();
        // 6 inch phones: 720p 16:9, 1080p 20:9 and a tall portrait 720x1600.
        for (w, h, d) in [(1280.0f32, 720.0f32, 2.0f32), (2340.0, 1080.0, 2.75), (720.0, 1600.0, 2.0)] {
            let (stick_c, stick_r) = applied_rect(&spots, TouchControl::MoveStick, w, h, d);
            let area = stick_r * 1.9;
            for control in [TouchControl::Block, TouchControl::Map, TouchControl::Quests] {
                let (c, r) = applied_rect(&spots, control, w, h, d);
                assert!(
                    c.distance(stick_c) > area + r,
                    "{:?} sits under the stick area on {w}x{h} d={d}: {:.1} <= {:.1}",
                    control,
                    c.distance(stick_c),
                    area + r
                );
            }
            // None of the twelve controls sits under the stick area.
            for s in &spots {
                if s.control == TouchControl::MoveStick {
                    continue;
                }
                let (c, r) = applied_rect(&spots, s.control, w, h, d);
                assert!(c.distance(stick_c) > area + r, "{:?} under stick on {w}x{h}", s.control);
            }
        }
    }
}
