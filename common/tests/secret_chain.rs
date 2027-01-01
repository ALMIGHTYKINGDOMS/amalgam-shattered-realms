//! Walk the secret boss chain end to end on the server rules:
//! ruin/arena clue chest -> clue loot -> map marker to the matching hidden
//! arena -> arena wakes -> three combat phases -> unique boss drop.

use std::{fs, path::PathBuf};

use veloren_common::{
    assets::AssetExt,
    comp::Item,
    lottery::LootSpec,
    mythic_beasts::{
        SecretChainState, SecretChainStep, SECRET_BOSSES, combat_pattern, mythic_beast,
        phase_for_health, secret_arena_index, secret_arena_open,
    },
};
use vek::Vec2;

fn repo_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join(rel)
}

fn repo_read(rel: &str) -> Option<String> { fs::read_to_string(repo_path(rel)).ok() }

fn loot_ids(table: &str) -> Vec<String> {
    let spec: LootSpec<String> = LootSpec::LootTable(table.to_owned());
    spec.to_items()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(_, item)| {
            let id = item.item_definition_id();
            id.itemdef_id().map(str::to_owned)
        })
        .collect()
}

/// Find a site centre in the positive quadrant that maps to secret `index`,
/// matching the arena plot generator formula.
fn arena_marker_for(index: usize) -> Vec2<i32> {
    for x in 0..256 {
        for y in 0..256 {
            let center = Vec2::new(x, y);
            if secret_arena_index(center) == index {
                return center;
            }
        }
    }
    panic!("no arena centre found for secret index {index}");
}

#[test]
fn secret_chain_walks_from_ruin_chest_to_unique_drop_in_three_phases() {
    let ruin = repo_read("world/src/layer/overworld_places.rs").expect("ruin places source");
    let arena = repo_read("world/src/site/plot/secret_arena.rs").expect("arena plot source");
    assert!(ruin.contains("SECRET_BOSSES"), "ruin chest does not use SECRET_BOSSES");
    assert!(ruin.contains("clue_loot_table"), "ruin chest has no clue loot table");
    assert!(arena.contains("ArenaPart::ClueChest"), "arena has no clue chest");
    assert!(arena.contains("ArenaPart::BossSpawn"), "arena has no boss spawn");
    assert!(arena.contains("secret_arena_index"), "arena and marker formula are not shared");

    for (index, def) in SECRET_BOSSES.iter().enumerate() {
        // The clue item itself must load as a real item before any chest can drop it.
        let clue_item = Item::new_from_asset(def.clue_item)
            .unwrap_or_else(|err| panic!("{}: clue item {} does not load: {err:?}", def.id, def.clue_item));
        assert_eq!(clue_item.item_definition_id().itemdef_id(), Some(def.clue_item));
        // 1. Clue is guaranteed in a ruin/arena clue chest loot table.
        let clue_ids = loot_ids(def.clue_loot_table);
        assert!(
            clue_ids.iter().any(|id| id == def.clue_item),
            "{}: clue loot table {} did not yield {} (got {:?})",
            def.id,
            def.clue_loot_table,
            def.clue_item,
            clue_ids
        );
        assert_eq!(
            veloren_common::mythic_beasts::secret_boss_for_clue(def.clue_item).unwrap().id,
            def.id
        );

        // 2. Picking up the clue sets the map marker to the matching arena site.
        let marker = arena_marker_for(index);
        let mut chain = SecretChainState::new(def);
        assert_eq!(chain.step, SecretChainStep::NeedClue);
        chain.find_clue(marker).expect("clue sets marker");
        assert_eq!(chain.step, SecretChainStep::MarkerSet);
        assert_eq!(chain.marker, Some(marker));

        // 3. The arena stays locked without the clue or below the level gate.
        assert!(!secret_arena_open(def, false, 99));
        assert!(!secret_arena_open(def, true, def.min_player_level - 1));
        assert!(!chain.wake(def, false, 99));
        assert!(!chain.wake(def, true, def.min_player_level - 1));
        assert_eq!(chain.step, SecretChainStep::MarkerSet);

        // 4. With clue and level the arena wakes and the fight starts at phase 1.
        assert!(chain.wake(def, true, def.min_player_level));
        assert_eq!(chain.step, SecretChainStep::Phase(1));
        assert_eq!(chain.phases_seen, vec![1]);

        // 5. The secret boss owns a real three-phase combat pattern with
        // telegraph and weakness windows in every phase.
        let pattern = combat_pattern(def.id)
            .unwrap_or_else(|| panic!("{}: no combat pattern", def.id));
        assert_eq!(pattern.phases.len(), 3, "{}: needs exactly three phases", def.id);
        assert_eq!(phase_for_health(pattern, 1.0).phase, 1);
        assert_eq!(phase_for_health(pattern, 0.8).phase, 1);
        assert_eq!(phase_for_health(pattern, 0.6).phase, 2);
        assert_eq!(phase_for_health(pattern, 0.2).phase, 3);
        for phase in pattern.phases {
            assert!(phase.telegraph_secs > 0.0);
            assert!(phase.weakness_secs > 0.0);
        }
        // Server system handles the secret action and the phase-change event.
        let sys = repo_read("server/src/sys/mythic_beasts.rs").expect("server mythic sys");
        assert!(sys.contains("AttackAction::AshenFlameNova")
            || sys.contains("AttackAction::StarfallJudgement"));
        assert!(sys.contains("BossEventKind::PhaseChange"));
        let pattern_special = match def.id {
            "ashen_colossus" => "AttackAction::AshenFlameNova",
            _ => "AttackAction::StarfallJudgement",
        };
        assert!(sys.contains(pattern_special), "server does not handle {pattern_special}");

        // 6. Walk through the three phases as health falls.
        chain.observe_phase(2);
        chain.observe_phase(3);
        assert_eq!(chain.phases_seen, vec![1, 2, 3]);
        assert_eq!(chain.step, SecretChainStep::Phase(3));

        // 7. The boss's entity loot table carries its unique drop for sure.
        let beast = mythic_beast(def.id).expect("secret boss combat row");
        let boss_loot = loot_ids(beast.loot_table);
        assert!(
            boss_loot.iter().any(|id| id == def.unique_drop),
            "{}: boss loot table {} missed unique drop {} (got {:?})",
            def.id,
            beast.loot_table,
            def.unique_drop,
            boss_loot
        );

        // 8. Slaying the boss drops the unique item and the player collects it.
        chain.slay(true).expect("three phases and unique drop");
        assert_eq!(chain.step, SecretChainStep::Slain);
        assert!(chain.unique_dropped);
        assert!(chain.collect_unique(true));
        assert_eq!(chain.step, SecretChainStep::UniqueDropCollected);

        // Item exists and can be materialized.
        let item = Item::new_from_asset(def.unique_drop)
            .unwrap_or_else(|err| panic!("{}: unique drop does not load: {err:?}", def.id));
        assert_eq!(item.item_definition_id().itemdef_id(), Some(def.unique_drop));
    }
}
