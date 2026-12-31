//! Seamcraft trait-fusion rules.
//!
//! This is the deterministic rules core for Seamcraft: two items each
//! contribute one chosen trait, the result keeps both traits, gets a visible
//! seam, and accepts a tradeoff. Tempering can stabilize the seam or overcharge
//! it for a stronger result with one extra drawback.
//!
//! Traits, their payoffs, their tradeoffs, and their conflict pairs live in one
//! data table (`TRAIT_ROWS`). Inventory fusion uses this module from
//! `comp::inventory::seam`, the server validates `CraftEvent::SeamFuse` at a
//! Seamforge, and tooltips show the saved seam.

use serde::{Deserialize, Serialize};
use std::fmt;

/// One inheritable Seamcraft trait.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SeamTrait {
    /// Rewards precise timing.
    Keen,
    /// Rewards staying on a target.
    Relentless,
    /// Fire-aligned, conflicts with `Tidetouched` and `Frostbound`.
    Emberbound,
    /// Water-aligned, conflicts with `Emberbound` and `Venombound`.
    Tidetouched,
    /// Defensive, slow but sturdy; conflicts with `Stormcalled`.
    Stonewrought,
    /// Mobile and burst-oriented; conflicts with `Stonewrought`.
    Stormcalled,
    /// Heavy strikes at the cost of speed.
    Brutal,
    /// Quick strikes at the cost of health.
    Deft,
    /// Stronger buffs at the cost of movement speed.
    Vigilant,
    /// Longer reach at the cost of energy.
    Duelist,
    /// Cold-aligned, conflicts with `Emberbound`.
    Frostbound,
    /// Poison-aligned, conflicts with `Tidetouched`.
    Venombound,
    /// Storm-aligned buff strength.
    Tempestbound,
    /// Growth-aligned buff strength with a durability cost.
    Verdant,
    /// Wide strikes with a movement cost.
    Wildheart,
    /// Arcane reach and energy reward.
    Runebound,
    /// Raw power that eats durability; conflicts with `Verdant`.
    Hollowbound,
    /// Fine energy and precision at a recovery cost.
    Seamweaver,
}

/// A family of traits that share a theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TraitFamily {
    Martial,
    Elemental,
    Primal,
    Arcane,
}

/// Which tool stat a trait bonus raises.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolPayoffStat {
    Power,
    EffectPower,
    Speed,
    Range,
    EnergyEfficiency,
    BuffStrength,
}

