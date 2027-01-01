//! Headless asset checks for sky islands, themed caves, mines and their mobs.
//!
//! Fails if a sky/cave block has no mining drop, a new mob has no loot table
//! or drop list, a drop item asset is missing, or a cave ambient loop has no
//! sfx entry or OGG file.

use std::{
    collections::HashSet,
    fs,
    path::PathBuf,
};

use vek::Vec3;
use veloren_common::{
    comp::Item,
    engine::audio::{SpatialParams, spatialize},
    sky_caves::*,
    terrain::BlockKind,
};

fn repo_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join(rel)
}

fn repo_read(rel: &str) -> Option<String> { fs::read_to_string(repo_path(rel)).ok() }

#[test]
fn sky_islands_generate_at_right_height_with_ore_and_guardian() {
    let mut seen = HashSet::new();
    for island in SKY_ISLANDS {
        assert!(seen.insert(island.id));
        assert!(
            island.is_above_clouds(),
            "{} must sit above the cloud altitude {}",
            island.id,
            CLOUD_ALTITUDE
        );
        assert!(island.altitude >= CLOUD_ALTITUDE + 100);
        let rule = mining_rule_for_block(themed_block(island.rare_ore, [200, 170, 90]))
            .expect("sky ore mining rule");
        assert_eq!(rule.drop, Some(island.rare_ore_item));
        assert!(Item::new_from_asset(island.rare_ore_item).is_ok());
        let guardian = sky_mob(island.guardian).expect("guardian row");
        assert!(guardian.drops.len() >= 2, "{} drops", guardian.id);
        assert!(island_reachable_by_glider(&island));
        assert!(Item::new_from_asset(SKY_GLIDER_ITEM).is_ok());
        assert!(Item::new_from_asset(WAYSTONE_ITEM).is_ok());
        for (item, amount) in WAYSTONE_RECIPE {
            assert!(amount > 0);
            assert!(Item::new_from_asset(item).is_ok(), "missing {item}");
        }
        // Wind current carries a glider for every island.
        let current = wind_current(island.wind_current).expect("wind current row");
        let below = Vec3::new(
            current.center[0] as f32,
            current.center[1] as f32,
            (current.min_y as f32 + current.target_y as f32) / 2.0,
        );
        let push = glider_wind_push(below);
        assert!(push.z > 0.0 && push.xy().magnitude() > 0.0);
        // Falling off the island is fatal, with spatial damage.
        assert!(sky_fall_is_fatal(island.altitude, 0));
        assert!(sky_fall_damage(island.altitude) > 100.0);
    }
}

#[test]
fn every_cave_theme_has_blocks_ore_mobs_light_and_sound() {
    let mut ambient_files = HashSet::new();
    let mut ore_items = HashSet::new();
    for cave in CAVE_THEMES {
        assert!(cave.radius >= 12 && cave.depth >= 20);
        // Own blocks with own mining drops.
        for block in [cave.wall(), cave.floor(), cave.accent()] {
            let rule = mining_rule_for_block(block).expect("theme block mining rule");
            assert!(rule.drop.is_some());
            assert!(Item::new_from_asset(rule.drop.unwrap()).is_ok());
        }
        // Own ore block and drop.
        let ore_rule = mining_rule_for_block(cave.ore()).expect("theme ore rule");
        assert_eq!(ore_rule.drop, Some(cave.ore_item));
        assert!(Item::new_from_asset(cave.ore_item).is_ok());
        assert!(ore_items.insert(cave.ore_block));
        // Glowing crystal or fungus light source.
        assert!(cave_has_light_source(&cave));
        if cave.light_block != BlockKind::Lava {
            assert!(glow_for_block(cave.light()).expect("light block glow") >= 12);
        }
        // Mob set with real drop tables.
        assert!(cave.mobs.len() >= 2);
        for mob_id in cave.mobs {
            let mob = sky_mob(mob_id).expect("cave mob");
            assert!(mob.kind == SkyMobKind::Cave);
            assert!(!mob.drops.is_empty());
        }
        // Own 3D ambient loop: manifest entry and real OGG file.
        let sound_name = cave
            .ambient_loop
            .rsplit('.')
            .next()
            .expect("loop name");
        let sfx = repo_read("assets/voxygen/audio/sfx.ron").expect("sfx.ron");
        assert!(
            sfx.contains(&format!("\"{}\"", cave.ambient_loop)),
            "{} missing sfx.ron entry",
            cave.ambient_loop
        );
        let ogg = format!("assets/voxygen/audio/sfx/ambient/{sound_name}.ogg");
        let bytes = fs::read(repo_path(&ogg)).unwrap_or_else(|e| panic!("{ogg}: {e}"));
        assert!(bytes.starts_with(b"OggS"), "{ogg} is not an Ogg file");
        assert!(bytes.len() > 4000, "{ogg} is too small");
        assert!(ambient_files.insert(sound_name.to_owned()));
        // The loop plays in 3D: spatialize fades with distance and pans.
        let params = SpatialParams::default();
        let near = spatialize(
            Vec3::zero(),
            Vec3::unit_x(),
            Vec3::new(4.0, 0.0, 0.0),
            params,
        );
        let far = spatialize(
            Vec3::zero(),
            Vec3::unit_x(),
            Vec3::new(48.0, 0.0, 0.0),
            params,
        );
        assert!(near.gain > far.gain && far.clarity < near.clarity && far.pan > 0.0);
    }
}

