//! Overworld crafting: stations, recipe book categories and ingredient sources.
//!
//! The recipe data lives in `assets/common/recipe_book_manifest.ron`,
//! `assets/common/realm_block_recipes.ron` and
//! `assets/common/overworld_crafting_recipes.ron`. This module maps the
//! stations a player uses, sorts all recipes into readable categories and
//! checks that every ingredient can be gathered somewhere in the overworld.

use crate::{
    recipe::{Recipe, RecipeBookManifest, RecipeInput, complete_recipe_book},
    terrain::SpriteKind,
    tech_era::EraId,
};
use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
};

pub const RECIPE_GROUP_ITEM: &str = "common.items.recipes.overworld_crafting";

const SOURCES_RON: &str =
    include_str!("../../assets/common/crafting/overworld_sources.ron");

/// A crafting station the player can walk up to. Each station maps to a real
/// block sprite. The recipes a station shows are the recipes whose
/// `craft_sprite` equals `sprite()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CraftingStation {
    CraftingTable,
    FurnaceAndSmelter,
    SmithingAnvil,
    CookingPot,
    Tannery,
    Sawmill,
    AlchemyTable,
    Loom,
    SpinningWheel,
}

impl CraftingStation {
    /// The seven requested overworld stations, in display order.
    pub const OVERWORLD: [Self; 7] = [
        Self::CraftingTable,
        Self::FurnaceAndSmelter,
        Self::SmithingAnvil,
        Self::CookingPot,
        Self::Tannery,
        Self::Sawmill,
        Self::AlchemyTable,
    ];

    /// Every station that has recipes, including the cloth stations.
    pub const ALL: [Self; 9] = [
        Self::CraftingTable,
        Self::FurnaceAndSmelter,
        Self::SmithingAnvil,
        Self::CookingPot,
        Self::Tannery,
        Self::Sawmill,
        Self::AlchemyTable,
        Self::Loom,
        Self::SpinningWheel,
    ];

    pub const fn sprite(self) -> SpriteKind {
        match self {
            Self::CraftingTable => SpriteKind::CraftingBench,
            Self::FurnaceAndSmelter => SpriteKind::Forge,
            Self::SmithingAnvil => SpriteKind::Anvil,
            Self::CookingPot => SpriteKind::CookingPot,
            Self::Tannery => SpriteKind::TanningRack,
            Self::Sawmill => SpriteKind::CarpenterTable,
            Self::AlchemyTable => SpriteKind::Cauldron,
            Self::Loom => SpriteKind::Loom,
            Self::SpinningWheel => SpriteKind::SpinningWheel,
        }
    }

    pub fn from_sprite(sprite: SpriteKind) -> Option<Self> {
        Self::ALL.into_iter().find(|station| station.sprite() == sprite)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::CraftingTable => "Crafting Table",
            Self::FurnaceAndSmelter => "Furnace and Smelter",
            Self::SmithingAnvil => "Smithing Anvil",
            Self::CookingPot => "Cooking Pot",
            Self::Tannery => "Tannery",
            Self::Sawmill => "Sawmill",
            Self::AlchemyTable => "Alchemy Table",
            Self::Loom => "Loom",
            Self::SpinningWheel => "Spinning Wheel",
        }
    }

    pub const fn key(self) -> &'static str {
        match self {
            Self::CraftingTable => "crafting_table",
            Self::FurnaceAndSmelter => "furnace_and_smelter",
            Self::SmithingAnvil => "smithing_anvil",
            Self::CookingPot => "cooking_pot",
            Self::Tannery => "tannery",
            Self::Sawmill => "sawmill",
            Self::AlchemyTable => "alchemy_table",
            Self::Loom => "loom",
            Self::SpinningWheel => "spinning_wheel",
        }
    }
}

/// Browsable recipe book categories.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RecipeCategory {
    Tools,
    Weapons,
    Armour,
    BuildingBlocks,
    Food,
    Potions,
    Decorations,
    Materials,
    Other,
}

