//! Round 5 overworld content checks: minimum content sizes, real files,
//! reachability (spawn rule or recipe), contact sheets, and harvest/fishing
//! drop table wiring.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use veloren_common::{
    fishing::{self, Catch},
    overworld_blocks,
    overworld_round5::{self, ROUND5_RUIN_COUNT},
};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn has_spawn_or_recipe(spawn_rule: &str, recipe_key: &str) -> bool {
    !spawn_rule.trim().is_empty() || !recipe_key.trim().is_empty()
}

fn png_size(path: &Path) -> Option<(u32, u32, u64)> {
    let bytes = fs::read(path).ok()?;
    if bytes.len() < 24 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    Some((width, height, bytes.len() as u64))
}

fn is_ogg(path: &Path) -> bool {
    fs::read(path)
        .map(|bytes| bytes.len() > 400 && bytes.starts_with(b"OggS"))
        .unwrap_or(false)
}

#[test]
fn round5_content_meets_minimums_and_has_real_files() {
    let pets = overworld_round5::pets();
    assert!(pets.len() >= 6, "need at least 6 overworld pets, got {}", pets.len());
    assert_eq!(pets.len(), 6);

    let ruins = overworld_round5::ruins();
    assert!(ruins.len() >= 12, "need at least 12 ruins, got {}", ruins.len());
    assert_eq!(ruins.len(), ROUND5_RUIN_COUNT);

    let books = overworld_round5::books();
    assert!(books.len() >= 20, "need at least 20 books and notes, got {}", books.len());
    let mut titles = std::collections::HashSet::new();
    let mut bodies = std::collections::HashSet::new();
    for book in books {
        assert!(titles.insert(book.title.clone()), "duplicate book title {}", book.title);
        assert!(bodies.insert(book.body.clone()), "duplicate book body {}", book.id);
        assert!(
            book.body.split_whitespace().count() >= 25,
            "book {} has too little real text",
            book.id
        );
        let read = overworld_round5::read_book(&book.id).expect("readable book");
        assert!(read.contains(&book.title) && read.contains(&book.body));
    }

    let voice = overworld_round5::voice_lines();
    assert!(voice.len() >= 40, "need at least 40 voice lines, got {}", voice.len());
    let villagers = voice.iter().filter(|v| v.speaker == "Villager").count();
    let guards = voice.iter().filter(|v| v.speaker == "Guard").count();
    assert!(villagers >= 20, "need at least 20 villager lines, got {villagers}");
    assert!(guards >= 20, "need at least 20 guard lines, got {guards}");
    let mut lines = std::collections::HashSet::new();
    for v in voice {
        assert!(lines.insert(v.line.clone()), "duplicate voice line {}", v.id);
        assert!(
            is_ogg(&repo().join(&v.file)),
            "voice line {} missing real audio {}",
            v.id,
            v.file
        );
    }

    let cues = overworld_round5::ambience_cues().len() + overworld_round5::music_cues().len();
    assert!(cues >= 12, "need at least 12 new cues, got {cues}");
    let amb_text = fs::read_to_string(repo().join("assets/voxygen/audio/ambience.ron"))
        .expect("ambience manifest");
    for amb in overworld_round5::ambience_cues() {
        assert!(is_ogg(&repo().join(&amb.file)), "ambience {} missing audio", amb.id);
        assert!(amb_text.contains(&amb.path), "ambience {} not registered", amb.id);
    }
    let music_text = fs::read_to_string(repo().join("assets/voxygen/audio/soundtrack.ron"))
        .expect("soundtrack manifest");
    for music in overworld_round5::music_cues() {
        assert!(is_ogg(&repo().join(&music.file)), "music {} missing audio", music.id);
        assert!(music_text.contains(&music.path), "music {} not registered", music.id);
    }

    let furniture = overworld_round5::furniture();
    assert!(furniture.len() >= 30, "need at least 30 new furniture pieces, got {}", furniture.len());
    let catalog = overworld_blocks::catalog();
    for item in furniture {
        let def = catalog
            .blocks
            .iter()
            .find(|b| b.id == item.id)
            .unwrap_or_else(|| panic!("furniture {} missing from catalog", item.id));
        assert!(!def.existing, "furniture {} must be a new block", item.id);
        assert!(def.icon.is_some(), "furniture {} missing icon", item.id);
        for spec in [&def.textures.top, &def.textures.bottom, &def.textures.side] {
            let base = spec.strip_prefix("voxygen.").unwrap_or(spec).replace('.', "/");
            let file = repo().join("assets/voxygen").join(format!("{base}.png"));
            assert!(file.is_file(), "furniture {} missing texture {base}", item.id);
        }
    }

    for pet in pets {
        assert!(
            repo().join(&pet.model).is_file(),
            "pet {} missing model",
            pet.id
        );
        assert!(
            repo().join(&pet.texture).is_file(),
            "pet {} missing texture",
            pet.id
        );
        let model = fs::read(repo().join(&pet.model)).expect("pet model");
        assert!(model.starts_with(b"VOX "), "pet {} model is not a VOX file", pet.id);
        assert!(png_size(&repo().join(&pet.texture)).is_some(), "pet {} texture is not a PNG", pet.id);
        let drops = overworld_round5::roll_loot_table(&pet.drop_table, 11);
        assert!(!drops.is_empty(), "pet {} drop table did not roll an item", pet.id);
        let table_text = fs::read_to_string(repo().join(&pet.drop_file)).expect("pet drop file");
        assert!(table_text.contains("Item(\"common.items."), "pet {} drop table has no items", pet.id);
    }

    let errors = overworld_round5::content_errors();
    assert!(errors.is_empty(), "round 5 content errors:\n{}", errors.join("\n"));
}

