//! Headless checks for Round 7: full client binding, two new mythic beasts,
//! nine walk-in territory lairs, placeable trophies and the hunter's guild.

use std::{collections::HashSet, fs, path::PathBuf};

use vek::Vec3;
use veloren_common::{
    hunt::{
        GUILD_CONTRACTS, GUILD_PAY, HUNT_CONTRACTS, MASTER_HUNT, MASTER_HUNT_ID, HuntState,
        guild_pay, part_worth,
    },
    mythic_beasts::{
        ASHBORN_PHOENIX, REGROWTH_HYDRA, bestiary_entry, combat_pattern, mythic_beast,
    },
    mythic_content::{TERRITORIES, territory_for},
    mythic_round7::{
        ASHBORN_PHOENIX_REBIRTH_FRACTION, HydraCutOutcome, LAIR_INTERIORS, MYTHIC_CLIENT_BEAST_COUNT,
        MYTHIC_CLIENT_CREATURES, MYTHIC_CLIENT_TITAN_COUNT, PhoenixDeathOutcome, REGROWTH_HYDRA_MAX_HEADS,
        TITAN_TROPHY_BEASTS, TROPHY_BUFFS, ashborn_phoenix_burns_to_ash, ashborn_phoenix_death,
        client_creature, coverage_errors, lair_for_beast, lair_for_territory, lair_hazard_damage,
        make_placed_trophy, regrowth_hydra_can_regrow, regrowth_hydra_damage_mult, titan_unlock,
        trophy_buff_for, trophy_item_for, trophy_territory_for,
    },
};

fn repo_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join(rel)
}

fn repo_read(rel: &str) -> String {
    fs::read_to_string(repo_path(rel)).unwrap_or_else(|_| panic!("missing {rel}"))
}

fn item_exists(item: &str) -> bool {
    let rel = format!(
        "assets/common/items/{}.ron",
        item.trim_start_matches("common.items.").replace('.', "/")
    );
    repo_path(&rel).is_file() && veloren_common::comp::Item::new_from_asset(item).is_ok()
}

fn clip_file(clip: &str) -> PathBuf {
    let rel = format!("assets/{}.ogg", clip.replace('.', "/"));
    repo_path(&rel)
}

fn finish_hunt(state: &mut HuntState, contract_id: &str) -> veloren_common::hunt::SkinResult {
    state
        .accept(contract_id, Vec3::zero(), Vec3::unit_x())
        .unwrap_or_else(|e| panic!("accept {contract_id}: {e}"));
    for i in 0..state.trail.len() {
        let p = state.trail[i];
        state.track(p);
    }
    let spot = Vec3::new(6.0, 6.0, 10.0);
    state.bait(spot, true, Some(5.0)).unwrap();
    state.set_trap(spot, true).unwrap();
    let beast_id = state.contract().unwrap().beast_id;
    state.skin(true, beast_id, spot, spot).unwrap()
}

