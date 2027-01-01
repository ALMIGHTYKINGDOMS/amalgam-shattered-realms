//! Headless mob level and stat scaling rules.
//!
//! A mob level comes from the region base curve, distance from the world
//! spawn, cave depth and a small push from the nearest player's level. Every
//! mob kind has its own health, damage and armour growth in
//! `assets/common/mob_scaling.ron`. Bosses keep a fixed minimum from the boss
//! table and are capped at a fixed number of levels above it.
//!
//! Drop quality uses the mob's existing drop table as the base tier. A deep
//! area can roll a small chance at Rare or Epic, and a higher-level mob has a
//! larger chance to raise one drop tier.

use crate::{
    bosses::{BossDef, REALMS},
    gear_tier::{GearTier, player_level_cap},
};
use serde::Deserialize;
use std::sync::OnceLock;
use vek::{Vec2, Vec3};

const DATA_RON: &str = include_str!("../../assets/common/mob_scaling.ron");
static DATA: OnceLock<MobScalingData> = OnceLock::new();

/// Validated mob scaling data loaded from the RON file.
#[derive(Clone, Debug, Deserialize)]
pub struct MobScalingData {
    pub regions: Vec<RegionCurve>,
    pub kinds: Vec<KindGrowth>,
    pub default_kind: KindGrowth,
    pub bosses: BossScaling,
    pub drops: DropScaling,
}

/// Level curve for one region.
#[derive(Clone, Debug, Deserialize)]
pub struct RegionCurve {
    pub id: String,
    pub name: String,
    pub base_level: u16,
    pub distance_per_100_blocks: f32,
    pub distance_bonus_cap: f32,
    pub cave_bonus_per_block: f32,
    pub cave_bonus_cap: f32,
}

/// Per-kind stat growth per level above level 1.
#[derive(Clone, Debug, Deserialize)]
pub struct KindGrowth {
    pub kind: String,
    pub match_terms: Vec<String>,
    pub health_growth: f32,
    pub damage_growth: f32,
    pub armour_growth: f32,
}

/// Boss minimum and cap settings.
#[derive(Clone, Debug, Deserialize)]
pub struct BossScaling {
    pub cap_above_minimum: u16,
}

/// Drop quality chances and the level needed for each gear tier.
#[derive(Clone, Debug, Deserialize)]
pub struct DropScaling {
    pub upgrade_base_chance: f32,
    pub upgrade_chance_per_step: f32,
    pub upgrade_levels_per_step: f32,
    pub upgrade_max_chance: f32,
    pub deep_distance: f32,
    pub deep_cave_depth: f32,
    pub deep_epic_chance: f32,
    pub deep_rare_chance: f32,
    pub tier_min_levels: Vec<u16>,
}

/// Loaded mob scaling data.
pub fn data() -> &'static MobScalingData {
    DATA.get_or_init(|| ron::from_str(DATA_RON).expect("valid mob scaling data"))
}

/// Multipliers for health, damage and armour at a mob's level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MobStatMultipliers {
    pub health: f32,
    pub damage: f32,
    pub armour: f32,
}

/// Scaled stats after applying a mob kind's growth at its level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MobScaledStats {
    pub health: f32,
    pub damage: f32,
    pub armour: f32,
}

/// Region curve for an id. Unknown ids use the overworld curve.
pub fn region_curve(region_id: &str) -> &'static RegionCurve {
    let data = data();
    data.regions
        .iter()
        .find(|region| region.id.eq_ignore_ascii_case(region_id))
        .or_else(|| data.regions.iter().find(|region| region.id == "overworld"))
        .expect("overworld region curve")
}

/// Stat growth for a kind name or entity config path. The most specific
/// matching row in the data file wins; unknown kinds use the default row.
pub fn growth_for_kind(kind_or_entity: &str) -> &'static KindGrowth {
    let data = data();
    let name = kind_or_entity.to_ascii_lowercase();
    data.kinds
        .iter()
        .find(|row| {
            row.kind.eq_ignore_ascii_case(&name)
                || row
                    .match_terms
                    .iter()
                    .any(|term| name.contains(term.as_str()))
        })
        .unwrap_or(&data.default_kind)
}

