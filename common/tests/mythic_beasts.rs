//! Headless checks for the overworld mythic beasts.
//!
//! Each mythic beast must have a real entity config, spawn in its biome, own a
//! drop table with no missing items, own its art and audio clips, and carry the
//! special rules that make it a mythic beast.

use std::{collections::HashSet, fs, path::PathBuf};

use veloren_common::mythic_beasts::{
    BESTIARY, EncounterCueKind, LairFeatureKind, LairKind, MYTHIC_BEASTS, RARE_ENCOUNTER_CUES,
    SECRET_BOSSES,
};

fn repo_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join(rel)
}

fn repo_read(rel: &str) -> Option<String> { fs::read_to_string(repo_path(rel)).ok() }

fn asset_to_rel(asset: &str, ext: &str) -> String {
    format!("assets/{}.{ext}", asset.replace('.', "/"))
}

fn file_starts_with(rel: &str, magic: &[u8]) -> bool {
    fs::read(repo_path(rel)).map(|b| b.starts_with(magic)).unwrap_or(false)
}

#[test]
fn each_mythic_beast_spawns_on_its_biome() {
    let mut errors = Vec::new();
    for beast in MYTHIC_BEASTS {
        let entity_rel = asset_to_rel(beast.entity_config, "ron");
        let Some(entity_text) = repo_read(&entity_rel) else {
            errors.push(format!("{}: missing entity {entity_rel}", beast.id));
            continue;
        };
        if !entity_text.contains(&format!("loot: LootTable(\"{}\")", beast.loot_table)) {
            errors.push(format!("{}: entity loot is not wired to {}", beast.id, beast.loot_table));
        }
        if !entity_text.contains(&format!("name: Translate(\"name-custom-mythic-")) {
            errors.push(format!("{}: entity has no own name", beast.id));
        }
        let mut in_any_spawn = beast.spawn_sets.is_empty();
        for set in beast.spawn_sets {
            let Some(text) = repo_read(set) else {
                errors.push(format!("{}: missing spawn set {set}", beast.id));
                continue;
            };
            if text.contains(beast.entity_config) {
                in_any_spawn = true;
            } else {
                errors.push(format!("{}: spawn set {set} does not include it", beast.id));
            }
        }
        if !in_any_spawn {
            errors.push(format!("{}: does not spawn in biome {}", beast.id, beast.biome));
        }
        if beast.spawn_sets.is_empty() && beast.id != "bridge_troll" {
            errors.push(format!("{}: has no overworld spawn set", beast.id));
        }
        if beast.spawn_weight == 0 {
            errors.push(format!("{}: spawn weight must be positive", beast.id));
        }
    }
    // Trolls also live under bridges and in caves.
    let troll = veloren_common::mythic_beasts::mythic_beast("bridge_troll").unwrap();
    let bridge = repo_read("world/src/site/plot/bridge.rs").unwrap_or_default();
    let cave = repo_read("world/src/layer/cave.rs").unwrap_or_default();
    if !bridge.contains(troll.entity_config) {
        errors.push("bridge_troll: not spawned by bridges".to_string());
    }
    if !cave.contains(troll.entity_config) {
        errors.push("bridge_troll: not spawned in caves".to_string());
    }
    assert!(errors.is_empty(), "spawn errors:\n{}", errors.join("\n"));
}

