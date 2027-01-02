use super::{TEXT_COLOR, UI_HIGHLIGHT_0, img_ids::Imgs};
use crate::ui::fonts::Fonts;
use common::{
    comp::Outfit,
    cosmetic::{CosmeticSlot, all_cosmetic_defs},
};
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
        slot_btns[],
        slot_labels[],
        row_bgs[],
        row_names[],
        row_lines[],
        choose_btns[],
        skip_btn,
    }
}

#[derive(WidgetCommon)]
pub struct OutfitChoice<'a> {
    imgs: &'a Imgs,
    fonts: &'a Fonts,
    i18n: &'a Localization,
    outfit: &'a Outfit,
    slot_index: usize,
    selected: usize,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> OutfitChoice<'a> {
    pub fn new(
        imgs: &'a Imgs,
        fonts: &'a Fonts,
        i18n: &'a Localization,
        outfit: &'a Outfit,
        slot_index: usize,
        selected: usize,
    ) -> Self {
        Self {
            imgs,
            fonts,
            i18n,
            outfit,
            slot_index,
            selected,
            common: widget::CommonBuilder::default(),
        }
    }
}

pub struct State {
    ids: Ids,
}

pub enum Event {
    SelectSlot(usize),
    #[allow(dead_code)]
    Select(usize),
    Choose(Option<String>),
    Finish,
}

fn cosmetic_name(i18n: &Localization, id: &str, fallback: &str) -> String {
    i18n.try_msg(&format!("char_selection-cosmetic-{id}-name"))
        .map(|s| s.into_owned())
        .unwrap_or_else(|| fallback.to_owned())
}

