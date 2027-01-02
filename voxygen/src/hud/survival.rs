//! Survival HUD: garden bed hover panel and cooking pot screen.

use super::{TEXT_COLOR, UI_HIGHLIGHT_0, UI_MAIN, img_ids::Imgs};
use crate::ui::fonts::Fonts;
use common::survival::{CookingRecipeDef, CookingView, GardenView};
use conrod_core::{
    Colorable, Labelable, Positionable, Sizeable, Widget, WidgetCommon,
    widget::{self, Button, Rectangle, Text},
    widget_ids,
};
use i18n::Localization;

widget_ids! {
    pub struct HoverIds {
        bg,
        border,
        title,
        owner,
        stage,
        time,
        hint,
        hint2,
    }
}

#[derive(WidgetCommon)]
pub struct SurvivalHover<'a> {
    fonts: &'a Fonts,
    i18n: &'a Localization,
    bed_pos: Option<vek::Vec3<i32>>,
    bed: Option<&'a GardenView>,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> SurvivalHover<'a> {
    pub fn new(
        fonts: &'a Fonts,
        i18n: &'a Localization,
        bed_pos: Option<vek::Vec3<i32>>,
        bed: Option<&'a GardenView>,
    ) -> Self {
        Self {
            fonts,
            i18n,
            bed_pos,
            bed,
            common: widget::CommonBuilder::default(),
        }
    }
}

impl Widget for SurvivalHover<'_> {
    type Event = ();
    type State = HoverIds;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State { HoverIds::new(id_gen) }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        let widget::UpdateArgs { state, ui, .. } = args;
        if self.bed_pos.is_none() {
            return;
        }
        Rectangle::fill_with([300.0, 150.0], conrod_core::Color::Rgba(0.07, 0.06, 0.09, 0.92))
            .top_right_with_margins_on(ui.window, 120.0, 20.0)
            .set(state.bg, ui);
        Rectangle::outline([300.0, 150.0])
            .color(UI_MAIN)
            .top_right_with_margins_on(ui.window, 120.0, 20.0)
            .set(state.border, ui);

        let (title, owner, stage, time_left, hint, hint2) = if let Some(bed) = self.bed {
            let title = self.i18n.get_msg(&bed.name_key).to_string();
            let owner = self
                .i18n
                .get_msg_ctx(
                    "hud-survival-garden-owner",
                    &i18n::fluent_args! {
                        "owner" => bed.owner_name.clone(),
                    },
                )
                .to_string();
            let stage = self
                .i18n
                .get_msg_ctx(
                    "hud-survival-garden-stage",
                    &i18n::fluent_args! {
                        "stage" => bed.stage.to_string(),
                        "stages" => bed.stages.to_string(),
                    },
                )
                .to_string();
            let time = if bed.ready {
                self.i18n.get_msg("hud-survival-garden-ready").to_string()
            } else {
                self.i18n
                    .get_msg_ctx(
                        "hud-survival-garden-time-left",
                        &i18n::fluent_args! {
                            "secs" => format!("{:.0}", bed.time_left_secs.max(0.0)),
                        },
                    )
                    .to_string()
            };
            let hint = if bed.ready {
                self.i18n.get_msg("hud-survival-garden-hint-harvest").to_string()
            } else if bed.watered {
                self.i18n.get_msg("hud-survival-garden-watered").to_string()
            } else {
                self.i18n.get_msg("hud-survival-garden-hint-water").to_string()
            };
            let hint2 = if bed.watered && !bed.ready {
                self.i18n.get_msg("hud-survival-garden-watered").to_string()
            } else {
                String::new()
            };
            (title, owner, stage, time, hint, hint2)
        } else {
            (
                self.i18n.get_msg("hud-survival-garden-empty").to_string(),
                String::new(),
                String::new(),
                String::new(),
                self.i18n.get_msg("hud-survival-garden-hint-plant-seed").to_string(),
                String::new(),
            )
        };

        Text::new(&title)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(20))
            .color(UI_HIGHLIGHT_0)
            .top_left_with_margins_on(state.bg, 10.0, 12.0)
            .set(state.title, ui);
        Text::new(&owner)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(13))
            .color(TEXT_COLOR)
            .top_left_with_margins_on(state.bg, 40.0, 12.0)
            .set(state.owner, ui);
        Text::new(&stage)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(14))
            .color(TEXT_COLOR)
            .top_left_with_margins_on(state.bg, 62.0, 12.0)
            .set(state.stage, ui);
        Text::new(&time_left)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(14))
            .color(TEXT_COLOR)
            .top_left_with_margins_on(state.bg, 84.0, 12.0)
            .set(state.time, ui);
        Text::new(&hint)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(13))
            .color(UI_HIGHLIGHT_0)
            .top_left_with_margins_on(state.bg, 110.0, 12.0)
            .set(state.hint, ui);
        Text::new(&hint2)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(12))
            .color(TEXT_COLOR)
            .top_left_with_margins_on(state.bg, 128.0, 12.0)
            .set(state.hint2, ui);
    }
}