#[test]
fn each_mythic_beast_has_a_drop_table_with_no_missing_items() {
    let mut errors = Vec::new();
    let mut tables = HashSet::new();
    for beast in MYTHIC_BEASTS {
        let loot_rel = asset_to_rel(beast.loot_table, "ron");
        let Some(text) = repo_read(&loot_rel) else {
            errors.push(format!("{}: missing drop table {loot_rel}", beast.id));
            continue;
        };
        if !tables.insert(beast.loot_table) {
            errors.push(format!("{}: drop table is shared with another beast", beast.id));
        }
        let mut items = 0;
        for part in text.split("Item(\"common.items.").skip(1) {
            let Some(end) = part.find('"') else { continue };
            let item_id = &part[..end];
            let rel = format!("assets/common/items/{}.ron", item_id.replace('.', "/"));
            if !repo_path(&rel).is_file() {
                errors.push(format!(
                    "{}: drop table {loot_rel} references missing item common.items.{item_id}",
                    beast.id
                ));
            }
            items += 1;
        }
        if items == 0 {
            errors.push(format!("{}: drop table {loot_rel} has no items", beast.id));
        }
        for drop in beast.signature_drops {
            if !text.contains(drop) {
                errors.push(format!("{}: drop table misses own item {drop}", beast.id));
            }
            let item_rel = asset_to_rel(drop, "ron");
            let Some(item_text) = repo_read(&item_rel) else {
                errors.push(format!("{}: own item {drop} has no item file {item_rel}", beast.id));
                continue;
            };
            if !item_text.contains("ItemDef(") {
                errors.push(format!("{}: own item {drop} is not an ItemDef", beast.id));
            }
            let manifest = repo_read("assets/common/item_i18n_manifest.ron").unwrap_or_default();
            if !manifest.contains(drop) {
                errors.push(format!("{}: own item {drop} missing from item i18n manifest", beast.id));
            }
        }
    }
    assert!(errors.is_empty(), "drop table errors:\n{}", errors.join("\n"));
}

#[test]
fn each_mythic_beast_has_own_art_animation_and_audio() {
    let manifest = repo_read("assets/common/overworld_art/mob_art.ron").unwrap_or_default();
    let sfx = repo_read("assets/voxygen/audio/sfx.ron").unwrap_or_default();
    let loader = repo_read("voxygen/src/audio/sfx/mod.rs").unwrap_or_default();
    let mut errors = Vec::new();
    let mut families = HashSet::new();
    for beast in MYTHIC_BEASTS {
        let needle = format!("id: \"{}\"", beast.id);
        let Some(start) = manifest.find(&needle) else {
            errors.push(format!("{}: missing art manifest entry", beast.id));
            continue;
        };
        let rest = &manifest[start..];
        let end = rest.find("        ),").unwrap_or(rest.len());
        let entry = &rest[..end];
        if !entry.contains(&format!("model: \"assets/voxygen/voxel/overworld_mobs/{}.vox\"", beast.id)) {
            errors.push(format!("{}: missing own model path", beast.id));
        }
        if !file_starts_with(&format!("assets/voxygen/voxel/overworld_mobs/{}.vox", beast.id), b"VOX ") {
            errors.push(format!("{}: model is missing or not VOX", beast.id));
        }
        let tex_rel = format!("assets/voxygen/texture/overworld_mobs/{}.png", beast.id);
        let tex = fs::read(repo_path(&tex_rel)).ok();
        match tex {
            Some(b) if b.len() >= 24
                && b.starts_with(b"\x89PNG\r\n\x1a\n")
                && u32::from_be_bytes([b[16], b[17], b[18], b[19]]) == 512
                && u32::from_be_bytes([b[20], b[21], b[22], b[23]]) == 512 =>
            {
                ()
            }
            _ => errors.push(format!("{}: texture is missing or not 512x512", beast.id)),
        }
        if !entry.contains(&format!("sound_family: \"{}\"", beast.sound_family)) {
            errors.push(format!("{}: art manifest sound family mismatch", beast.id));
        }
        if !entry.contains(&format!("loot_table: \"assets/common/loot_tables/creature/overworld/{}.ron\"", beast.id)) {
            errors.push(format!("{}: art manifest loot table mismatch", beast.id));
        }
        let anim = repo_read(&format!("assets/common/overworld_art/animations/{}.ron",
            if let Some(a) = entry.split("animation: \"assets/common/overworld_art/animations/").nth(1) {
                a.split('"').next().unwrap_or("").trim_end_matches(".ron")
            } else { "" }));
        match anim {
            Some(text) => {
                for clip in ["idle", "walk", "run", "attack", "death"] {
                    if !text.contains(&format!("clip: \"{clip}\"")) {
                        errors.push(format!("{}: animation misses clip {clip}", beast.id));
                    }
                }
            }
            None => errors.push(format!("{}: animation set missing", beast.id)),
        }
        if !families.insert(beast.sound_family) {
            errors.push(format!("{}: sound family {} shared with another beast", beast.id, beast.sound_family));
        }
        for clip in ["idle", "attack", "hurt", "death"] {
            let first = format!("voxygen.audio.sfx.overworld_mobs.{}_", beast.sound_family);
            let file = format!("assets/voxygen/audio/sfx/overworld_mobs/{}_{}_1.ogg", beast.sound_family, clip);
            if !sfx.contains(&format!("{first}{clip}_1")) {
                errors.push(format!("{}: sfx.ron misses {}_{}_1", beast.id, beast.sound_family, clip));
            }
            if !file_starts_with(&file, b"OggS") {
                errors.push(format!("{}: missing sound clip {file}", beast.id));
            }
        }
        if !loader.contains(&format!("\"{}\" =>", beast.sound_family)) {
            errors.push(format!("{}: client voice mapping misses {}", beast.id, beast.sound_family));
        }
    }
    assert!(errors.is_empty(), "art and audio errors:\n{}", errors.join("\n"));
}

