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
/// There are exactly 38 rows and every row maps to a real field.
pub fn all_rows(settings: &Settings) -> Vec<SettingRow> {
    use SettingsTab::*;
    let mut rows = Vec::new();
    let mut push = |id: &'static str, tab: SettingsTab, label: &'static str, keywords: &'static str, value: String| {
        rows.push(SettingRow { id, tab, label, keywords, value });
    };
    let g = &settings.gameplay;
    push("walking_speed", Game, "Walking speed", "movement slow fast", format!("{:.2}", g.walking_speed));
    push("smooth_pan", Game, "Smooth pan", "camera smooth", format!("{}", g.smooth_pan_enable));
    push("auto_camera", Game, "Auto camera", "camera follow", format!("{}", g.auto_camera));
    push("bow_zoom", Game, "Bow zoom", "combat aiming", format!("{}", g.bow_zoom));
    push("zoom_lock", Game, "Zoom lock", "camera zoom", format!("{}", g.zoom_lock));
    push("show_all_recipes", Game, "Show all recipes", "crafting recipe book", format!("{}", g.show_all_recipes));
    push("stop_auto_walk", Game, "Stop auto walk on input", "movement", format!("{}", g.stop_auto_walk_on_input));
    push("camera_clamp_angle", Game, "Camera clamp angle", "camera limit", format!("{}", g.camera_clamp_angle));

    let gr = &settings.graphics;
    push("terrain_view_distance", Graphics, "Terrain view distance", "render chunks draw distance", format!("{}", gr.terrain_view_distance));
    push("entity_view_distance", Graphics, "Entity view distance", "render players draw distance", format!("{}", gr.entity_view_distance));
    push("lod_distance", Graphics, "LOD distance", "detail render", format!("{}", gr.lod_distance));
    push("sprite_render_distance", Graphics, "Sprite render distance", "plants grass details", format!("{}", gr.sprite_render_distance));
    push("lod_detail", Graphics, "LOD detail", "mesh detail", format!("{}", gr.lod_detail));
    push("fov", Graphics, "Field of view", "fov camera", format!("{}", gr.fov));
    push("gamma", Graphics, "Gamma", "brightness", format!("{:.2}", gr.gamma));
    push("exposure", Graphics, "Exposure", "brightness", format!("{:.2}", gr.exposure));
    push("ambiance", Graphics, "Ambiance", "brightness ambient", format!("{:.2}", gr.ambiance));
    push("particles", Graphics, "Particles", "effects", format!("{}", gr.particles_enabled));
    push("particle_chance", Graphics, "Particle chance", "effects density", format!("{:.2}", gr.particles_chance));
    push("tree_models", Graphics, "Tree models", "trees foliage", format!("{}", gr.tree_models_enabled));

    let a = &settings.audio;
    push("master_volume", Audio, "Master volume", "sound loudness", format!("{:.2}", a.master_volume.volume));
    push("music_volume", Audio, "Music volume", "sound soundtrack", format!("{:.2}", a.music_volume.volume));
    push("sfx_volume", Audio, "Sfx volume", "sound effects", format!("{:.2}", a.sfx_volume.volume));
    push("instrument_volume", Audio, "Instrument volume", "sound music", format!("{:.2}", a.instrument_volume.volume));
    push("ambience_volume", Audio, "Ambience volume", "sound weather", format!("{:.2}", a.ambience_volume.volume));
    push("subtitles", Audio, "Subtitles", "text caption", format!("{}", a.subtitles));
    push("combat_music", Audio, "Combat music", "sound battle", format!("{}", a.combat_music_enabled));
    push("rain_ambience", Audio, "Rain ambience", "sound weather", format!("{}", a.rain_ambience_enabled));
    push("indoor_ambience", Audio, "Indoor ambience", "sound weather", format!("{}", a.indoor_ambience_enabled));

    push("pan_sensitivity", Controls, "Pan sensitivity", "camera mouse", format!("{}", g.pan_sensitivity));
    push("zoom_sensitivity", Controls, "Zoom sensitivity", "camera mouse", format!("{}", g.zoom_sensitivity));
    push("mouse_y_inversion", Controls, "Invert mouse Y", "camera controls", format!("{}", g.mouse_y_inversion));
    push("zoom_inversion", Controls, "Invert scroll zoom", "camera controls", format!("{}", g.zoom_inversion));

    let i = &settings.interface;
    push("loading_tips", Platform, "Loading tips", "interface hints", format!("{}", i.loading_tips));
    push("secure_service", Platform, "Secure credential service", "interface password", format!("{}", i.use_secure_service));
    push("toggle_chat", Platform, "Chat window", "interface chat", format!("{}", i.toggle_chat));
    push("compact_slots", Platform, "Compact item slots", "interface inventory", format!("{}", i.toggle_compact_item_slots));
    push("reduce_motion", Platform, "Reduce motion", "interface accessibility", format!("{}", i.reduce_motion));
    rows
}

