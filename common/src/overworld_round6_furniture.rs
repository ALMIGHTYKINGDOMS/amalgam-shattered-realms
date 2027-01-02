//! Round 6 furniture in play.
//!
//! Classifies the 103 overworld library furniture pieces, maps them to their
//! placed blocks, and defines the real functions for beds (rest), lights and
//! storage furniture. The recipes, placement and drop helpers live in
//! `overworld_blocks`; this module adds the gameplay view on top.

use crate::{
    comp::Health,
    overworld_blocks::{self, OverworldBlockDef},
    player_storage::StorageTier,
    terrain::Block,
};
use std::sync::OnceLock;

const FURNITURE_FAMILIES: [&str; 3] = ["furniture", "bed", "carpet"];
const FURNITURE_SHAPES: [&str; 10] = [
    "bed", "table", "chair", "shelf", "bookshelf", "barrel", "crate", "banner", "sign", "lantern",
];

/// Broad furniture form, used by the build page picker.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FurnitureCategory {
    Block,
    Carpet,
    Bed,
    Banner,
    WindowFrame,
    Shutter,
    Lantern,
    Bookshelf,
    Sign,
    Table,
    Chair,
    Shelf,
    Barrel,
    Crate,
}

impl FurnitureCategory {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Block => "Furniture",
            Self::Carpet => "Carpet",
            Self::Bed => "Bed",
            Self::Banner => "Banner",
            Self::WindowFrame => "Window frame",
            Self::Shutter => "Shutter",
            Self::Lantern => "Lantern",
            Self::Bookshelf => "Bookshelf",
            Self::Sign => "Sign",
            Self::Table => "Table",
            Self::Chair => "Chair",
            Self::Shelf => "Shelf",
            Self::Barrel => "Barrel",
            Self::Crate => "Crate",
        }
    }

    fn from_def(def: &OverworldBlockDef) -> Self {
        if def.family == "bed" || def.shape == "bed" {
            return Self::Bed;
        }
        if def.family == "carpet" || def.shape == "carpet" {
            return Self::Carpet;
        }
        match def.shape.as_str() {
            "banner" => Self::Banner,
            "window_frame" => Self::WindowFrame,
            "shutter" => Self::Shutter,
            "lantern" => Self::Lantern,
            "bookshelf" => Self::Bookshelf,
            "sign" => Self::Sign,
            "table" => Self::Table,
            "chair" => Self::Chair,
            "shelf" => Self::Shelf,
            "barrel" => Self::Barrel,
            "crate" => Self::Crate,
            _ => {
                if def.id.starts_with("cot_") {
                    Self::Bed
                } else if def.id.starts_with("wardrobe_") || def.id.starts_with("dresser_") {
                    Self::Block
                } else {
                    Self::Block
                }
            },
        }
    }
}

/// What a furniture piece does in play. Decoration pieces only exist as
/// placeable blocks; functional pieces have a working effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FurnitureFunction {
    Decoration,
    /// Bed or camp cot: rest restores health.
    Rest,
    /// Lantern: emits block light.
    Light,
    /// Chest, crate, barrel, shelf, bookshelf, wardrobe or dresser: opens as
    /// real player storage.
    Storage,
}

impl FurnitureFunction {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Decoration => "Decoration only",
            Self::Rest => "Bed (rest)",
            Self::Light => "Light",
            Self::Storage => "Storage",
        }
    }

    pub const fn is_functional(self) -> bool { !matches!(self, Self::Decoration) }
}

/// One of the 103 furniture pieces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FurniturePiece {
    pub id: &'static str,
    pub item_id: &'static str,
    pub block_id: &'static str,
    pub name: &'static str,
    pub category: FurnitureCategory,
    pub function: FurnitureFunction,
}

impl FurniturePiece {
    /// Storage tier for storage furniture; `None` for other pieces.
    pub fn storage_tier(&self) -> Option<StorageTier> {
        if self.function != FurnitureFunction::Storage {
            return None;
        }
        let id = self.id;
        // Crates and barrels are open shared containers. House furniture is a
        // private locker until its owner shares it.
        if matches!(self.category, FurnitureCategory::Crate | FurnitureCategory::Barrel) {
            Some(StorageTier::SmallCrate)
        } else {
            Some(StorageTier::Locker)
        }
    }
}

