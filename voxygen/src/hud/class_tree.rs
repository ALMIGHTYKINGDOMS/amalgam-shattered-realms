use super::{TEXT_COLOR, UI_HIGHLIGHT_0, class_icon_map, img_ids::Imgs};
use crate::ui::fonts::Fonts;
use common::class_path::{ClassPath, SkillKind};
use conrod_core::{
    Color, Colorable, Labelable, Positionable, Sizeable, Widget, WidgetCommon,
    widget::{self, Button, Image, Rectangle, Text},
    widget_ids,
};

widget_ids! {
    struct Ids {
        bg,
        title,
        points,
        hint,
        row_bgs[],
        row_icons[],
        row_texts[],
        unlock_btn,
        assign_z,
        assign_x,
        assign_c,
        close_btn,
    }
}

#[derive(WidgetCommon)]
pub struct ClassTree<'a> {
    imgs: &'a Imgs,
    fonts: &'a Fonts,
    class_path: &'a ClassPath,
    selected: usize,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> ClassTree<'a> {
    pub fn new(
        imgs: &'a Imgs,
        fonts: &'a Fonts,
        class_path: &'a ClassPath,
        selected: usize,
    ) -> Self {
        Self {
            imgs,
            fonts,
            class_path,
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
    Unlock(String),
    Assign(u8, String),
    Close,
}

impl Widget for ClassTree<'_> {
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

        Image::new(self.imgs.panel_class)
            .w_h(720.0, 570.0)
            .mid_top_with_margin_on(ui.window, 35.0)
            .color(None)
            .set(state.ids.bg, ui);

        let Some(def) = self.class_path.def() else {
            Text::new("Pick a class first with /class warrior, ranger, mage or rogue.")
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(18))
                .color(TEXT_COLOR)
                .middle_of(state.ids.bg)
                .set(state.ids.title, ui);
            return events;
        };

        let count = def.skills.len();
        let selected = self.selected.min(count.saturating_sub(1));
        let selected_skill = def.skills.get(selected);

        Text::new(&format!("{} Skill Tree", def.name))
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(22))
            .color(TEXT_COLOR)
            .top_left_with_margins_on(state.ids.bg, 16.0, 10.0)
            .set(state.ids.title, ui);

        let pts = format!(
            "Class points: {}   Spent: {}   Keys: Z / X / C   Selected: {}",
            self.class_path.points,
            self.class_path.spent_points,
            selected_skill.map(|s| s.name.as_str()).unwrap_or("-")
        );
        Text::new(&pts)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(15))
            .color(Color::Rgba(0.95, 0.85, 0.55, 1.0))
            .top_left_with_margins_on(state.ids.bg, 16.0, 40.0)
            .set(state.ids.points, ui);

        for (i, skill) in def.skills.iter().enumerate() {
            let y = 70.0 + i as f64 * 27.0;
            let rank = self.class_path.rank(&skill.id);
            let is_selected = i == selected;
            let row_color = if is_selected {
                Color::Rgba(0.24, 0.21, 0.34, 1.0)
            } else if rank > 0 {
                Color::Rgba(0.14, 0.17, 0.15, 0.95)
            } else {
                Color::Rgba(0.11, 0.10, 0.14, 0.95)
            };
            Rectangle::fill_with([688.0, 25.0], row_color)
                .top_left_with_margins_on(state.ids.bg, 16.0, y)
                .set(state.ids.row_bgs[i], ui);

            if Button::image(class_icon_map::icon_for(self.imgs, &skill.icon))
                .w_h(22.0, 22.0)
                .top_left_with_margins_on(state.ids.bg, 19.0, y + 1.5)
                .set(state.ids.row_icons[i], ui)
                .was_clicked()
            {
                events.push(Event::Select(i));
            }

            let kind = match skill.kind {
                SkillKind::Active => "Active",
                SkillKind::Passive => "Passive",
            };
            let cost = if skill.kind == SkillKind::Active {
                format!("cost {:.0} energy / {:.1}s cd / 1 pt", skill.cost, skill.cooldown)
            } else {
                "passive / 1 pt".to_string()
            };
            let prereq = match skill.prereq.as_deref().and_then(|id| def.skill(id)) {
                Some(p) => {
                    let pr = self.class_path.rank(&p.id);
                    format!("req {} {}/{}", p.name, pr, p.ranks)
                },
                None => "req none".to_string(),
            };
            let state_txt = if rank >= skill.ranks {
                format!("UNLOCKED rank {}/{}", rank, skill.ranks)
            } else if rank > 0 {
                format!("rank {}/{} (can rank up)", rank, skill.ranks)
            } else if self.class_path.prereq_met(def, skill) {
                format!("LOCKED 0/{} (prereq met)", skill.ranks)
            } else {
                format!("LOCKED 0/{} (prereq missing)", skill.ranks)
            };
            let assigned = (0..3).find(|slot| {
                self.class_path.slots.get(*slot).and_then(|s| s.as_deref())
                    == Some(skill.id.as_str())
            });
            let slot_txt = assigned
                .map(|slot| {
                    format!(
                        "  [{}]",
                        match slot {
                            0 => "Z",
                            1 => "X",
                            _ => "C",
                        }
                    )
                })
                .unwrap_or_default();
            let line = format!(
                "{}  {}/{}  {}  {}  {}{}",
                skill.name, rank, skill.ranks, kind, cost, prereq, format_args!("  {state_txt}{slot_txt}")
            );
            Text::new(&line)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(13))
                .color(if rank > 0 {
                    Color::Rgba(0.9, 0.92, 0.85, 1.0)
                } else {
                    Color::Rgba(0.72, 0.72, 0.78, 1.0)
                })
                .top_left_with_margins_on(state.ids.bg, 48.0, y + 4.0)
                .w(650.0)
                .set(state.ids.row_texts[i], ui);
        }

        // Action buttons for the selected skill.
        if let Some(skill) = selected_skill {
            if Button::image(self.imgs.art_button)
                .w_h(210.0, 26.0)
                .bottom_left_with_margins_on(state.ids.bg, 16.0, 50.0)
                .label("Unlock rank [Space]")
                .image_color(UI_HIGHLIGHT_0)
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(14))
                .label_font_id(self.fonts.cyri.conrod_id)
                .set(state.ids.unlock_btn, ui)
                .was_clicked()
            {
                events.push(Event::Unlock(skill.id.clone()));
            }
            for (slot, btn_label) in [(0u8, "Set Z"), (1, "Set X"), (2, "Set C")] {
                let id = match slot {
                    0 => state.ids.assign_z,
                    1 => state.ids.assign_x,
                    _ => state.ids.assign_c,
                };
                if Button::image(self.imgs.art_button)
                    .w_h(70.0, 26.0)
                    .bottom_left_with_margins_on(
                        state.ids.bg,
                        240.0 + slot as f64 * 76.0,
                        50.0,
                    )
                    .label(btn_label)
                    .image_color(UI_HIGHLIGHT_0)
                    .label_color(TEXT_COLOR)
                    .label_font_size(self.fonts.cyri.scale(14))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .set(id, ui)
                    .was_clicked()
                {
                    events.push(Event::Assign(slot, skill.id.clone()));
                }
            }
        }

        Text::new("Up/Down select  -  Space unlock  -  Z/X/C assign key  -  U close")
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(13))
            .color(Color::Rgba(0.8, 0.8, 0.85, 1.0))
            .top_left_with_margins_on(state.ids.bg, 16.0, 488.0)
            .set(state.ids.hint, ui);

        if Button::image(self.imgs.art_button)
            .w_h(80.0, 24.0)
            .bottom_right_with_margins_on(state.ids.bg, 12.0, 8.0)
            .label("Close")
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

// Keep the Image import used by icon rendering.
#[allow(dead_code)]
fn _icon_marker(imgs: &Imgs) -> Image { Image::new(imgs.nothing) }
