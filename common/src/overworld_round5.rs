//! Round 5 overworld content pack: pets, ruins, readable books and notes,
//! villager and guard voice lines, ambience and music cues, furniture list,
//! and the harvest and fishing drop table wiring.

use crate::{
    assets::AssetExt,
    comp::Item,
    lottery::{Lottery, LootSpec},
};
use serde::{Deserialize, de::DeserializeOwned};
use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};

pub const ROUND5_RUIN_COUNT: usize = 12;

const PETS_RON: &str = include_str!("../../assets/common/overworld_content/pets.ron");
const RUINS_RON: &str = include_str!("../../assets/common/overworld_content/ruins.ron");
const BOOKS_RON: &str = include_str!("../../assets/common/overworld_content/books.ron");
const VOICE_RON: &str = include_str!("../../assets/common/overworld_content/voice_lines.ron");
const AMBIENCE_RON: &str = include_str!("../../assets/common/overworld_content/ambience_cues.ron");
const MUSIC_RON: &str = include_str!("../../assets/common/overworld_content/music_cues.ron");
const FURNITURE_RON: &str = include_str!("../../assets/common/overworld_content/furniture.ron");

#[derive(Clone, Debug, Deserialize)]
pub struct PetDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub model: String,
    pub texture: String,
    pub drop_table: String,
    pub drop_file: String,
    pub spawn_rule: String,
    pub taming_item: String,
    pub follow_mode: String,
    pub max_follow_distance: f32,
    pub stay_distance: f32,
    pub follow_speed: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct RuinDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub spawn_rule: String,
    pub layout: u32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct BookDef {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub author: String,
    pub body: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct VoiceLineDef {
    pub id: String,
    pub speaker: String,
    pub role: String,
    pub line: String,
    pub file: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct AmbienceCueDef {
    pub id: String,
    pub name: String,
    pub path: String,
    pub file: String,
    pub seconds: f32,
    pub tag: String,
    pub description: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct MusicCueDef {
    pub id: String,
    pub title: String,
    pub path: String,
    pub file: String,
    pub length: f32,
    pub timing: String,
    pub biome: String,
    pub description: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct FurnitureDef {
    pub id: String,
    pub name: String,
    pub item_id: String,
    pub recipe_key: String,
}

fn parse_list<T: DeserializeOwned + Send + Sync + 'static>(
    cell: &'static OnceLock<Vec<T>>,
    text: &str,
    label: &str,
) -> &'static [T] {
    cell.get_or_init(|| ron::from_str::<Vec<T>>(text).unwrap_or_else(|e| panic!("bad {label} data: {e}")))
}

pub fn pets() -> &'static [PetDef] {
    static CELL: OnceLock<Vec<PetDef>> = OnceLock::new();
    parse_list(&CELL, PETS_RON, "pets")
}

pub fn ruins() -> &'static [RuinDef] {
    static CELL: OnceLock<Vec<RuinDef>> = OnceLock::new();
    parse_list(&CELL, RUINS_RON, "ruins")
}

pub fn books() -> &'static [BookDef] {
    static CELL: OnceLock<Vec<BookDef>> = OnceLock::new();
    parse_list(&CELL, BOOKS_RON, "books")
}

pub fn voice_lines() -> &'static [VoiceLineDef] {
    static CELL: OnceLock<Vec<VoiceLineDef>> = OnceLock::new();
    parse_list(&CELL, VOICE_RON, "voice lines")
}

pub fn ambience_cues() -> &'static [AmbienceCueDef] {
    static CELL: OnceLock<Vec<AmbienceCueDef>> = OnceLock::new();
    parse_list(&CELL, AMBIENCE_RON, "ambience cues")
}

pub fn music_cues() -> &'static [MusicCueDef] {
    static CELL: OnceLock<Vec<MusicCueDef>> = OnceLock::new();
    parse_list(&CELL, MUSIC_RON, "music cues")
}

pub fn furniture() -> &'static [FurnitureDef] {
    static CELL: OnceLock<Vec<FurnitureDef>> = OnceLock::new();
    parse_list(&CELL, FURNITURE_RON, "furniture")
}

pub fn pet(id: &str) -> Option<&'static PetDef> {
    pets().iter().find(|p| p.id == id)
}

pub fn book(id: &str) -> Option<&'static BookDef> {
    books().iter().find(|b| b.id == id)
}

/// Readable book or note text with its title, author and kind.
pub fn read_book(id: &str) -> Option<String> {
    book(id).map(|book| {
        format!(
            "{}\n{}\nby {}\n\n{}",
            book.title, book.kind, book.author, book.body
        )
    })
}

/// Root folder of the project checkout (the repository root).
pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn project_file(relative: &str) -> PathBuf {
    repo_root().join(relative)
}

/// Asset id (for example `common.loot_tables.fish.river_minnow`) to its RON file.
pub fn loot_table_file(table: &str) -> Option<PathBuf> {
    let rel = table.strip_prefix("common.loot_tables.")?.replace('.', "/");
    let path = repo_root().join(format!("assets/common/loot_tables/{rel}.ron"));
    path.is_file().then_some(path)
}

