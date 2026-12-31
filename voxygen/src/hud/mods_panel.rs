use super::{TEXT_COLOR, UI_HIGHLIGHT_0, UI_MAIN, img_ids::Imgs};
use crate::ui::fonts::Fonts;
use common::mods::{ModAction, ModLoadResult, ModStatus};
use conrod_core::{
    Color, Colorable, Labelable, Positionable, Sizeable, Widget, WidgetCommon,
    widget::{self, Button, Rectangle, Text},
    widget_ids,
};
use i18n::Localization;

widget_ids! {
    struct Ids {
        bg,
        border,
        title,
        note,
        more,
        empty,
        row_bgs[],
        names[],
        authors[],
        statuses[],
        toggle_btns[],
        up_btns[],
        down_btns[],
        reload_btn,
        close_btn,
    }
}

#[derive(WidgetCommon)]
pub struct ModsPanel<'a> {
    imgs: &'a Imgs,
    fonts: &'a Fonts,
    i18n: &'a Localization,
    result: Option<&'a ModLoadResult>,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> ModsPanel<'a> {
    pub fn new(
        imgs: &'a Imgs,
        fonts: &'a Fonts,
        i18n: &'a Localization,
        result: Option<&'a ModLoadResult>,
    ) -> Self {
        Self {
            imgs,
            fonts,
            i18n,
            result,
            common: widget::CommonBuilder::default(),
        }
    }
}

pub struct State {
    ids: Ids,
}

pub enum Event {
    Action(ModAction),
    Close,
}

