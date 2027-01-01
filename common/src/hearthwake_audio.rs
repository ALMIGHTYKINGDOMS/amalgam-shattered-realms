//! Audio hooks for Hearthwake Reach.
//!
//! The tracks live in the existing voxygen audio system: the ambient loop is
//! an ambience track, and the village, capital and boss tracks are soundtrack
//! entries. The server/client audio layers use the zone rules below so the
//! Hearthwake tracks play inside the realm and its settlements.

use crate::realm_hearthwake::world::{HEARTHWAKE_PLACES, HearthPlaceKind, hearthwake_contains};
use vek::Vec2;

pub const HEARTHWAKE_AMBIENT_LOOP_TITLE: &str = "Hearthwake Reach Ambient Loop";
pub const HEARTHWAKE_AMBIENT_LOOP_PATH: &str = "voxygen.audio.ambience.hearthwake_ambient_loop";
pub const HEARTHWAKE_AMBIENT_LOOP_FILE: &str =
    "assets/voxygen/audio/ambience/hearthwake_ambient_loop.ogg";

pub const HEARTHWAKE_VILLAGE_TITLE: &str = "Hearthwake Village Hearthsong";
pub const HEARTHWAKE_VILLAGE_PATH: &str = "voxygen.audio.soundtrack.hearthwake.village";
pub const HEARTHWAKE_VILLAGE_FILE: &str =
    "assets/voxygen/audio/soundtrack/hearthwake/village.ogg";

pub const HEARTHWAKE_CAPITAL_TITLE: &str = "Hearthwake Capital Steward's Hall";
pub const HEARTHWAKE_CAPITAL_PATH: &str = "voxygen.audio.soundtrack.hearthwake.capital";
pub const HEARTHWAKE_CAPITAL_FILE: &str =
    "assets/voxygen/audio/soundtrack/hearthwake/capital.ogg";

pub const HEARTHWAKE_BOSS_TITLE: &str = "Ashen Warden Boss Theme (Stub)";
pub const HEARTHWAKE_BOSS_PATH: &str = "voxygen.audio.soundtrack.hearthwake.boss_stub";
pub const HEARTHWAKE_BOSS_FILE: &str =
    "assets/voxygen/audio/soundtrack/hearthwake/boss_stub.ogg";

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
    /// Soundtrack title for this zone, or `None` for the ambient loop only.
    pub fn soundtrack_title(self) -> Option<&'static str> {
        match self {
            Self::None | Self::Ambient => None,
            Self::Village => Some(HEARTHWAKE_VILLAGE_TITLE),
            Self::Capital => Some(HEARTHWAKE_CAPITAL_TITLE),
            Self::Boss => Some(HEARTHWAKE_BOSS_TITLE),
        }
    }

    pub fn ambience_path(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Ambient | Self::Village | Self::Capital | Self::Boss => {
                Some(HEARTHWAKE_AMBIENT_LOOP_PATH)
            },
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
    (HEARTHWAKE_VILLAGE_PATH, HEARTHWAKE_VILLAGE_FILE),
    (HEARTHWAKE_CAPITAL_PATH, HEARTHWAKE_CAPITAL_FILE),
    (HEARTHWAKE_BOSS_PATH, HEARTHWAKE_BOSS_FILE),
];

/// Short hook string used by `hearthwake_world` biome hooks.
pub fn hearthwake_audio_hook_list() -> &'static [&'static str] {
    &[
        HEARTHWAKE_AMBIENT_LOOP_PATH,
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
            assert!(project_file(file).is_file(), "missing audio asset {file}");
            let wired = if *path == HEARTHWAKE_AMBIENT_LOOP_PATH {
                ambience.contains(path)
            } else {
                soundtrack.contains(path)
            };
            assert!(wired, "audio path {path} is not in its RON config");
        }
        assert!(soundtrack.contains(HEARTHWAKE_VILLAGE_TITLE));
        assert!(soundtrack.contains(HEARTHWAKE_CAPITAL_TITLE));
        assert!(soundtrack.contains(HEARTHWAKE_BOSS_TITLE));
        assert!(ambience.contains("HearthwakeAmbient"));
        assert_eq!(hearthwake_audio_hook_list().len(), 4);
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
            HearthwakeAudioZone::Ambient.ambience_path(),
            Some(HEARTHWAKE_AMBIENT_LOOP_PATH)
        );
        assert_eq!(HearthwakeAudioZone::None.ambience_path(), None);
    }
}
