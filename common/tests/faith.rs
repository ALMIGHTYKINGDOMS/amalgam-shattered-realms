//! Headless checks for the gods, church, holy light, kingdom patron gods and
//! sin bindings.

use std::fs;
use std::path::PathBuf;

use veloren_common::{
    comp::Buffs,
    faith::{
        ALL_GODS, ALL_SINS, CreatureNature, DivineEffect, DivinePower, FaithEvent, FaithState,
        God, HOLY_DAMAGE_MULTIPLIER, RELIC_DROP_CHANCE, RELIC_LOOT_TABLE_PATH, Sin, SinOutcome,
        SinBindKind, TempleAction, TempleRole, Virtue, bind_or_banish_sin, classify_mob,
        holy_damage, holy_healing, is_holy_relic_id, is_undead_or_shadow, patron_relation_delta,
        relic_holy_damage_multiplier, roll_relic_drop, settlement_blessing, temple_action,
        temple_blessing_goods,
    },
    kingdom::{Kingdom, LandClaim},
    resources::Time,
    villagers::{PlaceInfo, PlaceKind, RealmStyle, VillagerJob, plan_residents},
};
use uuid::Uuid;
use vek::{Vec2, Vec3};

fn repo_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join(rel)
}

fn repo_read(rel: &str) -> Option<String> { fs::read_to_string(repo_path(rel)).ok() }

fn apply_effect(effect: DivineEffect) -> Buffs {
    let mut buffs = Buffs::default();
    let buff = effect.to_buff(10.0);
    buffs.insert(buff, Time(10.0));
    assert!(buffs.contains(effect.kind), "buff kind {:?} not active", effect.kind);
    buffs
}

#[test]
fn every_god_has_shrine_block_blessing_and_bane() {
    let mut shrine_ids = std::collections::HashSet::new();
    let mut shrine_blocks = std::collections::HashSet::new();
    for god in ALL_GODS {
        assert!(shrine_ids.insert(god.shrine_item_id()));
        assert!(shrine_blocks.insert(god.shrine_block()));
        assert!(!god.name().is_empty());
        assert!(!god.domain().is_empty());

        // Shrine block item exists and places the god's block.
        let shrine_rel = format!(
            "assets/common/items/faith/shrine_{}.ron",
            god.id()
        );
        let shrine = repo_read(&shrine_rel)
            .unwrap_or_else(|| panic!("missing shrine item asset {shrine_rel}"));
        assert!(shrine.contains("kind: Block("), "{shrine_rel} is not a block item");
        let color = god.shrine_block().get_color().expect("shrine block color");
        assert!(
            shrine.contains(&format!("({}, {}, {})", color.r, color.g, color.b)),
            "{shrine_rel} does not place the god's shrine block"
        );
        assert!(
            shrine.to_ascii_lowercase().contains(god.id()),
            "{shrine_rel} does not name its god"
        );

        // Blessing item and relic item assets exist.
        let blessing_rel = format!("assets/common/items/faith/blessing_{}.ron", god.id());
        let blessing_text = repo_read(&blessing_rel)
            .unwrap_or_else(|| panic!("missing blessing asset {blessing_rel}"));
        let blessing_effect = god.blessing();
        assert!(blessing_effect.kind.is_buff(), "{} blessing is a buff", god.name());
        assert!(blessing_effect.strength > 0.0);
        assert!(blessing_effect.duration_secs > 0.0);
        assert!(
            blessing_text.contains(&format!("kind: {:?}", blessing_effect.kind)),
            "{blessing_rel} does not use the god's blessing buff"
        );
        assert!(!blessing_effect.kind.effects(&blessing_effect.data(), None).is_empty());
        let _blessing_buffs = apply_effect(blessing_effect);

        let relic_rel = format!("assets/common/items/faith/relic_{}.ron", god.id());
        let relic_text =
            repo_read(&relic_rel).unwrap_or_else(|| panic!("missing relic asset {relic_rel}"));
        assert!(relic_text.contains("quality: Legendary"));
        assert!(is_holy_relic_id(god.relic_item_id()));

        // Bane is a debuff and applies through the buff system.
        let bane_effect = god.bane();
        assert!(!bane_effect.kind.is_buff(), "{} bane is a debuff", god.name());
        assert_ne!(bane_effect.kind, blessing_effect.kind);
        assert!(bane_effect.strength > 0.0);
        assert!(!bane_effect.kind.effects(&bane_effect.data(), None).is_empty());
        let _bane_buffs = apply_effect(bane_effect);

        // A player-built shrine blesses the whole settlement.
        let settlement = settlement_blessing(god, 1).expect("one shrine blesses a settlement");
        assert_eq!(settlement.kind, god.blessing().kind);
        assert!(settlement_blessing(god, 0).is_none());
        assert!(settlement_blessing(god, 3).unwrap().strength > settlement.strength);
    }
}

