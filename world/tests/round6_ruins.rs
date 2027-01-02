//! Round 6 headless checks for the 12 new overworld ruins:
//! fresh world generation, positions, unique loot, no town overlap and a
//! failure if any ruin has no loot.

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

use common::{
    overworld_round5,
    terrain::{SpriteKind, TerrainChunk},
    vol::{ReadVol, RectVolSize},
};
use vek::{Vec2, Vec3};
use veloren_world::{
    IndexOwned, IndexRef, World,
    layer::overworld_places::{
        Place, PlaceKind, PlacesPlan, RUIN_SMALL_COUNT, place_bounds, round5_ruin_for_layout,
        small_ruin_loot,
    },
    sim::{DEFAULT_WORLD_MAP, DEFAULT_WORLD_SEED, FileOpts, WorldOpts},
};

const CHUNK: i32 = 32;
const NEW_LAYOUTS: std::ops::RangeInclusive<u8> = 3..=14;

fn assets_dir() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets") }

fn generate_world(seed: u32) -> (World, IndexOwned) {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    World::generate(
        seed,
        WorldOpts {
            seed_elements: true,
            world_file: FileOpts::LoadAsset(DEFAULT_WORLD_MAP.into()),
            calendar: None,
        },
        &pool,
        &|_| {},
    )
}

fn ensure_chunk(
    world: &World,
    index: IndexRef,
    chunks: &mut HashMap<Vec2<i32>, TerrainChunk>,
    wpos: Vec2<i32>,
) -> Vec2<i32> {
    let cp = wpos.map(|e| e.div_euclid(CHUNK));
    chunks.entry(cp).or_insert_with(|| {
        world
            .generate_chunk(index, cp, None, || false, None)
            .expect("chunk generation should not stop")
            .0
    });
    cp
}

/// The 24 tome item short names: 20 Round 5 books/notes plus 4 new notes.
fn expected_tome_shorts() -> Vec<String> {
    let mut shorts: Vec<String> = overworld_round5::books()
        .iter()
        .map(|book| {
            book.id
                .strip_prefix("book_")
                .or_else(|| book.id.strip_prefix("note_"))
                .unwrap_or(&book.id)
                .to_string()
        })
        .collect();
    shorts.extend(
        ["starfall_cache", "ruin_warning", "old_road", "harbour_tide"]
            .into_iter()
            .map(str::to_string),
    );
    shorts.sort();
    shorts.dedup();
    shorts
}

fn loot_table_path(table_id: &str) -> Result<PathBuf, String> {
    let relative = table_id
        .strip_prefix("common.loot_tables.")
        .ok_or_else(|| format!("not a common loot table id: {table_id}"))?;
    Ok(assets_dir()
        .join("common")
        .join("loot_tables")
        .join(relative.replace('.', "/") + ".ron"))
}

fn item_path(item_id: &str) -> Result<PathBuf, String> {
    let relative = item_id
        .strip_prefix("common.items.")
        .ok_or_else(|| format!("not a common item id: {item_id}"))?;
    Ok(assets_dir()
        .join("common")
        .join("items")
        .join(relative.replace('.', "/") + ".ron"))
}

/// Extract `Item("...")` ids from loot table RON text.
fn parse_loot_items(text: &str) -> Result<Vec<String>, String> {
    let body: String = text
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    let trimmed = body.trim();
    if trimmed.is_empty() || !trimmed.starts_with('[') || !trimmed.ends_with(']') {
        return Err("loot table is not a RON list".to_string());
    }
    let inner = &trimmed[1..trimmed.len() - 1];
    if inner.trim().is_empty() {
        return Err("loot table is empty".to_string());
    }
    let mut items = Vec::new();
    let mut rest = body.as_str();
    while let Some(start) = rest.find("Item(\"") {
        let after = &rest[start + "Item(\"".len()..];
        let Some(end) = after.find('"') else {
            return Err("unterminated Item string in loot table".to_string());
        };
        items.push(after[..end].to_string());
        rest = &after[end + 1..];
    }
    if items.is_empty() {
        return Err("loot table has no Item entries".to_string());
    }
    Ok(items)
}

/// Validate a ruin loot table: it must exist, contain at least one drop, and
/// every dropped item must exist in assets. A missing or empty table is an
/// error, so a ruin with no loot fails its test.
fn validate_ruin_loot(table_id: &str) -> Result<Vec<String>, String> {
    let path = loot_table_path(table_id)?;
    let text = fs::read_to_string(&path).map_err(|e| {
        format!(
            "loot table {table_id} is missing at {}: {e}",
            path.display()
        )
    })?;
    let items = parse_loot_items(&text)?;
    for item in &items {
        let item_file = item_path(item)?;
        if !item_file.is_file() {
            return Err(format!(
                "loot table {table_id} drops missing item {item} ({})",
                item_file.display()
            ));
        }
    }
    Ok(items)
}

