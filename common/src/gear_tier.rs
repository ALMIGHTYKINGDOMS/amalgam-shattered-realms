//! Gear tiers, item levels, ore-driven refining and gem bonus rerolls.
//!
//! The rules in this module are headless so they can be checked without a
//! window. An item carries its tier, item level, tier cap and up to three bonus
//! slots. Refining raises the tier by one with the matching ore and coins at an
//! anvil. Rerolling replaces one bonus slot with a bonus chosen by a gem and
//! paid for with coins.

use crate::{
    comp::{
        Inventory,
        inventory::{
            item::{Item, ItemKind, MaterialStatManifest, Quality, tool::AbilityMap},
            slot::InvSlotId,
        },
    },
    terrain::SpriteKind,
};
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;

/// Coin item used by every smithing station cost.
pub const COIN_ITEM: &str = "common.items.utility.coins";
/// Maximum number of bonus slots an item can have.
pub const MAX_BONUS_SLOTS: usize = 3;
/// Player level cap before the top realm is available.
pub const PLAYER_LEVEL_CAP: u16 = 100;
/// Player level cap once the top realm is in.
pub const TOP_REALM_PLAYER_LEVEL_CAP: u16 = 120;
/// Ore units needed for one refining step.
pub const REFINE_ORE_AMOUNT: u32 = 2;

/// The six gear tiers, from lowest to highest.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord,
)]
pub enum GearTier {
    Common,
    Uncommon,
    Rare,
    Epic,
    Legendary,
    Mythic,
}

impl GearTier {
    pub const ALL: [Self; 6] = [
        Self::Common,
        Self::Uncommon,
        Self::Rare,
        Self::Epic,
        Self::Legendary,
        Self::Mythic,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Common => 0,
            Self::Uncommon => 1,
            Self::Rare => 2,
            Self::Epic => 3,
            Self::Legendary => 4,
            Self::Mythic => 5,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Common => "Common",
            Self::Uncommon => "Uncommon",
            Self::Rare => "Rare",
            Self::Epic => "Epic",
            Self::Legendary => "Legendary",
            Self::Mythic => "Mythic",
        }
    }

    /// Highest item level allowed in this tier.
    pub const fn item_level_cap(self) -> u16 {
        match self {
            Self::Common => 20,
            Self::Uncommon => 40,
            Self::Rare => 60,
            Self::Epic => 80,
            Self::Legendary => 100,
            Self::Mythic => 120,
        }
    }

    /// Lowest player level that can use this tier.
    pub const fn min_player_level(self) -> u16 {
        match self {
            Self::Common => 1,
            Self::Uncommon => 21,
            Self::Rare => 41,
            Self::Epic => 61,
            Self::Legendary => 81,
            Self::Mythic => 101,
        }
    }

    /// Base stat multiplier for gear of this tier.
    pub const fn stat_multiplier(self) -> f32 {
        match self {
            Self::Common => 1.0,
            Self::Uncommon => 1.15,
            Self::Rare => 1.30,
            Self::Epic => 1.50,
            Self::Legendary => 1.75,
            Self::Mythic => 2.10,
        }
    }

    /// Number of bonus slots gear of this tier can use.
    pub const fn bonus_slots(self) -> usize {
        match self {
            Self::Common => 1,
            Self::Uncommon => 1,
            Self::Rare => 2,
            Self::Epic => 2,
            Self::Legendary => 3,
            Self::Mythic => 3,
        }
    }

    pub const fn next(self) -> Option<Self> {
        match self {
            Self::Common => Some(Self::Uncommon),
            Self::Uncommon => Some(Self::Rare),
            Self::Rare => Some(Self::Epic),
            Self::Epic => Some(Self::Legendary),
            Self::Legendary => Some(Self::Mythic),
            Self::Mythic => None,
        }
    }

    /// Default tier for an existing item quality, so old items fit the new
    /// six-tier scale without new asset fields.
    pub const fn from_quality(quality: Quality) -> Self {
        match quality {
            Quality::Low | Quality::Common => Self::Common,
            Quality::Moderate => Self::Uncommon,
            Quality::High => Self::Rare,
            Quality::Epic => Self::Epic,
            Quality::Legendary => Self::Legendary,
            Quality::Artifact | Quality::Debug => Self::Mythic,
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|tier| tier.name().eq_ignore_ascii_case(name))
    }
}

/// Player level cap. The top realm raises the cap from 100 to 120.
pub const fn player_level_cap(top_realm_unlocked: bool) -> u16 {
    if top_realm_unlocked {
        TOP_REALM_PLAYER_LEVEL_CAP
    } else {
        PLAYER_LEVEL_CAP
    }
}