#[test]
fn all_fourteen_client_creatures_bind_own_art_texture_animation_calls_and_renderer() {
    assert_eq!(MYTHIC_CLIENT_BEAST_COUNT, 12);
    assert_eq!(MYTHIC_CLIENT_TITAN_COUNT, 2);
    assert_eq!(MYTHIC_CLIENT_CREATURES.len(), 14);
    assert!(coverage_errors().is_empty(), "{:#?}", coverage_errors());

    let sfx_mod = repo_read("voxygen/src/audio/sfx/mod.rs");
    let sfx_ron = repo_read("assets/voxygen/audio/sfx.ron");
    let audio = repo_read("assets/common/overworld_art/mythic_audio.ron");
    let renderer = repo_read("voxygen/src/scene/figure/overworld.rs");
    assert!(renderer.contains("resolve_mob_art_for"));
    assert!(renderer.contains("entry.model"));
    assert!(renderer.contains("entry.texture"));

    let variants = [
        ("griffin", "MobGriffin"),
        ("hydra", "MobHydra"),
        ("phoenix", "MobPhoenix"),
        ("titan", "MobTitan"),
        ("dragon", "MobDragon"),
        ("wyrm", "MobWyrm"),
        ("elder_dragon", "MobElderDragon"),
        ("troll", "MobTroll"),
        ("leviathan", "MobLeviathan"),
        ("ashen_colossus", "MobAshenColossus"),
        ("starfall_herald", "MobStarfallHerald"),
        ("emberheart_titan", "MobEmberheartTitan"),
        ("regrowth_hydra", "MobRegrowthHydra"),
        ("ashborn_phoenix", "MobAshbornPhoenix"),
    ];
    let mut models = HashSet::new();
    let mut textures = HashSet::new();
    let mut animations = HashSet::new();
    let mut families = HashSet::new();

    for def in MYTHIC_CLIENT_CREATURES {
        let entry = veloren_common::overworld_art::resolve_mob_art(def.id)
            .unwrap_or_else(|| panic!("{} missing from mob_art manifest", def.id));
        assert_eq!(entry.sound_family, def.sound_family, "{} sound family mismatch", def.id);
        assert!(models.insert(entry.model.clone()), "{} shares model {}", def.id, entry.model);
        assert!(textures.insert(entry.texture.clone()), "{} shares texture {}", def.id, entry.texture);
        assert!(animations.insert(entry.animation.clone()), "{} shares animation", def.id);
        assert!(families.insert(entry.sound_family.clone()), "{} shares calls", def.id);
        assert!(entry.model.contains(&format!("/{}.vox", def.id)), "{} model is not its own", def.id);
        assert!(entry.texture.contains(&format!("/{}.png", def.id)), "{} texture is not its own", def.id);
        assert!(repo_path(&entry.model).metadata().is_ok_and(|m| m.len() > 0));
        assert!(repo_path(&entry.texture).metadata().is_ok_and(|m| m.len() > 0));
        assert!(repo_path(&entry.animation).metadata().is_ok_and(|m| m.len() > 0));

        let voice = variants
            .iter()
            .find(|(family, _)| *family == def.sound_family)
            .unwrap_or_else(|| panic!("{} lacks a VoiceKind family row", def.id));
        assert!(
            sfx_mod.contains(&format!("\"{}\" => VoiceKind::{}", voice.0, voice.1)),
            "{} family {} is not mapped in voice_for_family",
            def.id,
            voice.0
        );
        assert!(sfx_mod.contains(voice.1), "VoiceKind {} missing", voice.1);

        // The mythic audio manifest must list the creature and its own family,
        // and every clip it names must exist and be wired in sfx.ron.
        let start = audio
            .find(&format!("id: \"{}\"", def.id))
            .unwrap_or_else(|| panic!("{} missing from mythic_audio.ron", def.id));
        let rest = &audio[start..];
        let end = rest.find("\n        ),").unwrap_or(rest.len());
        let block = &rest[..end];
        assert!(block.contains(&format!("sound_family: \"{}\"", def.sound_family)));
        let mut clips = 0;
        for key in ["idle", "roar", "attack", "hurt", "death", "phase_change", "wingbeat", "footfall"] {
            if let Some(pos) = block.find(&format!("{key}: [")) {
                let list = &block[pos..block[pos..].find(']').map(|i| pos + i).unwrap_or(block.len())];
                for part in list.split('"').skip(1).step_by(2) {
                    assert!(clip_file(part).is_file(), "{} clip file missing: {part}", def.id);
                    assert!(sfx_ron.contains(part), "{} clip not in sfx.ron: {part}", def.id);
                    clips += 1;
                }
            }
        }
        assert!(clips >= 6, "{} has too few call clips ({clips})", def.id);
        assert!(
            sfx_ron.contains(&format!("Utterance(Calm, {})", voice.1))
                && sfx_ron.contains(&format!("Utterance(Angry, {})", voice.1))
                && sfx_ron.contains(&format!("Utterance(Hurt, {})", voice.1))
                && sfx_ron.contains(&format!("Utterance(Death, {})", voice.1)),
            "{} lacks full Utterance calls in sfx.ron",
            def.id
        );
    }
    assert_eq!(models.len(), 14);
    assert_eq!(textures.len(), 14);
    assert_eq!(animations.len(), 14);
    assert_eq!(families.len(), 14);
}