/// Which armor stat a trait bonus raises.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmorPayoffStat {
    Protection,
    PoiseResilience,
    EnergyMax,
    EnergyReward,
    PrecisionPower,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolPayoff {
    pub stat: ToolPayoffStat,
    pub percent: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArmorPayoff {
    pub stat: ArmorPayoffStat,
    pub percent: i16,
}

/// One data row of trait rules: text, payoffs, tradeoff, and conflict pairs.
#[derive(Clone, Copy, Debug)]
pub struct TraitRow {
    pub trait_: SeamTrait,
    pub id: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    pub family: TraitFamily,
    pub tool: Option<ToolPayoff>,
    pub armor: Option<ArmorPayoff>,
    pub tradeoff: Tradeoff,
    /// Traits in the same seam that reject this trait. The check is symmetric.
    pub conflicts: &'static [SeamTrait],
}

const fn tool(stat: ToolPayoffStat, percent: i16) -> Option<ToolPayoff> {
    Some(ToolPayoff { stat, percent })
}

const fn armor(stat: ArmorPayoffStat, percent: i16) -> Option<ArmorPayoff> {
    Some(ArmorPayoff { stat, percent })
}

/// Every trait as a data row. The order matches the `SeamTrait` enum so the
/// row lookup is a direct index.
pub const TRAIT_ROWS: [TraitRow; 18] = [
    TraitRow {
        trait_: SeamTrait::Keen,
        id: "keen",
        name: "Keen",
        summary: "Critical hits briefly sharpen the next swing.",
        family: TraitFamily::Martial,
        tool: tool(ToolPayoffStat::Power, 12),
        armor: armor(ArmorPayoffStat::PrecisionPower, 10),
        tradeoff: Tradeoff {
            effect: "−10% poise damage",
            stat: TradeoffStat::PoiseDamage,
            percent: -10,
        },
        conflicts: &[],
    },
    TraitRow {
        trait_: SeamTrait::Relentless,
        id: "relentless",
        name: "Relentless",
        summary: "Consecutive hits build pressure on the same target.",
        family: TraitFamily::Martial,
        tool: tool(ToolPayoffStat::EffectPower, 10),
        armor: armor(ArmorPayoffStat::PoiseResilience, 8),
        tradeoff: Tradeoff {
            effect: "−8% movement speed while charging",
            stat: TradeoffStat::ChargeMoveSpeed,
            percent: -8,
        },
        conflicts: &[],
    },
    TraitRow {
        trait_: SeamTrait::Emberbound,
        id: "emberbound",
        name: "Emberbound",
        summary: "Heavy attacks leave a short burning seam on the ground.",
        family: TraitFamily::Elemental,
        tool: tool(ToolPayoffStat::EffectPower, 14),
        armor: armor(ArmorPayoffStat::EnergyReward, 10),
        tradeoff: Tradeoff {
            effect: "−10% maximum energy",
            stat: TradeoffStat::MaxEnergy,
            percent: -10,
        },
        conflicts: &[SeamTrait::Tidetouched, SeamTrait::Frostbound],
    },
    TraitRow {
        trait_: SeamTrait::Tidetouched,
        id: "tidetouched",
        name: "Tidetouched",
        summary: "Aligning attacks restore a little energy.",
        family: TraitFamily::Elemental,
        tool: tool(ToolPayoffStat::EnergyEfficiency, 15),
        armor: armor(ArmorPayoffStat::EnergyMax, 10),
        tradeoff: Tradeoff {
            effect: "−10% energy regeneration while dry",
            stat: TradeoffStat::EnergyRegen,
            percent: -10,
        },
        conflicts: &[SeamTrait::Emberbound, SeamTrait::Venombound],
    },
    TraitRow {
        trait_: SeamTrait::Stonewrought,
        id: "stonewrought",
        name: "Stonewrought",
        summary: "Blocking or bracing reduces the next hit taken.",
        family: TraitFamily::Primal,
        tool: tool(ToolPayoffStat::Power, 10),
        armor: armor(ArmorPayoffStat::Protection, 10),
        tradeoff: Tradeoff {
            effect: "−8% attack speed",
            stat: TradeoffStat::AttackSpeed,
            percent: -8,
        },
        conflicts: &[SeamTrait::Stormcalled],
    },
    TraitRow {
        trait_: SeamTrait::Stormcalled,
        id: "stormcalled",
        name: "Stormcalled",
        summary: "Rolling through an attack speeds up the next ability.",
        family: TraitFamily::Primal,
        tool: tool(ToolPayoffStat::Speed, 12),
        armor: None,
        tradeoff: Tradeoff {
            effect: "−10% maximum health",
            stat: TradeoffStat::MaxHealth,
            percent: -10,
        },
        conflicts: &[SeamTrait::Stonewrought],
    },
    TraitRow {
        trait_: SeamTrait::Brutal,
        id: "brutal",
        name: "Brutal",
        summary: "Heavy blows land harder but slower.",
        family: TraitFamily::Martial,
        tool: tool(ToolPayoffStat::Power, 16),
        armor: None,
        tradeoff: Tradeoff {
            effect: "−10% attack speed",
            stat: TradeoffStat::AttackSpeed,
            percent: -10,
        },
        conflicts: &[SeamTrait::Deft],
    },
    TraitRow {
        trait_: SeamTrait::Deft,
        id: "deft",
        name: "Deft",
        summary: "Quick strikes favour precision over health.",
        family: TraitFamily::Martial,
        tool: tool(ToolPayoffStat::Speed, 10),
        armor: armor(ArmorPayoffStat::PrecisionPower, 10),
        tradeoff: Tradeoff {
            effect: "−8% maximum health",
            stat: TradeoffStat::MaxHealth,
            percent: -8,
        },
        conflicts: &[SeamTrait::Brutal],
    },
    TraitRow {
        trait_: SeamTrait::Vigilant,
        id: "vigilant",
        name: "Vigilant",
        summary: "Buffs last longer while you keep moving.",
        family: TraitFamily::Martial,
        tool: tool(ToolPayoffStat::BuffStrength, 14),
        armor: armor(ArmorPayoffStat::PoiseResilience, 10),
        tradeoff: Tradeoff {
            effect: "−6% movement speed",
            stat: TradeoffStat::MoveSpeed,
            percent: -6,
        },
        conflicts: &[],
    },
    TraitRow {
        trait_: SeamTrait::Duelist,
        id: "duelist",
        name: "Duelist",
        summary: "Longer reach lets you strike first.",
        family: TraitFamily::Martial,
        tool: tool(ToolPayoffStat::Range, 12),
        armor: armor(ArmorPayoffStat::EnergyReward, 8),
        tradeoff: Tradeoff {
            effect: "−8% maximum energy",
            stat: TradeoffStat::MaxEnergy,
            percent: -8,
        },
        conflicts: &[],
    },
    TraitRow {
        trait_: SeamTrait::Frostbound,
        id: "frostbound",
        name: "Frostbound",
        summary: "Cold strikes slow the foe and harden your guard.",
        family: TraitFamily::Elemental,
        tool: tool(ToolPayoffStat::EffectPower, 12),
        armor: armor(ArmorPayoffStat::Protection, 10),
        tradeoff: Tradeoff {
            effect: "−8% attack speed",
            stat: TradeoffStat::AttackSpeed,
            percent: -8,
        },
        conflicts: &[SeamTrait::Emberbound],
    },
    TraitRow {
        trait_: SeamTrait::Venombound,
        id: "venombound",
        name: "Venombound",
        summary: "Lingering poison power weakens your body.",
        family: TraitFamily::Elemental,
        tool: tool(ToolPayoffStat::EffectPower, 16),
        armor: armor(ArmorPayoffStat::EnergyReward, 8),
        tradeoff: Tradeoff {
            effect: "−8% maximum health",
            stat: TradeoffStat::MaxHealth,
            percent: -8,
        },
        conflicts: &[SeamTrait::Tidetouched],
    },
    TraitRow {
        trait_: SeamTrait::Tempestbound,
        id: "tempestbound",
        name: "Tempestbound",
        summary: "Stronger buffs, but you jump lower.",
        family: TraitFamily::Elemental,
        tool: tool(ToolPayoffStat::BuffStrength, 12),
        armor: armor(ArmorPayoffStat::EnergyMax, 8),
        tradeoff: Tradeoff {
            effect: "−10% jump height",
            stat: TradeoffStat::Jump,
            percent: -10,
        },
        conflicts: &[],
    },
    TraitRow {
        trait_: SeamTrait::Verdant,
        id: "verdant",
        name: "Verdant",
        summary: "Wild growth strengthens buffs but wears gear down faster.",
        family: TraitFamily::Primal,
        tool: tool(ToolPayoffStat::BuffStrength, 16),
        armor: armor(ArmorPayoffStat::EnergyMax, 12),
        tradeoff: Tradeoff {
            effect: "+15% durability drain",
            stat: TradeoffStat::DurabilityDrain,
            percent: 15,
        },
        conflicts: &[SeamTrait::Hollowbound],
    },
    TraitRow {
        trait_: SeamTrait::Wildheart,
        id: "wildheart",
        name: "Wildheart",
        summary: "Wide strikes feed your stamina at a cost to speed.",
        family: TraitFamily::Primal,
        tool: tool(ToolPayoffStat::Range, 10),
        armor: armor(ArmorPayoffStat::EnergyMax, 12),
        tradeoff: Tradeoff {
            effect: "−8% movement speed",
            stat: TradeoffStat::MoveSpeed,
            percent: -8,
        },
        conflicts: &[],
    },
    TraitRow {
        trait_: SeamTrait::Runebound,
        id: "runebound",
        name: "Runebound",
        summary: "Runes extend your reach and restore energy.",
        family: TraitFamily::Arcane,
        tool: tool(ToolPayoffStat::Range, 16),
        armor: armor(ArmorPayoffStat::EnergyReward, 10),
        tradeoff: Tradeoff {
            effect: "−8% energy efficiency",
            stat: TradeoffStat::EnergyEfficiency,
            percent: -8,
        },
        conflicts: &[],
    },
    TraitRow {
        trait_: SeamTrait::Hollowbound,
        id: "hollowbound",
        name: "Hollowbound",
        summary: "The seam burns bright and eats durability.",
        family: TraitFamily::Arcane,
        tool: tool(ToolPayoffStat::Power, 18),
        armor: None,
        tradeoff: Tradeoff {
            effect: "+20% durability drain",
            stat: TradeoffStat::DurabilityDrain,
            percent: 20,
        },
        conflicts: &[SeamTrait::Verdant],
    },
    TraitRow {
        trait_: SeamTrait::Seamweaver,
        id: "seamweaver",
        name: "Seamweaver",
        summary: "A finer seam improves energy use and precision.",
        family: TraitFamily::Arcane,
        tool: tool(ToolPayoffStat::EnergyEfficiency, 12),
        armor: armor(ArmorPayoffStat::PrecisionPower, 8),
        tradeoff: Tradeoff {
            effect: "−8% recovery speed",
            stat: TradeoffStat::RecoverySpeed,
            percent: -8,
        },
        conflicts: &[],
    },
];

impl SeamTrait {
    /// Every trait available.
    pub const ALL: [SeamTrait; 18] = [
        SeamTrait::Keen,
        SeamTrait::Relentless,
        SeamTrait::Emberbound,
        SeamTrait::Tidetouched,
        SeamTrait::Stonewrought,
        SeamTrait::Stormcalled,
        SeamTrait::Brutal,
        SeamTrait::Deft,
        SeamTrait::Vigilant,
        SeamTrait::Duelist,
        SeamTrait::Frostbound,
        SeamTrait::Venombound,
        SeamTrait::Tempestbound,
        SeamTrait::Verdant,
        SeamTrait::Wildheart,
        SeamTrait::Runebound,
        SeamTrait::Hollowbound,
        SeamTrait::Seamweaver,
    ];

    /// The data row for this trait.
    pub fn row(self) -> &'static TraitRow {
        let index = self as usize;
        debug_assert_eq!(TRAIT_ROWS[index].trait_, self);
        &TRAIT_ROWS[index]
    }

    /// Stable identifier used by data files, locale keys, and save records.
    pub fn id(self) -> &'static str { self.row().id }

    /// Player-facing name.
    pub fn name(self) -> &'static str { self.row().name }

    /// One-line explanation of what the trait lets the player do.
    pub fn summary(self) -> &'static str { self.row().summary }

    /// Trait family used for theme grouping.
    pub fn family(self) -> TraitFamily { self.row().family }

    /// The base tradeoff that every seam carrying this trait accepts.
    pub fn tradeoff(self) -> Tradeoff { self.row().tradeoff }

    /// True when the two traits are opposites and cannot share a seam.
    pub fn conflicts_with(self, other: SeamTrait) -> bool {
        self.row().conflicts.contains(&other) || other.row().conflicts.contains(&self)
    }
}

