//! UI scale setting: clamp, window-relative default, and pixel conversion.

pub const MIN_UI_SCALE: f32 = 0.5;
pub const MAX_UI_SCALE: f32 = 2.0;
pub const DEFAULT_UI_SCALE: f32 = 1.0;
/// The window size the UI is designed for at scale 1.0.
pub const BASE_WINDOW: (f32, f32) = (1920.0, 1080.0);

/// Clamp a user setting. Bad values (NaN, zero, negative) become the default.
pub fn clamp_ui_scale(value: f32) -> f32 {
    if !value.is_finite() || value <= 0.0 {
        return DEFAULT_UI_SCALE;
    }
    value.clamp(MIN_UI_SCALE, MAX_UI_SCALE)
}

/// Read a UI scale percent (50..200) and return the scale factor.
pub fn ui_scale_from_percent(percent: u32) -> f32 {
    if percent == 0 {
        return DEFAULT_UI_SCALE;
    }
    clamp_ui_scale(percent as f32 / 100.0)
}

/// Scale for a window: the relative window scale multiplied by the user
/// setting, so a 4K screen keeps readable text.
pub fn effective_scale(window_w: f32, window_h: f32, user_scale: f32) -> f32 {
    if !window_w.is_finite() || !window_h.is_finite() || window_w <= 0.0 || window_h <= 0.0 {
        return clamp_ui_scale(user_scale);
    }
    let relative = (window_w / BASE_WINDOW.0).min(window_h / BASE_WINDOW.1);
    (relative * clamp_ui_scale(user_scale)).max(0.25)
}

/// Convert a design pixel value to physical pixels.
pub fn scale_px(design_px: f32, scale: f32) -> u32 {
    (design_px.max(0.0) * scale.max(0.0)).round() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_values_fall_back_to_default() {
        assert_eq!(clamp_ui_scale(f32::NAN), 1.0);
        assert_eq!(clamp_ui_scale(0.0), 1.0);
        assert_eq!(clamp_ui_scale(-2.0), 1.0);
        assert_eq!(clamp_ui_scale(100.0), MAX_UI_SCALE);
        assert_eq!(clamp_ui_scale(0.1), MIN_UI_SCALE);
        assert_eq!(clamp_ui_scale(1.5), 1.5);
    }

    #[test]
    fn percent_setting_maps_to_scale() {
        assert_eq!(ui_scale_from_percent(100), 1.0);
        assert_eq!(ui_scale_from_percent(150), 1.5);
        assert_eq!(ui_scale_from_percent(10), 0.5);
        assert_eq!(ui_scale_from_percent(500), 2.0);
        assert_eq!(ui_scale_from_percent(0), 1.0);
    }

    #[test]
    fn larger_window_gets_larger_scale() {
        let hd = effective_scale(1920.0, 1080.0, 1.0);
        let uhd = effective_scale(3840.0, 2160.0, 1.0);
        assert!((hd - 1.0).abs() < 1e-6);
        assert!((uhd - 2.0).abs() < 1e-6);
        let bigger_text = effective_scale(1920.0, 1080.0, 1.5);
        assert!((bigger_text - 1.5).abs() < 1e-6);
        // Invalid window size does not break.
        assert_eq!(effective_scale(0.0, 0.0, 1.25), 1.25);
    }

    #[test]
    fn pixels_scale_with_the_setting() {
        assert_eq!(scale_px(10.0, 1.0), 10);
        assert_eq!(scale_px(10.0, 1.5), 15);
        assert_eq!(scale_px(10.0, 2.0), 20);
        assert_eq!(scale_px(-5.0, 1.0), 0);
    }
}
