//! Settings page model: five tabs (Game, Graphics, Audio, Controls, Platform)
//! and a search box that filters setting rows as you type and jumps to the
//! matching tab and row.

use crate::settings::Settings;

/// The five top-level settings tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettingsTab {
    Game,
    Graphics,
    Audio,
    Controls,
    Platform,
}

impl SettingsTab {
    pub const ALL: [SettingsTab; 5] = [
        SettingsTab::Game,
        SettingsTab::Graphics,
        SettingsTab::Audio,
        SettingsTab::Controls,
        SettingsTab::Platform,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SettingsTab::Game => "Game",
            SettingsTab::Graphics => "Graphics",
            SettingsTab::Audio => "Audio",
            SettingsTab::Controls => "Controls",
            SettingsTab::Platform => "Platform",
        }
    }

    pub fn index(self) -> usize { Self::ALL.iter().position(|t| *t == self).unwrap_or(0) }

    pub fn icon_key(self) -> &'static str {
        match self {
            SettingsTab::Game => "gameinput-settings",
            SettingsTab::Graphics => "common-video",
            SettingsTab::Audio => "common-sound",
            SettingsTab::Controls => "common-controls",
            SettingsTab::Platform => "common-networking",
        }
    }
}

/// One row of the settings page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingRow {
    pub id: &'static str,
    pub tab: SettingsTab,
    pub label: &'static str,
    /// Extra words that the search box should match.
    pub keywords: &'static str,
    pub value: String,
}

/// Where a search hit points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Jump {
    pub tab: SettingsTab,
    pub row: usize,
}

/// Search filter and jump state for the settings page.
#[derive(Clone, Debug, Default)]
pub struct SettingsSearch {
    query: String,
    hits: Vec<usize>,
    selected: usize,
}

impl SettingsSearch {
    pub fn query(&self) -> &str { &self.query }
    pub fn hits(&self) -> &[usize] { &self.hits }
    pub fn selected(&self) -> usize { self.selected }

    /// Update the query as the player types. Returns the matching row indices.
    pub fn set_query(&mut self, query: &str, rows: &[SettingRow]) -> &[usize] {
        self.query = query.to_string();
        self.hits = filter_rows(rows, &self.query);
        self.selected = 0;
        &self.hits
    }

    /// Move the highlighted hit up or down, wrapping at both ends.
    pub fn move_selection(&mut self, delta: isize) {
        if self.hits.is_empty() {
            self.selected = 0;
            return;
        }
        let len = self.hits.len() as isize;
        self.selected = ((self.selected as isize + delta).rem_euclid(len)) as usize;
    }

    /// Jump to the currently selected hit. None when nothing matches.
    pub fn accept(&mut self, rows: &[SettingRow]) -> Option<Jump> {
        let row_index = *self.hits.get(self.selected)?;
        let row = rows.get(row_index)?;
        Some(Jump {
            tab: row.tab,
            row: row_index,
        })
    }
}

/// Case-insensitive row filter. Every word of the query must match the label,
/// the keywords or the value.
pub fn filter_rows(rows: &[SettingRow], query: &str) -> Vec<usize> {
    let words: Vec<String> = query
        .split_whitespace()
        .map(|w| w.to_lowercase())
        .collect();
    rows.iter()
        .enumerate()
        .filter(|(_, row)| {
            let hay = format!("{} {} {}", row.label, row.keywords, row.value).to_lowercase();
            words.iter().all(|word| hay.contains(word.as_str()))
        })
        .map(|(i, _)| i)
        .collect()
}

