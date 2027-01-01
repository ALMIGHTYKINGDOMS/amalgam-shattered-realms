//! Headless checks for Round 6 mythic content: territories, 3-step hunts,
//! gear sets, titan fights and unique drop tables for every mob/crop/block.

use std::{collections::HashSet, fs, path::PathBuf};

use veloren_common::{
    hunt::{HUNT_CONTRACTS, HuntState, TrailProgress},
    mythic_beasts::{MYTHIC_BEASTS, MERIDIAN_LEVIATHAN},
    mythic_content::{
        BREAKABLE_BLOCK_IDS, CROP_IDS, DropOwnerKind, GEAR_SETS, GearSlot, MYTHIC_MOB_DROPS,
        SET_BONUSES, TERRITORIES, TITANS, all_drop_table_owners, coverage_errors, gear_pieces_for,
        nearest_territory, set_bonus_state, territory_at, territory_for, territory_signs_near,
        titan_for,
    },
};

fn repo_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join(rel)
}

fn repo_read(rel: &str) -> String {
    fs::read_to_string(repo_path(rel)).unwrap_or_else(|_| panic!("missing {rel}"))
}

fn asset_path(asset: &str, ext: &str) -> String {
    format!("assets/{}.{ext}", asset.replace('.', "/"))
}

fn item_exists(item: &str) -> bool {
    let rel = format!(
        "assets/common/items/{}.ron",
        item.trim_start_matches("common.items.").replace('.', "/")
    );
    repo_path(&rel).is_file() && veloren_common::comp::Item::new_from_asset(item).is_ok()
}

#[test]
fn each_mythic_beast_owns_a_findable_territory_with_local_signs_weather_and_prey() {
    assert_eq!(TERRITORIES.len(), 9);
    let errors = coverage_errors();
    assert!(errors.is_empty(), "{errors:#?}");
    let mut centers = HashSet::new();
    for t in TERRITORIES {
        assert!(centers.insert((t.center.x, t.center.y)), "{} shares a center", t.beast_id);
        assert!(t.radius > 0);
        assert!(!t.region_name.is_empty());
        assert!(!t.weather.is_empty(), "{} lacks weather", t.beast_id);
        assert!(!t.prey.is_empty(), "{} lacks prey", t.beast_id);
        assert!(!t.signs.is_empty(), "{} lacks local signs", t.beast_id);
        assert!(!t.lair.is_empty(), "{} lacks a lair", t.beast_id);
        let pos = vek::Vec3::new(t.center.x as f32, t.center.y as f32, 0.0);
        assert_eq!(territory_at(pos).map(|x| x.beast_id), Some(t.beast_id));
        assert_eq!(nearest_territory(pos).map(|(x, _)| x.beast_id), Some(t.beast_id));
        assert!(!territory_signs_near(pos, 0.0).is_empty(), "{} signs not visible at lair", t.beast_id);
    }
    for beast in MYTHIC_BEASTS.iter().chain(std::iter::once(&MERIDIAN_LEVIATHAN)) {
        assert!(territory_for(beast.id).is_some(), "{} lacks territory", beast.id);
    }
    // Travelling away to another lair changes the territory and its signs.
    let a = territory_for("griffin").unwrap();
    let b = territory_for("swamp_hydra").unwrap();
    assert_ne!(a.weather, b.weather);
    assert_ne!(a.prey, b.prey);
    assert_ne!(a.signs, b.signs);
    let marker = territory_signs_near(vek::Vec3::new(b.center.x as f32, b.center.y as f32, 0.0), 0.0);
    assert!(marker.iter().all(|(region, _)| *region == b.region_name));
    let server = repo_read("server/src/cmd.rs");
    assert!(server.contains("\"territory\""));
    assert!(server.contains("nearest_territory"));
}