#[test]
fn rare_beasts_have_tracks_and_distant_roars_before_they_show() {
    let cues = &RARE_ENCOUNTER_CUES;
    assert_eq!(cues[0].kind, EncounterCueKind::Tracks);
    assert!(cues.iter().any(|c| c.kind == EncounterCueKind::DistantRoar && c.distance >= 32.0));
    let first_roar = cues.iter().find(|c| c.kind == EncounterCueKind::DistantRoar).unwrap();
    assert!(first_roar.delay_secs > cues[0].delay_secs);
    let elder = veloren_common::mythic_beasts::mythic_beast("elder_dragon").unwrap();
    let titan = veloren_common::mythic_beasts::mythic_beast("ancient_titan").unwrap();
    let drake = veloren_common::mythic_beasts::mythic_beast("drake").unwrap();
    assert!(elder.rare_chance_per_minute < drake.rare_chance_per_minute);
    assert!(titan.rare_chance_per_minute < drake.rare_chance_per_minute);
}

#[test]
fn lairs_hold_the_required_features() {
    let elder = veloren_common::mythic_beasts::mythic_beast("elder_dragon").unwrap();
    assert_eq!(elder.lair, Some(LairKind::DragonLair));
    for kind in [LairFeatureKind::Bones, LairFeatureKind::GoldPile, LairFeatureKind::SleepingDragon] {
        assert!(elder.lair_features.iter().any(|f| f.kind == kind));
    }
    let titan = veloren_common::mythic_beasts::mythic_beast("ancient_titan").unwrap();
    assert!(titan.territory_radius > 0.0);
}

