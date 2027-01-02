//! Heads-up end-to-end check for Hearthwake Reach (realm 1) on a fixed seed.
//!
//! Generates the world, checks the realm's blocks, crops, dishes, mobs, bosses
//! and drop tables, the planned villagers, the capital and the return portal,
//! then saves and reloads the realm state and the world map.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use common::{
    bosses::{
        BOSSES, REALM_HEARTHWAKE, boss_loot_items, boss_name_content, realm_by_id,
    },
    comp::{Content, Item},
    generation::{EntityInfo, EntitySpawn},
    lottery::LootSpec,
    realm_blocks,
    realm_hearthwake::world::{
        CAVE_BIOMES, HEARTHWAKE_PLACES, HEARTHWAKE_REALM_ID, HearthPlaceKind, LAND_BIOMES,
        SKY_ISLANDS, hearthwake_contains, hearthwake_surface_offset, realm,
    },
    realm_portals::{
        self, FrameAxis, PlayerPortalSave, PortalFrame, PortalUseOutcome, ReadBlockVol,
    },
    terrain::{Block, BlockKind, TerrainChunk},
    villagers::{
        PlaceKind, RealmStyle, Villager, VillagerJob, hearthwake_place_infos, plan_residents,
    },
    vol::ReadVol,
};
use vek::{Vec2, Vec3};
use veloren_world::{
    IndexOwned, IndexRef, World, land::Land,
    sim::{DEFAULT_WORLD_SEED, FileOpts, WorldOpts},
};

const CHUNK: i32 = 32;

fn generate_world(seed: u32, world_file: FileOpts) -> (World, IndexOwned) {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    World::generate(
        seed,
        WorldOpts {
            seed_elements: true,
            world_file,
            calendar: None,
        },
        &pool,
        &|_| {},
    )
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

fn plain_text(content: &Content) -> Option<&str> {
    match content {
        Content::Plain(text) => Some(text.as_str()),
        Content::WithFallback(_, fallback) => plain_text(fallback),
        _ => None,
    }
}

fn block_at(
    chunks: &HashMap<Vec2<i32>, (TerrainChunk, Vec<EntitySpawn>)>,
    wpos: Vec3<i32>,
) -> Option<Block> {
    let cp = wpos.xy().map(|e| e.div_euclid(CHUNK));
    let chunk = &chunks.get(&cp)?.0;
    let local = Vec3::new(
        wpos.x.rem_euclid(CHUNK),
        wpos.y.rem_euclid(CHUNK),
        wpos.z,
    );
    chunk.get(local).ok().copied()
}

fn chunk_block_signature(chunk: &TerrainChunk) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for z in chunk.get_min_z()..chunk.get_max_z() {
        for y in 0..CHUNK {
            for x in 0..CHUNK {
                if let Ok(block) = chunk.get(Vec3::new(x, y, z)) {
                    if block.is_air() {
                        continue;
                    }
                    (x, y, z).hash(&mut hasher);
                    format!("{:?}", block.kind()).hash(&mut hasher);
                    block.get_color().map(|c| (c.r, c.g, c.b)).hash(&mut hasher);
                }
            }
        }
    }
    hasher.finish()
}

#[derive(Default)]
struct TestVol {
    blocks: HashMap<Vec3<i32>, Block>,
}

impl ReadBlockVol for TestVol {
    fn block_at(&self, pos: Vec3<i32>) -> Block {
        self.blocks
            .get(&pos)
            .copied()
            .unwrap_or_else(Block::empty)
    }
}

fn build_frame(vol: &mut TestVol, realm_id: &str, origin: [i32; 3], width: i32, height: i32) {
    let frame = PortalFrame {
        realm: realm_id.to_owned(),
        axis: FrameAxis::X,
        origin,
        width,
        height,
    };
    assert_eq!(frame.origin, origin);
    let block = realm_portals::portal_frame_block(realm_id).unwrap();
    let [ox, oy, oz] = origin;
    for x in ox..ox + width {
        vol.blocks.insert(Vec3::new(x, oy, oz), block);
        vol.blocks
            .insert(Vec3::new(x, oy, oz + height - 1), block);
    }
    for z in oz + 1..oz + height - 1 {
        vol.blocks.insert(Vec3::new(ox, oy, z), block);
        vol.blocks
            .insert(Vec3::new(ox + width - 1, oy, z), block);
    }
    vol.blocks.insert(
        frame.keystone_pos(),
        realm_portals::keystone_block(realm_id).unwrap(),
    );
}

