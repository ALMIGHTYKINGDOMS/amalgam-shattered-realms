//! Server runtime glue for mob scaling.
//!
//! The rules live in `common::mob_scaling`. This module gives a spawned mob
//! its level and scaled health, damage and armour, upgrades death drops by the
//! level rule, and keeps an assigned level when a save is reloaded.

use common::{
    bosses::boss_for_content,
    comp::{Alignment, Body, Health, Player, Pos, SkillSet, Stats},
    event::NpcBuilder,
    gear_tier::GearTier,
    mob_scaling::{
        boss_level_at, mob_level_at, region_id_for_position, roll_drop_tier,
        scaled_armour_reduction, stat_multipliers,
    },
};
use rand::RngExt;
use specs::{Join, WorldExt};
use vek::Vec3;

use crate::SpawnPoint;

/// Estimate a player level from earned skill points. The game has no separate
/// player level yet, so this keeps the curve's small player push real without
/// changing player progression.
pub fn player_level_from_skills(skill_set: &SkillSet) -> u16 {
    let earned_sp: u32 = skill_set
        .skill_groups()
        .map(|group| u32::from(group.earned_sp))
        .sum();
    (1 + earned_sp / 4).min(120) as u16
}

/// Nearest player level and whether a player is in the top realm. Used by the
/// spawn hook to pick the player push and the level cap.
pub fn nearest_player_info(world: &specs::World, from: Vec3<f32>) -> (u16, bool) {
    let positions = world.read_storage::<Pos>();
    let players = world.read_storage::<Player>();
    let skill_sets = world.read_storage::<SkillSet>();
    let mut nearest: Option<(f32, u16)> = None;
    let mut top_realm_unlocked = false;
    for (pos, _player, skills) in (&positions, &players, &skill_sets).join() {
        if region_id_for_position(pos.0.xy()) == "the_unmade" {
            top_realm_unlocked = true;
        }
        let distance_sq = pos.0.distance_squared(from);
        if nearest.is_none_or(|(best, _)| distance_sq < best) {
            nearest = Some((distance_sq, player_level_from_skills(skills)));
        }
    }
    (nearest.map_or(1, |(_, level)| level), top_realm_unlocked)
}

/// Match key for the per-kind growth table, from the overworld art id, name
/// and body description (so species names such as "Wolf" match).
pub fn mob_kind_key(stats: &Stats, body: &Body) -> String {
    let mut key = String::new();
    if let Some(art) = &stats.overworld_art {
        key.push_str(art);
        key.push(' ');
    }
    key.push_str(stats.name.hacky_descriptor());
    key.push(' ');
    key.push_str(&format!("{body:?}"));
    key
}

/// Level a fresh mob gets at `pos` from the region, spawn distance, cave depth
/// and nearest player level. Bosses keep their table minimum and cap.
pub fn spawn_level(
    stats: &Stats,
    pos: Vec3<f32>,
    spawn: Vec3<f32>,
    player_level: u16,
    top_realm_unlocked: bool,
) -> u16 {
    if let Some(boss) = boss_for_content(&stats.name) {
        boss_level_at(boss, pos, spawn, player_level, top_realm_unlocked)
    } else {
        mob_level_at(pos, spawn, player_level, top_realm_unlocked)
    }
}

/// Apply a level's health, damage and armour multipliers to live stats and
/// health. Returns false when the stats already carry a mob level, so a mob
/// never gets scaled or rerolled twice.
pub fn apply_mob_level(
    stats: &mut Stats,
    health: &mut Health,
    kind_or_entity: &str,
    level: u16,
) -> bool {
    if stats.mob_level.is_some() {
        return false;
    }
    let mult = stat_multipliers(kind_or_entity, level);
    stats.mob_level = Some(level);
    stats.max_health_modifiers.mult_mod *= mult.health;
    stats.attack_damage_modifier *= mult.damage;
    stats.damage_reduction.pos_mod =
        scaled_armour_reduction(stats.damage_reduction.pos_mod, mult.armour);
    if let Some(maximum) = health.needs_maximum_update(stats.max_health_modifiers) {
        health.update_internal_integer_maximum(maximum);
    }
    health.set_amount(health.maximum());
    true
}

/// Scale one freshly spawned NPC builder before it becomes an ECS entity.
/// Returns the assigned level, or `None` when the NPC is not a scaled mob or
/// already has a level.
pub fn scale_spawned_npc(
    npc: &mut NpcBuilder,
    pos: Vec3<f32>,
    world: &specs::World,
) -> Option<u16> {
    if npc.stats.mob_level.is_some() {
        return None;
    }
    let is_boss = boss_for_content(&npc.stats.name).is_some();
    let is_mob = matches!(
        npc.alignment,
        Alignment::Wild | Alignment::Enemy | Alignment::Tame
    );
    if !is_boss && !is_mob {
        return None;
    }

    let spawn = world
        .try_fetch::<SpawnPoint>()
        .map_or_else(|| SpawnPoint::default().0, |spawn| spawn.0);
    let (player_level, top_realm_unlocked) = nearest_player_info(world, pos);
    let level = spawn_level(
        &npc.stats,
        pos,
        spawn,
        player_level,
        top_realm_unlocked,
    );
    let kind = mob_kind_key(&npc.stats, &npc.body);
    if npc.health.is_none() {
        npc.health = Some(Health::new(npc.body));
    }
    let health = npc.health.as_mut().expect("health created above");
    apply_mob_level(&mut npc.stats, health, &kind, level).then_some(level)
}