#[test]
fn shrine_blocks_and_relic_drop_table_are_real_and_rare() {
    let loot = repo_read(RELIC_LOOT_TABLE_PATH).expect("relic loot table file");
    for god in ALL_GODS {
        let item_file = format!("assets/common/items/faith/relic_{}.ron", god.id());
        assert!(repo_read(&item_file).is_some(), "missing {item_file}");
        assert!(
            loot.contains(god.relic_item_id()),
            "relic loot table missing {}",
            god.relic_item_id()
        );
    }
    // Relic drops are rare.
    assert!(RELIC_DROP_CHANCE <= 0.1);
    assert!(roll_relic_drop(0.5, 0.5).is_none());
    assert!(roll_relic_drop(0.0, 0.5).is_some());
    let mut seen = std::collections::HashSet::new();
    for i in 0..1000 {
        let god = roll_relic_drop(0.0, i as f32 / 1000.0).unwrap();
        seen.insert(god);
    }
    assert_eq!(seen.len(), ALL_GODS.len());
}

#[test]
fn holy_damage_burns_undead_and_shadow_mobs() {
    for id in ["dullahan", "wendigo", "vampire", "strigoi", "skeleton", "zombie"] {
        assert_eq!(classify_mob(id), CreatureNature::Undead, "{id}");
        assert!(is_undead_or_shadow(id));
    }
    for id in ["cultist", "warlock", "the_unmade", "unmade_avatar", "shade"] {
        assert_eq!(classify_mob(id), CreatureNature::Shadow, "{id}");
        assert!(is_undead_or_shadow(id));
    }
    for id in ["wolf", "alpaca", "goblin_thug", "humanoid"] {
        assert_eq!(classify_mob(id), CreatureNature::Mortal, "{id}");
        assert!(!is_undead_or_shadow(id));
    }

    let base = 20.0;
    assert_eq!(holy_damage(base, CreatureNature::Undead), base * HOLY_DAMAGE_MULTIPLIER);
    assert_eq!(holy_damage(base, CreatureNature::Shadow), base * HOLY_DAMAGE_MULTIPLIER);
    assert_eq!(holy_damage(base, CreatureNature::Mortal), base);
    assert!(holy_damage(base, CreatureNature::Undead) > base);

    for god in ALL_GODS {
        let mult = relic_holy_damage_multiplier(Some(god), "dullahan");
        assert!(mult > 1.0, "{} relic must burn undead", god.name());
        assert_eq!(
            relic_holy_damage_multiplier(Some(god), "cultist"),
            mult,
            "shadow and undead both burn"
        );
        assert_eq!(relic_holy_damage_multiplier(Some(god), "wolf"), 1.0);
        assert_eq!(relic_holy_damage_multiplier(None, "dullahan"), 1.0);
    }

    // Holy healing is stronger for the faithful.
    assert!(holy_healing(12.0, true) > holy_healing(12.0, false));
    assert_eq!(holy_healing(12.0, false), 12.0);

    // Holy water uses real buff effects.
    let water = repo_read("assets/common/items/faith/holy_water.ron").expect("holy water asset");
    assert!(water.contains("kind: Potion"));
    assert!(water.contains("kind: Regeneration"));
}