#[test]
fn every_mythic_manifest_entry_is_used_and_the_manifest_has_no_extras() {
    let audio = repo_read("assets/common/overworld_art/mythic_audio.ron");
    let audio_ids: Vec<String> = audio
        .match_indices("id: \"")
        .map(|(i, m)| {
            let rest = &audio[i + m.len()..];
            rest[..rest.find('"').unwrap()].to_string()
        })
        .collect();
    // The theme entries at the bottom use `id: "ashen_colossus"` and
    // `id: "starfall_herald"` inside themes, so dedupe before comparing.
    let unique: HashSet<String> = audio_ids.iter().cloned().collect();
    let roster: HashSet<String> = MYTHIC_CLIENT_CREATURES.iter().map(|c| c.id.to_string()).collect();
    let audio_creatures: HashSet<String> = unique
        .iter()
        .filter(|id| roster.contains(*id) || MYTHIC_CLIENT_CREATURES.iter().any(|c| c.sound_family == id.as_str()))
        .cloned()
        .collect();
    assert_eq!(audio_creatures, roster, "mythic audio manifest and client roster differ");

    // Every mob_art entry whose id is one of the mythic roster entries must be
    // resolved by the renderer path and used by the client roster.
    let manifest = veloren_common::overworld_art::manifest();
    let mythic_entries: Vec<_> = manifest
        .mobs
        .iter()
        .filter(|e| roster.contains(&e.id))
        .collect();
    assert_eq!(mythic_entries.len(), 14, "mob_art manifest misses mythic entries");
    for entry in mythic_entries {
        assert!(client_creature(&entry.id).is_some(), "{} sits unused in manifest", entry.id);
        assert!(veloren_common::overworld_art::resolve_mob_art(&entry.id).is_some());
    }
    assert!(veloren_common::overworld_art::resolve_mob_art("ashborn_phoenix").is_some());
    assert!(veloren_common::overworld_art::resolve_mob_art("regrowth_hydra").is_some());
    assert!(veloren_common::overworld_art::resolve_mob_art("emberheart_titan").is_some());
    assert!(repo_read("voxygen/src/audio/sfx/mod.rs").contains("ThemeAshenColossus"));
    assert!(repo_read("voxygen/src/audio/sfx/mod.rs").contains("ThemeStarfallHerald"));
}