impl Widget for ModsPanel<'_> {
    type Event = Vec<Event>;
    type State = State;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State {
        State {
            ids: Ids::new(id_gen),
        }
    }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        let widget::UpdateArgs { state, ui, .. } = args;
        let mut events = Vec::new();

        Rectangle::fill_with([780.0, 580.0], Color::Rgba(0.07, 0.06, 0.09, 0.96))
            .middle_of(ui.window)
            .set(state.ids.bg, ui);
        Rectangle::outline([780.0, 580.0])
            .color(UI_MAIN)
            .middle_of(ui.window)
            .set(state.ids.border, ui);

        Text::new(self.i18n.get_msg("hud-mods-title").as_ref())
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(24))
            .color(UI_HIGHLIGHT_0)
            .top_left_with_margins_on(state.ids.bg, 14.0, 16.0)
            .set(state.ids.title, ui);
        Text::new(self.i18n.get_msg("hud-mods-order_note").as_ref())
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(13))
            .color(TEXT_COLOR)
            .top_left_with_margins_on(state.ids.bg, 48.0, 16.0)
            .set(state.ids.note, ui);

        let mods = self.result.map(|r| r.mods.as_slice()).unwrap_or(&[]);
        if mods.is_empty() {
            Text::new(self.i18n.get_msg("hud-mods-empty").as_ref())
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(15))
                .color(TEXT_COLOR)
                .top_left_with_margins_on(state.ids.bg, 100.0, 20.0)
                .w(740.0)
                .set(state.ids.empty, ui);
        }

        for (i, entry) in mods.iter().take(7).enumerate() {
            let y = 78.0 + i as f64 * 64.0;
            Rectangle::outline([748.0, 56.0])
                .color(UI_MAIN)
                .top_left_with_margins_on(state.ids.bg, y, 16.0)
                .set(state.ids.row_bgs[i], ui);

            let name = self
                .i18n
                .get_msg_ctx(
                    "hud-mods-row",
                    &i18n::fluent_args! {
                        "order" => (i + 1).to_string(),
                        "name" => entry.name.clone(),
                        "version" => entry.version.clone(),
                    },
                )
                .to_string();
            Text::new(&name)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(15))
                .color(UI_HIGHLIGHT_0)
                .top_left_with_margins_on(state.ids.row_bgs[i], 4.0, 8.0)
                .set(state.ids.names[i], ui);

            let author = self
                .i18n
                .get_msg_ctx(
                    "hud-mods-by",
                    &i18n::fluent_args! {
                        "author" => entry.author.clone(),
                    },
                )
                .to_string();
            Text::new(&author)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(12))
                .color(TEXT_COLOR)
                .top_left_with_margins_on(state.ids.row_bgs[i], 24.0, 8.0)
                .set(state.ids.authors[i], ui);

            let status = match &entry.status {
                ModStatus::Loaded(counts) => self
                    .i18n
                    .get_msg_ctx(
                        "hud-mods-loaded",
                        &i18n::fluent_args! {
                            "blocks" => counts.blocks.to_string(),
                            "items" => counts.items.to_string(),
                            "recipes" => counts.recipes.to_string(),
                            "mobs" => counts.mobs.to_string(),
                            "loot" => counts.loot_tables.to_string(),
                            "text" => counts.text.to_string(),
                        },
                    )
                    .to_string(),
                ModStatus::Disabled => self.i18n.get_msg("hud-mods-off_status").to_string(),
                ModStatus::Broken(reason) => self
                    .i18n
                    .get_msg_ctx(
                        "hud-mods-broken",
                        &i18n::fluent_args! {
                            "reason" => reason.clone(),
                        },
                    )
                    .to_string(),
            };
            Text::new(&status)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(11))
                .color(TEXT_COLOR)
                .top_left_with_margins_on(state.ids.row_bgs[i], 40.0, 8.0)
                .set(state.ids.statuses[i], ui);

            let enabled = !matches!(entry.status, ModStatus::Disabled);
            let toggle_label = if enabled {
                self.i18n.get_msg("hud-mods-on").to_string()
            } else {
                self.i18n.get_msg("hud-mods-off").to_string()
            };
            if Button::image(self.imgs.pixel)
                .w_h(58.0, 26.0)
                .top_left_with_margins_on(state.ids.row_bgs[i], 15.0, 570.0)
                .label(&toggle_label)
                .image_color(UI_HIGHLIGHT_0)
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(12))
                .label_font_id(self.fonts.cyri.conrod_id)
                .set(state.ids.toggle_btns[i], ui)
                .was_clicked()
            {
                events.push(Event::Action(ModAction::Toggle(entry.folder.clone())));
            }
            if Button::image(self.imgs.pixel)
                .w_h(48.0, 26.0)
                .top_left_with_margins_on(state.ids.row_bgs[i], 15.0, 634.0)
                .label(self.i18n.get_msg("hud-mods-up").as_ref())
                .image_color(UI_MAIN)
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(12))
                .label_font_id(self.fonts.cyri.conrod_id)
                .set(state.ids.up_btns[i], ui)
                .was_clicked()
            {
                events.push(Event::Action(ModAction::MoveUp(entry.folder.clone())));
            }
            if Button::image(self.imgs.pixel)
                .w_h(48.0, 26.0)
                .top_left_with_margins_on(state.ids.row_bgs[i], 15.0, 686.0)
                .label(self.i18n.get_msg("hud-mods-down").as_ref())
                .image_color(UI_MAIN)
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(12))
                .label_font_id(self.fonts.cyri.conrod_id)
                .set(state.ids.down_btns[i], ui)
                .was_clicked()
            {
                events.push(Event::Action(ModAction::MoveDown(entry.folder.clone())));
            }
        }
        if mods.len() > 7 {
            let more = self
                .i18n
                .get_msg_ctx(
                    "hud-mods-more",
                    &i18n::fluent_args! {
                        "count" => (mods.len() - 7).to_string(),
                    },
                )
                .to_string();
            Text::new(&more)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(12))
                .color(TEXT_COLOR)
                .top_left_with_margins_on(state.ids.bg, 532.0, 20.0)
                .set(state.ids.more, ui);
        }

        if Button::image(self.imgs.pixel)
            .w_h(120.0, 30.0)
            .bottom_left_with_margins_on(state.ids.bg, 14.0, 16.0)
            .label(self.i18n.get_msg("hud-mods-reload").as_ref())
            .image_color(UI_HIGHLIGHT_0)
            .label_color(TEXT_COLOR)
            .label_font_size(self.fonts.cyri.scale(13))
            .label_font_id(self.fonts.cyri.conrod_id)
            .set(state.ids.reload_btn, ui)
            .was_clicked()
        {
            events.push(Event::Action(ModAction::Reload));
        }
        if Button::image(self.imgs.pixel)
            .w_h(90.0, 30.0)
            .bottom_right_with_margins_on(state.ids.bg, 14.0, 16.0)
            .label(self.i18n.get_msg("hud-mods-close").as_ref())
            .image_color(UI_HIGHLIGHT_0)
            .label_color(TEXT_COLOR)
            .label_font_size(self.fonts.cyri.scale(13))
            .label_font_id(self.fonts.cyri.conrod_id)
            .set(state.ids.close_btn, ui)
            .was_clicked()
        {
            events.push(Event::Close);
        }

        events
    }
}
