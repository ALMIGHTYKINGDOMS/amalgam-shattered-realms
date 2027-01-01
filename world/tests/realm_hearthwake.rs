//! Headless generation check for Hearthwake Reach (realm 1).
//!
//! Generates the world with three seeds and checks that Hearthwake places its
//! own realm blocks, spawns its own realm mobs and bosses, and never uses a
//! block or mob id that belongs to another realm or the overworld.

use std::collections::{HashMap, HashSet};

use common::{
    bosses::{
        BOSSES, REALM_HEARTHWAKE, boss_name_content, realm_by_id,
    },
    comp::Content,
    generation::{EntityInfo, EntitySpawn},
    mob_scaling::{boss_level, mob_level, region_id_for_position},
    realm_blocks,
    realm_hearthwake::world::{
        CAVE_BIOMES, HEARTHWAKE_LAND_BIOME_COUNT, HEARTHWAKE_PLACES, HEARTHWAKE_REALM_ID,
        HEARTHWAKE_SKY_ISLAND_COUNT, LAND_BIOMES, SKY_ISLANDS, hearthwake_contains,
    },
    terrain::{BlockKind, TerrainChunk},
    vol::ReadVol,
};
use vek::{Vec2, Vec3};
use veloren_world::{
    IndexOwned, IndexRef, World,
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

fn plain_text(content: &Content) -> Option<&str> {
    match content {
        Content::Plain(text) => Some(text.as_str()),
        Content::WithFallback(_, fallback) => plain_text(fallback),
        _ => None,
    }
}

fn generate_chunk(
    world: &World,
    index: IndexRef,
    chunks: &mut HashMap<Vec2<i32>, (TerrainChunk, Vec<EntitySpawn>)>,
    wpos2d: Vec2<i32>,
) -> Vec2<i32> {
    let cp = wpos2d.map(|e| e.div_euclid(CHUNK));
    chunks.entry(cp).or_insert_with(|| {
        let (chunk, supplement) = world
            .generate_chunk(index, cp, None, || false, None)
            .expect("chunk generation should not stop");
        (chunk, supplement.entity_spawns)
    });
    cp
}

#[test]
fn hearthwake_realm_generates_own_blocks_mobs_and_bosses_for_three_seeds() {
    let realm = realm_by_id(HEARTHWAKE_REALM_ID).expect("Hearthwake realm row");
    assert!(realm.biome_radius > 0, "Hearthwake must be a scaling region");
    assert_eq!(region_id_for_position(Vec2::new(104.0, 96.0)), HEARTHWAKE_REALM_ID);

    let base_level = mob_level(HEARTHWAKE_REALM_ID, 0.0, 0.0, 1, false);
    let far_level = mob_level(HEARTHWAKE_REALM_ID, 900.0, 0.0, 1, false);
    assert_eq!(base_level, realm.tier);
    assert!(far_level > base_level, "realm mob level must rise with distance");

    let hw_bosses: Vec<_> = BOSSES
        .iter()
        .filter(|boss| boss.realm == REALM_HEARTHWAKE)
        .collect();
    assert!(!hw_bosses.is_empty());
    for boss in &hw_bosses {
        let level = boss_level(boss, HEARTHWAKE_REALM_ID, 900.0, 0.0, 1, false);
        assert!(
            level >= boss.level,
            "boss {} fell below minimum {}",
            boss.id,
            boss.level
        );
    }

    let content = realm_blocks::realm_content(HEARTHWAKE_REALM_ID)
        .expect("Hearthwake realm blocks");
    assert_eq!(content.blocks.blocks.len(), 1048);
    assert_eq!(content.crops.crops.len(), 12);
    let dishes: usize = content.crops.crops.iter().map(|crop| crop.dishes.len()).sum();
    assert_eq!(dishes, 48);
    assert_eq!(LAND_BIOMES.len(), HEARTHWAKE_LAND_BIOME_COUNT);
    assert_eq!(SKY_ISLANDS.len(), HEARTHWAKE_SKY_ISLAND_COUNT);
    assert_eq!(CAVE_BIOMES.len(), 5);

    let hw_mob_ids: HashSet<&str> = realm.mobs.iter().map(|mob| mob.id).collect();
    let hw_boss_ids: HashSet<&str> = hw_bosses.iter().map(|boss| boss.id).collect();
    for mob in realm.mobs {
        let art = common::overworld_art::resolve_mob_art(mob.id)
            .unwrap_or_else(|| panic!("realm mob {} has no own art", mob.id));
        assert!(
            art.model.contains("realm_mobs"),
            "realm mob {} resolves to overworld model {}",
            mob.id,
            art.model
        );
    }

    for seed in TEST_SEEDS {
        let (world, index) = generate_world(seed);
        let index_ref = index.as_index_ref();
        let mut chunks: HashMap<Vec2<i32>, (TerrainChunk, Vec<EntitySpawn>)> = HashMap::new();

        let mut sample_points: Vec<Vec2<i32>> =
            Vec::new();
        for biome in LAND_BIOMES {
            sample_points.push(Vec2::new(biome.center[0], biome.center[1]));
        }
        for island in SKY_ISLANDS {
            sample_points.push(Vec2::new(island.center[0], island.center[1]));
            sample_points.push(Vec2::new(island.forge_pos[0], island.forge_pos[1]));
        }
        for cave in CAVE_BIOMES {
            sample_points.push(Vec2::new(cave.center[0], cave.center[1]));
            sample_points.push(Vec2::new(cave.entrance_pos[0], cave.entrance_pos[1]));
        }
        for place in HEARTHWAKE_PLACES {
            sample_points.push(Vec2::new(place.center[0], place.center[1]));
        }
        for boss in &hw_bosses {
            sample_points.push(Vec2::new(boss.arena_pos[0], boss.arena_pos[1]));
        }
        for spot in realm_blocks::harvest_spots(HEARTHWAKE_REALM_ID) {
            sample_points.push(Vec2::new(spot.pos[0], spot.pos[1]));
        }

        for point in &sample_points {
            generate_chunk(&world, index_ref, &mut chunks, *point);
        }

        let mut seen_mobs: HashSet<String> = HashSet::new();
        let mut seen_bosses: HashSet<String> = HashSet::new();
        let mut seen_villagers = 0usize;

        // Every chunk must place Hearthwake realm blocks and no foreign blocks.
        for (cp, (chunk, _)) in &chunks {
            let chunk_wpos2d = cp.map(|e| e * CHUNK);
            let mut realm_block_count = 0usize;
            let mut inside_cols = 0usize;
            let mut solid_seen = 0usize;
            let (min_z, max_z) = (chunk.get_min_z(), chunk.get_max_z());
            for dy in 0..CHUNK {
                for dx in 0..CHUNK {
                    let wpos2d = chunk_wpos2d + Vec2::new(dx, dy);
                    if !hearthwake_contains(wpos2d) {
                        continue;
                    }
                    inside_cols += 1;
                    for z in min_z..max_z {
                        let Ok(block) = chunk.get(Vec3::new(dx, dy, z)) else {
                            continue;
                        };
                        if block.is_air() || block.kind() == BlockKind::Water {
                            continue;
                        }
                        if !block.is_solid() {
                            continue;
                        }
                        solid_seen += 1;
                        assert!(
                            matches!(
                                block.kind(),
                                BlockKind::RealmBlock | BlockKind::GlowingRealmBlock
                            ),
                            "seed {seed}: overworld block {:?} at {wpos2d:?} z={z}",
                            block.kind()
                        );
                        let drop = realm_blocks::mining_rule_for_block(*block)
                            .and_then(|rule| rule.drop)
                            .unwrap_or_else(|| {
                                panic!(
                                    "seed {seed}: unregistered realm block {:?} at {wpos2d:?} z={z}",
                                    block
                                )
                            });
                        assert!(
                            drop.starts_with("common.items.realm_blocks.hearthwake_reach."),
                            "seed {seed}: foreign realm block item {drop} at {wpos2d:?} z={z}"
                        );
                        realm_block_count += 1;
                    }
                }
            }
            assert!(
                realm_block_count > 0,
                "seed {seed}: chunk {cp:?} wpos {chunk_wpos2d:?} z {min_z}..{max_z} inside_cols {inside_cols} solid_seen {solid_seen} placed no Hearthwake blocks"
            );
        }

        // Entity spawns must be only Hearthwake realm mobs, realm bosses, or
        // Hearthwake villagers using realm models. Special portals are allowed.
        for (cp, (_, spawns)) in &chunks {
            let mut inspect = |entity: &EntityInfo| {
                if entity.special_entity.is_some() {
                    return;
                }
                if let Some(name) = entity.name.as_ref().and_then(plain_text) {
                    if name == "Hearthwake Villager" {
                        seen_villagers += 1;
                        return;
                    }
                    if hw_bosses
                        .iter()
                        .any(|boss| plain_text(&boss_name_content(boss)).is_some_and(|bn| bn == name))
                    {
                        if let Some(art) = entity.overworld_art.as_deref() {
                            assert!(
                                hw_boss_ids.contains(art),
                                "seed {seed}: boss {name:?} has foreign art id {art}"
                            );
                            seen_bosses.insert(art.to_owned());
                        }
                        return;
                    }
                }
                if let Some(art) = entity.overworld_art.as_deref() {
                    if hw_mob_ids.contains(art) {
                        seen_mobs.insert(art.to_owned());
                        return;
                    }
                    if hw_boss_ids.contains(art) {
                        seen_bosses.insert(art.to_owned());
                        return;
                    }
                    panic!(
                        "seed {seed}: foreign mob id {art} in Hearthwake chunk {cp:?} at {:?}",
                        entity.pos
                    );
                }
                let name = entity
                    .name
                    .as_ref()
                    .and_then(plain_text)
                    .unwrap_or("<unnamed>");
                panic!(
                    "seed {seed}: foreign entity {name:?} in Hearthwake chunk {cp:?} at {:?}",
                    entity.pos
                );
            };
            for spawn in spawns {
                match spawn {
                    EntitySpawn::Entity(entity) => inspect(entity),
                    EntitySpawn::Group(group) => {
                        for entity in group {
                            inspect(entity);
                        }
                    }
                }
            }
        }

        assert!(
            !seen_mobs.is_empty(),
            "seed {seed}: Hearthwake spawned no realm mobs"
        );
        for boss in &hw_bosses {
            assert!(
                seen_bosses.contains(boss.id)
                    || chunks.values().any(|(_, spawns)| {
                        spawns.iter().any(|spawn| {
                            let mut found = false;
                            let mut check = |entity: &EntityInfo| {
                                if entity.name.as_ref().is_some_and(|name| {
                                    boss_for_name_content(name, boss.name)
                                }) {
                                    found = true;
                                }
                            };
                            match spawn {
                                EntitySpawn::Entity(entity) => check(entity),
                                EntitySpawn::Group(group) => {
                                    for entity in group {
                                        check(entity);
                                    }
                                }
                            }
                            found
                        })
                    }),
                "seed {seed}: missing Hearthwake boss {}",
                boss.id
            );
        }
        assert!(
            seen_villagers > 0,
            "seed {seed}: Hearthwake places spawned no realm villagers"
        );
    }
}

fn boss_for_name_content(content: &Content, expected: &str) -> bool {
    plain_text(content).is_some_and(|name| name == expected)
}