fn bounds_overlap(
    (a_min, a_max): (Vec2<i32>, Vec2<i32>),
    (b_min, b_max): (Vec2<i32>, Vec2<i32>),
) -> bool {
    a_min.x <= b_max.x && a_max.x >= b_min.x && a_min.y <= b_max.y && a_max.y >= b_min.y
}

fn new_ruins(plan: &PlacesPlan) -> Vec<&Place> {
    plan.places_of(PlaceKind::RuinSmall)
        .filter(|place| NEW_LAYOUTS.contains(&place.layout))
        .collect()
}

fn verify_new_ruins(plan: &PlacesPlan, check_boxes: bool) -> Vec<(String, Vec3<i32>, String)> {
    let small: Vec<&Place> = plan.places_of(PlaceKind::RuinSmall).collect();
    assert_eq!(
        small.len(),
        RUIN_SMALL_COUNT,
        "expected {RUIN_SMALL_COUNT} small ruins, got {}",
        small.len()
    );
    // The 3 original small ruins keep layouts 0..=2.
    for layout in 0..=2u8 {
        assert!(
            small.iter().any(|place| place.layout == layout),
            "original small ruin layout {layout} is missing"
        );
        assert_eq!(
            small_ruin_loot(layout),
            Some("common.loot_tables.spot.jungle_ruin"),
            "original ruin layout {layout} must keep the shared jungle ruin loot"
        );
    }
    let ruins = new_ruins(plan);
    assert_eq!(ruins.len(), 12, "expected 12 new Round 5 small ruins");

    let mut layouts = HashSet::new();
    let mut table_ids = HashSet::new();
    let mut ruin_ids = HashSet::new();
    let mut tome_assignments: HashMap<String, String> = HashMap::new();
    let towns: Vec<&Place> = plan.places_of(PlaceKind::Town).collect();
    assert!(!towns.is_empty(), "world must have towns to check overlap");

    let mut rows = Vec::new();
    for place in &ruins {
        assert!(
            NEW_LAYOUTS.contains(&place.layout),
            "unexpected new ruin layout {}",
            place.layout
        );
        assert!(
            layouts.insert(place.layout),
            "duplicate new ruin layout {}",
            place.layout
        );
        let ruin = round5_ruin_for_layout(place.layout)
            .unwrap_or_else(|| panic!("no Round 5 ruin for layout {}", place.layout));
        assert!(
            ruin_ids.insert(ruin.id.clone()),
            "duplicate Round 5 ruin id {}",
            ruin.id
        );
        let expected_table = format!("common.loot_tables.ruins.{}", ruin.id);
        assert_eq!(
            small_ruin_loot(place.layout),
            Some(expected_table.as_str()),
            "ruin {} layout {} has the wrong loot table",
            ruin.id,
            place.layout
        );
        assert!(
            table_ids.insert(expected_table.clone()),
            "ruin {} does not have its own loot table",
            ruin.id
        );
        let items = validate_ruin_loot(&expected_table).unwrap_or_else(|error| {
            panic!("ruin {} has no valid loot: {error}", ruin.id);
        });
        let tomes: Vec<&String> = items
            .iter()
            .filter(|item| item.starts_with("common.items.overworld_tomes."))
            .collect();
        assert_eq!(
            tomes.len(),
            2,
            "ruin {} must drop 2 unique tomes, got {tomes:?}",
            ruin.id
        );
        for tome in tomes {
            let short = tome
                .strip_prefix("common.items.overworld_tomes.")
                .expect("tome prefix");
            assert!(
                tome_assignments
                    .insert(short.to_string(), ruin.id.clone())
                    .is_none(),
                "tome {short} is in more than one ruin table"
            );
        }
        if check_boxes {
            let ruin_bounds = place_bounds(place);
            for town in &towns {
                assert!(
                    !bounds_overlap(ruin_bounds, place_bounds(town)),
                    "ruin {} at {:?} overlaps town {} at {:?}",
                    ruin.id,
                    place.center,
                    town.name,
                    town.center
                );
            }
        }
        let position = Vec3::new(place.center.x, place.center.y, place.base_z);
        rows.push((ruin.id.clone(), position, expected_table));
    }
    assert_eq!(layouts.len(), 12, "new ruins need 12 different layouts");
    assert_eq!(ruin_ids.len(), 12);
    assert_eq!(table_ids.len(), 12);

    let expected_shorts: HashSet<String> = expected_tome_shorts().into_iter().collect();
    assert_eq!(
        expected_shorts.len(),
        24,
        "expected 24 readable books and notes"
    );
    let found_shorts: HashSet<String> = tome_assignments.keys().cloned().collect();
    assert_eq!(
        found_shorts, expected_shorts,
        "every one of the 24 tomes must appear in exactly one new ruin loot table"
    );
    rows.sort_by_key(|(id, _, _)| id.clone());
    rows
}

