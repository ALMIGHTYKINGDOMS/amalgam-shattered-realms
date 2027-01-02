//! Overworld UI pages: opening story intro, settings page, keybinds page,
//! inventory hub and page background art.
//!
//! The logic in this module is plain data so it can be tested without a
//! renderer. Each page owns its own state rules and layout checks.

pub mod art;
pub mod char_creation;
pub mod intro;
pub mod inventory_hub;
pub mod intro_state;
pub mod keybinds_page;
pub mod main_menu;
pub mod map_page;
pub mod mods_page;
pub mod page_frame;
pub mod settings_page;

/// Text page metrics at the smallest PC target size.
pub const MIN_PAGE_WIDTH: f64 = 1280.0;
pub const MIN_PAGE_HEIGHT: f64 = 720.0;

/// Amber accent used for headings and active marks.
pub const AMBER: [f32; 4] = [0.95, 0.74, 0.41, 1.0];
/// Teal accent used for progress and secondary marks.
pub const TEAL: [f32; 4] = [0.18, 0.85, 0.78, 1.0];
/// Warm bone text color.
pub const BONE: [f32; 4] = [0.96, 0.94, 0.89, 1.0];
/// Midnight ink page fill.
pub const INK: [f32; 4] = [0.03, 0.07, 0.11, 1.0];
/// Dim ink for fallback backgrounds.
pub const INK_DEEP: [f32; 4] = [0.016, 0.04, 0.07, 1.0];

/// Clamp a pixel width into the readable text column at a PC size.
pub fn text_column_width(page_width: f64, horizontal_margin: f64) -> f64 {
    (page_width - horizontal_margin * 2.0).clamp(480.0, 980.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_column_stays_inside_smallest_pc_window() {
        let width = text_column_width(MIN_PAGE_WIDTH, 80.0);
        assert!(width >= 480.0);
        assert!(width <= MIN_PAGE_WIDTH - 160.0);
        assert!(text_column_width(1920.0, 80.0) <= 980.0);
    }

    #[test]
    fn geometry_and_wrapping_at_1280x720_and_720x1600() {
        use crate::overworld_pages::{
            intro::{VIDEO_FRAMES, VIDEO_HEIGHT, VIDEO_WIDTH, frame_file_name, wrap_text},
            settings_page,
        };
        use crate::settings::Settings;
        for (w, h) in [(1280.0_f64, 720.0_f64), (720.0_f64, 1600.0_f64)] {
            // Text column fits inside the page and inside the minimum 480px.
            let col = text_column_width(w, 40.0);
            assert!(col >= 480.0 && col <= w - 80.0, "column {col} at {w}x{h}");
            // Settings frame and rows fit the window width.
            let frame_w = 1180.0_f64.min(w - 16.0);
            assert!(frame_w <= w);
            let content_w = frame_w - 244.0;
            assert!(content_w >= 420.0, "settings content {content_w} at {w}x{h}");
            let row_w = 780.0_f64.min(content_w);
            assert!(row_w >= 400.0);
            // Labels wrap to at most 34 chars on tall narrow and 64 on PC.
            let max_chars = if w < 900.0 { 34 } else { 64 };
            for line in wrap_text("The Amalgam shone over every realm, and all its peoples lived as one.", max_chars) {
                assert!(
                    line.chars().count() <= max_chars || !line.contains(' '),
                    "line too long at {w}x{h}: {line:?}"
                );
            }
            // The intro film is 16:9 and its frame names cover the whole 41 s.
            assert_eq!(VIDEO_WIDTH * 9, VIDEO_HEIGHT * 16);
            assert_eq!(VIDEO_FRAMES, 984);
            let last = frame_file_name(VIDEO_FRAMES - 1);
            assert_eq!(last, "f_00983.jpg");
            assert!(frame_file_name(0).ends_with("00000.jpg"));
            // All 38 setting rows are visible in pages of 12 rows with 720
            // height using 31px rows.
            let rows_per_tab = 12usize;
            let rows_height = rows_per_tab as f64 * 31.0;
            assert!(rows_height <= h - 80.0, "rows {rows_height} too tall at {h}");
            assert_eq!(settings_page::all_rows(&Settings::default()).len(), 38);
        }
    }

    #[test]
    fn palette_matches_amalgam_amber_and_teal() {
        assert!(AMBER[0] > AMBER[2]);
        assert!(TEAL[1] > TEAL[0]);
        assert!(BONE[0] > 0.9);
        assert!(INK[2] > INK[0]);
    }
}