/// Roll one entry from a shipped loot table. Uses the game's normal asset
/// loader, so the table must exist and parse for a drop to come out.
pub fn roll_loot_table(table: &str, seed: u32) -> Vec<(u32, Item)> {
    let handle = Lottery::<LootSpec<String>>::load_expect(table);
    let guard = handle.read();
    let spec = guard.choose_seeded(seed);
    spec.to_items().unwrap_or_default()
}

/// Roll the species drop table for a caught fish.
pub fn roll_fish_catch(fish_id: &str, seed: u32) -> Vec<(u32, Item)> {
    roll_loot_table(&format!("common.loot_tables.fish.{fish_id}"), seed)
}

/// Roll a plant block drop table by overworld block id (for example
/// `crop_carrot_ripe`).
pub fn roll_plant_harvest(block_id: &str, seed: u32) -> Vec<(u32, Item)> {
    roll_loot_table(&format!("common.loot_tables.plants.{block_id}"), seed)
}

/// Roll the food drop table for a food item id. Returns `None` when no food
/// table exists for that item.
pub fn roll_food_harvest(item_id: &str, seed: u32) -> Option<Vec<(u32, Item)>> {
    let stem = item_id.rsplit('.').next()?;
    let table = format!("common.loot_tables.food.{stem}");
    loot_table_file(&table)?;
    Some(roll_loot_table(&table, seed))
}

/// Harvest path used by garden harvests. It reads the ripe plant drop table
/// when one exists for this crop, then the food drop table for the produce
/// item. An empty result means no Round 5 table applies and the caller keeps
/// its normal harvest yield.
pub fn roll_crop_harvest(crop_id: &str, produce_item_id: &str, seed: u32) -> Vec<(u32, Item)> {
    let plant_id = format!("crop_{crop_id}_ripe");
    if loot_table_file(&format!("common.loot_tables.plants.{plant_id}")).is_some() {
        let drops = roll_plant_harvest(&plant_id, seed);
        if !drops.is_empty() {
            return drops;
        }
    }
    roll_food_harvest(produce_item_id, seed).unwrap_or_default()
}

/// Follow step for a pet. A staying pet holds its spot; otherwise it moves
/// toward its owner and stops at its stay distance.
pub fn pet_follow_step(
    pet_def: &PetDef,
    owner_pos: [f32; 3],
    pet_pos: [f32; 3],
    staying: bool,
    dt: f32,
) -> [f32; 3] {
    if staying || dt <= 0.0 || !dt.is_finite() {
        return pet_pos;
    }
    let delta = [
        owner_pos[0] - pet_pos[0],
        owner_pos[1] - pet_pos[1],
        owner_pos[2] - pet_pos[2],
    ];
    let dist = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
    if !dist.is_finite() || dist <= pet_def.stay_distance {
        return pet_pos;
    }
    let max_step = pet_def.follow_speed.max(0.1) * dt.min(1.0);
    let remain = (dist - pet_def.stay_distance).max(0.0);
    let step = max_step.min(remain).min(dist);
    let scale = step / dist;
    [
        pet_pos[0] + delta[0] * scale,
        pet_pos[1] + delta[1] * scale,
        pet_pos[2] + delta[2] * scale,
    ]
}

/// Headless content checks for reachability and file presence. Returns a list
/// of every entry that has no spawn rule and no recipe, or points at a missing
/// file.
pub fn content_errors() -> Vec<String> {
    let mut errors = Vec::new();
    for pet in pets() {
        if pet.spawn_rule.trim().is_empty() && pet.taming_item.trim().is_empty() {
            errors.push(format!("pet {} has no spawn rule and no recipe", pet.id));
        }
        for (label, rel) in [
            ("model", pet.model.as_str()),
            ("texture", pet.texture.as_str()),
            ("drop table", pet.drop_file.as_str()),
        ] {
            if !project_file(rel).is_file() {
                errors.push(format!("pet {} missing {label} {}", pet.id, rel));
            }
        }
    }
    for ruin in ruins() {
        if ruin.spawn_rule.trim().is_empty() {
            errors.push(format!("ruin {} has no spawn rule", ruin.id));
        }
    }
    let catalog = crate::overworld_blocks::catalog();
    let recipes = std::fs::read_to_string(project_file(
        "assets/common/overworld_library_recipes.ron",
    ))
    .unwrap_or_default();
    for furn in furniture() {
        if furn.recipe_key.trim().is_empty() {
            errors.push(format!("furniture {} has no recipe", furn.id));
            continue;
        }
        if !recipes.contains(&format!("\"{}\":", furn.recipe_key)) {
            errors.push(format!(
                "furniture {} recipe {} is missing from the recipe file",
                furn.id, furn.recipe_key
            ));
        }
        if !catalog.blocks.iter().any(|b| b.id == furn.id) {
            errors.push(format!("furniture {} missing from the block catalog", furn.id));
        }
    }
    for vo in voice_lines() {
        if !project_file(&vo.file).is_file() {
            errors.push(format!("voice line {} missing audio {}", vo.id, vo.file));
        }
    }
    for cue in ambience_cues().iter().map(|c| (&c.id, &c.file)).chain(
        music_cues().iter().map(|c| (&c.id, &c.file)),
    ) {
        if !project_file(cue.1).is_file() {
            errors.push(format!("cue {} missing audio {}", cue.0, cue.1));
        }
    }
    for b in books() {
        if b.title.trim().is_empty() || b.body.trim().len() < 80 {
            errors.push(format!("book {} has no readable text", b.id));
        }
    }
    errors
}