/// True when a player of `player_level` can use gear of this tier and item
/// level. The item level must not be above the player level, the tier must be
/// open to the player, and the item level must not exceed the tier cap.
pub const fn can_use_gear(player_level: u16, tier: GearTier, item_level: u16) -> bool {
    item_level >= 1
        && item_level <= tier.item_level_cap()
        && player_level >= item_level
        && player_level >= tier.min_player_level()
}

/// True when a player can use this item.
pub fn can_use_item(player_level: u16, item: &Item) -> bool {
    can_use_gear(player_level, item.gear_tier(), item.gear_level())
}

/// What a material is used for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OreRole {
    Tier(GearTier),
    Magic,
    Fuel,
}

impl OreRole {
    pub const fn description(self) -> &'static str {
        match self {
            Self::Tier(GearTier::Common) => "Common gear tier",
            Self::Tier(GearTier::Uncommon) => "Uncommon gear tier",
            Self::Tier(GearTier::Rare) => "Rare gear tier",
            Self::Tier(GearTier::Epic) => "Epic gear tier",
            Self::Tier(GearTier::Legendary) => "Legendary gear tier",
            Self::Tier(GearTier::Mythic) => "Mythic gear tier",
            Self::Magic => "Magic gear, not a gear tier",
            Self::Fuel => "Fuel for smelting, not a gear tier",
        }
    }
}

/// Ore and metal table. Steel is the smelted bar used with iron for Uncommon.
pub const ORE_ROLES: &[(&str, OreRole)] = &[
    ("common.items.mineral.ore.copper", OreRole::Tier(GearTier::Common)),
    ("common.items.mineral.ore.tin", OreRole::Tier(GearTier::Common)),
    ("common.items.mineral.ore.iron", OreRole::Tier(GearTier::Uncommon)),
    ("common.items.mineral.ingot.steel", OreRole::Tier(GearTier::Uncommon)),
    ("common.items.mineral.ore.cobalt", OreRole::Tier(GearTier::Rare)),
    ("common.items.mineral.ore.silver", OreRole::Tier(GearTier::Rare)),
    ("common.items.mineral.ore.velorite", OreRole::Tier(GearTier::Epic)),
    ("common.items.mineral.ore.lodestone", OreRole::Tier(GearTier::Legendary)),
    ("common.items.mineral.ore.bloodstone", OreRole::Tier(GearTier::Mythic)),
    ("common.items.mineral.ore.gold", OreRole::Magic),
    ("common.items.mineral.ore.ancient_gold", OreRole::Magic),
    ("common.items.mineral.ore.coal", OreRole::Fuel),
    ("common.items.mineral.stone.coal", OreRole::Fuel),
];

pub fn ore_role(item_id: &str) -> Option<OreRole> {
    ORE_ROLES
        .iter()
        .find_map(|(id, role)| (*id == item_id).then_some(*role))
}

pub fn ore_tier(item_id: &str) -> Option<GearTier> {
    match ore_role(item_id)? {
        OreRole::Tier(tier) => Some(tier),
        OreRole::Magic | OreRole::Fuel => None,
    }
}

pub fn ores_for_tier(tier: GearTier) -> &'static [&'static str] {
    match tier {
        GearTier::Common => &[
            "common.items.mineral.ore.copper",
            "common.items.mineral.ore.tin",
        ],
        GearTier::Uncommon => &[
            "common.items.mineral.ore.iron",
            "common.items.mineral.ingot.steel",
        ],
        GearTier::Rare => &[
            "common.items.mineral.ore.cobalt",
            "common.items.mineral.ore.silver",
        ],
        GearTier::Epic => &["common.items.mineral.ore.velorite"],
        GearTier::Legendary => &["common.items.mineral.ore.lodestone"],
        GearTier::Mythic => &["common.items.mineral.ore.bloodstone"],
    }
}

/// Bonus stats that can be rolled into a gear bonus slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GearBonus {
    Damage,
    Speed,
    Defence,
    Energy,
    SpellPower,
    LifeSteal,
}

impl GearBonus {
    pub const ALL: [Self; 6] = [
        Self::Damage,
        Self::Speed,
        Self::Defence,
        Self::Energy,
        Self::SpellPower,
        Self::LifeSteal,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Damage => "damage",
            Self::Speed => "speed",
            Self::Defence => "defence",
            Self::Energy => "energy",
            Self::SpellPower => "spell power",
            Self::LifeSteal => "life steal",
        }
    }
}

/// One rolled bonus stored in an item's slot.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GearBonusRoll {
    pub bonus: GearBonus,
    pub value: f32,
}

