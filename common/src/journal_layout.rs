//! Shared layout math for the journal page.
//!
//! The voxygen journal widget uses these numbers to place its widgets, and the
//! unit tests use the same functions to check that the 12 chapter rows and an
//! opened chapter fit at 1280x720 and 720x1600 with no cut text.

pub const PANEL_MAX_W: f32 = 720.0;
pub const PANEL_MAX_H: f32 = 680.0;
pub const PADDING: f32 = 14.0;
pub const HEADER_H: f32 = 36.0;
pub const TABS_H: f32 = 30.0;
pub const FOOTER_H: f32 = 34.0;
pub const CONTENT_TOP: f32 = HEADER_H + TABS_H + 4.0;
pub const SUMMARY_H: f32 = 74.0;
pub const TITLE_FONT: f32 = 12.0;
pub const DETAIL_FONT: f32 = 11.0;
pub const LINE_SPACING: f32 = 1.3;
/// Reserved width for the button on a chapter row (Open/View).
pub const CHAPTER_BUTTON_W: f32 = 100.0;
/// Height of one active-quest row in the Quests tab.
pub const ACTIVE_ROW_H: f32 = 52.0;
/// Height of one quest line in a chapter detail view.
pub const DETAIL_ROW_H: f32 = 24.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct JournalRect {
    /// Left edge in window pixels.
    pub x: f32,
    /// Top edge in window pixels.
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Responsive journal panel rectangle in window pixels.
pub fn panel_rect(window_w: f32, window_h: f32) -> JournalRect {
    let w = (window_w * 0.9).min(PANEL_MAX_W).max(320.0);
    let h = (window_h * 0.86).min(PANEL_MAX_H).max(320.0);
    JournalRect {
        x: (window_w - w) * 0.5,
        y: (window_h - h) * 0.5,
        w,
        h,
    }
}

/// Width of a text column inside the panel. `reserved_right` is space kept
/// free for a button on the right of the row.
pub fn text_width(panel_w: f32, reserved_right: f32) -> f32 {
    (panel_w - PADDING * 2.0 - reserved_right).max(120.0)
}

/// Conservative line count for a wrapped word text. Uses a fixed estimate of
/// the glyph width so the same math runs in common and voxygen.
pub fn wrapped_lines(text: &str, width: f32, font_size: f32) -> u32 {
    let char_w = (font_size * 0.56).max(1.0);
    let per_line = (width / char_w).floor().max(1.0) as usize;
    let mut lines = 0u32;
    for part in text.split('\n') {
        let chars = part.chars().count().max(1);
        lines += chars.div_ceil(per_line) as u32;
    }
    lines.max(1)
}

/// Height of one chapter row with `title_lines` title lines and
/// `detail_lines` detail lines, including the gap to the next row.
pub fn chapter_row_height(title_lines: u32, detail_lines: u32) -> f32 {
    let title_h = title_lines as f32 * TITLE_FONT * LINE_SPACING;
    let detail_h = detail_lines as f32 * DETAIL_FONT * LINE_SPACING;
    title_h + detail_h + 6.0 + 4.0
}

/// One collapsed chapter row: title line and the plain-words status/reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChapterRow {
    pub title: String,
    pub detail: String,
}

/// Placement of the collapsed chapter list, relative to the panel top-left.
#[derive(Clone, Debug, PartialEq)]
pub struct ChapterListLayout {
    pub panel: JournalRect,
    pub text_w: f32,
    /// Row rectangles relative to the panel top-left.
    pub rows: Vec<JournalRect>,
    /// Total height used from the panel top to the bottom of the last row.
    pub used_h: f32,
    /// Highest y the content may reach (above the footer).
    pub limit_h: f32,
    /// True when every row lies fully inside the panel above the footer.
    pub fits: bool,
}

