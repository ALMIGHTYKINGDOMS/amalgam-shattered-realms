use super::{TEXT_COLOR, UI_HIGHLIGHT_0, img_ids::Imgs};
use crate::ui::fonts::Fonts;
use common::race::all_race_defs;
use conrod_core::{
    Color, Colorable, Labelable, Positionable, Sizeable, Widget, WidgetCommon,
    widget::{self, Button, Rectangle, Text},
    widget_ids,
};
use i18n::Localization;

widget_ids! {
    struct Ids {
        bg,
        title,
        hint,
        row_bgs[],
        row_texts[],
        row_subs[],
        color_prev_btns[],
        color_next_btns[],
        color_labels[],
        choose_btns[],
    }
}

#[derive(WidgetCommon)]
pub struct RaceChoice<'a> {
    imgs: &'a Imgs,
    fonts: &'a Fonts,
    localized_strings: &'a Localization,
    selected: usize,
    color_index: usize,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> RaceChoice<'a> {
    pub fn new(
        imgs: &'a Imgs,
        fonts: &'a Fonts,
        localized_strings: &'a Localization,
        selected: usize,
        color_index: usize,
    ) -> Self {
        Self {
            imgs,
            fonts,
            localized_strings,
            selected,
            color_index,
            common: widget::CommonBuilder::default(),
        }
    }
}

pub struct State {
    ids: Ids,
}

pub enum Event {
    Select(usize),
    CycleColor(isize),
    Choose { race_id: String, color: u8 },
}

fn race_text(localized_strings: &Localization, key: &str, fallback: &str) -> String {
    localized_strings
        .try_msg(key)
        .map(|s| s.into_owned())
        .unwrap_or_else(|| fallback.to_owned())
}

impl Widget for RaceChoice<'_> {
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
        let defs = all_race_defs();
        if defs.is_empty() {
            return events;
        }
        let selected = self.selected.min(defs.len() - 1);

        Rectangle::fill_with([930.0, 590.0], Color::Rgba(0.07, 0.06, 0.09, 0.96))
            .middle_of(ui.window)
            .set(state.ids.bg, ui);

        Text::new("Choose your race")
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(26))
            .color(TEXT_COLOR)
            .top_left_with_margins_on(state.ids.bg, 16.0, 15.0)
            .set(state.ids.title, ui);

        for (i, def) in defs.iter().enumerate() {
            let y = 56.0 + i as f64 * 82.0;
            let is_selected = i == selected;
            let color_count = def.appearance.color_choices.len().max(1);
            let color = if is_selected {
                self.color_index % color_count
            } else {
                0
            };
            Rectangle::fill_with(
                [900.0, 76.0],
                if is_selected {
                    Color::Rgba(0.24, 0.21, 0.34, 1.0)
                } else {
                    Color::Rgba(0.12, 0.11, 0.16, 1.0)
                },
            )
            .top_left_with_margins_on(state.ids.bg, 15.0, y)
            .set(state.ids.row_bgs[i], ui);

            let name = race_text(
                self.localized_strings,
                &format!("char_selection-race-{}-name", def.id),
                &def.name,
            );
            let desc = race_text(
                self.localized_strings,
                &format!("char_selection-race-{}-desc", def.id),
                &def.description,
            );
            let line = format!("{name}  -  {desc}");
            Text::new(&line)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(16))
                .color(TEXT_COLOR)
                .top_left_with_margins_on(state.ids.bg, 28.0, y + 6.0)
                .w(600.0)
                .set(state.ids.row_texts[i], ui);

            let favoured = def
                .favoured_paths
                .iter()
                .map(|p| {
                    common::class_path::path_def(p)
                        .map(|d| d.name.clone())
                        .unwrap_or_else(|| p.clone())
                })
                .collect::<Vec<_>>()
                .join(", ");
            let passive_stat = def.passive.stat.label();
            let sub = format!(
                "HP {:+.0}%  Energy {:+.0}%  Damage {:+.0}%  Speed {:+.0}%  Defence {:+.0}%  |  \
                 Passive: {} ({:+.0}% {})  |  Favours: {}",
                def.modifiers.health * 100.0,
                def.modifiers.energy * 100.0,
                def.modifiers.damage * 100.0,
                def.modifiers.speed * 100.0,
                def.modifiers.defence * 100.0,
                def.passive.name,
                def.passive.amount * 100.0,
                passive_stat,
                favoured
            );
            Text::new(&sub)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(11))
                .color(Color::Rgba(0.8, 0.8, 0.85, 1.0))
                .top_left_with_margins_on(state.ids.bg, 28.0, y + 36.0)
                .w(600.0)
                .set(state.ids.row_subs[i], ui);

            if Button::image(self.imgs.pixel)
                .w_h(24.0, 24.0)
                .top_left_with_margins_on(state.ids.bg, 650.0, y + 40.0)
                .label("<")
                .image_color(UI_HIGHLIGHT_0)
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(15))
                .label_font_id(self.fonts.cyri.conrod_id)
                .set(state.ids.color_prev_btns[i], ui)
                .was_clicked()
            {
                events.push(Event::Select(i));
                events.push(Event::CycleColor(-1));
            }
            if Button::image(self.imgs.pixel)
                .w_h(24.0, 24.0)
                .top_left_with_margins_on(state.ids.bg, 790.0, y + 40.0)
                .label(">")
                .image_color(UI_HIGHLIGHT_0)
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(15))
                .label_font_id(self.fonts.cyri.conrod_id)
                .set(state.ids.color_next_btns[i], ui)
                .was_clicked()
            {
                events.push(Event::Select(i));
                events.push(Event::CycleColor(1));
            }
            let color_name = def
                .appearance
                .color_choices
                .get(color)
                .map(|c| c.name.as_str())
                .unwrap_or("Default");
            let color_line = format!("Colour: {color_name}");
            Text::new(&color_line)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(12))
                .color(TEXT_COLOR)
                .top_left_with_margins_on(state.ids.bg, 676.0, y + 44.0)
                .w(112.0)
                .set(state.ids.color_labels[i], ui);

            if Button::image(self.imgs.pixel)
                .w_h(88.0, 28.0)
                .top_left_with_margins_on(state.ids.bg, 820.0, y + 24.0)
                .label("Choose")
                .image_color(UI_HIGHLIGHT_0)
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(14))
                .label_font_id(self.fonts.cyri.conrod_id)
                .set(state.ids.choose_btns[i], ui)
                .was_clicked()
            {
                events.push(Event::Choose {
                    race_id: def.id.clone(),
                    color: color as u8,
                });
            }
        }

        Text::new(
            "Up/Down select  -  Left/Right or < > change colour  -  Space choose  -  or click \
             Choose. The pick is saved to your character.",
        )
        .font_id(self.fonts.cyri.conrod_id)
        .font_size(self.fonts.cyri.scale(12))
        .color(Color::Rgba(0.8, 0.8, 0.85, 1.0))
        .bottom_left_with_margins_on(state.ids.bg, 14.0, 14.0)
        .set(state.ids.hint, ui);

        events
    }
}
