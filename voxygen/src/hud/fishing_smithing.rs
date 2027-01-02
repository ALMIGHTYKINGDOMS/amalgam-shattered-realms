//! HUD lines for the fishing line and the blade heat and quench step.

use super::{TEXT_COLOR, UI_HIGHLIGHT_0, UI_MAIN};
use crate::ui::fonts::Fonts;
use common::{
    fishing::{FishingPhase, FishingResultView, FishingView, WaterKind},
    smithing::{BladeQuality, SmithingPhase, SmithingView},
};
use conrod_core::{
    Colorable, Positionable, Sizeable, Widget, WidgetCommon,
    widget::{self, Rectangle, Text},
    widget_ids,
};
use i18n::Localization;

widget_ids! {
    pub struct Ids {
        bg,
        border,
        title,
        line1,
        line2,
        line3,
        line4,
    }
}

#[derive(WidgetCommon)]
pub struct FishingSmithingHud<'a> {
    fonts: &'a Fonts,
    i18n: &'a Localization,
    fishing: &'a FishingView,
    smithing: &'a SmithingView,
    pulse: f32,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> FishingSmithingHud<'a> {
    pub fn new(
        fonts: &'a Fonts,
        i18n: &'a Localization,
        fishing: &'a FishingView,
        smithing: &'a SmithingView,
        pulse: f32,
    ) -> Self {
        Self {
            fonts,
            i18n,
            fishing,
            smithing,
            pulse,
            common: widget::CommonBuilder::default(),
        }
    }
}

fn quality_label(i18n: &Localization, quality: BladeQuality) -> String {
    let key = match quality {
        BladeQuality::Poor => "hud-smith-poor",
        BladeQuality::Good => "hud-smith-good",
        BladeQuality::Master => "hud-smith-master",
    };
    i18n.get_msg(key).to_string()
}

fn fish_name(i18n: &Localization, item_id: &str) -> String {
    if let Some((fish, cooked)) = common::fishing::fish_by_item_id(item_id) {
        let key = if cooked {
            format!("fish-{}_cooked", fish.id)
        } else {
            format!("fish-{}", fish.id)
        };
        i18n.get_msg(&key).to_string()
    } else {
        i18n.get_msg("hud-fishing-caught-bycatch").to_string()
    }
}