/// Gem stones and the bonus each one rerolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GearGem {
    Amethyst,
    Ruby,
    Sapphire,
    Emerald,
    Topaz,
    Diamond,
}

impl GearGem {
    pub const ALL: [Self; 6] = [
        Self::Amethyst,
        Self::Ruby,
        Self::Sapphire,
        Self::Emerald,
        Self::Topaz,
        Self::Diamond,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Amethyst => "amethyst",
            Self::Ruby => "ruby",
            Self::Sapphire => "sapphire",
            Self::Emerald => "emerald",
            Self::Topaz => "topaz",
            Self::Diamond => "diamond",
        }
    }

    pub const fn item_id(self) -> &'static str {
        match self {
            Self::Amethyst => "common.items.mineral.gem.amethyst",
            Self::Ruby => "common.items.mineral.gem.ruby",
            Self::Sapphire => "common.items.mineral.gem.sapphire",
            Self::Emerald => "common.items.mineral.gem.emerald",
            Self::Topaz => "common.items.mineral.gem.topaz",
            Self::Diamond => "common.items.mineral.gem.diamond",
        }
    }

    pub const fn bonus(self) -> GearBonus {
        match self {
            Self::Amethyst => GearBonus::SpellPower,
            Self::Ruby => GearBonus::Damage,
            Self::Sapphire => GearBonus::Energy,
            Self::Emerald => GearBonus::LifeSteal,
            Self::Topaz => GearBonus::Speed,
            Self::Diamond => GearBonus::Defence,
        }
    }
}

pub fn is_gear(item: &Item) -> bool {
    matches!(
        &*item.kind(),
        ItemKind::Tool(_) | ItemKind::Armor(_) | ItemKind::Glider
    )
}

/// Coin cost to refine into `tier`.
pub const fn refine_coin_cost(tier: GearTier) -> u32 {
    match tier {
        GearTier::Common => 0,
        GearTier::Uncommon => 50,
        GearTier::Rare => 100,
        GearTier::Epic => 200,
        GearTier::Legendary => 400,
        GearTier::Mythic => 800,
    }
}

/// Coin cost to reroll one bonus slot.
pub fn reroll_coin_cost(tier: GearTier, bonus_slot: usize) -> u32 {
    25 + tier.index() as u32 * 25 + bonus_slot as u32 * 10
}