/// Raise the tier of one drop using the level and depth rule. Never lowers it.
pub fn upgrade_drop_tier(
    item: &mut common::comp::Item,
    mob_level: u16,
    distance_from_spawn: f32,
    cave_depth: f32,
    roll: f32,
) -> GearTier {
    let base = item.gear_tier();
    let tier = roll_drop_tier(base, mob_level, distance_from_spawn, cave_depth, roll);
    if tier > base {
        item.set_gear_tier(tier);
    }
    tier
}

/// Apply death drop quality rolls to a mob's drop list.
pub fn upgrade_drop_tiers_with_rolls<F>(
    items: &mut [(u32, common::comp::Item)],
    mob_level: u16,
    distance_from_spawn: f32,
    cave_depth: f32,
    mut roll: F,
) where
    F: FnMut() -> f32,
{
    for (_, item) in items.iter_mut() {
        upgrade_drop_tier(item, mob_level, distance_from_spawn, cave_depth, roll());
    }
}

/// Apply death drop quality rolls using the server RNG.
pub fn upgrade_drop_tiers(
    items: &mut [(u32, common::comp::Item)],
    mob_level: u16,
    distance_from_spawn: f32,
    cave_depth: f32,
) {
    let mut rng = rand::rng();
    upgrade_drop_tiers_with_rolls(
        items,
        mob_level,
        distance_from_spawn,
        cave_depth,
        || rng.random(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::{
        comp::{Content, Item, object::Body as ObjectBody},
        mob_scaling::mob_level,
    };
    use specs::{World, WorldExt};

    fn test_world(spawn: Vec3<f32>) -> World {
        let mut world = World::new();
        world.insert(SpawnPoint(spawn));
        world.register::<Pos>();
        world.register::<Player>();
        world.register::<SkillSet>();
        world
    }

    fn wolf_builder() -> (NpcBuilder, Body, Health) {
        // Use a normal low-health body so the level 61 health scaling stays
        // below the Health maximum clamp.
        let body = Body::Object(ObjectBody::HaniwaSentry);
        let stats = Stats::new(Content::Plain("Wolf".to_owned()), body);
        let health = Health::new(body);
        let npc = NpcBuilder::new(stats, body, Alignment::Wild).with_health(health.clone());
        (npc, body, health)
    }

    #[test]
    fn spawned_mob_gets_curve_level_and_scaled_stats() {
        let world = test_world(Vec3::zero());
        let pos = Vec3::new(800.0, 0.0, 0.0);
        let (mut npc, _body, _health) = wolf_builder();
        let base_health = npc.health.as_ref().unwrap().base_max();

        let level = scale_spawned_npc(&mut npc, pos, &world).expect("mob scaled");
        assert_eq!(level, mob_level("overworld", 800.0, 0.0, 1, false));
        assert_eq!(level, 61);
        assert_eq!(npc.stats.mob_level, Some(61));

        let mult = stat_multipliers("wolf", 61);
        assert!((npc.stats.attack_damage_modifier - mult.damage).abs() < 0.0001);
        assert!(
            (npc.stats.max_health_modifiers.mult_mod - mult.health).abs() < 0.0001
        );
        let health = npc.health.as_ref().unwrap();
        assert!((health.maximum() - base_health * mult.health).abs() < 0.1);
        assert!((health.current() - health.maximum()).abs() < 0.1);
        let expected_armour = scaled_armour_reduction(0.0, mult.armour);
        assert!(
            (npc.stats.damage_reduction.pos_mod - expected_armour).abs() < 0.0001
        );
        assert!(npc.stats.damage_reduction.pos_mod > 0.0);
    }

    #[test]
    fn deep_mob_can_roll_a_higher_tier_on_death() {
        let mut items = vec![(
            1,
            Item::new_from_asset_expect("common.items.weapons.sword_1h.starter"),
        )];
        assert_eq!(items[0].1.gear_tier(), GearTier::Common);
        upgrade_drop_tiers_with_rolls(&mut items, 80, 500.0, 0.0, || 0.01);
        assert_eq!(items[0].1.gear_tier(), GearTier::Epic);

        let mut shallow = vec![(
            1,
            Item::new_from_asset_expect("common.items.weapons.sword_1h.starter"),
        )];
        upgrade_drop_tiers_with_rolls(&mut shallow, 1, 0.0, 0.0, || 0.01);
        assert_eq!(shallow[0].1.gear_tier(), GearTier::Common);
    }

    #[test]
    fn reloaded_mob_keeps_its_level_and_stats() {
        let world = test_world(Vec3::zero());
        let pos = Vec3::new(800.0, 0.0, 0.0);
        let (mut npc, _body, _health) = wolf_builder();
        assert_eq!(scale_spawned_npc(&mut npc, pos, &world), Some(61));

        let saved = serde_json::to_string(&npc.stats).expect("serialize stats");
        let mut loaded: Stats = serde_json::from_str(&saved).expect("load stats");
        assert_eq!(loaded.mob_level, Some(61));
        let loaded_damage = loaded.attack_damage_modifier;
        let loaded_health_mult = loaded.max_health_modifiers.mult_mod;

        let body = loaded.original_body;
        let health = Health::new(body);
        let mut loaded_npc =
            NpcBuilder::new(loaded, body, Alignment::Wild).with_health(health);
        // Reload near spawn at a low level: the stored level must not reroll.
        assert_eq!(scale_spawned_npc(&mut loaded_npc, Vec3::zero(), &world), None);
        assert_eq!(loaded_npc.stats.mob_level, Some(61));
        assert_eq!(loaded_npc.stats.attack_damage_modifier, loaded_damage);
        assert_eq!(loaded_npc.stats.max_health_modifiers.mult_mod, loaded_health_mult);
    }
}
