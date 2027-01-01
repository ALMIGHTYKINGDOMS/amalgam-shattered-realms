//! Round 7 ocean rules: own dive-item icons, sea boss breaches and sanctum
//! guardian, gear-gated drowned-city vault, fishing depth tiers and rod
//! unlocks, and storm effects on ports, fish and freight.

use crate::ocean_depths::{RodTier, MAX_FISHING_LEVEL};
use crate::ocean_round6::DivingGear;
use crate::ocean_weather::SeaWeather;
use std::path::PathBuf;

fn repo_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join(rel)
}

// ---------------------------------------------------------------------------
// 1. Dive item icons
// ---------------------------------------------------------------------------

/// Dive items and the unique icon file each must use in the client manifest.
pub const DIVE_ICONS: [(&str, &str); 4] = [
    ("common.items.ocean.tools.diving_mask", "diving_mask"),
    ("common.items.ocean.tools.diving_fins", "diving_fins"),
    ("common.items.ocean.tools.diving_lantern", "diving_lantern"),
    ("common.items.ocean.tools.air_bladder", "air_bladder"),
];

/// Check the client item image manifest and icon PNG files for the four dive
/// items. Every item must point at its own icon, not the diving bell or
/// another item, and the PNG must exist with a real PNG signature.
pub fn dive_icon_errors() -> Vec<String> {
    let mut errors = Vec::new();
    let manifest = std::fs::read_to_string(repo_path("assets/voxygen/item_image_manifest.ron"))
        .unwrap_or_default();
    let mut seen = std::collections::HashSet::new();
    for (item, icon) in DIVE_ICONS {
        let expected = format!("Png(\"texture.ocean.icons.{icon}\")");
        let line = manifest.lines().find(|l| l.contains(item));
        match line {
            Some(line) if line.contains(&expected) => {}
            Some(line) => errors.push(format!(
                "dive item {item} binds to the wrong icon: {}",
                line.trim()
            )),
            None => errors.push(format!("dive item {item} has no client icon binding")),
        }
        if !seen.insert(icon) {
            errors.push(format!("dive icon {icon} is reused by more than one item"));
        }
        let path = repo_path(&format!("assets/voxygen/texture/ocean/icons/{icon}.png"));
        match std::fs::read(&path) {
            Ok(bytes) if bytes.starts_with(&[0x89, b'P', b'N', b'G']) && bytes.len() > 100 => {}
            Ok(_) => errors.push(format!("dive icon {icon}.png is not a valid PNG")),
            Err(_) => errors.push(format!("dive icon {icon}.png is missing")),
        }
    }
    errors
}

// ---------------------------------------------------------------------------
// 2. Sea bosses and sanctum guardian
// ---------------------------------------------------------------------------

/// Boss ids that must have distinct models, calls and unique drops.
pub const SEA_BOSS_IDS: [&str; 4] = ["kraken", "leviathan", "megalodon", "sanctum_guardian"];

pub fn boss_has_unique_loot(id: &str) -> bool {
    let boss = match crate::ocean_bosses::boss_by_id(id) {
        Some(boss) => boss,
        None => return false,
    };
    let mut own = 0;
    for drop in &boss.drops {
        let shared = crate::ocean_bosses::all_bosses()
            .iter()
            .filter(|other| other.id != boss.id)
            .any(|other| other.drops.contains(drop));
        if !shared {
            own += 1;
        }
    }
    own > 0
}

/// Kraken deck fight: crew hits reduce tentacle hold; returns remaining
/// tentacles after a focused crew attack and whether the boat is freed.
pub fn kraken_crew_strike(state: &mut crate::ocean_bosses::KrakenState, damage: f32) -> (u8, bool) {
    let events = state.cut_tentacle(damage);
    (
        state.tentacles_remaining,
        events
            .iter()
            .any(|e| matches!(e, crate::ocean_bosses::BossEvent::FreedBoat))
            || !state.is_wrapped(),
    )
}

// ---------------------------------------------------------------------------
// 3. Drowned-city vault gate and guardian
// ---------------------------------------------------------------------------

/// Dive gear pieces the sanctum vault gate needs before it will open.
pub fn missing_vault_gate_gear(gear: &DivingGear) -> Vec<&'static str> {
    let mut missing = Vec::new();
    if !gear.mask {
        missing.push("Diving Mask");
    }
    if !gear.fins {
        missing.push("Diving Fins");
    }
    if !gear.lantern {
        missing.push("Diving Lantern");
    }
    if !gear.air_bladder {
        missing.push("Air Bladder");
    }
    missing
}

pub fn vault_gate_opens(gear: &DivingGear) -> bool {
    missing_vault_gate_gear(gear).is_empty()
}

