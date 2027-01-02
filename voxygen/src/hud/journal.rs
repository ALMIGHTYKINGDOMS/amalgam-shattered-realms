use super::{TEXT_COLOR, UI_HIGHLIGHT_0, UI_MAIN, img_ids::Imgs};
use crate::ui::fonts::Fonts;
use common::{comp::OverworldQuestLog, quests::step_distance_direction};
use conrod_core::{
    Color, Colorable, Labelable, Positionable, Sizeable, Widget, WidgetCommon,
    widget::{self, Button, Rectangle, Text},
    widget_ids,
};
use i18n::Localization;
use vek::Vec3;

widget_ids! {
    struct Ids {
        bg,
        border,
        title,
        active_label,
        active_texts[],
        track_btns[],
        summary_text,
        close_btn,
    }
}

#[derive(WidgetCommon)]
pub struct Journal<'a> {
    imgs: &'a Imgs,
    fonts: &'a Fonts,
    i18n: &'a Localization,
    log: &'a OverworldQuestLog,
    player_pos: Vec3<f32>,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> Journal<'a> {
    pub fn new(
        imgs: &'a Imgs,
        fonts: &'a Fonts,
        i18n: &'a Localization,
        log: &'a OverworldQuestLog,
        player_pos: Vec3<f32>,
    ) -> Self {
        Self {
            imgs,
            fonts,
            i18n,
            log,
            player_pos,
            common: widget::CommonBuilder::default(),
        }
    }
}

pub struct State {
    ids: Ids,
}

pub enum Event {
    Track(String),
    Close,
}

impl Widget for Journal<'_> {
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

        let dim = ui.window_dim();
        let win_w = dim[0];
        let win_h = dim[1];
        let panel_w = (win_w * 0.9).min(720.0).max(360.0);
        let panel_h = (win_h * 0.86).min(680.0).max(360.0);

        Rectangle::fill_with(
            [panel_w, panel_h],
            Color::Rgba(0.07, 0.06, 0.09, 0.97),
        )
        .middle_of(ui.window)
        .set(state.ids.bg, ui);
        Rectangle::outline([panel_w, panel_h])
            .color(UI_MAIN)
            .middle_of(ui.window)
            .set(state.ids.border, ui);

        let title = self.i18n.get_msg("hud-journal-title");
        Text::new(&title)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(22))
            .color(UI_HIGHLIGHT_0)
            .top_left_with_margins_on(state.ids.bg, 10.0, 16.0)
            .set(state.ids.title, ui);

        let active = self
            .log
            .active
            .iter()
            .filter(|view| view.journal)
            .collect::<Vec<_>>();
        let needed = active.len().max(1);
        if state.ids.active_texts.len() < needed {
            state.update(|state| {
                state
                    .ids
                    .active_texts
                    .resize(needed, &mut ui.widget_id_generator());
                state
                    .ids
                    .track_btns
                    .resize(needed, &mut ui.widget_id_generator());
            });
        }

        let active_label = self.i18n.get_msg("hud-journal-active");
        Text::new(&active_label)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(14))
            .color(UI_HIGHLIGHT_0)
            .top_left_with_margins_on(state.ids.bg, 40.0, 16.0)
            .set(state.ids.active_label, ui);

        let row_start = 64.0;
        let row_h = 64.0;
        let text_w = (panel_w - 156.0).max(180.0);
        if active.is_empty() {
            let empty = self.i18n.get_msg("hud-journal-empty");
            Text::new(&empty)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(12))
                .color(TEXT_COLOR)
                .top_left_with_margins_on(state.ids.bg, row_start + 4.0, 16.0)
                .w(text_w)
                .wrap_by_word()
                .set(state.ids.active_texts[0], ui);
        }
        for (i, view) in active.iter().enumerate() {
            let y = row_start + i as f64 * row_h;
            let progress = view.progress_text();
            let target = view.target_pos.map(|p| Vec3::new(p[0], p[1], p[2]));
            let distance_line = match target {
                Some(target) => {
                    let (dist, direction) =
                        step_distance_direction(self.player_pos, target);
                    format!("{dist:.0} m {direction}")
                },
                None => "No map marker".to_string(),
            };
            let step_line = if progress.is_empty() {
                view.step_text.clone()
            } else {
                format!("{} ({progress})", view.step_text)
            };
            let entry_text = format!(
                "{} - {}\n{}\n{}",
                view.name, view.chapter_name, step_line, distance_line
            );
            Text::new(&entry_text)
                .font_id(self.fonts.cyri.conrod_id)
                .font_size(self.fonts.cyri.scale(11))
                .color(TEXT_COLOR)
                .top_left_with_margins_on(state.ids.bg, y, 16.0)
                .w(text_w)
                .wrap_by_word()
                .set(state.ids.active_texts[i], ui);

            let tracked = self.log.tracked.as_deref() == Some(view.id.as_str());
            let button_label = if tracked {
                self.i18n.get_msg("hud-journal-tracked")
            } else {
                self.i18n.get_msg("hud-journal-track")
            };
            if Button::image(self.imgs.pixel)
                .w_h(126.0, 26.0)
                .top_right_with_margins_on(state.ids.bg, y + 2.0, 14.0)
                .label(button_label.as_ref())
                .image_color(if tracked {
                    UI_HIGHLIGHT_0
                } else {
                    UI_MAIN
                })
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(12))
                .label_font_id(self.fonts.cyri.conrod_id)
                .set(state.ids.track_btns[i], ui)
                .was_clicked()
            {
                events.push(Event::Track(view.id.clone()));
            }
        }

        let summary_y = row_start + active.len().max(1) as f64 * row_h + 8.0;
        let done_names = self
            .log
            .completed
            .iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let failed_names = self
            .log
            .failed
            .iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let done_label = self.i18n.get_msg("hud-journal-done");
        let failed_label = self.i18n.get_msg("hud-journal-failed");
        let summary = format!(
            "{done_label} ({}): {}\n{failed_label} ({}): {}",
            self.log.completed.len(),
            if done_names.is_empty() {
                "none"
            } else {
                &done_names
            },
            self.log.failed.len(),
            if failed_names.is_empty() {
                "none"
            } else {
                &failed_names
            }
        );
        Text::new(&summary)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(11))
            .color(TEXT_COLOR)
            .top_left_with_margins_on(state.ids.bg, summary_y, 16.0)
            .w((panel_w - 32.0).max(200.0))
            .wrap_by_word()
            .set(state.ids.summary_text, ui);

        let close_label = self.i18n.get_msg("common-close");
        if Button::image(self.imgs.pixel)
            .w_h(110.0, 26.0)
            .top_left_with_margins_on(state.ids.bg, panel_h - 38.0, panel_w / 2.0 - 55.0)
            .label(close_label.as_ref())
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
