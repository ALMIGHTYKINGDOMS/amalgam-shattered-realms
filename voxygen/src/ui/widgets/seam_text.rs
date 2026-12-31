//! Localized text for Seamcraft traits, tradeoffs, temper kinds, and errors.
//!
//! The rules layer in `common::seamcraft` keeps stable English text for logs
//! and identifiers. Player-facing UI text goes through these helpers so the
//! strings can be translated in the locale files.

use common::seamcraft::{
    SeamError, SeamKind, SeamSide, SeamState, SeamTrait, Tradeoff, TradeoffStat,
};
use i18n::Localization;

/// Localized trait name.
pub fn trait_name(i18n: &Localization, trait_: SeamTrait) -> String {
    let key = match trait_ {
        SeamTrait::Keen => "hud-crafting-seamcraft-trait-keen",
        SeamTrait::Relentless => "hud-crafting-seamcraft-trait-relentless",
        SeamTrait::Emberbound => "hud-crafting-seamcraft-trait-emberbound",
        SeamTrait::Tidetouched => "hud-crafting-seamcraft-trait-tidetouched",
        SeamTrait::Stonewrought => "hud-crafting-seamcraft-trait-stonewrought",
        SeamTrait::Stormcalled => "hud-crafting-seamcraft-trait-stormcalled",
    };
    i18n.get_msg(key).into_owned()
}

/// Localized one-line trait summary.
pub fn trait_summary(i18n: &Localization, trait_: SeamTrait) -> String {
    let key = match trait_ {
        SeamTrait::Keen => "hud-crafting-seamcraft-trait-keen-desc",
        SeamTrait::Relentless => "hud-crafting-seamcraft-trait-relentless-desc",
        SeamTrait::Emberbound => "hud-crafting-seamcraft-trait-emberbound-desc",
        SeamTrait::Tidetouched => "hud-crafting-seamcraft-trait-tidetouched-desc",
        SeamTrait::Stonewrought => "hud-crafting-seamcraft-trait-stonewrought-desc",
        SeamTrait::Stormcalled => "hud-crafting-seamcraft-trait-stormcalled-desc",
    };
    i18n.get_msg(key).into_owned()
}

/// Localized tradeoff text for the stat a tradeoff modifies.
pub fn tradeoff_text(i18n: &Localization, tradeoff: &Tradeoff) -> String {
    let key = match tradeoff.stat {
        TradeoffStat::PoiseDamage => "hud-crafting-seamcraft-tradeoff-keen",
        TradeoffStat::ChargeMoveSpeed => "hud-crafting-seamcraft-tradeoff-relentless",
        TradeoffStat::MaxEnergy => "hud-crafting-seamcraft-tradeoff-emberbound",
        TradeoffStat::EnergyRegen => "hud-crafting-seamcraft-tradeoff-tidetouched",
        TradeoffStat::AttackSpeed => "hud-crafting-seamcraft-tradeoff-stonewrought",
        TradeoffStat::MaxHealth => "hud-crafting-seamcraft-tradeoff-stormcalled",
        TradeoffStat::DurabilityDrain => "hud-crafting-seamcraft-tradeoff-overcharge",
    };
    i18n.get_msg(key).into_owned()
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