#[test]
fn every_round5_entry_has_a_spawn_rule_or_recipe() {
    // A missing spawn rule and a missing recipe must fail the rule itself.
    assert!(!has_spawn_or_recipe("", ""));

    for pet in overworld_round5::pets() {
        assert!(
            has_spawn_or_recipe(&pet.spawn_rule, &pet.taming_item),
            "pet {} has no spawn rule and no recipe",
            pet.id
        );
    }
    for ruin in overworld_round5::ruins() {
        assert!(
            has_spawn_or_recipe(&ruin.spawn_rule, ""),
            "ruin {} has no spawn rule and no recipe",
            ruin.id
        );
        assert_eq!(ruin.spawn_rule, "overworld_places:ruin_small");
    }
    let recipes = fs::read_to_string(repo().join("assets/common/overworld_library_recipes.ron"))
        .expect("overworld library recipes");
    let catalog = overworld_blocks::catalog();
    for furn in overworld_round5::furniture() {
        assert!(
            has_spawn_or_recipe("", &furn.recipe_key),
            "furniture {} has no spawn rule and no recipe",
            furn.id
        );
        let output = format!("output: (\"{}\",", furn.item_id);
        assert!(
            recipes.contains(&format!("\"{}\":", furn.recipe_key)) && recipes.contains(&output),
            "furniture {} recipe {} does not craft {}",
            furn.id,
            furn.recipe_key,
            furn.item_id
        );
        assert!(catalog.blocks.iter().any(|b| b.id == furn.id), "furniture {} not in catalog", furn.id);
    }
    // The 12 new small ruins are added to the real overworld place spawn count.
    let places_src = fs::read_to_string(repo().join("world/src/layer/overworld_places.rs"))
        .expect("overworld_places.rs");
    assert!(
        places_src.contains("3 + common::overworld_round5::ROUND5_RUIN_COUNT"),
        "world place planner does not spawn the 12 new ruins"
    );
    assert!(ROUND5_RUIN_COUNT == 12);
}

#[test]
fn pet_follow_behaviour_moves_to_owner_and_stays() {
    for pet in overworld_round5::pets() {
        assert_eq!(pet.follow_mode, "Follow");
        let start = [0.0, 0.0, 0.0];
        let owner = [pet.max_follow_distance + 4.0, 0.0, 0.0];
        let next = overworld_round5::pet_follow_step(pet, owner, start, false, 0.5);
        let dist_start = (owner[0] * owner[0]).sqrt();
        let dist_next = ((owner[0] - next[0]).powi(2)).sqrt();
        assert!(dist_next < dist_start, "pet {} did not follow", pet.id);
        assert!(
            overworld_round5::pet_follow_step(pet, owner, start, true, 0.5) == start,
            "pet {} ignored stay mode",
            pet.id
        );
        let close = [pet.stay_distance * 0.5, 0.0, 0.0];
        assert!(
            overworld_round5::pet_follow_step(pet, [0.0; 3], close, false, 0.5) == close,
            "pet {} moved when already close enough",
            pet.id
        );
    }
}

#[test]
fn contact_sheets_exist_and_are_readable_png_files() {
    let faces = repo().join("docs/amalgam/OVERWORLD_ROUND4_BLOCK_FACES.png");
    let maps = repo().join("docs/amalgam/OVERWORLD_ROUND4_PBR_MAPS.png");
    let (w1, h1, l1) = png_size(&faces).expect("block face contact sheet PNG");
    let (w2, h2, l2) = png_size(&maps).expect("PBR map contact sheet PNG");
    assert!(w1 >= 2000 && h1 >= 3000, "face sheet too small: {w1}x{h1}");
    assert!(w2 >= 1600 && h2 >= 5000, "PBR sheet too small: {w2}x{h2}");
    assert!(l1 > 100_000 && l2 > 300_000, "contact sheets are suspiciously small");
    let script = fs::read_to_string(repo().join("scripts/make_overworld_contact_sheets.py"))
        .expect("contact sheet script");
    assert!(script.contains("label") && script.contains("210") && script.contains("630"));
}