/// Which stat a seam tradeoff modifies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TradeoffStat {
    PoiseDamage,
    ChargeMoveSpeed,
    MaxEnergy,
    EnergyRegen,
    AttackSpeed,
    MaxHealth,
    /// Positive percent means faster durability loss per death.
    DurabilityDrain,
    MoveSpeed,
    Jump,
    EnergyEfficiency,
    RecoverySpeed,
}

/// A signed percentage change applied as part of a seam.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct Tradeoff {
    pub effect: &'static str,
    pub stat: TradeoffStat,
    pub percent: i16,
}

/// How the seam is finished at the forge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Temper {
    /// Default: both traits, both base tradeoffs.
    Stable,
    /// Stronger seam payoff with one extra drawback.
    Overcharge,
}

/// The type of seam a preview produces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SeamKind {
    Stable,
    Overcharged,
}

/// One item offered to a Seamforge.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeamItem {
    /// Stable item instance identifier so a preview can match the real item.
    pub item_id: u64,
    /// Display name used in the preview.
    pub name: String,
    /// Traits this item can pass into the seam.
    pub traits: Vec<SeamTrait>,
}

/// Why a fusion request was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeamError {
    /// Both inputs point at the same item instance.
    SameItem,
    /// The chosen trait is not present on that item.
    TraitNotOnItem { side: SeamSide, trait_: SeamTrait },
    /// The same trait was chosen from both items.
    DuplicateTrait(SeamTrait),
    /// The two chosen traits are opposites and cannot be fused.
    ConflictingTraits(SeamTrait, SeamTrait),
}