impl RecipeCategory {
    pub const ALL: [Self; 9] = [
        Self::Tools,
        Self::Weapons,
        Self::Armour,
        Self::BuildingBlocks,
        Self::Food,
        Self::Potions,
        Self::Decorations,
        Self::Materials,
        Self::Other,
    ];

    /// The seven player-facing categories from the request.
    pub const BROWSE: [Self; 7] = [
        Self::Tools,
        Self::Weapons,
        Self::Armour,
        Self::BuildingBlocks,
        Self::Food,
        Self::Potions,
        Self::Decorations,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Tools => "Tools",
            Self::Weapons => "Weapons",
            Self::Armour => "Armour",
            Self::BuildingBlocks => "Building Blocks",
            Self::Food => "Food",
            Self::Potions => "Potions",
            Self::Decorations => "Decorations",
            Self::Materials => "Materials",
            Self::Other => "Other",
        }
    }

    pub const fn key(self) -> &'static str {
        match self {
            Self::Tools => "tools",
            Self::Weapons => "weapons",
            Self::Armour => "armour",
            Self::BuildingBlocks => "building_blocks",
            Self::Food => "food",
            Self::Potions => "potions",
            Self::Decorations => "decorations",
            Self::Materials => "materials",
            Self::Other => "other",
        }
    }

    /// Classify a recipe output item id into a recipe book category.
    pub fn of_output(output_id: &str) -> Self {
        if output_id.starts_with("common.items.realm_blocks.") || output_id.contains(".blocks.") {
            Self::BuildingBlocks
        } else if output_id.contains(".tool.") || output_id.contains(".weapons.tool.") {
            Self::Tools
        } else if output_id.contains(".weapons.") || output_id.contains(".modular.") {
            Self::Weapons
        } else if output_id.contains(".armor.") {
            Self::Armour
        } else if output_id.contains(".consumable.") {
            Self::Potions
        } else if output_id.contains(".food.") || output_id.contains(".survival.") {
            Self::Food
        } else if [".lantern.", ".glider.", ".charms.", ".utility."]
            .iter()
            .any(|part| output_id.contains(part))
        {
            Self::Decorations
        } else if [
            ".crafting_ing.",
            ".mineral.",
            ".log.",
            ".flowers.",
            ".grasses.",
            ".crafting_tools.",
        ]
        .iter()
        .any(|part| output_id.contains(part))
        {
            Self::Materials
        } else {
            Self::Other
        }
    }
}

/// Where a non-crafted overworld item comes from.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Hash)]
pub enum GatherSource {
    Gather,
    OreDeposit,
    Tree,
    WildPlant,
    FarmCrop,
    AnimalDrop,
    ForageDrop,
    LootDrop,
    Fishing,
    Terrain,
    Trade,
}

impl GatherSource {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Gather => "gathered",
            Self::OreDeposit => "ore or gem deposit",
            Self::Tree => "tree",
            Self::WildPlant => "wild plant",
            Self::FarmCrop => "farm crop",
            Self::AnimalDrop => "animal drop",
            Self::ForageDrop => "forage drop",
            Self::LootDrop => "loot drop",
            Self::Fishing => "fishing",
            Self::Terrain => "terrain block",
            Self::Trade => "trade",
        }
    }
}

/// One ingredient line shown in the recipe book.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipeIngredient {
    pub item: String,
    pub amount: u32,
    /// A modular component is kept on the crafted item.
    pub is_component: bool,
}

/// One readable recipe book entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipeBookEntry {
    pub key: String,
    pub output: String,
    pub quantity: u32,
    pub category: RecipeCategory,
    pub station: Option<CraftingStation>,
    pub era: EraId,
    pub ingredients: Vec<RecipeIngredient>,
}

fn input_item_id(input: &RecipeInput) -> Option<String> {
    match input {
        RecipeInput::Item(def) => Some(def.id().to_owned()),
        RecipeInput::ListSameItem(defs) => defs.first().map(|def| def.id().to_owned()),
        RecipeInput::Tag(_) | RecipeInput::TagSameItem(_) => None,
    }
}