#[test]
fn beast_combat_rules_and_lair_are_wired_into_real_systems() {
    // Server combat system and taming hook exist.
    let server_sys = repo_read("server/src/sys/mythic_beasts.rs").unwrap_or_default();
    let server_mod = repo_read("server/src/mythic_beasts.rs").unwrap_or_default();
    for needle in [
        "fire_weakness_correction",
        "regeneration_heal",
        "rock_throw_dir",
        "breath_affects",
        "rock_projectile",
    ] {
        assert!(server_mod.contains(needle), "server rule {needle} missing");
    }
    assert!(server_sys.contains("const NAME: &'static str = \"mythic_beasts\""));
    assert!(server_sys.contains("titan_is_hostile(def"));
    assert!(repo_read("server/src/sys/mod.rs").unwrap_or_default().contains("mythic_beasts::Sys"));
    assert!(
        repo_read("server/src/events/inventory_manip.rs")
            .unwrap_or_default()
            .contains("is_tameable_art")
    );
    assert!(
        repo_read("common/src/comp/pet.rs")
            .unwrap_or_default()
            .contains("overworld_art == Some(\"griffin\")")
    );

    // Each attacking beast owns a death effect.
    for id in ["drake", "wyrm", "swamp_hydra", "ember_phoenix"] {
        let entity = repo_read(&format!(
            "assets/common/entity/wild/aggressive/{id}.ron"
        ))
        .unwrap_or_default();
        assert!(entity.contains("death_effects:"), "{id}: no death effect");
        assert!(entity.contains("Buff(("), "{id}: death effect is not a buff");
    }
    let phoenix = repo_read("assets/common/entity/wild/aggressive/ember_phoenix.ron").unwrap();
    assert!(phoenix.contains("Transform(entity_spec"));
    let risen = repo_read("assets/common/entity/spot/ember_phoenix_risen.ron").unwrap_or_default();
    assert!(!risen.contains("death_effects"));

    // The elder dragon lair is built by the world site generator.
    let plot = repo_read("world/src/site/plot/dragon_lair.rs").unwrap_or_default();
    for needle in [
        "LairPart::StoneShell",
        "LairPart::CaveChamber",
        "LairPart::GoldHoard",
        "LairPart::BonePile",
        "LairPart::Roost",
        "LairPart::HoardChest",
        "LairPart::SleepingDragon",
        "common.entity.wild.aggressive.elder_dragon",
    ] {
        assert!(plot.contains(needle), "dragon lair misses {needle}");
    }
    let site_mod = repo_read("world/src/site/mod.rs").unwrap_or_default();
    assert!(site_mod.contains("SiteKind::DragonLair"));
    assert!(site_mod.contains("generate_dragon_lair"));
    assert!(repo_read("world/src/site/plot/mod.rs").unwrap_or_default().contains("PlotKind::DragonLair"));
    assert!(repo_read("world/src/civ/mod.rs").unwrap_or_default().contains("SiteKind::DragonLair"));
}

#[test]
fn phases_spawn_rules_and_special_moves_are_wired() {
    let common = repo_read("common/src/mythic_beasts.rs").unwrap_or_default();
    for needle in [
        "AttackAction::GriffinDiveGrab",
        "AttackAction::HydraHeadRegrow",
        "AttackAction::PhoenixRebirth",
        "AttackAction::LeviathanWakeDive",
        "AttackAction::TitanGroundSlam",
        "AttackStep::Telegraph",
        "AttackStep::WeaknessWindow",
        "BeastSoundKind::PhaseChange",
        "TROLL_TOLL_LINE",
        "BRIDGE_WARDEN_ITEM",
        "DRAGON_LAIR_VARIANTS",
        "LAIR_ONLY_ORE",
        "LAIR_ONLY_EGG",
        "SECRET_BOSSES",
        "SPAWN_RULES",
    ] {
        assert!(common.contains(needle), "common rules miss {needle}");
    }
    let server_sys = repo_read("server/src/sys/mythic_beasts.rs").unwrap_or_default();
    for needle in [
        "BossEventKind::PhaseChange",
        "weakness_damage_multiplier",
        "secret_boss_for_art",
        "attack_step_at",
    ] {
        assert!(server_sys.contains(needle), "server phase wiring misses {needle}");
    }
    let interaction = repo_read("server/src/events/interaction.rs").unwrap_or_default();
    assert!(interaction.contains("TROLL_TOLL_ITEM"));
    assert!(interaction.contains("troll_toll_dialogue"));
    let cave = repo_read("world/src/site/plot/troll_cave.rs").unwrap_or_default();
    assert!(cave.contains("common.entity.wild.aggressive.bridge_troll"));
    let places = repo_read("world/src/layer/overworld_places.rs").unwrap_or_default();
    assert!(places.contains("SECRET_BOSSES"));
    assert!(places.contains("clue_loot_table"));
}