impl Widget for OutfitChoice<'_> {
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
        let slot_index = self.slot_index.min(CosmeticSlot::ALL.len() - 1);
        let slot = CosmeticSlot::ALL[slot_index];
        let defs: Vec<_> = all_cosmetic_defs()
            .iter()
            .filter(|d| d.slot == slot)
            .collect();
        let selected = self.selected.min(defs.len());
        let entries = defs.len() + 1;
        if state.ids.slot_btns.len() < CosmeticSlot::ALL.len() {
            state.update(|s| {
                let mut id_gen = ui.widget_id_generator();
                let n = CosmeticSlot::ALL.len();
                s.ids.slot_btns.resize(n, &mut id_gen);
                s.ids.slot_labels.resize(n, &mut id_gen);
            });
        }
        if state.ids.row_bgs.len() < entries {
            state.update(|s| {
                let mut id_gen = ui.widget_id_generator();
                s.ids.row_bgs.resize(entries, &mut id_gen);
                s.ids.row_names.resize(entries, &mut id_gen);
                s.ids.row_lines.resize(entries, &mut id_gen);
                s.ids.choose_btns.resize(entries, &mut id_gen);
            });
        }

        Rectangle::fill_with([900.0, 620.0], Color::Rgba(0.07, 0.06, 0.09, 0.97))
            .middle_of(ui.window)
            .set(state.ids.bg, ui);

        Text::new("Choose your outfit")
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(26))
            .color(TEXT_COLOR)
            .top_left_with_margins_on(state.ids.bg, 18.0, 16.0)
            .set(state.ids.title, ui);

        // Slot tabs: Head, Back, Chest, Weapon skin.
        for (i, s) in CosmeticSlot::ALL.iter().enumerate() {
            let active = i == slot_index;
            let mut b = Button::image(self.imgs.pixel)
                .w_h(205.0, 34.0)
                .top_left_with_margins_on(state.ids.bg, 60.0, 16.0 + i as f64 * 215.0)
                .label(s.label())
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(15))
                .label_font_id(self.fonts.cyri.conrod_id);
            if active {
                b = b.image_color(UI_HIGHLIGHT_0);
            }
            if b.set(state.ids.slot_btns[i], ui).was_clicked() && !active {
                events.push(Event::SelectSlot(i));
            }
        }

        // None row
        let none_selected = selected == 0;
        Rectangle::fill_with(
            [840.0, 52.0],
            if none_selected {
                Color::Rgba(0.24, 0.21, 0.34, 1.0)
            } else {
                Color::Rgba(0.12, 0.11, 0.16, 1.0)
            },
        )
        .top_left_with_margins_on(state.ids.bg, 110.0, 32.0)
        .set(state.ids.row_bgs[0], ui);
        Text::new("None (no cosmetic in this slot)")
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(17))
            .color(TEXT_COLOR)
            .top_left_with_margins_on(state.ids.bg, 122.0, 48.0)
            .set(state.ids.row_names[0], ui);
        if Button::image(self.imgs.pixel)
            .w_h(110.0, 30.0)
            .top_left_with_margins_on(state.ids.bg, 122.0, 750.0)
            .label("Clear")
            .image_color(UI_HIGHLIGHT_0)
            .label_color(TEXT_COLOR)
            .label_font_size(self.fonts.cyri.scale(15))
            .label_font_id(self.fonts.cyri.conrod_id)
            .set(state.ids.choose_btns[0], ui)
            .was_clicked()
        {
            events.push(Event::Choose(None));
        }

        for (i, def) in defs.iter().enumerate() {
            let row = i + 1;
            let is_selected = selected == row;
            let unlocked = self.outfit.is_unlocked(def);
            let y = 110.0 + row as f64 * 58.0;
            Rectangle::fill_with(
                [840.0, 54.0],
                if is_selected {
                    Color::Rgba(0.24, 0.21, 0.34, 1.0)
                } else {
                    Color::Rgba(0.12, 0.11, 0.16, 1.0)
                },
            )
            .top_left_with_margins_on(state.ids.bg, 32.0, y)
            .set(state.ids.row_bgs[row], ui);

            let name = cosmetic_name(self.i18n, &def.id, &def.name);
            let kind = if def.supporter_only {
                if unlocked {
                    "Supporter pack - unlocked"
                } else {
                    "LOCKED - Supporter pack"
                }
            } else {
                "Free cosmetic"
            };
            let line = format!(
                "{kind}  -  {}  -  reuses: {}",
                def.description, def.reused_parts
            );
            Text::new(&name)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(17))
                .color(TEXT_COLOR)
                .top_left_with_margins_on(state.ids.bg, 48.0, y + 6.0)
                .set(state.ids.row_names[row], ui);
            Text::new(&line)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(12))
                .color(if unlocked {
                    Color::Rgba(0.75, 0.8, 0.9, 1.0)
                } else {
                    Color::Rgba(1.0, 0.65, 0.3, 1.0)
                })
                .top_left_with_margins_on(state.ids.bg, 48.0, y + 28.0)
                .w(650.0)
                .set(state.ids.row_lines[row], ui);

            let mut b = Button::image(self.imgs.pixel)
                .w_h(110.0, 30.0)
                .top_left_with_margins_on(state.ids.bg, y + 12.0, 750.0)
                .label(if unlocked { "Equip" } else { "Locked" })
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(15))
                .label_font_id(self.fonts.cyri.conrod_id);
            if unlocked {
                b = b.image_color(UI_HIGHLIGHT_0);
            }
            if b.set(state.ids.choose_btns[row], ui).was_clicked() && unlocked {
                events.push(Event::Choose(Some(def.id.clone())));
            }
        }

        if Button::image(self.imgs.pixel)
            .w_h(160.0, 34.0)
            .bottom_right_with_margins_on(state.ids.bg, 18.0, 20.0)
            .label("Done")
            .image_color(UI_HIGHLIGHT_0)
            .label_color(TEXT_COLOR)
            .label_font_size(self.fonts.cyri.scale(17))
            .label_font_id(self.fonts.cyri.conrod_id)
            .set(state.ids.skip_btn, ui)
            .was_clicked()
        {
            events.push(Event::Finish);
        }

        Text::new(
            "Up/Down select  -  Left/Right change slot  -  Space equip  -  or click. Looks only, no stat change.",
        )
        .font_id(self.fonts.cyri.conrod_id)
        .font_size(self.fonts.cyri.scale(13))
        .color(Color::Rgba(0.8, 0.8, 0.85, 1.0))
        .bottom_left_with_margins_on(state.ids.bg, 24.0, 22.0)
        .set(state.ids.hint, ui);

        events
    }
}
