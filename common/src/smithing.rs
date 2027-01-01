//! Smithing depth: blade heat and quench quality, and anvil repair with a
//! material cost.
//!
//! Ore is smelted into bars at the furnace and bars are forged into tools and
//! weapons at the anvil through the recipe book. This module adds:
//!
//! * A heat and quench step. A blade forged at the right heat and quenched
//!   quickly gets a `Master` finish and hits harder (`power_multiplier`).
//! * Anvil repair. A worn tool or weapon costs bars based on the durability it
//!   lost.

use crate::comp::{
    Inventory,
    inventory::{
        item::{
            Item, ItemDesc, ItemKind, MaterialStatManifest, tool::AbilityMap,
        },
        slot::InvSlotId,
    },
};
use crate::comp::inventory::slot::EquipSlot;
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;
use vek::Vec3;

/// Finish of a blade from the heat and quench steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BladeQuality {
    /// Cold or uneven heat, or a slow quench.
    Poor,
    /// Workable but not perfect.
    Good,
    /// Hot enough and quenched quickly.
    Master,
}

impl BladeQuality {
    /// Power multiplier applied to the tool's combat power.
    pub const fn power_multiplier(self) -> f32 {
        match self {
            Self::Poor => 0.9,
            Self::Good => 1.0,
            Self::Master => 1.25,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Poor => "Poor",
            Self::Good => "Good",
            Self::Master => "Master",
        }
    }
}

/// Time to heat a blade to full heat at the forge, in seconds.
pub const HEAT_TIME_SECS: f32 = 2.0;
/// Maximum distance from the player to a forge or water block, in blocks.
pub const SMITHING_RANGE: f32 = 10.0;
/// How long a quench result stays on the HUD, in seconds.
pub const SMITHING_RESULT_SECS: f32 = 5.0;
/// A hot blade cools to a Poor result after this delay, in seconds.
pub const HOT_TIMEOUT_SECS: f32 = 4.0;

/// A smithing input from a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SmithingAction {
    /// Start heating the held blade at a forge block.
    Heat { pos: Vec3<i32> },
    /// Pull the blade out of the forge.
    Pull,
    /// Quench the hot blade in water at a block position.
    Quench { pos: Vec3<i32> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SmithingPhase {
    Idle,
    Heating,
    Hot,
}

/// State of a player's heat and quench step, sent to the client and shown by
/// the HUD.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmithingView {
    pub phase: SmithingPhase,
    /// Current heat in `[0, 1]` while heating, or final heat after pulling.
    pub heat: f32,
    /// Seconds until full heat, or seconds left in the quench window.
    pub seconds_left: f32,
    pub quality: Option<BladeQuality>,
    pub item_id: Option<String>,
}

impl Default for SmithingView {
    fn default() -> Self {
        Self {
            phase: SmithingPhase::Idle,
            heat: 0.0,
            seconds_left: 0.0,
            quality: None,
            item_id: None,
        }
    }
}

/// Slot of the blade held in the active main hand, if it is a tool or weapon.
pub fn held_blade_slot(inventory: &Inventory) -> Option<InvSlotId> {
    let item = inventory.equipped(EquipSlot::ActiveMainhand)?;
    if !is_blade(item) {
        return None;
    }
    inventory.get_slot_from_hash(item.item_hash())
}

/// Ideal forge heat range, in `[0, 1]`.
pub const IDEAL_HEAT_MIN: f32 = 0.7;
pub const IDEAL_HEAT_MAX: f32 = 1.0;
/// Ideal quench delay in seconds.
pub const IDEAL_QUENCH_SECS: f32 = 1.0;
/// Longest quench delay that still gives a workable blade.
pub const GOOD_QUENCH_SECS: f32 = 2.5;

/// Judge a blade from its forge heat (`heat` in `[0, 1]`) and the seconds
/// between pulling it from the fire and quenching it.
pub fn judge_blade(heat: f32, quench_delay_secs: f32) -> BladeQuality {
    let hot_enough = (IDEAL_HEAT_MIN..=IDEAL_HEAT_MAX).contains(&heat);
    let quenched_fast = quench_delay_secs >= 0.0 && quench_delay_secs <= IDEAL_QUENCH_SECS;
    if hot_enough && quenched_fast {
        BladeQuality::Master
    } else if heat >= 0.45 && quench_delay_secs >= 0.0 && quench_delay_secs <= GOOD_QUENCH_SECS {
        BladeQuality::Good
    } else {
        BladeQuality::Poor
    }
}

/// True for tools and weapons that can be heat-treated: durable blades with a
/// combat or tool use.
pub fn is_blade(item: &Item) -> bool {
    matches!(
        &*item.kind(),
        ItemKind::Tool(tool) if !matches!(tool.kind, crate::comp::inventory::item::ToolKind::Throwable)
    )
}