/// Which side of the forge an error refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeamSide {
    First,
    Second,
}

impl fmt::Display for SeamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SeamError::SameItem => write!(f, "Choose two different items."),
            SeamError::TraitNotOnItem { side, trait_ } => {
                let side = match side {
                    SeamSide::First => "first",
                    SeamSide::Second => "second",
                };
                write!(f, "The {} item does not carry {}.", side, trait_.name())
            },
            SeamError::DuplicateTrait(t) => {
                write!(f, "Both items cannot pass the same trait ({}).", t.name())
            },
            SeamError::ConflictingTraits(a, b) => {
                write!(
                    f,
                    "{} and {} are opposites and reject each other.",
                    a.name(),
                    b.name()
                )
            },
        }
    }
}

impl std::error::Error for SeamError {}

/// The deterministic outcome shown before a player commits.
///
/// The server builds this from the same inputs and sends it to the client, so
/// only serialization is derived; previews are never accepted from a client.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SeamPreview {
    pub first_item_id: u64,
    pub second_item_id: u64,
    pub suggested_name: String,
    pub traits: [SeamTrait; 2],
    pub kind: SeamKind,
    pub tradeoffs: Vec<Tradeoff>,
}

/// Extra tradeoff added by an overcharged seam.
const OVERCHARGE_TRADEOFF: Tradeoff = Tradeoff {
    effect: "+15% durability drain per death",
    stat: TradeoffStat::DurabilityDrain,
    percent: 15,
};

/// Extra payoff multiplier applied to trait bonuses on an overcharged seam.
const OVERCHARGE_PAYOFF: f32 = 1.25;

/// Multipliers applied to a tool's combat stats by a seam's traits.
///
/// `1.0` leaves the stat unchanged. These are applied to the stats derived
/// from an item, so client prediction, server combat, and the tooltip all use
/// the same numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeamToolModifiers {
    pub power: f32,
    pub effect_power: f32,
    pub speed: f32,
    pub range: f32,
    pub energy_efficiency: f32,
    pub buff_strength: f32,
}

impl Default for SeamToolModifiers {
    fn default() -> Self {
        Self {
            power: 1.0,
            effect_power: 1.0,
            speed: 1.0,
            range: 1.0,
            energy_efficiency: 1.0,
            buff_strength: 1.0,
        }
    }
}

/// Multipliers applied to an armor piece's defensive stats by a seam.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeamArmorModifiers {
    pub protection: f32,
    pub poise_resilience: f32,
    pub energy_max: f32,
    pub energy_reward: f32,
    pub precision_power: f32,
}

impl Default for SeamArmorModifiers {
    fn default() -> Self {
        Self {
            protection: 1.0,
            poise_resilience: 1.0,
            energy_max: 1.0,
            energy_reward: 1.0,
            precision_power: 1.0,
        }
    }
}

/// Multipliers applied to the wearer's combat stats by a seam's tradeoffs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeamCharacterModifiers {
    pub poise_damage: f32,
    pub charge_move_speed: f32,
    pub max_energy: f32,
    pub energy_reward: f32,
    pub attack_speed: f32,
    pub max_health: f32,
    pub move_speed: f32,
    pub jump: f32,
    pub energy_efficiency: f32,
    pub recovery_speed: f32,
}

impl Default for SeamCharacterModifiers {
    fn default() -> Self {
        Self {
            poise_damage: 1.0,
            charge_move_speed: 1.0,
            max_energy: 1.0,
            energy_reward: 1.0,
            attack_speed: 1.0,
            max_health: 1.0,
            move_speed: 1.0,
            jump: 1.0,
            energy_efficiency: 1.0,
            recovery_speed: 1.0,
        }
    }
}

impl SeamCharacterModifiers {
    /// Multiply these modifiers with another seam's modifiers.
    pub fn combine(&mut self, other: Self) {
        self.poise_damage *= other.poise_damage;
        self.charge_move_speed *= other.charge_move_speed;
        self.max_energy *= other.max_energy;
        self.energy_reward *= other.energy_reward;
        self.attack_speed *= other.attack_speed;
        self.max_health *= other.max_health;
        self.move_speed *= other.move_speed;
        self.jump *= other.jump;
        self.energy_efficiency *= other.energy_efficiency;
        self.recovery_speed *= other.recovery_speed;
    }
}

/// The seam carried by a fused item instance.
///
/// Only the chosen traits and temper are stored; tradeoffs, the display name,
/// and tooltip lines are derived from them, so saves stay small and
/// deterministic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SeamState {
    pub traits: [SeamTrait; 2],
    pub kind: SeamKind,
}

impl SeamState {
    /// Build a seam and reject duplicate or conflicting traits.
    pub fn new(traits: [SeamTrait; 2], kind: SeamKind) -> Result<Self, SeamError> {
        let state = Self { traits, kind };
        state.validate()?;
        Ok(state)
    }

    /// Check that the two traits can share a seam.
    pub fn validate(&self) -> Result<(), SeamError> {
        let [first, second] = self.traits;
        if first == second {
            return Err(SeamError::DuplicateTrait(first));
        }
        if first.conflicts_with(second) {
            return Err(SeamError::ConflictingTraits(first, second));
        }
        Ok(())
    }

    fn payoff_multiplier(&self) -> f32 {
        match self.kind {
            SeamKind::Stable => 1.0,
            SeamKind::Overcharged => OVERCHARGE_PAYOFF,
        }
    }

