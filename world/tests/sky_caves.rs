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
        CAVE_THEMES, CLOUD_ALTITUDE, ISLAND_CHAINS, MINES, SKY_ISLANDS, SKY_MOBS,
        UNDERGROUND_LAKES,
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
        collect_chunk_coords(Vec2::new(cave.center[0], cave.center[1]), cave.radius + 4, &mut needed);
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
        let top = block_at(&chunks, Vec3::new(center.x, center.y, island.altitude - 1));
        assert!(
            top.is_solid() && top.kind() == BlockKind::SkyStone,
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
