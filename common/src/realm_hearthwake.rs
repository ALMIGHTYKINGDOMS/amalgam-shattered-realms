//! Realm 1 (Hearthwake Reach) block set and crops.
//!
//! This module is a thin compatibility facade over the generic realm block
//! module in [`crate::realm_blocks`]. The shared generator
//! `scripts/generate_realm_blocks.py` writes the realm data, textures, item
//! assets, recipes and locale text for every realm.

pub use crate::realm_blocks::{
    EXPECTED_BLOCKS as EXPECTED_BLOCK_TOTAL, EXPECTED_CROPS, EXPECTED_DECOR_BLOCKS,
    EXPECTED_DISHES_PER_CROP, EXPECTED_GRID_BLOCKS, EXPECTED_LOCALES, EXPECTED_STAGES,
    RealmBlockDef, RealmBlocksFile, RealmCropDef, RealmCropsFile, RealmCropStage,
    RealmDishDef as RealmDishDefGeneric, RealmGridDef, RealmBlockTextures, RealmRecipeItem,
    RealmCropIngredient,
};

use crate::realm_blocks;

/// World data and map markers for Hearthwake Reach (ten land biomes, four sky
/// islands, four cave biomes and the built portal frame hook).
#[path = "hearthwake_world.rs"]
pub mod world;

pub const REALM_ID: &str = "hearthwake_reach";
pub const REALM_NAME: &str = "Hearthwake Reach";
pub use crate::realm_blocks::EXPECTED_DECOR_BLOCKS as EXPECTED_DECOR;
pub const EXPECTED_BLOCKS: usize = realm_blocks::EXPECTED_BLOCKS;

/// Loaded realm 1 block family.
pub fn realm_blocks() -> &'static RealmBlocksFile {
    &realm_blocks::realm_content(REALM_ID)
        .expect("hearthwake_reach data")
        .blocks
}

/// Loaded realm 1 crop family.
pub fn realm_crops() -> &'static RealmCropsFile {
    &realm_blocks::realm_content(REALM_ID)
        .expect("hearthwake_reach data")
        .crops
}

pub fn block_by_id(id: &str) -> Option<&'static RealmBlockDef> {
    realm_blocks::block_by_id_in(REALM_ID, id)
}

pub fn crop_by_id(id: &str) -> Option<&'static RealmCropDef> {
    realm_blocks::crop_by_id_in(REALM_ID, id)
}

pub fn block_locale_key(id: &str) -> String {
    realm_blocks::block_locale_key_for(REALM_ID, id)
}

pub fn crop_locale_key(id: &str) -> String {
    realm_blocks::crop_locale_key_for(REALM_ID, id)
}

pub fn seed_locale_key(id: &str) -> String {
    realm_blocks::seed_locale_key_for(REALM_ID, id)
}

pub fn dish_locale_key(id: &str) -> String {
    realm_blocks::dish_locale_key_for(REALM_ID, id)
}

pub use crate::realm_blocks::RealmDishDef as RealmDishDef;
