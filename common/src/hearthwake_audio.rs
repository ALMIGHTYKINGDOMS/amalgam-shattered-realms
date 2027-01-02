//! Audio hooks for Hearthwake Reach.
//!
//! The tracks live in the existing voxygen audio system: the ambient loop is
//! an ambience track, and the village, capital, exploration, night and boss
//! tracks are soundtrack entries. The server/client audio layers use the zone
//! rules below so the Hearthwake tracks play inside the realm and its
//! settlements. Every Hearthwake file is a synthesised, seamless loop.

use crate::realm_hearthwake::world::{HEARTHWAKE_PLACES, HearthPlaceKind, hearthwake_contains};
use vek::Vec2;

pub const HEARTHWAKE_AMBIENT_LOOP_TITLE: &str = "Hearthwake Reach Ambient Loop";
pub const HEARTHWAKE_AMBIENT_LOOP_PATH: &str = "voxygen.audio.ambience.hearthwake_ambient_loop";
pub const HEARTHWAKE_AMBIENT_LOOP_FILE: &str =
    "assets/voxygen/audio/ambience/hearthwake_ambient_loop.ogg";

pub const HEARTHWAKE_EXPLORATION_TITLE: &str = "Hearthwake Exploration";
pub const HEARTHWAKE_EXPLORATION_PATH: &str =
    "voxygen.audio.soundtrack.hearthwake.exploration";
pub const HEARTHWAKE_EXPLORATION_FILE: &str =
    "assets/voxygen/audio/soundtrack/hearthwake/exploration.ogg";

pub const HEARTHWAKE_NIGHT_TITLE: &str = "Hearthwake Night";
pub const HEARTHWAKE_NIGHT_PATH: &str = "voxygen.audio.soundtrack.hearthwake.night";
pub const HEARTHWAKE_NIGHT_FILE: &str =
    "assets/voxygen/audio/soundtrack/hearthwake/night.ogg";

pub const HEARTHWAKE_VILLAGE_TITLE: &str = "Hearthwake Village Hearthsong";
pub const HEARTHWAKE_VILLAGE_PATH: &str = "voxygen.audio.soundtrack.hearthwake.village";
pub const HEARTHWAKE_VILLAGE_FILE: &str =
    "assets/voxygen/audio/soundtrack/hearthwake/village.ogg";

pub const HEARTHWAKE_CAPITAL_TITLE: &str = "Hearthwake Capital Steward's Hall";
pub const HEARTHWAKE_CAPITAL_PATH: &str = "voxygen.audio.soundtrack.hearthwake.capital";
pub const HEARTHWAKE_CAPITAL_FILE: &str =
    "assets/voxygen/audio/soundtrack/hearthwake/capital.ogg";

pub const HEARTHWAKE_BOSS_TITLE: &str = "Hearthwake Boss Theme";
pub const HEARTHWAKE_BOSS_PATH: &str = "voxygen.audio.soundtrack.hearthwake.boss";
pub const HEARTHWAKE_BOSS_FILE: &str = "assets/voxygen/audio/soundtrack/hearthwake/boss.ogg";

/// Which Hearthwake track should play for a player position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HearthwakeAudioZone {
    /// Outside Hearthwake Reach: use the normal overworld audio.
    None,
    /// Hearthwake fields, roads, caves and delves.
    Ambient,
    /// Inside Hearthwake Village or Hearthwake Town.
    Village,
    /// Inside Hearthwake Capital.
    Capital,
    /// In combat inside Hearthwake Reach.
    Boss,
}

impl HearthwakeAudioZone {
    /// Soundtrack title for this zone when the realm is in daylight.
    pub fn soundtrack_title(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Ambient => Some(HEARTHWAKE_EXPLORATION_TITLE),
            Self::Village => Some(HEARTHWAKE_VILLAGE_TITLE),
            Self::Capital => Some(HEARTHWAKE_CAPITAL_TITLE),
            Self::Boss => Some(HEARTHWAKE_BOSS_TITLE),
        }
    }

    /// Soundtrack title for this zone. The open realm switches to its night
    /// variant when it is dark; settlements and fights keep their own tracks.
    pub fn soundtrack_title_for(self, night: bool) -> Option<&'static str> {
        if night && self == Self::Ambient {
            Some(HEARTHWAKE_NIGHT_TITLE)
        } else {
            self.soundtrack_title()
        }
    }

    pub fn ambience_path(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Ambient | Self::Village | Self::Capital | Self::Boss => {
                Some(HEARTHWAKE_AMBIENT_LOOP_PATH)
            }
        }
    }
}

/// Resolve the Hearthwake audio zone from a world position and combat state.
pub fn hearthwake_audio_zone(pos: Vec2<i32>, in_combat: bool) -> HearthwakeAudioZone {
    if !hearthwake_contains(pos) {
        return HearthwakeAudioZone::None;
    }
    if in_combat {
        return HearthwakeAudioZone::Boss;
    }
    for place in HEARTHWAKE_PLACES {
        let center = Vec2::new(place.center[0], place.center[1]);
        let reach = place.radius + 6;
        if (pos - center).magnitude_squared() <= reach * reach {
            return match place.kind {
                HearthPlaceKind::Village | HearthPlaceKind::Town => HearthwakeAudioZone::Village,
                HearthPlaceKind::Capital => HearthwakeAudioZone::Capital,
            };
        }
    }
    HearthwakeAudioZone::Ambient
}