fn is_furniture_def(def: &OverworldBlockDef) -> bool {
    if def.existing || def.item_id.is_none() {
        return false;
    }
    FURNITURE_FAMILIES.contains(&def.family.as_str())
        || FURNITURE_SHAPES.contains(&def.shape.as_str())
}

fn classify(def: &OverworldBlockDef) -> FurnitureFunction {
    let id = def.id.as_str();
    if def.family == "bed" || def.shape == "bed" || id.starts_with("cot_") {
        FurnitureFunction::Rest
    } else if def.shape == "lantern" || def.glows {
        FurnitureFunction::Light
    } else if matches!(
        def.shape.as_str(),
        "crate" | "barrel" | "bookshelf" | "shelf"
    ) || id.starts_with("wardrobe_")
        || id.starts_with("dresser_")
    {
        FurnitureFunction::Storage
    } else {
        FurnitureFunction::Decoration
    }
}

/// All 103 furniture pieces, in catalog order.
pub fn furniture_pieces() -> &'static [FurniturePiece] {
    static CELL: OnceLock<Vec<FurniturePiece>> = OnceLock::new();
    CELL.get_or_init(|| {
        overworld_blocks::all_blocks()
            .iter()
            .filter(|def| is_furniture_def(def))
            .map(|def| FurniturePiece {
                id: def.id.as_str(),
                item_id: def.item_id.as_deref().expect("furniture item id"),
                block_id: def.id.as_str(),
                name: def.name.as_str(),
                category: FurnitureCategory::from_def(def),
                function: classify(def),
            })
            .collect()
    })
}

pub fn piece_by_item_id(item_id: &str) -> Option<&'static FurniturePiece> {
    furniture_pieces().iter().find(|piece| piece.item_id == item_id)
}

pub fn piece_by_block_id(block_id: &str) -> Option<&'static FurniturePiece> {
    furniture_pieces().iter().find(|piece| piece.block_id == block_id)
}

pub fn piece_for_block(block: Block) -> Option<&'static FurniturePiece> {
    let block_id = overworld_blocks::id_for_block(block)?;
    piece_by_block_id(block_id)
}

/// Functional furniture pieces (beds, lights and storage).
pub fn functional_pieces() -> impl Iterator<Item = &'static FurniturePiece> {
    furniture_pieces()
        .iter()
        .filter(|piece| piece.function.is_functional())
}

/// Decoration-only furniture pieces.
pub fn decoration_pieces() -> impl Iterator<Item = &'static FurniturePiece> {
    furniture_pieces()
        .iter()
        .filter(|piece| piece.function == FurnitureFunction::Decoration)
}

/// Storage tier of a furniture item, if it is storage furniture.
pub fn storage_tier_for_item(item_id: &str) -> Option<StorageTier> {
    piece_by_item_id(item_id).and_then(FurniturePiece::storage_tier)
}

/// Storage tier of a placed furniture block, if it is storage furniture.
pub fn storage_tier_for_block(block: Block) -> Option<StorageTier> {
    piece_for_block(block).and_then(FurniturePiece::storage_tier)
}

/// True if this block is a furniture bed or camp cot.
pub fn is_bed_block(block: Block) -> bool {
    piece_for_block(block).is_some_and(|piece| piece.function == FurnitureFunction::Rest)
}

/// True if this block is a glowing furniture light.
pub fn is_light_block(block: Block) -> bool {
    piece_for_block(block).is_some_and(|piece| piece.function == FurnitureFunction::Light)
}

/// Fraction of maximum health restored by resting in a furniture bed.
pub const BED_REST_HEAL_FRACTION: f32 = 0.5;

/// Rest in a furniture bed: restores half of maximum health, clamped to the
/// maximum. Returns `None` when the block is not a bed or the entity is dead;
/// returns `Some(0.0)` when already at full health.
pub fn bed_rest_heal(block: Block, health: &mut Health) -> Option<f32> {
    if !is_bed_block(block) || health.is_dead {
        return None;
    }
    let before = health.current();
    let maximum = health.maximum();
    let target = (before + maximum * BED_REST_HEAL_FRACTION).min(maximum);
    if maximum > 0.0 && target > before {
        health.set_fraction(target / maximum);
    }
    Some((health.current() - before).max(0.0))
}