#[test]
fn vow_keeps_blessing_and_breaking_it_can_send_a_curse() {
    let mut faith = FaithState::default();
    assert!(faith.active_blessing().is_none());

    let event = faith.dedicate(God::Forge);
    assert!(matches!(event, FaithEvent::Blessed { god: God::Forge, .. }));
    assert_eq!(faith.active_blessing(), Some(God::Forge.blessing()));

    // A low roll sends the god's bane as a curse and removes the blessing.
    let events = faith.break_vow(God::Forge, 0.0);
    assert!(events.iter().any(|e| matches!(e, FaithEvent::BlessingRemoved { .. })));
    assert!(events.iter().any(|e| matches!(e, FaithEvent::Cursed { .. })));
    assert!(faith.active_blessing().is_none());
    assert_eq!(faith.active_curse(), Some(God::Forge.bane()));

    // Re-dedicating restores the blessing and lifts the curse.
    faith.dedicate(God::Sun);
    assert!(faith.active_curse().is_none());
    assert_eq!(faith.active_blessing(), Some(God::Sun.blessing()));

    // Angering the patron removes the blessing, even with a high roll.
    let events = faith.anger_god(God::Sun, 0.99);
    assert!(events.iter().any(|e| matches!(e, FaithEvent::BlessingRemoved { .. })));
    assert!(faith.active_blessing().is_none());
    assert!(faith.anger >= 2);
}

#[test]
fn god_and_virtue_powers_bind_or_banish_sins_never_kill() {
    for sin in ALL_SINS {
        // Every god can bind or banish every sin, never kill it.
        for god in ALL_GODS {
            let power = DivinePower::God(god);
            let outcome = bind_or_banish_sin(power, sin, 1.0);
            assert!(outcome.sin_survives(), "god power must never kill a sin");
            assert!(
                matches!(outcome, SinOutcome::Bound { turns, .. } | SinOutcome::Banished { turns, .. } if turns > 0),
                "{} failed on {}",
                god.name(),
                sin.name()
            );
        }
        // The opposing virtue works too.
        let virtue = DivinePower::Virtue(sin.opposing_virtue());
        let outcome = bind_or_banish_sin(virtue, sin, 0.8);
        assert!(outcome.sin_survives());
        assert!(outcome.binding().is_some());

        // A very weak roll can be resisted; that also never kills.
        let resisted = bind_or_banish_sin(DivinePower::God(sin.binding_god()), sin, 0.0);
        assert!(matches!(resisted, SinOutcome::Resisted { .. }));
        assert!(resisted.sin_survives());
    }

    // Strong divine power banishes; moderate binds.
    let banished = bind_or_banish_sin(DivinePower::God(God::Sun), Sin::Pride, 1.0);
    assert!(matches!(banished, SinOutcome::Banished { .. }));
    let bound = bind_or_banish_sin(DivinePower::God(God::Sun), Sin::Wrath, 0.4);
    assert!(matches!(bound, SinOutcome::Bound { .. }));

    // A player's faith state records temporary bindings.
    let mut faith = FaithState::default();
    let outcome = faith.use_power_on_sin(DivinePower::God(God::Sun), Sin::Pride, 1.0, 100.0);
    assert!(outcome.sin_survives());
    assert!(faith.sin_is_bound(Sin::Pride, 101.0));
    assert!(!faith.sin_is_bound(Sin::Pride, 100_000.0));
    assert!(faith.sin_bindings.iter().all(|b| b.turns > 0));
    assert!(matches!(
        faith.sin_bindings.last().map(|b| b.kind),
        Some(SinBindKind::Bound | SinBindKind::Banished)
    ));

    // Every sin has an opposing virtue and a binding god.
    for sin in ALL_SINS {
        assert!(Virtue::ALL.contains(&sin.opposing_virtue()));
        assert!(ALL_GODS.contains(&sin.binding_god()));
    }
}

fn place(kind: PlaceKind, layout: u8) -> PlaceInfo {
    PlaceInfo {
        id: format!("test-{kind:?}-{layout}"),
        name: "Testholm".to_string(),
        kind,
        center: Vec2::new(1200, -900),
        base_z: 40,
        radius: match kind {
            PlaceKind::Village => 28,
            PlaceKind::Town => 66,
            PlaceKind::City => 88,
            PlaceKind::Capital => 96,
            _ => 22,
        },
        layout,
        facing: Vec2::new(1, 0),
        realm: RealmStyle::from_seed(layout as u32),
    }
}