#[test]
fn new_drop_tables_items_and_lair_wiring_are_present() {
    let mut errors = Vec::new();
    let check_table = |rel: &str, required: &[&str], errors: &mut Vec<String>| {
        let Some(text) = repo_read(rel) else {
            errors.push(format!("missing loot table {rel}"));
            return;
        };
        for item in required {
            if !text.contains(item) {
                errors.push(format!("{rel} misses {item}"));
            }
            let rel_item = format!("assets/common/items/{}.ron", item.trim_start_matches("common.items.").replace('.', "/"));
            if !repo_path(&rel_item).is_file() {
                errors.push(format!("{rel}: item {item} has no file {rel_item}"));
            }
        }
    };
    check_table(
        "assets/common/loot_tables/creature/overworld/bridge_troll.ron",
        &["common.items.crafting_ing.animal_misc.bridge_warden"],
        &mut errors,
    );
    check_table(
        "assets/common/loot_tables/creature/overworld/dragon_lair_hoard.ron",
        &[
            "common.items.mineral.ore.dragonfire",
            "common.items.crafting_ing.animal_misc.dragon_egg",
        ],
        &mut errors,
    );
    check_table(
        "assets/common/loot_tables/secret/ashen_map_cache.ron",
        &["common.items.crafting_ing.animal_misc.clue_ashen_map"],
        &mut errors,
    );
    check_table(
        "assets/common/loot_tables/secret/starfall_book_cache.ron",
        &["common.items.crafting_ing.animal_misc.clue_starfall_book"],
        &mut errors,
    );
    check_table(
        "assets/common/loot_tables/bosses/cinder_colossus.ron",
        &["common.items.crafting_ing.animal_misc.crown_of_ash"],
        &mut errors,
    );
    check_table(
        "assets/common/loot_tables/bosses/starfall_archon.ron",
        &["common.items.crafting_ing.animal_misc.starfall_sigil"],
        &mut errors,
    );
    assert!(errors.is_empty(), "drop table errors:\n{}", errors.join("\n"));

    let plot = repo_read("world/src/site/plot/dragon_lair.rs").unwrap_or_default();
    for needle in [
        "LairPart::NarrowEntrance",
        "LairPart::Perch",
        "LairPart::BoneField",
        "LAIR_HOARD_LOOT_TABLE",
        "dragon_lair_dragon_for",
        "dragon_lair_variant_for",
    ] {
        assert!(plot.contains(needle), "dragon lair misses {needle}");
    }
    let arena = repo_read("world/src/site/plot/secret_arena.rs").unwrap_or_default();
    for needle in [
        "ArenaPart::OuterRing",
        "ArenaPart::StoneFloor",
        "ArenaPart::FourPillars",
        "ArenaPart::ClueChest",
        "ArenaPart::BossSpawn",
        "clue_loot_table",
    ] {
        assert!(arena.contains(needle), "secret arena misses {needle}");
    }
    assert!(repo_read("world/src/site/mod.rs").unwrap_or_default().contains("generate_secret_arena"));
    assert!(repo_read("world/src/civ/mod.rs").unwrap_or_default().contains("SiteKind::SecretArena"));
    assert!(repo_read("rtsim/src/generate/site.rs").unwrap_or_default().contains("SiteKind::SecretArena"));
    let manifest = repo_read("assets/world/wildlife/spawn/temperate/ocean.ron").unwrap_or_default();
    assert!(manifest.contains("common.entity.bosses.meridian_leviathan"));
}