// ---------------------------------------------------------------------------
// 4. Fishing depth tiers and rod levels
// ---------------------------------------------------------------------------

/// Extra species active at or above each depth tier. The base catch table
/// already holds shallow reef fish; these fill the mid and deep tiers.
pub const DEPTH_EXTRA_SPECIES: [(&str, &str, f32, &str); 3] = [
    ("reef_grouper", "common.items.food.fish.coral_grouper", 6.0, "uncommon"),
    ("blue_marlin", "common.items.food.fish.storm_marlin", 12.0, "rare"),
    ("abyssal_eel", "common.items.food.fish.abyssal_eel", 22.0, "rare"),
];

/// Number of extra depth-gated species available at a given water depth.
pub fn depth_species_count(depth: f32) -> usize {
    DEPTH_EXTRA_SPECIES
        .iter()
        .filter(|(_, _, min_depth, _)| depth >= *min_depth)
        .count()
}

/// Rod tiers usable at a fishing skill level. A rod unlocks at its level and
/// stays usable above it.
pub fn unlocked_rods(level: u32) -> Vec<RodTier> {
    RodTier::ALL
        .into_iter()
        .filter(|rod| level >= rod.level_req())
        .collect()
}

pub fn rod_unlocked(rod: RodTier, level: u32) -> bool {
    level.min(MAX_FISHING_LEVEL) >= rod.level_req()
}

// ---------------------------------------------------------------------------
// 5. Sea storms
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StormEffects {
    /// Wave height multiplier over calm water.
    pub wave_scale: f32,
    /// Ports refuse trade and boats while true.
    pub ports_closed: bool,
    /// Fraction of fish that scatter away from the surface.
    pub fish_scatter: f32,
    /// Chance per storm check that a cargo ship sinks without a braced crew.
    pub cargo_sink_risk: f32,
    /// Seconds that `/trade brace` keeps a cargo ship safe.
    pub brace_seconds: f32,
}

pub const STORM_BRACE_SECONDS: f64 = 60.0;

pub fn storm_effects(weather: SeaWeather, intensity: f32) -> StormEffects {
    let intensity = intensity.clamp(0.0, 1.0);
    match weather {
        SeaWeather::Storm => StormEffects {
            wave_scale: 1.8 + intensity * 1.2,
            ports_closed: intensity >= 0.4,
            fish_scatter: 0.35 + 0.25 * intensity,
            cargo_sink_risk: (0.25 + 0.45 * intensity).min(0.7),
            brace_seconds: STORM_BRACE_SECONDS as f32,
        },
        SeaWeather::Rain => StormEffects {
            wave_scale: 1.15 + 0.25 * intensity,
            ports_closed: false,
            fish_scatter: 0.1,
            cargo_sink_risk: 0.0,
            brace_seconds: STORM_BRACE_SECONDS as f32,
        },
        SeaWeather::Fog => StormEffects {
            wave_scale: 1.0,
            ports_closed: false,
            fish_scatter: 0.0,
            cargo_sink_risk: 0.0,
            brace_seconds: STORM_BRACE_SECONDS as f32,
        },
        SeaWeather::Clear => StormEffects {
            wave_scale: 1.0,
            ports_closed: false,
            fish_scatter: 0.0,
            cargo_sink_risk: 0.0,
            brace_seconds: STORM_BRACE_SECONDS as f32,
        },
    }
}

/// True when a storm check makes a held cargo ship sink. A braced crew
/// always saves the cargo.
pub fn storm_sinks_cargo(
    weather: SeaWeather,
    intensity: f32,
    braced: bool,
    roll: f32,
) -> bool {
    if braced {
        return false;
    }
    let effects = storm_effects(weather, intensity);
    roll.clamp(0.0, 0.999_999) < effects.cargo_sink_risk
}

