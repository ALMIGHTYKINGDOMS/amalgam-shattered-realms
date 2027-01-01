use std::collections::{HashMap, HashSet};

use common::{
    map::MarkerKind,
    terrain::{Block, BlockKind, SpriteKind, TerrainChunk, TerrainChunkSize},
    vol::{ReadVol, RectVolSize},
};
use vek::{Vec2, Vec3};
use veloren_world::{
    IndexOwned, IndexRef, Land, World,
    layer::overworld::{
        CAVE_BIOMES, CAVE_BIOME_COUNT, OverworldPlan, SITE_CLEARANCE, SKY_ISLANDS,
        SKY_ISLAND_COUNT, island_anchor, ore_sprite_for_test, plan_overworld_features,
    },
    sim::{DEFAULT_WORLD_MAP, DEFAULT_WORLD_SEED, FileOpts, WorldOpts},
};

const TEST_SEEDS: [u32; 3] = [DEFAULT_WORLD_SEED, 20_261_231, 987_654_321];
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

fn ensure_chunk(
    world: &World,
    index: IndexRef,
    chunks: &mut HashMap<Vec2<i32>, TerrainChunk>,
    wpos: Vec2<i32>,
) -> Vec2<i32> {
    let cp = wpos.map(|e| e.div_euclid(CHUNK));
    chunks.entry(cp).or_insert_with(|| {
        world
            .generate_chunk(index, cp, None, || false, None)
            .expect("chunk generation should not stop")
            .0
    });
    cp
}

fn local_xy(wpos: Vec2<i32>) -> Vec2<i32> {
    wpos.map(|e| e.rem_euclid(CHUNK))
}

fn chunk_has_block(
    chunk: &TerrainChunk,
    mut test: impl FnMut(&Block) -> bool,
) -> bool {
    for z in chunk.get_min_z()..chunk.get_max_z() {
        for y in 0..CHUNK {
            for x in 0..CHUNK {
                if let Ok(block) = chunk.get(Vec3::new(x, y, z))
                    && test(block)
                {
                    return true;
                }
            }
        }
    }
    false
}

fn count_solid_near(
    chunk: &TerrainChunk,
    wpos2d: Vec2<i32>,
    z0: i32,
    z1: i32,
    radius: i32,
) -> usize {
    let lxy = local_xy(wpos2d);
    let mut count = 0;
    for z in z0..=z1 {
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                let x = lxy.x + dx;
                let y = lxy.y + dy;
                if x < 0 || y < 0 || x >= CHUNK || y >= CHUNK {
                    continue;
                }
                if let Ok(block) = chunk.get(Vec3::new(x, y, z))
                    && block.is_solid()
                {
                    count += 1;
                }
            }
        }
    }
    count
}

fn top_solid_at(chunk: &TerrainChunk, wpos2d: Vec2<i32>) -> Option<i32> {
    let lxy = local_xy(wpos2d);
    for z in (chunk.get_min_z()..chunk.get_max_z()).rev() {
        if let Ok(block) = chunk.get(Vec3::new(lxy.x, lxy.y, z))
            && block.kind().is_filled()
            && block.get_color().is_some()
        {
            return Some(z);
        }
    }
    None
}

fn dist(a: Vec2<i32>, b: Vec2<i32>) -> f64 {
    let dx = (a.x - b.x) as f64;
    let dy = (a.y - b.y) as f64;
    (dx * dx + dy * dy).sqrt()
}

fn chunk_signature(chunk: &TerrainChunk) -> Vec<(i32, i32, i32, Option<common::terrain::BlockKind>, Option<vek::Rgb<u8>>, Option<String>)> {
    let mut signature = Vec::new();
    for z in chunk.get_min_z()..chunk.get_max_z() {
        for y in (0..CHUNK).step_by(4) {
            for x in (0..CHUNK).step_by(4) {
                if let Ok(block) = chunk.get(Vec3::new(x, y, z)) {
                    signature.push((
                        x,
                        y,
                        z,
                        Some(block.kind()),
                        block.get_color(),
                        block.get_sprite().map(|s| format!("{s:?}")),
                    ));
                }
            }
        }
    }
    signature
}