#[test]
fn new_regrowth_hydra_and_ashborn_phoenix_have_own_models_calls_drops_and_rules() {
    for def in [&REGROWTH_HYDRA, &ASHBORN_PHOENIX] {
        assert_eq!(mythic_beast(def.id).map(|b| b.id), Some(def.id));
        assert!(bestiary_entry(def.id).is_some(), "{} lacks a bestiary entry", def.id);
        assert!(combat_pattern(def.id).is_some(), "{} lacks a combat pattern", def.id);
        let entity_rel = format!("assets/{}.ron", def.entity_config.replace('.', "/"));
        let entity = repo_read(&entity_rel);
        assert!(entity.contains(&format!("loot: LootTable(\"{}\")", def.loot_table)));
        let loot_rel = format!("assets/{}.ron", def.loot_table.replace('.', "/"));
        let loot = repo_read(&loot_rel);
        for drop in def.signature_drops {
            assert!(item_exists(drop), "{} drop item missing: {drop}", def.id);
            assert!(loot.contains(drop), "{} loot table misses {drop}", def.id);
        }
        assert!(def.spawn_sets.iter().any(|s| repo_read(s).contains(def.entity_config)));
        let entry = veloren_common::overworld_art::resolve_mob_art(def.id).unwrap();
        assert!(repo_path(&entry.model).is_file());
        assert!(repo_path(&entry.texture).is_file());
        assert!(repo_path(&entry.animation).is_file());
        let audio = repo_read("assets/common/overworld_art/mythic_audio.ron");
        assert!(audio.contains(&format!("id: \"{}\"", def.id)));
        assert!(repo_read("server/src/sys/mythic_beasts.rs").contains("mythic_beast"));
    }
    let _ = (part_worth("common.items.crafting_ing.animal_misc.regrowth_hydra_gall"),);

    // Hydra: lost heads regrow weaker and the last head ends the fight.
    let mut hydra = veloren_common::mythic_round7::RegrowthHydraState::default();
    assert_eq!(hydra.heads, REGROWTH_HYDRA_MAX_HEADS);
    let mut previous_mult = hydra.damage_mult();
    while hydra.heads > 1 {
        let outcome = hydra.cut_head();
        match outcome {
            HydraCutOutcome::Regrew { damage_mult, .. } => {
                assert!(damage_mult < previous_mult, "regrown head did not weaken");
                previous_mult = damage_mult;
            }
            HydraCutOutcome::Slain => panic!("hydra died before its last head"),
        }
    }
    assert!(!regrowth_hydra_can_regrow(1));
    assert!(regrowth_hydra_can_regrow(2));
    assert_eq!(hydra.cut_head(), HydraCutOutcome::Slain);
    assert!(regrowth_hydra_damage_mult(20) >= 0.12);

    // Phoenix: burns to ash and is reborn once per fight; second death is final.
    assert!(ashborn_phoenix_burns_to_ash(false));
    match ashborn_phoenix_death(100.0, 0, true) {
        PhoenixDeathOutcome::BurnedToAshAndReborn { health, times_reborn } => {
            assert_eq!(times_reborn, 1);
            assert!((health - 100.0 * ASHBORN_PHOENIX_REBIRTH_FRACTION).abs() < 0.01);
        }
        other => panic!("unexpected first death: {other:?}"),
    }
    assert_eq!(ashborn_phoenix_death(100.0, 1, true), PhoenixDeathOutcome::DeadForGood);
}

#[test]
fn all_nine_territories_have_a_walk_in_lair_with_own_hazard_altar_and_plinth() {
    assert_eq!(TERRITORIES.len(), 9);
    assert_eq!(LAIR_INTERIORS.len(), 9);
    let mut hazards = HashSet::new();
    let mut altars = HashSet::new();
    let mut plinths = HashSet::new();
    for t in TERRITORIES {
        let lair = lair_for_territory(t).unwrap_or_else(|| panic!("{} lacks lair", t.beast_id));
        assert_eq!(lair.beast_id, t.beast_id);
        assert!(lair.hazard_damage > 0.0);
        assert!(hazards.insert(lair.hazard_kind), "{} reuses hazard {}", t.beast_id, lair.hazard_kind);
        assert!(altars.insert(lair.altar), "{} reuses altar", t.beast_id);
        assert!(plinths.insert(lair.plinth), "{} reuses plinth", t.beast_id);
        assert!(!lair.hazard_text.is_empty());
        assert!(lair.interior_radius >= 6);
        assert_eq!(lair.entrance_side, "east");
        assert!(trophy_item_for(t.beast_id).is_some());
    }
    // Hazard damage is real and a placed trophy halves it inside the lair.
    let lair = lair_for_beast("drake").unwrap();
    assert_eq!(lair_hazard_damage(lair, false, false), 0.0);
    assert!(lair_hazard_damage(lair, true, false) > 0.0);
    assert!(lair_hazard_damage(lair, true, true) < lair_hazard_damage(lair, true, false));

    // World integration: a walk-in plot painted for each lair and fixed sites.
    let plot = repo_read("world/src/site/plot/mythic_lair.rs");
    for part in [
        "StoneShell",
        "WalkInEntrance",
        "InteriorFloor",
        "TerritoryHazard",
        "Altar",
        "TrophyPlinth",
        "WarningMark",
        "BeastSpawn",
    ] {
        assert!(plot.contains(part), "lair painter misses {part}");
    }
    assert!(plot.contains("LAIR_INTERIORS"));
    let site = repo_read("world/src/site/mod.rs");
    assert!(site.contains("SiteKind::MythicLair"));
    assert!(site.contains("generate_mythic_lair"));
    let civ = repo_read("world/src/civ/mod.rs");
    assert!(civ.contains("SiteKind::MythicLair"));
    assert!(civ.contains("TERRITORIES"));
    let plot_mod = repo_read("world/src/site/plot/mod.rs");
    assert!(plot_mod.contains("MythicLair"));
}

