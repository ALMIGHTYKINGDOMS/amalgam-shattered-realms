use crate::{
    hud::{BarNumbers, BuffPosition, CrosshairType, Intro, ShortcutNumbers, XpBar},
    ui::ScaleMode,
};
use common::comp::skillset::SkillGroupKind;
use serde::{Deserialize, Serialize};

/// `InterfaceSettings` contains UI, HUD and Map options.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct InterfaceSettings {
    pub use_secure_service: bool,
    pub toggle_debug: bool,
    pub toggle_egui_debug: bool,
    pub toggle_hitboxes: bool,
    pub toggle_chat: bool,
    pub slots_use_prefixes: bool,
    pub slots_prefix_switch_point: u32,
    pub sct: bool,
    pub sct_damage_rounding: bool,
    pub sct_dmg_accum_duration: f32,
    pub sct_inc_dmg: bool,
    pub sct_inc_dmg_accum_duration: f32,
    pub speech_bubble_self: bool,
    pub speech_bubble_dark_mode: bool,
    pub speech_bubble_icon: bool,
    pub crosshair_opacity: f32,
    pub crosshair_type: CrosshairType,
    pub intro_show: Intro,
    pub xp_bar: XpBar,
    pub shortcut_numbers: ShortcutNumbers,
    pub buff_position: BuffPosition,
    pub bar_numbers: BarNumbers,
    pub always_show_bars: bool,
    pub enable_poise_bar: bool,
    pub use_health_prefixes: bool,
    pub ui_scale: ScaleMode,
    pub map_zoom: f64,
    pub map_show_topo_map: bool,
    pub map_show_difficulty: bool,
    pub map_show_towns: bool,
    pub map_show_dungeons: bool,
    pub map_show_castles: bool,
    pub map_show_bridges: bool,
    pub map_show_glider_courses: bool,
    pub loading_tips: bool,
    pub reduce_motion: bool,
    pub map_show_caves: bool,
    pub map_show_trees: bool,
    pub map_show_peaks: bool,
    pub map_show_biomes: bool,
    pub map_show_voxel_map: bool,
    pub map_show_quests: bool,
    pub minimap_show: bool,
    pub minimap_face_north: bool,
    pub minimap_zoom: f64,
    pub minimap_scale: f64,
    pub minimap_colored_player_marker: bool,
    pub accum_experience: bool,
    pub xp_bar_skillgroup: Option<SkillGroupKind>,
    pub row_background_opacity: f32,
    pub toggle_draggable_windows: bool,
    pub toggle_biome_change_popups: bool,
    pub toggle_compact_item_slots: bool,
    pub toggle_hotkey_hints: bool,
    pub pause_menu_overlay_opacity: f32,
    // Touch controls (Android). Saved in settings.ron like all other settings.
    pub touch_button_size: f32,
    pub touch_stick_size: f32,
    pub touch_left_handed: bool,
    pub touch_look_sensitivity: f32,
    // Phone HUD scale, hide toggle and corner readout (Android).
    pub hud_scale: f32,
    pub hide_hud: bool,
    /// Show the small quality tier and frame rate readout in the HUD corner.
    pub show_readout: bool,
}

impl Default for InterfaceSettings {
    fn default() -> Self {
        Self {
            use_secure_service: false,
            toggle_debug: false,
            toggle_egui_debug: false,
            toggle_hitboxes: false,
            toggle_chat: true,
            slots_use_prefixes: true,
            slots_prefix_switch_point: 5,
            sct: true,
            sct_damage_rounding: false,
            sct_dmg_accum_duration: 0.45,
            sct_inc_dmg: true,
            sct_inc_dmg_accum_duration: 0.45,
            speech_bubble_self: true,
            speech_bubble_dark_mode: false,
            speech_bubble_icon: true,
            crosshair_opacity: 0.6,
            crosshair_type: CrosshairType::Round,
            intro_show: Intro::Show,
            xp_bar: XpBar::Always,
            shortcut_numbers: ShortcutNumbers::On,
            buff_position: BuffPosition::Bar,
            bar_numbers: BarNumbers::Values,
            always_show_bars: false,
            enable_poise_bar: true,
            use_health_prefixes: true,
            #[cfg(target_os = "android")]
            // Height 900 keeps the 886 px settings window inside a 720 px landscape
            // screen (scale 0.8) as well as in portrait (scale 0.56).
            ui_scale: ScaleMode::RelativeToWindow([1280.0, 900.0].into()),
            #[cfg(not(target_os = "android"))]
            ui_scale: ScaleMode::RelativeToWindow([1920.0, 1080.0].into()),
            map_zoom: 10.0,
            map_show_topo_map: true,
            map_show_difficulty: true,
            map_show_towns: true,
            map_show_dungeons: true,
            map_show_castles: false,
            map_show_bridges: false,
            map_show_glider_courses: false,
            loading_tips: true,
            reduce_motion: false,
            map_show_caves: true,
            map_show_trees: false,
            map_show_peaks: false,
            map_show_biomes: false,
            map_show_voxel_map: true,
            map_show_quests: true,
            minimap_show: true,
            minimap_face_north: true,
            minimap_zoom: 160.0,
            minimap_scale: 1.5,
            minimap_colored_player_marker: false,
            accum_experience: true,
            xp_bar_skillgroup: Some(SkillGroupKind::General),
            row_background_opacity: 0.025,
            pause_menu_overlay_opacity: 0.6,
            toggle_draggable_windows: true,
            toggle_biome_change_popups: true,
            toggle_compact_item_slots: false,
            toggle_hotkey_hints: true,
            touch_button_size: 1.0,
            touch_stick_size: 1.0,
            touch_left_handed: false,
            touch_look_sensitivity: 1.0,
            hud_scale: 1.0,
            hide_hud: false,
            show_readout: true,
        }
    }
}