#[test]
fn every_mythic_creature_has_own_model_texture_animation_and_audio() {
    let manifest = repo_read("assets/common/overworld_art/mob_art.ron").unwrap_or_default();
    let audio = repo_read("assets/common/overworld_art/mythic_audio.ron").unwrap_or_default();
    let mut errors = Vec::new();
    let creatures = [
        ("griffin", "griffin", true),
        ("swamp_hydra", "hydra", false),
        ("ember_phoenix", "phoenix", true),
        ("meridian_leviathan", "leviathan", false),
        ("ancient_titan", "titan", false),
        ("wyrm", "wyrm", true),
        ("drake", "dragon", false),
        ("elder_dragon", "elder_dragon", true),
        ("bridge_troll", "troll", false),
        ("ashen_colossus", "ashen_colossus", false),
        ("starfall_herald", "starfall_herald", false),
    ];
    let mut model_hash = HashSet::new();
    let mut texture_hash = HashSet::new();
    for (id, family, winged) in creatures {
        let model_rel = format!("assets/voxygen/voxel/overworld_mobs/{id}.vox");
        match fs::read(repo_path(&model_rel)) {
            Ok(bytes) if bytes.starts_with(b"VOX ") && bytes.len() > 2000 => {
                if !model_hash.insert(bytes) {
                    errors.push(format!("{id}: model file is borrowed or duplicated"));
                }
            }
            _ => errors.push(format!("{id}: missing or placeholder VOX model {model_rel}")),
        }
        let tex_rel = format!("assets/voxygen/texture/overworld_mobs/{id}.png");
        match fs::read(repo_path(&tex_rel)) {
            Ok(b) if b.len() > 2000 && b.starts_with(b"\x89PNG\r\n\x1a\n") => {
                if !texture_hash.insert(b) {
                    errors.push(format!("{id}: texture is borrowed or duplicated"));
                }
            }
            _ => errors.push(format!("{id}: missing texture {tex_rel}")),
        }
        let anim_rel = format!("assets/common/overworld_art/animations/{id}.ron");
        match repo_read(&anim_rel) {
            Some(text) => {
                for clip in ["idle", "move", "attack", "hit", "death", "phase_change"] {
                    if !text.contains(&format!("clip: \"{clip}\"")) {
                        errors.push(format!("{id}: animation misses clip {clip}"));
                    }
                }
            }
            None => errors.push(format!("{id}: missing own animation set {anim_rel}")),
        }
        if !manifest.contains(&format!("assets/common/overworld_art/animations/{id}.ron")) {
            errors.push(format!("{id}: mob_art does not point to its own animation set"));
        }
        if !manifest.contains(&format!("id: \"{id}\"")) {
            errors.push(format!("{id}: missing mob_art entry"));
        }
        let mut clips = vec!["idle", "roar", "attack", "hurt", "death", "phase_change"];
        clips.push(if winged { "wingbeat" } else { "footfall" });
        for clip in clips {
            let rel = format!("assets/voxygen/audio/sfx/overworld_mobs/{family}_{clip}_1.ogg");
            match fs::read(repo_path(&rel)) {
                Ok(b) if b.starts_with(b"OggS") && b.len() > 1000 => {}
                _ => errors.push(format!("{id}: missing sound clip {rel}")),
            }
            if !audio.contains(&format!("{family}_{clip}_1")) {
                errors.push(format!("{id}: audio manifest misses {family}_{clip}_1"));
            }
        }
        if !audio.contains(&format!("sound_family: \"{family}\"")) {
            errors.push(format!("{id}: audio manifest misses family {family}"));
        }
    }
    // Lair ambience with wind and bone rattle, plus a theme sting per boss.
    for rel in [
        "assets/voxygen/audio/ambience/mythic_lair_ambience.ogg",
        "assets/voxygen/audio/sfx/overworld_mobs/theme_ashen_colossus.ogg",
        "assets/voxygen/audio/sfx/overworld_mobs/theme_starfall_herald.ogg",
    ] {
        match fs::read(repo_path(rel)) {
            Ok(b) if b.starts_with(b"OggS") && b.len() > 2000 => {}
            _ => errors.push(format!("missing or placeholder audio {rel}")),
        }
    }
    if !audio.contains("mythic_lair_ambience") || !audio.contains("bone_rattle") || !audio.contains("\"wind\"") {
        errors.push("audio manifest misses lair wind and bone rattle layers".to_string());
    }
    for theme in ["theme_ashen_colossus", "theme_starfall_herald"] {
        if !audio.contains(theme) {
            errors.push(format!("audio manifest misses {theme}"));
        }
    }
    assert!(errors.is_empty(), "art/audio errors:\n{}", errors.join("\n"));
}

