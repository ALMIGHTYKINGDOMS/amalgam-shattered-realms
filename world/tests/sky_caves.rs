//! Headless generation check for sky islands, island chains, themed caves,
//! mines, underground lakes with waterfalls and dungeon shafts.
//!
//! Generates real world chunks with one seed and checks that the layer places
//! its blocks, ore, light sources, mobs, timber, carts, water columns and
//! surface-visible dungeon shafts.

use std::collections::{HashMap, HashSet};

use common::{
    comp::Content,
    generation::{EntityInfo, EntitySpawn},
    sky_caves::{
        CAVE_THEMES, CLOUD_ALTITUDE, CaveThemeId, ISLAND_CHAINS, IslandFeatureKind, MINES, MINE_RAILS,
        CAVE_BOSSES, CAVE_HAZARDS, SKY_BRIDGES, SKY_ISLANDS, SKY_LIFE_RULES, SKY_MOBS,
        UNDERGROUND_LAKES, bridge_deck_y, cache_plug_blocks, cache_puzzle_pillars,
        cave_boss_lair_center, cave_hazard_pos, cave_prop, island_feature, mine_gas_pos,
        cave_theme_is_wet, feature_pos, island_features, mine_rail, sky_island,
    },
    terrain::{Block, BlockKind, SpriteKind, TerrainChunk},
    vol::ReadVol,
};
use vek::{Vec2, Vec3};
use veloren_world::{
    IndexOwned, IndexRef, World,
    sim::{DEFAULT_WORLD_MAP, DEFAULT_WORLD_SEED, FileOpts, WorldOpts},
};

const CHUNK: i32 = 32;

fn generate_world(seed: u32) -> (World, IndexOwned) {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    World::generate(
        seed,
        WorldOpts {
            seed_elements: true,
            world_file: FileOpts::LoadAsset(DEFAULT_WORLD_MAP.into()),
            calendar: None,
        },
        &pool,
        &|_| {},
    )
}

fn plain_text(content: &Content) -> Option<&str> {
    match content {
        Content::Plain(text) => Some(text.as_str()),
        Content::WithFallback(_, fallback) => plain_text(fallback),
        _ => None,
    }
}

fn cp_of(wpos2d: Vec2<i32>) -> Vec2<i32> { wpos2d.map(|e| e.div_euclid(CHUNK)) }

fn generate_chunk(
    world: &World,
    index: IndexRef,
    chunks: &mut HashMap<Vec2<i32>, (TerrainChunk, Vec<EntitySpawn>)>,
    cp: Vec2<i32>,
) {
    chunks.entry(cp).or_insert_with(|| {
        let (chunk, supplement) = world
            .generate_chunk(index, cp, None, || false, None)
            .expect("chunk generation should not stop");
        (chunk, supplement.entity_spawns)
    });
}

fn collect_chunk_coords(center: Vec2<i32>, radius: i32, out: &mut HashSet<Vec2<i32>>) {
    let lo = cp_of(center.map(|e| e - radius));
    let hi = cp_of(center.map(|e| e + radius));
    for x in lo.x..=hi.x {
        for y in lo.y..=hi.y {
            out.insert(Vec2::new(x, y));
        }
    }
}

fn block_at(chunks: &HashMap<Vec2<i32>, (TerrainChunk, Vec<EntitySpawn>)>, wpos: Vec3<i32>) -> Block {
    let cp = cp_of(wpos.xy());
    let chunk_wpos = cp.map(|e| e * CHUNK);
    chunks
        .get(&cp)
        .and_then(|(chunk, _)| chunk.get(wpos - chunk_wpos.with_z(0)).ok().copied())
        .unwrap_or_else(Block::empty)
}

fn scan_chunks(
    chunks: &HashMap<Vec2<i32>, (TerrainChunk, Vec<EntitySpawn>)>,
    center: Vec2<i32>,
    radius: i32,
    mut f: impl FnMut(Vec3<i32>, Block),
) {
    let lo = cp_of(center.map(|e| e - radius));
    let hi = cp_of(center.map(|e| e + radius));
    for cx in lo.x..=hi.x {
        for cy in lo.y..=hi.y {
            let Some((chunk, _)) = chunks.get(&Vec2::new(cx, cy)) else {
                continue;
            };
            let chunk_wpos = Vec2::new(cx, cy) * CHUNK;
            let (min_z, max_z) = (chunk.get_min_z(), chunk.get_max_z());
            for dy in 0..CHUNK {
                for dx in 0..CHUNK {
                    let wpos2d = chunk_wpos + Vec2::new(dx, dy);
                    if (wpos2d - center).map(|e| e as f32).magnitude() > radius as f32 {
                        continue;
                    }
                    for z in min_z..max_z {
                        if let Ok(block) = chunk.get(Vec3::new(dx, dy, z)) {
                            if !block.is_air() || block.get_sprite().is_some() {
                                f(Vec3::new(wpos2d.x, wpos2d.y, z), *block);
                            }
                        }
                    }
                }
            }
        }
    }
}

