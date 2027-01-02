//! Overworld fishing: 15 fish by water type and rarity, and a cast/bite/reel
//! state machine.
//!
//! Fish data lives in `assets/common/crafting/fishing_fish.ron`. Each fish has
//! a raw item and a cooked item, both with their own icon and text. Raw fish
//! cook at the cooking pot.

use crate::{
    comp::{
        Inventory, Item,
        inventory::slot::EquipSlot,
    },
    terrain::{BiomeKind, BlockKind, TerrainGrid},
    vol::ReadVol,
};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use vek::Vec3;

const FISH_RON: &str = include_str!("../../assets/common/crafting/fishing_fish.ron");

/// Where the player casts the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub enum WaterKind {
    River,
    Lake,
    Sea,
    CavePool,
}

impl WaterKind {
    pub const ALL: [Self; 4] = [Self::River, Self::Lake, Self::Sea, Self::CavePool];

    pub const fn key(self) -> &'static str {
        match self {
            Self::River => "river",
            Self::Lake => "lake",
            Self::Sea => "sea",
            Self::CavePool => "cave_pool",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::River => "River",
            Self::Lake => "Lake",
            Self::Sea => "Sea",
            Self::CavePool => "Cave Pool",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|water| water.key() == key)
    }

    /// Fish weight for each rarity in this water type. Returns `(Common,
    /// Uncommon, Rare, Epic)`.
    pub const fn rarity_weights(self) -> [u32; 4] {
        match self {
            Self::River => [60, 27, 11, 2],
            Self::Lake => [58, 28, 12, 2],
            Self::Sea => [50, 28, 16, 6],
            Self::CavePool => [0, 35, 45, 20],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize, Serialize)]
pub enum FishRarity {
    Common,
    Uncommon,
    Rare,
    Epic,
}

impl FishRarity {
    pub const ALL: [Self; 4] = [Self::Common, Self::Uncommon, Self::Rare, Self::Epic];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Common => "Common",
            Self::Uncommon => "Uncommon",
            Self::Rare => "Rare",
            Self::Epic => "Epic",
        }
    }

    pub const fn weight_index(self) -> usize {
        match self {
            Self::Common => 0,
            Self::Uncommon => 1,
            Self::Rare => 2,
            Self::Epic => 3,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct FishDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub water: WaterKind,
    pub rarity: FishRarity,
    pub raw_saturation: f32,
    pub cooked_name: String,
    pub cooked_description: String,
    pub cooked_saturation: f32,
}

#[derive(Deserialize)]
struct FishFile {
    fish: Vec<FishDef>,
}

pub fn all_fish() -> &'static [FishDef] {
    static FISH: OnceLock<Vec<FishDef>> = OnceLock::new();
    FISH.get_or_init(|| {
        let file: FishFile = ron::from_str(FISH_RON).expect("valid fishing fish table");
        file.fish
    })
}

pub fn fish(id: &str) -> Option<&'static FishDef> {
    all_fish().iter().find(|fish| fish.id == id)
}

pub fn fish_for_water(water: WaterKind) -> Vec<&'static FishDef> {
    all_fish()
        .iter()
        .filter(|fish| fish.water == water)
        .collect()
}

/// Raw fish item id for a fish, or cooked item id when `cooked` is true.
pub fn fish_item_id(id: &str, cooked: bool) -> String {
    if cooked {
        format!("common.items.food.fish.{id}_cooked")
    } else {
        format!("common.items.food.fish.{id}")
    }
}

/// Find a fish and whether the item is its cooked form.
pub fn fish_by_item_id(item_id: &str) -> Option<(&'static FishDef, bool)> {
    let rest = item_id.strip_prefix("common.items.food.fish.")?;
    let (id, cooked) = match rest.strip_suffix("_cooked") {
        Some(id) => (id, true),
        None => (rest, false),
    };
    fish(id).map(|fish| (fish, cooked))
}

/// Generic fish meat caught in addition to the 15 species.
pub const BYCATCH_ITEM: &str = "common.items.food.meat.fish_raw";

/// Time from cast to bite, in seconds.
pub const CAST_TO_BITE_SECS: f32 = 2.5;
/// Window after the bite to reel in, in seconds.
pub const REEL_WINDOW_SECS: f32 = 1.6;
/// Wait after a cast ends before the next cast, in seconds.
pub const FISHING_COOLDOWN_SECS: f32 = 1.5;
/// Maximum distance from the player to the water block, in blocks.
pub const FISHING_CAST_RANGE: f32 = 12.0;
/// How long a catch or miss result stays on the HUD, in seconds.
pub const FISHING_RESULT_SECS: f32 = 4.0;
/// Item id of the fishing rod.
pub const ROD_ITEM_ID: &str = "common.items.weapons.tool.fishing_rod";