/// Lay out the collapsed chapter list (all 12 chapter entries by default).
pub fn chapter_list_layout(
    window_w: f32,
    window_h: f32,
    rows: &[ChapterRow],
    reserved_right: f32,
) -> ChapterListLayout {
    let panel = panel_rect(window_w, window_h);
    let text_w = text_width(panel.w, reserved_right);
    let limit_h = panel.h - FOOTER_H - 6.0;
    let mut y = CONTENT_TOP;
    let mut rects = Vec::with_capacity(rows.len());
    let mut fits = true;
    for row in rows {
        let title_lines = wrapped_lines(&row.title, text_w, TITLE_FONT);
        let detail_lines = if row.detail.is_empty() {
            0
        } else {
            wrapped_lines(&row.detail, text_w, DETAIL_FONT)
        };
        let h = chapter_row_height(title_lines, detail_lines);
        if y + h > limit_h + 0.01 {
            fits = false;
        }
        rects.push(JournalRect {
            x: PADDING,
            y,
            w: panel.w - PADDING * 2.0,
            h,
        });
        y += h;
    }
    let used_h = y;
    fits &= used_h <= limit_h + 0.01;
    ChapterListLayout {
        panel,
        text_w,
        rows: rects,
        used_h,
        limit_h,
        fits,
    }
}

/// Placement of one opened chapter detail view, relative to the panel.
#[derive(Clone, Debug, PartialEq)]
pub struct ChapterDetailLayout {
    pub panel: JournalRect,
    pub text_w: f32,
    /// Top y of the chapter summary text.
    pub summary_y: f32,
    /// Height taken by the wrapped summary text.
    pub summary_h: f32,
    /// One rectangle per quest line.
    pub rows: Vec<JournalRect>,
    pub used_h: f32,
    pub limit_h: f32,
    pub fits: bool,
}

/// Lay out an opened chapter: summary text followed by one line per quest.
pub fn chapter_detail_layout(
    window_w: f32,
    window_h: f32,
    summary: &str,
    quest_lines: &[String],
    reserved_right: f32,
) -> ChapterDetailLayout {
    let panel = panel_rect(window_w, window_h);
    let text_w = text_width(panel.w, reserved_right);
    let limit_h = panel.h - FOOTER_H - 6.0;
    let summary_y = CONTENT_TOP + 4.0;
    let summary_lines = wrapped_lines(summary, text_w, DETAIL_FONT);
    let summary_h = summary_lines as f32 * DETAIL_FONT * LINE_SPACING + 6.0;
    let mut y = summary_y + summary_h;
    let mut rects = Vec::with_capacity(quest_lines.len());
    let mut fits = true;
    for line in quest_lines {
        let lines = wrapped_lines(line, text_w, DETAIL_FONT);
        let h = lines as f32 * DETAIL_FONT * LINE_SPACING + 8.0;
        if y + h > limit_h + 0.01 {
            fits = false;
        }
        rects.push(JournalRect {
            x: PADDING,
            y,
            w: panel.w - PADDING * 2.0,
            h,
        });
        y += h.max(DETAIL_ROW_H);
    }
    let used_h = y;
    fits &= used_h <= limit_h + 0.01;
    ChapterDetailLayout {
        panel,
        text_w,
        summary_y,
        summary_h,
        rows: rects,
        used_h,
        limit_h,
        fits,
    }
}

/// How many active quest rows fit in the Quests tab of a panel this tall.
pub fn active_rows_that_fit(panel_h: f32) -> usize {
    let avail = (panel_h - CONTENT_TOP - SUMMARY_H - FOOTER_H - 8.0).max(ACTIVE_ROW_H);
    (avail / ACTIVE_ROW_H).floor().max(1.0) as usize
}

/// Total pages for `items` with `per_page` rows per page (at least 1).
pub fn page_count(items: usize, per_page: usize) -> usize {
    items.max(1).div_ceil(per_page.max(1)).max(1)
}

