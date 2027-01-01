use std::{collections::HashSet, path::Path};

use common::{
    comp::Content,
    delves::{
        DUNGEON_FLOOR_HEIGHT, DUNGEON_MINI_BOSS_EVERY, DUNGEON_ROOMS_MAX, DUNGEON_ROOMS_MIN,
        DungeonSize, delve_for_realm, dungeon_depth_scaling, dungeon_floor, dungeon_loot_scaling,
        dungeon_loot_tier,
    },
    realm_blocks,
    terrain::{Block, BlockKind, SpriteKind},
};
use vek::{Vec2, Vec3};
use veloren_world::{
    layer::dungeons::{
        DUNGEON_COUNT, DungeonDiscovery, DungeonFloorLoader, DungeonSpawnKind, FOOTPRINT_MAX,
        FOOTPRINT_MIN, ROOM_AIR_HEIGHT, RoomPurpose, dungeon_floor_layout, dungeon_palette,
        dungeon_size_label, floor_block_map, plan_dungeons,
    },
    sim::DEFAULT_WORLD_SEED,
};

const TEST_SEEDS: [u32; 3] = [DEFAULT_WORLD_SEED, 20_261_231, 987_654_321];
const SPAWN: Vec2<i32> = Vec2::new(1024, 1024);
const SURFACE_Z: i32 = 200;

fn asset_path(table: &str) -> std::path::PathBuf {
    let rest = table
        .strip_prefix("common.loot_tables.")
        .expect("loot table id should use common.loot_tables");
    let mut path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/common/loot_tables");
    let parts: Vec<&str> = rest.split('.').collect();
    for (i, part) in parts.iter().enumerate() {
        if i + 1 == parts.len() {
            path = path.join(format!("{part}.ron"));
        } else {
            path = path.join(part);
        }
    }
    path
}

fn plan_signature(plan: &veloren_world::layer::dungeons::DungeonPlan) -> Vec<String> {
    plan.dungeons
        .iter()
        .map(|d| {
            format!(
                "{}:{}:{}:{}:{}:{}",
                d.def.id,
                d.def.floors,
                d.origin.x,
                d.origin.y,
                d.entrance_pos.x,
                d.entrance_pos.y
            )
        })
        .collect()
}

fn aabbs_overlap(a: (Vec2<i32>, Vec2<i32>), b: (Vec2<i32>, Vec2<i32>)) -> bool {
    a.0.x < b.1.x && a.1.x > b.0.x && a.0.y < b.1.y && a.1.y > b.0.y
}