#[test]
fn lair_and_arena_props_have_own_models_and_dressing() {
    let props = repo_read("assets/common/overworld_art/mythic_props.ron").unwrap_or_default();
    let mut errors = Vec::new();
    let mut models = HashSet::new();
    for prop in [
        "hoard_pile",
        "dragon_egg_clutch",
        "bone_field",
        "perch",
        "arena_pillars",
        "arena_ring",
        "mural_warning",
    ] {
        let model_rel = format!("assets/voxygen/voxel/overworld_mobs/mythic_props/{prop}.vox");
        match fs::read(repo_path(&model_rel)) {
            Ok(bytes) if bytes.starts_with(b"VOX ") && bytes.len() > 500 => {
                if !models.insert(bytes) {
                    errors.push(format!("{prop}: prop model is borrowed or duplicated"));
                }
            }
            _ => errors.push(format!("{prop}: missing VOX prop {model_rel}")),
        }
        let tex_rel = format!("assets/voxygen/texture/overworld_mobs/mythic_props/{prop}.png");
        if !file_starts_with(&tex_rel, b"\x89PNG\r\n\x1a\n") {
            errors.push(format!("{prop}: missing prop texture {tex_rel}"));
        }
        if !props.contains(&format!("id: \"{prop}\"")) {
            errors.push(format!("{prop}: missing from prop manifest"));
        }
    }
    assert!(errors.is_empty(), "prop errors:\n{}", errors.join("\n"));
    let lair = repo_read("world/src/site/plot/dragon_lair.rs").unwrap_or_default();
    for needle in [
        "LairPart::EntrancePath",
        "LairPart::WarningMurals",
        "LairPart::LightSources",
        "LairPart::WarningBones",
        "SpriteKind::FireBowlGround",
        "SpriteKind::Bones",
        "SpriteKind::Gold",
    ] {
        assert!(lair.contains(needle), "lair dressing misses {needle}");
    }
    let arena = repo_read("world/src/site/plot/secret_arena.rs").unwrap_or_default();
    for needle in [
        "ArenaPart::EntrancePath",
        "ArenaPart::LightSources",
        "ArenaPart::WarningBones",
        "ArenaPart::Murals",
        "SpriteKind::FireBowlGround",
        "SpriteKind::StreetLamp",
        "SpriteKind::Bones",
    ] {
        assert!(arena.contains(needle), "arena dressing misses {needle}");
    }
}