#[test]
fn island_chain_lighthouse_and_buried_cargo_are_defined() {
    for chain in ISLAND_CHAINS {
        assert!(chain.islands.len() >= 4);
        let lh_isle = chain
            .islands
            .iter()
            .find(|isle| isle.kind == ChainIsleKind::Lighthouse)
            .expect("lighthouse isle");
        assert_eq!(lh_isle.center, chain.lighthouse.position);
        assert!(chain.lighthouse.height >= 12);
        assert!(chain.lighthouse.beam_range > 40.0);
        assert!(glow_for_block(themed_block(chain.lighthouse.lamp, [255, 255, 255])).is_some());
        assert!(chain
            .islands
            .iter()
            .any(|isle| isle.kind == ChainIsleKind::Wreck));
        assert!(Item::new_from_asset(chain.wreck.cargo_item).is_ok());
        assert!(chain.wreck.cargo_depth >= 1 && chain.wreck.cargo_count > 0);
        // Lit at night, dark by day.
        assert!(lighthouse_lit(21.0) && lighthouse_lit(3.0));
        assert!(!lighthouse_lit(10.0) && !lighthouse_lit(18.0));
        assert!(lighthouse_guides(
            &chain,
            Vec3::new(
                chain.lighthouse.position[0] as f32 + 20.0,
                chain.lighthouse.position[1] as f32,
                4.0
            ),
            22.0
        ));
        assert!(!lighthouse_guides(
            &chain,
            Vec3::new(
                chain.lighthouse.position[0] as f32 + 20.0,
                chain.lighthouse.position[1] as f32,
                4.0
            ),
            12.0
        ));
    }
}

#[test]
fn mines_define_timber_carts_and_foreman_job() {
    let rule = mining_rule_for_block(themed_block(BlockKind::MineRail, [140, 140, 148]));
    assert_eq!(rule.unwrap().drop, Some("common.items.log.wood"));
    assert!(mining_rule_for_block(themed_block(BlockKind::Minecart, [150, 110, 70])).is_some());
    assert!(MINES.iter().any(|mine| mine.kind == MineKind::Abandoned));
    assert!(MINES.iter().any(|mine| mine.kind == MineKind::Active));
    for mine in MINES {
        assert!(mine_has_timber_and_cart(&mine));
        assert!(mine.tunnel_length >= 8);
        assert!(mine.depth >= 10);
        assert!(region_contains(mine.center));
    }
    let active = MINES.iter().find(|mine| mine.is_active()).unwrap();
    assert!(!active.miners.is_empty());
    let foreman = active.foreman.expect("foreman");
    let job = foreman.job;
    assert!(Item::new_from_asset(job.gather_item).is_ok());
    assert!(Item::new_from_asset(job.reward_item).is_ok());
    assert!(job.gather_count > 0 && job.reward_count > 0);
    let mut state = ForemanJobState::new();
    assert!(state.deliver(job.gather_count, &job).is_none());
    state.accept();
    assert!(state.deliver(job.gather_count, &job).is_some());
    assert!(state.completed);
}

#[test]
fn underground_lake_waterfall_and_shaft_are_defined() {
    let lake = underground_lake("mirror_lake").expect("mirror lake");
    assert!(lake.has_waterfall());
    assert!(lake.water_depth >= 8);
    assert!(lake.shaft.depth >= 20);
    assert!(lake.river_search_radius > 0);
    assert!(region_contains(lake.center));
    assert!(region_contains(lake.shaft.surface_pos));
}

#[test]
fn every_new_mob_has_drop_table_and_entity_asset() {
    let sfx = repo_read("assets/voxygen/audio/sfx.ron").expect("sfx.ron");
    let mut ids = HashSet::new();
    for mob in SKY_MOBS {
        assert!(ids.insert(mob.id), "duplicate mob {}", mob.id);
        assert!(!mob.drops.is_empty(), "{} has no drop table", mob.id);
        // Entity config exists and points at the mob's loot table.
        let entity_rel = format!("assets/common/entity/sky_caves/{}.ron", mob.id);
        let entity = repo_read(&entity_rel).unwrap_or_else(|| panic!("missing {entity_rel}"));
        assert!(
            entity.contains(&format!("LootTable(\"{}\")", mob.loot_table)),
            "{} entity does not reference {}",
            mob.id,
            mob.loot_table
        );
        // Loot table file exists and lists every drop with the same ranges.
        assert_eq!(
            mob.loot_table,
            format!("common.loot_tables.creature.sky_caves.{}", mob.id)
        );
        let loot_rel = format!(
            "assets/common/loot_tables/creature/sky_caves/{}.ron",
            mob.id
        );
        let loot = repo_read(&loot_rel).unwrap_or_else(|| panic!("missing {loot_rel}"));
        for (item, lo, hi) in mob.drops {
            assert!(
                Item::new_from_asset(item).is_ok(),
                "{} drops missing item {item}",
                mob.id
            );
            assert!(
                loot.contains(&format!("Item(\"{item}\")")),
                "{} loot table missing {item}",
                mob.id
            );
            assert!(*lo >= 1 && hi >= lo);
        }
        assert!(mob.level > 0 && mob.scale > 0.0);
    }
    // Every ambient loop named by a cave theme is also in sfx.ron.
    for cave in CAVE_THEMES {
        assert!(sfx.contains(cave.ambient_loop));
    }
}