#[test]
fn ten_dungeons_three_seeds_every_floor_is_a_real_room_with_stairs_chest_light_and_boss() {
    let mut total_dungeons = 0;
    let mut total_floors_checked = 0;

    for seed in TEST_SEEDS {
        let plan = plan_dungeons(seed, SPAWN);
        let plan_again = plan_dungeons(seed, SPAWN);
        assert_eq!(
            plan_signature(&plan),
            plan_signature(&plan_again),
            "seed {seed} plan should be deterministic"
        );
        assert_eq!(plan.dungeons.len(), DUNGEON_COUNT, "ten dungeons per seed");

        let mut realms = HashSet::new();
        let mut origins = Vec::new();
        let mut floor_counts = HashSet::new();

        for instance in &plan.dungeons {
            total_dungeons += 1;
            assert!(realms.insert(instance.realm.name), "one dungeon per realm");
            assert_eq!(instance.def.realm, instance.realm.name);
            assert_eq!(instance.spawn_distance, {
                let site = instance.site_pos.map(f64::from);
                (site - SPAWN.map(f64::from)).magnitude() as f32
                    + instance.realm.tier as f32 * 2.0
            });

            let aabb = (instance.origin + FOOTPRINT_MIN, instance.origin + FOOTPRINT_MAX);
            for other in &origins {
                assert!(
                    !aabbs_overlap(aabb, *other),
                    "dungeon footprints must not overlap on seed {seed}"
                );
            }
            origins.push(aabb);

            let floors_in_dungeon = instance.total_floors();
            floor_counts.insert(floors_in_dungeon);
            assert!(
                [3, 10, 20, 50, 200].contains(&floors_in_dungeon),
                "{} should be a 3, 10, 20, 50 or 200 floor dungeon",
                instance.def.name
            );
            assert!(
                (instance.def.size.min_floors()..=instance.def.size.max_floors())
                    .contains(&floors_in_dungeon),
                "floor count must sit in its size band"
            );
            match floors_in_dungeon {
                3 => assert_eq!(instance.def.size, DungeonSize::Small),
                10 | 20 => assert_eq!(instance.def.size, DungeonSize::Medium),
                50 => assert_eq!(instance.def.size, DungeonSize::Large),
                200 => assert_eq!(instance.def.size, DungeonSize::Huge),
                _ => {}
            }
            if floors_in_dungeon > 20 {
                // The 50 and 200 floor sizes have their own tests below; do not
                // build the deep floors in this quick 3/10/20 floor pass.
                continue;
            }
            total_floors_checked += floors_in_dungeon;
            assert_eq!(instance.boss().realm, instance.realm.name);
            assert_eq!(instance.entrance_pos, instance.origin + Vec2::new(-14, 0));
            assert_eq!(
                delve_for_realm(instance.def.realm).map(|d| d.site_pos),
                Some([instance.site_pos.x, instance.site_pos.y]),
                "dungeon stays anchored to its realm delve site"
            );

            let palette = dungeon_palette(instance.def.realm);
            let generated_blocks = realm_blocks::realm_content(instance.realm.id).is_some();
            assert_ne!(palette.floor, palette.stone, "floor and walls must differ");
            assert_ne!(palette.stone, palette.glow, "glow must differ from stone");
            assert!(
                matches!(
                    palette.glow.kind(),
                    BlockKind::GlowingRealmBlock | BlockKind::GlowingRock
                ),
                "realm glow block must be a real light source"
            );
            if generated_blocks {
                assert!(matches!(palette.stone.kind(), BlockKind::RealmBlock));
            }

            for floor in 1..=floors_in_dungeon {
                let floor_def = dungeon_floor(&instance.def, floor).expect("floor in range");
                let layout = dungeon_floor_layout(instance, floor, SURFACE_Z)
                    .expect("floor layout in range");
                let floor_z = SURFACE_Z - DUNGEON_FLOOR_HEIGHT * floor as i32;
                assert_eq!(layout.floor_z, floor_z);
                assert!(
                    (DUNGEON_ROOMS_MIN..=DUNGEON_ROOMS_MAX).contains(&floor_def.rooms),
                    "{} floor {} room count {} out of range",
                    instance.def.name,
                    floor,
                    floor_def.rooms
                );
                assert_eq!(layout.rooms.len(), floor_def.rooms);
                assert_eq!(layout.rooms[0].purpose, RoomPurpose::Entrance);
                assert!(layout.rooms.iter().any(|room| room.purpose == RoomPurpose::Entrance));
                assert!(
                    layout
                        .rooms
                        .iter()
                        .all(|room| RoomPurpose::ALL.contains(&room.purpose))
                );
                if floor_def.is_boss_floor {
                    assert_eq!(
                        layout.rooms.last().unwrap().purpose,
                        RoomPurpose::BossGate,
                        "final floor ends in the boss gate"
                    );
                    assert!(layout.is_boss_floor);
                    assert!(layout.has_big_chest);
                    assert!(layout.big_chest_pos.is_some());
                } else {
                    assert!(!layout.has_big_chest);
                    assert!(layout.big_chest_pos.is_none());
                }
                assert!(
                    layout.doors.len() >= floor_def.rooms.saturating_sub(1),
                    "{} floor {} needs doorways",
                    instance.def.name,
                    floor
                );

                let blocks = floor_block_map(instance, floor, SURFACE_Z);
                assert!(!blocks.is_empty());

                // Every emitted solid block is a realm block, never overworld stone.
                let mut glow_count = 0usize;
                let mut chest_count = 0usize;
                for (pos, block) in &blocks {
                    if matches!(block.kind(), BlockKind::Air | BlockKind::Water) {
                        if block.get_sprite().is_some_and(|sprite| {
                            matches!(
                                sprite,
                                SpriteKind::DungeonChest0
                                    | SpriteKind::DungeonChest1
                                    | SpriteKind::DungeonChest2
                                    | SpriteKind::DungeonChest3
                                    | SpriteKind::DungeonChest4
                                    | SpriteKind::DungeonChest5
                            )
                        }) {
                            chest_count += 1;
                            assert_eq!(pos.z, floor_z + 1, "chests sit on the floor");
                        }
                        continue;
                    }
                    assert!(
                        palette.contains(*block),
                        "block {:?} at {:?} on {} floor {} is not from realm {} palette",
                        block,
                        pos,
                        instance.def.name,
                        floor,
                        instance.realm.name
                    );
                    if matches!(
                        block.kind(),
                        BlockKind::GlowingRealmBlock | BlockKind::GlowingRock
                    ) {
                        glow_count += 1;
                    }
                }
                assert!(glow_count >= floor_def.rooms, "every room needs light");
                assert!(chest_count >= floor_def.rooms, "every room has a chest");
                assert!(layout.light_positions.len() >= floor_def.rooms);
                assert!(!layout.spawns.is_empty());

                for room in &layout.rooms {
                    assert!(room.chest_table.starts_with("common.loot_tables."));
                    assert!(
                        asset_path(room.chest_table).is_file(),
                        "missing chest loot table {}",
                        room.chest_table
                    );
                    assert!(
                        room.chest_pos.x >= room.min.x
                            && room.chest_pos.x <= room.max.x
                            && room.chest_pos.y >= room.min.y
                            && room.chest_pos.y <= room.max.y,
                        "chest belongs inside its room"
                    );
                    let chest = blocks.get(&room.chest_pos).copied().expect("chest block");
                    assert!(chest.get_sprite().is_some(), "chest must be a chest sprite");

                    // Floor, ceiling and walls are real blocks across the room.
                    for x in room.min.x..=room.max.x {
                        for y in room.min.y..=room.max.y {
                            let floor_block = blocks
                                .get(&Vec3::new(x, y, floor_z))
                                .copied()
                                .expect("room floor");
                            assert!(floor_block.is_solid(), "room floor is solid");
                            assert!(
                                palette.contains(floor_block),
                                "room floor uses realm palette"
                            );
                            let ceil_block = blocks
                                .get(&Vec3::new(x, y, floor_z + 6))
                                .copied()
                                .expect("room ceiling");
                            assert!(ceil_block.is_solid(), "deep rooms must be roofed");
                            assert!(
                                palette.contains(ceil_block),
                                "room ceiling uses realm palette"
                            );
                            let air_block = blocks
                                .get(&Vec3::new(x, y, floor_z + 2))
                                .copied()
                                .unwrap_or_else(Block::empty);
                            assert!(
                                air_block.kind().is_air(),
                                "room interior at ({x},{y}) must be open air"
                            );
                        }
                    }
                    for h in 1..=ROOM_AIR_HEIGHT {
                        let probe = Vec3::new(room.center.x, room.center.y, floor_z + h);
                        let block = blocks.get(&probe).copied().unwrap_or_else(Block::empty);
                        assert!(block.is_air(), "room centre must be walkable");
                    }
                    let corner = Vec3::new(room.min.x - 1, room.min.y - 1, floor_z + 2);
                    assert!(
                        blocks.get(&corner).is_some_and(Block::is_solid),
                        "room needs corner walls"
                    );
                    let wall_solid = (room.min.x - 1..=room.max.x + 1)
                        .flat_map(|x| {
                            [
                                Vec3::new(x, room.min.y - 1, floor_z + 2),
                                Vec3::new(x, room.max.y + 1, floor_z + 2),
                            ]
                        })
                        .chain((room.min.y..=room.max.y).flat_map(|y| {
                            [
                                Vec3::new(room.min.x - 1, y, floor_z + 2),
                                Vec3::new(room.max.x + 1, y, floor_z + 2),
                            ]
                        }))
                        .filter(|pos| blocks.get(pos).is_some_and(Block::is_solid))
                        .count();
                    assert!(wall_solid > 20, "room needs real walls around it");

                    // Ceiling light casts light into the room.
                    let ceiling_light = Vec3::new(
                        room.center.x,
                        room.center.y,
                        floor_z + 6,
                    );
                    assert_eq!(
                        blocks.get(&ceiling_light).copied(),
                        Some(palette.glow),
                        "room ceiling light"
                    );
                }

                // Stairway down and way back up.
                assert_eq!(layout.stairs_up_blocks.len(), 13);
                assert_eq!(
                    layout.stairs_down_blocks.len(),
                    if floor == floors_in_dungeon { 0 } else { 13 }
                );
                for step in &layout.stairs_up_blocks {
                    assert_eq!(blocks.get(step).copied(), Some(palette.accent));
                }
                assert_eq!(
                    layout.stairs_up.z,
                    floor_z + DUNGEON_FLOOR_HEIGHT,
                    "floor has a way back up"
                );
                if floor < floors_in_dungeon {
                    assert_eq!(layout.stairs_down_blocks.len(), 13);
                    assert_eq!(layout.stairs_down_blocks[0].z, floor_z - DUNGEON_FLOOR_HEIGHT);
                    assert_eq!(layout.stairs_down_blocks[12].z, floor_z);
                    for step in &layout.stairs_down_blocks {
                        assert_eq!(blocks.get(step).copied(), Some(palette.accent));
                    }
                    assert!(layout.stairs_down.is_some());
                } else {
                    assert!(layout.stairs_down.is_none());
                }
                // Surface entrance is roofed so no deep shaft opens to the sky.
                if floor == 1 {
                    let roof = Vec3::new(
                        instance.entrance_pos.x,
                        instance.entrance_pos.y,
                        SURFACE_Z + 5,
                    );
                    assert!(
                        blocks.get(&roof).is_some_and(Block::is_solid),
                        "surface stairwell must be roofed"
                    );
                    let door = Vec3::new(
                        instance.entrance_pos.x + 3,
                        instance.entrance_pos.y,
                        SURFACE_Z + 2,
                    );
                    assert!(
                        blocks.get(&door).is_some_and(|b| b.kind().is_air()),
                        "entrance needs a doorway"
                    );
                }

                // Bosses: mini-boss guards every tenth floor and only those floors;
                // the final floor has that dungeon's boss and a big chest.
                let mini_bosses: Vec<_> = layout
                    .spawns
                    .iter()
                    .filter(|spawn| spawn.kind == DungeonSpawnKind::MiniBoss)
                    .collect();
                if floor % DUNGEON_MINI_BOSS_EVERY == 0 {
                    assert_eq!(mini_bosses.len(), 1, "mini-boss every tenth floor");
                    let mini = mini_bosses[0];
                    assert!(layout.has_mini_boss);
                    assert!(mini.loot_table.is_some());
                    assert!(asset_path(mini.loot_table.unwrap()).is_file());
                    assert_eq!(
                        mini.asset,
                        instance.mini_boss(floor).unwrap().entity_config
                    );
                } else {
                    assert!(mini_bosses.is_empty());
                    assert!(!layout.has_mini_boss);
                }
                let bosses: Vec<_> = layout
                    .spawns
                    .iter()
                    .filter(|spawn| spawn.kind == DungeonSpawnKind::Boss)
                    .collect();
                if floor == floors_in_dungeon {
                    assert_eq!(bosses.len(), 1, "one final boss on the last floor");
                    let boss = bosses[0];
                    let expected = instance.boss();
                    assert_eq!(boss.asset, expected.entity_config);
                    assert_eq!(boss.name, expected.name);
                    assert_eq!(boss.loot_table, Some(expected.loot_table));
                    assert!(asset_path(expected.loot_table).is_file());
                    let last_room = layout.rooms.last().unwrap();
                    assert!(
                        boss.pos.x >= last_room.min.x as f32
                            && boss.pos.x <= last_room.max.x as f32 + 1.0
                            && boss.pos.y >= last_room.min.y as f32
                            && boss.pos.y <= last_room.max.y as f32 + 1.0,
                        "boss sits in the last room"
                    );
                    let big_pos = layout.big_chest_pos.unwrap();
                    let big = blocks.get(&big_pos).copied().expect("big chest block");
                    assert_eq!(
                        big.get_sprite(),
                        Some(SpriteKind::DungeonChest5),
                        "final floor has the big chest"
                    );
                } else {
                    assert!(bosses.is_empty(), "boss only on the last floor");
                }

                // Difficulty and loot scale with depth; every ten floors is a step.
                let depth = dungeon_depth_scaling(&instance.def, floor);
                let loot = dungeon_loot_scaling(&instance.def, floor);
                let ordinary: Vec<_> = layout
                    .spawns
                    .iter()
                    .filter(|spawn| {
                        matches!(spawn.kind, DungeonSpawnKind::Mob | DungeonSpawnKind::Elite)
                    })
                    .collect();
                assert_eq!(ordinary.len(), depth.mob_count);
                assert!(!ordinary.is_empty());
                if floor < floors_in_dungeon {
                    let next_depth = dungeon_depth_scaling(&instance.def, floor + 1);
                    assert!(
                        next_depth.mob_level >= depth.mob_level,
                        "deeper floors never get easier"
                    );
                    assert!(
                        next_depth.mob_count >= depth.mob_count,
                        "deeper floors never have fewer mobs"
                    );
                }
                assert_eq!(loot.tier, dungeon_loot_tier(floor));
                if floor == 10 {
                    assert!(dungeon_loot_tier(10) > dungeon_loot_tier(9));
                }
                if floor == 20 {
                    assert!(dungeon_loot_tier(20) > dungeon_loot_tier(10));
                    assert!(loot.tier > dungeon_loot_scaling(&instance.def, 10).tier);
                }
                if floor > 1 {
                    let prev = dungeon_depth_scaling(&instance.def, floor - 1);
                    assert!(depth.mob_level >= prev.mob_level);
                }
            }
        }

        assert_eq!(realms.len(), DUNGEON_COUNT);
        assert!(
            [3, 10, 20, 50, 200]
                .iter()
                .all(|floors| floor_counts.contains(floors)),
            "seed {seed} should cover 3, 10, 20, 50 and 200 floor dungeons, got {floor_counts:?}"
        );
        let markers = plan.markers();
        assert_eq!(markers.len(), DUNGEON_COUNT);
        for (marker, instance) in markers.iter().zip(&plan.dungeons) {
            assert_eq!(marker.wpos, instance.entrance_pos.as_());
            match marker.label.as_ref() {
                Some(Content::Plain(text)) => {
                    assert!(
                        text.contains(dungeon_size_label(instance.def.size)),
                        "marker label {text:?} must show the size"
                    );
                    assert!(
                        text.contains(&format!("{} floors", instance.total_floors())),
                        "marker label {text:?} must show the floor count"
                    );
                }
                other => panic!("marker should have a plain label, got {other:?}"),
            }
        }
        // Finding one entrance marks it once on the map.
        let target = plan
            .dungeons
            .iter()
            .find(|instance| instance.total_floors() == 200)
            .expect("a huge dungeon per seed");
        let mut discovery = DungeonDiscovery::new();
        assert!(discovery.is_empty());
        assert!(
            discovery
                .discover_near(&plan, target.entrance_pos + Vec2::new(400, 400), 8)
                .is_empty()
        );
        assert_eq!(discovery.discover_near(&plan, target.entrance_pos, 8), vec![target.index]);
        assert!(discovery.is_found(target));
        assert!(discovery.discover_near(&plan, target.entrance_pos, 8).is_empty());
        let found_markers = discovery.markers(&plan);
        assert_eq!(found_markers.len(), 1);
        match found_markers[0].label.as_ref() {
            Some(Content::Plain(text)) => {
                assert!(text.contains(dungeon_size_label(target.def.size)));
                assert!(text.contains("200 floors"));
            }
            other => panic!("found marker should have a plain label, got {other:?}"),
        }
    }

    assert_eq!(total_dungeons, DUNGEON_COUNT * TEST_SEEDS.len());
    assert!(total_floors_checked >= 30 * 3);
    eprintln!(
        "dungeons={} seeds={} floors_checked={}",
        total_dungeons,
        TEST_SEEDS.len(),
        total_floors_checked
    );
}

