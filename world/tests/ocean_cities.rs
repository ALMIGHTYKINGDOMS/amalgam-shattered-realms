use common::{
    generation::EntitySpawn,
    ocean,
    terrain::{SpriteKind, TerrainChunk, TerrainChunkSize},
    vol::{ReadVol, RectVolSize},
};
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

#[test]
fn world_has_sunken_and_abyssal_cities_at_the_right_depth_with_blocks_chests_and_guardian() {
    let (world, index) = generate_world();
    let index_ref = index.as_index_ref();
    let cities = world.ocean_cities();
    let sunken = cities
        .iter()
        .find(|city| city.city_id == "sunken_city")
        .expect("generated world has a sunken city on a coastal ocean floor");
    let abyssal = cities
        .iter()
        .find(|city| city.city_id == "abyssal_city")
        .expect("generated world has an abyssal city in the deep");
    assert_eq!(
        cities.iter().filter(|city| city.city_id == "sunken_city").count(),
        1
    );
    assert_eq!(
        cities.iter().filter(|city| city.city_id == "abyssal_city").count(),
        1
    );

    let sunken_depth = sunken.depth_below_sea.expect("sunken city has sea depth");
    let abyssal_depth = abyssal.depth_below_sea.expect("abyssal city has sea depth");
    assert!(
        (10.0..26.0).contains(&sunken_depth),
        "sunken city sits on a coastal floor, got {sunken_depth}"
    );
    assert!(abyssal_depth >= 26.0, "abyssal city sits deep, got {abyssal_depth}");
    assert!(abyssal_depth > sunken_depth);

    let city_blocks = ["sunken_brick", "drowned_tile", "sanctum_stone"]
        .map(|id| ocean::block_for_id(id).expect("city block id"));
    for (city, expect_guardian) in [(sunken, false), (abyssal, true)] {
        let center_chunk = city
            .wpos
            .map(|e| e.div_euclid(TerrainChunkSize::RECT_SIZE.x as i32));
        let mut city_block_count = 0usize;
        let mut chests = 0usize;
        let mut guardian_spawns = 0usize;
        for dx in -1..=1 {
            for dy in -1..=1 {
                let cp = center_chunk + Vec2::new(dx, dy);
                let (chunk, supplement) = world
                    .generate_chunk(index_ref, cp, None, || false, None)
                    .expect("chunk generation should not stop");
                city_block_count += count_blocks(&chunk, |block| city_blocks.contains(&block));
                chests += count_blocks(&chunk, |block| {
                    block.get_sprite() == Some(SpriteKind::CoralChest)
                });
                guardian_spawns += supplement
                    .entity_spawns
                    .iter()
                    .filter_map(|spawn| match spawn {
                        EntitySpawn::Entity(info) => Some(&**info),
                        EntitySpawn::Group(group) => group.first(),
                    })
                    .filter(|info| info.overworld_art.as_deref() == Some("leviathan"))
                    .count();
            }
        }
        assert!(
            city_block_count > 200,
            "{} should place real city blocks into terrain, found {city_block_count}",
            city.city_id
        );
        assert!(chests > 0, "{} should place loot chests", city.city_id);
        if expect_guardian {
            assert!(
                guardian_spawns > 0,
                "abyssal city should place a Leviathan guardian spawn"
            );
        }
    }
}

fn count_blocks(chunk: &TerrainChunk, mut pred: impl FnMut(common::terrain::Block) -> bool) -> usize {
    let mut count = 0;
    for z in chunk.get_min_z()..chunk.get_max_z() {
        for y in 0..TerrainChunkSize::RECT_SIZE.y as i32 {
            for x in 0..TerrainChunkSize::RECT_SIZE.x as i32 {
                if let Ok(block) = chunk.get(Vec3::new(x, y, z))
                    && pred(*block)
                {
                    count += 1;
                }
            }
        }
    }
    count
}
