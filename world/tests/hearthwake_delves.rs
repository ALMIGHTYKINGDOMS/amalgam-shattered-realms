use std::collections::HashSet;

use common::{
    bosses::{BOSSES, BossKind, REALM_HEARTHWAKE},
    comp::Item,
    delves::{
        DUNGEON_FLOOR_HEIGHT, DUNGEON_MINI_BOSS_EVERY, DELVES, HEARTHWAKE_DELVE_FLOOR_TIERS,
        delve, delve_boss_def, delve_mobs, delve_shard_boss, dungeon_depth_scaling,
        dungeon_floor, dungeon_floor_count, dungeon_for_delve, roll_dungeon_chest,
    },
    realm_hearthwake::world::{LAND_BIOMES, hearthwake_required_map_markers},
    realm_blocks,
    terrain::{BlockKind, SpriteKind},
};
use vek::Vec2;
use veloren_world::{
    layer::dungeons::{
        DUNGEON_COUNT, DungeonSpawnKind, RoomPurpose, dungeon_floor_layout, dungeon_palette,
        floor_block_map, plan_dungeons,
    },
    sim::DEFAULT_WORLD_SEED,
};

const SURFACE_Z: i32 = 160;

#[test]
fn ten_hearthwake_biome_delves_generate_their_own_tiered_rooms() {
    // One Hearthwake delve in every land biome.
    let hearthwake_delves: Vec<_> = DELVES
        .iter()
        .filter(|def| def.realm == REALM_HEARTHWAKE)
        .collect();
    assert_eq!(hearthwake_delves.len(), LAND_BIOMES.len());
    assert_eq!(hearthwake_delves.len(), 10);
    let mut biome_ids = HashSet::new();
    for biome in LAND_BIOMES {
        let center = Vec2::new(biome.center[0] as f32, biome.center[1] as f32);
        let nearest = hearthwake_delves
            .iter()
            .min_by(|a, b| {
                let pa = Vec2::new(a.site_pos[0] as f32, a.site_pos[1] as f32);
                let pb = Vec2::new(b.site_pos[0] as f32, b.site_pos[1] as f32);
                (pa - center)
                    .magnitude_squared()
                    .total_cmp(&(pb - center).magnitude_squared())
            })
            .expect("hearthwake delve");
        assert!(
            biome_ids.insert(nearest.id),
            "{} shares a delve with another biome",
            biome.name
        );
        assert!(
            (Vec2::new(nearest.site_pos[0] as f32, nearest.site_pos[1] as f32) - center).magnitude()
                <= biome.radius as f32
        );
    }
    assert_eq!(biome_ids.len(), 10);

    let plan = plan_dungeons(DEFAULT_WORLD_SEED, Vec2::new(1024, 1024));
    assert_eq!(plan.dungeons.len(), DUNGEON_COUNT);
    let hearthwake_plan: Vec<_> = plan
        .dungeons
        .iter()
        .filter(|instance| instance.def.realm == REALM_HEARTHWAKE)
        .collect();
    assert_eq!(hearthwake_plan.len(), 10);

    let mut tiers_seen = HashSet::new();
    for instance in &plan.dungeons {
        if instance.def.realm != REALM_HEARTHWAKE {
            continue;
        }
        let def = delve(instance.def.delve_id).expect("delve site for Hearthwake dungeon");
        assert_eq!(def.realm, REALM_HEARTHWAKE);
        assert_eq!(
            [instance.site_pos.x, instance.site_pos.y],
            def.site_pos,
            "dungeon sits at its biome delve entrance"
        );
        assert!(realm_blocks::realm_content(instance.realm.id).is_some());
        let dungeon_row = dungeon_for_delve(def.id).expect("dungeon row");
        assert_eq!(dungeon_row.id, instance.def.id);
        let total = dungeon_floor_count(&instance.def);
        assert!(
            HEARTHWAKE_DELVE_FLOOR_TIERS.contains(&total),
            "{} has tier {} outside 3/10/20/50/200",
            def.id,
            total
        );
        tiers_seen.insert(total);
        if total == 50 {
            assert_eq!(instance.boss().id, "forge_heart_warden");
            assert_eq!(delve_boss_def(def).id, "forge_heart_warden");
            assert_eq!(instance.boss().kind, BossKind::MiniBoss);
        } else {
            assert_eq!(instance.boss().id, delve_shard_boss(def).expect("shard boss").id);
            assert_eq!(instance.boss().kind, BossKind::StoryBoss);
            let boss = delve_boss_def(def);
            assert!(
                BOSSES.iter().any(|row| row.id == boss.id && row.realm == REALM_HEARTHWAKE),
                "{} boss must be a Hearthwake boss",
                def.id
            );
        }
        let mob_ids: HashSet<&str> = delve_mobs(def).iter().map(|mob| mob.id).collect();
        assert!(!mob_ids.is_empty(), "{} needs Hearthwake mobs", def.id);

        // Tier end floor: every tier's end is a boss floor, and every tenth
        // floor (10/20/50/200) carries a mini-boss.
        let layout = dungeon_floor_layout(instance, total, SURFACE_Z).expect("bottom floor");
        assert!(layout.is_boss_floor);
        assert!(layout.has_big_chest);
        assert_eq!(layout.rooms.last().expect("boss room").purpose, RoomPurpose::BossGate);
        let depth = dungeon_depth_scaling(&instance.def, total);
        assert!(depth.mob_level > dungeon_depth_scaling(&instance.def, 1).mob_level);
        if total % DUNGEON_MINI_BOSS_EVERY == 0 {
            assert!(layout.has_mini_boss);
            assert!(
                layout
                    .spawns
                    .iter()
                    .any(|spawn| spawn.kind == DungeonSpawnKind::MiniBoss),
                "{} tier end {} needs a mini-boss",
                def.id,
                total
            );
        }
        assert!(
            layout
                .spawns
                .iter()
                .any(|spawn| spawn.kind == DungeonSpawnKind::Boss),
            "{} tier end {} needs the realm boss",
            def.id,
            total
        );
        for spawn in &layout.spawns {
            if spawn.kind == DungeonSpawnKind::Mob || spawn.kind == DungeonSpawnKind::Elite {
                let mob_configs: HashSet<&str> =
                    delve_mobs(def).iter().map(|mob| mob.entity_config).collect();
                assert!(
                    mob_configs.contains(spawn.asset),
                    "{} spawns non-Hearthwake mob {}",
                    def.id,
                    spawn.asset
                );
            }
        }
        assert!(!layout.rooms.iter().any(|room| room.purpose == RoomPurpose::Entrance && room.index != 0));

        // The built tier-end floor uses only Hearthwake realm blocks, has
        // decorative trim/pillars (not bare boxes), chests and lights.
        let palette = dungeon_palette(REALM_HEARTHWAKE);
        assert!(realm_blocks::realm_content(instance.realm.id).is_some());
        assert!(matches!(palette.stone.kind(), BlockKind::RealmBlock));
        let blocks = floor_block_map(instance, total, SURFACE_Z);
        let mut accent = 0usize;
        let mut wood = 0usize;
        let mut glow = 0usize;
        let mut chests = 0usize;
        for block in blocks.values() {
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
                    chests += 1;
                }
                continue;
            }
            assert!(
                palette.contains(*block),
                "{} floor {} cast non-Hearthwake block {:?}",
                def.id,
                total,
                block
            );
            if *block == palette.accent {
                accent += 1;
            }
            if *block == palette.wood {
                wood += 1;
            }
            if matches!(
                block.kind(),
                BlockKind::GlowingRealmBlock | BlockKind::GlowingRock
            ) {
                glow += 1;
            }
        }
        assert!(accent > layout.rooms.len(), "{} needs pillar/inlay trim", def.id);
        assert!(wood > 0, "{} needs ceiling beams", def.id);
        assert!(glow >= layout.rooms.len(), "{} needs room lights", def.id);
        assert!(chests >= layout.rooms.len(), "{} needs a chest per room", def.id);
        let floor_z = SURFACE_Z - DUNGEON_FLOOR_HEIGHT * total as i32;
        assert_eq!(layout.floor_z, floor_z);

        // Bottom-floor chest rewards scale and the boss carries the Ember
        // Shard plus a real seamed reward item.
        let deep_chest = roll_dungeon_chest(def, total, 0.5, 0.0);
        let shallow_chest = roll_dungeon_chest(def, 1, 0.5, 0.0);
        assert!(deep_chest.coins > shallow_chest.coins);
        assert!(deep_chest.node_item.is_some(), "bottom chest rare reward");
        let shard = delve_shard_boss(def).and_then(|boss| boss.shard_item).expect("shard");
        assert!(Item::new_from_asset(shard).is_ok());
        let boss_row = instance.boss();
        assert!(Item::new_from_asset(boss_row.seamed_reward).is_ok());
        assert!(!boss_row.seamed_traits.is_empty());
        assert!(dungeon_floor(&instance.def, total).is_some());
    }
    assert_eq!(tiers_seen.len(), 5, "all five tiers 3, 10, 20, 50, 200 exist");
    for tier in HEARTHWAKE_DELVE_FLOOR_TIERS {
        assert!(tiers_seen.contains(&tier), "missing tier {tier}");
    }
}

#[test]
fn hearthwake_delve_map_markers_show_all_entrances_capital_and_portal() {
    let markers = hearthwake_required_map_markers();
    let delve_count = markers
        .iter()
        .filter(|marker| marker.kind == common::map::MarkerKind::Delve)
        .count();
    assert_eq!(delve_count, 10);
    assert!(markers.iter().any(|marker| marker.kind == common::map::MarkerKind::Castle));
    assert!(markers.iter().any(|marker| {
        marker
            .label
            .as_ref()
            .is_some_and(|content| format!("{content:?}").contains("Ashen Gate"))
    }));
}
