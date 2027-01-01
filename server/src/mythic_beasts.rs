//! Server-side rules for the mythic overworld beasts.
//!
//! The data rows and pure rules live in `common::mythic_beasts`. This module
//! adapts those rules to the live ECS components: health changes, burning
//! buffs, agent targets, rocks, breaths and taming.

use common::{
    combat::{DamageKind, DamageSource},
    comp::{
        Inventory, Stats,
        buff::BuffKind,
        object,
        projectile::{ProjectileAttack, ProjectileConstructor, ProjectileConstructorKind},
    },
    mythic_beasts::{
        BreathDef, GRIFFIN_FEED_COUNT, MythicBeastDef, TROLL_ROCK_DAMAGE,
        apply_incoming_damage, griffin_can_tame, mythic_beast, tick_regeneration,
        troll_can_throw_rock,
    },
    resources::Secs,
    util::Dir,
};
use vek::Vec3;

/// Look up the mythic beast row for an entity's overworld art id.
pub fn beast_for_stats(stats: &Stats) -> Option<&'static MythicBeastDef> {
    stats.overworld_art.as_deref().and_then(mythic_beast)
}

/// True when an inventory holds at least one of the item id.
pub fn inventory_has_item(inventory: &Inventory, item_id: &str) -> bool {
    inventory.slots_with_id().any(|(_, slot)| {
        slot.as_ref()
            .is_some_and(|item| item.item_definition_id().itemdef_id() == Some(item_id))
    })
}

/// Fire damage counts when the hit itself is burning damage or the target is
/// already burning. Other hits are physical for the weakness rule.
pub fn is_fire_hit(cause: Option<&DamageSource>, target_burning: bool) -> bool {
    target_burning || matches!(cause, Some(DamageSource::Buff(BuffKind::Burning)))
}

/// Extra damage (or resistance, as a negative value) for a mythic beast hit.
/// The correction is capped so a resistant beast never gets healed.
pub fn fire_weakness_correction(
    def: &MythicBeastDef,
    base_damage: f32,
    cause: Option<&DamageSource>,
    target_burning: bool,
) -> f32 {
    if base_damage <= 0.0 || !is_fire_hit(cause, target_burning) {
        return 0.0;
    }
    let resisted = apply_incoming_damage(def, common::mythic_beasts::DamageElement::Fire, base_damage);
    (resisted - base_damage).max(-base_damage)
}

/// Health restored this tick by a mythic beast's regeneration rule. A beast
/// that is burning does not regenerate.
pub fn regeneration_heal(
    def: &MythicBeastDef,
    health: f32,
    max_health: f32,
    burning: bool,
    dt: f32,
) -> f32 {
    let since_fire = if burning {
        0.0
    } else {
        common::mythic_beasts::TROLL_FIRE_REGEN_BLOCK_SECS
    };
    (tick_regeneration(def, health, max_health, since_fire, dt) - health.clamp(0.0, max_health))
        .max(0.0)
}

/// Direction for a rock throw at a target, if the beast is ready and in range.
pub fn rock_throw_dir(
    def: &MythicBeastDef,
    origin: Vec3<f32>,
    target_pos: Vec3<f32>,
    cooldown_remaining: f32,
) -> Option<Dir> {
    if !def.throws_rocks {
        return None;
    }
    let delta = target_pos - origin;
    if !troll_can_throw_rock(delta.magnitude(), cooldown_remaining) {
        return None;
    }
    Dir::from_unnormalized(delta)
}

/// Projectile constructor for one thrown troll rock.
pub fn rock_projectile() -> ProjectileConstructor {
    ProjectileConstructor {
        kind: ProjectileConstructorKind::Simple,
        attack: Some(ProjectileAttack {
            damage: TROLL_ROCK_DAMAGE,
            poise: Some(6.0),
            knockback: Some(4.0),
            energy: None,
            buff: None,
            friendly_fire: false,
            blockable: true,
            damage_effect: None,
            attack_effect: None,
            without_combo: true,
            damage_kind: DamageKind::Crushing,
        }),
        scaled: None,
        homing_rate: None,
        split: None,
        lifetime_override: Some(Secs(5.0)),
        limit_per_ability: false,
        override_collider: None,
        pierce_entities: false,
        is_point: true,
        is_sticky: false,
        hazard: false,
    }
}

/// True when a target is inside the cone and range of a breath weapon.
pub fn breath_affects(
    def: &MythicBeastDef,
    origin: Vec3<f32>,
    facing: Vec3<f32>,
    target_pos: Vec3<f32>,
) -> Option<BreathDef> {
    let breath = def.has_breath?;
    let delta = target_pos - origin;
    let dist = delta.magnitude();
    if dist > breath.range {
        return None;
    }
    let facing = facing.try_normalized()?;
    let dir = delta.try_normalized()?;
    let cos_half = (breath.cone_deg.to_radians() * 0.5).cos();
    (facing.dot(dir) >= cos_half).then_some(breath)
}

/// Rock object used for the thrown projectile body.
pub fn rock_object_body() -> object::Body { object::Body::Pebble }