/// True when `id` is a boolean row that toggles on click.
pub fn is_toggle_row(id: &str) -> bool {
    matches!(
        id,
        "smooth_pan" | "auto_camera" | "bow_zoom" | "zoom_lock" | "show_all_recipes"
            | "stop_auto_walk" | "particles" | "tree_models" | "subtitles" | "combat_music"
            | "rain_ambience" | "indoor_ambience" | "mouse_y_inversion" | "zoom_inversion"
            | "loading_tips" | "secure_service" | "toggle_chat" | "compact_slots" | "reduce_motion"
    )
}

trait IntStep {
    fn to_i64(&self) -> i64;
    fn set_i64(&mut self, v: i64);
}
macro_rules! int_step {
    ($($t:ty),*) => {$(
        impl IntStep for $t {
            fn to_i64(&self) -> i64 { *self as i64 }
            fn set_i64(&mut self, v: i64) { *self = v as $t; }
        }
    )*};
}
int_step!(u16, u32, usize);

fn toggle(v: &mut bool) -> bool {
    *v = !*v;
    true
}
fn bump_f32(v: &mut f32, delta: f32, min: f32, max: f32) -> bool {
    let old = *v;
    *v = (*v + delta).clamp(min, max);
    *v != old
}
fn bump_i(v: &mut impl IntStep, delta: i64, min: i64, max: i64) -> bool {
    let old = v.to_i64();
    let new = (old + delta).clamp(min, max);
    if new == old {
        return false;
    }
    v.set_i64(new);
    true
}