/// Rolled bonus value for a 0..1 roll.
pub fn roll_bonus_value(tier: GearTier, roll: f32) -> f32 {
    let roll = if roll.is_finite() {
        roll.clamp(0.0, 1.0)
    } else {
        0.0
    };
    0.04 + tier.index() as f32 * 0.01 + roll * 0.04
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RefineReceipt {
    pub from: GearTier,
    pub to: GearTier,
    pub ore_tier: GearTier,
    pub ore_amount: u32,
    pub coins: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefineError {
    MissingItem,
    NotGear,
    WrongStation,
    AtMaxTier,
    TierCapReached { current: GearTier, cap: GearTier },
    MissingOre { tier: GearTier, needed: u32, have: u32 },
    MissingCoins { needed: u32, have: u32 },
}

fn item_id_matches(item: &Item, ids: &[&str]) -> bool {
    item.item_definition_id()
        .itemdef_id()
        .is_some_and(|id| ids.contains(&id))
}

fn count_materials(inventory: &Inventory, ids: &[&str]) -> u32 {
    inventory
        .slots_with_id()
        .filter_map(|(_, slot)| slot.as_ref())
        .filter(|item| item_id_matches(item, ids))
        .map(Item::amount)
        .sum()
}

fn take_materials(
    inventory: &mut Inventory,
    ids: &[&str],
    mut amount: u32,
    ability_map: &AbilityMap,
    msm: &MaterialStatManifest,
) {
    if amount == 0 {
        return;
    }
    let slots: Vec<InvSlotId> = inventory
        .slots_with_id()
        .filter_map(|(slot_id, slot)| {
            slot.as_ref()
                .filter(|item| item_id_matches(item, ids))
                .map(|_| slot_id)
        })
        .collect();
    for slot_id in slots {
        if amount == 0 {
            break;
        }
        let available = inventory.get(slot_id).map(Item::amount).unwrap_or(0);
        let take = amount.min(available);
        if take == 0 {
            continue;
        }
        if let Some(nonzero) = NonZeroU32::new(take) {
            let _ = inventory.take_amount(slot_id, nonzero, ability_map, msm);
            amount -= take;
        }
    }
}

/// Refine the item in `slot` by one tier at a smithing station. The station
/// must be an anvil. Refining consumes the ore of the target tier and coins.
/// The item's kind, components and ability set are unchanged.
pub fn refine_at_smithing_station(
    inventory: &mut Inventory,
    slot: InvSlotId,
    station: SpriteKind,
    ability_map: &AbilityMap,
    msm: &MaterialStatManifest,
) -> Result<RefineReceipt, RefineError> {
    if station != SpriteKind::Anvil {
        return Err(RefineError::WrongStation);
    }
    let (from, cap) = {
        let item = inventory.get(slot).ok_or(RefineError::MissingItem)?;
        if !is_gear(item) {
            return Err(RefineError::NotGear);
        }
        (item.gear_tier(), item.gear_tier_cap())
    };
    let to = from.next().ok_or(RefineError::AtMaxTier)?;
    if to > cap {
        return Err(RefineError::TierCapReached { current: from, cap });
    }
    let ore_ids = ores_for_tier(to);
    let ore_have = count_materials(inventory, ore_ids);
    if ore_have < REFINE_ORE_AMOUNT {
        return Err(RefineError::MissingOre {
            tier: to,
            needed: REFINE_ORE_AMOUNT,
            have: ore_have,
        });
    }
    let coins = refine_coin_cost(to);
    let coin_ids = [COIN_ITEM];
    let coin_have = count_materials(inventory, &coin_ids);
    if coin_have < coins {
        return Err(RefineError::MissingCoins {
            needed: coins,
            have: coin_have,
        });
    }
    take_materials(inventory, ore_ids, REFINE_ORE_AMOUNT, ability_map, msm);
    take_materials(inventory, &coin_ids, coins, ability_map, msm);
    let item = inventory
        .slot_mut(slot)
        .and_then(Option::as_mut)
        .ok_or(RefineError::MissingItem)?;
    item.set_gear_tier(to);
    item.update_item_state(ability_map, msm);
    Ok(RefineReceipt {
        from,
        to,
        ore_tier: to,
        ore_amount: REFINE_ORE_AMOUNT,
        coins,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RerollReceipt {
    pub bonus_slot: usize,
    pub roll: GearBonusRoll,
    pub coins: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RerollError {
    MissingItem,
    NotGear,
    WrongStation,
    NoSuchBonusSlot { slot: usize, max: usize },
    MissingGem { gem: &'static str, have: u32 },
    MissingCoins { needed: u32, have: u32 },
}

/// Reroll one bonus slot with a matching gem and coins at a smithing station.
/// `roll` is in 0..1 and sets the bonus strength. A refused reroll leaves the
/// inventory and item unchanged.
pub fn reroll_bonus_at_smithing_station(
    inventory: &mut Inventory,
    slot: InvSlotId,
    bonus_slot: usize,
    gem: GearGem,
    roll: f32,
    station: SpriteKind,
    ability_map: &AbilityMap,
    msm: &MaterialStatManifest,
) -> Result<RerollReceipt, RerollError> {
    if station != SpriteKind::Anvil {
        return Err(RerollError::WrongStation);
    }
    let (tier, max_slots) = {
        let item = inventory.get(slot).ok_or(RerollError::MissingItem)?;
        if !is_gear(item) {
            return Err(RerollError::NotGear);
        }
        (item.gear_tier(), item.gear_bonus_slots())
    };
    if bonus_slot >= max_slots || bonus_slot >= MAX_BONUS_SLOTS {
        return Err(RerollError::NoSuchBonusSlot {
            slot: bonus_slot,
            max: max_slots,
        });
    }
    let gem_ids = [gem.item_id()];
    let gem_have = count_materials(inventory, &gem_ids);
    if gem_have < 1 {
        return Err(RerollError::MissingGem {
            gem: gem.name(),
            have: gem_have,
        });
    }
    let coins = reroll_coin_cost(tier, bonus_slot);
    let coin_ids = [COIN_ITEM];
    let coin_have = count_materials(inventory, &coin_ids);
    if coin_have < coins {
        return Err(RerollError::MissingCoins {
            needed: coins,
            have: coin_have,
        });
    }
    take_materials(inventory, &gem_ids, 1, ability_map, msm);
    take_materials(inventory, &coin_ids, coins, ability_map, msm);
    let item = inventory
        .slot_mut(slot)
        .and_then(Option::as_mut)
        .ok_or(RerollError::MissingItem)?;
    let bonus_roll = GearBonusRoll {
        bonus: gem.bonus(),
        value: roll_bonus_value(tier, roll),
    };
    if !item.set_gear_bonus(bonus_slot, Some(bonus_roll)) {
        return Err(RerollError::NoSuchBonusSlot {
            slot: bonus_slot,
            max: max_slots,
        });
    }
    item.update_item_state(ability_map, msm);
    Ok(RerollReceipt {
        bonus_slot,
        roll: bonus_roll,
        coins,
    })
}