#[test]
fn round6_new_ruins_generate_with_unique_loot_and_no_town_overlap() {
    let (world, index) = generate_world(DEFAULT_WORLD_SEED);
    let plan = world.overworld_places();
    let rows = verify_new_ruins(plan, true);
    assert_eq!(rows.len(), 12);
    for (ruin_id, position, table) in &rows {
        let ruin = overworld_round5::ruins()
            .iter()
            .find(|def| &def.id == ruin_id)
            .expect("ruin def");
        println!(
            "NEW_RUIN id={} name=\"{}\" layout={} pos=({}, {}, {}) loot={}",
            ruin_id,
            ruin.name,
            ruin.layout + 3,
            position.x,
            position.y,
            position.z,
            table
        );
    }

    // The generated terrain really holds each ruin's own chest with its own
    // loot table attached to the chest sprite config.
    let index_ref = index.as_index_ref();
    let mut chunks = HashMap::new();
    for place in new_ruins(plan) {
        let ruin = round5_ruin_for_layout(place.layout).expect("ruin def");
        let expected_table = format!("common.loot_tables.ruins.{}", ruin.id);
        let chest_wpos = Vec2::new(place.center.x - 2, place.center.y - 2);
        let cp = ensure_chunk(&world, index_ref, &mut chunks, chest_wpos);
        let chunk = &chunks[&cp];
        let local = chest_wpos.map(|e| e.rem_euclid(CHUNK));
        // The builder uses the live terrain height at the place center, which
        // can be a few blocks above the planned base_z, so scan the whole
        // chunk column.
        let mut found = false;
        for z in chunk.get_min_z()..=chunk.get_max_z() {
            let rpos = Vec3::new(local.x, local.y, z);
            if let Some(cfg) = chunk.meta().sprite_cfg_at(rpos)
                && cfg.loot_table.as_deref() == Some(expected_table.as_str())
            {
                found = true;
                break;
            }
        }
        assert!(
            found,
            "ruin {} at {:?}: generated chunk has no chest with loot table {}",
            ruin.id, place.center, expected_table
        );
    }

    // Chests are real blocks in the generated terrain around each ruin.
    let mut checked_chests = 0;
    for place in new_ruins(plan) {
        let rg = place.radius.max(4);
        let mut has_chest = false;
        for dx in -rg..=rg {
            for dy in -rg..=rg {
                let wp = place.center + Vec2::new(dx, dy);
                let cp = ensure_chunk(&world, index_ref, &mut chunks, wp);
                let chunk = &chunks[&cp];
                for z in chunk.get_min_z()..=chunk.get_max_z() {
                    if let Ok(block) =
                        chunk.get(Vec3::new(wp.x.rem_euclid(CHUNK), wp.y.rem_euclid(CHUNK), z))
                        && block.get_sprite() == Some(SpriteKind::Chest)
                    {
                        has_chest = true;
                        break;
                    }
                }
                if has_chest {
                    break;
                }
            }
            if has_chest {
                break;
            }
        }
        assert!(
            has_chest,
            "ruin {} at {:?}: no chest block generated",
            round5_ruin_for_layout(place.layout)
                .map(|r| r.id.as_str())
                .unwrap_or("?"),
            place.center
        );
        checked_chests += 1;
    }
    assert_eq!(checked_chests, 12);
}

#[test]
fn ruin_without_loot_fails_validation() {
    // A missing loot table is an error.
    assert!(
        validate_ruin_loot("common.loot_tables.ruins.does_not_exist").is_err(),
        "a missing ruin loot table must fail validation"
    );
    // An empty loot table is an error.
    assert!(
        parse_loot_items("[]").is_err(),
        "an empty loot table must fail validation"
    );
    assert!(
        parse_loot_items("[\n    // nothing here\n]\n").is_err(),
        "a comment-only loot table must fail validation"
    );
    // A table with no Item drops (for example only an empty All) is an error.
    assert!(
        parse_loot_items("[\n    (1.0, All([])),\n]\n").is_err(),
        "a table with no items must fail validation"
    );
    // Every one of the 12 Round 5 ruin tables passes.
    for ruin in overworld_round5::ruins() {
        let table = format!("common.loot_tables.ruins.{}", ruin.id);
        validate_ruin_loot(&table)
            .unwrap_or_else(|error| panic!("ruin {} has no loot: {error}", ruin.id));
    }
    for layout in 3..=14u8 {
        assert!(
            round5_ruin_for_layout(layout).is_some(),
            "layout {layout} must map to a Round 5 ruin"
        );
        assert_ne!(
            small_ruin_loot(layout),
            Some("common.loot_tables.spot.jungle_ruin"),
            "new ruin layout {layout} must not use the shared jungle ruin loot"
        );
    }
}