#[test]
fn temples_spawn_priest_acolyte_and_paladin_with_pray_and_sales() {
    for info in [
        place(PlaceKind::Town, 0),
        place(PlaceKind::Town, 1),
        place(PlaceKind::City, 0),
        place(PlaceKind::Capital, 2),
    ] {
        let people = plan_residents(&info);
        for role in TempleRole::ALL {
            let npc = people
                .iter()
                .find(|v| v.job == role.job())
                .unwrap_or_else(|| panic!("{} missing in {:?}", role.id(), info.kind));
            // Walk, pray and sell are all in the NPC day.
            assert!(!npc.name.is_empty());
            assert!(npc.trades(), "{} must sell blessings", role.id());
            let goods = npc.goods();
            let sells_blessing = goods.iter().any(|offer| {
                offer.item == "common.items.faith.holy_water"
                    || offer.item.starts_with("common.items.faith.blessing_")
            });
            assert!(sells_blessing, "{} sells no blessings", role.id());
            // Temple staff share the temple work spot.
            let priest = people
                .iter()
                .find(|v| v.job == VillagerJob::Priest)
                .unwrap();
            assert_eq!(npc.work, priest.work, "{} works away from the temple", role.id());
            assert_ne!(npc.home, npc.work);
            // The temple god has blessing goods and holy water.
            let god = God::for_place(&info);
            for item in temple_blessing_goods(god) {
                assert!(repo_read(&format!(
                    "assets/common/items/faith/{}.ron",
                    item.rsplit('.').next().unwrap()
                ))
                .is_some(), "missing temple good {item}");
            }
        }
    }

    // Temple NPCs walk in the morning, pray at midday, and sell in the afternoon.
    assert_eq!(temple_action(8.0), TempleAction::Walk);
    assert_eq!(temple_action(12.0), TempleAction::Pray);
    assert_eq!(temple_action(16.0), TempleAction::SellBlessings);
}

#[test]
fn kingdom_dedication_saves_and_reloads_with_bonus_and_relations() {
    let owner = Uuid::from_u128(1);
    let mut kingdom = Kingdom::new(
        Uuid::from_u128(10),
        "Hearthbinders".to_string(),
        owner,
        "Ada".to_string(),
        LandClaim::new(Vec3::new(0, 0, 0), 32),
        1,
    );
    assert!(kingdom.patron_god.is_none());
    assert_eq!(kingdom.patron_bonus(), Default::default());
    assert_eq!(kingdom.patron_relation_delta(&kingdom), 0);

    assert!(kingdom.dedicate_to_god(God::Harvest, 3));
    assert!(!kingdom.dedicate_to_god(God::Harvest, 4));
    assert_eq!(kingdom.patron_since_day, Some(3));
    assert_eq!(kingdom.patron_god, Some(God::Harvest));
    assert_eq!(kingdom.patron_bonus(), God::Harvest.town_bonus());
    assert!(kingdom.patron_bonus().farm_yield_percent > 0);

    let mut rival = Kingdom::new(
        Uuid::from_u128(11),
        "Ember Crown".to_string(),
        Uuid::from_u128(2),
        "Bran".to_string(),
        LandClaim::new(Vec3::new(200, 0, 0), 32),
        1,
    );
    rival.dedicate_to_god(God::Forge, 2);
    assert!(kingdom.patron_relation_delta(&rival) < 0);
    assert_eq!(kingdom.patron_relation_delta(&rival), -30);
    assert_eq!(patron_relation_delta(Some(God::Sun), Some(God::Sun)), 20);
    assert_eq!(patron_relation_delta(Some(God::Sun), Some(God::Storm)), -5);
    assert_eq!(patron_relation_delta(None, Some(God::Storm)), 0);

    // Save to the kingdom state format and reload it.
    let saved = ron::ser::to_string_pretty(&kingdom, ron::ser::PrettyConfig::default())
        .expect("serialize kingdom");
    let loaded: Kingdom = ron::from_str(&saved).expect("reload kingdom");
    assert_eq!(loaded.patron_god, Some(God::Harvest));
    assert_eq!(loaded.patron_since_day, Some(3));
    assert_eq!(loaded.patron_bonus(), kingdom.patron_bonus());
    assert_eq!(loaded.patron_relation_delta(&rival), -30);

    // Old saves without a patron god still load with no bonus.
    let old_save = saved
        .replace("patron_god: Some(Harvest)", "patron_god: None")
        .replace("patron_since_day: Some(3)", "patron_since_day: None");
    let old: Kingdom = ron::from_str(&old_save).expect("reload old kingdom");
    assert!(old.patron_god.is_none());
    assert_eq!(old.patron_bonus(), Default::default());
}