/// Mob level cap for the current player cap: 100 now, 120 when the top realm
/// is unlocked.
pub const fn mob_level_cap(top_realm_unlocked: bool) -> u16 { player_level_cap(top_realm_unlocked) }

fn raw_mob_level(
    region_id: &str,
    distance_from_spawn: f32,
    cave_depth: f32,
    player_level: u16,
    top_realm_unlocked: bool,
) -> f32 {
    let region = region_curve(region_id);
    let distance = distance_from_spawn.max(0.0);
    let depth = cave_depth.max(0.0);
    let distance_bonus =
        (distance / 100.0 * region.distance_per_100_blocks).min(region.distance_bonus_cap);
    let cave_bonus = (depth * region.cave_bonus_per_block).min(region.cave_bonus_cap);
    let player_push = (player_level as f32 * 0.10).min(12.0);
    let cap = mob_level_cap(top_realm_unlocked) as f32;
    (region.base_level as f32 + distance_bonus + cave_bonus + player_push).clamp(1.0, cap)
}

/// Mob level for an area. Level rises with distance from the spawn, cave
/// depth and a small push from the nearest player's level. The result is
/// clamped to the current player cap: 100 now, 120 after the top realm.
pub fn mob_level(
    region_id: &str,
    distance_from_spawn: f32,
    cave_depth: f32,
    player_level: u16,
    top_realm_unlocked: bool,
) -> u16 {
    raw_mob_level(
        region_id,
        distance_from_spawn,
        cave_depth,
        player_level,
        top_realm_unlocked,
    )
    .round() as u16
}

/// Boss level keeps the boss table's fixed minimum and is capped at a fixed
/// number of levels above that minimum (and at the global player cap).
pub fn boss_level(
    boss: &BossDef,
    region_id: &str,
    distance_from_spawn: f32,
    cave_depth: f32,
    player_level: u16,
    top_realm_unlocked: bool,
) -> u16 {
    let data = data();
    let global_cap = mob_level_cap(top_realm_unlocked);
    let minimum = boss.level.max(1).min(global_cap);
    let cap = minimum
        .saturating_add(data.bosses.cap_above_minimum)
        .min(global_cap)
        .max(minimum);
    raw_mob_level(
        region_id,
        distance_from_spawn,
        cave_depth,
        player_level,
        top_realm_unlocked,
    )
    .round()
    .clamp(minimum as f32, cap as f32) as u16
}

/// Region id for a world position. Positions inside a painted realm use that
/// realm's curve; everything else uses the overworld curve.
pub fn region_id_for_position(pos: Vec2<f32>) -> &'static str {
    REALMS
        .iter()
        .find(|realm| {
            if realm.biome_radius <= 0 {
                return false;
            }
            let dx = pos.x - realm.center[0] as f32;
            let dy = pos.y - realm.center[1] as f32;
            let radius = realm.biome_radius as f32;
            dx * dx + dy * dy <= radius * radius
        })
        .map(|realm| realm.id)
        .filter(|id| data().regions.iter().any(|region| region.id == *id))
        .unwrap_or("overworld")
}

/// Mob level for a world position, measured from the world spawn point.
pub fn mob_level_at(
    position: Vec3<f32>,
    spawn: Vec3<f32>,
    player_level: u16,
    top_realm_unlocked: bool,
) -> u16 {
    let region_id = region_id_for_position(position.xy());
    let distance = position.xy().distance(spawn.xy());
    let cave_depth = (-position.z).max(0.0);
    mob_level(
        region_id,
        distance,
        cave_depth,
        player_level,
        top_realm_unlocked,
    )
}

/// Boss level for a world position, keeping the boss table minimum and cap.
pub fn boss_level_at(
    boss: &BossDef,
    position: Vec3<f32>,
    spawn: Vec3<f32>,
    player_level: u16,
    top_realm_unlocked: bool,
) -> u16 {
    let region_id = region_id_for_position(position.xy());
    let distance = position.xy().distance(spawn.xy());
    let cave_depth = (-position.z).max(0.0);
    boss_level(
        boss,
        region_id,
        distance,
        cave_depth,
        player_level,
        top_realm_unlocked,
    )
}

