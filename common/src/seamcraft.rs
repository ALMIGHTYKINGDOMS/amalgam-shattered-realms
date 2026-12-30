//! Seamcraft trait-fusion rules (v0).
//!
//! This is the deterministic rules core for the first Seamcraft slice: two
//! items each contribute one chosen trait, the result keeps both traits, gets
//! a visible seam, and accepts a tradeoff. Tempering can stabilize the seam or
//! overcharge it for a stronger result with one extra drawback.
//!
//! The module is pure data plus preview logic. Inventory fusion uses it from
//! `comp::inventory::seam`, the server validates `CraftEvent::SeamFuse` at an
//! Anvil, and item tooltips show the saved seam. A dedicated Seamforge station,
//! a choose-trait preview UI, and combat stat effects are not built yet.

use serde::{Deserialize, Serialize};
use std::fmt;

/// One inheritable Seamcraft trait.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SeamTrait {
    /// Rewards precise timing.
    Keen,
    /// Rewards staying on a target.
    Relentless,
    /// Fire-aligned, conflicts with `Tidetouched`.
    Emberbound,
    /// Water-aligned, conflicts with `Emberbound`.
    Tidetouched,
    /// Defensive, slow but sturdy.
    Stonewrought,
    /// Mobile and burst-oriented.
    Stormcalled,
}

/// A family of traits that cannot be fused together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TraitFamily {
    Martial,
    Elemental,
    Primal,
}

impl SeamTrait {
    /// Every trait available in the v0 slice.
    pub const ALL: [SeamTrait; 6] = [
        SeamTrait::Keen,
        SeamTrait::Relentless,
        SeamTrait::Emberbound,
        SeamTrait::Tidetouched,
        SeamTrait::Stonewrought,
        SeamTrait::Stormcalled,
    ];

    /// Stable identifier used by future data files and save records.
    pub const fn id(self) -> &'static str {
        match self {
            SeamTrait::Keen => "keen",
            SeamTrait::Relentless => "relentless",
            SeamTrait::Emberbound => "emberbound",
            SeamTrait::Tidetouched => "tidetouched",
            SeamTrait::Stonewrought => "stonewrought",
            SeamTrait::Stormcalled => "stormcalled",
        }
    }

    /// Player-facing name.
    pub const fn name(self) -> &'static str {
        match self {
            SeamTrait::Keen => "Keen",
            SeamTrait::Relentless => "Relentless",
            SeamTrait::Emberbound => "Emberbound",
            SeamTrait::Tidetouched => "Tidetouched",
            SeamTrait::Stonewrought => "Stonewrought",
            SeamTrait::Stormcalled => "Stormcalled",
        }
    }

    /// One-line explanation of what the trait lets the player do.
    pub const fn summary(self) -> &'static str {
        match self {
            SeamTrait::Keen => "Critical hits briefly sharpen the next swing.",
            SeamTrait::Relentless => "Consecutive hits build pressure on the same target.",
            SeamTrait::Emberbound => "Heavy attacks leave a short burning seam on the ground.",
            SeamTrait::Tidetouched => "Aligning attacks restore a little energy.",
            SeamTrait::Stonewrought => "Blocking or bracing reduces the next hit taken.",
            SeamTrait::Stormcalled => "Rolling through an attack speeds up the next ability.",
        }
    }

    /// Trait family used for conflict checks.
    pub const fn family(self) -> TraitFamily {
        match self {
            SeamTrait::Keen | SeamTrait::Relentless => TraitFamily::Martial,
            SeamTrait::Emberbound | SeamTrait::Tidetouched => TraitFamily::Elemental,
            SeamTrait::Stonewrought | SeamTrait::Stormcalled => TraitFamily::Primal,
        }
    }

    /// The base tradeoff that every seam carrying this trait accepts.
    pub const fn tradeoff(self) -> Tradeoff {
        match self {
            SeamTrait::Keen => Tradeoff {
                effect: "−10% poise damage",
                stat: TradeoffStat::PoiseDamage,
                percent: -10,
            },
            SeamTrait::Relentless => Tradeoff {
                effect: "−8% movement speed while charging",
                stat: TradeoffStat::ChargeMoveSpeed,
                percent: -8,
            },
            SeamTrait::Emberbound => Tradeoff {
                effect: "−10% maximum energy",
                stat: TradeoffStat::MaxEnergy,
                percent: -10,
            },
            SeamTrait::Tidetouched => Tradeoff {
                effect: "−10% energy regeneration while dry",
                stat: TradeoffStat::EnergyRegen,
                percent: -10,
            },
            SeamTrait::Stonewrought => Tradeoff {
                effect: "−8% attack speed",
                stat: TradeoffStat::AttackSpeed,
                percent: -8,
            },
            SeamTrait::Stormcalled => Tradeoff {
                effect: "−10% maximum health",
                stat: TradeoffStat::MaxHealth,
                percent: -10,
            },
        }
    }

    /// True when the two traits are opposites from the same family and cannot
    /// share a seam.
    pub const fn conflicts_with(self, other: SeamTrait) -> bool {
        matches!(
            (self, other),
            (SeamTrait::Emberbound, SeamTrait::Tidetouched)
                | (SeamTrait::Tidetouched, SeamTrait::Emberbound)
        )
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
    DurabilityDrain,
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
    effect: "Drains 15% more durability per kill",
    stat: TradeoffStat::DurabilityDrain,
    percent: -15,
};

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