widget_ids! {
    pub struct CookingIds {
        bg,
        border,
        title,
        status,
        ready,
        progress_bg,
        progress_fill,
        recipe_btns[],
        close_btn,
    }
}

pub enum CookingEvent {
    Close,
    Cook(String),
}

#[derive(WidgetCommon)]
pub struct SurvivalCooking<'a> {
    imgs: &'a Imgs,
    fonts: &'a Fonts,
    i18n: &'a Localization,
    job: Option<&'a CookingView>,
    recipes: &'a [CookingRecipeDef],
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> SurvivalCooking<'a> {
    pub fn new(
        imgs: &'a Imgs,
        fonts: &'a Fonts,
        i18n: &'a Localization,
        job: Option<&'a CookingView>,
        recipes: &'a [CookingRecipeDef],
    ) -> Self {
        Self {
            imgs,
            fonts,
            i18n,
            job,
            recipes,
            common: widget::CommonBuilder::default(),
        }
    }
}

impl Widget for SurvivalCooking<'_> {
    type Event = Vec<CookingEvent>;
    type State = CookingIds;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State { CookingIds::new(id_gen) }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        let widget::UpdateArgs { state, ui, .. } = args;
        let mut events = Vec::new();

        Rectangle::fill_with([560.0, 480.0], conrod_core::Color::Rgba(0.07, 0.06, 0.09, 0.96))
            .middle_of(ui.window)
            .set(state.bg, ui);
        Rectangle::outline([560.0, 480.0])
            .color(UI_MAIN)
            .middle_of(ui.window)
            .set(state.border, ui);

        Text::new(&self.i18n.get_msg("hud-survival-cooking-title"))
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(24))
            .color(UI_HIGHLIGHT_0)
            .top_left_with_margins_on(state.bg, 16.0, 16.0)
            .set(state.title, ui);

        if let Some(job) = self.job {
            let dish = self.i18n.get_msg(&job.output_name_key).to_string();
            let status = self
                .i18n
                .get_msg_ctx(
                    "hud-survival-cooking-cooking",
                    &i18n::fluent_args! {
                        "dish" => dish,
                    },
                )
                .to_string();
            Text::new(&status)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(16))
                .color(TEXT_COLOR)
                .top_left_with_margins_on(state.bg, 64.0, 18.0)
                .set(state.status, ui);
            Rectangle::fill_with([520.0, 20.0], conrod_core::Color::Rgba(0.15, 0.15, 0.18, 1.0))
                .top_left_with_margins_on(state.bg, 96.0, 20.0)
                .set(state.progress_bg, ui);
            let width = (520.0 * job.progress as f64).clamp(1.0, 520.0);
            Rectangle::fill_with([width, 20.0], UI_HIGHLIGHT_0)
                .top_left_with_margins_on(state.bg, 96.0, 20.0)
                .set(state.progress_fill, ui);
            let ready = self
                .i18n
                .get_msg_ctx(
                    "hud-survival-cooking-ready",
                    &i18n::fluent_args! {
                        "secs" => format!("{:.0}", job.remaining_secs.max(0.0)),
                    },
                )
                .to_string();
            Text::new(&ready)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(15))
                .color(TEXT_COLOR)
                .top_left_with_margins_on(state.bg, 126.0, 18.0)
                .set(state.ready, ui);
        } else if self.recipes.is_empty() {
            Text::new(&self.i18n.get_msg("hud-survival-cooking-nothing"))
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(16))
                .color(TEXT_COLOR)
                .top_left_with_margins_on(state.bg, 70.0, 18.0)
                .set(state.status, ui);
        } else {
            let shown = self.recipes.len().min(10);
            if state.recipe_btns.len() < shown {
                state.update(|s| s.recipe_btns.resize(shown, &mut ui.widget_id_generator()));
            }
            for (i, recipe) in self.recipes.iter().take(10).enumerate() {
                let name = self.i18n.get_msg(&recipe.output_name_key).to_string();
                if Button::image(self.imgs.pixel)
                    .w_h(520.0, 30.0)
                    .top_left_with_margins_on(state.bg, 62.0 + i as f64 * 36.0, 20.0)
                    .label(&name)
                    .image_color(UI_MAIN)
                    .label_color(TEXT_COLOR)
                    .label_font_size(self.fonts.cyri.scale(14))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .set(state.recipe_btns[i], ui)
                    .was_clicked()
                {
                    events.push(CookingEvent::Cook(recipe.key.clone()));
                }
            }
        }

        if Button::image(self.imgs.pixel)
            .w_h(120.0, 30.0)
            .bottom_right_with_margins_on(state.bg, 16.0, 20.0)
            .label(&self.i18n.get_msg("hud-survival-close"))
            .image_color(UI_MAIN)
            .label_color(TEXT_COLOR)
            .label_font_size(self.fonts.cyri.scale(14))
            .label_font_id(self.fonts.cyri.conrod_id)
            .set(state.close_btn, ui)
            .was_clicked()
        {
            events.push(CookingEvent::Close);
        }
        events
    }
}