/// A fishing input from a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FishingAction {
    /// Cast the line at a block position under the cursor.
    Cast { pos: Vec3<i32> },
    /// Reel the line in.
    Reel,
}

/// What the line last caught or lost.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum FishingResultView {
    Caught {
        item_id: String,
        rarity: Option<FishRarity>,
        bycatch: bool,
    },
    Spooked,
    Missed,
}

/// State of a player's fishing line, sent to the client and shown by the HUD.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FishingView {
    pub water: Option<WaterKind>,
    pub phase: FishingPhase,
    pub active: bool,
    /// Seconds until the bite, or seconds left in the bite window.
    pub seconds_left: f32,
    /// Rarity weights `(Common, Uncommon, Rare, Epic)` for the water type.
    pub rarity_weights: [u32; 4],
    pub result: Option<FishingResultView>,
    pub cooldown_secs: f32,
}

impl Default for FishingView {
    fn default() -> Self {
        Self {
            water: None,
            phase: FishingPhase::Done,
            active: false,
            seconds_left: 0.0,
            rarity_weights: [0; 4],
            result: None,
            cooldown_secs: 0.0,
        }
    }
}

impl FishingView {
    pub fn is_active(&self) -> bool { self.active }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FishingPhase {
    Waiting,
    Biting,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReelOutcome {
    /// Reeled before the fish bit. The fish spooks.
    TooEarly,
    /// Reeled during the bite window.
    Catch(Catch),
    /// Reeled after the fish let go.
    TooLate,
    /// Reeling a session that is already finished.
    Ended,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Catch {
    Fish(&'static str),
    Bycatch,
}

impl Catch {
    /// Roll the caught fish drop table. The catch flow pushes these items.
    pub fn capture_items(self, seed: u32) -> Vec<(u32, Item)> {
        match self {
            Catch::Fish(id) => {
                let drops = crate::overworld_round5::roll_fish_catch(id, seed);
                if !drops.is_empty() {
                    return drops;
                }
                Item::new_from_asset(fish_raw_item_id(id))
                    .ok()
                    .map(|item| vec![(1, item)])
                    .unwrap_or_default()
            },
            Catch::Bycatch => Item::new_from_asset(BYCATCH_ITEM)
                .ok()
                .map(|item| vec![(1, item)])
                .unwrap_or_default(),
        }
    }

    pub fn item_id(self) -> &'static str {
        match self {
            Catch::Fish(id) => match fish(id) {
                Some(fish) => match fish_item_id(&fish.id, false) {
                    // `fish_item_id` is not const, so match below returns a
                    // stable value for the fixed table.
                    _ => fish_raw_item_id(id),
                },
                None => BYCATCH_ITEM,
            },
            Catch::Bycatch => BYCATCH_ITEM,
        }
    }
}

fn fish_raw_item_id(id: &str) -> &'static str {
    all_fish()
        .iter()
        .find(|fish| fish.id == id)
        .map(|fish| match fish.id.as_str() {
            "river_minnow" => "common.items.food.fish.river_minnow",
            "river_perch" => "common.items.food.fish.river_perch",
            "silver_trout" => "common.items.food.fish.silver_trout",
            "river_pike" => "common.items.food.fish.river_pike",
            "lake_roach" => "common.items.food.fish.lake_roach",
            "golden_carp" => "common.items.food.fish.golden_carp",
            "mirror_bream" => "common.items.food.fish.mirror_bream",
            "lake_sturgeon" => "common.items.food.fish.lake_sturgeon",
            "sea_sprat" => "common.items.food.fish.sea_sprat",
            "blue_mackerel" => "common.items.food.fish.blue_mackerel",
            "coral_grouper" => "common.items.food.fish.coral_grouper",
            "storm_marlin" => "common.items.food.fish.storm_marlin",
            "blind_cavefish" => "common.items.food.fish.blind_cavefish",
            "glow_loach" => "common.items.food.fish.glow_loach",
            "abyssal_eel" => "common.items.food.fish.abyssal_eel",
            _ => BYCATCH_ITEM,
        })
        .unwrap_or(BYCATCH_ITEM)
}

/// An active cast. Use [`FishingSession::cast`], then [`FishingSession::phase_at`]
/// and [`FishingSession::reel`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FishingSession {
    pub water: WaterKind,
    pub phase: FishingPhase,
    pub cast_at: f32,
    pub bite_at: f32,
    pub bite_end: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastError {
    /// The line did not land in water.
    NotWater,
}

impl FishingSession {
    /// Start a cast into water at `now`. `bite_delay` is the wait until the bite.
    pub fn cast(water: WaterKind, now: f32, bite_delay: f32) -> Result<Self, CastError> {
        if !bite_delay.is_finite() || bite_delay < 0.0 {
            return Err(CastError::NotWater);
        }
        let bite_at = now + bite_delay;
        Ok(Self {
            water,
            phase: FishingPhase::Waiting,
            cast_at: now,
            bite_at,
            bite_end: bite_at + REEL_WINDOW_SECS,
        })
    }

    /// Phase of the cast at `now`.
    pub fn phase_at(&self, now: f32) -> FishingPhase {
        if self.phase == FishingPhase::Done {
            FishingPhase::Done
        } else if now < self.bite_at {
            FishingPhase::Waiting
        } else if now <= self.bite_end {
            FishingPhase::Biting
        } else {
            FishingPhase::Waiting
        }
    }

    /// True while the fish is biting and the player can reel in.
    pub fn is_biting(&self, now: f32) -> bool { self.phase_at(now) == FishingPhase::Biting }

    /// Reel the line at `now`. `roll` in `[0, 1)` picks the catch.
    pub fn reel(&self, now: f32, roll: f32) -> (Self, ReelOutcome) {
        if self.phase == FishingPhase::Done {
            return (*self, ReelOutcome::Ended);
        }
        let outcome = if now < self.bite_at {
            ReelOutcome::TooEarly
        } else if now <= self.bite_end {
            ReelOutcome::Catch(pick_catch(self.water, roll))
        } else {
            ReelOutcome::TooLate
        };
        let mut next = *self;
        next.phase = FishingPhase::Done;
        (next, outcome)
    }
}

/// Pick a fish from the water table with a roll in `[0, 1)`. A 20% bycatch
/// gives generic raw fish meat.
pub fn pick_catch(water: WaterKind, roll: f32) -> Catch {
    let roll = roll.clamp(0.0, 0.999_999);
    if roll < 0.20 {
        return Catch::Bycatch;
    }
    let species_roll = (roll - 0.20) / 0.80;
    let weights = water.rarity_weights();
    let total: u32 = weights.iter().sum();
    let mut pick = (species_roll * total as f32).floor() as u32;
    let mut rarity = FishRarity::Common;
    for (index, weight) in weights.iter().enumerate() {
        if pick < *weight {
            rarity = FishRarity::ALL[index];
            break;
        }
        pick -= *weight;
    }
    let pool: Vec<&FishDef> = all_fish()
        .iter()
        .filter(|fish| fish.water == water && fish.rarity == rarity)
        .collect();
    let pool = if pool.is_empty() {
        all_fish().iter().filter(|fish| fish.water == water).collect()
    } else {
        pool
    };
    if pool.is_empty() {
        return Catch::Bycatch;
    }
    let index = ((pick as f32 / rarity_weight(water, rarity) as f32) * pool.len() as f32)
        .floor() as usize % pool.len();
    Catch::Fish(pool[index].id.as_str())
}

fn rarity_weight(water: WaterKind, rarity: FishRarity) -> u32 {
    water.rarity_weights()[rarity.weight_index()]
}

/// True when the player holds the fishing rod in the active main hand.
pub fn is_holding_rod(inventory: &Inventory) -> bool {
    inventory
        .equipped(EquipSlot::ActiveMainhand)
        .is_some_and(|item| {
            item.item_definition_id().itemdef_id() == Some(ROD_ITEM_ID)
        })
}

/// Find water at `pos` or in the column above it (river and lake beds sit
/// below the water surface). Returns the water type and the water block.
pub fn find_water(terrain: &TerrainGrid, pos: Vec3<i32>) -> Option<(WaterKind, Vec3<i32>)> {
    let water_pos = (0..=48)
        .map(|dz| pos + Vec3::unit_z() * dz)
        .find(|p| {
            terrain
                .get(*p)
                .ok()
                .is_some_and(|block| block.kind() == BlockKind::Water)
        })?;
    let mut roofed = false;
    for dz in 1..=24 {
        let Ok(block) = terrain.get(water_pos + Vec3::unit_z() * dz) else {
            break;
        };
        if block.kind() == BlockKind::Water || block.kind() == BlockKind::Air {
            if block.kind() == BlockKind::Air {
                break;
            }
            continue;
        }
        if block.is_solid() {
            roofed = true;
        }
        break;
    }
    if roofed {
        return Some((WaterKind::CavePool, water_pos));
    }
    let meta = terrain.pos_chunk(water_pos).map(|chunk| chunk.meta());
    let water = match meta.map(|meta| meta.biome()) {
        Some(BiomeKind::Ocean) => WaterKind::Sea,
        Some(BiomeKind::Lake) => WaterKind::Lake,
        _ if meta.is_some_and(|meta| meta.contains_river()) => WaterKind::River,
        _ => WaterKind::Lake,
    };
    Some((water, water_pos))
}