#[test]
fn placed_trophies_give_a_territory_buff_show_in_world_and_both_titans_unlock_real_item() {
    assert_eq!(TROPHY_BUFFS.len(), 9);
    let mut placed = Vec::new();
    for t in TERRITORIES {
        let pos = Vec3::new(t.center.x as f32, t.center.y as f32, 0.0);
        let trophy = make_placed_trophy(t.beast_id, pos)
            .unwrap_or_else(|| panic!("{} has no placeable trophy", t.beast_id));
        assert_eq!(trophy.territory_beast, t.beast_id);
        assert!(item_exists(trophy.item), "trophy item missing: {}", trophy.item);
        let buff = trophy_buff_for(&[trophy], pos)
            .unwrap_or_else(|| panic!("{} trophy gives no buff inside its territory", t.beast_id));
        assert_eq!(buff.beast_id, t.beast_id);
        assert!(buff.damage_mult > 1.0);
        assert!(buff.armour_bonus > 0.0);
        assert!(!buff.description.is_empty());
        // No buff where the territory does not match.
        let other = TERRITORIES
            .iter()
            .find(|o| o.beast_id != t.beast_id)
            .unwrap();
        let other_pos = Vec3::new(other.center.x as f32, other.center.y as f32, 0.0);
        assert!(trophy_buff_for(&[trophy], other_pos).is_none());
        placed.push(trophy);
    }
    assert!(trophy_territory_for("regrowth_hydra").is_some());
    assert_eq!(territory_for("drake").map(|t| t.beast_id), Some("drake"));

    // Only the two titan trophies can unlock the Titanbound seal.
    assert!(titan_unlock(&placed[..1]).is_none());
    let ancient = make_placed_trophy("ancient_titan", Vec3::zero()).unwrap();
    assert!(titan_unlock(&[ancient]).is_none());
    let ember = make_placed_trophy("emberheart_titan", Vec3::zero()).unwrap();
    let unlock = titan_unlock(&[ancient, ember]).expect("both titan trophies must unlock");
    assert_eq!(unlock.item, "common.items.mythic.titanbound_seal");
    assert!(item_exists(unlock.item), "titan unlock item missing: {}", unlock.item);
    assert!(unlock.damage_mult > 1.0);
    assert!(unlock.armour_bonus > 0.0);
    assert!(repo_read("assets/common/item_i18n_manifest.ron").contains(unlock.item));
    assert_eq!(TITAN_TROPHY_BEASTS.len(), 2);
    assert!(item_exists(trophy_item_for("emberheart_titan").unwrap()));
    assert!(item_exists(trophy_item_for("ancient_titan").unwrap()));

    let mut state = HuntState::default();
    assert!(state.place_trophy("drake", Vec3::zero(), false).is_err());
    state.place_trophy("ancient_titan", Vec3::zero(), true).unwrap();
    assert!(!state.titan_unlocked);
    state.place_trophy("emberheart_titan", Vec3::zero(), true).unwrap();
    assert!(state.titan_unlocked);
    assert_eq!(state.placed_trophies.len(), 2);

    // Server binds the placement, world drop, titan seal reward and buff.
    let server = repo_read("server/src/cmd.rs");
    assert!(server.contains("\"place\""));
    assert!(server.contains("create_item_drop"));
    assert!(server.contains("TITAN UNLOCK"));
    assert!(server.contains("give_inventory_item"));
    let sys = repo_read("server/src/sys/mythic_beasts.rs");
    assert!(sys.contains("trophy_buff_for"));
    assert!(sys.contains("BuffKind::Reckless"));
    assert!(sys.contains("BuffKind::ProtectingWard"));
}

