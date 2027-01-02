use super::{TEXT_COLOR, class_icon_map, img_ids::Imgs};
use crate::ui::fonts::Fonts;
use common::class_path::{CLASS_SKILL_SLOTS, ClassPath};
use conrod_core::{
    Color, Colorable, Labelable, Positionable, Sizeable, Widget, WidgetCommon,
    widget::{self, Button, Image, Rectangle, Text},
    widget_ids,
};

widget_ids! {
    struct Ids {
        bg,
        slot_icons[],
        slot_keys[],
        slot_texts[],
    }
}

/// HUD cast bar showing the three chosen class skills on keys Z, X and C.
#[derive(WidgetCommon)]
pub struct ClassSkillBar<'a> {
    imgs: &'a Imgs,
    fonts: &'a Fonts,
    class_path: &'a ClassPath,
    energy: f32,
    time: f64,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

/// Number of skill slots to draw. Returns 0 when the class path has no skills,
/// so an empty or unknown class cannot index into an empty widget-id list.
pub fn visible_slot_count(class_path: &ClassPath) -> usize {
    if class_path.path.is_none() {
        return 0;
    }
    class_path
        .def()
        .filter(|def| !def.skills.is_empty())
        .map_or(0, |_| CLASS_SKILL_SLOTS)
}

impl<'a> ClassSkillBar<'a> {
    pub fn new(
        imgs: &'a Imgs,
        fonts: &'a Fonts,
        class_path: &'a ClassPath,
        energy: f32,
        time: f64,
    ) -> Self {
        Self {
            imgs,
            fonts,
            class_path,
            energy,
            time,
            common: widget::CommonBuilder::default(),
        }
    }
}

pub struct State {
    ids: Ids,
}

impl Widget for ClassSkillBar<'_> {
    type Event = ();
    type State = State;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State {
        State {
            ids: Ids::new(id_gen),
        }
    }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) {
        let widget::UpdateArgs { state, ui, .. } = args;
        let slot_count = visible_slot_count(self.class_path);
        if slot_count == 0 {
            return;
        }
        state.update(|state| {
            let generator = &mut ui.widget_id_generator();
            state.ids.slot_icons.resize(slot_count, generator);
            state.ids.slot_keys.resize(slot_count, generator);
            state.ids.slot_texts.resize(slot_count, generator);
        });

        Rectangle::fill_with([216.0, 62.0], Color::Rgba(0.06, 0.05, 0.08, 0.72))
            .mid_bottom_with_margin_on(ui.window, 214.0)
            .set(state.ids.bg, ui);

        for slot in 0..slot_count {
            let x = 8.0 + slot as f64 * 70.0;
            let icon_id = class_icon_map::icon_for(
                self.imgs,
                self.class_path
                    .slot_skill(slot)
                    .map(|(skill, _)| skill.icon.as_str())
                    .unwrap_or(""),
            );
            Image::new(icon_id)
                .w_h(30.0, 30.0)
                .top_left_with_margins_on(state.ids.bg, x + 16.0, 6.0)
                .color(Some(Color::Rgba(1.0, 1.0, 1.0, 0.9)))
                .set(state.ids.slot_icons[slot], ui);

            let key = match slot {
                0 => "Z",
                1 => "X",
                _ => "C",
            };
            Button::image(self.imgs.pixel)
                .w_h(62.0, 30.0)
                .top_left_with_margins_on(state.ids.bg, x, 6.0)
                .label(key)
                .image_color(Color::Rgba(0.15, 0.13, 0.2, 0.0))
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(11))
                .label_font_id(self.fonts.cyri.conrod_id)
                .set(state.ids.slot_keys[slot], ui);

            let text = if let Some((skill, _rank)) = self.class_path.slot_skill(slot) {
                let cd = self.class_path.remaining_cooldown(slot, self.time);
                if cd > 0.05 {
                    format!("{:.1}s", cd)
                } else if self.energy + 0.01 < skill.cost {
                    format!("need {:.0}", skill.cost)
                } else {
                    format!("{:.0}e", skill.cost)
                }
            } else {
                "empty".to_string()
            };
            Text::new(&text)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(11))
                .color(if self.class_path.slot_skill(slot).is_some()
                    && self.class_path.is_slot_ready(slot, self.time)
                {
                    Color::Rgba(0.95, 0.9, 0.7, 1.0)
                } else {
                    Color::Rgba(0.7, 0.45, 0.4, 1.0)
                })
                .top_left_with_margins_on(state.ids.bg, x + 4.0, 40.0)
                .set(state.ids.slot_texts[slot], ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::visible_slot_count;
    use common::class_path::{CLASS_SKILL_SLOTS, ClassPath};

    #[test]
    fn empty_or_missing_class_has_no_visible_slots() {
        assert_eq!(visible_slot_count(&ClassPath::default()), 0);
        assert_eq!(visible_slot_count(&ClassPath::new("missing_class")), 0);
    }

    #[test]
    fn known_class_has_all_visible_slots() {
        let path = ClassPath::new("warrior");
        assert_eq!(visible_slot_count(&path), CLASS_SKILL_SLOTS);
    }
}
