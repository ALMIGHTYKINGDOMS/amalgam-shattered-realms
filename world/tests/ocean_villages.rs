use common::{
    generation::EntitySpawn,
    ocean_life,
    ocean_trench,
    ocean_villages,
    terrain::TerrainChunkSize,
    vol::RectVolSize,
};
use common::vol::ReadVol;
use vek::{Vec2, Vec3};
use veloren_world::{
    IndexOwned, World,
    sim::{DEFAULT_WORLD_MAP, DEFAULT_WORLD_SEED, FileOpts, WorldOpts},
};

fn generate_world() -> (World, IndexOwned) {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    World::generate(
        DEFAULT_WORLD_SEED,
        WorldOpts {
            seed_elements: true,
            world_file: FileOpts::LoadAsset(DEFAULT_WORLD_MAP.into()),
            calendar: None,
        },
        &pool,
        &|_| {},
    )
}

fn spawn_art_ids(supplement: &common::generation::ChunkSupplement) -> Vec<String> {
    let mut out = Vec::new();
    for spawn in &supplement.entity_spawns {
        match spawn {
            EntitySpawn::Entity(e) => {
                if let Some(id) = &e.overworld_art {
                    out.push(id.clone());
                }
            },
            EntitySpawn::Group(g) => {
                for e in g {
                    if let Some(id) = &e.overworld_art {
                        out.push(id.clone());
                    }
                }
            },
        }
    }
    out
}

#[test]
fn world_has_three_fishing_villages_with_workers_and_ocean_life() {
    let (world, index) = generate_world();
    let index_ref = index.as_index_ref();
    let villages = world.fishing_villages();
    assert_eq!(villages.len(), 3, "generated world has three fishing villages");
    for village in &villages {
        assert!(ocean_villages::village_by_id(village.village_id).is_some());
        assert_eq!(village.village_id, ocean_villages::villages()[village.village_index].id);
    }

    // Every village spawned its five named workers into the live terrain.
    let mut total_workers = 0;
    for village in &villages {
        let chunk_pos = village
            .wpos
            .map2(TerrainChunkSize::RECT_SIZE, |e, sz: u32| e.div_euclid(sz as i32));
        let mut found = std::collections::HashSet::new();
        for dx in -1..=1 {
            for dy in -1..=1 {
                if let Ok((_chunk, supplement)) =
                    world.generate_chunk(index_ref, chunk_pos + Vec2::new(dx, dy), None, || false, None)
                {
                    for id in spawn_art_ids(&supplement) {
                        if id.starts_with(village.village_id) {
                            found.insert(id);
                        }
                    }
                }
            }
        }
        let def = &ocean_villages::villages()[village.village_index];
        for worker in &def.workers {
            assert!(
                found.contains(&worker.id),
                "village {} should spawn worker {} ({})",
                village.name,
                worker.name,
                worker.id
            );
        }
        total_workers += found.len();
    }
    assert!(total_workers >= 15, "all named village workers spawn, got {total_workers}");

    // Ocean life is wired into ocean chunks so a swimmer meets fish, plants,
    // jellyfish or whales in the live world.
    let cities = world.ocean_cities();
    let mut life_seen = std::collections::HashSet::new();
    for city in &cities {
        for dx in -2..=2 {
            for dy in -2..=2 {
                if let Ok((_chunk, supplement)) =
                    world.generate_chunk(index_ref, city.chunk + Vec2::new(dx, dy), None, || false, None)
                {
                    for id in spawn_art_ids(&supplement) {
                        if ocean_life::life_def(&id).is_some() {
                            life_seen.insert(id);
                        }
                    }
                }
            }
        }
    }
    assert!(
        life_seen.len() >= 3,
        "ocean chunks near the sunken/abyssal cities should contain several ocean life species, got {life_seen:?}"
    );
    let kinds: Vec<_> = life_seen
        .iter()
        .filter_map(|id| ocean_life::life_def(id))
        .map(|d| d.kind.as_str())
        .collect();
    assert!(kinds.iter().any(|k| *k == "fish"), "fish should spawn in ocean chunks");
    assert!(kinds.iter().any(|k| *k == "plant"), "sea-floor plants should spawn in ocean chunks");

    // A deep trench chunk gets chimney/vent terrain blocks and trench-only life.
    let sea_level = veloren_world::config::CONFIG.sea_level as f32;
    let mut trench_found = None;
    for dx in -100..=100 {
        for dy in -100..=100 {
            let cp = cities
                .iter()
                .find(|c| c.city_id == "abyssal_city")
                .unwrap()
                .chunk
                + Vec2::new(dx, dy);
            let Some(sim_chunk) = world.sim().get(cp) else {
                continue;
            };
            let depth = (sea_level - sim_chunk.alt).max(0.0);
            if ocean_trench::trench_for_chunk(cp, depth, sim_chunk.temp).is_some() {
                trench_found = Some(cp);
                break;
            }
        }
        if trench_found.is_some() {
            break;
        }
    }
    let trench_chunk = trench_found.expect("world has a deep trench site near the abyssal city");
    let (chunk, supplement) = world
        .generate_chunk(index_ref, trench_chunk, None, || false, None)
        .expect("trench chunk generates");
    let mut glowing = 0usize;
    for z in chunk.get_min_z()..chunk.get_max_z() {
        for y in 0..TerrainChunkSize::RECT_SIZE.y as i32 {
            for x in 0..TerrainChunkSize::RECT_SIZE.x as i32 {
                if let Ok(block) = chunk.get(Vec3::new(x, y, z))
                    && block.kind() == common::terrain::BlockKind::GlowingRock
                {
                    glowing += 1;
                }
            }
        }
    }
    assert!(glowing > 0, "trench chunk should contain glowing vent and chimney blocks");
    let trench_ids = spawn_art_ids(&supplement);
    assert!(
        trench_ids
            .iter()
            .any(|id| ocean_trench::TRENCH_LIFE.contains(&id.as_str())),
        "trench chunk should spawn trench-only life, got {trench_ids:?}"
    );
}
