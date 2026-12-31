mod tests {
    use crate::{
        bosses::{REALMS, realm_def, realm_mob_drops},
        comp::{Item, inventory::item::tool::ToolKind},
        realm_content::*,
        delves::{DELVE_ROOM_COUNT, DELVES, delve_room_spawns},
    };
    use common_i18n::Content;
    use std::collections::HashSet;

    #[test]
    fn every_realm_has_minimum_mobs_ranks_ores_weapons_and_node() {
        let mut all_mob_ids = HashSet::new();
        let mut all_ore_ids = HashSet::new();
        let mut all_weapon_ids = HashSet::new();
        for realm in REALMS {
            assert!(realm.mobs.len() >= 20, "{} mob count", realm.name);
            let mut realm_mobs = HashSet::new();
            let mut drop_sets = HashSet::new();
            let mut elites = 0;
            let mut rares = 0;
            for mob in realm.mobs {
                assert!(all_mob_ids.insert(mob.id), "duplicate mob id {}", mob.id);
                assert!(realm_mobs.insert(mob.id), "{} duplicate mob", realm.name);
                assert!(!mob.name.is_empty());
                assert!(
                    mob.entity_config.starts_with("common.entity.")
                        && !mob.entity_config.starts_with("common.entity.bosses."),
                    "{} must use an existing non-boss mob model",
                    mob.id
                );
                assert!(mob.level.abs_diff(realm.tier) <= 4);
                assert!(mob.roam_radius > 0.0);
                assert!(mob.aggro_radius > 0.0 && mob.aggro_radius <= mob.roam_radius);
                let drops = realm_mob_drops(mob);
                assert!(!drops.is_empty(), "{} has no drops", mob.id);
                assert!(drop_sets.insert(drops.to_vec()), "{} duplicate drops", mob.id);
                for item in drops {
                    assert!(Item::new_from_asset(item).is_ok(), "missing drop {item}");
                }
                match realm_mob_rank(mob) {
                    RealmMobRank::Elite => elites += 1,
                    RealmMobRank::Rare => rares += 1,
                    RealmMobRank::Normal => {},
                }
            }
            assert!((2..=3).contains(&elites), "{} elite count {elites}", realm.name);
            assert_eq!(rares, 1, "{} rare count", realm.name);

            let ores: Vec<_> = realm_ores_for(realm.name).collect();
            assert!(ores.len() >= 8, "{} ore count", realm.name);
            let realm_ore_ids: HashSet<&str> = ores.iter().map(|ore| ore.id).collect();
            for ore in &ores {
                assert!(all_ore_ids.insert(ore.id), "duplicate ore id {}", ore.id);
                assert!(!ore.name.is_empty() && !ore.description.is_empty());
                assert_eq!(ore.realm, realm.name);
                assert_eq!(ore.tier, realm.tier);
                assert!(Item::new_from_asset(ore.base_item).is_ok());
                assert!(matches!(&realm_ore_name_content(ore), Content::WithFallback(_, plain) if matches!(&**plain, Content::Plain(text) if text == ore.name)));
            }

            let weapons: Vec<_> = realm_weapons_for(realm.name).collect();
            assert!(weapons.len() >= 20, "{} weapon count", realm.name);
            let mut used_ores = HashSet::new();
            let mut has_tool = false;
            for weapon in &weapons {
                assert!(all_weapon_ids.insert(weapon.id), "duplicate weapon id {}", weapon.id);
                assert!(!weapon.name.is_empty() && !weapon.description.is_empty());
                assert_eq!(weapon.realm, realm.name);
                assert!(!weapon.recipe.is_empty(), "{} has no recipe", weapon.id);
                for (ore_id, amount) in weapon.recipe {
                    assert!(*amount > 0);
                    assert!(realm_ore_ids.contains(ore_id), "{} uses foreign ore {}", weapon.id, ore_id);
                    used_ores.insert(*ore_id);
                }
                if matches!(weapon.kind, ToolKind::Pick | ToolKind::Shovel | ToolKind::Farming) {
                    has_tool = true;
                }
                assert!(matches!(&realm_weapon_name_content(weapon), Content::WithFallback(_, plain) if matches!(&**plain, Content::Plain(text) if text == weapon.name)));
            }
            assert_eq!(used_ores.len(), realm_ore_ids.len(), "{} unused ore", realm.name);
            assert!(has_tool, "{} needs tools", realm.name);

            let node = realm.node.unwrap_or_else(|| panic!("{} needs a node", realm.name));
            assert!(Item::new_from_asset(node.item).is_ok(), "missing node item {}", node.item);
            assert_eq!(node.sprite.mine_tool(), Some(ToolKind::Pick));
        }
    }

    #[test]
    fn every_delve_room_spawns_mobs_from_its_own_realm_table() {
        for def in DELVES {
            let realm = realm_def(def.realm).expect("delve realm");
            let realm_ids: HashSet<&str> = realm.mobs.iter().map(|mob| mob.id).collect();
            let boss_row = crate::delves::delve_boss_def(def);
            for room in 0..DELVE_ROOM_COUNT {
                for spawn in delve_room_spawns(def, room) {
                    if spawn.is_boss {
                        assert_eq!(spawn.entity_config, boss_row.entity_config);
                    } else {
                        assert!(
                            realm_ids.contains(spawn.mob_id),
                            "{} room {room} spawns foreign mob {}",
                            def.id,
                            spawn.mob_id
                        );
                        let mob = realm.mobs.iter().find(|m| m.id == spawn.mob_id).unwrap();
                        assert_eq!(mob.entity_config, spawn.entity_config);
                    }
                }
            }
        }
    }
}
