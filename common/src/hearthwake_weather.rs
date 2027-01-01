//! Hearthwake Reach weather, seasons and realm-only hazards.
//!
//! Hearthwake does not use the overworld Clear/Cloudy/Rain/Storm cycle. It has
//! four hearth seasons and four realm weather kinds. Two hazards are exclusive
//! to Hearthwake: Ember Drift (burning ash in Emberwake and Highsun) and
//! Hearth Frost (a biting mist in Longnight that slows and stings.

use crate::weather::Weather;
use serde::{Deserialize, Serialize};
use vek::Vec2;

pub const DAYS_PER_SEASON: u64 = 8;
pub const DAYS_PER_YEAR: u64 = DAYS_PER_SEASON * 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HearthSeason {
    Emberwake,
    Highsun,
    Harvestfall,
    Longnight,
}

impl HearthSeason {
    pub const ALL: [Self; 4] = [
        Self::Emberwake,
        Self::Highsun,
        Self::Harvestfall,
        Self::Longnight,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Emberwake => "emberwake",
            Self::Highsun => "highsun",
            Self::Harvestfall => "harvestfall",
            Self::Longnight => "longnight",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Emberwake => "Emberwake",
            Self::Highsun => "Highsun",
            Self::Harvestfall => "Harvestfall",
            Self::Longnight => "Longnight",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Emberwake => Self::Highsun,
            Self::Highsun => Self::Harvestfall,
            Self::Harvestfall => Self::Longnight,
            Self::Longnight => Self::Emberwake,
        }
    }
}

/// Day number (1-based or 0-based) to Hearthwake season.
pub fn hearth_season_for_day(day: u64) -> HearthSeason {
    match (day / DAYS_PER_SEASON) % 4 {
        0 => HearthSeason::Emberwake,
        1 => HearthSeason::Highsun,
        2 => HearthSeason::Harvestfall,
        _ => HearthSeason::Longnight,
    }
}

pub fn day_in_season(day: u64) -> u64 { day % DAYS_PER_SEASON + 1 }

/// Realm weather kinds. Never the overworld Clear/Cloudy/Rain/Storm kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HearthWeatherKind {
    /// Warm golden haze with drifting sparks.
    EmberHaze,
    /// Dark ash squall with hot wind.
    AshenSquall,
    /// Bright warm rain over the fields.
    Sunshower,
    /// Cold hearth mist with pale drifting frost.
    HearthMist,
}

impl HearthWeatherKind {
    pub fn id(self) -> &'static str {
        match self {
            Self::EmberHaze => "ember_haze",
            Self::AshenSquall => "ashen_squall",
            Self::Sunshower => "sunshower",
            Self::HearthMist => "hearth_mist",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::EmberHaze => "Ember Haze",
            Self::AshenSquall => "Ashen Squall",
            Self::Sunshower => "Sunshower",
            Self::HearthMist => "Hearth Mist",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HearthWeather {
    pub kind: HearthWeatherKind,
    pub season: HearthSeason,
    pub cloud: f32,
    pub rain: f32,
    pub wind: f32,
    pub ashfall: f32,
    pub ember_drift: f32,
    pub temperature_c: f32,
}

impl HearthWeather {
    /// Convert to the base weather values sent to clients, so the existing
    /// cloud/rain/wind renderer still runs, while Hearthwake particles and
    /// colours use the Hearthwake fields above.
    pub fn base_weather(self) -> Weather {
        Weather::new(
            self.cloud,
            self.rain,
            Vec2::new(self.wind, self.wind * 0.35),
        )
    }

    pub fn hazards(self) -> Vec<HearthHazard> {
        let mut out = Vec::new();
        if self.ember_drift >= 0.45 {
            out.push(HearthHazard::EmberDrift);
        }
        if self.kind == HearthWeatherKind::HearthMist && self.season == HearthSeason::Longnight {
            out.push(HearthHazard::HearthFrost);
        }
        out
    }
}

/// Realm-only hazards.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HearthHazard {
    /// Hot ash and embers drift through the air. Burns exposed players.
    EmberDrift,
    /// Freezing mist in Longnight. Slows movement and stings.
    HearthFrost,
}

impl HearthHazard {
    pub fn id(self) -> &'static str {
        match self {
            Self::EmberDrift => "ember_drift",
            Self::HearthFrost => "hearth_frost",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::EmberDrift => "Ember Drift",
            Self::HearthFrost => "Hearth Frost",
        }
    }

    /// Damage per second to an unsheltered player.
    pub fn damage_per_second(self) -> f32 {
        match self {
            Self::EmberDrift => 2.0,
            Self::HearthFrost => 1.0,
        }
    }

    /// Movement speed multiplier while exposed.
    pub fn move_multiplier(self) -> f32 {
        match self {
            Self::EmberDrift => 0.95,
            Self::HearthFrost => 0.85,
        }
    }

    pub fn notice(self) -> &'static str {
        match self {
            Self::EmberDrift => "Ember Drift: hot ash burns in the open. Find shelter.",
            Self::HearthFrost => "Hearth Frost: freezing mist slows the unwary. Stay by a hearth.",
        }
    }
}

/// Hazards only apply inside Hearthwake Reach.
pub fn hazards_apply_in(realm_id: &str, weather: HearthWeather) -> Vec<HearthHazard> {
    if realm_id == "hearthwake_reach" {
        weather.hazards()
    } else {
        Vec::new()
    }
}