/// Add a mob's level-based armour growth to its damage reduction. A level 1
/// mob (armour multiplier 1.0) keeps its existing reduction.
pub fn scaled_armour_reduction(base_reduction: f32, armour_mult: f32) -> f32 {
    let base = base_reduction.clamp(0.0, 0.9);
    let added = 0.10 * (1.0 - 1.0 / armour_mult.max(1.0));
    1.0 - (1.0 - base) * (1.0 - added)
}

/// Stat multipliers for a mob kind at a level. Level 1 is the base stats.
pub fn stat_multipliers(kind_or_entity: &str, level: u16) -> MobStatMultipliers {
    let growth = growth_for_kind(kind_or_entity);
    let steps = level.max(1).saturating_sub(1) as f32;
    MobStatMultipliers {
        health: 1.0 + growth.health_growth * steps,
        damage: 1.0 + growth.damage_growth * steps,
        armour: 1.0 + growth.armour_growth * steps,
    }
}

/// Scale base health, damage and armour for a mob kind and level.
pub fn scaled_stats(
    base_health: f32,
    base_damage: f32,
    base_armour: f32,
    kind_or_entity: &str,
    level: u16,
) -> MobScaledStats {
    let mult = stat_multipliers(kind_or_entity, level);
    MobScaledStats {
        health: base_health * mult.health,
        damage: base_damage * mult.damage,
        armour: base_armour * mult.armour,
    }
}

/// Highest gear tier a mob of this level can drop.
pub fn tier_cap_for_level(level: u16) -> GearTier {
    let data = data();
    data.drops
        .tier_min_levels
        .iter()
        .enumerate()
        .rev()
        .find(|(_, min_level)| level >= **min_level)
        .and_then(|(index, _)| GearTier::ALL.get(index).copied())
        .unwrap_or(GearTier::Common)
}

/// Display tier for a mob of this level. This matches the item tier scale.
pub fn mob_tier_for_level(level: u16) -> GearTier { tier_cap_for_level(level) }

fn deep_area(distance_from_spawn: f32, cave_depth: f32) -> bool {
    let data = data();
    distance_from_spawn.max(0.0) >= data.drops.deep_distance
        || cave_depth.max(0.0) >= data.drops.deep_cave_depth
}

fn upgrade_chance(level: u16) -> f32 {
    let data = data();
    let chance = data.drops.upgrade_base_chance
        + (level as f32 / data.drops.upgrade_levels_per_step) * data.drops.upgrade_chance_per_step;
    chance.clamp(0.0, data.drops.upgrade_max_chance)
}

/// Roll the tier for one drop. `base_tier` comes from the mob's existing drop
/// table and is always the floor: this never downgrades a drop. The mob level
/// caps the tier. Deep areas add a small chance at Rare and Epic, and higher
/// level mobs have a larger chance to raise one step.
///
/// `roll` is a value in `[0.0, 1.0)`.
pub fn roll_drop_tier(
    base_tier: GearTier,
    mob_level: u16,
    distance_from_spawn: f32,
    cave_depth: f32,
    roll: f32,
) -> GearTier {
    let data = data();
    let level = mob_level.max(1);
    let cap = tier_cap_for_level(level);
    let roll = if roll.is_finite() {
        roll.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let mut tier = base_tier;

    if deep_area(distance_from_spawn, cave_depth) {
        if roll < data.drops.deep_epic_chance && cap >= GearTier::Epic {
            tier = tier.max(GearTier::Epic.min(cap));
        } else if roll < data.drops.deep_rare_chance && cap >= GearTier::Rare {
            tier = tier.max(GearTier::Rare.min(cap));
        }
    }

    if tier == base_tier && roll < upgrade_chance(level) {
        if let Some(next) = base_tier.next() {
            if next <= cap {
                tier = tier.max(next);
            } else if base_tier < cap {
                tier = tier.max(cap);
            }
        }
    }

    tier.max(base_tier)
}

/// Nameplate text for a mob. Shows the level always, and adds the tier name
/// for Rare and higher.
pub fn mob_nameplate_name(name: &str, level: u16) -> String {
    let tier = mob_tier_for_level(level);
    if tier >= GearTier::Rare {
        format!("Lv {level} {name} [{}]", tier.name())
    } else {
        format!("Lv {level} {name}")
    }
}