/// Apply a heat and quench finish to a tool or weapon. The finish changes the
/// item's power stat and is saved on the item.
pub fn quench_blade(
    item: &mut Item,
    heat: f32,
    quench_delay_secs: f32,
    ability_map: &AbilityMap,
    msm: &MaterialStatManifest,
) -> Option<BladeQuality> {
    if !is_blade(item) {
        return None;
    }
    let quality = judge_blade(heat, quench_delay_secs);
    item.set_smith_quality(Some(quality));
    item.update_item_state(ability_map, msm);
    Some(quality)
}

/// Material and amount needed to repair an item at an anvil.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RepairCost {
    pub material: &'static str,
    pub amount: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepairError {
    /// The slot is empty or has no item.
    MissingItem,
    /// The item has no durability.
    NotRepairable,
    /// The item is not worn.
    NotDamaged,
    /// The player has too few bars.
    MissingMaterial {
        material: &'static str,
        needed: u32,
        have: u32,
    },
}

/// Pick the repair bar for a metal item id, falling back to iron.
pub fn repair_material_for(item_id: &str) -> &'static str {
    const MATERIALS: [(&str, &str); 9] = [
        ("bloodsteel", "common.items.mineral.ingot.bloodsteel"),
        ("orichalcum", "common.items.mineral.ingot.orichalcum"),
        ("velorite", "common.items.mineral.ingot.orichalcum"),
        ("cobalt", "common.items.mineral.ingot.cobalt"),
        ("steel", "common.items.mineral.ingot.steel"),
        ("bronze", "common.items.mineral.ingot.bronze"),
        ("silver", "common.items.mineral.ingot.silver"),
        ("gold", "common.items.mineral.ingot.gold"),
        ("iron", "common.items.mineral.ingot.iron"),
    ];
    let lower = item_id.to_ascii_lowercase();
    MATERIALS
        .iter()
        .find(|(name, _)| lower.contains(name))
        .map(|(_, ingot)| *ingot)
        .unwrap_or("common.items.mineral.ingot.iron")
}

/// Cost to repair `item`. One bar per four durability points lost, at least one.
pub fn repair_cost(item: &Item) -> Option<RepairCost> {
    if !item.has_durability() {
        return None;
    }
    let lost = item.durability_lost().unwrap_or(0);
    if lost == 0 {
        return None;
    }
    let amount = (lost + 3) / 4;
    let definition_id = item.item_definition_id();
    let item_id = definition_id.itemdef_id().unwrap_or_default();
    Some(RepairCost {
        material: repair_material_for(item_id),
        amount: amount.max(1),
    })
}

fn count_material(inventory: &Inventory, material: &str) -> u32 {
    inventory
        .slots_with_id()
        .filter_map(|(_, slot)| slot.as_ref())
        .filter(|item| item.item_definition_id().itemdef_id() == Some(material))
        .map(|item| item.amount())
        .sum()
}

/// Repair a worn tool or weapon in an inventory slot at an anvil. Consumes
/// bars first, then resets durability. A refused repair leaves the inventory
/// unchanged.
pub fn repair_at_anvil(
    inventory: &mut Inventory,
    slot: InvSlotId,
    ability_map: &AbilityMap,
    msm: &MaterialStatManifest,
) -> Result<RepairCost, RepairError> {
    let item = inventory
        .get(slot)
        .ok_or(RepairError::MissingItem)?;
    if !item.has_durability() {
        return Err(RepairError::NotRepairable);
    }
    if item.durability_lost().unwrap_or(0) == 0 {
        return Err(RepairError::NotDamaged);
    }
    let cost = repair_cost(item).ok_or(RepairError::NotRepairable)?;
    let have = count_material(inventory, cost.material);
    if have < cost.amount {
        return Err(RepairError::MissingMaterial {
            material: cost.material,
            needed: cost.amount,
            have,
        });
    }
    // Consume the bars from any slots that hold the material.
    let mut remaining = cost.amount;
    let slots: Vec<InvSlotId> = inventory
        .slots_with_id()
        .filter_map(|(slot_id, slot)| {
            slot.as_ref()
                .filter(|item| item.item_definition_id().itemdef_id() == Some(cost.material))
                .map(|_| slot_id)
        })
        .collect();
    for slot_id in slots {
        if remaining == 0 {
            break;
        }
        let available = inventory
            .get(slot_id)
            .map(|item| item.amount())
            .unwrap_or(0);
        let take = remaining.min(available);
        if take == 0 {
            continue;
        }
        if let Some(nonzero) = NonZeroU32::new(take) {
            let _ = inventory.take_amount(slot_id, nonzero, ability_map, msm);
            remaining -= take;
        }
    }
    if let Some(Some(item)) = inventory.slot_mut(slot) {
        item.reset_durability(ability_map, msm);
    }
    Ok(cost)
}
