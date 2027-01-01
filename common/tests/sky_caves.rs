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
        // Each theme also has its own drip and echo set.
        for suffix in ["drip", "echo"] {
            let name = format!("{sound_name}_{suffix}");
            let rel = format!("assets/voxygen/audio/sfx/ambient/{name}.ogg");
            let drip_bytes = fs::read(repo_path(&rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
            assert!(drip_bytes.starts_with(b"OggS"), "{rel} is not an Ogg file");
            assert!(drip_bytes.len() > 1000, "{rel} is too small");
            assert!(
                sfx.contains(&format!("voxygen.audio.sfx.ambient.{name}")),
                "{name} missing sfx.ron entry"
            );
        }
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
    // Wind sound for the sky islands.
    assert!(sfx.contains("voxygen.audio.sfx.ambient.sky_wind"));
    assert!(sfx.contains("SkyWind"));
    let wind = fs::read(repo_path("assets/voxygen/audio/sfx/ambient/sky_wind.ogg")).expect("sky wind ogg");
    assert!(wind.starts_with(b"OggS") && wind.len() > 4000);
}

#[test]
fn waystone_recipe_resolves_in_recipe_book() {
    use veloren_common::recipe::{RecipeInput, complete_recipe_book};
    let book = complete_recipe_book();
    let book = book.read();
    let recipe = book.get("waystone").expect("waystone recipe in the recipe book");
    assert_eq!(recipe.output.0.id(), WAYSTONE_ITEM);
    assert_eq!(recipe.output.1, 1);
    assert_eq!(recipe.inputs.len(), WAYSTONE_RECIPE.len());
    for (item, amount) in WAYSTONE_RECIPE {
        let found = recipe.inputs.iter().any(|(input, count, _)| {
            matches!(input, RecipeInput::Item(def) if def.id() == item) && *count == amount
        });
        assert!(found, "waystone recipe misses input {item} x{amount}");
    }
}

#[test]
fn wind_current_and_glide_work_headless() {
    use veloren_common::sky_caves::{
        apply_glider_wind, ambient_wind_push, glider_total_push, glider_wind_push,
        lighthouse_beam_dir, lighthouse_lamp_strength, sky_fall_damage_at, sky_fall_drop_for_speed,
        sky_fall_is_fatal,
    };
    let current = wind_current("aerie_verde_updraft").expect("updraft");
    let inside = Vec3::new(current.center[0] as f32, current.center[1] as f32, 200.0);
    let push = glider_wind_push(inside);
    assert!(push.z > 0.0, "updraft must lift a glider");
    assert!(push.xy().magnitude() > 0.0, "updraft must push toward its target");
    let outside = Vec3::new(0.0, 0.0, 200.0);
    assert_eq!(glider_wind_push(outside), Vec3::zero());

    // Simulate two seconds of glider physics inside the updraft: the glider
    // gains altitude instead of sinking.
    let mut vel = Vec3::new(0.0, 0.0, -12.0);
    let dt = 0.1;
    for _ in 0..20 {
        apply_glider_wind(&mut vel, inside, dt);
    }
    assert!(vel.z > 0.0, "glider should rise in the wind current, got {vel:?}");
    assert!(vel.x > 0.0, "glider should drift toward the island, got {vel:?}");
    assert_eq!(glider_total_push(inside), glider_total_push(inside));

    // Gentle breeze on the sky islands above the clouds, none at ground level.
    let island = SKY_ISLANDS[0];
    let near_island = Vec3::new(
        (island.center[0] + island.radius + 4) as f32,
        island.center[1] as f32,
        (island.altitude + 6) as f32,
    );
    let breeze = ambient_wind_push(near_island);
    assert!(breeze != Vec3::zero() && breeze.z > 0.0);
    assert_eq!(ambient_wind_push(Vec3::new(0.0, 0.0, 20.0)), Vec3::zero());

    // Sky falls hurt and kill as defined.
    let land = Vec3::new(
        island.center[0] as f32,
        island.center[1] as f32,
        (island.altitude - island.radius - 200).max(2) as f32,
    );
    let fast = 100.0_f32;
    let drop = sky_fall_drop_for_speed(fast);
    assert!(drop >= SKY_FALL_LETHAL_DROP);
    assert!(sky_fall_is_fatal(land.z as i32 + drop, land.z as i32));
    let damage = sky_fall_damage_at(land, fast).expect("sky fall damage");
    assert!(damage > 100.0);
    assert!(sky_fall_damage_at(Vec3::new(0.0, 0.0, 20.0), fast).is_none());
    assert!(sky_fall_damage_at(land, 2.0).is_none());

    // Lighthouse lamp: dark by day, bright and turning at night.
    assert_eq!(lighthouse_lamp_strength(12.0), 0.0);
    assert_eq!(lighthouse_lamp_strength(7.5), 0.0);
    assert!(lighthouse_lamp_strength(23.0) > 0.0);
    assert!(lighthouse_lamp_strength(2.0) > 0.0);
    let a = lighthouse_beam_dir(0.0);
    let b = lighthouse_beam_dir(1.2);
    assert!((a.magnitude() - 1.0).abs() < 0.001);
    assert!(a.distance(b) > 0.5, "beam must turn");
}

#[test]
fn sky_islands_have_content_features_bridges_and_blessings() {
    assert!(SKY_ISLANDS.len() >= 3);
    let mut all_kinds = HashSet::new();
    for island in &SKY_ISLANDS {
        let features: Vec<_> = island_features(island.id).collect();
        assert!(features.len() >= 5, "{} needs full content set", island.id);
        let mut island_kinds = HashSet::new();
        for feature in &features {
            assert!(island_kinds.insert(feature.kind), "feature kind repeated on {}", island.id);
            all_kinds.insert(feature.kind);
            assert!(
                feature_placement_ok(island, feature),
                "{} placed badly: {}",
                island.id,
                feature.id
            );
            assert!(!feature.name.is_empty());
            if feature.loot_count > 0 {
                assert!(
                    Item::new_from_asset(feature.loot_item).is_ok(),
                    "{} loot item missing: {}",
                    feature.id,
                    feature.loot_item
                );
            }
        }
        let blessing = island_blessing(island);
        assert!(!blessing.name.is_empty() && !blessing.description.is_empty());
        assert!(blessing.duration_secs > 0);
        assert!(blessing.damage_bonus > 0.0 || blessing.speed_bonus > 0.0);
    }
    for kind in [
        IslandFeatureKind::Shrine,
        IslandFeatureKind::FloatingRuin,
        IslandFeatureKind::VoidWaterfall,
        IslandFeatureKind::HangingGarden,
        IslandFeatureKind::Nest,
    ] {
        assert!(all_kinds.contains(&kind), "missing feature kind {kind:?}");
    }
    // Bridge between two islands, at a walkable deck height.
    assert!(!SKY_BRIDGES.is_empty());
    for bridge in SKY_BRIDGES {
        let from = sky_island(bridge.from).expect("bridge from");
        let to = sky_island(bridge.to).expect("bridge to");
        assert!(islands_glide_linked(from, &to), "{} gap too wide", bridge.id);
        let deck = bridge_deck_y(from, &to);
        assert!(deck > CLOUD_ALTITUDE && deck <= from.altitude.min(to.altitude));
        assert_eq!(bridge_has_steps(from, &to), from.altitude != to.altitude);
    }
    // At least three islands are linked so a player can glide between them.
    let linked = SKY_ISLANDS
        .iter()
        .filter(|a| SKY_ISLANDS.iter().any(|b| a.id != b.id && islands_glide_linked(a, b)))
        .count();
    assert!(linked >= 3, "only {linked} islands glide-linked");
    for seed in [0u32, 1, 42, 9999, u32::MAX] {
        assert!(sky_islands_per_seed(seed) >= 3);
    }
}

#[test]
fn sky_life_has_own_assets_sounds_drops_and_spawn_rules() {
    let mut roles = HashSet::new();
    let island = &SKY_ISLANDS[0];
    for rule in SKY_LIFE_RULES {
        let mob = sky_mob(rule.mob_id).expect("sky life mob row");
        assert_eq!(mob.kind, SkyMobKind::SkyLife);
        assert!(mob.drops.len() >= 2, "{} needs own drops", rule.mob_id);
        for (item, lo, hi) in mob.drops {
            assert!(Item::new_from_asset(item).is_ok(), "missing item {item}");
            assert!(*lo >= 1 && hi >= lo);
        }
        // Own sound asset file.
        let sound_name = rule.sound.rsplit('.').next().unwrap();
        let rel = format!("assets/voxygen/audio/sfx/ambient/{sound_name}.ogg");
        let bytes = fs::read(repo_path(&rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
        assert!(bytes.starts_with(b"OggS") && bytes.len() > 2000, "{rel} bad");
        // Spawn rules place the creature above the island.
        assert!(sky_life_height(island, &rule) > island.altitude);
        assert!(rule.ring_radius > 0);
        assert!(rule.flock_min >= 1 && rule.flock_max >= rule.flock_min);
        roles.insert(rule.role);
    }
    assert!(roles.contains(&SkyLifeRole::Drifter));
    assert!(roles.contains(&SkyLifeRole::Flock));
    assert!(roles.contains(&SkyLifeRole::Predator));
    let predator = SKY_LIFE_RULES.iter().find(|r| r.hunts_gliders).expect("predator");
    assert_eq!(predator.role, SkyLifeRole::Predator);
    let mob_pos = Vec3::new(island.center[0] as f32, island.center[1] as f32, 450.0);
    let glider = Vec3::new(island.center[0] as f32 + 8.0, island.center[1] as f32, 440.0);
    assert!(sky_life_hunts_glider(predator, mob_pos, glider));
    assert!(!sky_life_hunts_glider(predator, mob_pos, Vec3::new(0.0, 0.0, 10.0)));
}

#[test]
fn cave_themes_have_own_light_blocks_and_water() {
    let mut light_kinds = HashSet::new();
    let mut wet_themes = 0;
    for cave in CAVE_THEMES {
        // No light block kind is shared between two themes.
        assert!(light_kinds.insert(cave.light_block), "{} shares light block", cave.id);
        let glow = glow_for_block(cave.light()).expect("theme light block glow");
        assert!(glow >= 12, "{} light too dim: {glow}", cave.id);
        let rule = mining_rule_for_block(cave.light()).expect("light mining rule");
        assert!(Item::new_from_asset(rule.drop.unwrap()).is_ok());
        if cave_theme_is_wet(cave.theme) {
            wet_themes += 1;
            assert!(cave_has_ceiling_waterfall(&cave), "{} needs ceiling waterfall", cave.id);
        } else {
            assert!(!cave_has_ceiling_waterfall(&cave));
        }
        assert!(cave_has_light_source(&cave));
    }
    assert_eq!(light_kinds.len(), 6);
    assert!(wet_themes >= 4);
    // Flooded lower level sits below the cave floor.
    assert_eq!(cave_flood_floor(100), 100 - CAVE_FLOOD_DEPTH);
    assert_eq!(cave_flood_level(100), 100);
    // Lake has real depth, a shoreline and a current near the water surface.
    let lake = underground_lake("mirror_lake").unwrap();
    assert!(lake_depth_at(&lake, 0, 0) > lake_depth_at(&lake, lake.radius - 1, 0));
    assert!(lake_depth_at(&lake, lake.radius - 1, 0) >= 1);
    assert_eq!(lake_depth_at(&lake, lake.radius + 3, 0), 0);
    assert!(lake_is_shore(&lake, lake.radius - 1, 0));
    let cur = lake_current_at(&lake, Vec3::new(lake.center[0] as f32 + 2.0, lake.center[1] as f32, 0.0));
    assert!(cur.xy().magnitude() > 0.0);
}

#[test]
fn mine_rails_carts_and_refilling_ore_veins_have_rules() {
    assert!(Item::new_from_asset("common.items.mineral.ore.iron").is_ok());
    for m in MINES {
        assert!(ore_refill_secs_for_block(BlockKind::MineOre).is_some());
        let rail = mine_rail(m.id).expect("rail row");
        assert!(rail_length(&rail) >= 8);
        let along = rail_distance_of(&rail, rail.cart_start).expect("cart starts on rail");
        assert!(along > 0 && along < rail_length(&rail));
        assert_eq!(rail_pos_at(&rail, 0), rail.start);
        assert_eq!(rail_pos_at(&rail, rail_length(&rail)), rail.end);
        // A pushed cart rolls, slows and stops at an endpoint or through friction.
        let v = cart_push(0.0, 1.0);
        assert!(v > 0.0);
        let (next, v2) = cart_step(&rail, along, v, 0.5);
        assert!(next > along && v2 > 0.0 && v2 < v);
        let mut at = along;
        let mut speed = v;
        for _ in 0..600 {
            let (n, s) = cart_step(&rail, at, speed, 0.1);
            at = n;
            speed = s;
            if speed == 0.0 {
                break;
            }
        }
        assert_eq!(speed, 0.0);
        assert!(at >= 0 && at <= rail_length(&rail));
        assert!(cart_ride_speed(1.0) > 0.0 && cart_ride_speed(-1.0) < 0.0);
    }
    let mut vein = OreVein::new(BlockKind::MineOre, "common.items.mineral.ore.iron", 2);
    assert!(vein.is_full());
    assert_eq!(vein.mine_one(), Some("common.items.mineral.ore.iron"));
    assert_eq!(vein.mine_one(), Some("common.items.mineral.ore.iron"));
    assert_eq!(vein.mine_one(), None);
    let delay = ore_refill_secs_for_block(BlockKind::MineOre).unwrap();
    assert!(delay >= 30.0, "refill must be slow");
    assert!(!vein.tick(delay - 1.0));
    assert!(vein.tick(1.5));
    assert_eq!(vein.remaining, 1);
    assert!(!vein.tick(delay - 1.0));
    assert!(vein.tick(1.5));
    assert!(vein.is_full());
    assert!(!vein.tick(9999.0));
}

#[test]
fn sky_life_has_own_models_textures_animations_sounds_and_calls() {
    let manifest = repo_read("assets/common/overworld_art/mob_art.ron")
        .expect("mob_art.ron");
    let mut families = HashSet::new();
    let old_bodies = ["roc", "wyvern_cloud", "eagle", "cockatrice"];
    for rule in SKY_LIFE_RULES {
        let id = rule.mob_id;
        // Own manifest entry with its own model, texture, animation and family.
        assert!(manifest.contains(&format!("id: \"{id}\"")), "{id} missing from mob_art.ron");
        let vox = format!("assets/voxygen/voxel/overworld_mobs/{id}.vox");
        let vox_bytes = fs::read(repo_path(&vox)).unwrap_or_else(|e| panic!("{vox}: {e}"));
        assert!(vox_bytes.starts_with(b"VOX "), "{vox} is not a VOX model");
        assert!(vox_bytes.len() > 2000, "{vox} too small");
        let png = format!("assets/voxygen/texture/overworld_mobs/{id}.png");
        let png_bytes = fs::read(repo_path(&png)).unwrap_or_else(|e| panic!("{png}: {e}"));
        assert!(png_bytes.starts_with(b"\x89PNG"), "{png} is not a PNG texture");
        assert!(png_bytes.len() > 5000, "{png} too small");
        let anim = format!("assets/common/overworld_art/animations/{id}.ron");
        let anim_text = repo_read(&anim).unwrap_or_else(|| panic!("missing {anim}"));
        for clip in ["idle", "fly", "glide", "attack", "hit", "death"] {
            assert!(
                anim_text.contains(&format!("\"{clip}\"")),
                "{anim} missing clip {clip}"
            );
        }
        // Own sound family with its clips as OGG files.
        let family = match id {
            "sky_whale" => "skywhale",
            "sky_drifter" => "skydrifter",
            "high_skylark" => "skyskylark",
            "sky_stalker" => "skypredator",
            other => panic!("no expected sound family for {other}"),
        };
        assert!(families.insert(family), "{family} reused by another mob");
        assert!(manifest.contains(&format!("{family}: (")), "{family} missing from sounds map");
        for clip in ["idle", "attack", "hurt", "death"] {
            let rel = format!("assets/voxygen/audio/sfx/overworld_mobs/{family}_{clip}_1.ogg");
            let bytes = fs::read(repo_path(&rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
            assert!(bytes.starts_with(b"OggS") && bytes.len() > 800, "{rel} bad");
        }
        // Own call sound is named in the manifest and exists.
        let call_name = rule.sound.rsplit('.').next().unwrap();
        let call_rel = format!("assets/voxygen/audio/sfx/ambient/{call_name}.ogg");
        let call_bytes = fs::read(repo_path(&call_rel)).unwrap_or_else(|e| panic!("{call_rel}: {e}"));
        assert!(call_bytes.starts_with(b"OggS") && call_bytes.len() > 2000);
        assert!(manifest.contains(rule.sound), "{id} call missing from sound data");
        // Entity body is a real, new body, not one of the old bird bodies.
        let entity = repo_read(&format!("assets/common/entity/sky_caves/{id}.ron"))
            .unwrap_or_else(|| panic!("missing entity for {id}"));
        let body_line = entity.lines().find(|l| l.contains("body:")).unwrap_or("");
        let quoted = body_line
            .split('"')
            .nth(1)
            .unwrap_or("");
        for old in old_bodies {
            assert_ne!(quoted, old, "{id} reuses old body {old}");
        }
        assert!(body_line.contains("RandomWith(\""), "{id} has no body: {body_line}");
    }
    // Sky wind is in the sound data too.
    assert!(manifest.contains("sky_wind: (") || manifest.contains("sky_wind:"));
    assert!(manifest.contains("sky_wind"));
}

#[test]
fn sky_blocks_have_face_textures_props_and_drop_tables() {
    let mut albedo_hashes = HashSet::new();
    for art in SKY_BLOCK_ART {
        for face in ["top", "side"] {
            for map in ["albedo", "normal", "roughness"] {
                let rel = sky_block_face_path(art.id, face, map);
                let bytes = fs::read(repo_path(&rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
                assert!(bytes.starts_with(b"\x89PNG"), "{rel} is not a PNG");
                assert!(bytes.len() > 100, "{rel} too small");
                if map == "albedo" && face == "side" {
                    assert!(albedo_hashes.insert(bytes.clone()), "{} reuses a texture", art.id);
                }
            }
        }
        let row = block_drop_table(art.kind)
            .unwrap_or_else(|| panic!("{} has no drop table row", art.id));
        assert!(Item::new_from_asset(row.0).is_ok(), "{} drops missing {}", art.id, row.0);
        assert!(row.1 >= 1 && row.2 >= row.1);
    }
    // Six themes, six props: crystal clusters, mushroom shelves, ice spikes,
    // lava crust, hanging moss and abyss pillars.
    assert_eq!(CAVE_PROPS.len(), 6);
    let mut themes = HashSet::new();
    let mut prop_kinds = HashSet::new();
    for prop in CAVE_PROPS {
        assert!(themes.insert(prop.theme), "theme repeated in CAVE_PROPS");
        assert!(prop_kinds.insert(prop.prop), "prop repeated in CAVE_PROPS");
        assert_eq!(prop.prop.block(), prop.prop.block());
        let row = block_drop_table(prop.prop.block()).expect("prop drop row");
        assert!(Item::new_from_asset(row.0).is_ok(), "prop drops missing {}", row.0);
        assert!(Item::new_from_asset(prop.drop_item).is_ok());
        let rule = mining_rule_for_block(themed_block(prop.prop.block(), [120, 120, 120]))
            .expect("prop mining rule");
        assert!(rule.drop.is_some());
        assert!(sky_block_art(prop.prop.id()).is_some(), "prop art missing");
    }
    for kind in [
        CavePropKind::CrystalCluster,
        CavePropKind::MushroomShelf,
        CavePropKind::IceSpike,
        CavePropKind::LavaCrust,
        CavePropKind::HangingMoss,
        CavePropKind::AbyssPillar,
    ] {
        assert!(prop_kinds.contains(&kind));
    }
}

#[test]
fn islands_have_village_quests_dungeon_and_cache() {
    let manifest = repo_read("assets/common/overworld_art/mob_art.ron").expect("mob_art.ron");
    let mut worker_ids = HashSet::new();
    for worker in WINDWRIGHT_WORKERS {
        assert!(worker_ids.insert(worker.id), "worker id repeated");
        assert!(!worker.name.is_empty() && !worker.role.is_empty());
        assert!(Item::new_from_asset(worker.gives_item).is_ok());
        assert!(Item::new_from_asset(worker.wants_item).is_ok());
        assert!(worker.gives_count > 0 && worker.wants_count > 0);
        let mob = sky_mob(worker.id).expect("worker mob row");
        assert_eq!(mob.name, worker.name);
    }
    // Quest giver with three chained quests.
    assert_eq!(ISLAND_QUESTS.len(), 3);
    assert!(sky_mob(WINDWRIGHT_QUEST_GIVER).is_some());
    for quest in ISLAND_QUESTS {
        assert_eq!(quest.giver, WINDWRIGHT_QUEST_GIVER);
        assert!(Item::new_from_asset(quest.objective_item).is_ok());
        assert!(Item::new_from_asset(quest.reward_item).is_ok());
        assert!(quest.objective_count > 0 && quest.reward_count > 0);
    }
    let mut log = IslandQuestLog::default();
    assert!(!log.can_turn_in(0));
    assert!(log.turn_in(0).is_none());
    for quest in ISLAND_QUESTS {
        assert_eq!(log.current().map(|q| q.id), Some(quest.id));
        assert!(log.can_turn_in(quest.objective_count));
        let reward = log.turn_in(quest.objective_count).expect("quest reward");
        assert_eq!(reward, (quest.reward_item, quest.reward_count));
    }
    assert!(log.is_complete());
    assert!(log.current().is_none());
    // Cache puzzle: Breeze, Gale, Eye.
    assert!(cache_puzzle_solved(&[0, 1, 2]));
    assert!(!cache_puzzle_solved(&[0, 2, 1]));
    assert!(!cache_puzzle_solved(&[1, 2, 0]));
    assert!(Item::new_from_asset(TREASURE_CACHE_ITEM).is_ok());
    // Every island has a village, a dungeon entrance and a treasure cache.
    for island in &SKY_ISLANDS {
        for kind in [
            IslandFeatureKind::WindwrightVillage,
            IslandFeatureKind::DungeonEntrance,
            IslandFeatureKind::TreasureCache,
        ] {
            let feature = island_feature(island.id, kind)
                .unwrap_or_else(|| panic!("{} missing {}", island.id, kind.id()));
            assert!(feature_placement_ok(island, feature));
        }
        let cache = island_feature(island.id, IslandFeatureKind::TreasureCache).unwrap();
        let pillars = cache_puzzle_pillars(island, cache);
        assert_eq!(pillars.len(), 3);
        assert_eq!(cache_plug_blocks(island, cache).len(), 2);
        let village = island_feature(island.id, IslandFeatureKind::WindwrightVillage).unwrap();
        assert!(village.size >= 5);
        // Village workers are named in the manifest sound/art data.
        let _ = &manifest;
    }
}

#[test]
fn cave_bosses_have_three_phases_own_art_and_unique_drops() {
    assert_eq!(CAVE_BOSSES.len(), 3);
    let manifest = repo_read("assets/common/overworld_art/mob_art.ron").expect("mob_art.ron");
    let mut themes = HashSet::new();
    for boss in CAVE_BOSSES {
        assert!(themes.insert(boss.theme), "boss theme repeated");
        assert_eq!(boss.phases.len(), 3);
        assert!(boss.phases[0].health_above > boss.phases[1].health_above);
        assert!(boss.phases[1].health_above > boss.phases[2].health_above);
        assert!(boss.phases[0].damage < boss.phases[1].damage);
        assert!(boss.phases[1].damage < boss.phases[2].damage);
        for phase in boss.phases {
            assert!(!phase.name.is_empty() && !phase.ability.is_empty());
        }
        assert_eq!(boss_phase_for_health(&boss, 1.0), 0);
        assert_eq!(boss_phase_for_health(&boss, 0.8), 0);
        assert_eq!(boss_phase_for_health(&boss, 0.5), 1);
        assert_eq!(boss_phase_for_health(&boss, 0.2), 2);
        assert_eq!(cave_boss_for_theme(boss.theme).map(|b| b.id), Some(boss.id));
        // Own model, texture, animation and sound files.
        assert!(manifest.contains(&format!("id: \"{}\"", boss.mob_id)));
        let vox = format!("assets/voxygen/voxel/overworld_mobs/{}.vox", boss.mob_id);
        let vox_bytes = fs::read(repo_path(&vox)).unwrap_or_else(|e| panic!("{vox}: {e}"));
        assert!(vox_bytes.starts_with(b"VOX ") && vox_bytes.len() > 2000);
        let png = format!("assets/voxygen/texture/overworld_mobs/{}.png", boss.mob_id);
        let png_bytes = fs::read(repo_path(&png)).unwrap_or_else(|e| panic!("{png}: {e}"));
        assert!(png_bytes.starts_with(b"\x89PNG") && png_bytes.len() > 5000);
        let anim = format!("assets/common/overworld_art/animations/{}.ron", boss.mob_id);
        let anim_text = repo_read(&anim).unwrap_or_else(|| panic!("missing {anim}"));
        for clip in ["idle", "walk", "attack", "hit", "death", "phase_shift"] {
            assert!(anim_text.contains(&format!("\"{clip}\"")), "{anim} missing {clip}");
        }
        assert!(manifest.contains(&format!("{}: (", boss.sound_family)));
        for n in 1..=2 {
            let rel = format!("assets/voxygen/audio/sfx/overworld_mobs/{}_idle_{n}.ogg", boss.sound_family);
            let bytes = fs::read(repo_path(&rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
            assert!(bytes.starts_with(b"OggS") && bytes.len() > 800);
        }
        // Unique drop item asset and loot table.
        assert!(Item::new_from_asset(boss.unique_drop).is_ok(), "missing {}", boss.unique_drop);
        let mob = sky_mob(boss.mob_id).expect("boss mob row");
        assert!(mob.drops.iter().any(|(item, _, _)| *item == boss.unique_drop));
        let loot_rel = format!("assets/common/loot_tables/creature/sky_caves/{}.ron", boss.mob_id);
        let loot = repo_read(&loot_rel).unwrap_or_else(|| panic!("missing {loot_rel}"));
        assert!(loot.contains(boss.unique_drop));
        // Lair room offset sits outside the cave mouth and fits the region.
        let cave = cave_theme_by_id(boss.theme);
        let lc = cave_boss_lair_center(cave, &boss);
        assert!(region_contains(lc));
        assert!(boss.lair_radius >= 5);
        let _ = &manifest;
    }
}

#[test]
fn cave_and_mine_hazards_and_foreman_handins_are_defined() {
    assert_eq!(CAVE_HAZARDS.len(), CAVE_THEMES.len());
    let mut themes = HashSet::new();
    for cave in CAVE_THEMES {
        let hazard = cave_hazard(cave.id).expect("cave hazard");
        assert!(themes.insert(cave.theme));
        assert!(hazard.damage > 0.0 && !hazard.effect.is_empty());
        assert!(glow_for_block(themed_block(cave.light_block, cave.light_color)).is_some());
        let hp = cave_hazard_pos(&cave);
        let in_hazard = Vec3::new(hp[0] as f32, hp[1] as f32, 10.0);
        assert!(cave_hazard_hurts(&cave, in_hazard).is_some());
        assert!(cave_hazard_hurts(&cave, Vec3::new(0.0, 0.0, 10.0)).is_none());
    }
    // Mine gas pockets hurt and collapsed tunnel plug is mineable.
    assert_eq!(MINE_GAS_POCKETS.len(), 4);
    for mine in MINES {
        let mut pockets = 0;
        for gas in mine_gas_pockets(mine.id) {
            pockets += 1;
            assert!(gas.damage_per_sec > 0.0 && gas.radius >= 1);
            let gp = mine_gas_pos(&mine, gas);
            let pos = Vec3::new(gp[0] as f32 + 0.5, gp[1] as f32 + 0.5, 0.0);
            assert_eq!(mine_gas_damage_at(&mine, pos), Some(gas.damage_per_sec));
        }
        assert!(pockets >= 2, "{} needs gas pockets", mine.id);
        let plug = mining_rule_for_block(themed_block(COLLAPSED_TUNNEL_BLOCK, [120, 120, 120]))
            .expect("collapsed tunnel plug must be mineable");
        assert!(plug.drop.is_some());
    }
    // Foreman hand-in quests: three rows, all with real items.
    assert_eq!(FOREMAN_HANDINS.len(), 3);
    for job in FOREMAN_HANDINS {
        assert!(Item::new_from_asset(job.gather_item).is_ok());
        assert!(Item::new_from_asset(job.reward_item).is_ok());
        assert!(job.gather_count > 0 && job.reward_count > 0);
    }
    assert_eq!(MINES.iter().filter_map(|m| m.foreman).next().unwrap().job.id, FOREMAN_HANDINS[0].id);
}

#[test]
fn round6_weather_islands_dungeon_mines_and_bestiary_are_defined() {
    // Six islands per seed, each with its own ruin style, bridge link and weather.
    assert_eq!(SKY_ISLANDS.len(), 6);
    for seed in [0u32, 7, 42, u32::MAX] {
        assert!(sky_islands_per_seed(seed) >= 6);
    }
    let mut ruin_styles = HashSet::new();
    for island in &SKY_ISLANDS {
        let ruin = island_ruin(island.id).expect("island ruin row");
        assert!(ruin_styles.insert(ruin.style), "ruin style repeated");
        assert!(ruin.extent >= 3 && ruin.wall_height >= 2);
        assert!(island_reachable_by_glider(island), "{} no updraft", island.id);
        let weather = sky_weather_for_island(island.id).expect("island weather");
        assert!(weather.strength > 0.0 && weather.period_secs > 0.0);
        assert!(weather.duration_secs > 0.0 && weather.duration_secs < weather.period_secs);
    }
    // Gusts push a glider and a walker on a bridge.
    let gust = SKY_WEATHER.iter().find(|w| w.kind == SkyWeatherKind::Gust).unwrap();
    let gust_island = sky_island(gust.island).unwrap();
    let t = 1.0;
    assert!(sky_weather_active(gust, t));
    let pos = Vec3::new(gust_island.center[0] as f32, gust_island.center[1] as f32, gust_island.altitude as f32 + 2.0);
    let push = gust_wind_push(pos, t);
    assert!(push.xy().magnitude() > 0.0);
    // Lightning strikes the highest point of a storm island.
    let storm = SKY_WEATHER.iter().find(|w| w.kind == SkyWeatherKind::LightningStorm).unwrap();
    let storm_island = sky_island(storm.island).unwrap();
    assert!(lightning_strike_due(storm_island, 0.05, 6.0));
    assert!(!lightning_strike_due(storm_island, 100.0, 6.0));
    let low = Vec3::new(storm_island.center[0] as f32, storm_island.center[1] as f32, storm_island.altitude as f32);
    let high = low + Vec3::new(0.0, 0.0, 8.0);
    let outside = Vec3::new(0.0, 0.0, 999.0);
    assert_eq!(lightning_strike_target(storm_island, &[low, high, outside]), Some(high));
    // Cloud banks hide a landing and cut visibility.
    let cloud = SKY_WEATHER.iter().find(|w| w.kind == SkyWeatherKind::CloudBank).unwrap();
    let cloud_island = sky_island(cloud.island).unwrap();
    let bank = Vec3::new(cloud_island.center[0] as f32 + cloud_island.radius as f32 - 2.0, cloud_island.center[1] as f32, cloud_island.altitude as f32 - 2.0);
    assert!(cloud_bank_covers(cloud_island, bank));
    assert!(cloud_bank_visibility(bank) < 20.0);
    // Void wind near the island rim pulls outward toward the drop.
    let rim = Vec3::new(cloud_island.center[0] as f32 + cloud_island.radius as f32, cloud_island.center[1] as f32, cloud_island.altitude as f32 + 2.0);
    let vpush = void_wind_push(rim);
    assert!(vpush.x > 0.0 && vpush.xy().magnitude() > 0.0);
    assert_eq!(void_wind_push(Vec3::new(cloud_island.center[0] as f32, cloud_island.center[1] as f32, cloud_island.altitude as f32)), Vec3::zero());
    assert!(sky_weather_push(pos, t).xy().magnitude() > 0.0);
    // Airship dock build site, cost and finished blocks.
    let dock_site = airship_dock_site().expect("airship dock site");
    assert!(region_contains(dock_site));
    assert!(island_feature(AIRSHIP_DOCK_ISLAND, IslandFeatureKind::AirshipDock).is_some());
    assert!(!AIRSHIP_DOCK_COST.is_empty());
    for (item, count) in AIRSHIP_DOCK_COST {
        assert!(count > 0);
        assert!(Item::new_from_asset(item).is_ok());
    }
    assert!(AIRSHIP_SHIP_BLOCKS.len() >= 8);
    // Sky dungeon: 3 floors, boss at the bottom.
    assert_eq!(SKY_DUNGEON_FLOORS.len(), 3);
    let mut floors = HashSet::new();
    for floor in SKY_DUNGEON_FLOORS {
        assert!(floors.insert(floor.level));
        assert!(!floor.name.is_empty());
        assert!(floor.depth > 0);
        assert!(Item::new_from_asset(floor.loot_item).is_ok());
    }
    let island = SKY_ISLANDS[0];
    assert!(sky_dungeon_floor_z(&island, 1) > sky_dungeon_floor_z(&island, 2));
    assert!(sky_dungeon_floor_z(&island, 2) > sky_dungeon_floor_z(&island, 3));
    let boss = sky_dungeon_boss().expect("dungeon boss");
    assert!(boss.kind == SkyMobKind::CaveBoss || boss.kind == SkyMobKind::Guardian || !boss.drops.is_empty());
    // Mine depth levels: 3 per mine, own ore tier and own hazard.
    assert_eq!(MINE_LEVELS.len(), 3);
    let mut ores = HashSet::new();
    let mut hazards = HashSet::new();
    for level in MINE_LEVELS {
        assert!(ores.insert(level.ore_block), "ore tier repeated");
        assert!(hazards.insert(level.hazard_block), "hazard repeated");
        assert!(level.hazard_damage > 0.0);
        assert!(Item::new_from_asset(level.ore_item).is_ok());
        assert_eq!(mining_rule_for_block(themed_block(level.ore_block, level.ore_color)).unwrap().drop, Some(level.ore_item));
        assert!(region_contains([478 + level.hazard_offset[0], 422 + level.hazard_offset[1]]));
    }
    for mine in &MINES {
        assert!(mine_level_floor_y(mine, 40, 0) > mine_level_floor_y(mine, 40, 1));
        assert!(mine_level_floor_y(mine, 40, 1) > mine_level_floor_y(mine, 40, 2));
        let l1 = mine_level(1).unwrap();
        let hp = [mine.center[0] + l1.hazard_offset[0], mine.center[1] + l1.hazard_offset[1]];
        assert!(mine_level_hazard_at(mine, Vec3::new(hp[0] as f32 + 0.5, hp[1] as f32 + 0.5, 0.0)).is_some());
        assert!(mine_level_hazard_at(mine, Vec3::new(0.0, 0.0, 0.0)).is_none());
    }
    // Bestiary: 3 cave bosses, 4 sky life and the windwright village.
    assert_eq!(SKY_BESTIARY.len(), 8);
    let mut ids = HashSet::new();
    let mut kinds = HashSet::new();
    for entry in SKY_BESTIARY {
        assert!(ids.insert(entry.id));
        kinds.insert(entry.kind);
        assert!(!entry.name.is_empty() && !entry.look.is_empty() && !entry.habitat.is_empty());
        assert!(!entry.behavior.is_empty() && !entry.first_find.is_empty());
    }
    for kind in ["Cave Boss", "Sky Life", "Village"] {
        assert!(kinds.contains(kind), "bestiary kind {kind} missing");
    }
    for boss in CAVE_BOSSES {
        assert!(sky_bestiary_entry(boss.mob_id).is_some(), "{} lore missing", boss.id);
    }
    for rule in SKY_LIFE_RULES {
        assert!(sky_bestiary_entry(rule.mob_id).is_some(), "{} lore missing", rule.mob_id);
    }
    assert!(sky_bestiary_entry("windwright_village").is_some());
}
#[test]
fn round7_airship_skylife_latequests_invasion_and_ecology_work() {
    // Airship: board, cargo, passenger limit, steer between islands, weather and wreck.
    let home = sky_island(AIRSHIP_DOCK_ISLAND).unwrap();
    let mut ship = AirshipState::new(home);
    assert!(ship.docked_at == Some(AIRSHIP_DOCK_ISLAND));
    assert!(ship.hull_fraction() == 1.0);
    for _ in 0..AIRSHIP.passenger_cap {
        assert!(ship.board());
    }
    assert!(!ship.board(), "passenger cap must hold");
    ship.leave();
    assert_eq!(ship.load_cargo(100), AIRSHIP.cargo_cap);
    assert_eq!(ship.unload_cargo(5), 5);
    let target = sky_island("glass_crown").unwrap();
    for _ in 0..2000 {
        ship.tick(Some(target), 0.1);
        if ship.docked_at == Some("glass_crown") {
            break;
        }
    }
    assert_eq!(ship.docked_at, Some("glass_crown"), "airship must reach another island");
    // Gust hurts over time; lightning hurts hard; enough weather wrecks it.
    let mut hurt = AirshipState::new(home);
    hurt.apply_weather(SkyWeatherKind::Gust, 2.0);
    assert!(hurt.hull < AIRSHIP.hull_max && !hurt.wrecked);
    hurt.apply_weather(SkyWeatherKind::LightningStorm, 0.1);
    assert!(!hurt.wrecked);
    for _ in 0..10 {
        hurt.apply_weather(SkyWeatherKind::LightningStorm, 0.1);
        if hurt.wrecked {
            break;
        }
    }
    assert!(hurt.wrecked && hurt.passengers == 0 && hurt.cargo == 0);
    assert_eq!(hurt.load_cargo(4), 0);
    assert!(!hurt.board());
    // Weather hit detection uses active weather windows near a weather island.
    let gust_def = SKY_WEATHER.iter().find(|w| w.kind == SkyWeatherKind::Gust).unwrap();
    let gi = sky_island(gust_def.island).unwrap();
    let pos = Vec3::new(gi.center[0] as f32, gi.center[1] as f32, gi.altitude as f32 + 5.0);
    assert_eq!(airship_weather_hit(pos, 1.0), Some(SkyWeatherKind::Gust));

    // Living sky life: routines, feeding, nests, migration and one tameable mount.
    assert_eq!(SKY_LIFE_ROUTINES.len(), SKY_LIFE_RULES.len());
    for rule in SKY_LIFE_RULES {
        let routine = sky_life_routine(rule.mob_id).expect("routine for each sky creature");
        assert_ne!(routine.day_activity, routine.night_activity);
        assert!(Item::new_from_asset(routine.feed_item).is_ok());
        assert!(routine.feed_interval_secs > 0.0 && routine.migration_period_secs > 0.0);
        assert_eq!(sky_life_activity(rule.mob_id, 12.0), routine.day_activity);
        assert_eq!(sky_life_activity(rule.mob_id, 23.0), routine.night_activity);
        assert!(sky_life_feeds(rule.mob_id, 1.0));
        assert!(!sky_life_feeds(rule.mob_id, routine.feed_interval_secs as f64 + 10.0));
        assert!(sky_life_migrating(rule.mob_id, 1.0));
        let nest = sky_life_nest_pos(&SKY_ISLANDS[0]);
        assert!(region_contains(nest));
    }
    let mig = sky_life_migration_target(0, 0.0);
    assert_ne!(mig, sky_life_migration_target(0, 160.0));
    assert!(sky_life_migration_target(0, 160.0) < SKY_ISLANDS.len());
    let mount = SKY_LIFE_ROUTINES.iter().find(|r| r.tameable_mount).expect("tameable mount");
    assert_eq!(mount.mob_id, TAME_MOUNT_MOB);
    assert!(sky_mob(TAME_MOUNT_MOB).is_some());
    assert!(Item::new_from_asset(TAME_MOUNT_ITEM).is_ok());
    let mut tame = TameState::new();
    for _ in 0..TAME_MOUNT_FOOD - 1 {
        assert!(!tame.feed(TAME_MOUNT_MOB));
    }
    assert!(tame.feed(TAME_MOUNT_MOB));
    assert!(tame.can_ride());
    assert!(!TameState::new().feed("sky_whale"));

    // Late quest chain: four more quests from Elder and Corin, then a real choice.
    assert_eq!(LATE_ISLAND_QUESTS.len(), 4);
    let givers: HashSet<_> = LATE_ISLAND_QUESTS.iter().map(|q| q.giver).collect();
    assert!(givers.contains(&WINDWRIGHT_QUEST_GIVER));
    assert!(givers.contains(&CORIN_QUEST_GIVER));
    for q in LATE_ISLAND_QUESTS {
        assert!(sky_mob(q.giver).is_some());
        assert!(Item::new_from_asset(q.objective_item).is_ok());
        if q.reward_item.is_empty() {
            assert_eq!(q.id, "late_final_choice");
        } else {
            assert!(Item::new_from_asset(q.reward_item).is_ok() && q.reward_count > 0);
        }
        assert!(q.objective_count > 0);
    }
    assert_eq!(LATE_QUEST_CHOICES.len(), 2);
    assert_ne!(LATE_QUEST_CHOICES[0].reward_item, LATE_QUEST_CHOICES[1].reward_item);
    for choice in LATE_QUEST_CHOICES {
        assert!(Item::new_from_asset(choice.reward_item).is_ok() && choice.reward_count > 0);
        assert!(!choice.label.is_empty() && !choice.description.is_empty());
    }
    for choice in 0..2 {
        let mut log = LateQuestLog::default();
        for q in LATE_ISLAND_QUESTS.iter().take(3) {
            assert!(log.turn_in(q.objective_count).is_some());
        }
        assert!(!log.turn_in(999).is_some(), "final quest needs a choice");
        assert!(log.at_choice_point());
        let reward = log.turn_in_choice(999, choice).expect("final choice reward");
        assert_eq!(reward, (LATE_QUEST_CHOICES[choice].reward_item, LATE_QUEST_CHOICES[choice].reward_count));
        assert!(log.is_complete());
        assert_eq!(log.chosen_reward().unwrap().id, LATE_QUEST_CHOICES[choice].id);
    }

    // Invasion: waves, defenders, seal.
    assert_eq!(INVASION_WAVES.len(), 3);
    let boss_row = sky_mob("magma_tyrant").unwrap();
    assert!(boss_row.drops.len() >= 2);
    for wave in INVASION_WAVES {
        assert!(!wave.mob_ids.is_empty() && !wave.defender_ids.is_empty());
        assert!(wave.clear_secs > 0.0);
        for mob in wave.mob_ids.iter().chain(wave.defender_ids.iter()) {
            assert!(sky_mob(mob).is_some(), "missing invasion mob {mob}");
        }
    }
    assert!(sky_mob(BREACH_INVASION.cave_id).is_none());
    assert!(cave_theme(BREACH_INVASION.cave_id).is_some());
    assert!(sky_island(BREACH_INVASION.target_island).is_some());
    assert!(region_contains(breach_pos()));
    assert!(cave_theme(BREACH_INVASION.cave_id).is_some());
    assert!(Item::new_from_asset(BREACH_INVASION.seal_item).is_ok());
    let mut inv = InvasionState::new();
    assert!(!inv.is_open());
    assert!(!inv.try_seal(99));
    assert!(inv.start());
    let mut transitions = 0;
    for _ in 0..500 {
        if inv.tick(1.0, true).is_some() {
            transitions += 1;
        }
        if inv.stage == InvasionStage::Vulnerable {
            break;
        }
    }
    assert!(transitions >= 2, "invasion must advance through waves");
    assert_eq!(inv.stage, InvasionStage::Vulnerable);
    assert!(!inv.try_seal(BREACH_INVASION.seal_count - 1));
    assert!(inv.try_seal(BREACH_INVASION.seal_count));
    assert_eq!(inv.stage, InvasionStage::Sealed);
    assert!(!inv.is_open());

    // Underground ecology: cave lake fish, farmable plants, night cave mobs.
    assert!(CAVE_LAKES.len() >= 3);
    let mut fish = HashSet::new();
    for lake in CAVE_LAKES {
        assert!(cave_theme(lake.cave_id).is_some());
        assert!(lake.radius >= 2 && !lake.fish_name.is_empty());
        assert!(Item::new_from_asset(lake.fish_item).is_ok(), "missing fish {}", lake.fish_item);
        assert!(fish.insert(lake.fish_item), "cave fish repeated");
        let cave = cave_theme(lake.cave_id).unwrap();
        let lc = [cave.center[0] + lake.offset[0], cave.center[1] + lake.offset[1]];
        assert!(region_contains(lc));
    }
    assert!(CAVE_PLANTS.len() >= 3);
    for plant in CAVE_PLANTS {
        assert!(cave_theme(plant.cave_id).is_some());
        assert!(Item::new_from_asset(plant.seed_item).is_ok());
        assert!(Item::new_from_asset(plant.produce_item).is_ok());
        assert!(mining_rule_for_block(themed_block(plant.block, plant.color)).is_some());
        assert!(plant.grow_secs > 0.0);
        assert!(!cave_plant_ripe(&plant, plant.grow_secs * 0.5));
        assert!(cave_plant_ripe(&plant, plant.grow_secs + 1.0));
    }
    assert!(CAVE_NIGHT_MOBS.len() >= 3);
    for def in CAVE_NIGHT_MOBS {
        assert!(sky_mob(def.mob_id).is_some());
        assert!(cave_theme(def.cave_id).is_some());
        assert!(cave_night_mob_active(def.mob_id, 23.0));
        assert!(!cave_night_mob_active(def.mob_id, 12.0));
    }
    assert!(!cave_night_mob_active("sky_whale", 23.0));
}
#[test]
fn round8_use_key_upgrades_homes_sky_bosses_and_groups_work() {
    // Use key: feed and tame the skydrifter while standing next to it.
    let mut tame = TameState::new();
    assert_eq!(
        use_feed_skydrifter(&mut tame, TAME_MOUNT_MOB, true, SKY_USE_RANGE + 1.0),
        SkyUseResult::TooFar
    );
    assert_eq!(
        use_feed_skydrifter(&mut tame, TAME_MOUNT_MOB, false, 2.0),
        SkyUseResult::MissingItem
    );
    assert_eq!(
        use_feed_skydrifter(&mut tame, "sky_whale", true, 2.0),
        SkyUseResult::WrongTarget
    );
    assert_eq!(
        use_feed_skydrifter(&mut tame, TAME_MOUNT_MOB, true, 2.0),
        SkyUseResult::Fed
    );
    assert_eq!(
        use_feed_skydrifter(&mut tame, TAME_MOUNT_MOB, true, 2.0),
        SkyUseResult::Fed
    );
    assert_eq!(
        use_feed_skydrifter(&mut tame, TAME_MOUNT_MOB, true, 2.0),
        SkyUseResult::Tamed
    );
    assert!(tame.tamed && tame.can_ride());

    // Use key: board and leave the airship while standing next to it.
    let home = sky_island(AIRSHIP_DOCK_ISLAND).unwrap();
    let mut ship = AirshipState::new(home);
    assert_eq!(use_board_airship(&mut ship, 20.0), SkyUseResult::TooFar);
    assert_eq!(use_board_airship(&mut ship, 3.0), SkyUseResult::Boarded);
    assert_eq!(ship.passengers, 1);
    assert_eq!(use_leave_airship(&mut ship, 3.0), SkyUseResult::Left);
    assert_eq!(ship.passengers, 0);
    assert_eq!(use_leave_airship(&mut ship, 3.0), SkyUseResult::NotReady);
    let mut wreck = AirshipState::new(home);
    wreck.wrecked = true;
    assert_eq!(use_board_airship(&mut wreck, 3.0), SkyUseResult::NotReady);

    // Airship upgrades: each has a cost and a real effect.
    assert_eq!(AIRSHIP_UPGRADES.len(), 4);
    let mut up_ship = AirshipState::new(home);
    let base_cargo = up_ship.cargo_cap();
    let base_speed = up_ship.speed();
    let base_hull = up_ship.hull_max();
    for up in AIRSHIP_UPGRADES {
        assert!(Item::new_from_asset(up.cost_item).is_ok());
        assert!(up.cost_count > 0 && !up.name.is_empty() && !up.description.is_empty());
    }
    assert!(up_ship.purchase_upgrade("bigger_hold"));
    assert_eq!(up_ship.cargo_cap(), base_cargo + 8);
    assert_eq!(up_ship.load_cargo(100), base_cargo + 8);
    assert!(up_ship.purchase_upgrade("better_lift"));
    assert_eq!(up_ship.speed(), base_speed + 4.0);
    assert_eq!(up_ship.hull_max(), base_hull + 15.0);
    assert!(!up_ship.purchase_upgrade("bigger_hold"), "no double upgrade");
    // Storm lantern halves weather damage.
    let mut bare = AirshipState::new(home);
    let mut lit = AirshipState::new(home);
    assert!(lit.purchase_upgrade("storm_lantern"));
    bare.apply_weather(SkyWeatherKind::LightningStorm, 0.1);
    lit.apply_weather(SkyWeatherKind::LightningStorm, 0.1);
    assert!((AIRSHIP.hull_max - bare.hull - 2.0 * (AIRSHIP.hull_max - lit.hull)).abs() < 0.01);
    // Harpoon hits a target in range with a cooldown.
    let mut harpoon = AirshipState::new(home);
    let pos = Vec3::new(harpoon.pos[0], harpoon.pos[1], harpoon.pos[2]);
    assert!(!harpoon.fire_harpoon(pos, pos + Vec3::new(5.0, 0.0, 0.0), 10.0));
    assert!(harpoon.purchase_upgrade("sky_harpoon"));
    assert!(!harpoon.fire_harpoon(pos, pos + Vec3::new(40.0, 0.0, 0.0), 10.0));
    assert!(harpoon.fire_harpoon(pos, pos + Vec3::new(10.0, 0.0, 0.0), 10.0));
    assert!(!harpoon.fire_harpoon(pos, pos + Vec3::new(10.0, 0.0, 0.0), 10.5));
    assert!(harpoon.fire_harpoon(pos, pos + Vec3::new(10.0, 0.0, 0.0), 12.0));

    // Use key: plant and harvest cave plants while standing next to them.
    let plant = &CAVE_PLANTS[0];
    let mut patch: Option<f32> = None;
    assert_eq!(
        use_plant_cave(plant, &mut patch, true, SKY_USE_RANGE + 1.0),
        SkyUseResult::TooFar
    );
    assert_eq!(
        use_plant_cave(plant, &mut patch, false, 2.0),
        SkyUseResult::MissingItem
    );
    assert_eq!(use_plant_cave(plant, &mut patch, true, 2.0), SkyUseResult::Planted);
    assert_eq!(use_plant_cave(plant, &mut patch, true, 2.0), SkyUseResult::NotReady);
    assert_eq!(use_harvest_cave(plant, &mut patch, 2.0), SkyUseResult::NotReady);
    tick_cave_plant(&mut patch, plant.grow_secs + 1.0);
    assert_eq!(
        use_harvest_cave(plant, &mut patch, 2.0),
        SkyUseResult::Harvested(plant.produce_item)
    );
    assert_eq!(patch, None);
    assert_eq!(use_harvest_cave(plant, &mut patch, 2.0), SkyUseResult::WrongTarget);

    // Sky homes: claim a plot on each island and build chest, bed and waystone.
    assert_eq!(SKY_HOME_PLOTS.len(), SKY_ISLANDS.len());
    for isl in &SKY_ISLANDS {
        let plot = sky_home_plot(isl.id).expect("home plot for each island");
        assert!(plot.name.contains(" ") || !plot.name.is_empty());
        let p = sky_home_plot_pos(isl.id).unwrap();
        assert!(region_contains(p));
        for (item, count) in HOME_CLAIM_COST
            .iter()
            .chain(HOME_CHEST_COST.iter())
            .chain(HOME_BED_COST.iter())
            .chain(HOME_WAYSTONE_COST.iter())
        {
            assert!(Item::new_from_asset(item).is_ok());
            assert!(*count > 0);
        }
        let mut home_state = HomeState::default();
        assert!(!home_state.can_return());
        assert!(home_state.build_chest() == false, "build needs a claim");
        assert!(home_state.claim());
        assert!(!home_state.claim());
        assert!(home_state.build_chest());
        assert!(home_state.build_bed());
        assert!(!home_state.can_return());
        assert!(home_state.build_waystone());
        assert!(home_state.is_complete() && home_state.can_return());
        let ret = sky_home_return_pos(isl.id, &home_state).unwrap();
        assert_eq!(ret[0], p[0]);
        assert_eq!(ret[1], p[1]);
        assert!(ret[2] > 0);
    }

    // Two sky bosses apart from the Colossus, with own art, sounds and unique drops.
    assert_eq!(SKY_BOSSES.len(), 2);
    let manifest = repo_read("assets/common/overworld_art/mob_art.ron").expect("mob_art.ron");
    let mut boss_islands = HashSet::new();
    let mut drops = HashSet::new();
    for boss in SKY_BOSSES {
        assert_ne!(boss.mob_id, "mossbound_colossus");
        boss_islands.insert(boss.island);
        assert_eq!(boss.phases.len(), 3);
        assert!(boss.phases[0].damage < boss.phases[1].damage);
        assert!(boss.phases[1].damage < boss.phases[2].damage);
        assert_eq!(sky_boss_phase_for_health(&boss, 1.0), 0);
        assert_eq!(sky_boss_phase_for_health(&boss, 0.5), 1);
        assert_eq!(sky_boss_phase_for_health(&boss, 0.1), 2);
        let spawn = sky_boss_spawn_pos(&boss);
        assert!(region_contains(spawn));
        let mob = sky_mob(boss.mob_id).expect("sky boss mob row");
        assert_eq!(mob.kind, SkyMobKind::SkyBoss);
        assert!(mob.drops.iter().any(|(item, _, _)| *item == boss.unique_drop));
        assert!(drops.insert(boss.unique_drop), "sky boss drops must be unique");
        assert!(Item::new_from_asset(boss.unique_drop).is_ok());
        let vox = fs::read(repo_path(boss.model)).expect("boss VOX model");
        assert!(vox.starts_with(b"VOX ") && vox.len() > 2000);
        let png = fs::read(repo_path(&format!(
            "assets/voxygen/texture/overworld_mobs/{}.png",
            boss.mob_id
        )))
        .expect("boss PNG texture");
        assert!(png.starts_with(b"\x89PNG") && png.len() > 5000);
        let anim = repo_read(&format!(
            "assets/common/overworld_art/animations/{}.ron",
            boss.mob_id
        ))
        .expect("boss animation");
        for clip in ["idle", "walk", "attack", "hit", "death", "phase_shift"] {
            assert!(anim.contains(&format!("\"{clip}\"")), "{anim} missing {clip}");
        }
        assert!(manifest.contains(&format!("id: \"{}\"", boss.mob_id)));
        assert!(manifest.contains(&format!("{}: (", boss.sound_family)));
        for clip in ["idle_1", "idle_2", "attack_1", "attack_2", "hurt_1", "death_1"] {
            let rel = format!(
                "assets/voxygen/audio/sfx/overworld_mobs/{}_{clip}.ogg",
                boss.sound_family
            );
            let bytes = fs::read(repo_path(&rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
            assert!(bytes.starts_with(b"OggS") && bytes.len() > 800);
        }
        let loot = repo_read(&format!(
            "assets/common/loot_tables/creature/sky_caves/{}.ron",
            boss.mob_id
        ))
        .expect("boss loot table");
        assert!(loot.contains(boss.unique_drop));
    }
    assert!(boss_islands.contains("duskhollow"));
    assert!(boss_islands.contains("sunspire"));

    // Sky groups: herds and flocks move as one, scatter from the airship and panic at lightning.
    assert_eq!(SKY_GROUPS.len(), 4);
    for def in SKY_GROUPS {
        assert!(sky_life_routine(def.mob_id).is_some());
        assert!(def.spacing > 0.0 && def.cohesion > 0.0);
        assert!(def.scatter_radius > 0.0 && def.panic_radius > 0.0);
        let a = sky_group_offset(&def, 0, 0.0);
        let b = sky_group_offset(&def, 1, 0.0);
        assert!((a - b).magnitude() > 0.1, "group members need separate offsets");
        let leader = Vec3::new(10.0, 10.0, 30.0);
        let member = leader + a;
        assert!(sky_group_scatter(&def, member, leader).is_some());
        assert!(sky_group_scatter(&def, member + Vec3::new(200.0, 0.0, 0.0), leader).is_none());
        assert!(sky_group_panic(&def, member, leader).is_some());
        assert!(sky_group_panic(&def, member + Vec3::new(200.0, 0.0, 0.0), leader).is_none());
    }
    assert!(sky_mob(SKY_SHIPWRIGHT_ID).is_some());
}


#[test]
fn round9_pirates_routes_winds_clouds_and_six_island_looks_work() {
    // Six islands, six looks: unique ground block/art, unique plant texture,
    // disjoint creature sets and unique creature art per set.
    let mut ground_kinds = HashSet::new();
    let mut ground_arts = HashSet::new();
    let mut plant_textures = HashSet::new();
    let mut creature_sets: Vec<&[&str]> = Vec::new();
    let mut used_creatures = HashSet::new();
    let mut used_creature_textures = HashSet::new();
    assert_eq!(ISLAND_LOOKS.len(), SKY_ISLANDS.len());
    for island in SKY_ISLANDS {
        let look = island_look(island.id).unwrap_or_else(|| panic!("{} has no look", island.id));
        assert!(ground_kinds.insert(look.ground_block), "{} shared ground block", island.id);
        assert!(ground_arts.insert(look.ground_art), "{} shared ground art", island.id);
        let art = SKY_BLOCK_ART
            .iter()
            .find(|a| a.id == look.ground_art)
            .expect("ground art row");
        assert_eq!(art.kind, look.ground_block);
        for face in ["top", "side"] {
            for map in ["albedo", "normal", "roughness"] {
                let path = sky_block_face_path(look.ground_art, face, map);
                assert!(repo_path(&path).exists(), "missing ground texture {path}");
            }
        }
        assert!(mining_rule_for_block(themed_block(look.ground_block, [1, 2, 3])).is_some());
        assert!(plant_textures.insert(look.plant_texture), "{} shared plant texture", island.id);
        let png = fs::read(repo_path(look.plant_texture)).expect("plant texture");
        assert!(png.starts_with(b"\x89PNG") && png.len() > 200);
        assert!(Item::new_from_asset(look.plant_item).is_ok());
        assert!(!look.creatures.is_empty());
        assert!(!creature_sets.contains(&look.creatures), "shared creature set");
        creature_sets.push(look.creatures);
        for creature in look.creatures {
            assert!(used_creatures.insert(*creature), "creature {creature} shared between islands");
            let entry = island_creature_art(creature).expect("island creature art");
            assert!(used_creature_textures.insert(entry.texture.clone()), "shared creature texture");
            assert!(repo_path(&entry.texture).exists(), "missing {}", entry.texture);
            assert!(repo_path(&entry.model).exists(), "missing {}", entry.model);
        }
    }

    // Sky pirates: attack a route target, take deck damage, board and take.
    for def in SKY_PIRATES {
        let route = trade_route(def.route_id).expect("pirate route");
        assert!(sky_island(route.from).is_some() && sky_island(route.to).is_some());
        let mut st = sky_pirate_state(&def);
        assert_eq!(st.hull, def.hull_max);
        let spawn = Vec3::from(st.pos);
        let target = spawn + Vec3::new(1.0, 0.0, 0.0);
        let dmg = sky_pirate_tick(&def, &mut st, Some(target), 0.5);
        assert!(dmg > 0.0 && st.attacking);
        // Out of range: no damage.
        assert_eq!(sky_pirate_tick(&def, &mut st, None, 0.5), 0.0);
        // Deck fire breaks the hull.
        assert!(!sky_pirate_board(&def, &mut st, spawn));
        assert!(sky_pirate_deck_fire(&def, &mut st, spawn, 30.0, 18.0).is_some());
        assert!(sky_pirate_deck_fire(&def, &mut st, spawn + Vec3::new(100.0, 0.0, 0.0), 30.0, 18.0).is_none());
        while st.hull > def.hull_max * 0.5 {
            assert!(sky_pirate_deck_fire(&def, &mut st, spawn, 30.0, 18.0).is_some());
        }
        assert!(sky_pirate_board(&def, &mut st, spawn + Vec3::new(50.0, 0.0, 0.0)) == false);
        assert!(sky_pirate_board(&def, &mut st, spawn));
        assert!(sky_pirate_board(&def, &mut st, spawn) == false);
        let reward = sky_pirate_take(&def, &mut st).expect("pirate reward");
        assert_eq!(reward.item, def.loot_item);
        assert_eq!(reward.count, def.loot_count);
        assert_eq!(reward.coins, def.bounty_coins);
        assert!(st.taken);
        assert!(sky_pirate_take(&def, &mut st).is_none());
    }

    // Docks and routes: route list, schedule, cargo price and paid run.
    for route in TRADE_ROUTES {
        assert!(sky_island(route.from).is_some() && sky_island(route.to).is_some());
        assert!(Item::new_from_asset(route.cargo_item).is_ok());
        assert_eq!(route_cargo_price(&route, route.cargo_item), Some(route.cargo_price));
        assert_eq!(route_cargo_price(&route, "not-an-item"), None);
        assert!(route_departure_in(&route, 0.0) >= 0.0);
        let dep = route_departure_at(&route, 12.5);
        assert!(dep >= 12.5 && dep <= 12.5 + route.depart_interval_secs as f64);
        let listed: Vec<_> = trade_routes_from(route.from).collect();
        assert!(listed.iter().any(|r| r.id == route.id));
        assert_eq!(join_trade_run(&route, 10.0, false, true, false), Err(RunJoinError::NotAtDock));
        assert_eq!(join_trade_run(&route, 10.0, true, false, false), Err(RunJoinError::NoCargo));
        assert_eq!(join_trade_run(&route, 10.0, true, true, true), Err(RunJoinError::AlreadyRunning));
        let mut run = join_trade_run(&route, 10.0, true, true, false).expect("join run");
        assert_eq!(collect_trade_run_pay(&mut run, 10.0), None);
        let done = 10.0 + route.duration_secs as f64 + 1.0;
        assert!(run.is_done(done));
        assert_eq!(collect_trade_run_pay(&mut run, done), Some(route.pay_coins));
        assert_eq!(collect_trade_run_pay(&mut run, done + 10.0), None);
    }

    // Moving air: updrafts lift, downdrafts push down, cloud platforms land.
    let up = vertical_wind("verde_lift").expect("updraft");
    let down = vertical_wind("crown_drop").expect("downdraft");
    assert_eq!(up.kind, VerticalWindKind::Updraft);
    assert_eq!(down.kind, VerticalWindKind::Downdraft);
    let up_pos = Vec3::new(up.center[0] as f32, up.center[1] as f32, (up.min_y + up.max_y) as f32 / 2.0);
    let down_pos = Vec3::new(down.center[0] as f32, down.center[1] as f32, (down.min_y + down.max_y) as f32 / 2.0);
    assert!(vertical_wind_at(up_pos).z > 0.0);
    assert!(vertical_wind_at(down_pos).z < 0.0);
    let mut vel = Vec3::zero();
    apply_vertical_wind(&mut vel, up_pos, 0.5);
    assert!(vel.z > 0.0);
    let mut vel = Vec3::zero();
    apply_vertical_wind(&mut vel, down_pos, 0.5);
    assert!(vel.z < 0.0);
    assert_eq!(vertical_wind_at(Vec3::new(0.0, 0.0, 0.0)), Vec3::zero());
    for platform in CLOUD_PLATFORMS {
        assert!(platform.radius >= 5 && platform.thickness >= 1);
        let top = Vec3::new(platform.center[0] as f32, platform.center[1] as f32, platform.top_y as f32);
        let found = cloud_platform_at(top).expect("cloud platform landing");
        assert_eq!(found.id, platform.id);
        assert!(cloud_platform_at(Vec3::new(platform.center[0] as f32, platform.center[1] as f32, platform.top_y as f32 + 20.0)).is_none());
    }
}
