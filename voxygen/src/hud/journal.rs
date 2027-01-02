use super::{TEXT_COLOR, UI_HIGHLIGHT_0, UI_MAIN, img_ids::Imgs};
use crate::ui::fonts::Fonts;
use common::{
    comp::OverworldQuestLog,
    journal_layout::{
        ACTIVE_ROW_H, CHAPTER_BUTTON_W, ChapterRow, DETAIL_FONT, FOOTER_H, HEADER_H,
        LINE_SPACING, PADDING, SUMMARY_H, TITLE_FONT, active_rows_that_fit, chapter_detail_layout,
        chapter_list_layout, clamp_page, page_count, panel_rect, text_width, wrapped_lines,
    },
    quests::{ChapterState, step_distance_direction},
};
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
        level_text,
        tab_quests_btn,
        tab_chapters_btn,
        back_btn,
        open_btns[],
        chapter_titles[],
        chapter_details[],
        detail_summary,
        detail_lines[],
        prev_btn,
        next_btn,
        page_label,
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
    /// 0 = Quests tab, 1 = Chapters tab.
    tab: usize,
    /// Chapter opened in the Chapters tab, if any.
    open_chapter: Option<u32>,
    /// Page of the active quest list.
    page: usize,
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
            tab: 0,
            open_chapter: None,
            page: 0,
        }
    }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        let widget::UpdateArgs { state, ui, .. } = args;
        let mut events = Vec::new();
        let mut pending_tab: Option<usize> = None;
        let mut pending_open: Option<Option<u32>> = None;
        let mut pending_page: Option<usize> = None;

        let dim = ui.window_dim();
        let (win_w, win_h) = (dim[0] as f32, dim[1] as f32);
        let panel = panel_rect(win_w, win_h);
        let panel_w = panel.w as f64;
        let panel_h = panel.h as f64;
        let tab = state.tab;
        let open_chapter = state.open_chapter;

        Rectangle::fill_with([panel_w, panel_h], Color::Rgba(0.07, 0.06, 0.09, 0.97))
            .middle_of(ui.window)
            .set(state.ids.bg, ui);
        Rectangle::outline([panel_w, panel_h])
            .color(UI_MAIN)
            .middle_of(ui.window)
            .set(state.ids.border, ui);

        // Header: title and the level line.
        let title = self.i18n.get_msg("hud-journal-title");
        Text::new(&title)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(20))
            .color(UI_HIGHLIGHT_0)
            .top_left_with_margins_on(state.ids.bg, 8.0, PADDING as f64)
            .set(state.ids.title, ui);
        let level_label = self.i18n.get_msg("hud-journal-level");
        let xp_label = self.i18n.get_msg("hud-journal-xp");
        let level_line = match self.log.next_level_xp {
            Some(next) => format!(
                "{} {}  |  {} {} / {}  |  {} {}",
                level_label,
                self.log.level,
                xp_label,
                self.log.xp,
                next,
                self.i18n.get_msg("hud-journal-day"),
                self.log.daily_day + 1,
            ),
            None => format!(
                "{} {}  |  {} {} ({})  |  {} {}",
                level_label,
                self.log.level,
                xp_label,
                self.log.xp,
                self.i18n.get_msg("hud-journal-max_level"),
                self.i18n.get_msg("hud-journal-day"),
                self.log.daily_day + 1,
            ),
        };
        Text::new(&level_line)
            .font_id(self.fonts.cyri.conrod_id)
            .font_size(self.fonts.cyri.scale(11))
            .color(TEXT_COLOR)
            .top_left_with_margins_on(state.ids.bg, 14.0, 140.0)
            .w((panel.w - 156.0).max(120.0) as f64)
            .wrap_by_word()
            .set(state.ids.level_text, ui);

        // Tabs.
        let tabs = [
            ("hud-journal-tab_quests", 0usize),
            ("hud-journal-tab_chapters", 1usize),
        ];
        for (index, (key, tab_index)) in tabs.iter().enumerate() {
            let x = PADDING + index as f32 * 116.0;
            if Button::image(self.imgs.pixel)
                .w_h(110.0, 24.0)
                .top_left_with_margins_on(state.ids.bg, HEADER_H as f64 - 2.0, x as f64)
                .label(self.i18n.get_msg(key).as_ref())
                .image_color(if tab == *tab_index {
                    UI_HIGHLIGHT_0
                } else {
                    UI_MAIN
                })
                .label_color(TEXT_COLOR)
                .label_font_size(self.fonts.cyri.scale(12))
                .label_font_id(self.fonts.cyri.conrod_id)
                .set(
                    if *tab_index == 0 {
                        state.ids.tab_quests_btn
                    } else {
                        state.ids.tab_chapters_btn
                    },
                    ui,
                )
                .was_clicked()
            {
                pending_tab = Some(*tab_index);
            }
        }

        if tab == 0 {
            // ----- Quests tab: active quest rows paged, then done/failed summary -----
            let active = self
                .log
                .active
                .iter()
                .filter(|view| view.journal)
                .collect::<Vec<_>>();
            let needed = active.len().max(1);
            let open_needed = if tab == 1 && open_chapter.is_none() {
                self.log.chapters.len().max(1)
            } else {
                1
            };
            let detail_needed = if let Some(number) = open_chapter {
                self.log
                    .chapters
                    .iter()
                    .find(|chapter| chapter.number == number)
                    .map(|chapter| chapter.quests.len().max(1))
                    .unwrap_or(1)
            } else {
                1
            };
            if state.ids.active_texts.len() < needed
                || state.ids.track_btns.len() < needed
                || state.ids.open_btns.len() < open_needed
                || state.ids.chapter_titles.len() < open_needed
                || state.ids.chapter_details.len() < open_needed
                || state.ids.detail_lines.len() < detail_needed
            {
                state.update(|state| {
                    state
                        .ids
                        .active_texts
                        .resize(needed, &mut ui.widget_id_generator());
                    state
                        .ids
                        .track_btns
                        .resize(needed, &mut ui.widget_id_generator());
                    state
                        .ids
                        .open_btns
                        .resize(open_needed, &mut ui.widget_id_generator());
                    state
                        .ids
                        .chapter_titles
                        .resize(open_needed, &mut ui.widget_id_generator());
                    state
                        .ids
                        .chapter_details
                        .resize(open_needed, &mut ui.widget_id_generator());
                    state
                        .ids
                        .detail_lines
                        .resize(detail_needed, &mut ui.widget_id_generator());
                });
            }

            let per_page = active_rows_that_fit(panel.h);
            let pages = page_count(active.len(), per_page);
            let page = clamp_page(state.page, pages);
            if page != state.page {
                pending_page = Some(page);
            }
            let first = page * per_page;
            let row_text_w = text_width(panel.w, 140.0) as f64;
            let row_start = common::journal_layout::CONTENT_TOP as f64;
            if active.is_empty() {
                let empty = self.i18n.get_msg("hud-journal-empty");
                Text::new(&empty)
                    .font_id(self.fonts.cyri.conrod_id)
                    .font_size(self.fonts.cyri.scale(12))
                    .color(TEXT_COLOR)
                    .top_left_with_margins_on(state.ids.bg, row_start + 4.0, PADDING as f64)
                    .w(row_text_w)
                    .wrap_by_word()
                    .set(state.ids.active_texts[0], ui);
            }
            for (slot, view) in active.iter().skip(first).take(per_page).enumerate() {
                let y = row_start + slot as f64 * ACTIVE_ROW_H as f64;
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
                let chapter_tag = if view.daily {
                    self.i18n.get_msg("hud-journal-daily").to_string()
                } else {
                    view.chapter_name.clone()
                };
                let entry_text = format!(
                    "{} - {}\n{}\n{}",
                    view.name, chapter_tag, step_line, distance_line
                );
                Text::new(&entry_text)
                    .font_id(self.fonts.cyri.conrod_id)
                    .font_size(self.fonts.cyri.scale(11))
                    .color(TEXT_COLOR)
                    .top_left_with_margins_on(state.ids.bg, y, PADDING as f64)
                    .w(row_text_w)
                    .wrap_by_word()
                    .set(state.ids.active_texts[slot], ui);

                let tracked = self.log.tracked.as_deref() == Some(view.id.as_str());
                let button_label = if tracked {
                    self.i18n.get_msg("hud-journal-tracked")
                } else {
                    self.i18n.get_msg("hud-journal-track")
                };
                if Button::image(self.imgs.pixel)
                    .w_h(110.0, 24.0)
                    .top_right_with_margins_on(state.ids.bg, y + 2.0, PADDING as f64)
                    .label(button_label.as_ref())
                    .image_color(if tracked {
                        UI_HIGHLIGHT_0
                    } else {
                        UI_MAIN
                    })
                    .label_color(TEXT_COLOR)
                    .label_font_size(self.fonts.cyri.scale(12))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .set(state.ids.track_btns[slot], ui)
                    .was_clicked()
                {
                    events.push(Event::Track(view.id.clone()));
                }
            }

            // Page controls above the summary.
            if pages > 1 {
                let page_y = panel.h - FOOTER_H - SUMMARY_H - 30.0;
                if Button::image(self.imgs.pixel)
                    .w_h(58.0, 22.0)
                    .top_left_with_margins_on(state.ids.bg, page_y as f64, PADDING as f64)
                    .label(self.i18n.get_msg("hud-journal-prev").as_ref())
                    .image_color(if page > 0 { UI_HIGHLIGHT_0 } else { UI_MAIN })
                    .label_color(TEXT_COLOR)
                    .label_font_size(self.fonts.cyri.scale(11))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .set(state.ids.prev_btn, ui)
                    .was_clicked()
                    && page > 0
                {
                    pending_page = Some(page - 1);
                }
                if Button::image(self.imgs.pixel)
                    .w_h(58.0, 22.0)
                    .top_left_with_margins_on(
                        state.ids.bg,
                        page_y as f64,
                        PADDING as f64 + 62.0,
                    )
                    .label(self.i18n.get_msg("hud-journal-next").as_ref())
                    .image_color(if page + 1 < pages {
                        UI_HIGHLIGHT_0
                    } else {
                        UI_MAIN
                    })
                    .label_color(TEXT_COLOR)
                    .label_font_size(self.fonts.cyri.scale(11))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .set(state.ids.next_btn, ui)
                    .was_clicked()
                    && page + 1 < pages
                {
                    pending_page = Some(page + 1);
                }
                let page_text = format!(
                    "{} {}/{}",
                    self.i18n.get_msg("hud-journal-page"),
                    page + 1,
                    pages
                );
                Text::new(&page_text)
                    .font_id(self.fonts.cyri.conrod_id)
                    .font_size(self.fonts.cyri.scale(11))
                    .color(TEXT_COLOR)
                    .top_left_with_margins_on(
                        state.ids.bg,
                        page_y as f64 + 4.0,
                        PADDING as f64 + 130.0,
                    )
                    .set(state.ids.page_label, ui);
            }

            // Short done/failed summary.
            let summary_y = panel.h - FOOTER_H - SUMMARY_H;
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
                .font_size(self.fonts.cyri.scale(10))
                .color(TEXT_COLOR)
                .top_left_with_margins_on(state.ids.bg, summary_y as f64, PADDING as f64)
                .w((panel.w - PADDING * 2.0) as f64)
                .wrap_by_word()
                .set(state.ids.summary_text, ui);
        } else {
            // ----- Chapters tab: 12 collapsed rows, or one opened chapter -----
            let open_needed = if open_chapter.is_none() {
                self.log.chapters.len().max(1)
            } else {
                1
            };
            let detail_needed = open_chapter
                .and_then(|number| {
                    self.log
                        .chapters
                        .iter()
                        .find(|chapter| chapter.number == number)
                })
                .map(|chapter| chapter.quests.len().max(1))
                .unwrap_or(1);
            if state.ids.open_btns.len() < open_needed
                || state.ids.chapter_titles.len() < open_needed
                || state.ids.chapter_details.len() < open_needed
                || state.ids.detail_lines.len() < detail_needed
            {
                state.update(|state| {
                    state
                        .ids
                        .open_btns
                        .resize(open_needed, &mut ui.widget_id_generator());
                    state
                        .ids
                        .chapter_titles
                        .resize(open_needed, &mut ui.widget_id_generator());
                    state
                        .ids
                        .chapter_details
                        .resize(open_needed, &mut ui.widget_id_generator());
                    state
                        .ids
                        .detail_lines
                        .resize(detail_needed, &mut ui.widget_id_generator());
                });
            }

            if let Some(number) = open_chapter
                && let Some(chapter) = self
                    .log
                    .chapters
                    .iter()
                    .find(|chapter| chapter.number == number)
            {
                let locked_label = self.i18n.get_msg("hud-journal-locked");
                let active_label = self.i18n.get_msg("hud-journal-in_progress");
                let lines = chapter
                    .quests
                    .iter()
                    .map(|entry| {
                        if entry.done {
                            format!("[x] {}", entry.name)
                        } else if entry.active {
                            format!("[~] {} ({active_label})", entry.name)
                        } else if entry.level_req > 0 {
                            format!(
                                "[ ] {} ({} {})",
                                entry.name, self.i18n.get_msg("hud-journal-level"), entry.level_req
                            )
                        } else if entry.outline {
                            format!("[ ] {} ({locked_label})", entry.name)
                        } else {
                            format!("[ ] {}", entry.name)
                        }
                    })
                    .collect::<Vec<_>>();
                let summary = if chapter.reason.is_empty() {
                    chapter.summary.clone()
                } else {
                    format!("{}\n{}", chapter.summary, chapter.reason)
                };
                let layout = chapter_detail_layout(
                    win_w,
                    win_h,
                    &summary,
                    &lines,
                    CHAPTER_BUTTON_W + 12.0,
                );
                let text_w = layout.text_w as f64;
                Text::new(&summary)
                    .font_id(self.fonts.cyri.conrod_id)
                    .font_size(self.fonts.cyri.scale(DETAIL_FONT as u32))
                    .color(UI_HIGHLIGHT_0)
                    .top_left_with_margins_on(
                        state.ids.bg,
                        layout.summary_y as f64,
                        PADDING as f64,
                    )
                    .w(text_w)
                    .wrap_by_word()
                    .set(state.ids.detail_summary, ui);
                for (index, line) in lines.iter().enumerate() {
                    if let Some(row) = layout.rows.get(index) {
                        Text::new(line)
                            .font_id(self.fonts.cyri.conrod_id)
                            .font_size(self.fonts.cyri.scale(DETAIL_FONT as u32))
                            .color(TEXT_COLOR)
                            .top_left_with_margins_on(
                                state.ids.bg,
                                row.y as f64,
                                PADDING as f64,
                            )
                            .w(text_w)
                            .wrap_by_word()
                            .set(state.ids.detail_lines[index], ui);
                    }
                }
                if Button::image(self.imgs.pixel)
                    .w_h(CHAPTER_BUTTON_W as f64, 24.0)
                    .top_right_with_margins_on(
                        state.ids.bg,
                        HEADER_H as f64 - 2.0,
                        PADDING as f64,
                    )
                    .label(self.i18n.get_msg("hud-journal-back").as_ref())
                    .image_color(UI_HIGHLIGHT_0)
                    .label_color(TEXT_COLOR)
                    .label_font_size(self.fonts.cyri.scale(12))
                    .label_font_id(self.fonts.cyri.conrod_id)
                    .set(state.ids.back_btn, ui)
                    .was_clicked()
                {
                    pending_open = Some(None);
                }
            } else {
                let locked_label = self.i18n.get_msg("hud-journal-locked");
                let open_label = self.i18n.get_msg("hud-journal-open_state");
                let progress_label = self.i18n.get_msg("hud-journal-in_progress");
                let done_label = self.i18n.get_msg("hud-journal-done_state");
                let rows = self
                    .log
                    .chapters
                    .iter()
                    .map(|chapter| {
                        let detail = match chapter.state {
                            ChapterState::Locked => chapter.reason.clone(),
                            ChapterState::Open => {
                                format!("{} ({}/{})", open_label, chapter.done, chapter.total)
                            },
                            ChapterState::InProgress => format!(
                                "{} ({}/{})",
                                progress_label, chapter.done, chapter.total
                            ),
                            ChapterState::Done => {
                                format!("{} ({}/{})", done_label, chapter.done, chapter.total)
                            },
                        };
                        let _ = locked_label;
                        ChapterRow {
                            title: format!("{}. {}", chapter.number, chapter.name),
                            detail,
                        }
                    })
                    .collect::<Vec<_>>();
                let layout =
                    chapter_list_layout(win_w, win_h, &rows, CHAPTER_BUTTON_W + 12.0);
                let text_w = layout.text_w as f64;
                for (index, (row_text, rect)) in
                    rows.iter().zip(layout.rows.iter()).enumerate()
                {
                    let title_lines = wrapped_lines(
                        &row_text.title,
                        layout.text_w,
                        TITLE_FONT,
                    );
                    let detail_y = rect.y
                        + title_lines as f32 * TITLE_FONT * LINE_SPACING;
                    Text::new(&row_text.title)
                        .font_id(self.fonts.cyri.conrod_id)
                        .font_size(self.fonts.cyri.scale(TITLE_FONT as u32))
                        .color(UI_HIGHLIGHT_0)
                        .top_left_with_margins_on(
                            state.ids.bg,
                            rect.y as f64,
                            rect.x as f64,
                        )
                        .w(text_w)
                        .wrap_by_word()
                        .set(state.ids.chapter_titles[index], ui);
                    Text::new(&row_text.detail)
                        .font_id(self.fonts.cyri.conrod_id)
                        .font_size(self.fonts.cyri.scale(DETAIL_FONT as u32))
                        .color(TEXT_COLOR)
                        .top_left_with_margins_on(
                            state.ids.bg,
                            detail_y as f64,
                            rect.x as f64,
                        )
                        .w(text_w)
                        .wrap_by_word()
                        .set(state.ids.chapter_details[index], ui);
                    if let Some(chapter) = self.log.chapters.get(index)
                        && Button::image(self.imgs.pixel)
                            .w_h(CHAPTER_BUTTON_W as f64, 24.0)
                            .top_right_with_margins_on(
                                state.ids.bg,
                                rect.y as f64 + 2.0,
                                PADDING as f64,
                            )
                            .label(self.i18n.get_msg("hud-journal-open").as_ref())
                            .image_color(UI_MAIN)
                            .label_color(TEXT_COLOR)
                            .label_font_size(self.fonts.cyri.scale(12))
                            .label_font_id(self.fonts.cyri.conrod_id)
                            .set(state.ids.open_btns[index], ui)
                            .was_clicked()
                    {
                        pending_open = Some(Some(chapter.number));
                    }
                }
            }
        }

        // Footer: Close button.
        let close_label = self.i18n.get_msg("common-close");
        if Button::image(self.imgs.pixel)
            .w_h(110.0, 26.0)
            .top_left_with_margins_on(
                state.ids.bg,
                panel_h - FOOTER_H as f64 + 4.0,
                panel_w / 2.0 - 55.0,
            )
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

        if let Some(tab) = pending_tab {
            state.update(|state| {
                state.tab = tab;
                state.open_chapter = None;
                state.page = 0;
            });
        }
        if let Some(open) = pending_open {
            state.update(|state| state.open_chapter = open);
        }
        if let Some(page) = pending_page {
            state.update(|state| state.page = page);
        }

        events
    }
}
