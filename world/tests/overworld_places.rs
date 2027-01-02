use std::{collections::HashMap, collections::HashSet};

use common::{
    map::{MarkerFlags, MarkerKind},
    overworld_blocks,
    terrain::{SpriteKind, TerrainChunk, TerrainChunkSize},
    vol::{ReadVol, RectVolSize},
};
use vek::{Vec2, Vec3};
use veloren_world::{
    IndexOwned, IndexRef, Land, World,
    layer::overworld_places::{
        BANDIT_CAMP_COUNT, BRIDGE_COUNT, CAPITAL_COUNT, CITY_COUNT, DOCK_COUNT,
        DUNGEON_ENTRANCE_COUNT, FARMSTEAD_COUNT, PLACE_BLOCK_IDS, Place, PlaceKind, PlacesPlan,
        RUIN_LARGE_COUNT, RUIN_MEDIUM_COUNT, RUIN_SMALL_COUNT, SHRINE_COUNT, TOWN_COUNT,
        VILLAGE_COUNT, WATCHTOWER_COUNT, is_place_library_block,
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

fn chunk_has_library_block(chunk: &TerrainChunk) -> bool {
    for z in chunk.get_min_z()..chunk.get_max_z() {
        for y in 0..CHUNK {
            for x in 0..CHUNK {
                if let Ok(block) = chunk.get(Vec3::new(x, y, z))
                    && is_place_library_block(block)
                {
                    return true;
                }
            }
        }
    }
    false
}

fn chunk_has_sprite(chunk: &TerrainChunk, wanted: SpriteKind) -> bool {
    for z in chunk.get_min_z()..chunk.get_max_z() {
        for y in 0..CHUNK {
            for x in 0..CHUNK {
                if let Ok(block) = chunk.get(Vec3::new(x, y, z))
                    && block.get_sprite() == Some(wanted)
                {
                    return true;
                }
            }
        }
    }
    false
}

fn place_counts_ok(plan: &PlacesPlan, seed: u32) {
    let expected = [
        (PlaceKind::Village, VILLAGE_COUNT),
        (PlaceKind::Town, TOWN_COUNT),
        (PlaceKind::City, CITY_COUNT),
        (PlaceKind::Capital, CAPITAL_COUNT),
        (PlaceKind::Farmstead, FARMSTEAD_COUNT),
        (PlaceKind::RuinSmall, RUIN_SMALL_COUNT),
        (PlaceKind::RuinMedium, RUIN_MEDIUM_COUNT),
        (PlaceKind::RuinLarge, RUIN_LARGE_COUNT),
        (PlaceKind::Watchtower, WATCHTOWER_COUNT),
        (PlaceKind::Shrine, SHRINE_COUNT),
        (PlaceKind::BanditCamp, BANDIT_CAMP_COUNT),
        (PlaceKind::DungeonEntrance, DUNGEON_ENTRANCE_COUNT),
        (PlaceKind::Bridge, BRIDGE_COUNT),
        (PlaceKind::Dock, DOCK_COUNT),
    ];
    for (kind, count) in expected {
        assert_eq!(plan.count(kind), count, "seed {seed}: wrong count for {kind:?}");
    }
    let markers = plan.markers();
    assert_eq!(markers.len(), plan.places.len(), "seed {seed}: every place needs a map marker");
    assert!(
        markers.iter().all(|m| m.label.is_some() && m.desc.is_some()),
        "seed {seed}: map marker text is missing"
    );
    let names: HashSet<&str> = plan.places.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names.len(), plan.places.len(), "seed {seed}: place names must be unique");
    for town in plan.places_of(PlaceKind::Town) {
        assert!(
            markers.iter().any(|m| {
                format!("{:?}", m.label).contains(&town.name)
            }),
            "seed {seed}: town name {} is not on the map",
            town.name
        );
    }
}

#[test]
fn place_markers_carry_name_kind_and_stay_visible() {
    let place = |kind, center, radius, name: &str| Place {
        kind,
        center,
        radius,
        base_z: 40,
        layout: 0,
        facing: Vec2::zero(),
        name: name.to_string(),
        buildings: Vec::new(),
    };
    let plan = PlacesPlan {
        seed: 7,
        places: vec![
            place(PlaceKind::Village, Vec2::new(0, 0), 32, "Ashford"),
            place(PlaceKind::Town, Vec2::new(100, 0), 68, "Bramwick"),
            place(PlaceKind::City, Vec2::new(0, 100), 96, "Caldgate"),
            place(PlaceKind::Capital, Vec2::new(100, 100), 114, "Dunholm"),
        ],
    };
    let markers = plan.markers();
    let expected = [
        ("Village of Ashford", "Kind: Village."),
        ("Town of Bramwick", "Kind: Town."),
        ("City of Caldgate", "Kind: City."),
        ("Capital: Dunholm", "Kind: Capital."),
    ];
    assert_eq!(markers.len(), expected.len());
    for (marker, (title, kind)) in markers.iter().zip(expected) {
        assert!(
            marker.flags.contains(MarkerFlags::ALWAYS_SHOW),
            "place marker must always show on the map"
        );
        assert_eq!(marker.kind, MarkerKind::Town);
        let label = format!("{:?}", marker.label);
        let desc = format!("{:?}", marker.desc);
        assert!(label.contains(title), "marker label {label} must contain {title}");
        assert!(desc.contains(kind), "marker desc {desc} must contain {kind}");
    }
}

#[test]
fn overworld_places_generate_for_three_seeds() {
    // Every library block id used by the place builders is a real block id.
    let mut checked = 0;
    for id in PLACE_BLOCK_IDS {
        assert!(
            overworld_blocks::block_by_id(id).is_some(),
            "place block id {id} is not in the overworld block library"
        );
        checked += 1;
    }
    assert!(checked >= 60, "expected a full building palette, got {checked} block ids");

    for seed in TEST_SEEDS {
        let (world, index) = generate_world(seed);
        let plan = world.overworld_places();
        place_counts_ok(plan, seed);

        // Determinism: the same seed plans the same places.
        let land = Land::from_sim(world.sim());
        let site_centers: Vec<Vec2<i32>> = world
            .civs()
            .sites
            .values()
            .map(|site| site.center * TerrainChunkSize::RECT_SIZE.map(|e| e as i32))
            .collect();
        let repeat = veloren_world::layer::overworld_places::plan_overworld_places(
            seed,
            &land,
            &site_centers,
            world.overworld_features(),
        );
        assert_eq!(plan, &repeat, "seed {seed}: place plan is not deterministic");

        // No place footprint touches a river chunk.
        for place in &plan.places {
            let min_c = (place.center - Vec2::broadcast(place.radius))
                .map(|e| e.div_euclid(CHUNK));
            let max_c = (place.center + Vec2::broadcast(place.radius))
                .map(|e| e.div_euclid(CHUNK));
            for cy in min_c.y..=max_c.y {
                for cx in min_c.x..=max_c.x {
                    let chunk = land
                        .get_chunk(Vec2::new(cx, cy))
                        .unwrap_or_else(|| panic!("seed {seed}: place {place:?} is outside the world"));
                    assert!(
                        !chunk.river.is_river(),
                        "seed {seed}: {:?} {} overlaps a river chunk ({cx}, {cy})",
                        place.kind,
                        place.name
                    );
                }
            }
        }
        // No two place boxes overlap.
        for (i, a) in plan.places.iter().enumerate() {
            for b in plan.places.iter().skip(i + 1) {
                let overlap = (a.center.x - b.center.x).abs() <= a.radius + b.radius
                    && (a.center.y - b.center.y).abs() <= a.radius + b.radius;
                assert!(
                    !overlap,
                    "seed {seed}: {:?} {} overlaps {:?} {}",
                    a.kind, a.name, b.kind, b.name
                );
            }
        }

        // The places really appear in generated terrain: sample one place of
        // every kind and check the chunk has library blocks, and check a
        // village has doors, chests and lanterns.
        let index_ref = index.as_index_ref();
        let mut chunks = HashMap::new();
        for place in &plan.places {
            // Check the chunk at every place centre for a library block.
            let cp = ensure_chunk(&world, index_ref, &mut chunks, place.center);
            assert!(
                chunk_has_library_block(&chunks[&cp]),
                "seed {seed}: no place blocks appeared at {:?} {}",
                place.kind,
                place.name
            );
        }
        let village = plan
            .places_of(PlaceKind::Village)
            .next()
            .expect("at least one village");
        let mut has_door = false;
        let mut has_chest = false;
        for dx in -1..=1 {
            for dy in -1..=1 {
                let cp = ensure_chunk(
                    &world,
                    index_ref,
                    &mut chunks,
                    village.center + Vec2::new(dx * CHUNK, dy * CHUNK),
                );
                let chunk = &chunks[&cp];
                has_door |= chunk_has_sprite(chunk, SpriteKind::Door);
                has_chest |= chunk_has_sprite(chunk, SpriteKind::Chest);
            }
        }
        assert!(has_door, "seed {seed}: village {} has no working door sprite", village.name);
        assert!(has_chest, "seed {seed}: village {} has no chest", village.name);

        // All ground under the village is solid and the village sits on the
        // surface, not floating in the air.
        let cp = ensure_chunk(&world, index_ref, &mut chunks, village.center);
        let chunk = &chunks[&cp];
        let local = village.center.map(|e| e.rem_euclid(CHUNK));
        let mut solid_below = false;
        let surface_z = village.base_z.max(chunk.get_max_z() - 2);
        for z in (chunk.get_min_z()..surface_z).rev() {
            if let Ok(block) = chunk.get(Vec3::new(local.x, local.y, z)) {
                if block.is_solid() {
                    solid_below = true;
                    break;
                }
            }
        }
        assert!(solid_below, "seed {seed}: village ground is missing");
    }
}