/// Fish bite weight in a storm: fewer common fish bite because the school
/// scatters, while big storm fish still feed.
pub fn storm_fish_weight(rarity: crate::fishing::FishRarity, weather: SeaWeather, intensity: f32) -> f32 {
    let effects = storm_effects(weather, intensity);
    let scatter = 1.0 - effects.fish_scatter;
    match weather {
        SeaWeather::Storm => match rarity {
            crate::fishing::FishRarity::Common => scatter,
            crate::fishing::FishRarity::Uncommon => 1.0,
            crate::fishing::FishRarity::Rare => 1.3,
            crate::fishing::FishRarity::Epic => 1.5,
        },
        _ => 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ocean_bosses::{BossEvent, GuardianState, KrakenState, MegalodonState};

    #[test]
    fn round7_dive_items_have_own_icons() {
        let errors = dive_icon_errors();
        assert!(errors.is_empty(), "dive icon errors: {errors:#?}");
        let icons: std::collections::HashSet<_> = DIVE_ICONS.iter().map(|(_, i)| *i).collect();
        assert_eq!(icons.len(), 4);
    }

    #[test]
    fn round7_bosses_have_art_calls_unique_loot_and_breach() {
        assert_eq!(crate::ocean_bosses::all_bosses().len(), 4);
        let errors = crate::ocean_bosses::content_errors();
        assert!(errors.is_empty(), "boss content errors: {errors:#?}");
        for id in SEA_BOSS_IDS {
            assert!(boss_has_unique_loot(id), "{id} needs unique loot");
            assert!(crate::ocean_bosses::is_ocean_boss(id));
        }
        // Megalodon circles then breaches with splash and hull damage.
        let mut mega = MegalodonState::new();
        let pos = vek::Vec3::new(0.0, 0.0, 10.0);
        let events = mega.tick(
            crate::ocean_bosses::MEGALODON_CIRCLE_SECONDS + 0.1,
            pos,
            pos + vek::Vec3::new(2.0, 0.0, 0.0),
            "voxygen.audio.sfx.ocean_bosses.megalodon_bite",
        );
        assert!(events.iter().any(|e| matches!(e, BossEvent::Breach { .. })));
        assert!(events.iter().any(|e| matches!(e, BossEvent::DamageBoat { .. })));
        // Kraken deck crew can cut every tentacle and free the boat.
        let mut kraken = KrakenState::new();
        for _ in 0..crate::ocean_bosses::KRAKEN_TENTACLES {
            kraken_crew_strike(&mut kraken, crate::ocean_bosses::KRAKEN_TENTACLE_HP);
        }
        assert!(!kraken.is_wrapped(), "kraken must let go after crew cuts");
        // Guardian slams and can die.
        let mut guardian = GuardianState::new();
        let slam = guardian.tick(crate::ocean_bosses::GUARDIAN_SLAM_SECONDS, pos, "x");
        assert!(slam.iter().any(|e| matches!(e, BossEvent::DamagePlayer { .. })));
        assert!(!guardian.die(pos, "x").is_empty());
    }

    #[test]
    fn round7_vault_gate_needs_all_dive_gear() {
        let none = DivingGear::default();
        assert!(!vault_gate_opens(&none));
        assert_eq!(missing_vault_gate_gear(&none).len(), 4);
        let all = DivingGear {
            mask: true,
            fins: true,
            lantern: true,
            air_bladder: true,
            ..Default::default()
        };
        assert!(vault_gate_opens(&all));
        let partial = DivingGear { lantern: false, ..all };
        assert_eq!(missing_vault_gate_gear(&partial), vec!["Diving Lantern"]);
        assert!(crate::ocean_bosses::can_spawn(
            "sanctum_guardian",
            &crate::ocean_bosses::SpawnContext {
                salt_water: true,
                water_depth: 20.0,
                sunken_city: true,
                sanctum_open: true,
                ..Default::default()
            }
        ));
    }

    #[test]
    fn round7_fishing_depth_and_rod_unlocks() {
        assert!(depth_species_count(2.0) < depth_species_count(10.0));
        assert!(depth_species_count(10.0) < depth_species_count(30.0));
        assert_eq!(unlocked_rods(1.0 as u32), vec![RodTier::Basic]);
        assert!(unlocked_rods(3).contains(&RodTier::Reinforced));
        assert!(!unlocked_rods(4).contains(&RodTier::Master));
        assert!(unlocked_rods(8).contains(&RodTier::Legendary));
        assert!(rod_unlocked(RodTier::Legendary, 9));
        assert!(!rod_unlocked(RodTier::Legendary, 7));
    }

    #[test]
    fn round7_storms_raise_waves_close_ports_scatter_fish_and_sink_cargo() {
        let storm = storm_effects(SeaWeather::Storm, 0.9);
        assert!(storm.wave_scale > 2.5);
        assert!(storm.ports_closed);
        assert!(storm.fish_scatter > 0.4);
        assert!(storm.cargo_sink_risk > 0.5);
        assert!(!storm_sinks_cargo(SeaWeather::Storm, 0.9, true, 0.0));
        assert!(storm_sinks_cargo(SeaWeather::Storm, 0.9, false, 0.1));
        assert!(!storm_effects(SeaWeather::Clear, 0.9).ports_closed);
        assert!(storm_fish_weight(crate::fishing::FishRarity::Common, SeaWeather::Storm, 0.9) < 1.0);
        assert!(storm_fish_weight(crate::fishing::FishRarity::Rare, SeaWeather::Storm, 0.9) > 1.0);
    }
}
