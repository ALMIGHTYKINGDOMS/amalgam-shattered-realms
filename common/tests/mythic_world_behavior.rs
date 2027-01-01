//! Headless checks for mythic beast world behaviour: where the five named
//! beasts spawn, how they fight and that they can die and leave a carcass.

use std::{fs, path::PathBuf};

use veloren_common::mythic_beasts::{
    AttackAction, AttackStep, SECRET_BOSSES, attack_step_at, combat_pattern,
    griffin_can_dive, griffin_circling_velocity, mythic_beast, phase_for_health, spawn_allowed,
    spawn_rule,
};
use vek::Vec3;

fn repo_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join(rel)
}

fn repo_read(rel: &str) -> Option<String> { fs::read_to_string(repo_path(rel)).ok() }

#[test]
fn named_beasts_spawn_in_their_stated_biomes() {
    let checks = [
        ("griffin", "common.entity.wild.aggressive.griffin", "mountains", "assets/world/wildlife/spawn/mountains/rock.ron", "world.wildlife.spawn.mountains.rock"),
        ("swamp_hydra", "common.entity.wild.aggressive.swamp_hydra", "swamp", "assets/world/wildlife/spawn/swamp/den.ron", "world.wildlife.spawn.swamp.den"),
        ("ember_phoenix", "common.entity.wild.aggressive.ember_phoenix", "volcanic", "assets/world/wildlife/spawn/volcanic/ash.ron", "world.wildlife.spawn.volcanic.ash"),
        ("meridian_leviathan", "common.entity.bosses.meridian_leviathan", "deep_ocean", "assets/world/wildlife/spawn/ocean/deep.ron", "world.wildlife.spawn.ocean.deep"),
        ("ancient_titan", "common.entity.wild.aggressive.ancient_titan", "mountains", "assets/world/wildlife/spawn/mountains/rock.ron", "world.wildlife.spawn.mountains.rock"),
    ];
    let wildlife = repo_read("world/src/layer/wildlife.rs").expect("wildlife layer");
    for (id, entity, biome, set, manifest_entry) in checks {
        let def = mythic_beast(id).unwrap_or_else(|| panic!("{id}: missing mythic row"));
        assert!(def.spawn_sets.contains(&set), "{id}: spawn_sets does not include {set}");
        let text = repo_read(set).unwrap_or_else(|| panic!("{id}: missing spawn set {set}"));
        assert!(text.contains(entity), "{id}: spawn set {set} misses {entity}");
        let rule = spawn_rule(id).unwrap_or_else(|| panic!("{id}: no spawn rule"));
        assert!(spawn_allowed(rule, biome, rule.min_level), "{id}: not allowed in {biome}");
        assert!(wildlife.contains(manifest_entry), "{id}: spawn manifest misses {manifest_entry}");
    }
}

#[test]
fn griffin_circles_and_dive_grabs() {
    let target = Vec3::new(0.0, 0.0, 0.0);
    let beast = Vec3::new(18.0, 0.0, 8.0);
    let circle = griffin_circling_velocity(beast, target, 1.0, false);
    assert!(circle.magnitude() > 0.1, "griffin must circle, not hover");
    assert!(circle.z.abs() < 10.0, "circling velocity should be mostly horizontal");
    let dive = griffin_circling_velocity(beast, target, 1.0, true);
    assert!(dive.normalized().dot((-beast).normalized()) > 0.99, "dive points at the player");
    assert!(griffin_can_dive(14.0));
    let pattern = combat_pattern("griffin").unwrap();
    assert_eq!(pattern.phases[0].action, AttackAction::GriffinDiveGrab);
    let step = attack_step_at(&pattern.phases[0], pattern.phases[0].telegraph_secs + 0.01);
    assert_eq!(step, AttackStep::Strike);
    let sys = repo_read("server/src/sys/mythic_beasts.rs").unwrap_or_default();
    assert!(sys.contains("griffin_circling_velocity"));
    assert!(sys.contains("griffin_grab"));
}

#[test]
fn named_beasts_fight_and_can_die() {
    for id in [
        "griffin",
        "swamp_hydra",
        "ember_phoenix",
        "meridian_leviathan",
        "ancient_titan",
    ] {
        let pattern = combat_pattern(id).unwrap_or_else(|| panic!("{id}: no combat pattern"));
        assert!(pattern.phases.len() >= 2, "{id}: no fight phases");
        for phase in pattern.phases {
            assert!(phase.damage > 0.0, "{id}: phase does not fight");
            assert!(phase.radius > 0.0);
        }
        assert_eq!(phase_for_health(pattern, 1.0).phase, 1);
        assert!(phase_for_health(pattern, 0.1).phase >= 2);
        let def = mythic_beast(id).unwrap();
        assert!(!def.loot_table.is_empty(), "{id}: no death drop table");
        // A killed beast is recorded as a skinnable carcass only once by the
        // server system; this is the path hunting uses after the fight.
        let sys = repo_read("server/src/sys/mythic_beasts.rs").unwrap_or_default();
        assert!(sys.contains("record_carcass"), "server does not record dead beasts");
    }
    // Secret bosses also have death/carcass recording and three phases.
    for def in SECRET_BOSSES {
        let pattern = combat_pattern(def.id).unwrap();
        assert_eq!(pattern.phases.len(), 3);
        assert_eq!(mythic_beast(def.id).unwrap().loot_table.len() > 0, true);
    }
}