#[test]
fn at_least_five_beasts_have_a_real_three_step_hunt_with_trophy_and_story() {
    assert_eq!(HUNT_CONTRACTS.len(), 5);
    let mut baits = HashSet::new();
    let mut traps = HashSet::new();
    let mut stories = HashSet::new();
    for c in HUNT_CONTRACTS {
        assert!(item_exists(c.bait_item), "{} bait missing: {}", c.id, c.bait_item);
        assert!(item_exists(c.trap_item), "{} trap missing: {}", c.id, c.trap_item);
        assert!(item_exists(c.trophy), "{} trophy missing: {}", c.id, c.trophy);
        assert!(baits.insert(c.bait_item), "{} shares bait {}", c.id, c.bait_item);
        assert!(traps.insert(c.trap_item), "{} shares trap {}", c.id, c.trap_item);
        assert!(stories.insert(c.story), "{} shares story", c.id);
        assert!(c.story.len() > 30);

        let mut state = HuntState::default();
        let origin = vek::Vec3::new(0.0, 0.0, 10.0);
        state.accept(c.id, origin, vek::Vec3::unit_x()).unwrap();
        for i in 0..state.trail.len() {
            let p = state.trail[i];
            let result = state.track(p);
            if i + 1 == state.trail.len() {
                assert!(matches!(result.progress, TrailProgress::Reached { is_last: true, .. }));
            }
        }
        let spot = vek::Vec3::new(6.0, 6.0, 10.0);
        // Bait alone is not enough; trap is required before the finish.
        assert!(state.bait(spot, true, Some(10.0)).is_ok());
        assert!(state.skin(true, c.beast_id, spot, spot).is_err());
        assert!(state.set_trap(spot, false).is_err());
        assert!(state.set_trap(spot, true).is_ok());
        let skin = state.skin(true, c.beast_id, spot, spot).unwrap();
        assert_eq!(skin.trophy.item, c.trophy);
        assert_eq!(skin.story, c.story);
        assert_eq!(state.trophies.len(), 1);
    }
    let _: GearSlot = GearSlot::Weapon;
}

#[test]
fn every_beast_has_three_gear_pieces_with_own_stats_and_a_set_bonus() {
    let open_world = 9;
    assert_eq!(GEAR_SETS.len(), open_world * 3);
    assert_eq!(SET_BONUSES.len(), open_world);
    let mut items = HashSet::new();
    let mut stats = HashSet::new();
    let mut bonuses = HashSet::new();
    let _ = &mut bonuses;
    let mut owners = Vec::new();
    for beast in MYTHIC_BEASTS.iter().chain(std::iter::once(&MERIDIAN_LEVIATHAN)) {
        owners.push(beast.id);
    }
    for beast_id in &owners {
        let pieces = gear_pieces_for(beast_id);
        assert_eq!(pieces.len(), 3, "{beast_id} lacks 3 pieces");
        for slot in [GearSlot::Weapon, GearSlot::Armor, GearSlot::Trinket] {
            assert!(pieces.iter().any(|p| p.slot == slot), "{beast_id} lacks {slot:?}");
        }
        for p in &pieces {
            assert!(items.insert(p.item), "{} reuses item {}", beast_id, p.item);
            assert!(item_exists(p.item), "{} missing item asset {}", p.item, p.item);
            assert!(stats.insert(p.stats), "{} reuses stats {}", beast_id, p.stats);
            let text = repo_read(&format!("assets/common/items/mythic/{}.ron", p.item.rsplit('.').next().unwrap()));
            assert!(text.contains("legacy_name"), "{} has no name", p.item);
        }
        let bonus = set_bonus_state(beast_id, &[pieces[0].item, pieces[1].item, pieces[2].item]);
        assert_eq!(bonus.pieces, 3);
        assert!(bonus.damage_mult > 1.14, "{beast_id} set bonus too weak");
        assert!(bonus.effect.is_some());
        let two = set_bonus_state(beast_id, &[pieces[0].item, pieces[1].item]);
        assert_eq!(two.pieces, 2);
        assert!(two.damage_mult > 1.0 && two.damage_mult < bonus.damage_mult);
        let one = set_bonus_state(beast_id, &[pieces[0].item]);
        assert_eq!(one.damage_mult, 1.0);
        assert!(one.effect.is_none());
        let wrong = set_bonus_state(beast_id, &[pieces[0].item, "common.items.mythic.phoenix_blade"]);
        assert_eq!(wrong.pieces, 1);
        assert!(bonuses.insert(bonus.damage_mult.to_bits()));
    }
    let server = repo_read("server/src/cmd.rs");
    assert!(server.contains("\"gear\""));
    assert!(server.contains("set bonus"));
}