impl InterfaceSettings {
    /// Check every value and fall back to the default when a value is out of
    /// range or not a number. The UI scale is clamped to the safe range.
    pub fn validate(&mut self, report: &mut common::engine::settings_validate::ValidationReport) {
        use crate::ui::ScaleMode;
        use common::engine::settings_validate::clamp_f32;
        use common::engine::ui_scale::{MAX_UI_SCALE, MIN_UI_SCALE};
        let d = Self::default();
        self.crosshair_opacity = clamp_f32(
            "interface.crosshair_opacity",
            self.crosshair_opacity,
            0.0,
            1.0,
            d.crosshair_opacity,
            report,
        );
        self.row_background_opacity = clamp_f32(
            "interface.row_background_opacity",
            self.row_background_opacity,
            0.0,
            1.0,
            d.row_background_opacity,
            report,
        );
        self.pause_menu_overlay_opacity = clamp_f32(
            "interface.pause_menu_overlay_opacity",
            self.pause_menu_overlay_opacity,
            0.0,
            1.0,
            d.pause_menu_overlay_opacity,
            report,
        );
        self.sct_dmg_accum_duration = clamp_f32(
            "interface.sct_dmg_accum_duration",
            self.sct_dmg_accum_duration,
            0.0,
            5.0,
            d.sct_dmg_accum_duration,
            report,
        );
        self.sct_inc_dmg_accum_duration = clamp_f32(
            "interface.sct_inc_dmg_accum_duration",
            self.sct_inc_dmg_accum_duration,
            0.0,
            5.0,
            d.sct_inc_dmg_accum_duration,
            report,
        );
        self.touch_button_size = clamp_f32(
            "interface.touch_button_size",
            self.touch_button_size,
            0.6,
            1.8,
            d.touch_button_size,
            report,
        );
        self.touch_stick_size = clamp_f32(
            "interface.touch_stick_size",
            self.touch_stick_size,
            0.6,
            1.8,
            d.touch_stick_size,
            report,
        );
        self.touch_look_sensitivity = clamp_f32(
            "interface.touch_look_sensitivity",
            self.touch_look_sensitivity,
            0.2,
            3.0,
            d.touch_look_sensitivity,
            report,
        );
        self.hud_scale = clamp_f32(
            "interface.hud_scale",
            self.hud_scale,
            0.6,
            1.6,
            d.hud_scale,
            report,
        );
        self.minimap_zoom = f64::from(clamp_f32(
            "interface.minimap_zoom",
            self.minimap_zoom as f32,
            10.0,
            500.0,
            d.minimap_zoom as f32,
            report,
        ));
        self.minimap_scale = f64::from(clamp_f32(
            "interface.minimap_scale",
            self.minimap_scale as f32,
            0.5,
            5.0,
            d.minimap_scale as f32,
            report,
        ));
        // UI scale: clamp absolute scale, or reset bad window-relative sizes.
        match self.ui_scale {
            ScaleMode::Absolute(v) => {
                if !v.is_finite() {
                    report.fixes.push(format!(
                        "interface.ui_scale: {v} is not valid, using 1.0"
                    ));
                    self.ui_scale = ScaleMode::Absolute(1.0);
                } else {
                    let clamped = v.clamp(f64::from(MIN_UI_SCALE), f64::from(MAX_UI_SCALE));
                    if (clamped - v).abs() > f64::EPSILON {
                        report.fixes.push(format!(
                            "interface.ui_scale: {v} is out of range, using {clamped}"
                        ));
                        self.ui_scale = ScaleMode::Absolute(clamped);
                    }
                }
            },
            ScaleMode::RelativeToWindow(dims) => {
                let valid = dims.x.is_finite()
                    && dims.y.is_finite()
                    && (320.0..=7680.0).contains(&dims.x)
                    && (180.0..=4320.0).contains(&dims.y);
                if !valid {
                    report.fixes.push(format!(
                        "interface.ui_scale: {dims:?} is not valid, using the default window size"
                    ));
                    self.ui_scale = d.ui_scale;
                }
            },
            ScaleMode::DpiFactor => {},
        }
    }
}

#[cfg(feature = "egui-ui")]
impl InterfaceSettings {
    pub fn egui_enabled(&self) -> bool { self.toggle_egui_debug }
}