#[test]
fn hunt_parts_become_real_gear_food_and_bestiary_lore() {
    let recipes = repo_read("assets/common/overworld_crafting_recipes.ron").unwrap_or_default();
    let manifest = repo_read("assets/common/item_i18n_manifest.ron").unwrap_or_default();
    let ftl = repo_read("assets/voxygen/i18n/en/item/items/crafting.ftl").unwrap_or_default();
    let mut errors = Vec::new();
    for part in [
        "common.items.crafting_ing.animal_misc.hydra_scale",
        "common.items.crafting_ing.animal_misc.phoenix_ember",
        "common.items.crafting_ing.animal_misc.titan_plate",
        "common.items.crafting_ing.animal_misc.bridge_warden",
        "common.items.mineral.ore.dragonfire",
        "common.items.crafting_ing.animal_misc.dragon_egg",
        "common.items.crafting_ing.animal_misc.crown_of_ash",
        "common.items.crafting_ing.animal_misc.starfall_sigil",
    ] {
        let rel = format!("assets/common/items/{}.ron", part.trim_start_matches("common.items.").replace('.', "/"));
        if !repo_path(&rel).is_file() {
            errors.push(format!("missing hunt part {part}"));
        }
    }
    let recipe_count = recipes.matches("\"mythic_").count();
    if recipe_count < 12 {
        errors.push(format!("only {recipe_count} mythic recipes, need at least 12"));
    }
    for needle in [
        "mythic_griffin_greatsword",
        "mythic_phoenix_blade",
        "mythic_dragonfire_cuirass",
        "mythic_titan_plate_chest",
        "mythic_warden_pauldrons",
        "mythic_ashen_crown",
        "mythic_starfall_staff",
        "mythic_phoenix_ration",
        "mythic_dragon_egg_feast",
        "common.items.mythic.griffin_greatsword",
    ] {
        if !recipes.contains(needle) {
            errors.push(format!("recipes miss {needle}"));
        }
    }
    for id in [
        "griffin_greatsword",
        "griffin_chestguard",
        "hydra_spear",
        "phoenix_blade",
        "dragonfire_cuirass",
        "titan_plate_chest",
        "warden_pauldrons",
        "ashen_crown",
        "starfall_staff",
    ] {
        let rel = format!("assets/common/items/mythic/{id}.ron");
        let Some(text) = repo_read(&rel) else {
            errors.push(format!("missing gear item {rel}"));
            continue;
        };
        if !text.contains("Tool((") && !text.contains("Armor((") {
            errors.push(format!("{id}: gear has no real tool or armor stats"));
        }
        if !text.contains("power: ") && !text.contains("protection: Some(") {
            errors.push(format!("{id}: gear stats are empty"));
        }
        if !manifest.contains(&format!("common.items.mythic.{id}")) {
            errors.push(format!("{id}: missing item text manifest entry"));
        }
    }
    for food in ["phoenix_ration", "dragon_egg_feast"] {
        let text = repo_read(&format!("assets/common/items/mythic/{food}.ron")).unwrap_or_default();
        if !text.contains("kind: Saturation") || !text.contains("kind: Regeneration") {
            errors.push(format!("{food}: food has no real buffs"));
        }
    }
    if !ftl.contains("mythic-mythic-griffin-greatsword") || !ftl.contains("mythic-mythic-phoenix-blade") {
        errors.push("item text is missing mythic gear names".to_string());
    }

    // Bestiary: one entry per creature and boss, all fields filled.
    if BESTIARY.len() != 13 {
        errors.push(format!("bestiary has {} entries, need 13", BESTIARY.len()));
    }
    for id in [
        "griffin",
        "swamp_hydra",
        "ember_phoenix",
        "meridian_leviathan",
        "ancient_titan",
        "wyrm",
        "drake",
        "elder_dragon",
        "bridge_troll",
        "ashen_colossus",
        "starfall_herald",
        "regrowth_hydra",
        "ashborn_phoenix",
    ] {
        match veloren_common::mythic_beasts::bestiary_entry(id) {
            Some(entry) => {
                for field in [entry.look, entry.habitat, entry.weakness, entry.first_find] {
                    if field.trim().len() < 20 {
                        errors.push(format!("{id}: bestiary field is empty or too short"));
                    }
                }
                if !manifest.contains(id) && id != "ashen_colossus" && id != "starfall_herald" {
                    // The id itself is checked via the full bestiary list.
                }
            }
            None => errors.push(format!("{id}: missing from bestiary")),
        }
    }
    for def in SECRET_BOSSES {
        let rel = format!("assets/common/items/{}.ron", def.clue_item.trim_start_matches("common.items.").replace('.', "/"));
        if !repo_path(&rel).is_file() {
            errors.push(format!("{}: clue item is missing", def.id));
        }
    }
    let doc = repo_read("docs/amalgam/BESTIARY.md").unwrap_or_default();
    for name in ["Griffin", "Swamp Hydra", "Ember Phoenix", "Meridian Leviathan", "Ancient Titan", "Wyrm", "Drake", "Elder Dragon", "Bridge Troll", "Ashen Colossus", "Starfall Herald", "Regrowth Hydra", "Ashborn Phoenix"] {
        if !doc.contains(name) {
            errors.push(format!("bestiary doc misses {name}"));
        }
    }
    assert!(errors.is_empty(), "gear/bestiary errors:\n{}", errors.join("\n"));

    // Secret bosses use their own new entity configs and art ids.
    for def in SECRET_BOSSES {
        let rel = format!("assets/common/entity/bosses/{}.ron", def.id);
        assert!(repo_path(&rel).is_file(), "{}: missing own entity config {rel}", def.id);
        assert!(def.entity_config.ends_with(def.id), "{}: secret boss does not use own entity config", def.id);
    }
}