fn test_tmp_dir() -> PathBuf {
    // CARGO_TARGET_TMPDIR is set when the test is compiled, not at run time.
    let dir = option_env!("CARGO_TARGET_TMPDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/tmp"));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn temp_path(name: &str) -> PathBuf {
    test_tmp_dir().join(format!(
        "amalgam_hearthwake_wire_{}_{}",
        std::process::id(),
        name
    ))
}

/// Stable cache path shared between test runs, so the fixed-seed world is
/// generated once and reused from disk afterwards.
fn cached_world_path() -> PathBuf {
    test_tmp_dir().join("amalgam_hearthwake_wire_world.map")
}

#[test]
fn hearthwake_reach_wire_works_end_to_end_and_survives_save_reload() {
    let seed = DEFAULT_WORLD_SEED;
    // Reuse a cached fixed-seed world: generate it on the first run, load it
    // on later runs instead of regenerating the whole world each time.
    let map_path = cached_world_path();

    // ---- 1. Realm content tables: blocks, crops and dishes. ----
    let hw_realm = realm_by_id(HEARTHWAKE_REALM_ID).expect("Hearthwake realm row");
    assert_eq!(hw_realm.name, REALM_HEARTHWAKE);
    let content = realm_blocks::realm_content(HEARTHWAKE_REALM_ID)
        .expect("Hearthwake realm block content");
    assert_eq!(content.blocks.blocks.len(), 1048);
    assert_eq!(content.crops.crops.len(), 12);
    let dishes: usize = content
        .crops
        .crops
        .iter()
        .map(|crop| crop.dishes.len())
        .sum();
    assert_eq!(dishes, 48);
    assert!(
        realm_blocks::content_errors().is_empty(),
        "realm content errors: {:#?}",
        realm_blocks::content_errors()
    );
    let harvest_spots = realm_blocks::harvest_spots(HEARTHWAKE_REALM_ID);
    assert_eq!(harvest_spots.len(), 6);
    for spot in &harvest_spots {
        for block_id in &spot.blocks {
            assert!(
                common::realm_hearthwake::block_by_id(block_id).is_some(),
                "harvest spot block {block_id} missing"
            );
        }
    }

    // Only Hearthwake is playable. Every other realm stays coming soon,
    // including Cinderfall, which has block and crop data but no loading path.
    assert!(realm_portals::realm_has_content(HEARTHWAKE_REALM_ID));
    for realm_row in common::bosses::REALMS {
        if realm_row.id != HEARTHWAKE_REALM_ID {
            assert!(
                !realm_portals::realm_has_content(realm_row.id),
                "{} must stay coming soon",
                realm_row.id
            );
        }
    }

    // ---- 2. Generate the world and the Hearthwake chunks. ----
    // First run generates and saves the cached map; later runs load it from
    // disk directly, so the fixed-seed world is not regenerated every time.
    let world_file = if map_path.exists() {
        FileOpts::Load(map_path.clone())
    } else {
        FileOpts::Save(map_path.clone(), Default::default())
    };
    let (world, index) = generate_world(seed, world_file);
    let index_ref = index.as_index_ref();
    let mut chunks: HashMap<Vec2<i32>, (TerrainChunk, Vec<EntitySpawn>)> = HashMap::new();

    let hw_bosses: Vec<_> = BOSSES
        .iter()
        .filter(|boss| boss.realm == REALM_HEARTHWAKE)
        .collect();
    let hw_boss_ids: HashSet<&str> = hw_bosses.iter().map(|boss| boss.id).collect();
    let hw_mob_ids: HashSet<&str> = realm().mobs.iter().map(|mob| mob.id).collect();

    let mut sample_points: Vec<Vec2<i32>> = Vec::new();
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
        sample_points.push(Vec2::new(place.center[0], place.center[1] - 12));
        sample_points.push(Vec2::new(place.center[0] - 12, place.center[1] + 4));
        sample_points.push(Vec2::new(place.center[0] + 12, place.center[1] + 4));
        sample_points.push(Vec2::new(place.center[0], place.center[1] + 13));
    }
    for boss in &hw_bosses {
        sample_points.push(Vec2::new(boss.arena_pos[0], boss.arena_pos[1]));
    }
    for spot in &harvest_spots {
        sample_points.push(Vec2::new(spot.pos[0], spot.pos[1]));
    }
    sample_points.push(Vec2::new(hw_realm.center[0], hw_realm.center[1]));

    for point in &sample_points {
        generate_chunk(&world, index_ref, &mut chunks, *point);
    }

    // ---- 3. Blocks: every solid Hearthwake block is a realm block with a
    // Hearthwake drop item. ----
    let mut seen_mobs: HashSet<String> = HashSet::new();
    let mut seen_bosses: HashSet<String> = HashSet::new();
    let mut realm_block_count = 0usize;
    for (cp, (chunk, _)) in &chunks {
        let chunk_wpos2d = cp.map(|e| e * CHUNK);
        let (min_z, max_z) = (chunk.get_min_z(), chunk.get_max_z());
        for dy in 0..CHUNK {
            for dx in 0..CHUNK {
                let wpos2d = chunk_wpos2d + Vec2::new(dx, dy);
                if !hearthwake_contains(wpos2d) {
                    continue;
                }
                for z in min_z..max_z {
                    let Ok(block) = chunk.get(Vec3::new(dx, dy, z)) else {
                        continue;
                    };
                    if block.is_air() || block.kind() == BlockKind::Water || !block.is_solid() {
                        continue;
                    }
                    assert!(
                        matches!(
                            block.kind(),
                            BlockKind::RealmBlock | BlockKind::GlowingRealmBlock
                        ),
                        "foreign overworld block {:?} at {wpos2d:?} z={z}",
                        block.kind()
                    );
                    let drop = realm_blocks::mining_rule_for_block(*block)
                        .and_then(|rule| rule.drop)
                        .unwrap_or_else(|| panic!("unregistered realm block at {wpos2d:?} z={z}"));
                    assert!(
                        drop.starts_with("common.items.realm_blocks.hearthwake_reach."),
                        "foreign realm block item {drop}"
                    );
                    realm_block_count += 1;
                }
            }
        }
    }
    assert!(realm_block_count > 0, "Hearthwake placed no realm blocks");

    // ---- 4. Mobs, bosses and drop tables. ----
    for mob in realm().mobs {
        let art = common::overworld_art::resolve_mob_art(mob.id)
            .unwrap_or_else(|| panic!("realm mob {} has no own art", mob.id));
        assert!(
            art.model.contains("realm_mobs"),
            "realm mob {} resolves to overworld model {}",
            mob.id,
            art.model
        );
        let drops = common::bosses::realm_mob_drops(mob);
        assert!(!drops.is_empty(), "realm mob {} has no drop table", mob.id);
        for item in drops {
            assert!(
                Item::new_from_asset(item).is_ok(),
                "mob {} drops unknown item {item}",
                mob.id
            );
        }
    }
    assert!(!hw_bosses.is_empty());
    for boss in &hw_bosses {
        assert!(
            LootSpec::LootTable(boss.loot_table.to_owned())
                .to_items()
                .is_some(),
            "boss {} loot table {} does not load",
            boss.id,
            boss.loot_table
        );
        let items = boss_loot_items(boss);
        assert!(!items.is_empty(), "boss {} drops nothing", boss.id);
        for item in &items {
            let def = item.item_definition_id();
            let id = def.itemdef_id().expect("loot item has an asset id");
            assert!(Item::new_from_asset(id).is_ok(), "boss {} drops bad {id}", boss.id);
        }
        assert!(
            items.iter().any(|item| item.seam().is_some()),
            "boss {} drops no seamed reward",
            boss.id
        );
    }
    let ashen = hw_bosses
        .iter()
        .find(|boss| boss.id == "ashen_warden")
        .expect("Ashen Warden boss row");
    assert_eq!(
        ashen.shard_item,
        Some("common.items.boss_drops.realm_shard_ember")
    );
    assert!(boss_loot_items(ashen).iter().any(|item| {
        item.item_definition_id().itemdef_id()
            == Some("common.items.boss_drops.realm_shard_ember")
    }));

    for (_, (_, spawns)) in &chunks {
        let mut inspect = |entity: &EntityInfo| {
            if entity.special_entity.is_some() {
                return;
            }
            let name = entity.name.as_ref().and_then(plain_text);
            assert_ne!(
                name,
                Some("Hearthwake Villager"),
                "placeholder villager must not be spawned by world generation"
            );
            if let Some(name) = name {
                if let Some(boss) = hw_bosses.iter().find(|boss| {
                    plain_text(&boss_name_content(boss)).is_some_and(|bn| bn == name)
                }) {
                    if let Some(art) = entity.overworld_art.as_deref() {
                        assert!(hw_boss_ids.contains(art), "boss art {art} is not a realm boss");
                        seen_bosses.insert(art.to_owned());
                    } else {
                        seen_bosses.insert(boss.id.to_owned());
                    }
                    return;
                }
            }
            if let Some(art) = entity.overworld_art.as_deref() {
                if hw_boss_ids.contains(art) {
                    seen_bosses.insert(art.to_owned());
                    return;
                }
                if hw_mob_ids.contains(art) {
                    seen_mobs.insert(art.to_owned());
                    return;
                }
                panic!("foreign mob id {art} spawned in Hearthwake");
            }
            let name = name.unwrap_or("<unnamed>");
            panic!("foreign entity {name:?} spawned in Hearthwake");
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
    assert!(!seen_mobs.is_empty(), "Hearthwake spawned no realm mobs");
    for boss in &hw_bosses {
        // The Forge-Heart Warden is the tier 50 delve-end boss, not a wilds
        // spawn. Its lair is covered by the delve test.
        if boss.id == "forge_heart_warden" {
            continue;
        }
        assert!(
            seen_bosses.contains(boss.id),
            "Hearthwake spawned no boss {}",
            boss.id
        );
    }

    // ---- 5. Villagers: realm looks and jobs at village, town and capital. ----
    let land = Land::from_sim(world.sim());
    let place_infos = hearthwake_place_infos(|center| {
        land.get_surface_alt_approx(center).floor() as i32 + 1
    });
    assert_eq!(place_infos.len(), HEARTHWAKE_PLACES.len());
    assert_eq!(place_infos.len(), 3);
    let shirt = RealmStyle::Hearthwake.shirt_asset();
    assert!(Item::new_from_asset(shirt).is_ok(), "missing realm shirt {shirt}");
    let mut all_people: Vec<Villager> = Vec::new();
    for info in &place_infos {
        assert_eq!(info.realm, RealmStyle::Hearthwake);
        let people = plan_residents(info);
        assert!(people.len() >= 12, "{} has too few villagers", info.name);
        let mut jobs = HashSet::new();
        for person in &people {
            assert_eq!(person.realm, RealmStyle::Hearthwake);
            assert_eq!(person.place_name, info.name);
            jobs.insert(person.job);
            assert!(!person.name.is_empty());
            assert!(!person.voice.is_empty());
            let home = Vec2::new(person.home.x, person.home.y);
            let work = Vec2::new(person.work.x, person.work.y);
            let center = Vec2::new(info.center.x as f32, info.center.y as f32);
            assert!((home - center).magnitude() <= info.radius as f32 + 1.0);
            assert!((work - center).magnitude() <= info.radius as f32 + 1.0);
            assert_ne!(person.home, person.work);
            for offer in person.goods() {
                assert!(
                    Item::new_from_asset(offer.item).is_ok(),
                    "{} sells unknown item {}",
                    person.name,
                    offer.item
                );
            }
        }
        for job in [
            VillagerJob::Farmer,
            VillagerJob::Blacksmith,
            VillagerJob::Merchant,
            VillagerJob::Guard,
        ] {
            assert!(jobs.contains(&job), "{} has no {:?}", info.name, job);
        }
        all_people.extend(people);
    }
    let capital_info = place_infos
        .iter()
        .find(|info| info.kind == PlaceKind::Capital)
        .expect("Hearthwake capital place");
    let capital_people = plan_residents(capital_info);
    assert!(capital_people.len() >= 100);
    assert!(capital_people.iter().any(|p| p.job == VillagerJob::TownCrier));
    assert!(capital_people.iter().any(|p| p.job == VillagerJob::Priest));
    assert!(capital_people.iter().any(|p| p.job == VillagerJob::Hearthkeeper));
    assert_eq!(
        capital_people.iter().filter(|p| p.is_ruler()).count(),
        1,
        "capital has one Steward"
    );

    // Save and reload the villager roster.
    let villagers_path = temp_path("villagers.json");
    let _ = std::fs::remove_file(&villagers_path);
    let villagers_json = serde_json::to_string_pretty(&all_people).unwrap();
    std::fs::write(&villagers_path, &villagers_json).unwrap();
    let reloaded_people: Vec<Villager> =
        serde_json::from_str(&std::fs::read_to_string(&villagers_path).unwrap()).unwrap();
    assert_eq!(reloaded_people, all_people);

    // ---- 6. Capital: marker and realm-block palace and houses. ----
    assert_eq!(
        HEARTHWAKE_PLACES
            .iter()
            .filter(|place| place.kind == HearthPlaceKind::Capital)
            .count(),
        1,
        "capital must be placed once per realm"
    );
    let capital_def = HEARTHWAKE_PLACES
        .iter()
        .find(|place| place.kind == HearthPlaceKind::Capital)
        .expect("capital definition");
    let markers = common::realm_hearthwake::world::hearthwake_map_markers();
    assert!(markers.iter().any(|marker| {
        matches!(
            marker.label.as_ref(),
            Some(Content::Plain(text)) if text.as_str() == capital_def.name
        )
    }));
    let mut capital_drops: HashSet<String> = HashSet::new();
    let mut capital_blocks = 0usize;
    let cc = Vec2::new(capital_def.center[0], capital_def.center[1]);
    for dy in -capital_def.radius..=capital_def.radius {
        for dx in -capital_def.radius..=capital_def.radius {
            let wpos2 = cc + Vec2::new(dx, dy);
            for z in 0..200 {
                let Some(block) = block_at(&chunks, Vec3::new(wpos2.x, wpos2.y, z)) else {
                    continue;
                };
                if block.is_air() || !block.is_solid() {
                    continue;
                }
                if let Some(drop) =
                    realm_blocks::mining_rule_for_block(block).and_then(|rule| rule.drop)
                {
                    if drop.starts_with("common.items.realm_blocks.hearthwake_reach.") {
                        capital_blocks += 1;
                        capital_drops.insert(drop.rsplit('.').next().unwrap().to_owned());
                    }
                }
            }
        }
    }
    assert!(capital_blocks > 500, "capital has only {capital_blocks} realm blocks");
    for expected in [
        "hw_coast_stone_block_smooth",
        "hw_coast_stone_tile_polished",
        "hw_brick_roof_carved",
        "hw_decor_hearth_banner",
        "hw_decor_brick_hearth",
        "hw_decor_fused_basalt_shrine",
        "hw_decor_hearth_lamp_post",
        "hw_decor_oak_gate_frame",
        "hw_decor_hearth_floor_tile",
        "hw_copper_lantern_glowing",
    ] {
        assert!(
            capital_drops.contains(expected),
            "capital is missing {expected}; saw {capital_drops:?}"
        );
    }

    // ---- 7. Return portal and linked pair save/reload. ----
    let center = Vec2::new(hw_realm.center[0], hw_realm.center[1]);
    assert!(hearthwake_contains(center));
    let approx = land.get_surface_alt_approx(center).floor() as i32;
    let expected_surface = approx + 1 + hearthwake_surface_offset(center);
    let mut ground_z = expected_surface;
    for probe in (expected_surface - 8..=expected_surface + 8).rev() {
        let local = Vec3::new(
            center.x.rem_euclid(CHUNK),
            center.y.rem_euclid(CHUNK),
            probe,
        );
        let cp = center.map(|e| e.div_euclid(CHUNK));
        if let Some((chunk, _)) = chunks.get(&cp) {
            if let Ok(block) = chunk.get(local)
                && block.is_solid()
            {
                ground_z = probe + 1;
                break;
            }
        }
    }
    let exit = Vec3::new(center.x as f32 + 0.5, center.y as f32 + 0.5, ground_z as f32);
    let below = block_at(&chunks, Vec3::new(center.x, center.y, ground_z - 1))
        .expect("return portal ground block");
    assert!(below.is_solid(), "return portal ground is not solid");
    for dz in 0..2 {
        let above = block_at(&chunks, Vec3::new(center.x, center.y, ground_z + dz))
            .expect("return portal air block");
        assert!(above.is_air(), "return portal spot is blocked at z={}", ground_z + dz);
    }

    let mut vol = TestVol::default();
    build_frame(&mut vol, HEARTHWAKE_REALM_ID, [10, 5, 10], 4, 4);
    let mut inv = common::comp::Inventory::with_empty();
    inv.push(Item::new_from_asset_expect(
        "common.items.boss_drops.realm_shard_ember",
    ))
    .unwrap();
    let outcome = realm_portals::use_portal_at(&vol, Vec3::new(10, 5, 10), &mut inv, exit);
    let PortalUseOutcome::Opened { record, message } = outcome else {
        panic!("Hearthwake portal must open, got {outcome:?}");
    };
    assert!(message.contains("opens"));
    assert!(record.open);
    assert_eq!(record.realm, HEARTHWAKE_REALM_ID);
    assert_eq!(record.exit, [exit.x, exit.y, exit.z]);
    assert!(!realm_portals::inventory_has_shard(
        &inv,
        "common.items.boss_drops.realm_shard_ember"
    ));
    // The return portal sits on walkable ground inside Hearthwake.
    assert!(hearthwake_contains(Vec2::new(
        record.exit[0].floor() as i32,
        record.exit[1].floor() as i32
    )));
    let save = PlayerPortalSave {
        portals: vec![record.clone()],
    };
    let portal_path = temp_path("portals.json");
    let _ = std::fs::remove_file(&portal_path);
    std::fs::write(&portal_path, serde_json::to_string_pretty(&save).unwrap()).unwrap();
    let reloaded_save: PlayerPortalSave =
        serde_json::from_str(&std::fs::read_to_string(&portal_path).unwrap()).unwrap();
    assert_eq!(reloaded_save, save);
    let pair = reloaded_save.portals.first().unwrap();
    assert_eq!(pair.realm, HEARTHWAKE_REALM_ID);
    assert_eq!(pair.entry, record.entry);
    assert_eq!(pair.exit, record.exit);
    assert_eq!(pair.frame.realm, HEARTHWAKE_REALM_ID);

    // Another realm frame stays locked even with its shard.
    let mut locked_vol = TestVol::default();
    build_frame(&mut locked_vol, "cinderfall_marches", [10, 5, 10], 4, 4);
    let mut locked_inv = common::comp::Inventory::with_empty();
    locked_inv
        .push(Item::new_from_asset_expect(
            "common.items.boss_drops.realm_shard_cinder",
        ))
        .unwrap();
    let locked = realm_portals::use_portal_at(
        &locked_vol,
        Vec3::new(10, 5, 10),
        &mut locked_inv,
        Vec3::new(224.5, 160.5, 70.0),
    );
    match locked {
        PortalUseOutcome::Locked { realm: locked_realm, message } => {
            assert_eq!(locked_realm, "cinderfall_marches");
            assert!(message.contains("Coming soon"), "message was {message}");
        }
        other => panic!("unfinished realm must stay locked: {other:?}"),
    }
    assert!(realm_portals::inventory_has_shard(
        &locked_inv,
        "common.items.boss_drops.realm_shard_cinder"
    ));

    // ---- 8. World map save and reload keeps the same Hearthwake terrain. ----
    let capital_cp = Vec2::new(capital_def.center[0], capital_def.center[1])
        .map(|e| e.div_euclid(CHUNK));
    let center_cp = center.map(|e| e.div_euclid(CHUNK));
    let before_capital = chunk_block_signature(&chunks.get(&capital_cp).unwrap().0);
    let before_center = chunk_block_signature(&chunks.get(&center_cp).unwrap().0);
    let before_places = world.overworld_places().clone();

    assert!(map_path.exists(), "world map was not saved");
    let (reloaded_world, reloaded_index) =
        generate_world(seed, FileOpts::Load(map_path.clone()));
    let reloaded_index_ref = reloaded_index.as_index_ref();
    let mut reloaded_chunks: HashMap<Vec2<i32>, (TerrainChunk, Vec<EntitySpawn>)> = HashMap::new();
    generate_chunk(&reloaded_world, reloaded_index_ref, &mut reloaded_chunks, cc);
    generate_chunk(
        &reloaded_world,
        reloaded_index_ref,
        &mut reloaded_chunks,
        center,
    );
    let after_capital = chunk_block_signature(&reloaded_chunks.get(&capital_cp).unwrap().0);
    let after_center = chunk_block_signature(&reloaded_chunks.get(&center_cp).unwrap().0);
    assert_eq!(before_capital, after_capital, "capital chunk changed after reload");
    assert_eq!(before_center, after_center, "forest return chunk changed after reload");
    assert_eq!(before_places, reloaded_world.overworld_places().clone());

    // Keep the cached world map for the next run; remove only the small
    // per-process save files.
    let _ = std::fs::remove_file(&villagers_path);
    let _ = std::fs::remove_file(&portal_path);
}