/// Deterministic daily Hearthwake weather from day number, season and pattern.
pub fn hearthwake_weather_for_day(day: u64, pattern: u64) -> HearthWeather {
    let season = hearth_season_for_day(day);
    let in_season = day_in_season(day);
    let roll = (day.wrapping_mul(7) + pattern.wrapping_mul(13) + in_season * 3) % 12;
    let kind = match season {
        HearthSeason::Emberwake => match roll {
            0..=4 => HearthWeatherKind::EmberHaze,
            5..=8 => HearthWeatherKind::AshenSquall,
            _ => HearthWeatherKind::Sunshower,
        },
        HearthSeason::Highsun => match roll {
            0..=6 => HearthWeatherKind::Sunshower,
            7..=9 => HearthWeatherKind::EmberHaze,
            _ => HearthWeatherKind::AshenSquall,
        },
        HearthSeason::Harvestfall => match roll {
            0..=5 => HearthWeatherKind::Sunshower,
            6..=8 => HearthWeatherKind::HearthMist,
            _ => HearthWeatherKind::EmberHaze,
        },
        HearthSeason::Longnight => match roll {
            0..=6 => HearthWeatherKind::HearthMist,
            _ => HearthWeatherKind::AshenSquall,
        },
    };
    let (cloud, rain, wind, ashfall, ember_drift, temperature_c) = match kind {
        HearthWeatherKind::EmberHaze => (0.35, 0.0, 14.0, 0.55, if season == HearthSeason::Highsun { 0.7 } else { 0.5 }, 26.0),
        HearthWeatherKind::AshenSquall => (0.9, 0.15, 32.0, 0.95, 0.35, 18.0),
        HearthWeatherKind::Sunshower => (0.45, 0.55, 10.0, 0.05, 0.0, 21.0),
        HearthWeatherKind::HearthMist => (0.7, 0.1, 8.0, 0.2, 0.0, -4.0),
    };
    HearthWeather {
        kind,
        season,
        cloud,
        rain,
        wind,
        ashfall,
        ember_drift,
        temperature_c,
    }
}

pub fn weather_label(weather: HearthWeather) -> String {
    format!("{} ({})", weather.kind.label(), weather.season.label())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::WeatherKind;
    use std::collections::HashSet;

    #[test]
    fn hearthwake_seasons_and_weather_differ_from_overworld() {
        assert_eq!(HearthSeason::ALL.len(), 4);
        assert_eq!(hearth_season_for_day(0), HearthSeason::Emberwake);
        assert_eq!(hearth_season_for_day(DAYS_PER_SEASON), HearthSeason::Highsun);
        assert_eq!(hearth_season_for_day(DAYS_PER_SEASON * 2), HearthSeason::Harvestfall);
        assert_eq!(hearth_season_for_day(DAYS_PER_SEASON * 3), HearthSeason::Longnight);
        assert_eq!(hearth_season_for_day(DAYS_PER_YEAR), HearthSeason::Emberwake);
        let mut kinds = HashSet::new();
        for day in 0..DAYS_PER_YEAR * 2 {
            let weather = hearthwake_weather_for_day(day, 0);
            assert_eq!(weather.season, hearth_season_for_day(day));
            assert!(weather.cloud >= 0.0 && weather.cloud <= 1.0);
            assert!(weather.rain >= 0.0 && weather.rain <= 1.0);
            kinds.insert(weather.kind);
            // The overworld kinds are still different names; Hearthwake keeps
            // its own kind even when its base weather is calm or stormy.
            let base = weather.base_weather().get_kind();
            assert!(matches!(base, WeatherKind::Clear | WeatherKind::Cloudy | WeatherKind::Rain | WeatherKind::Storm));
        }
        assert!(kinds.len() >= 3, "hearthwake should have varied weather");
        assert!(kinds.contains(&HearthWeatherKind::HearthMist));
        assert_ne!("ember_haze", WeatherKind::Clear.to_string().to_lowercase().replace(' ', "_"));
    }

    #[test]
    fn realm_only_hazards_occur_in_hearthwake() {
        let ember = HearthWeather {
            kind: HearthWeatherKind::EmberHaze,
            season: HearthSeason::Highsun,
            cloud: 0.3,
            rain: 0.0,
            wind: 14.0,
            ashfall: 0.6,
            ember_drift: 0.7,
            temperature_c: 26.0,
        };
        let hazards = hazards_apply_in("hearthwake_reach", ember);
        assert!(hazards.contains(&HearthHazard::EmberDrift));
        assert!(hazards_apply_in("overworld", ember).is_empty());
        assert!(hazards_apply_in("cinderfall_marches", ember).is_empty());
        assert!(HearthHazard::EmberDrift.damage_per_second() > 0.0);
        let frost = HearthWeather {
            kind: HearthWeatherKind::HearthMist,
            season: HearthSeason::Longnight,
            cloud: 0.7,
            rain: 0.1,
            wind: 8.0,
            ashfall: 0.2,
            ember_drift: 0.0,
            temperature_c: -4.0,
        };
        assert_eq!(hazards_apply_in("hearthwake_reach", frost), vec![HearthHazard::HearthFrost]);
        assert!(HearthHazard::HearthFrost.move_multiplier() < 1.0);
        assert!(!HearthHazard::HearthFrost.notice().is_empty());
    }
}