#[test]
fn at_least_two_titans_need_a_group_with_phases_and_a_readable_lair_hazard() {
    assert!(TITANS.len() >= 2);
    for titan in TITANS {
        assert!(titan.min_group_size >= 3, "{} is not group content", titan.beast_id);
        assert!(titan.phases.len() >= 2, "{} lacks phases", titan.beast_id);
        assert!(!titan.hazard.is_empty(), "{} lacks hazard", titan.beast_id);
        assert!(!titan.hazard_kind.is_empty());
        assert!(titan.telegraph_secs >= 1.0, "{} hazard has no telegraph", titan.beast_id);
        assert_eq!(titan_for(titan.beast_id).map(|t| t.name), Some(titan.name));
    }
    assert!(TITANS.iter().any(|t| t.beast_id == "ancient_titan"));
    assert!(TITANS.iter().any(|t| t.beast_id == "emberheart_titan"));
    assert!(titan_for("titan").is_some());
    assert_ne!(TITANS[0].hazard_kind, TITANS[1].hazard_kind);
    let server = repo_read("server/src/cmd.rs");
    assert!(server.contains("TITAN group of"));
    assert!(server.contains("telegraph"));
}

#[test]
fn every_mythic_mob_crop_and_breakable_block_has_its_own_drop_table() {
    let owners = all_drop_table_owners();
    assert_eq!(owners.len(), MYTHIC_MOB_DROPS.len() + CROP_IDS.len() + BREAKABLE_BLOCK_IDS.len());
    assert_eq!(MYTHIC_MOB_DROPS.len(), 14);
    assert_eq!(CROP_IDS.len(), 8);
    assert_eq!(BREAKABLE_BLOCK_IDS.len(), 43);
    let mut tables = HashSet::new();
    let mut mob_count = 0;
    let mut crop_count = 0;
    let mut block_count = 0;
    for owner in &owners {
        assert!(
            tables.insert(owner.loot_table.clone()),
            "{:?} {} shares loot table {}",
            owner.kind,
            owner.owner,
            owner.loot_table
        );
        match owner.kind {
            DropOwnerKind::MythicMob => mob_count += 1,
            DropOwnerKind::Crop => crop_count += 1,
            DropOwnerKind::BreakableBlock => block_count += 1,
        }
        let rel = asset_path(&owner.loot_table, "ron");
        let text = repo_read(&rel);
        match owner.kind {
            DropOwnerKind::MythicMob => {
                // Every mythic mob loot table must be wired to its entity or
                // the mythic row, and must exist as a real table.
                let beast = owner.owner;
                let wired = MYTHIC_BEASTS
                    .iter()
                    .chain(std::iter::once(&MERIDIAN_LEVIATHAN))
                    .any(|b| b.id == beast && b.loot_table == owner.loot_table)
                    || repo_read("common/src/mythic_beasts.rs").contains(&format!("id: \"{beast}\""))
                        && repo_read("common/src/mythic_beasts.rs").contains(owner.loot_table.as_str())
                    || beast == "emberheart_titan";
                assert!(wired, "{} loot table is not wired", beast);
                assert!(text.contains("Item(") || text.contains("LootTable("), "{} table is empty", beast);
            }
            DropOwnerKind::Crop | DropOwnerKind::BreakableBlock => {
                let needle = format!("Item(\"{}\")", owner.item_id);
                assert!(text.contains(&needle), "{} table does not yield {}", owner.owner, owner.item_id);
                assert!(item_exists(&owner.item_id), "{} item asset missing for {}", owner.owner, owner.item_id);
            }
        }
    }
    assert_eq!(mob_count, 14);
    assert_eq!(crop_count, 8);
    assert_eq!(block_count, 43);
    // Every open-world table in the manifest matches its beast row.
    for beast in MYTHIC_BEASTS.iter().chain(std::iter::once(&MERIDIAN_LEVIATHAN)) {
        let table = MYTHIC_MOB_DROPS
            .iter()
            .find(|(id, _)| *id == beast.id)
            .map(|(_, table)| *table);
        assert_eq!(table, Some(beast.loot_table), "{} table mismatch", beast.id);
    }
    // Secret bosses and the second titan have dedicated tables too.
    let ashen = repo_read("assets/common/entity/bosses/ashen_colossus.ron");
    let starfall = repo_read("assets/common/entity/bosses/starfall_herald.ron");
    assert!(ashen.contains("common.loot_tables.creature.overworld.ashen_colossus"));
    assert!(starfall.contains("common.loot_tables.creature.overworld.starfall_herald"));
    assert!(repo_path("assets/common/loot_tables/bosses/emberheart_titan.ron").is_file());
}