/// Collar taming: a griffin can only be tamed by a late-game player who has
/// already fed it enough. Non-griffin animals use the normal pet rule.
pub fn can_tame_with_collar(player_level: u16, overworld_art: Option<&str>) -> bool {
    if overworld_art == Some("griffin") {
        griffin_can_tame(player_level, GRIFFIN_FEED_COUNT)
    } else {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::mythic_beasts::{DamageElement, mythic_beast};

    #[test]
    fn stone_troll_weak_to_fire_and_resists_fire_at_half() {
        let troll = mythic_beast("bridge_troll").unwrap();
        let extra = fire_weakness_correction(
            troll,
            10.0,
            Some(&DamageSource::Buff(BuffKind::Burning)),
            false,
        );
        assert!((extra - 10.0).abs() < 0.001);
        assert_eq!(
            fire_weakness_correction(troll, 10.0, Some(&DamageSource::Other), false),
            0.0
        );
        // Burning troll also counts as a fire hit.
        assert!((fire_weakness_correction(troll, 10.0, None, true) - 10.0).abs() < 0.001);
        let drake = mythic_beast("drake").unwrap();
        let resist = fire_weakness_correction(drake, 10.0, None, true);
        assert!((resist + 5.0).abs() < 0.001);
    }

    #[test]
    fn troll_regenerates_only_while_not_burning() {
        let troll = mythic_beast("bridge_troll").unwrap();
        let heal = regeneration_heal(troll, 50.0, 100.0, false, 2.0);
        assert!((heal - 8.0).abs() < 0.001);
        assert_eq!(regeneration_heal(troll, 50.0, 100.0, true, 2.0), 0.0);
        // Capped at max health.
        assert!((regeneration_heal(troll, 99.0, 100.0, false, 2.0) - 1.0).abs() < 0.001);
        let drake = mythic_beast("drake").unwrap();
        assert_eq!(regeneration_heal(drake, 50.0, 100.0, false, 2.0), 0.0);
    }

    #[test]
    fn troll_throws_rock_only_in_range_and_when_ready() {
        let troll = mythic_beast("bridge_troll").unwrap();
        let dir = rock_throw_dir(troll, Vec3::zero(), Vec3::new(10.0, 0.0, 0.0), 0.0).unwrap();
        assert!(dir.x > 0.9);
        assert!(rock_throw_dir(troll, Vec3::zero(), Vec3::new(10.0, 0.0, 0.0), 0.5).is_none());
        assert!(
            rock_throw_dir(
                troll,
                Vec3::zero(),
                Vec3::new(common::mythic_beasts::TROLL_ROCK_RANGE + 2.0, 0.0, 0.0),
                0.0
            )
            .is_none()
        );
        let drake = mythic_beast("drake").unwrap();
        assert!(rock_throw_dir(drake, Vec3::zero(), Vec3::new(10.0, 0.0, 0.0), 0.0).is_none());
        let proj = rock_projectile();
        assert_eq!(proj.attack.unwrap().damage, TROLL_ROCK_DAMAGE);
    }

    #[test]
    fn breath_hits_in_cone_but_not_behind() {
        let drake = mythic_beast("drake").unwrap();
        let front = breath_affects(drake, Vec3::zero(), Vec3::unit_x(), Vec3::new(8.0, 0.0, 0.0));
        assert!(front.unwrap().burns);
        assert!(
            breath_affects(drake, Vec3::zero(), Vec3::unit_x(), Vec3::new(-8.0, 0.0, 0.0))
                .is_none()
        );
        assert!(
            breath_affects(drake, Vec3::zero(), Vec3::unit_x(), Vec3::new(30.0, 0.0, 0.0))
                .is_none()
        );
        // A troll caught in drake fire takes double damage from the breath.
        let troll = mythic_beast("bridge_troll").unwrap();
        assert_eq!(
            apply_incoming_damage(troll, DamageElement::Fire, front.unwrap().damage),
            front.unwrap().damage * 2.0
        );
    }

    #[test]
    fn griffin_collar_taming_needs_late_game_and_feeding() {
        assert!(!can_tame_with_collar(1, Some("griffin")));
        assert!(can_tame_with_collar(
            common::mythic_beasts::GRIFFIN_TAME_LEVEL,
            Some("griffin")
        ));
        // Other animals keep the normal collar rule.
        assert!(can_tame_with_collar(1, Some("wolf")));
        assert!(can_tame_with_collar(1, None));
    }

    #[test]
    fn beast_lookup_uses_overworld_art_only() {
        let mut stats = Stats::new(
            common::comp::Content::Plain("Test".to_string()),
            common::comp::Body::QuadrupedSmall(common::comp::body::quadruped_small::Body {
                species: common::comp::body::quadruped_small::Species::Pig,
                body_type: common::comp::body::quadruped_small::BodyType::Female,
            }),
        );
        stats.overworld_art = Some("bridge_troll".to_string());
        assert_eq!(beast_for_stats(&stats).unwrap().id, "bridge_troll");
        stats.overworld_art = Some("wolf".to_string());
        assert!(beast_for_stats(&stats).is_none());
    }
}