#[test]
fn fifty_floor_dungeons_three_seeds_have_mini_boss_loot_and_boss_on_floor_fifty() {
    let mut instances_checked = 0usize;
    let mut floors_checked = 0usize;
    for seed in TEST_SEEDS {
        let plan = plan_dungeons(seed, SPAWN);
        let fifty: Vec<_> = plan
            .dungeons
            .iter()
            .filter(|instance| instance.total_floors() == 50)
            .collect();
        assert!(!fifty.is_empty(), "seed {seed} must plan 50 floor dungeons");
        let near_max = plan
            .dungeons
            .iter()
            .filter(|instance| instance.total_floors() <= 20)
            .map(|instance| instance.spawn_distance)
            .fold(f32::MIN, f32::max);
        let huge: Vec<_> = plan
            .dungeons
            .iter()
            .filter(|instance| instance.total_floors() == 200)
            .collect();
        assert_eq!(huge.len(), 1, "seed {seed} must plan one 200 floor dungeon");
        let huge_distance = huge[0].spawn_distance;
        for instance in &fifty {
            assert_eq!(instance.def.size, DungeonSize::Large);
            assert!(
                instance.spawn_distance >= near_max,
                "50 floor dungeons belong to the farther lands"
            );
            assert!(huge_distance >= instance.spawn_distance);
            assert_eq!(instance.boss().realm, instance.realm.name);

            let mut prev_tier = 0u32;
            let mut prev_milestone_tier = 0u32;
            let mut prev_level = 0u16;
            for floor in 1..=50 {
                floors_checked += 1;
                let floor_def = dungeon_floor(&instance.def, floor).expect("floor in range");
                let layout = dungeon_floor_layout(instance, floor, SURFACE_Z)
                    .expect("floor layout in range");
                let floor_z = SURFACE_Z - DUNGEON_FLOOR_HEIGHT * floor as i32;
                assert_eq!(layout.floor_z, floor_z);
                assert!(
                    (DUNGEON_ROOMS_MIN..=DUNGEON_ROOMS_MAX).contains(&floor_def.rooms),
                    "{} floor {} room count out of range",
                    instance.def.name,
                    floor
                );
                assert_eq!(layout.rooms.len(), floor_def.rooms);
                assert_eq!(layout.rooms[0].purpose, RoomPurpose::Entrance);
                assert!(
                    layout
                        .rooms
                        .iter()
                        .all(|room| RoomPurpose::ALL.contains(&room.purpose))
                );
                if floor == 50 {
                    assert_eq!(layout.rooms.last().unwrap().purpose, RoomPurpose::BossGate);
                    assert!(layout.is_boss_floor);
                    assert!(layout.has_big_chest);
                } else {
                    assert!(!layout.is_boss_floor);
                    assert!(layout.big_chest_pos.is_none());
                }
                let blocks = floor_block_map(instance, floor, SURFACE_Z);
                let mut glow_count = 0usize;
                let mut chest_count = 0usize;
                for block in blocks.values() {
                    if matches!(block.kind(), BlockKind::GlowingRealmBlock | BlockKind::GlowingRock) {
                        glow_count += 1;
                    }
                    if block.get_sprite().is_some_and(|sprite| {
                        matches!(
                            sprite,
                            SpriteKind::DungeonChest0
                                | SpriteKind::DungeonChest1
                                | SpriteKind::DungeonChest2
                                | SpriteKind::DungeonChest3
                                | SpriteKind::DungeonChest4
                                | SpriteKind::DungeonChest5
                        )
                    }) {
                        chest_count += 1;
                    }
                }
                assert!(glow_count >= floor_def.rooms, "floor {floor} needs light");
                assert!(chest_count >= floor_def.rooms, "floor {floor} needs chests");
                for room in &layout.rooms {
                    assert!(asset_path(room.chest_table).is_file());
                    let ceiling = Vec3::new(room.center.x, room.center.y, floor_z + 6);
                    assert!(
                        blocks.get(&ceiling).is_some_and(Block::is_solid),
                        "floor {floor} room must have a solid ceiling"
                    );
                    let centre = Vec3::new(room.center.x, room.center.y, floor_z + 2);
                    assert!(
                        blocks.get(&centre).is_some_and(|b| b.kind().is_air()),
                        "floor {floor} room centre must be air"
                    );
                }
                assert_eq!(layout.stairs_up_blocks.len(), 13);
                for step in &layout.stairs_up_blocks {
                    assert!(blocks.get(step).is_some_and(Block::is_solid));
                }
                if floor < 50 {
                    assert_eq!(layout.stairs_down_blocks.len(), 13);
                    assert!(layout.stairs_down.is_some());
                    for step in &layout.stairs_down_blocks {
                        assert!(blocks.get(step).is_some_and(Block::is_solid));
                    }
                } else {
                    assert!(layout.stairs_down.is_none());
                }
                let mini_bosses: Vec<_> = layout
                    .spawns
                    .iter()
                    .filter(|spawn| spawn.kind == DungeonSpawnKind::MiniBoss)
                    .collect();
                if floor % DUNGEON_MINI_BOSS_EVERY == 0 {
                    assert_eq!(mini_bosses.len(), 1, "mini-boss every tenth floor");
                    assert!(mini_bosses[0].loot_table.is_some());
                    assert!(layout.has_mini_boss);
                } else {
                    assert!(mini_bosses.is_empty());
                }
                let bosses: Vec<_> = layout
                    .spawns
                    .iter()
                    .filter(|spawn| spawn.kind == DungeonSpawnKind::Boss)
                    .collect();
                if floor == 50 {
                    assert_eq!(bosses.len(), 1);
                    let boss = bosses[0];
                    assert_eq!(boss.asset, instance.boss().entity_config);
                    assert!(asset_path(instance.boss().loot_table).is_file());
                    let big = blocks
                        .get(&layout.big_chest_pos.expect("big chest on floor 50"))
                        .copied()
                        .expect("big chest block");
                    assert_eq!(big.get_sprite(), Some(SpriteKind::DungeonChest5));
                } else {
                    assert!(bosses.is_empty());
                }
                let depth = dungeon_depth_scaling(&instance.def, floor);
                assert!(depth.mob_level >= prev_level);
                prev_level = depth.mob_level;
                let loot = dungeon_loot_scaling(&instance.def, floor);
                assert_eq!(loot.tier, dungeon_loot_tier(floor));
                assert!(loot.tier >= prev_tier, "loot tier must not drop on the way down");
                prev_tier = loot.tier;
                if floor % DUNGEON_MINI_BOSS_EVERY == 0 {
                    assert!(
                        loot.tier > prev_milestone_tier,
                        "loot tier must rise every ten floors, at floor {floor}"
                    );
                    prev_milestone_tier = loot.tier;
                }
            }
            instances_checked += 1;
        }
    }
    assert!(instances_checked >= TEST_SEEDS.len());
    eprintln!(
        "fifty_floor_dungeons={} floors_checked={}",
        instances_checked, floors_checked
    );
}