impl Widget for FishingSmithingHud<'_> {
    type Event = ();
    type State = Ids;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State { Ids::new(id_gen) }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        let widget::UpdateArgs { state, ui, .. } = args;
        let fishing = self.fishing;
        let smithing = self.smithing;
        let has_fishing = fishing.active || fishing.result.is_some();
        let has_smithing = smithing.phase != SmithingPhase::Idle || smithing.quality.is_some();
        if !has_fishing && !has_smithing {
            return;
        }
        let mut lines: Vec<(String, conrod_core::Color)> = Vec::new();
        let mut title = String::new();

        if has_fishing {
            if let Some(water) = fishing.water {
                let water_name = match water {
                    WaterKind::River => self.i18n.get_msg("hud-fishing-water-river"),
                    WaterKind::Lake => self.i18n.get_msg("hud-fishing-water-lake"),
                    WaterKind::Sea => self.i18n.get_msg("hud-fishing-water-sea"),
                    WaterKind::CavePool => self.i18n.get_msg("hud-fishing-water-cave"),
                };
                title = format!(
                    "{}: {}",
                    self.i18n.get_msg("hud-fishing-title"),
                    water_name
                );
            }
            if fishing.active {
                match fishing.phase {
                    FishingPhase::Waiting => {
                        lines.push((
                            self.i18n
                                .get_msg_ctx(
                                    "hud-fishing-waiting",
                                    &i18n::fluent_args! {
                                        "secs" => format!("{:.1}", fishing.seconds_left.max(0.0)),
                                    },
                                )
                                .to_string(),
                            TEXT_COLOR,
                        ));
                    },
                    FishingPhase::Biting => {
                        let pulse = 0.7 + 0.3 * (self.pulse * 12.0).sin().abs();
                        lines.push((
                            self.i18n
                                .get_msg_ctx(
                                    "hud-fishing-biting",
                                    &i18n::fluent_args! {
                                        "secs" => format!("{:.1}", fishing.seconds_left.max(0.0)),
                                    },
                                )
                                .to_string(),
                            conrod_core::Color::Rgba(1.0, 0.85, 0.2, pulse),
                        ));
                    },
                    FishingPhase::Done => {},
                }
                let rarities = ["Common", "Uncommon", "Rare", "Epic"];
                let total: u32 = fishing.rarity_weights.iter().sum();
                let rarity_line = if total > 0 {
                    let parts: Vec<String> = fishing
                        .rarity_weights
                        .iter()
                        .zip(rarities.iter())
                        .filter(|(weight, _)| **weight > 0)
                        .map(|(weight, name)| {
                            format!("{} {}%", name, (*weight * 100) / total)
                        })
                        .collect();
                    format!(
                        "{}: {}",
                        self.i18n.get_msg("hud-fishing-rarity"),
                        parts.join(" | ")
                    )
                } else {
                    String::new()
                };
                lines.push((rarity_line, TEXT_COLOR));
                lines.push((
                    self.i18n.get_msg("hud-fishing-float").to_string(),
                    UI_HIGHLIGHT_0,
                ));
            } else if let Some(result) = &fishing.result {
                let text = match result {
                    FishingResultView::Caught {
                        item_id, rarity, ..
                    } => {
                        let name = fish_name(self.i18n, item_id);
                        match rarity {
                            Some(rarity) => format!(
                                "{}: {} ({})",
                                self.i18n.get_msg("hud-fishing-caught"),
                                name,
                                rarity.name()
                            ),
                            None => format!(
                                "{}: {}",
                                self.i18n.get_msg("hud-fishing-caught"),
                                name
                            ),
                        }
                    },
                    FishingResultView::Spooked => {
                        self.i18n.get_msg("hud-fishing-too-early").to_string()
                    },
                    FishingResultView::Missed => {
                        self.i18n.get_msg("hud-fishing-missed").to_string()
                    },
                };
                lines.push((text, UI_HIGHLIGHT_0));
            }
            if fishing.cooldown_secs > 0.0 && !fishing.active {
                lines.push((
                    self.i18n
                        .get_msg_ctx(
                            "hud-fishing-cooldown",
                            &i18n::fluent_args! {
                                "secs" => format!("{:.1}", fishing.cooldown_secs),
                            },
                        )
                        .to_string(),
                    TEXT_COLOR,
                ));
            }
        }

        if has_smithing {
            if title.is_empty() {
                title = self.i18n.get_msg("hud-smith-title").to_string();
            }
            match smithing.phase {
                SmithingPhase::Heating => {
                    let percent = (smithing.heat * 100.0).round() as u32;
                    lines.push((
                        self.i18n
                            .get_msg_ctx(
                                "hud-smith-heating",
                                &i18n::fluent_args! {
                                    "heat" => percent.to_string(),
                                },
                            )
                            .to_string(),
                        UI_HIGHLIGHT_0,
                    ));
                },
                SmithingPhase::Hot => {
                    lines.push((
                        self.i18n
                            .get_msg_ctx(
                                "hud-smith-hot",
                                &i18n::fluent_args! {
                                    "secs" => format!("{:.1}", smithing.seconds_left.max(0.0)),
                                },
                            )
                            .to_string(),
                        conrod_core::Color::Rgba(1.0, 0.5, 0.2, 1.0),
                    ));
                },
                SmithingPhase::Idle => {},
            }
            if let Some(quality) = smithing.quality {
                let label = quality_label(self.i18n, quality);
                let bonus = ((quality.power_multiplier() - 1.0) * 100.0).round() as i32;
                let bonus_text = if bonus > 0 {
                    format!("+{}%", bonus)
                } else {
                    format!("{}%", bonus)
                };
                lines.push((
                    self.i18n
                        .get_msg_ctx(
                            "hud-smith-result",
                            &i18n::fluent_args! {
                                "quality" => label,
                                "bonus" => bonus_text,
                            },
                        )
                        .to_string(),
                    UI_HIGHLIGHT_0,
                ));
            }
        }

        lines.retain(|(text, _)| !text.is_empty());
        let line_count = lines.len().max(1);
        let height = 48.0 + line_count as f64 * 20.0;
        Rectangle::fill_with(
            [420.0, height],
            conrod_core::Color::Rgba(0.07, 0.06, 0.09, 0.92),
        )
        .top_left_with_margins_on(ui.window, 110.0, 20.0)
        .set(state.bg, ui);
        Rectangle::outline([420.0, height])
            .color(UI_MAIN)
            .top_left_with_margins_on(ui.window, 110.0, 20.0)
            .set(state.border, ui);
        Text::new(&title)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(18))
            .color(UI_HIGHLIGHT_0)
            .top_left_with_margins_on(state.bg, 8.0, 10.0)
            .set(state.title, ui);
        for (index, (line, color)) in lines.into_iter().take(4).enumerate() {
            let widget_id = match index {
                0 => state.line1,
                1 => state.line2,
                2 => state.line3,
                _ => state.line4,
            };
            Text::new(&line)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(13))
                .color(color)
                .top_left_with_margins_on(state.bg, 34.0 + index as f64 * 20.0, 10.0)
                .set(widget_id, ui);
        }
    }
}
