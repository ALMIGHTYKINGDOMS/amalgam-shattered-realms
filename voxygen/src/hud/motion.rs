//! Short panel motion that can be turned off with the "reduce motion" setting.
//!
//! All timing is plain data so the motion settings can be tested without a
//! renderer.

use conrod_core::Color;

/// Length of the open animation in seconds.
pub const PANEL_OPEN_SECONDS: f32 = 0.16;
/// Length of the close animation in seconds.
pub const PANEL_CLOSE_SECONDS: f32 = 0.12;
/// Length of the pinned strip fade in seconds.
pub const PIN_FADE_SECONDS: f32 = 0.12;
/// Pixels a panel slides in from below when it opens.
pub const PANEL_SLIDE_PIXELS: f32 = 12.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MotionSettings {
    pub reduce_motion: bool,
}

impl MotionSettings {
    pub fn new(reduce_motion: bool) -> Self { Self { reduce_motion } }

    /// True when animations should run.
    pub fn animations_enabled(self) -> bool { !self.reduce_motion }
}

/// Smooth ease-out curve from 0 to 1.
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t)
}

/// Open and close progress of one panel.
#[derive(Clone, Debug, Default)]
pub struct PanelMotion {
    open: bool,
    progress: f32,
}

impl PanelMotion {
    pub fn new() -> Self { Self::default() }

    /// Advance the motion. With reduce motion on, the panel jumps to its end
    /// state in one step.
    pub fn update(&mut self, dt: f32, open: bool, reduce_motion: bool) {
        self.open = open;
        if reduce_motion {
            self.progress = if open { 1.0 } else { 0.0 };
            return;
        }
        let dt = dt.max(0.0);
        if open {
            self.progress = (self.progress + dt / PANEL_OPEN_SECONDS).min(1.0);
        } else {
            self.progress = (self.progress - dt / PANEL_CLOSE_SECONDS).max(0.0);
        }
    }

    pub fn progress(&self) -> f32 { self.progress }

    /// True while the panel is open or still fading out.
    pub fn is_visible(&self) -> bool { self.open || self.progress > 0.0 }

    /// Opacity of the panel, 0..1.
    pub fn alpha(&self) -> f32 { ease_out(self.progress) }

    /// Slide offset in pixels, 0 when fully open.
    pub fn slide_y(&self) -> f64 {
        ((1.0 - ease_out(self.progress)) * PANEL_SLIDE_PIXELS) as f64
    }
}

/// Move a fade value toward a target. With reduce motion on, the fade jumps
/// straight to the target.
pub fn fade_step(current: f32, target: f32, dt: f32, reduce_motion: bool, seconds: f32) -> f32 {
    if reduce_motion || seconds <= 0.0 {
        return target;
    }
    let step = dt.max(0.0) / seconds;
    if current < target {
        (current + step).min(target)
    } else {
        (current - step).max(target)
    }
}

/// Apply an alpha value to a conrod color.
pub fn with_alpha(color: Color, alpha: f32) -> Color {
    match color {
        Color::Rgba(r, g, b, _) => Color::Rgba(r, g, b, alpha.clamp(0.0, 1.0)),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_motion_setting_is_enabled() {
        let settings = MotionSettings::default();
        assert!(!settings.reduce_motion);
        assert!(settings.animations_enabled());
        assert!(!MotionSettings::new(true).animations_enabled());
    }

    #[test]
    fn panel_motion_opens_and_closes_over_time() {
        let mut motion = PanelMotion::default();
        assert!(!motion.is_visible());
        motion.update(0.08, true, false);
        assert!(motion.progress() > 0.0 && motion.progress() < 1.0);
        assert!(motion.is_visible());
        motion.update(PANEL_OPEN_SECONDS, true, false);
        assert_eq!(motion.progress(), 1.0);
        assert_eq!(motion.alpha(), 1.0);
        assert_eq!(motion.slide_y(), 0.0);
        motion.update(PANEL_CLOSE_SECONDS, false, false);
        assert_eq!(motion.progress(), 0.0);
        assert!(!motion.is_visible());
        assert_eq!(motion.alpha(), 0.0);
        assert!(motion.slide_y() > 0.0);
    }

    #[test]
    fn reduce_motion_skips_animation() {
        let mut motion = PanelMotion::default();
        motion.update(0.001, true, true);
        assert_eq!(motion.progress(), 1.0);
        assert_eq!(motion.slide_y(), 0.0);
        motion.update(0.001, false, true);
        assert_eq!(motion.progress(), 0.0);
        assert!(!motion.is_visible());
    }

    #[test]
    fn fade_step_reaches_target_and_jumps_when_reduced() {
        let up = fade_step(0.0, 1.0, 0.06, false, 0.12);
        assert!((up - 0.5).abs() < 1e-5);
        assert_eq!(fade_step(0.5, 1.0, 1.0, false, 0.12), 1.0);
        let down = fade_step(1.0, 0.0, 0.06, false, 0.12);
        assert!((down - 0.5).abs() < 1e-5);
        assert_eq!(fade_step(0.0, 1.0, 0.001, true, 0.12), 1.0);
        assert_eq!(fade_step(1.0, 0.0, 0.001, true, 0.12), 0.0);
    }
}
