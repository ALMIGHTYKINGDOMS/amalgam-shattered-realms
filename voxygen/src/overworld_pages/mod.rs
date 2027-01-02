//! Overworld UI pages: opening story intro, settings page, keybinds page,
//! inventory hub and page background art.
//!
//! The logic in this module is plain data so it can be tested without a
//! renderer. Each page owns its own state rules and layout checks.

pub mod art;
pub mod intro;
pub mod inventory_hub;
pub mod intro_state;
pub mod keybinds_page;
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
    fn palette_matches_amalgam_amber_and_teal() {
        assert!(AMBER[0] > AMBER[2]);
        assert!(TEAL[1] > TEAL[0]);
        assert!(BONE[0] > 0.9);
        assert!(INK[2] > INK[0]);
    }
}