/// Every settings row on the five tabs, filled from the live `Settings`.
pub fn all_rows(settings: &Settings) -> Vec<SettingRow> {
    use SettingsTab::*;
    let mut rows = Vec::new();
    let mut push = |id: &'static str, tab: SettingsTab, label: &'static str, keywords: &'static str, value: String| {
        rows.push(SettingRow {
            id,
            tab,
            label,
            keywords,
            value,
        });
    };
    let g = &settings.gameplay;
    push("walking_speed", Game, "Walking speed", "movement slow fast", format!("{:.2}", g.walking_speed));
    push("smooth_pan", Game, "Smooth pan", "camera smooth", format!("{}", g.smooth_pan_enable));
    push("auto_camera", Game, "Auto camera", "camera follow", format!("{}", g.auto_camera));
    push("bow_zoom", Game, "Bow zoom", "combat aiming", format!("{}", g.bow_zoom));
    push("zoom_lock", Game, "Zoom lock", "camera zoom", format!("{}", g.zoom_lock));
    push("show_all_recipes", Game, "Show all recipes", "crafting recipe book", format!("{}", g.show_all_recipes));
    push("pan_sensitivity", Game, "Pan sensitivity", "camera mouse", format!("{}", g.pan_sensitivity));
    push("zoom_sensitivity", Game, "Zoom sensitivity", "camera mouse", format!("{}", g.zoom_sensitivity));
    push("mouse_y_inversion", Game, "Invert mouse Y", "camera controls", format!("{}", g.mouse_y_inversion));
    push("stop_auto_walk", Game, "Stop auto walk on input", "movement", format!("{}", g.stop_auto_walk_on_input));

    let gr = &settings.graphics;
    push("terrain_view_distance", Graphics, "Terrain view distance", "render chunks draw distance", format!("{}", gr.terrain_view_distance));
    push("entity_view_distance", Graphics, "Entity view distance", "render players draw distance", format!("{}", gr.entity_view_distance));
    push("lod_distance", Graphics, "LOD distance", "detail render", format!("{}", gr.lod_distance));
    push("max_fps", Graphics, "Max FPS", "frame rate limit", format!("{:?}", gr.max_fps));
    push("fov", Graphics, "Field of view", "fov camera", format!("{}", gr.fov));
    push("gamma", Graphics, "Gamma", "brightness", format!("{:.2}", gr.gamma));
    push("exposure", Graphics, "Exposure", "brightness", format!("{:.2}", gr.exposure));
    push("particles", Graphics, "Particles", "effects", format!("{}", gr.particles_enabled));
    push("tree_models", Graphics, "Tree models", "trees foliage", format!("{}", gr.tree_models_enabled));
    push("lod_detail", Graphics, "LOD detail", "mesh detail", format!("{}", gr.lod_detail));

    let a = &settings.audio;
    push("master_volume", Audio, "Master volume", "sound loudness", format!("{:.2}", a.master_volume.volume));
    push("music_volume", Audio, "Music volume", "sound soundtrack", format!("{:.2}", a.music_volume.volume));
    push("sfx_volume", Audio, "Sfx volume", "sound effects", format!("{:.2}", a.sfx_volume.volume));
    push("ambience_volume", Audio, "Ambience volume", "sound weather", format!("{:.2}", a.ambience_volume.volume));
    push("subtitles", Audio, "Subtitles", "text caption", format!("{}", a.subtitles));
    push("combat_music", Audio, "Combat music", "sound battle", format!("{}", a.combat_music_enabled));
    push("rain_ambience", Audio, "Rain ambience", "sound weather", format!("{}", a.rain_ambience_enabled));

    push("keybind_count", Controls, "Bound keys", "keybinds keybindings keyboard", format!("{}", settings.controls.keybindings.len()));
    push("keybinds_page", Controls, "Keybinds page", "rebind keys reset", "Controls tab".to_string());
    push("mouse_y_inversion_c", Controls, "Mouse Y inversion", "camera look", format!("{}", g.mouse_y_inversion));
    push("zoom_inversion", Controls, "Zoom inversion", "camera", format!("{}", g.zoom_inversion));
    push("controller", Controls, "Controller", "gamepad pad", "See Platform".to_string());

    push("servers", Platform, "Saved servers", "multiplayer network", format!("{}", settings.networking.servers.len()));
    push("ui_scale", Platform, "UI scale", "interface display", format!("{:?}", settings.interface.ui_scale));
    push("loading_tips", Platform, "Loading tips", "interface hints", format!("{}", settings.interface.loading_tips));
    push("secure_service", Platform, "Secure credential service", "interface password", format!("{}", settings.interface.use_secure_service));
    push("screenshots_path", Platform, "Screenshot folder", "path files", settings.screenshots_path.display().to_string());
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_rows() -> Vec<SettingRow> {
        // Small fixed set, plus the real live rows used by the page.
        let mut rows = all_rows(&Settings::default());
        rows.truncate(12);
        rows
    }

    #[test]
    fn five_tabs_in_order_with_exact_labels() {
        let labels: Vec<&str> = SettingsTab::ALL.iter().map(|t| t.label()).collect();
        assert_eq!(labels, vec!["Game", "Graphics", "Audio", "Controls", "Platform"]);
        for (i, tab) in SettingsTab::ALL.iter().enumerate() {
            assert_eq!(tab.index(), i);
        }
    }

    #[test]
    fn real_settings_build_rows_on_every_tab() {
        let rows = all_rows(&Settings::default());
        for tab in SettingsTab::ALL {
            assert!(
                rows.iter().any(|r| r.tab == tab),
                "no rows on tab {}",
                tab.label()
            );
        }
        assert!(rows.len() >= 30, "rows: {}", rows.len());
        // Values come from the live settings object, not constants.
        let mut changed = Settings::default();
        changed.gameplay.walking_speed = 0.42;
        let rows2 = all_rows(&changed);
        let row = rows2.iter().find(|r| r.id == "walking_speed").unwrap();
        assert_eq!(row.value, "0.42");
        assert_eq!(row.tab, SettingsTab::Game);
    }

    #[test]
    fn search_filters_as_you_type_and_ignores_case() {
        let rows = all_rows(&Settings::default());
        let hits = filter_rows(&rows, "vol");
        assert!(!hits.is_empty());
        for &i in &hits {
            let hay = format!("{} {}", rows[i].label, rows[i].keywords).to_lowercase();
            assert!(hay.contains("vol"), "{}", rows[i].label);
        }
        let hits_upper = filter_rows(&rows, "VOLUME");
        assert_eq!(hits, hits_upper);
        // Every word must match.
        let narrow = filter_rows(&rows, "music volume");
        assert!(!narrow.is_empty());
        assert!(narrow.len() < hits.len());
        assert!(filter_rows(&rows, "").len() == rows.len());
        assert!(filter_rows(&rows, "zzzznotasetting").is_empty());
    }

    #[test]
    fn search_box_updates_and_jumps_to_the_match() {
        let rows = all_rows(&Settings::default());
        let mut search = SettingsSearch::default();
        let hits = search.set_query("gamma", &rows).to_vec();
        assert_eq!(hits.len(), 1);
        let jump = search.accept(&rows).unwrap();
        assert_eq!(jump.tab, SettingsTab::Graphics);
        assert_eq!(rows[jump.row].id, "gamma");
        // Typing more narrows or empties the list without stale hits.
        assert!(search.set_query("gamma zzz", &rows).is_empty());
        assert!(search.accept(&rows).is_none());
        // Moving selection wraps and jump follows the selection.
        search.set_query("volume", &rows);
        let len = search.hits().len();
        assert!(len >= 3);
        search.move_selection(1);
        assert_eq!(search.selected(), 1);
        let first_tab = search.accept(&rows).unwrap().tab;
        assert_eq!(first_tab, SettingsTab::Audio);
        search.move_selection(-2);
        assert_eq!(search.selected(), len - 1);
        search.move_selection(1);
        assert_eq!(search.selected(), 0);
    }

    #[test]
    fn tab_jump_lands_on_platform_rows_too() {
        let rows = all_rows(&Settings::default());
        let mut search = SettingsSearch::default();
        search.set_query("screenshot", &rows);
        let jump = search.accept(&rows).unwrap();
        assert_eq!(jump.tab, SettingsTab::Platform);
        assert_eq!(rows[jump.row].label, "Screenshot folder");
    }

    #[test]
    fn sample_rows_are_all_inside_pc_window_width() {
        // Labels plus value must fit one row of the 1280 wide page.
        for row in sample_rows() {
            assert!(row.label.len() + row.value.len() < 70, "{} too wide", row.label);
        }
    }
}
