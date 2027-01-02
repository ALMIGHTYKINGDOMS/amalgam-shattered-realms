use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tracing::warn;

pub mod audio;
pub mod chat;
pub mod control;
pub mod controller;
pub mod gameplay;
pub mod graphics;
pub mod hud_position;
pub mod interface;
pub mod inventory;
pub mod language;
pub mod networking;
pub mod voice;

pub use audio::{AudioOutput, AudioSettings};
pub use chat::ChatSettings;
pub use control::ControlSettings;
pub use controller::{Button, ControllerSettings};
pub use gameplay::GameplaySettings;
pub use graphics::{Fps, GraphicsSettings, LookMode, get_fps};
pub use crate::quality::QualityLevel;
pub use hud_position::HudPositionSettings;
pub use interface::InterfaceSettings;
pub use inventory::InventorySettings;
pub use language::LanguageSettings;
pub use networking::NetworkingSettings;
pub use voice::VoiceSettings;

/// `Settings` contains everything that can be configured in the settings.ron
/// file.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub chat: ChatSettings,
    pub controls: ControlSettings,
    pub controller: ControllerSettings,
    pub interface: InterfaceSettings,
    pub hud_position: HudPositionSettings,
    pub gameplay: GameplaySettings,
    pub networking: NetworkingSettings,
    pub graphics: GraphicsSettings,
    pub audio: AudioSettings,
    pub show_disclaimer: bool,
    pub send_logon_commands: bool,
    // TODO: Remove at a later date, for dev testing
    pub logon_commands: Vec<String>,
    pub language: LanguageSettings,
    pub screenshots_path: PathBuf,
    pub inventory: InventorySettings,
    pub voice: VoiceSettings,
    pub mods: common::mods::ModPreferences,
}

impl Default for Settings {
    fn default() -> Self {
        // Chooses a path to store the screenshots by the following order:
        //  - The AMALGAM_SCREENSHOT environment variable
        //  - Android: the app-private userdata folder
        //  - The user's picture directory
        //  - The executable's directory
        //  - The userdata folder (fallback if there is no home/picture directory)
        // This only selects if there isn't already an entry in the settings file
        let screenshots_path = std::env::var_os("AMALGAM_SCREENSHOT")
            .or_else(|| std::env::var_os("VOXYGEN_SCREENSHOT"))
            .map(PathBuf::from)
            .or_else(|| {
                #[cfg(target_os = "android")]
                {
                    Some(common_base::userdata_dir().join("screenshots"))
                }
                #[cfg(not(target_os = "android"))]
                {
                    directories_next::UserDirs::new()
                        .and_then(|dirs| dirs.picture_dir().map(|dir| dir.join("amalgam")))
                        .or_else(|| {
                            std::env::current_exe()
                                .ok()
                                .and_then(|dir| dir.parent().map(PathBuf::from))
                        })
                }
            })
            .unwrap_or_else(|| common_base::userdata_dir().join("screenshots"));

        Settings {
            chat: ChatSettings::default(),
            controls: ControlSettings::default(),
            controller: ControllerSettings::default(),
            interface: InterfaceSettings::default(),
            hud_position: HudPositionSettings::default(),
            gameplay: GameplaySettings::default(),
            networking: NetworkingSettings::default(),
            graphics: GraphicsSettings::default(),
            audio: AudioSettings::default(),
            show_disclaimer: true,
            send_logon_commands: false,
            logon_commands: Vec::new(),
            language: LanguageSettings::default(),
            screenshots_path,
            inventory: InventorySettings::default(),
            voice: VoiceSettings::default(),
            mods: common::mods::ModPreferences::default(),
        }
    }
}

impl Settings {
    pub fn load(config_dir: &Path) -> Self {
        let path = Self::get_path(config_dir);

        let mut settings = common::util::ron_from_path_recoverable::<Self>(&path);
        // Check every value. Bad values in a hand-edited file fall back to
        // the default instead of breaking the game.
        let mut report = common::engine::settings_validate::ValidationReport::default();
        settings.validate(&mut report);
        for fix in &report.fixes {
            warn!("Settings file value fixed: {fix}");
        }
        // Save settings to add new fields or create the file if it is not already there
        settings.save_to_file_warn(config_dir);
        settings
    }

    /// Check every value and fall back to the default when a value is out of
    /// range or not a number.
    pub fn validate(&mut self, report: &mut common::engine::settings_validate::ValidationReport) {
        use common::engine::settings_validate::{clamp_f32, valid_u32};
        self.graphics.validate(report);
        let d = Self::default();
        self.interface.validate(report);
        for (name, v, def) in [
            ("audio.master_volume", &mut self.audio.master_volume, d.audio.master_volume),
            ("audio.music_volume", &mut self.audio.music_volume, d.audio.music_volume),
            ("audio.sfx_volume", &mut self.audio.sfx_volume, d.audio.sfx_volume),
            (
                "audio.instrument_volume",
                &mut self.audio.instrument_volume,
                d.audio.instrument_volume,
            ),
            (
                "audio.ambience_volume",
                &mut self.audio.ambience_volume,
                d.audio.ambience_volume,
            ),
            (
                "audio.mob_volume",
                &mut self.audio.mob_volume,
                d.audio.mob_volume,
            ),
            (
                "audio.inactive_master_volume",
                &mut self.audio.inactive_master_volume_perc,
                d.audio.inactive_master_volume_perc,
            ),
        ] {
            v.volume = clamp_f32(name, v.volume, 0.0, 1.0, def.volume, report);
        }
        self.audio.music_spacing =
            clamp_f32("audio.music_spacing", self.audio.music_spacing, 0.0, 60.0, 1.0, report);
        self.audio.sound_carry_distance = clamp_f32(
            "audio.sound_carry_distance",
            self.audio.sound_carry_distance,
            32.0,
            640.0,
            d.audio.sound_carry_distance,
            report,
        );
        // Channel counts must stay in a range the audio backend can handle.
        let sfx = valid_u32(
            "audio.num_sfx_channels",
            self.audio.num_sfx_channels as u32,
            1,
            128,
            d.audio.num_sfx_channels as u32,
            report,
        );
        self.audio.num_sfx_channels = sfx as usize;
        let ui = valid_u32(
            "audio.num_ui_channels",
            self.audio.num_ui_channels as u32,
            1,
            64,
            d.audio.num_ui_channels as u32,
            report,
        );
        self.audio.num_ui_channels = ui as usize;
    }

    pub fn save_to_file_warn(&self, config_dir: &Path) {
        if let Err(e) = self.save_to_file(config_dir) {
            warn!(?e, "Failed to save settings");
        }
    }

    pub fn save_to_file(&self, config_dir: &Path) -> std::io::Result<()> {
        let path = Self::get_path(config_dir);
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }

        let ron = ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default()).unwrap();
        fs::write(path, ron.as_bytes())
    }

    fn get_path(config_dir: &Path) -> PathBuf { config_dir.join("settings.ron") }

    pub fn display_warnings(&self) {
        if !self.graphics.render_mode.experimental_shaders.is_empty() {
            warn!(
                "One or more experimental shaders are enabled, all rendering guarantees are off. \
                 Experimental shaders may be unmaintained, mutually-incompatible, entirely \
                 broken, or may cause your GPU to explode. You have been warned!"
            );
        }
    }
}