#[test]
fn overworld_features_generate_for_three_seeds() {
    let mut first_plan = None;
    let mut first_blocks_hash = None;

    for seed in TEST_SEEDS {
        let (world, index) = generate_world(seed);
        let plan = world.overworld_features().clone();
        let index_ref = index.as_index_ref();
        let land = Land::from_sim(world.sim());
        let site_centers: Vec<Vec2<i32>> = world
            .civs()
            .sites
            .values()
            .map(|site| site.center * TerrainChunkSize::RECT_SIZE.map(|e| e as i32))
            .collect();

        // All four named cave biomes and all five sky islands exist.
        assert_eq!(plan.caves.len(), CAVE_BIOME_COUNT, "seed {seed}");
        assert_eq!(plan.islands.len(), SKY_ISLAND_COUNT, "seed {seed}");
        let cave_ids: HashSet<&str> = plan
            .caves
            .iter()
            .map(|p| CAVE_BIOMES[p.biome_index].id)
            .collect();
        assert_eq!(
            cave_ids,
            HashSet::from([
                "crystal_caverns",
                "fungal_caves",
                "frozen_caves",
                "lava_tunnels",
            ]),
            "seed {seed}"
        );
        let island_ids: HashSet<&str> = plan
            .islands
            .iter()
            .map(|p| SKY_ISLANDS[p.island_index].id)
            .collect();
        assert_eq!(island_ids.len(), SKY_ISLAND_COUNT, "seed {seed}");
        let shapes: HashSet<&str> = SKY_ISLANDS.iter().map(|d| d.shape.id()).collect();
        assert!(shapes.len() >= 5, "seed {seed}: need at least 5 shapes");

        // Fixed seed => same plan, and markers cover every feature.
        let repeat_plan = plan_overworld_features(seed, &land, &site_centers);
        assert_eq!(plan, repeat_plan, "seed {seed}: plan is not deterministic");
        let markers = plan.markers();
        assert_eq!(
            markers
                .iter()
                .filter(|m| m.label.as_ref().is_some_and(|label| format!("{label:?}").contains("Cave:")))
                .count(),
            CAVE_BIOME_COUNT
        );
        assert!(markers.iter().all(|m| m.kind == MarkerKind::Cave));
        assert!(markers.iter().all(|m| m.label.is_some() && m.desc.is_some()));

        // Data completeness and own sound / danger / palettes.
        let mut floor_colors = HashSet::new();
        let mut wall_colors = HashSet::new();
        let mut glow_colors = HashSet::new();
        let mut ambient_sets = HashSet::new();
        let mut block_id_sets = HashSet::new();
        for cave in CAVE_BIOMES {
            assert!(!cave.block_ids.is_empty());
            assert!(!cave.light_blocks.is_empty());
            assert!(!cave.ores.is_empty());
            assert!(!cave.mobs.is_empty());
            assert!(!cave.loot.is_empty());
            assert!(!cave.plants.is_empty());
            assert!(!cave.ambient_sound_set.is_empty());
            assert!(cave.ambient_sounds.len() >= 2);
            assert!(cave.danger_level > 0);
            assert!(!cave.danger.is_empty());
            assert!(floor_colors.insert(cave.floor));
            assert!(wall_colors.insert(cave.wall));
            assert!(glow_colors.insert(cave.glow));
            assert!(ambient_sets.insert(cave.ambient_sound_set));
            assert!(block_id_sets.insert(cave.block_ids));
            assert!(cave.reachable());
        }
        let mut island_palettes = HashSet::new();
        let mut way_ups = HashSet::new();
        let mut ways_with_structures = 0;
        for island in SKY_ISLANDS {
            assert!(!island.block_ids.is_empty());
            assert!(!island.plants.is_empty());
            assert!(!island.reward.is_empty());
            assert!(!island.loot.is_empty());
            assert!(island.island_palette_unique());
            assert!(island_palettes.insert((island.top, island.soil, island.rock, island.accent)));
            way_ups.insert(island.way_up);
            if island.structure.is_some() {
                ways_with_structures += 1;
            }
        }
        assert!(way_ups.len() >= 3, "all three ways up should be used");
        assert!(ways_with_structures >= 2, "some islands need a structure");

        // No feature sits on a village or spawn site.
        for placement in &plan.caves {
            let def = &CAVE_BIOMES[placement.biome_index];
            for site in &site_centers {
                assert!(
                    dist(placement.center, *site) > (SITE_CLEARANCE + def.radius) as f64 - 1.0,
                    "seed {seed}: cave {} overlaps a settlement",
                    def.id
                );
                assert!(
                    dist(placement.entrance, *site) > SITE_CLEARANCE as f64,
                    "seed {seed}: cave entrance {} overlaps a settlement",
                    def.id
                );
            }
            assert!(land_disc_ok_for_test(&land, placement.center, def.radius + 4));
        }
        for placement in &plan.islands {
            let def = &SKY_ISLANDS[placement.island_index];
            for site in &site_centers {
                assert!(
                    dist(placement.center, *site) > (SITE_CLEARANCE + def.radius) as f64 - 1.0,
                    "seed {seed}: island {} overlaps a settlement",
                    def.id
                );
                assert!(
                    dist(placement.way_up, *site) > SITE_CLEARANCE as f64,
                    "seed {seed}: island way up {} overlaps a settlement",
                    def.id
                );
            }
            assert!(land_disc_ok_for_test(&land, placement.center, def.radius + 20));
        }

        // Generate chunks around every cave and check its own blocks, light,
        // ore/plant and chest are present.
        let mut chunks = HashMap::new();
        for placement in &plan.caves {
            let def = &CAVE_BIOMES[placement.biome_index];
            let center_chunk_pos = placement.center.map(|e| e.div_euclid(CHUNK));
            let entrance_chunk_pos = placement.entrance.map(|e| e.div_euclid(CHUNK));
            ensure_chunk(&world, index_ref, &mut chunks, placement.center);
            ensure_chunk(&world, index_ref, &mut chunks, placement.entrance);
            let center_chunk = &chunks[&center_chunk_pos];
            let entrance_chunk = &chunks[&entrance_chunk_pos];

            assert!(
                chunk_has_block(center_chunk, |b| b.get_color() == Some(def.floor.into())),
                "seed {seed}: {} missing floor palette",
                def.id
            );
            assert!(
                chunk_has_block(center_chunk, |b| b.get_color() == Some(def.wall.into())),
                "seed {seed}: {} missing wall palette",
                def.id
            );
            assert!(
                chunk_has_block(center_chunk, |b| {
                    matches!(
                        b.kind(),
                        BlockKind::GlowingRock | BlockKind::GlowingWeakRock | BlockKind::GlowingMushroom
                    ) && b.get_color() == Some(def.light.into())
                }),
                "seed {seed}: {} missing its own light block",
                def.id
            );
            assert!(
                chunk_has_block(center_chunk, |b| {
                    b.get_color() == Some(def.glow.into())
                        || b.get_sprite() == Some(SpriteKind::DungeonChest0)
                }),
                "seed {seed}: {} missing glow or reward chest",
                def.id
            );
            assert!(
                chunk_has_block(center_chunk, |b| b.get_sprite() == Some(SpriteKind::DungeonChest0)),
                "seed {seed}: {} missing loot chest",
                def.id
            );
            assert!(
                chunk_has_block(center_chunk, |b| {
                    b.get_sprite().is_some_and(|s| {
                        def.ores.iter().any(|item| ore_sprite_for_test(item) == Some(s))
                    })
                }),
                "seed {seed}: {} missing its own ore",
                def.id
            );
            assert!(
                chunk_has_block(center_chunk, |b| {
                    b.get_sprite().is_some_and(|s| def.plants.contains(&s))
                }),
                "seed {seed}: {} missing its own plants",
                def.id
            );
            assert!(
                chunk_has_block(center_chunk, |b| {
                    let c = b.get_color();
                    c == Some(def.floor.into())
                        || c == Some(def.wall.into())
                        || c == Some(def.accent.into())
                        || c == Some(def.glow.into())
                        || c == Some(def.light.into())
                }),
                "seed {seed}: {} has no own palette blocks",
                def.id
            );
            assert!(
                chunk_has_block(entrance_chunk, |b| b.get_color() == Some(def.accent.into())),
                "seed {seed}: {} entrance stair missing",
                def.id
            );
            // Its palette is its own: no other cave shares its floor/wall/glow.
            for other in CAVE_BIOMES.iter().filter(|other| other.id != def.id) {
                assert_ne!(def.floor, other.floor);
                assert_ne!(def.wall, other.wall);
                assert_ne!(def.glow, other.glow);
                assert_ne!(def.ambient_sound_set, other.ambient_sound_set);
            }
        }

        // Sky islands: geometry, palette, plants, structure (on some) and
        // way-up climb.
        for placement in &plan.islands {
            let def = &SKY_ISLANDS[placement.island_index];
            let anchor = island_anchor(def.shape, placement.center, def.radius);
            let probe = anchor + Vec2::new(-9, 0);
            ensure_chunk(&world, index_ref, &mut chunks, placement.center);
            ensure_chunk(&world, index_ref, &mut chunks, anchor);
            ensure_chunk(&world, index_ref, &mut chunks, probe);
            ensure_chunk(&world, index_ref, &mut chunks, placement.way_up);
            let center_chunk = &chunks[&placement.center.map(|e| e.div_euclid(CHUNK))];
            let anchor_chunk = &chunks[&anchor.map(|e| e.div_euclid(CHUNK))];
            let probe_chunk = &chunks[&probe.map(|e| e.div_euclid(CHUNK))];
            let way_chunk = &chunks[&placement.way_up.map(|e| e.div_euclid(CHUNK))];

            let top_solid = top_solid_at(probe_chunk, probe)
                .unwrap_or_else(|| panic!("seed {seed}: {} island top missing", def.id));
            let top_z = top_solid + 1;

            assert!(
                chunk_has_block(anchor_chunk, |b| b.get_color() == Some(def.top.into())),
                "seed {seed}: {} missing top palette",
                def.id
            );
            assert!(
                chunk_has_block(anchor_chunk, |b| b.get_color() == Some(def.soil.into())),
                "seed {seed}: {} missing soil palette",
                def.id
            );
            assert!(
                chunk_has_block(anchor_chunk, |b| b.get_color() == Some(def.rock.into())),
                "seed {seed}: {} missing rock palette",
                def.id
            );
            assert!(
                chunk_has_block(anchor_chunk, |b| b.get_color() == Some(def.dark.into())),
                "seed {seed}: {} missing dark rock palette",
                def.id
            );
            assert!(
                chunk_has_block(anchor_chunk, |b| {
                    b.get_sprite() == Some(SpriteKind::DungeonChest0)
                }),
                "seed {seed}: {} missing reward chest",
                def.id
            );
            assert!(
                chunk_has_block(center_chunk, |b| b.get_sprite() == Some(SpriteKind::DungeonChest0))
                    || chunk_has_block(anchor_chunk, |b| {
                        b.get_sprite() == Some(SpriteKind::DungeonChest0)
                    }),
                "seed {seed}: {} has no reward",
                def.id
            );
            let plant_found = chunk_has_block(anchor_chunk, |b| {
                b.get_sprite().is_some_and(|s| def.plants.contains(&s))
            }) || chunk_has_block(probe_chunk, |b| {
                b.get_sprite().is_some_and(|s| def.plants.contains(&s))
            }) || chunk_has_block(center_chunk, |b| {
                b.get_sprite().is_some_and(|s| def.plants.contains(&s))
            });
            assert!(plant_found, "seed {seed}: {} missing its own plants", def.id);

            if let Some(structure) = def.structure {
                let above = count_solid_near(anchor_chunk, anchor, top_z, top_z + 10, 6);
                assert!(
                    above > 0,
                    "seed {seed}: {} has structure {:?} but no blocks above top",
                    def.id,
                    structure
                );
            } else {
                assert!(def.structure_name.is_none());
            }

            // The way up spans from near the ground to the island top.
            let way_solid_top = top_z - 1;
            let low = count_solid_near(way_chunk, placement.way_up, way_solid_top - 40, way_solid_top - 25, 6)
                + count_solid_near(way_chunk, placement.way_up, way_solid_top - 25, way_solid_top - 10, 6)
                + count_solid_near(way_chunk, placement.way_up, way_solid_top - 10, way_solid_top, 6);
            assert!(
                low > 40,
                "seed {seed}: {} way up {} is missing or too short ({low} blocks)",
                def.id,
                def.way_up.id()
            );

            // Shape checks: Round has solid centre, Ring has a hole.
            let center_col = placement.center.map(|e| e.div_euclid(CHUNK));
            let center_chunk = &chunks[&center_col];
            let lxy = local_xy(placement.center);
            if def.shape == veloren_world::layer::overworld::IslandShape::Round {
                let center_block = center_chunk
                    .get(Vec3::new(lxy.x, lxy.y, top_z - 2))
                    .ok()
                    .copied();
                assert!(center_block.is_some_and(|b| b.is_solid()));
            } else if def.shape == veloren_world::layer::overworld::IslandShape::Ring {
                let center_block = center_chunk
                    .get(Vec3::new(lxy.x, lxy.y, top_z - 2))
                    .ok()
                    .copied();
                assert!(
                    center_block.is_none_or(|b| !b.is_solid()),
                    "seed {seed}: Ring island centre should be open"
                );
            }
        }

        // Deterministic chunk content for the fixed seed (compare first seed
        // with a second generation).
        let mut blocks_signature = Vec::new();
        if let Some(placement) = plan
            .caves
            .iter()
            .find(|p| CAVE_BIOMES[p.biome_index].id == "crystal_caverns")
        {
            let cp = placement.center.map(|e| e.div_euclid(CHUNK));
            blocks_signature = chunk_signature(&chunks[&cp]);
        }

        if seed == TEST_SEEDS[0] {
            first_plan = Some(plan);
            first_blocks_hash = Some(blocks_signature);
        } else {
            assert_ne!(first_plan.as_ref(), Some(&plan), "different seeds should vary layout");
        }
    }

    // Fixed seed gives the same world result again.
    let (world_a, index_a) = generate_world(TEST_SEEDS[0]);
    let plan_a = world_a.overworld_features().clone();
    assert_eq!(first_plan.as_ref(), Some(&plan_a), "fixed seed plan changed");
    let index_ref = index_a.as_index_ref();
    let mut chunks = HashMap::new();
    if let Some(placement) = plan_a.caves.iter().find(|p| CAVE_BIOMES[p.biome_index].id == "crystal_caverns") {
        ensure_chunk(&world_a, index_ref, &mut chunks, placement.center);
        let chunk = &chunks[&placement.center.map(|e| e.div_euclid(CHUNK))];
        let blocks_signature = chunk_signature(chunk);
        assert_eq!(
            first_blocks_hash.as_ref(),
            Some(&blocks_signature),
            "fixed seed chunk content changed"
        );
    }
}

fn land_disc_ok_for_test(land: &Land, center: Vec2<i32>, radius: i32) -> bool {
    use common::terrain::BiomeKind;
    use veloren_world::CONFIG;
    let check = |p: Vec2<i32>| {
        land.get_chunk_wpos(p).is_some_and(|chunk| {
            !chunk.is_underwater()
                && !chunk.river.is_ocean()
                && !chunk.river.is_lake()
                && !chunk.river.is_river()
                && !matches!(chunk.get_biome(), BiomeKind::Ocean | BiomeKind::Lake)
                && chunk.alt > CONFIG.sea_level + 8.0
        })
    };
    if !check(center) {
        return false;
    }
    (0..8).all(|i| {
        let angle = i as f32 * std::f32::consts::TAU / 8.0;
        check(
            center
                + Vec2::new(
                    (angle.cos() * radius as f32).round() as i32,
                    (angle.sin() * radius as f32).round() as i32,
                ),
        )
    })
}

#[allow(dead_code)]
fn _assert_plan_type(_: &OverworldPlan) {}