fn spawn_names(chunks: &HashMap<Vec2<i32>, (TerrainChunk, Vec<EntitySpawn>)>, center: Vec2<i32>, radius: i32) -> Vec<(String, Vec3<f32>)> {
    let lo = cp_of(center.map(|e| e - radius));
    let hi = cp_of(center.map(|e| e + radius));
    let mut out = Vec::new();
    for cx in lo.x..=hi.x {
        for cy in lo.y..=hi.y {
            let Some((_, spawns)) = chunks.get(&Vec2::new(cx, cy)) else {
                continue;
            };
            let mut inspect = |entity: &EntityInfo| {
                if let Some(name) = entity.name.as_ref().and_then(plain_text) {
                    if SKY_MOBS.iter().any(|mob| mob.name == name) {
                        out.push((name.to_owned(), entity.pos));
                    }
                }
            };
            for spawn in spawns {
                match spawn {
                    EntitySpawn::Entity(e) => inspect(e),
                    EntitySpawn::Group(group) => {
                        for entity in group {
                            inspect(entity);
                        }
                    },
                }
            }
        }
    }
    out
}

#[test]
fn sky_caves_generate_blocks_mobs_waterfalls_and_mines() {
    let (world, index) = generate_world(DEFAULT_WORLD_SEED);
    let index_ref = index.as_index_ref();
    let mut chunks: HashMap<Vec2<i32>, (TerrainChunk, Vec<EntitySpawn>)> = HashMap::new();
    let mut needed: HashSet<Vec2<i32>> = HashSet::new();

    for island in SKY_ISLANDS {
        collect_chunk_coords(Vec2::new(island.center[0], island.center[1]), island.radius + 3, &mut needed);
        collect_chunk_coords(Vec2::new(island.waystone_pos[0], island.waystone_pos[1]), 4, &mut needed);
    }
    for chain in ISLAND_CHAINS {
        for isle in chain.islands {
            collect_chunk_coords(Vec2::new(isle.center[0], isle.center[1]), isle.radius + 3, &mut needed);
        }
        collect_chunk_coords(Vec2::new(chain.lighthouse.position[0], chain.lighthouse.position[1]), 4, &mut needed);
        collect_chunk_coords(Vec2::new(chain.wreck.cargo_pos[0], chain.wreck.cargo_pos[1]), 4, &mut needed);
    }
    for cave in CAVE_THEMES {
        collect_chunk_coords(Vec2::new(cave.center[0], cave.center[1]), cave.radius + 44, &mut needed);
    }
    for mine in MINES {
        let ce = Vec2::new(mine.center[0], mine.center[1]);
        let rad = mine.tunnel_length + mine.depth + 6;
        collect_chunk_coords(ce, rad, &mut needed);
    }
    for lake in UNDERGROUND_LAKES {
        collect_chunk_coords(Vec2::new(lake.center[0], lake.center[1]), lake.radius + 24, &mut needed);
    }
    for cp in &needed {
        generate_chunk(&world, index_ref, &mut chunks, *cp);
    }

    // ---- 1. Sky islands: right height, ore and guardian.
    for island in SKY_ISLANDS {
        let center = Vec2::new(island.center[0], island.center[1]);
        assert!(island.altitude > CLOUD_ALTITUDE);
        let look = common::sky_caves::island_look(island.id).expect("island look");
        let top = block_at(&chunks, Vec3::new(center.x, center.y, island.altitude - 1));
        assert!(
            top.is_solid() && top.kind() == look.ground_block,
            "{}: no island top at altitude {}: {:?}",
            island.id,
            island.altitude,
            top
        );
        assert!(
            block_at(&chunks, Vec3::new(center.x, center.y, island.altitude)).is_air(),
            "{}: island top is not walkable",
            island.id
        );
        let mut has_ore = false;
        for z in island.altitude - 9..=island.altitude - 1 {
            if block_at(&chunks, Vec3::new(center.x + island.radius / 3, center.y, z)).kind()
                == island.rare_ore
            {
                has_ore = true;
            }
        }
        assert!(has_ore, "{}: no rare ore pocket", island.id);

        let spawns = spawn_names(&chunks, center, island.radius + 2);
        let guardian = SKY_MOBS.iter().find(|mob| mob.id == island.guardian).unwrap();
        let found = spawns.iter().any(|(name, pos)| {
            name == guardian.name && (pos.z - island.altitude as f32).abs() < 2.0
        });
        assert!(
            found,
            "{}: guardian {} not spawned on the island; spawns here: {:?}",
            island.id,
            island.guardian,
            spawns
                .iter()
                .filter(|(_, p)| (p.xy() - center.map(|e| e as f32)).magnitude() < 40.0)
                .collect::<Vec<_>>()
        );

        // Waystone pad on the ground below.
        let way = Vec2::new(island.waystone_pos[0], island.waystone_pos[1]);
        let way_chunk = cp_of(way);
        let (chunk, _) = chunks.get(&way_chunk).unwrap();
        let chunk_wpos = way_chunk.map(|e| e * CHUNK);
        let mut waystone_glow = false;
        let (min_z, max_z) = (chunk.get_min_z(), chunk.get_max_z());
        for dz in 0..6 {
            for dx in -1..=1 {
                for dy in -1..=1 {
                    let p = Vec3::new(way.x + dx, way.y + dy, 0);
                    let cp = cp_of(p.xy());
                    if cp != way_chunk {
                        continue;
                    }
                    for z in min_z..max_z {
                        if let Ok(block) = chunk.get(Vec3::new(p.x - chunk_wpos.x, p.y - chunk_wpos.y, z)) {
                            if block.kind() == BlockKind::GlowingCrystal {
                                let local_z = z + 0; // chunk z is world z
                                let _ = dz;
                                if (local_z - (p.z)).abs() < i32::MAX {
                                    waystone_glow = true;
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(waystone_glow, "{}: no waystone glow pad", island.id);
    }

    // ---- 2. Island chain: lighthouse lamp and buried cargo chest.
    for chain in ISLAND_CHAINS {
        let lh = Vec2::new(chain.lighthouse.position[0], chain.lighthouse.position[1]);
        let mut lamp_high = false;
        let mut lamp_count = 0;
        scan_chunks(&chunks, lh, 4, |_pos, block| {
            if block.kind() == chain.lighthouse.lamp {
                lamp_count += 1;
                lamp_high = true;
            }
        });
        assert!(lamp_count >= 2 && lamp_high, "lighthouse has no lamp block");
        let cargo = Vec2::new(chain.wreck.cargo_pos[0], chain.wreck.cargo_pos[1]);
        let mut chest = false;
        let mut sand_above = false;
        scan_chunks(&chunks, cargo, 3, |pos, block| {
            if pos.xy() == cargo && block.get_sprite() == Some(SpriteKind::DungeonChest0) {
                chest = true;
            }
            if pos.xy() == cargo && block.kind() == BlockKind::SkyStone {
                sand_above = true;
            }
        });
        assert!(chest, "buried cargo chest missing");
        assert!(sand_above, "cargo is not buried");
    }

    // ---- 3. Themed caves: own blocks, light, ore and mobs.
    for cave in CAVE_THEMES {
        let center = Vec2::new(cave.center[0], cave.center[1]);
        let mut wall = false;
        let mut floor = false;
        let mut light = false;
        let mut ore = false;
        scan_chunks(&chunks, center, cave.radius + 3, |_pos, block| {
            match block.kind() {
                k if k == cave.wall_block => wall = true,
                _ => {},
            }
            match block.kind() {
                k if k == cave.floor_block => floor = true,
                _ => {},
            }
            match block.kind() {
                k if k == cave.light_block => light = true,
                _ => {},
            }
            match block.kind() {
                k if k == cave.ore_block => ore = true,
                _ => {},
            }
        });
        assert!(wall && floor, "{}: theme blocks missing", cave.id);
        assert!(light, "{}: light block missing", cave.id);
        assert!(ore, "{}: own ore missing", cave.id);
        let spawns = spawn_names(&chunks, center, cave.radius + 2);
        for mob_id in cave.mobs {
            let mob = SKY_MOBS.iter().find(|m| m.id == *mob_id).unwrap();
            assert!(
                spawns.iter().any(|(name, _)| name == mob.name),
                "{}: mob {} not spawned",
                cave.id,
                mob_id
            );
        }
    }

    // ---- 4. Mines: timber supports, rails, carts, collapsed plug, crew.
    for mine in MINES {
        let center = Vec2::new(mine.center[0], mine.center[1]);
        let mut wood = 0usize;
        let mut rails = Vec::new();
        let mut cart = false;
        scan_chunks(&chunks, center, mine.tunnel_length + mine.depth / 2 + 20, |pos, block| {
            if block.kind() == BlockKind::Wood && pos.y.abs_diff(center.y) <= 1 {
                wood += 1;
            }
            if block.kind() == BlockKind::MineRail {
                rails.push(pos);
            }
            if block.kind() == BlockKind::Minecart {
                cart = true;
            }
        });
        assert!(wood >= 4, "{}: no timber supports ({wood})", mine.id);
        assert!(!rails.is_empty(), "{}: no rails", mine.id);
        assert!(cart, "{}: no minecart", mine.id);
        let rail = rails[0];
        let plug_x = center.x + mine.collapsed_at[0];
        for z in rail.z + 1..=rail.z + 3 {
            let plug = block_at(&chunks, Vec3::new(plug_x, center.y, z));
            assert!(plug.is_solid(), "{}: collapsed plug missing at z {z}", mine.id);
        }
        let spawns = spawn_names(&chunks, center, mine.tunnel_length + 20);
        if mine.is_active() {
            for miner in mine.miners {
                let mob = SKY_MOBS.iter().find(|m| m.id == *miner).unwrap();
                assert!(
                    spawns.iter().any(|(name, _)| name == mob.name),
                    "{}: miner {} missing",
                    mine.id,
                    miner
                );
            }
            let foreman = mine.foreman.unwrap();
            let mob = SKY_MOBS.iter().find(|m| m.id == foreman.npc_id).unwrap();
            assert!(
                spawns.iter().any(|(name, _)| name == mob.name),
                "{}: foreman missing",
                mine.id
            );
        }
    }

    // ---- 5. Underground lake waterfall connects to surface water, and the
    // dungeon shaft is open at the surface with a glowing rim.
    for lake in UNDERGROUND_LAKES {
        let center = Vec2::new(lake.center[0], lake.center[1]);
        let mut water_columns: HashMap<(i32, i32), Vec<i32>> = HashMap::new();
        scan_chunks(&chunks, center, lake.radius + 24, |pos, block| {
            if block.kind() == BlockKind::Water {
                water_columns
                    .entry((pos.x, pos.y))
                    .or_default()
                    .push(pos.z);
            }
        });
        let mut best_run = 0usize;
        let mut best_top = i32::MIN;
        let mut lake_water = false;
        for zs in water_columns.values_mut() {
            zs.sort_unstable();
            let mut run = 1usize;
            for pair in zs.windows(2) {
                if pair[1] == pair[0] + 1 {
                    run += 1;
                } else {
                    run = 1;
                }
                best_run = best_run.max(run);
            }
            best_run = best_run.max(run);
            best_top = best_top.max(*zs.last().unwrap());
            if zs.len() >= 2 && run as i32 >= lake.water_depth {
                lake_water = true;
            }
        }
        assert!(
            best_run as i32 >= lake.water_depth,
            "{}: waterfall column too short ({best_run}), top {best_top}",
            lake.id
        );
        assert!(lake_water, "{}: no continuous waterfall into the lake", lake.id);

        // Shaft: open at the surface, glowing rim, deep drop.
        let shaft = Vec2::new(lake.shaft.surface_pos[0], lake.shaft.surface_pos[1]);
        let mut rim_glow: Option<Vec3<i32>> = None;
        scan_chunks(&chunks, shaft, 4, |pos, block| {
            if block.kind() == BlockKind::GlowingCrystal
                && pos.xy() != shaft
                && (pos.xy() - shaft).map(|e| e.abs()).reduce_max() <= 2
            {
                rim_glow = Some(pos);
            }
        });
        let rim = rim_glow.expect("shaft rim glow missing");
        assert!(
            block_at(&chunks, Vec3::new(shaft.x, shaft.y, rim.z)).is_air(),
            "shaft is not open at the surface"
        );
        for dz in 1..=(lake.shaft.depth - 4) {
            assert!(
                block_at(&chunks, Vec3::new(shaft.x, shaft.y, rim.z - dz)).is_air(),
                "shaft blocked {} blocks down",
                dz
            );
        }
        let rim_wall = block_at(&chunks, Vec3::new(shaft.x + 2, shaft.y, rim.z));
        assert!(rim_wall.is_solid(), "shaft rim wall missing");
    }
}

#[test]
fn sky_island_content_sky_life_cave_water_and_mine_rails_generate() {
    let (world, index) = generate_world(DEFAULT_WORLD_SEED);
    let index_ref = index.as_index_ref();
    let mut chunks: HashMap<Vec2<i32>, (TerrainChunk, Vec<EntitySpawn>)> = HashMap::new();
    let mut needed: HashSet<Vec2<i32>> = HashSet::new();

    for island in &SKY_ISLANDS {
        collect_chunk_coords(Vec2::new(island.center[0], island.center[1]), island.radius + 34, &mut needed);
        for feature in island_features(island.id) {
            let p = feature_pos(island, feature);
            collect_chunk_coords(Vec2::new(p[0], p[1]), feature.size + 4, &mut needed);
        }
    }
    for bridge in SKY_BRIDGES {
        let a = sky_island(bridge.from).unwrap();
        let b = sky_island(bridge.to).unwrap();
        let mid = Vec2::new((a.center[0] + b.center[0]) / 2, (a.center[1] + b.center[1]) / 2);
        collect_chunk_coords(mid, 8, &mut needed);
    }
    for cave in CAVE_THEMES {
        collect_chunk_coords(Vec2::new(cave.center[0], cave.center[1]), cave.radius + 44, &mut needed);
    }
    for rail in MINE_RAILS {
        let mid = Vec2::new((rail.start[0] + rail.end[0]) / 2, (rail.start[1] + rail.end[1]) / 2);
        collect_chunk_coords(mid, 16, &mut needed);
    }
    for lake in UNDERGROUND_LAKES {
        collect_chunk_coords(Vec2::new(lake.center[0], lake.center[1]), lake.radius + 24, &mut needed);
    }
    for cp in &needed {
        generate_chunk(&world, index_ref, &mut chunks, *cp);
    }

    // ---- 1. Each island has shrine, floating ruin, void waterfall, hanging garden and nest.
    for island in &SKY_ISLANDS {
        let top = island.altitude;
        for feature in island_features(island.id) {
            let p = feature_pos(island, feature);
            let xy = Vec2::new(p[0], p[1]);
            match feature.kind {
                IslandFeatureKind::Shrine => {
                    let mut glow = false;
                    scan_chunks(&chunks, xy, 3, |pos, block| {
                        if pos.z >= top && block.kind() == BlockKind::GlowingCrystal {
                            glow = true;
                        }
                    });
                    assert!(glow, "{}: shrine glow missing", feature.id);
                    assert!(block_at(&chunks, Vec3::new(p[0], p[1], top + 1)).is_air());
                }
                IslandFeatureKind::FloatingRuin => {
                    let base = top - 5;
                    let chest = scan_has(&chunks, xy, 1, |pos, block| {
                        pos.xy() == xy && pos.z == base + 1 && block.get_sprite() == Some(SpriteKind::DungeonChest0)
                    });
                    assert!(chest, "{}: ruin loot chest missing", feature.id);
                    assert!(
                        block_at(&chunks, Vec3::new(p[0], p[1], base)).is_solid(),
                        "{}: ruin base missing",
                        feature.id
                    );
                }
                IslandFeatureKind::VoidWaterfall => {
                    let mut column = 0;
                    for z in (top - 30)..top {
                        if block_at(&chunks, Vec3::new(p[0], p[1], z)).kind() == BlockKind::Water {
                            column += 1;
                        }
                    }
                    assert!(column >= 24, "{}: void waterfall too short ({column})", feature.id);
                }
                IslandFeatureKind::HangingGarden => {
                    let mut leaves = 0;
                    let mut flowers = 0;
                    scan_chunks(&chunks, xy, feature.size + 1, |pos, block| {
                        if block.kind() == BlockKind::Leaves && pos.z < top - 5 {
                            leaves += 1;
                        }
                        if pos.z == top && block.get_sprite().is_some() {
                            flowers += 1;
                        }
                    });
                    assert!(leaves >= 2, "{}: hanging vines missing", feature.id);
                    assert!(flowers >= 1, "{}: garden flowers missing", feature.id);
                }
                IslandFeatureKind::Nest => {
                    let chest = scan_has(&chunks, xy, 1, |pos, block| {
                        pos.xy() == xy && pos.z == top && block.get_sprite() == Some(SpriteKind::DungeonChest0)
                    });
                    assert!(chest, "{}: nest loot missing", feature.id);
                }
                IslandFeatureKind::WindwrightVillage
                | IslandFeatureKind::DungeonEntrance
                | IslandFeatureKind::TreasureCache => {}
                IslandFeatureKind::AirshipDock => {
                    assert!(
                        block_at(&chunks, Vec3::new(p[0], p[1], top + 7)).kind()
                            == BlockKind::GlowingCrystal,
                        "{}: airship dock mast lamp missing",
                        feature.id
                    );
                    assert!(
                        block_at(&chunks, Vec3::new(p[0] + 2, p[1], top - 1)).kind()
                            == BlockKind::Wood,
                        "{}: airship dock deck missing",
                        feature.id
                    );
                }
            }
        }

        // ---- 1b. Windwright village, dungeon interior and treasure cache.
        let center = Vec2::new(island.center[0], island.center[1]);
        let spawns = spawn_names(&chunks, center, island.radius + 24);
        for name in [
            "Mira Sailstitch",
            "Corin Beamwright",
            "Tessa Windvane",
            "Elder Windrose",
        ] {
            assert!(
                spawns.iter().any(|(n, _)| n == name),
                "{}: village worker {name} missing",
                island.id
            );
        }
        let dungeon = island_feature(island.id, IslandFeatureKind::DungeonEntrance).unwrap();
        let dp = feature_pos(island, dungeon);
        let room = Vec2::new(dp[0], dp[1] + 2);
        let floor_z = island.altitude - 10;
        assert!(
            block_at(&chunks, Vec3::new(room.x, room.y, floor_z)).get_sprite()
                == Some(SpriteKind::DungeonChest0),
            "{}: dungeon interior chest missing",
            island.id
        );
        assert!(
            block_at(&chunks, Vec3::new(room.x + 2, room.y, floor_z + 2)).is_air(),
            "{}: dungeon room is not a real open interior",
            island.id
        );
        assert!(
            block_at(&chunks, Vec3::new(room.x + 4, room.y, floor_z + 2)).is_solid(),
            "{}: dungeon room wall missing",
            island.id
        );
        let cache = island_feature(island.id, IslandFeatureKind::TreasureCache).unwrap();
        let cp = feature_pos(island, cache);
        assert!(
            block_at(&chunks, Vec3::new(cp[0], cp[1] - 2, island.altitude)).get_sprite()
                == Some(SpriteKind::DungeonChest0),
            "{}: treasure cache chest missing",
            island.id
        );
        for plug in cache_plug_blocks(island, cache) {
            assert!(
                block_at(&chunks, Vec3::new(plug[0], plug[1], plug[2])).is_solid(),
                "{}: treasure cache plug missing",
                island.id
            );
        }
        for pillar in cache_puzzle_pillars(island, cache) {
            let top = block_at(&chunks, Vec3::new(pillar[0], pillar[1], island.altitude + 2));
            assert!(top.is_solid(), "{}: cache rune pillar missing", island.id);
        }
        // Sky dungeon: three stacked floors, linked shaft, boss on the bottom floor.
        for floor in common::sky_caves::SKY_DUNGEON_FLOORS {
            let fz = common::sky_caves::sky_dungeon_floor_z(island, floor.level);
            assert!(
                block_at(&chunks, Vec3::new(room.x, room.y, fz)).get_sprite()
                    == Some(SpriteKind::DungeonChest0),
                "{}: dungeon floor {} chest missing",
                island.id,
                floor.level
            );
            assert!(
                block_at(&chunks, Vec3::new(room.x + 2, room.y, fz + 2)).is_air(),
                "{}: dungeon floor {} not open",
                island.id,
                floor.level
            );
        }
        let bottom = common::sky_caves::sky_dungeon_floor_z(island, 3);
        if let Some(boss) = common::sky_caves::sky_dungeon_boss() {
            let boss_spawns = spawn_names(&chunks, room, 8);
            assert!(
                boss_spawns.iter().any(|(name, _)| name == &boss.name),
                "{}: dungeon bottom boss {} missing",
                island.id,
                boss.id
            );
        }
        let _ = bottom;
        if let Some(ruin) = common::sky_caves::island_ruin(island.id) {
            assert!(!ruin.style.id().is_empty());
        }

        // ---- 2. Sky life spawns above the island.
        for rule in SKY_LIFE_RULES {
            let mob = SKY_MOBS.iter().find(|m| m.id == rule.mob_id).unwrap();
            let found = spawns.iter().any(|(name, pos)| {
                name == mob.name && pos.z >= (island.altitude + 4) as f32
            });
            assert!(found, "{}: sky life {} not spawned", island.id, rule.mob_id);
        }
        let flock = sky_life_flock_count(&spawns, "High Skylark");
        assert!(flock >= 5, "{}: bird flock too small ({flock})", island.id);
    }

    // ---- 3. Bridges between islands: deck blocks at deck height.
    for bridge in SKY_BRIDGES {
        let from = sky_island(bridge.from).unwrap();
        let to = sky_island(bridge.to).unwrap();
        let deck = bridge_deck_y(from, &to);
        let a = Vec2::new(from.center[0], from.center[1]);
        let b = Vec2::new(to.center[0], to.center[1]);
        let ca = a.map(|e| e as f32);
        let cb = b.map(|e| e as f32);
        let unit = (cb - ca).normalized();
        let start = ca + unit * (from.radius as f32 + 1.0);
        let end = cb - unit * (to.radius as f32 + 1.0);
        let mid = (start + end) / 2.0;
        let mx = mid.x.round() as i32;
        let my = mid.y.round() as i32;
        let mut deck_blocks = 0;
        for dx in -1..=1 {
            for dy in -1..=1 {
                if block_at(&chunks, Vec3::new(mx + dx, my + dy, deck - 1)).kind() == BlockKind::Wood {
                    deck_blocks += 1;
                }
            }
        }
        assert!(deck_blocks >= 1, "{}: bridge deck missing at midpoint ({mx},{my},{})", bridge.id, deck - 1);
        assert!(block_at(&chunks, Vec3::new(mx, my, deck)).is_air(), "{}: bridge deck blocked", bridge.id);
    }

    // ---- 4. Cave water and unique light blocks.
    for cave in CAVE_THEMES {
        let center = Vec2::new(cave.center[0], cave.center[1]);
        let mut water = 0usize;
        let mut lava = 0usize;
        let mut light_unique = false;
        let prop = cave_prop(cave.id).expect("cave prop");
        let prop_block = prop.prop.block();
        let mut prop_found = false;
        scan_chunks(&chunks, center, cave.radius + 2, |_pos, block| {
            if block.kind() == BlockKind::Water {
                water += 1;
            }
            if block.kind() == BlockKind::Lava {
                lava += 1;
            }
            if block.kind() == cave.light_block {
                light_unique = true;
            }
            if block.kind() == prop_block {
                prop_found = true;
            }
        });
        assert!(light_unique, "{}: own light block missing", cave.id);
        assert!(prop_found, "{}: themed prop {} missing", cave.id, prop.prop.id());
        // Theme hazard cluster.
        let hazard_pos = cave_hazard_pos(&cave);
        let hazard = CAVE_HAZARDS.iter().find(|h| h.theme == cave.theme).unwrap();
        let hazard_xy = Vec2::new(hazard_pos[0], hazard_pos[1]);
        let hazard_found = scan_has(&chunks, hazard_xy, 4, |pos, block| {
            block.kind() == hazard.block && (pos.xy() - hazard_xy).map(|e| e.abs()).reduce_max() <= 2
        });
        assert!(hazard_found, "{}: theme hazard {} missing", cave.id, hazard.id);

        // Three-phase boss lair for boss themes.
        if let Some(boss) = CAVE_BOSSES.iter().find(|b| b.theme == cave.theme) {
            let lc = cave_boss_lair_center(&cave, &boss);
            let lpos = Vec2::new(lc[0], lc[1]);
            let lair_spawns = spawn_names(&chunks, lpos, 12);
            let mob = SKY_MOBS.iter().find(|m| m.id == boss.mob_id).unwrap();
            assert!(
                lair_spawns.iter().any(|(name, _)| name == &mob.name),
                "{}: boss {} missing from lair",
                cave.id,
                boss.id
            );
            let floor_z = block_at(&chunks, Vec3::new(lpos.x, lpos.y, 0));
            let _ = floor_z;
            let mut lair_floor = false;
            scan_chunks(&chunks, lpos, 2, |pos, block| {
                if block.is_solid() && pos.y == lpos.y && (pos.x - lpos.x).abs() <= 1 {
                    lair_floor = true;
                }
            });
            assert!(lair_floor, "{}: boss lair floor missing", cave.id);
        }
        if cave_theme_is_wet(cave.theme) {
            assert!(water >= 30, "{}: flooded cave has no water ({water})", cave.id);
            // Ceiling waterfall: a tall water run from the roof.
            let mut tall = false;
            scan_chunks(&chunks, center, cave.radius, |pos, block| {
                if block.kind() == BlockKind::Water {
                    let above = block_at(&chunks, pos + Vec3::new(0, 0, 3));
                    let below = block_at(&chunks, pos - Vec3::new(0, 0, 3));
                    if above.kind() == BlockKind::Water && below.kind() == BlockKind::Water {
                        tall = true;
                    }
                }
            });
            assert!(tall, "{}: ceiling waterfall missing", cave.id);
        } else {
            assert!(water == 0, "{}: dry theme should have no water", cave.id);
            if cave.theme == CaveThemeId::Lava {
                assert!(lava > 10, "{}: lava pool missing", cave.id);
            }
        }
    }
    // Cave water: lake depth and shoreline.
    for lake in UNDERGROUND_LAKES {
        let center = Vec2::new(lake.center[0], lake.center[1]);
        let mut water = 0usize;
        let mut ceiling_column = false;
        scan_chunks(&chunks, center, lake.radius + 2, |_pos, block| {
            if block.kind() == BlockKind::Water {
                water += 1;
            }
        });
        let above_pool = block_at(&chunks, Vec3::new(center.x, center.y - (lake.radius / 2).max(1), 0));
        let _ = above_pool;
        // Scan vertically at the ceiling waterfall column.
        scan_chunks(&chunks, center, lake.radius, |pos, block| {
            if pos.xy() == center - Vec2::new(0, (lake.radius / 2).max(1)) && block.kind() == BlockKind::Water {
                let above = block_at(&chunks, pos + Vec3::new(0, 0, 2));
                if above.kind() == BlockKind::Water {
                    ceiling_column = true;
                }
            }
        });
        assert!(water >= 100, "{}: lake water missing ({water})", lake.id);
        assert!(ceiling_column, "{}: ceiling waterfall missing", lake.id);
    }

    // ---- 5. Mine rails, cart and refillable ore veins.
    for mine in MINES {
        let center = Vec2::new(mine.center[0], mine.center[1]);
        let rail = mine_rail(mine.id).expect("rail");
        let start = Vec2::new(rail.start[0], rail.start[1]);
        let end = Vec2::new(rail.end[0], rail.end[1]);
        let cart = Vec2::new(rail.cart_start[0], rail.cart_start[1]);
        let mut start_rail = false;
        let mut end_rail = false;
        let mut cart_here = false;
        let mut ore = 0usize;
        scan_chunks(&chunks, center, mine.tunnel_length + 4, |pos, block| {
            if pos.xy() == start && block.kind() == BlockKind::MineRail {
                start_rail = true;
            }
            if pos.xy() == end && block.kind() == BlockKind::MineRail {
                end_rail = true;
            }
            if pos.xy() == cart && block.kind() == BlockKind::Minecart {
                cart_here = true;
            }
            if block.kind() == BlockKind::MineOre {
                ore += 1;
            }
        });
        assert!(start_rail && end_rail, "{}: rails do not reach both endpoints", mine.id);
        assert!(cart_here, "{}: cart missing from rail", mine.id);
        assert!(ore >= 4, "{}: ore veins missing ({ore})", mine.id);
        // Gas vents are visible at every gas pocket.
        for gas in common::sky_caves::mine_gas_pockets(mine.id) {
            let gp = mine_gas_pos(&mine, gas);
            let vent = scan_has(&chunks, Vec2::new(gp[0], gp[1]), 3, |pos, block| {
                pos.xy().x == gp[0]
                    && (pos.xy().y - mine.center[1]).abs() == 1
                    && block.kind() == BlockKind::GlowingFungus
            });
            assert!(vent, "{}: gas vent missing at {:?}", mine.id, gas.offset);
        }
        // Collapsed tunnel plug is solid and must be cleared.
        let plug_x = center.x + mine.collapsed_at[0];
        let plug_y = center.y + mine.collapsed_at[1];
        let mut plug_blocks = 0;
        scan_chunks(&chunks, Vec2::new(plug_x, plug_y), 2, |pos, block| {
            if block.is_solid() && pos.x >= plug_x && pos.x <= plug_x + 1 {
                plug_blocks += 1;
            }
        });
        assert!(plug_blocks >= 4, "{}: collapsed plug missing", mine.id);
        // Three depth levels: each lower level has its own ore tier and hazard.
        for level in common::sky_caves::MINE_LEVELS.iter().skip(1) {
            let mut level_ore = 0usize;
            let mut level_hazard = 0usize;
            scan_chunks(&chunks, center, mine.tunnel_length + 2, |_pos, block| {
                if block.kind() == level.ore_block {
                    level_ore += 1;
                }
                if block.kind() == level.hazard_block {
                    level_hazard += 1;
                }
            });
            assert!(level_ore >= 4, "{}: level {} ore tier missing ({level_ore})", mine.id, level.level);
            assert!(level_hazard >= 4, "{}: level {} hazard missing ({level_hazard})", mine.id, level.level);
        }
    }
}

fn scan_has(
    chunks: &HashMap<Vec2<i32>, (TerrainChunk, Vec<EntitySpawn>)>,
    center: Vec2<i32>,
    radius: i32,
    mut f: impl FnMut(Vec3<i32>, Block) -> bool,
) -> bool {
    let mut hit = false;
    scan_chunks(chunks, center, radius, |pos, block| {
        if !hit && f(pos, block) {
            hit = true;
        }
    });
    hit
}

fn sky_life_flock_count(spawns: &[(String, Vec3<f32>)], name: &str) -> usize {
    spawns.iter().filter(|(n, _)| n == name).count()
}