fn entry_from_recipe(key: &str, recipe: &Recipe) -> RecipeBookEntry {
    let output = recipe.output.0.id().to_owned();
    RecipeBookEntry {
        key: key.to_owned(),
        category: RecipeCategory::of_output(&output),
        output,
        quantity: recipe.output.1,
        station: recipe
            .craft_sprite
            .and_then(CraftingStation::from_sprite),
        era: recipe.era,
        ingredients: recipe
            .inputs
            .iter()
            .map(|(input, amount, is_component)| RecipeIngredient {
                item: input_item_id(input)
                    .unwrap_or_else(|| format!("{input:?}")),
                amount: *amount,
                is_component: *is_component,
            })
            .collect(),
    }
}

/// All recipes sorted for the recipe book UI (stable order: category, output).
pub fn recipe_book_entries(rbm: &RecipeBookManifest) -> Vec<RecipeBookEntry> {
    let mut entries: Vec<RecipeBookEntry> = rbm
        .iter()
        .map(|(key, recipe)| entry_from_recipe(key, recipe))
        .collect();
    entries.sort_by(|a, b| {
        RecipeCategory::ALL
            .iter()
            .position(|c| *c == a.category)
            .cmp(&RecipeCategory::ALL.iter().position(|c| *c == b.category))
            .then_with(|| a.output.cmp(&b.output))
            .then_with(|| a.key.cmp(&b.key))
    });
    entries
}

/// Recipes shown at one station.
pub fn entries_for_station(
    rbm: &RecipeBookManifest,
    station: CraftingStation,
) -> Vec<RecipeBookEntry> {
    let mut entries: Vec<RecipeBookEntry> = rbm
        .iter()
        .filter(|(_, recipe)| recipe.craft_sprite == Some(station.sprite()))
        .map(|(key, recipe)| entry_from_recipe(key, recipe))
        .collect();
    entries.sort_by(|a, b| a.output.cmp(&b.output).then_with(|| a.key.cmp(&b.key)));
    entries
}

/// Recipes in one recipe book category.
pub fn entries_for_category(
    rbm: &RecipeBookManifest,
    category: RecipeCategory,
) -> Vec<RecipeBookEntry> {
    recipe_book_entries(rbm)
        .into_iter()
        .filter(|entry| entry.category == category)
        .collect()
}

struct SourceTables {
    kinds: HashMap<String, GatherSource>,
    spawns: HashMap<String, String>,
}

fn source_tables() -> &'static SourceTables {
    static SOURCES: OnceLock<SourceTables> = OnceLock::new();
    SOURCES.get_or_init(|| {
        let entries: Vec<(String, GatherSource, String)> =
            ron::from_str(SOURCES_RON).expect("valid overworld source table");
        let mut kinds = HashMap::new();
        let mut spawns = HashMap::new();
        for (item, kind, spawn) in entries {
            kinds.insert(item.clone(), kind);
            spawns.insert(item, spawn);
        }
        SourceTables { kinds, spawns }
    })
}

/// Every non-crafted overworld item and where it comes from.
pub fn overworld_sources() -> &'static HashMap<String, GatherSource> {
    &source_tables().kinds
}

/// Concrete spawn id for each gathered item: an ore/plant sprite in world
/// generation, a loot table, a trade list, a fish water type or a farm crop.
pub fn overworld_source_spawns() -> &'static HashMap<String, String> {
    &source_tables().spawns
}

/// Source kind for an item, if it is gathered, dropped or traded rather than
/// crafted.
pub fn source_for_item(item_id: &str) -> Option<GatherSource> {
    overworld_sources().get(item_id).copied()
}

pub fn is_realm_item(item_id: &str) -> bool {
    item_id.starts_with("common.items.realm_blocks.")
        || item_id.starts_with("common.items.realm_crops.")
        || item_id.starts_with("common.items.realm.")
        || item_id.starts_with("common.items.realm_portals.")
}