    /// Tool stat multipliers from this seam's traits. Overcharged seams
    /// strengthen the trait payoff.
    pub fn tool_modifiers(&self) -> SeamToolModifiers {
        let mut m = SeamToolModifiers::default();
        let payoff = self.payoff_multiplier();
        for trait_ in self.traits {
            if let Some(p) = trait_.row().tool {
                let factor = 1.0 + f32::from(p.percent) / 100.0 * payoff;
                match p.stat {
                    ToolPayoffStat::Power => m.power *= factor,
                    ToolPayoffStat::EffectPower => m.effect_power *= factor,
                    ToolPayoffStat::Speed => m.speed *= factor,
                    ToolPayoffStat::Range => m.range *= factor,
                    ToolPayoffStat::EnergyEfficiency => m.energy_efficiency *= factor,
                    ToolPayoffStat::BuffStrength => m.buff_strength *= factor,
                }
            }
        }
        m
    }

    /// Armor stat multipliers from this seam's traits and applicable tradeoffs.
    pub fn armor_modifiers(&self) -> SeamArmorModifiers {
        let mut m = SeamArmorModifiers::default();
        let payoff = self.payoff_multiplier();
        for trait_ in self.traits {
            if let Some(p) = trait_.row().armor {
                let factor = 1.0 + f32::from(p.percent) / 100.0 * payoff;
                match p.stat {
                    ArmorPayoffStat::Protection => m.protection *= factor,
                    ArmorPayoffStat::PoiseResilience => m.poise_resilience *= factor,
                    ArmorPayoffStat::EnergyMax => m.energy_max *= factor,
                    ArmorPayoffStat::EnergyReward => m.energy_reward *= factor,
                    ArmorPayoffStat::PrecisionPower => m.precision_power *= factor,
                }
            }
        }
        for tradeoff in self.tradeoffs() {
            let factor = 1.0 + f32::from(tradeoff.percent) / 100.0;
            match tradeoff.stat {
                TradeoffStat::MaxEnergy => m.energy_max *= factor,
                TradeoffStat::EnergyRegen => m.energy_reward *= factor,
                _ => {}
            }
        }
        m
    }

    /// Character stat multipliers from this seam's tradeoffs.
    pub fn character_modifiers(&self) -> SeamCharacterModifiers {
        let mut m = SeamCharacterModifiers::default();
        for tradeoff in self.tradeoffs() {
            let factor = 1.0 + f32::from(tradeoff.percent) / 100.0;
            match tradeoff.stat {
                TradeoffStat::PoiseDamage => m.poise_damage *= factor,
                TradeoffStat::ChargeMoveSpeed => m.charge_move_speed *= factor,
                TradeoffStat::MaxEnergy => m.max_energy *= factor,
                TradeoffStat::EnergyRegen => m.energy_reward *= factor,
                TradeoffStat::AttackSpeed => m.attack_speed *= factor,
                TradeoffStat::MaxHealth => m.max_health *= factor,
                TradeoffStat::MoveSpeed => m.move_speed *= factor,
                TradeoffStat::Jump => m.jump *= factor,
                TradeoffStat::EnergyEfficiency => m.energy_efficiency *= factor,
                TradeoffStat::RecoverySpeed => m.recovery_speed *= factor,
                // Durability drain is applied per item when durability is lost.
                TradeoffStat::DurabilityDrain => {}
            }
        }
        m
    }

    /// Multiplier for durability lost when this item is damaged.
    /// `1.0` keeps the normal one point of durability loss.
    pub fn durability_drain_multiplier(&self) -> f32 {
        let mut multiplier = 1.0;
        for tradeoff in self.tradeoffs() {
            if tradeoff.stat == TradeoffStat::DurabilityDrain {
                multiplier *= 1.0 + f32::from(tradeoff.percent) / 100.0;
            }
        }
        multiplier
    }

    /// Tradeoffs applied by this seam.
    pub fn tradeoffs(&self) -> Vec<Tradeoff> {
        let mut tradeoffs = vec![self.traits[0].tradeoff(), self.traits[1].tradeoff()];
        if self.kind == SeamKind::Overcharged {
            tradeoffs.push(OVERCHARGE_TRADEOFF);
        }
        tradeoffs
    }

    /// Deterministic, order-independent display name.
    pub fn suggested_name(&self) -> String { suggested_name(self.traits[0], self.traits[1]) }

    /// Build the saved state from a computed preview.
    pub fn from_preview(preview: &SeamPreview) -> Self {
        Self {
            traits: preview.traits,
            kind: preview.kind,
        }
    }

    /// Player-facing summary lines, used by item tooltips.
    pub fn summary_lines(&self) -> Vec<String> {
        let kind = match self.kind {
            SeamKind::Stable => "Stable",
            SeamKind::Overcharged => "Overcharged",
        };
        let mut lines = vec![format!("{} ({})", self.suggested_name(), kind)];
        for trait_ in self.traits {
            lines.push(format!("{}: {}", trait_.name(), trait_.summary()));
        }
        for tradeoff in self.tradeoffs() {
            lines.push(format!("Tradeoff: {}", tradeoff.effect));
        }
        lines
    }
}

/// Choose one trait from each item and combine them into a seam.
///
/// Pure validation shared by previews, recipe checks, and the server.
pub fn fuse_traits(
    first_traits: &[SeamTrait],
    first_trait: SeamTrait,
    second_traits: &[SeamTrait],
    second_trait: SeamTrait,
    temper: Temper,
) -> Result<SeamState, SeamError> {
    if !first_traits.contains(&first_trait) {
        return Err(SeamError::TraitNotOnItem {
            side: SeamSide::First,
            trait_: first_trait,
        });
    }
    if !second_traits.contains(&second_trait) {
        return Err(SeamError::TraitNotOnItem {
            side: SeamSide::Second,
            trait_: second_trait,
        });
    }
    if first_trait == second_trait {
        return Err(SeamError::DuplicateTrait(first_trait));
    }
    if first_trait.conflicts_with(second_trait) {
        return Err(SeamError::ConflictingTraits(first_trait, second_trait));
    }
    Ok(SeamState {
        traits: [first_trait, second_trait],
        kind: match temper {
            Temper::Stable => SeamKind::Stable,
            Temper::Overcharge => SeamKind::Overcharged,
        },
    })
}

