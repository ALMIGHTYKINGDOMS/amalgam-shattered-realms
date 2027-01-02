use common::{comp::Item, delves::dungeon_boss_key_item};
use vek::Vec2;
use veloren_world::layer::dungeons::{
    DUNGEON_COUNT, DungeonSpawnKind, dungeon_floor_layout, plan_dungeons,
};

#[test]
fn dungeon_boss_death_plan_opens_big_chest_and_drops_realm_key() {
    for seed in [11u32, 42, 777] {
        let plan = plan_dungeons(seed, Vec2::zero());
        assert!(!plan.dungeons.is_empty(), "seed {seed} has dungeons");
        for instance in plan.dungeons.iter().take(3) {
            let floor = instance.total_floors();
            let surface_z = 80;
            let layout = dungeon_floor_layout(instance, floor, surface_z)
                .expect("final floor layout");
            assert!(layout.is_boss_floor);
            assert!(layout.has_big_chest);
            let boss_spawn = layout
                .spawns
                .iter()
                .find(|spawn| spawn.kind == DungeonSpawnKind::Boss)
                .expect("boss spawn on final floor");
            let death_pos = boss_spawn.pos;
            let death_plan = instance
                .boss_death_plan(floor, surface_z, death_pos)
                .expect("boss death plan");
            assert!(death_plan.body_falls);
            assert_eq!(death_plan.floor, floor);
            assert_eq!(death_plan.total_floors, floor);
            assert_eq!(death_plan.key_item, dungeon_boss_key_item(instance.def.realm));
            let key = Item::new_from_asset_expect(death_plan.key_item);
            assert_eq!(
                key.item_definition_id().itemdef_id(),
                Some(death_plan.key_item)
            );
            assert_eq!(death_plan.key_drop_pos, boss_spawn.pos);
            assert_eq!(death_plan.loot_table, instance.boss().loot_table);
            assert_eq!(death_plan.loot_drop_pos, death_pos);
            assert!(death_plan.big_chest_opens);
            assert_eq!(death_plan.big_chest_pos, layout.big_chest_pos);
            if floor > 1 {
                assert!(
                    instance.boss_death_plan(1, surface_z, death_pos).is_none(),
                    "only the last floor has the boss death plan"
                );
            }

            // The server finds the same plan from the death position alone.
            let found = plan
                .boss_death_at(death_pos)
                .expect("plan found at boss death position");
            assert_eq!(found.dungeon_id, instance.def.id);
            assert_eq!(found.key_item, death_plan.key_item);
            assert_eq!(found.big_chest_pos, layout.big_chest_pos);
            assert_eq!(found.big_chest_pos.unwrap().z, layout.big_chest_pos.unwrap().z);
            assert!((found.key_drop_pos.z - death_pos.z).abs() <= 1.0);
        }
    }
}

#[test]
fn every_tenth_floor_keeps_mini_boss_and_every_realm_has_a_real_key() {
    let plan = plan_dungeons(42, Vec2::zero());
    assert_eq!(plan.dungeons.len(), DUNGEON_COUNT);
    for instance in &plan.dungeons {
        let key = common::delves::dungeon_boss_key_item(instance.def.realm);
        let _ = Item::new_from_asset_expect(key);
        let total = instance.total_floors();
        for floor in [10usize, 20, total] {
            if floor > total {
                continue;
            }
            let layout = dungeon_floor_layout(instance, floor, 80).unwrap();
            if floor % 10 == 0 {
                assert!(layout.has_mini_boss, "{} floor {floor}", instance.def.id);
                assert!(
                    layout
                        .spawns
                        .iter()
                        .any(|spawn| spawn.kind == DungeonSpawnKind::MiniBoss),
                    "{} floor {floor} mini-boss spawn",
                    instance.def.id
                );
            } else {
                assert!(!layout.has_mini_boss);
            }
        }
    }
}