/// Change one live setting row. `dir` is -1 or +1: toggles flip, numbers step.
/// Returns false when the row does not move (clamped at its limit).
pub fn apply_row_step(settings: &mut Settings, id: &str, dir: i32) -> bool {
    let d = if dir >= 0 { 1.0 } else { -1.0 };
    let di = if dir >= 0 { 1 } else { -1 };
    let g = &mut settings.gameplay;
    match id {
        "walking_speed" => return bump_f32(&mut g.walking_speed, 0.05 * d, 0.1, 2.0),
        "smooth_pan" => return toggle(&mut g.smooth_pan_enable),
        "auto_camera" => return toggle(&mut g.auto_camera),
        "bow_zoom" => return toggle(&mut g.bow_zoom),
        "zoom_lock" => return toggle(&mut g.zoom_lock),
        "show_all_recipes" => return toggle(&mut g.show_all_recipes),
        "stop_auto_walk" => return toggle(&mut g.stop_auto_walk_on_input),
        "camera_clamp_angle" => return bump_i(&mut g.camera_clamp_angle, di * 5, 0, 360),
        "pan_sensitivity" => return bump_i(&mut g.pan_sensitivity, di * 10, 10, 1000),
        "zoom_sensitivity" => return bump_i(&mut g.zoom_sensitivity, di * 10, 10, 1000),
        "mouse_y_inversion" => return toggle(&mut g.mouse_y_inversion),
        "zoom_inversion" => return toggle(&mut g.zoom_inversion),
        _ => {},
    }
    let gr = &mut settings.graphics;
    match id {
        "terrain_view_distance" => return bump_i(&mut gr.terrain_view_distance, di, 1, 32),
        "entity_view_distance" => return bump_i(&mut gr.entity_view_distance, di, 1, 65),
        "lod_distance" => return bump_i(&mut gr.lod_distance, di * 10, 0, 1000),
        "sprite_render_distance" => return bump_i(&mut gr.sprite_render_distance, di * 10, 0, 500),
        "lod_detail" => return bump_i(&mut gr.lod_detail, di * 10, 10, 400),
        "fov" => return bump_i(&mut gr.fov, di, 30, 110),
        "gamma" => return bump_f32(&mut gr.gamma, 0.05 * d, 0.5, 2.0),
        "exposure" => return bump_f32(&mut gr.exposure, 0.05 * d, 0.2, 3.0),
        "ambiance" => return bump_f32(&mut gr.ambiance, 0.05 * d, 0.0, 1.0),
        "particles" => return toggle(&mut gr.particles_enabled),
        "particle_chance" => return bump_f32(&mut gr.particles_chance, 0.05 * d, 0.0, 1.0),
        "tree_models" => return toggle(&mut gr.tree_models_enabled),
        _ => {},
    }
    let a = &mut settings.audio;
    match id {
        "master_volume" => return bump_f32(&mut a.master_volume.volume, 0.05 * d, 0.0, 1.0),
        "music_volume" => return bump_f32(&mut a.music_volume.volume, 0.05 * d, 0.0, 1.0),
        "sfx_volume" => return bump_f32(&mut a.sfx_volume.volume, 0.05 * d, 0.0, 1.0),
        "instrument_volume" => return bump_f32(&mut a.instrument_volume.volume, 0.05 * d, 0.0, 1.0),
        "ambience_volume" => return bump_f32(&mut a.ambience_volume.volume, 0.05 * d, 0.0, 1.0),
        "subtitles" => return toggle(&mut a.subtitles),
        "combat_music" => return toggle(&mut a.combat_music_enabled),
        "rain_ambience" => return toggle(&mut a.rain_ambience_enabled),
        "indoor_ambience" => return toggle(&mut a.indoor_ambience_enabled),
        _ => {},
    }
    let i = &mut settings.interface;
    match id {
        "loading_tips" => return toggle(&mut i.loading_tips),
        "secure_service" => return toggle(&mut i.use_secure_service),
        "toggle_chat" => return toggle(&mut i.toggle_chat),
        "compact_slots" => return toggle(&mut i.toggle_compact_item_slots),
        "reduce_motion" => return toggle(&mut i.reduce_motion),
        _ => {},
    }
    false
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
        assert_eq!(rows.len(), 38, "rows: {}", rows.len());
        let ids: std::collections::HashSet<&str> = rows.iter().map(|r| r.id).collect();
        assert_eq!(ids.len(), 38, "row ids must be unique");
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
        search.set_query("loading tips", &rows);
        let jump = search.accept(&rows).unwrap();
        assert_eq!(jump.tab, SettingsTab::Platform);
        assert_eq!(rows[jump.row].id, "loading_tips");
    }

    /// Step direction that moves a row away from the default. Pure numeric
    /// rows that start at their upper limit move down instead.
    fn step_for_row(row: &SettingRow) -> i32 {
        let mut probe = Settings::default();
        if apply_row_step(&mut probe, row.id, 1) {
            1
        } else {
            let mut probe = Settings::default();
            assert!(apply_row_step(&mut probe, row.id, -1), "row {} cannot move either way", row.id);
            -1
        }
    }

    #[test]
    fn every_row_changes_a_live_setting() {
        let rows = all_rows(&Settings::default());
        for row in &rows {
            let mut s = Settings::default();
            let before = row.value.clone();
            let dir = step_for_row(row);
            let changed = apply_row_step(&mut s, row.id, dir);
            assert!(changed, "row {} did not change", row.id);
            let after = all_rows(&s)
                .into_iter()
                .find(|r| r.id == row.id)
                .unwrap()
                .value;
            assert_ne!(before, after, "row {} value did not change", row.id);
            if is_toggle_row(row.id) {
                apply_row_step(&mut s, row.id, -1);
                let back = all_rows(&s)
                    .into_iter()
                    .find(|r| r.id == row.id)
                    .unwrap()
                    .value;
                assert_eq!(before, back, "toggle row {} did not flip back", row.id);
            }
            assert!(!apply_row_step(&mut s, "not_a_row", 1));
        }
    }

    #[test]
    fn all_38_rows_survive_save_and_reload() {
        let dir = std::env::temp_dir().join(format!(
            "amalgam_settings_rows_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let mut settings = Settings::default();
        let rows = all_rows(&settings);
        assert_eq!(rows.len(), 38);
        for row in &rows {
            let dir = step_for_row(row);
            assert!(apply_row_step(&mut settings, row.id, dir), "row {}", row.id);
        }
        let expected = all_rows(&settings);
        settings.save_to_file(&dir).unwrap();
        assert!(dir.join("settings.ron").is_file());
        let loaded = Settings::load(&dir);
        let after = all_rows(&loaded);
        for (want, got) in expected.iter().zip(after.iter()) {
            assert_eq!(want.id, got.id);
            assert_eq!(want.value, got.value, "row {} did not survive reload", want.id);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sample_rows_are_all_inside_pc_window_width() {
        // Labels plus value must fit one row of the 1280 wide page.
        for row in sample_rows() {
            assert!(row.label.len() + row.value.len() < 70, "{} too wide", row.label);
            assert!(row.label.chars().count() < 32, "{} longer than a row label", row.label);
        }
    }
}