/// Clamp a page index into `0..pages`.
pub fn clamp_page(page: usize, pages: usize) -> usize { page.min(pages.saturating_sub(1)) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quests::{ChapterState, QuestPlayerState, OverworldStory, chapter_progress_list};

    fn story_from_file() -> OverworldStory {
        ron::from_str(include_str!("../../assets/common/quests/overworld.ron"))
            .expect("overworld story data must parse")
    }

    /// The 12 chapter rows as the journal shows them for a fresh player
    /// (all chapters locked except chapter 1, worst-case reason text).
    fn fresh_chapter_rows(story: &OverworldStory) -> Vec<ChapterRow> {
        let state = QuestPlayerState::default();
        chapter_progress_list(story, &state)
            .into_iter()
            .map(|chapter| {
                let status = match chapter.state {
                    ChapterState::Locked => format!("Locked: {}", chapter.reason),
                    ChapterState::Open => "Open".to_owned(),
                    ChapterState::InProgress => "In progress".to_owned(),
                    ChapterState::Done => "Done".to_owned(),
                };
                ChapterRow {
                    title: format!(
                        "Chapter {}: {} ({}/{})",
                        chapter.number, chapter.name, chapter.done, chapter.total
                    ),
                    detail: status,
                }
            })
            .collect()
    }

    #[test]
    fn twelve_chapter_list_fits_at_1280x720_and_720x1600() {
        let story = story_from_file();
        let rows = fresh_chapter_rows(&story);
        assert_eq!(rows.len(), 12, "the journal must list all 12 chapters");
        for (window_w, window_h) in [(1280.0, 720.0), (720.0, 1600.0)] {
            let layout = chapter_list_layout(window_w, window_h, &rows, CHAPTER_BUTTON_W);
            assert_eq!(layout.rows.len(), 12);
            assert!(
                layout.fits,
                "chapter list does not fit at {window_w}x{window_h}: used {} of {}",
                layout.used_h, layout.limit_h
            );
            // Every row must be fully inside the panel and above the footer.
            for (index, row) in layout.rows.iter().enumerate() {
                assert!(row.y >= CONTENT_TOP - 0.01, "row {index} overlaps the tabs");
                assert!(
                    row.y + row.h <= layout.limit_h + 0.01,
                    "row {index} is cut at {window_w}x{window_h}"
                );
                assert!(
                    row.x + row.w <= layout.panel.w + 0.01,
                    "row {index} is too wide at {window_w}x{window_h}"
                );
                if index > 0 {
                    assert!(
                        layout.rows[index - 1].y + layout.rows[index - 1].h <= row.y + 0.01,
                        "row {index} overlaps the row above it"
                    );
                }
            }
            assert!(layout.panel.x >= 0.0 && layout.panel.y >= 0.0);
            assert!(layout.panel.x + layout.panel.w <= window_w + 0.01);
            assert!(layout.panel.y + layout.panel.h <= window_h + 0.01);
        }
    }

    #[test]
    fn opened_eight_quest_chapter_fits_at_both_sizes() {
        let story = story_from_file();
        let chapter = story.chapter(1).expect("chapter 1 exists");
        let quests = story.chapter_quests(1);
        assert!(quests.len() >= 6 && quests.len() <= 8);
        let lines = quests
            .iter()
            .map(|quest| format!("{} (giver: {})", quest.name, story.giver_name(&quest.giver)))
            .collect::<Vec<_>>();
        for (window_w, window_h) in [(1280.0, 720.0), (720.0, 1600.0)] {
            let layout =
                chapter_detail_layout(window_w, window_h, &chapter.summary, &lines, CHAPTER_BUTTON_W);
            assert!(
                layout.fits,
                "opened chapter does not fit at {window_w}x{window_h}: used {} of {}",
                layout.used_h, layout.limit_h
            );
            for row in &layout.rows {
                assert!(row.y + row.h <= layout.limit_h + 0.01);
            }
        }
    }

    #[test]
    fn active_rows_and_pages_are_bounded() {
        let panel_720 = panel_rect(1280.0, 720.0);
        let panel_1600 = panel_rect(720.0, 1600.0);
        assert!(active_rows_that_fit(panel_720.h) >= 6);
        assert!(active_rows_that_fit(panel_1600.h) >= 6);
        assert_eq!(page_count(0, 8), 1);
        assert_eq!(page_count(9, 8), 2);
        assert_eq!(clamp_page(5, 2), 1);
    }
}