#[test]
fn two_hundred_floor_dungeon_builds_first_five_floors_on_demand_and_leaves_rest_unbuilt() {
    let plan = plan_dungeons(DEFAULT_WORLD_SEED, SPAWN);
    let huge = plan
        .dungeons
        .iter()
        .find(|instance| instance.total_floors() == 200)
        .expect("one huge 200 floor dungeon");
    assert_eq!(huge.def.size, DungeonSize::Huge);
    let max_other = plan
        .dungeons
        .iter()
        .filter(|instance| instance.def.id != huge.def.id)
        .map(|instance| instance.spawn_distance)
        .fold(f32::MIN, f32::max);
    assert!(
        huge.spawn_distance >= max_other,
        "the 200 floor dungeon belongs to the farthest land"
    );
    let index = huge.index;
    assert_eq!(plan.dungeons[index].def.id, huge.def.id);

    let surface_z = 256;
    let mut loader = DungeonFloorLoader::new(&plan);
    assert_eq!(loader.loaded_floors_for(index), 0);
    assert_eq!(loader.total_loaded_floors(), 0);

    let first_anchor = DungeonFloorLoader::stair_anchor(huge, 1, surface_z);
    let far = Vec3::new(
        huge.entrance_pos.x + 500,
        huge.entrance_pos.y + 500,
        first_anchor.z,
    );
    assert!(loader.ensure_near(&plan, index, surface_z, far).is_empty());
    assert_eq!(loader.total_loaded_floors(), 0);

    // Standing on floor 1's stairs builds floor 1 only, not floor 2.
    let first = loader.ensure_near(&plan, index, surface_z, first_anchor);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].floor, 1);
    assert_eq!(first[0].dungeon_index, index);
    assert!(first[0].blocks > 0 && first[0].blocks < 100_000);
    assert!(loader.is_loaded(index, 1));
    assert!(!loader.is_loaded(index, 2));
    assert!(!DungeonFloorLoader::is_player_near_stairs(
        huge, 2, surface_z, first_anchor
    ));
    assert!(loader.ensure_near(&plan, index, surface_z, first_anchor).is_empty());
    let mut built_blocks = first[0].blocks;

    // Walk down floors 2 through 5. Each floor builds once, on demand.
    for floor in 2..=5 {
        let anchor = DungeonFloorLoader::stair_anchor(huge, floor, surface_z);
        let events = loader.ensure_near(&plan, index, surface_z, anchor);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].floor, floor);
        built_blocks += events[0].blocks;
        assert_eq!(loader.loaded_floors_for(index), floor);
        assert!(loader.ensure_near(&plan, index, surface_z, anchor).is_empty());
    }
    assert_eq!(loader.loaded_floor_numbers(index), vec![1, 2, 3, 4, 5]);
    assert_eq!(loader.loaded_floors_for(index), 5);
    assert_eq!(loader.total_loaded_floors(), 5);
    assert_eq!(loader.peak_loaded_floors(), 5);
    assert_eq!(loader.build_calls(), 5);
    assert_eq!(loader.unbuilt_floors(&plan, index), 195);
    assert_eq!(loader.loaded_blocks(), built_blocks);
    assert!(
        loader.loaded_blocks() > 0 && loader.loaded_blocks() < 500_000,
        "five floors must stay small in memory, got {} block writes",
        loader.loaded_blocks()
    );
    assert!(!loader.is_loaded(index, 6));
    assert!(!loader.is_loaded(index, 200));
    assert!(
        loader
            .ensure_near(
                &plan,
                index,
                surface_z,
                DungeonFloorLoader::stair_anchor(huge, 5, surface_z)
            )
            .is_empty(),
        "standing on floor 5 must not build floor 6"
    );

    // Deep floor metadata stays O(1) and keeps the every-tenth-floor rules.
    let mut prev_tier = 0u32;
    for floor in (10..=200).step_by(10) {
        let layout = dungeon_floor_layout(huge, floor, surface_z).expect("floor in range");
        assert!(layout.has_mini_boss, "floor {floor} must have a mini-boss");
        assert_eq!(
            layout
                .spawns
                .iter()
                .filter(|spawn| spawn.kind == DungeonSpawnKind::MiniBoss)
                .count(),
            1
        );
        let tier = dungeon_loot_tier(floor);
        assert!(tier > prev_tier, "loot tier must rise every ten floors");
        prev_tier = tier;
        if floor == 200 {
            assert!(layout.is_boss_floor);
            assert!(layout.has_big_chest);
            assert_eq!(
                layout
                    .spawns
                    .iter()
                    .filter(|spawn| spawn.kind == DungeonSpawnKind::Boss)
                    .count(),
                1
            );
        }
    }
    assert_eq!(dungeon_loot_tier(200), 21);
    eprintln!(
        "huge_floors=200 loaded={} unbuilt={} block_writes={}",
        loader.loaded_floors_for(index),
        loader.unbuilt_floors(&plan, index),
        loader.loaded_blocks()
    );
}