/// Build the preview for a fusion without committing anything.
///
/// The result is fully determined by the inputs, so the server can recompute
/// it and reject a client preview that does not match.
pub fn preview_fusion(
    first: &SeamItem,
    first_trait: SeamTrait,
    second: &SeamItem,
    second_trait: SeamTrait,
    temper: Temper,
) -> Result<SeamPreview, SeamError> {
    if first.item_id == second.item_id {
        return Err(SeamError::SameItem);
    }
    let state = fuse_traits(
        &first.traits,
        first_trait,
        &second.traits,
        second_trait,
        temper,
    )?;
    Ok(SeamPreview {
        first_item_id: first.item_id,
        second_item_id: second.item_id,
        suggested_name: state.suggested_name(),
        traits: state.traits,
        kind: state.kind,
        tradeoffs: state.tradeoffs(),
    })
}

/// Deterministic result name derived from the two chosen traits.
///
/// The item names are kept in the preview separately so localization can
/// format the final name without storing player text in save data.
pub fn suggested_name(first: SeamTrait, second: SeamTrait) -> String {
    let (a, b) = if first.id() <= second.id() {
        (first, second)
    } else {
        (second, first)
    };
    format!("{}–{} Seam", a.name(), b.name())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: u64, name: &str, traits: &[SeamTrait]) -> SeamItem {
        SeamItem {
            item_id: id,
            name: name.to_owned(),
            traits: traits.to_vec(),
        }
    }

    #[test]
    fn stable_fusion_keeps_both_traits_and_both_tradeoffs() {
        let sword = item(1, "Iron Sword", &[SeamTrait::Keen, SeamTrait::Emberbound]);
        let axe = item(2, "Iron Axe", &[SeamTrait::Relentless]);
        let preview = preview_fusion(
            &sword,
            SeamTrait::Keen,
            &axe,
            SeamTrait::Relentless,
            Temper::Stable,
        )
        .expect("valid fusion");
        assert_eq!(preview.traits, [SeamTrait::Keen, SeamTrait::Relentless]);
        assert_eq!(preview.kind, SeamKind::Stable);
        assert_eq!(preview.tradeoffs.len(), 2);
        assert_eq!(preview.first_item_id, 1);
        assert_eq!(preview.second_item_id, 2);
    }

    #[test]
    fn preview_name_is_order_independent() {
        let a = item(1, "A", &[SeamTrait::Keen]);
        let b = item(2, "B", &[SeamTrait::Stonewrought]);
        let ab = preview_fusion(
            &a,
            SeamTrait::Keen,
            &b,
            SeamTrait::Stonewrought,
            Temper::Stable,
        )
        .unwrap();
        let ba = preview_fusion(
            &b,
            SeamTrait::Stonewrought,
            &a,
            SeamTrait::Keen,
            Temper::Stable,
        )
        .unwrap();
        assert_eq!(ab.suggested_name, ba.suggested_name);
    }

    #[test]
    fn rejects_same_item() {
        let a = item(7, "A", &[SeamTrait::Keen, SeamTrait::Relentless]);
        assert_eq!(
            preview_fusion(
                &a,
                SeamTrait::Keen,
                &a,
                SeamTrait::Relentless,
                Temper::Stable
            ),
            Err(SeamError::SameItem)
        );
    }

    #[test]
    fn rejects_trait_the_item_does_not_have() {
        let a = item(1, "A", &[SeamTrait::Keen]);
        let b = item(2, "B", &[SeamTrait::Stormcalled]);
        assert_eq!(
            preview_fusion(
                &a,
                SeamTrait::Emberbound,
                &b,
                SeamTrait::Stormcalled,
                Temper::Stable
            ),
            Err(SeamError::TraitNotOnItem {
                side: SeamSide::First,
                trait_: SeamTrait::Emberbound
            })
        );
        assert_eq!(
            preview_fusion(
                &a,
                SeamTrait::Keen,
                &b,
                SeamTrait::Emberbound,
                Temper::Stable
            ),
            Err(SeamError::TraitNotOnItem {
                side: SeamSide::Second,
                trait_: SeamTrait::Emberbound
            })
        );
    }

    #[test]
    fn rejects_duplicate_trait() {
        let a = item(1, "A", &[SeamTrait::Keen]);
        let b = item(2, "B", &[SeamTrait::Keen]);
        assert_eq!(
            preview_fusion(&a, SeamTrait::Keen, &b, SeamTrait::Keen, Temper::Stable),
            Err(SeamError::DuplicateTrait(SeamTrait::Keen))
        );
    }

    #[test]
    fn rejects_opposite_elemental_traits() {
        let a = item(1, "A", &[SeamTrait::Emberbound]);
        let b = item(2, "B", &[SeamTrait::Tidetouched]);
        assert_eq!(
            preview_fusion(
                &a,
                SeamTrait::Emberbound,
                &b,
                SeamTrait::Tidetouched,
                Temper::Stable
            ),
            Err(SeamError::ConflictingTraits(
                SeamTrait::Emberbound,
                SeamTrait::Tidetouched
            ))
        );
        assert!(SeamTrait::Emberbound.conflicts_with(SeamTrait::Tidetouched));
        assert!(SeamTrait::Tidetouched.conflicts_with(SeamTrait::Emberbound));
        assert!(!SeamTrait::Keen.conflicts_with(SeamTrait::Relentless));
    }

    #[test]
    fn overcharge_adds_cost_and_third_tradeoff() {
        let a = item(1, "A", &[SeamTrait::Keen]);
        let b = item(2, "B", &[SeamTrait::Tidetouched]);
        let preview = preview_fusion(
            &a,
            SeamTrait::Keen,
            &b,
            SeamTrait::Tidetouched,
            Temper::Overcharge,
        )
        .expect("valid overcharge");
        assert_eq!(preview.kind, SeamKind::Overcharged);
        assert_eq!(preview.tradeoffs.len(), 3);
        assert_eq!(preview.tradeoffs[2].stat, TradeoffStat::DurabilityDrain);
        assert_eq!(preview.tradeoffs[2].percent, 15);
    }

    #[test]
    fn all_traits_have_distinct_ids_and_names() {
        let mut ids: Vec<&str> = SeamTrait::ALL.iter().map(|t| t.id()).collect();
        let mut names: Vec<&str> = SeamTrait::ALL.iter().map(|t| t.name()).collect();
        ids.sort_unstable();
        ids.dedup();
        names.sort_unstable();
        names.dedup();
        assert_eq!(ids.len(), SeamTrait::ALL.len());
        assert_eq!(names.len(), SeamTrait::ALL.len());
        assert_eq!(SeamTrait::ALL.len(), TRAIT_ROWS.len());
        assert!(SeamTrait::ALL.len() >= 15 && SeamTrait::ALL.len() <= 20);
        for (index, trait_) in SeamTrait::ALL.iter().enumerate() {
            let row = trait_.row();
            assert_eq!(row.trait_, *trait_);
            assert_eq!(TRAIT_ROWS[index].trait_, *trait_);
            assert!(!row.summary.is_empty());
            assert!(row.tool.is_some() || row.armor.is_some());
        }
    }

    #[test]
    fn trait_conflicts_are_symmetric_and_have_pairs() {
        let mut conflict_pairs = 0;
        for a in SeamTrait::ALL {
            for b in SeamTrait::ALL {
                assert_eq!(a.conflicts_with(b), b.conflicts_with(a));
                if a.conflicts_with(b) {
                    assert_ne!(a, b);
                    conflict_pairs += 1;
                    assert!(matches!(
                        SeamState::new([a, b], SeamKind::Stable),
                        Err(SeamError::ConflictingTraits(_, _))
                    ));
                }
            }
        }
        // Pairs are counted both ways.
        assert!(conflict_pairs >= 8);
    }

    #[test]
    fn every_trait_is_available_on_a_starter_item() {
        let mut seen = std::collections::HashSet::new();
        for path in [
            "assets/common/items/weapons/sword/starter.ron",
            "assets/common/items/weapons/sword_1h/starter.ron",
            "assets/common/items/weapons/axe/starter_axe.ron",
            "assets/common/items/weapons/hammer/starter_hammer.ron",
            "assets/common/items/weapons/bow/starter.ron",
            "assets/common/items/weapons/sceptre/starter_sceptre.ron",
            "assets/common/items/weapons/staff/starter_staff.ron",
        ] {
            let file = std::fs::read_to_string(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("..")
                    .join(path),
            )
            .unwrap_or_else(|err| panic!("read {path}: {err}"));
            for trait_ in SeamTrait::ALL {
                if file.contains(&format!("{trait_:?}")) {
                    seen.insert(trait_);
                }
            }
        }
        assert_eq!(seen.len(), SeamTrait::ALL.len());
    }

    #[test]
    fn seam_state_matches_preview_and_roundtrips_through_ron() {
        let a = item(1, "A", &[SeamTrait::Keen]);
        let b = item(2, "B", &[SeamTrait::Tidetouched]);
        let preview = preview_fusion(
            &a,
            SeamTrait::Keen,
            &b,
            SeamTrait::Tidetouched,
            Temper::Overcharge,
        )
        .unwrap();
        let state = SeamState::from_preview(&preview);
        assert_eq!(state.traits, preview.traits);
        assert_eq!(state.kind, SeamKind::Overcharged);
        assert_eq!(state.tradeoffs(), preview.tradeoffs);
        assert_eq!(state.suggested_name(), preview.suggested_name);

        let encoded = ron::to_string(&state).unwrap();
        let decoded: SeamState = ron::from_str(&encoded).unwrap();
        assert_eq!(state, decoded);
    }

    #[test]
    fn seam_state_rejects_duplicate_and_conflicting_traits() {
        assert_eq!(
            SeamState::new([SeamTrait::Keen, SeamTrait::Keen], SeamKind::Stable),
            Err(SeamError::DuplicateTrait(SeamTrait::Keen))
        );
        assert_eq!(
            SeamState::new(
                [SeamTrait::Emberbound, SeamTrait::Tidetouched],
                SeamKind::Overcharged
            ),
            Err(SeamError::ConflictingTraits(
                SeamTrait::Emberbound,
                SeamTrait::Tidetouched
            ))
        );
        assert!(SeamState::new([SeamTrait::Keen, SeamTrait::Relentless], SeamKind::Stable).is_ok());
        assert!(SeamState::new([SeamTrait::Brutal, SeamTrait::Deft], SeamKind::Stable).is_err());
        assert!(SeamState::new([SeamTrait::Stonewrought, SeamTrait::Stormcalled], SeamKind::Stable).is_err());
    }

    #[test]
    fn fuse_traits_checks_both_sides_and_applies_temper() {
        let state = fuse_traits(
            &[SeamTrait::Keen],
            SeamTrait::Keen,
            &[SeamTrait::Relentless],
            SeamTrait::Relentless,
            Temper::Overcharge,
        )
        .unwrap();
        assert_eq!(state.kind, SeamKind::Overcharged);
        assert_eq!(state.tradeoffs().len(), 3);
        assert_eq!(
            fuse_traits(
                &[SeamTrait::Keen],
                SeamTrait::Emberbound,
                &[SeamTrait::Relentless],
                SeamTrait::Relentless,
                Temper::Stable
            ),
            Err(SeamError::TraitNotOnItem {
                side: SeamSide::First,
                trait_: SeamTrait::Emberbound
            })
        );
        assert_eq!(
            fuse_traits(
                &[SeamTrait::Keen],
                SeamTrait::Keen,
                &[SeamTrait::Relentless],
                SeamTrait::Emberbound,
                Temper::Stable
            ),
            Err(SeamError::TraitNotOnItem {
                side: SeamSide::Second,
                trait_: SeamTrait::Emberbound
            })
        );
    }

    #[test]
    fn seam_traits_and_tradeoffs_change_combat_multipliers() {
        let stable = SeamState::new([SeamTrait::Keen, SeamTrait::Stormcalled], SeamKind::Stable)
            .unwrap();
        let tool = stable.tool_modifiers();
        assert!(tool.power > 1.0);
        assert!(tool.speed > 1.0);
        assert_eq!(tool.effect_power, 1.0);
        let character = stable.character_modifiers();
        assert!((character.poise_damage - 0.9).abs() < 1e-6);
        assert!((character.max_health - 0.9).abs() < 1e-6);
        assert_eq!(character.attack_speed, 1.0);

        let overcharged =
            SeamState::new([SeamTrait::Keen, SeamTrait::Stormcalled], SeamKind::Overcharged)
                .unwrap();
        assert!(overcharged.tool_modifiers().power > tool.power);
        assert!(overcharged.tool_modifiers().speed > tool.speed);

        let stone = SeamState::new([SeamTrait::Stonewrought, SeamTrait::Tidetouched], SeamKind::Stable)
            .unwrap();
        let armor = stone.armor_modifiers();
        assert!(armor.protection > 1.0);
        assert!(armor.energy_max > 1.0);
        let character = stone.character_modifiers();
        assert!((character.attack_speed - 0.92).abs() < 1e-6);
        assert!((character.energy_reward - 0.9).abs() < 1e-6);

        let mut combined = SeamCharacterModifiers::default();
        combined.combine(stable.character_modifiers());
        combined.combine(stone.character_modifiers());
        assert!((combined.max_health - 0.9).abs() < 1e-6);
        assert!((combined.attack_speed - 0.92).abs() < 1e-6);
    }

    #[test]
    fn new_traits_modify_stats_and_durability_drain() {
        let brutal = SeamState::new([SeamTrait::Brutal, SeamTrait::Vigilant], SeamKind::Stable)
            .unwrap();
        let tool = brutal.tool_modifiers();
        assert!((tool.power - 1.16).abs() < 1e-6);
        assert!((tool.buff_strength - 1.14).abs() < 1e-6);
        let character = brutal.character_modifiers();
        assert!((character.attack_speed - 0.90).abs() < 1e-6);
        assert!((character.move_speed - 0.94).abs() < 1e-6);

        let rune = SeamState::new([SeamTrait::Runebound, SeamTrait::Seamweaver], SeamKind::Stable)
            .unwrap();
        let tool = rune.tool_modifiers();
        assert!((tool.range - 1.16).abs() < 1e-6);
        assert!((tool.energy_efficiency - 1.12).abs() < 1e-6);
        let character = rune.character_modifiers();
        assert!((character.energy_efficiency - 0.92).abs() < 1e-6);
        assert!((character.recovery_speed - 0.92).abs() < 1e-6);

        let hollow = SeamState::new([SeamTrait::Hollowbound, SeamTrait::Wildheart], SeamKind::Stable)
            .unwrap();
        assert!((hollow.durability_drain_multiplier() - 1.20).abs() < 1e-6);
        assert!((hollow.character_modifiers().move_speed - 0.92).abs() < 1e-6);
        assert!(hollow.armor_modifiers().energy_max > 1.0);

        let overcharged =
            SeamState::new([SeamTrait::Keen, SeamTrait::Duelist], SeamKind::Overcharged).unwrap();
        assert!(overcharged.durability_drain_multiplier() > 1.10);
        assert!(overcharged.tool_modifiers().range > 1.0);
    }

    #[test]
    fn seam_summary_lines_show_traits_and_tradeoffs() {
        let state =
            SeamState::new([SeamTrait::Stormcalled, SeamTrait::Keen], SeamKind::Stable).unwrap();
        let lines = state.summary_lines();
        assert_eq!(lines[0], "Keen–Stormcalled Seam (Stable)");
        assert!(lines.iter().any(|line| line.starts_with("Keen:")));
        assert!(lines.iter().any(|line| line.starts_with("Stormcalled:")));
        assert_eq!(
            lines
                .iter()
                .filter(|line| line.starts_with("Tradeoff:"))
                .count(),
            2
        );
        assert_eq!(lines.len(), 5);
        let overcharged = SeamState::new(
            [SeamTrait::Keen, SeamTrait::Stormcalled],
            SeamKind::Overcharged,
        )
        .unwrap();
        assert!(
            overcharged
                .summary_lines()
                .iter()
                .any(|line| line.contains("Durability") || line.contains("durability"))
        );
    }
}
