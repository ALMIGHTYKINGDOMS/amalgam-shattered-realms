//! Localized text for Seamcraft traits, tradeoffs, temper kinds, and errors.
//!
//! The rules layer in `common::seamcraft` keeps stable English text for logs
//! and identifiers. Player-facing UI text goes through these helpers so the
//! strings can be translated in the locale files.

use common::seamcraft::{
    SeamError, SeamKind, SeamSide, SeamState, SeamTrait, Tradeoff, TradeoffStat,
};
use i18n::Localization;

/// Localized trait name, keyed by the trait's stable id.
pub fn trait_name(i18n: &Localization, trait_: SeamTrait) -> String {
    let key = format!("hud-crafting-seamcraft-trait-{}", trait_.id());
    i18n.get_msg(&key).into_owned()
}

/// Localized one-line trait summary, keyed by the trait's stable id.
pub fn trait_summary(i18n: &Localization, trait_: SeamTrait) -> String {
    let key = format!("hud-crafting-seamcraft-trait-{}-desc", trait_.id());
    i18n.get_msg(&key).into_owned()
}

fn tradeoff_stat_key(stat: TradeoffStat) -> &'static str {
    match stat {
        TradeoffStat::PoiseDamage => "hud-crafting-seamcraft-tradeoff-poise-damage",
        TradeoffStat::ChargeMoveSpeed => "hud-crafting-seamcraft-tradeoff-charge-move-speed",
        TradeoffStat::MaxEnergy => "hud-crafting-seamcraft-tradeoff-max-energy",
        TradeoffStat::EnergyRegen => "hud-crafting-seamcraft-tradeoff-energy-regen",
        TradeoffStat::AttackSpeed => "hud-crafting-seamcraft-tradeoff-attack-speed",
        TradeoffStat::MaxHealth => "hud-crafting-seamcraft-tradeoff-max-health",
        TradeoffStat::DurabilityDrain => "hud-crafting-seamcraft-tradeoff-durability-drain",
        TradeoffStat::MoveSpeed => "hud-crafting-seamcraft-tradeoff-move-speed",
        TradeoffStat::Jump => "hud-crafting-seamcraft-tradeoff-jump",
        TradeoffStat::EnergyEfficiency => "hud-crafting-seamcraft-tradeoff-energy-efficiency",
        TradeoffStat::RecoverySpeed => "hud-crafting-seamcraft-tradeoff-recovery-speed",
    }
}

/// Localized tradeoff text for the stat and signed percentage a tradeoff
/// modifies.
pub fn tradeoff_text(i18n: &Localization, tradeoff: &Tradeoff) -> String {
    let percent = tradeoff.percent.to_string();
    i18n.get_msg_ctx(
        tradeoff_stat_key(tradeoff.stat),
        &i18n::fluent_args! { "percent" => percent },
    )
    .into_owned()
}

/// Localized temper label ("Stable" or "Overcharged").
pub fn kind_name(i18n: &Localization, kind: SeamKind) -> String {
    let key = match kind {
        SeamKind::Stable => "hud-crafting-seamcraft-stable",
        SeamKind::Overcharged => "hud-crafting-seamcraft-overcharged",
    };
    i18n.get_msg(key).into_owned()
}

/// Localized tooltip and preview lines for a finished seam.
pub fn seam_summary_lines(i18n: &Localization, seam: &SeamState) -> Vec<String> {
    let mut lines = vec![format!(
        "{} ({})",
        seam.suggested_name(),
        kind_name(i18n, seam.kind)
    )];
    for trait_ in seam.traits {
        lines.push(format!(
            "{}: {}",
            trait_name(i18n, trait_),
            trait_summary(i18n, trait_)
        ));
    }
    for tradeoff in seam.tradeoffs() {
        let effect = tradeoff_text(i18n, &tradeoff);
        lines.push(
            i18n.get_msg_ctx(
                "hud-crafting-seamcraft-tradeoff-line",
                &i18n::fluent_args! { "effect" => effect },
            )
            .into_owned(),
        );
    }
    lines
}

/// Localized lines for an unseamed item that lists its Seamcraft traits in a
/// tooltip: a header, one line per trait, and a short usage hint.
pub fn base_traits_lines(i18n: &Localization, traits: &[SeamTrait]) -> Vec<String> {
    let mut lines = vec![
        i18n.get_msg("hud-crafting-seamcraft-tooltip-traits")
            .into_owned(),
    ];
    for trait_ in traits {
        lines.push(format!(
            "{}: {}",
            trait_name(i18n, *trait_),
            trait_summary(i18n, *trait_)
        ));
    }
    lines.push(
        i18n.get_msg("hud-crafting-seamcraft-tooltip-hint")
            .into_owned(),
    );
    lines
}

/// Localized reason why a fusion preview or request was refused.
pub fn error_text(i18n: &Localization, error: &SeamError) -> String {
    match error {
        SeamError::SameItem => i18n
            .get_msg("hud-crafting-seamcraft-different-items")
            .into_owned(),
        SeamError::TraitNotOnItem { side, trait_ } => {
            let key = match side {
                SeamSide::First => "hud-crafting-seamcraft-error-trait-not-on-first",
                SeamSide::Second => "hud-crafting-seamcraft-error-trait-not-on-second",
            };
            i18n.get_msg_ctx(
                key,
                &i18n::fluent_args! { "trait" => trait_name(i18n, *trait_) },
            )
            .into_owned()
        },
        SeamError::DuplicateTrait(trait_) => i18n
            .get_msg_ctx(
                "hud-crafting-seamcraft-error-duplicate",
                &i18n::fluent_args! { "trait" => trait_name(i18n, *trait_) },
            )
            .into_owned(),
        SeamError::ConflictingTraits(first, second) => i18n
            .get_msg_ctx(
                "hud-crafting-seamcraft-error-conflicting",
                &i18n::fluent_args! {
                    "first" => trait_name(i18n, *first),
                    "second" => trait_name(i18n, *second),
                },
            )
            .into_owned(),
    }
}