/// Audio assets and RON paths that must exist for the Hearthwake hooks.
pub const HEARTHWAKE_AUDIO_FILES: &[(&str, &str)] = &[
    (HEARTHWAKE_AMBIENT_LOOP_PATH, HEARTHWAKE_AMBIENT_LOOP_FILE),
    (HEARTHWAKE_EXPLORATION_PATH, HEARTHWAKE_EXPLORATION_FILE),
    (HEARTHWAKE_NIGHT_PATH, HEARTHWAKE_NIGHT_FILE),
    (HEARTHWAKE_VILLAGE_PATH, HEARTHWAKE_VILLAGE_FILE),
    (HEARTHWAKE_CAPITAL_PATH, HEARTHWAKE_CAPITAL_FILE),
    (HEARTHWAKE_BOSS_PATH, HEARTHWAKE_BOSS_FILE),
];

/// Short hook string used by `hearthwake_world` biome hooks.
pub fn hearthwake_audio_hook_list() -> &'static [&'static str] {
    &[
        HEARTHWAKE_AMBIENT_LOOP_PATH,
        HEARTHWAKE_EXPLORATION_PATH,
        HEARTHWAKE_NIGHT_PATH,
        HEARTHWAKE_VILLAGE_PATH,
        HEARTHWAKE_CAPITAL_PATH,
        HEARTHWAKE_BOSS_PATH,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn project_file(relative: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(relative)
    }

    #[test]
    fn audio_files_and_ron_entries_are_wired() {
        let soundtrack = std::fs::read_to_string(project_file("assets/voxygen/audio/soundtrack.ron"))
            .expect("soundtrack.ron");
        let ambience = std::fs::read_to_string(project_file("assets/voxygen/audio/ambience.ron"))
            .expect("ambience.ron");
        for (path, file) in HEARTHWAKE_AUDIO_FILES {
            let meta = std::fs::metadata(project_file(file))
                .unwrap_or_else(|_| panic!("missing audio asset {file}"));
            assert!(meta.len() > 10_000, "audio asset {file} is too small");
            let wired = if *path == HEARTHWAKE_AMBIENT_LOOP_PATH {
                ambience.contains(path)
            } else {
                soundtrack.contains(path)
            };
            assert!(wired, "audio path {path} is not in its RON config");
        }
        assert!(soundtrack.contains(HEARTHWAKE_EXPLORATION_TITLE));
        assert!(soundtrack.contains(HEARTHWAKE_NIGHT_TITLE));
        assert!(soundtrack.contains(HEARTHWAKE_VILLAGE_TITLE));
        assert!(soundtrack.contains(HEARTHWAKE_CAPITAL_TITLE));
        assert!(soundtrack.contains(HEARTHWAKE_BOSS_TITLE));
        assert!(!soundtrack.contains("boss_stub"));
        assert!(!soundtrack.contains("(Stub)"));
        assert!(ambience.contains("HearthwakeAmbient"));
        assert_eq!(hearthwake_audio_hook_list().len(), 6);
    }

    #[test]
    fn audio_zones_cover_ambient_village_capital_and_boss() {
        let capital = HEARTHWAKE_PLACES
            .iter()
            .find(|place| place.kind == HearthPlaceKind::Capital)
            .expect("capital");
        let village = HEARTHWAKE_PLACES
            .iter()
            .find(|place| place.kind == HearthPlaceKind::Village)
            .expect("village");
        assert_eq!(
            hearthwake_audio_zone(
                Vec2::new(capital.center[0], capital.center[1]),
                false
            ),
            HearthwakeAudioZone::Capital
        );
        assert_eq!(
            hearthwake_audio_zone(
                Vec2::new(village.center[0], village.center[1]),
                false
            ),
            HearthwakeAudioZone::Village
        );
        assert_eq!(
            hearthwake_audio_zone(Vec2::new(104, 96), false),
            HearthwakeAudioZone::Ambient
        );
        assert_eq!(
            hearthwake_audio_zone(Vec2::new(104, 96), true),
            HearthwakeAudioZone::Boss
        );
        assert_eq!(
            hearthwake_audio_zone(Vec2::new(5000, 5000), false),
            HearthwakeAudioZone::None
        );
        assert_eq!(
            HearthwakeAudioZone::Capital.soundtrack_title(),
            Some(HEARTHWAKE_CAPITAL_TITLE)
        );
        assert_eq!(
            HearthwakeAudioZone::Boss.soundtrack_title(),
            Some(HEARTHWAKE_BOSS_TITLE)
        );
        assert_eq!(
            HearthwakeAudioZone::Ambient.soundtrack_title(),
            Some(HEARTHWAKE_EXPLORATION_TITLE)
        );
        assert_eq!(
            HearthwakeAudioZone::Ambient.soundtrack_title_for(false),
            Some(HEARTHWAKE_EXPLORATION_TITLE)
        );
        assert_eq!(
            HearthwakeAudioZone::Ambient.soundtrack_title_for(true),
            Some(HEARTHWAKE_NIGHT_TITLE)
        );
        assert_eq!(
            HearthwakeAudioZone::Village.soundtrack_title_for(true),
            Some(HEARTHWAKE_VILLAGE_TITLE)
        );
        assert_eq!(
            HearthwakeAudioZone::Ambient.ambience_path(),
            Some(HEARTHWAKE_AMBIENT_LOOP_PATH)
        );
        assert_eq!(HearthwakeAudioZone::None.ambience_path(), None);
    }
}
