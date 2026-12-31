use super::{TEXT_COLOR, UI_HIGHLIGHT_0, class_icon_map, img_ids::Imgs};
use crate::ui::fonts::Fonts;
use common::class_path::all_path_defs;
use conrod_core::{
    Color, Colorable, Labelable, Positionable, Sizeable, Widget, WidgetCommon,
    widget::{self, Button, Rectangle, Text},
    widget_ids,
};

widget_ids! {
    struct Ids {
        bg,
        title,
        hint,
        row_bgs[],
        row_icons[],
        row_texts[],
        choose_btns[],
    }
}

#[derive(WidgetCommon)]
pub struct ClassChoice<'a> {
    imgs: &'a Imgs,
    fonts: &'a Fonts,
    selected: usize,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> ClassChoice<'a> {
    pub fn new(imgs: &'a Imgs, fonts: &'a Fonts, selected: usize) -> Self {
        Self {
            imgs,
            fonts,
            selected,
            common: widget::CommonBuilder::default(),
        }
    }
}

pub struct State {
    ids: Ids,
}

pub enum Event {
    Select(usize),
    Choose(String),
}

impl Widget for ClassChoice<'_> {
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
        let defs = all_path_defs();
        if defs.is_empty() {
            return events;
        }
        let selected = self.selected.min(defs.len() - 1);

        Rectangle::fill_with([760.0, 470.0], Color::Rgba(0.07, 0.06, 0.09, 0.96))
            .middle_of(ui.window)
            .set(state.ids.bg, ui);

        Text::new("Choose your class")
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(26))
            .color(TEXT_COLOR)
            .top_left_with_margins_on(state.ids.bg, 20.0, 15.0)
            .set(state.ids.title, ui);

        for (i, def) in defs.iter().enumerate() {
            let y = 62.0 + i as f64 * 90.0;
            let is_selected = i == selected;
            Rectangle::fill_with(
                [720.0, 82.0],
                if is_selected {
                    Color::Rgba(0.24, 0.21, 0.34, 1.0)
                } else {
                    Color::Rgba(0.12, 0.11, 0.16, 1.0)
                },
            )
            .top_left_with_margins_on(state.ids.bg, 20.0, y)
            .set(state.ids.row_bgs[i], ui);

            let icon = def
                .first_active()
                .map(|s| s.icon.as_str())
                .unwrap_or("");
            if Button::image(class_icon_map::icon_for(self.imgs, icon))
                .w_h(56.0, 56.0)
                .top_left_with_margins_on(state.ids.bg, 30.0, y + 13.0)
                .set(state.ids.row_icons[i], ui)
                .was_clicked()
            {
                events.push(Event::Select(i));
            }

            let line = format!("{}  -  {}", def.name, def.description);
            Text::new(&line)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(17))
                .color(TEXT_COLOR)
                .top_left_with_margins_on(state.ids.bg, 100.0, y + 16.0)
                .w(500.0)
                .set(state.ids.row_texts[i], ui);

            if Button::image(self.imgs.pixel)
                .w_h(110.0, 30.0)
                .top_left_with_margins_on(state.ids.bg, 620.0, y + 26.0)
                .label("Choose")
                .image_color(UI_HIGHLIGHT_0)
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(15))
                .label_font_id(self.fonts.cyri.conrod_id)
                .set(state.ids.choose_btns[i], ui)
                .was_clicked()
            {
                events.push(Event::Choose(def.id.clone()));
            }
        }

        Text::new("Up/Down select  -  Space choose  -  or click Choose. The pick is saved to your character.")
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(13))
            .color(Color::Rgba(0.8, 0.8, 0.85, 1.0))
            .bottom_left_with_margins_on(state.ids.bg, 20.0, 14.0)
            .set(state.ids.hint, ui);

        events
    }
}