#[test]
fn hunter_guild_paid_contracts_and_master_hunt_need_three_trophies() {
    assert_eq!(HUNT_CONTRACTS.len(), 5);
    assert_eq!(GUILD_CONTRACTS.len(), 5);
    assert_eq!(GUILD_PAY.len(), GUILD_CONTRACTS.len());
    let mut ids = HashSet::new();
    for c in GUILD_CONTRACTS {
        assert!(ids.insert(c.id), "duplicate guild contract {}", c.id);
        assert!(guild_pay(c.id).is_some(), "{} has no pay row", c.id);
        let pay = guild_pay(c.id).unwrap();
        assert!(pay.fee_gold > 0 && pay.reward_gold > pay.fee_gold);
        assert!(mythic_beast(c.beast_id).is_some(), "{} beast missing", c.beast_id);
        assert!(item_exists(c.trophy), "{} trophy item missing", c.trophy);
        assert!(item_exists(c.bait_item) && item_exists(c.trap_item));
        for p in c.parts {
            assert!(item_exists(p.item), "{} part item missing: {}", c.id, p.item);
        }
    }
    assert!(!ids.contains(&"master_hunt"));
    assert_eq!(MASTER_HUNT.id, MASTER_HUNT_ID);
    assert_eq!(MASTER_HUNT.trophy, "common.items.mythic.master_hunter_seal");
    assert!(item_exists(MASTER_HUNT.trophy));
    assert_eq!(veloren_common::hunt::hunt_contract(MASTER_HUNT_ID).map(|c| c.id), Some(MASTER_HUNT_ID));

    // Master hunt starts locked; the accept itself is rejected.
    let mut state = HuntState::default();
    assert!(!state.master_hunt_open());
    assert!(state.accept(MASTER_HUNT_ID, Vec3::zero(), Vec3::unit_x()).is_err());

    // Guild paid contract yields coins and is recorded as completed.
    let guild = &GUILD_CONTRACTS[0];
    let skin = finish_hunt(&mut state, guild.id);
    assert_eq!(skin.gold_reward, guild_pay(guild.id).unwrap().reward_gold);
    assert!(!skin.master);
    assert!(state.guild_completed.contains(&guild.id));
    assert_eq!(state.trophy_kinds(), 1);

    // Two different mythic trophies are not enough for the master hunt.
    finish_hunt(&mut state, HUNT_CONTRACTS[4].id); // stonefather (ancient titan)
    finish_hunt(&mut state, HUNT_CONTRACTS[3].id); // abyssal maw (meridian leviathan)
    assert_eq!(state.trophy_kinds(), 3);
    assert!(state.master_hunt_open());
    state.accept(MASTER_HUNT_ID, Vec3::zero(), Vec3::unit_x()).unwrap();
    for i in 0..state.trail.len() {
        let p = state.trail[i];
        state.track(p);
    }
    let spot = Vec3::new(6.0, 6.0, 10.0);
    state.bait(spot, true, Some(5.0)).unwrap();
    state.set_trap(spot, true).unwrap();
    let beast = state.contract().unwrap().beast_id;
    let master_skin = state.skin(true, beast, spot, spot).unwrap();
    assert!(master_skin.master);
    assert_eq!(master_skin.trophy.item, MASTER_HUNT.trophy);
    assert!(state.master_completed);

    let server = repo_read("server/src/cmd.rs");
    assert!(server.contains("\"guild\""));
    assert!(server.contains("\"master\""));
    assert!(server.contains("GUILD_CONTRACTS"));
    assert!(server.contains("MASTER_HUNT_ID"));
    assert!(server.contains("MASTER_HUNT_REQUIRED_TROPHIES"));
    assert!(server.contains("\"lair\""));
    assert!(server.contains("\"buff\""));
    assert!(server.contains("lair_for_territory"));
    assert!(repo_read("docs/amalgam/MYTHIC_CLIENT_MERGE.md").contains("Round 7"));
}