#[test]
fn harvest_and_fishing_read_the_new_drop_tables() {
    // Fishing: every fish species rolls its own shipped table, and the server
    // catch flow calls Catch::capture_items, which reads that table.
    let fish_defs = fishing::all_fish();
    assert!(fish_defs.len() >= 15);
    for fish in fish_defs {
        let table_file = repo().join(format!("assets/common/loot_tables/fish/{}.ron", fish.id));
        let table_text = fs::read_to_string(&table_file).expect("fish drop table file");
        let drops = overworld_round5::roll_fish_catch(&fish.id, 3);
        assert!(!drops.is_empty(), "fish {} table rolled no drops", fish.id);
        let expected = format!("common.items.food.fish.{}", fish.id);
        assert!(
            table_text.contains(&expected) && drops.iter().any(|(_, item)| {
                item.item_definition_id().itemdef_id() == Some(expected.as_str())
            }),
            "fish {} drop table was not read",
            fish.id
        );
    }
    let caught = Catch::Fish("river_minnow").capture_items(5);
    assert!(
        caught.iter().any(|(_, item)| {
            item.item_definition_id().itemdef_id() == Some("common.items.food.fish.river_minnow")
        }),
        "fishing catch flow did not roll the river_minnow drop table"
    );
    let fishing_src = fs::read_to_string(repo().join("common/src/fishing.rs")).expect("fishing.rs");
    assert!(fishing_src.contains("overworld_round5::roll_fish_catch"));
    let server_play =
        fs::read_to_string(repo().join("server/src/events/play.rs")).expect("server play.rs");
    assert!(server_play.contains("capture_items"));

    // Harvest: plant tables and food tables are read on the crop harvest path.
    let plant_drops = overworld_round5::roll_plant_harvest("crop_carrot_ripe", 2);
    assert!(
        plant_drops.iter().any(|(_, item)| {
            item.item_definition_id().itemdef_id()
                == Some("common.items.overworld_library.crop_carrot_ripe")
        }),
        "plant drop table crop_carrot_ripe was not read"
    );
    let food_drops = overworld_round5::roll_food_harvest("common.items.food.carrot", 2)
        .expect("food table for carrot");
    assert!(
        food_drops.iter().any(|(_, item)| {
            item.item_definition_id().itemdef_id() == Some("common.items.food.carrot")
        }),
        "food drop table carrot was not read"
    );
    let harvest_drops = overworld_round5::roll_crop_harvest("carrot", "common.items.food.carrot", 2);
    assert!(
        harvest_drops.iter().any(|(_, item)| {
            item.item_definition_id().itemdef_id()
                == Some("common.items.overworld_library.crop_carrot_ripe")
        }),
        "crop harvest path did not read the plant drop table"
    );
    let apple_drops = overworld_round5::roll_crop_harvest("apple", "common.items.food.apple", 2);
    assert!(
        apple_drops.iter().any(|(_, item)| {
            item.item_definition_id().itemdef_id() == Some("common.items.food.apple")
        }),
        "crop harvest fallback did not read the food drop table"
    );
    let server_survival =
        fs::read_to_string(repo().join("server/src/events/survival.rs")).expect("server survival.rs");
    assert!(server_survival.contains("overworld_round5::roll_crop_harvest"));
}

#[test]
fn round5_counter_totals_are_in_range_and_documented() {
    let output = Command::new("python")
        .arg("scripts/content_counter.py")
        .arg("--json")
        .current_dir(repo())
        .output()
        .expect("run content counter");
    assert!(output.status.success(), "content counter failed");
    let value: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("counter JSON");
    let overworld = value["overworld"].as_u64().expect("overworld subtotal");
    assert!(
        (12_000..=20_000).contains(&overworld),
        "overworld subtotal {overworld} is not in the 12,000-20,000 range"
    );
    let types = value["types"].as_object().expect("type table");
    for (name, minimum) in [
        ("pets", 6),
        ("furniture", 103),
        ("structures", 36),
        ("ambience", 28),
        ("music cues", 82),
        ("voice lines", 127),
        ("books", 24),
    ] {
        let count = types[name]["overworld"].as_u64().expect("world count");
        assert!(count >= minimum, "{name} overworld count {count} is below {minimum}");
    }
    let check = Command::new("python")
        .arg("scripts/content_counter.py")
        .arg("--check")
        .current_dir(repo())
        .output()
        .expect("run content counter check");
    assert!(
        check.status.success(),
        "content counter --check failed: {}",
        String::from_utf8_lossy(&check.stderr)
    );
}
