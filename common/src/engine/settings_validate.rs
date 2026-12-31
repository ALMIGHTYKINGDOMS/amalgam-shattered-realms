//! Settings file validation. Bad values fall back to the default instead of
//! crashing or making the game unusable.

/// Collects fixes applied while validating.
#[derive(Clone, Debug, Default)]
pub struct ValidationReport {
    pub fixes: Vec<String>,
}

impl ValidationReport {
    pub fn ok(&self) -> bool { self.fixes.is_empty() }

    fn note(&mut self, field: &str, value: String, default: String) {
        self.fixes
            .push(format!("{field}: {value} is not valid, using {default}"));
    }
}

/// Fix a float to the given range. NaN and infinities fall back to `default`.
pub fn valid_f32(
    field: &str,
    value: f32,
    min: f32,
    max: f32,
    default: f32,
    report: &mut ValidationReport,
) -> f32 {
    if !value.is_finite() || value < min || value > max {
        report.note(field, format!("{value}"), format!("{default}"));
        default
    } else {
        value
    }
}

/// Fix an integer to the given range.
pub fn valid_u32(
    field: &str,
    value: u32,
    min: u32,
    max: u32,
    default: u32,
    report: &mut ValidationReport,
) -> u32 {
    if value < min || value > max {
        report.note(field, format!("{value}"), format!("{default}"));
        default
    } else {
        value
    }
}

/// Fix an integer with signed bounds.
pub fn valid_i32(
    field: &str,
    value: i32,
    min: i32,
    max: i32,
    default: i32,
    report: &mut ValidationReport,
) -> i32 {
    if value < min || value > max {
        report.note(field, format!("{value}"), format!("{default}"));
        default
    } else {
        value
    }
}

/// Clamp a float into a range (for values where clamping is better than a
/// full reset).
pub fn clamp_f32(
    field: &str,
    value: f32,
    min: f32,
    max: f32,
    default: f32,
    report: &mut ValidationReport,
) -> f32 {
    if !value.is_finite() {
        report.note(field, format!("{value}"), format!("{default}"));
        return default;
    }
    if value < min {
        report.note(field, format!("{value}"), format!("{min}"));
        min
    } else if value > max {
        report.note(field, format!("{value}"), format!("{max}"));
        max
    } else {
        value
    }
}

/// A key assigned to no more than one action. Returns the first duplicate.
pub fn find_duplicate<T: Eq + std::hash::Hash + Clone>(items: &[T]) -> Option<T> {
    let mut seen = std::collections::HashSet::new();
    for item in items {
        if !seen.insert(item.clone()) {
            return Some(item.clone());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    struct DemoSettings {
        gamma: f32,
        fov: u16,
        terrain_distance: u32,
        volume: f32,
        ui_scale: f32,
    }

    impl Default for DemoSettings {
        fn default() -> Self {
            Self {
                gamma: 1.0,
                fov: 70,
                terrain_distance: 10,
                volume: 0.8,
                ui_scale: 1.0,
            }
        }
    }

    impl DemoSettings {
        fn validate(&mut self, report: &mut ValidationReport) {
            let d = Self::default();
            self.gamma = valid_f32("graphics.gamma", self.gamma, 0.5, 2.0, d.gamma, report);
            self.fov = valid_u32(
                "graphics.fov",
                u32::from(self.fov),
                30,
                120,
                u32::from(d.fov),
                report,
            ) as u16;
            self.terrain_distance = valid_u32(
                "graphics.terrain_view_distance",
                self.terrain_distance,
                1,
                32,
                d.terrain_distance,
                report,
            );
            self.volume = clamp_f32("audio.volume", self.volume, 0.0, 1.0, d.volume, report);
            self.ui_scale = clamp_f32("interface.ui_scale", self.ui_scale, 0.5, 2.0, d.ui_scale, report);
        }
    }

    #[test]
    fn good_settings_are_unchanged() {
        let mut s = DemoSettings {
            gamma: 1.4,
            fov: 90,
            terrain_distance: 16,
            volume: 0.5,
            ui_scale: 1.25,
        };
        let original = s.clone();
        let mut report = ValidationReport::default();
        s.validate(&mut report);
        assert_eq!(s, original);
        assert!(report.ok());
    }

    #[test]
    fn bad_values_fall_back_to_defaults() {
        let mut s = DemoSettings {
            gamma: f32::NAN,
            fov: 500,
            terrain_distance: 0,
            volume: 7.0,
            ui_scale: -3.0,
        };
        let mut report = ValidationReport::default();
        s.validate(&mut report);
        let d = DemoSettings::default();
        assert_eq!(s.gamma, d.gamma);
        assert_eq!(s.fov, d.fov);
        assert_eq!(s.terrain_distance, d.terrain_distance);
        // Clamped values go to the allowed limit, not the default.
        assert_eq!(s.volume, 1.0);
        assert_eq!(s.ui_scale, 0.5);
        assert_eq!(report.fixes.len(), 5);
        assert!(report.fixes.iter().any(|f| f.contains("graphics.gamma")));
    }

    #[test]
    fn infinity_and_negative_values_are_safe() {
        let mut report = ValidationReport::default();
        assert_eq!(
            valid_f32("x", f32::INFINITY, 0.0, 1.0, 0.5, &mut report),
            0.5
        );
        assert_eq!(
            valid_f32("y", f32::NEG_INFINITY, 0.0, 1.0, 0.25, &mut report),
            0.25
        );
        assert_eq!(report.fixes.len(), 2);
    }

    #[test]
    fn duplicate_bindings_are_found() {
        assert_eq!(find_duplicate(&["w", "a", "s", "w"]), Some("w"));
        assert_eq!(find_duplicate(&["w", "a", "s"]), None::<&str>);
    }
}
