//! Per-biome weather forecast.
//!
//! The forecast is fully deterministic for a given world seed and day, so the
//! server and every headless test see the same weather for the same day. The
//! player reads it through the in-game forecast readout (chat command and HUD).

use std::fmt;

use serde::{Deserialize, Serialize};
use vek::Vec2;

use crate::{terrain::BiomeKind, weather::Weather};

/// Length of one in-game day in seconds of world time.
pub const SECONDS_PER_DAY: f64 = 86_400.0;

/// Deterministic random source (SplitMix64). Same seed always gives the same
/// sequence on every machine and platform.
#[derive(Clone, Copy, Debug)]
pub struct ForecastRng(u64);

impl ForecastRng {
    pub fn new(seed: u64) -> Self { Self(seed ^ 0x9E37_79B9_7F4A_7C15) }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_f32(&mut self) -> f32 { (self.next_u64() >> 40) as f32 / 16_777_216.0 }

    pub fn chance(&mut self, p: f32) -> bool { self.next_f32() < p }

    pub fn range(&mut self, lo: f32, hi: f32) -> f32 { lo + (hi - lo) * self.next_f32() }

    pub fn below(&mut self, n: u64) -> u64 { self.next_u64() % n.max(1) }
}

/// Mix a seed with a day and a salt so each day and each sub-roll is
/// independent but reproducible.
pub fn mix_seed(seed: u64, day: u32, salt: u64) -> u64 {
    let mut rng = ForecastRng::new(
        seed ^ (day as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ salt.wrapping_mul(0xD1B5_4A32_D192_ED03),
    );
    rng.next_u64()
}

/// Weather condition for a place and day. This extends the sky weather
/// (`WeatherKind`) with the Amalgam living-land conditions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WeatherCondition {
    Clear,
    Cloudy,
    Rain,
    Storm,
    Blizzard,
    FogBank,
    HeatWave,
    DustStorm,
    AshFall,
}

impl WeatherCondition {
    pub fn name(self) -> &'static str {
        match self {
            WeatherCondition::Clear => "Clear",
            WeatherCondition::Cloudy => "Cloudy",
            WeatherCondition::Rain => "Rain",
            WeatherCondition::Storm => "Thunderstorm",
            WeatherCondition::Blizzard => "Blizzard",
            WeatherCondition::FogBank => "Fog Bank",
            WeatherCondition::HeatWave => "Heat Wave",
            WeatherCondition::DustStorm => "Dust Storm",
            WeatherCondition::AshFall => "Ash Fall",
        }
    }

    /// True when the condition wets clothes and ground.
    pub fn is_wet(self) -> bool {
        matches!(
            self,
            WeatherCondition::Rain | WeatherCondition::Storm | WeatherCondition::Blizzard
        )
    }

    /// True when the condition has lightning strikes.
    pub fn has_lightning(self) -> bool { matches!(self, WeatherCondition::Storm) }

    /// True when the condition can start a wildfire in dry grass or trees.
    pub fn is_fire_weather(self) -> bool {
        matches!(
            self,
            WeatherCondition::HeatWave | WeatherCondition::DustStorm | WeatherCondition::Storm
        )
    }

    /// Dry, hot weather that drains water from creatures.
    pub fn is_hot(self) -> bool {
        matches!(self, WeatherCondition::HeatWave | WeatherCondition::DustStorm)
    }

    /// Snow building drifts.
    pub fn has_drift(self) -> bool { matches!(self, WeatherCondition::Blizzard) }

    /// Fog density between 0 and 1.
    pub fn fog_density(self) -> f32 {
        match self {
            WeatherCondition::FogBank => 0.85,
            WeatherCondition::Blizzard => 0.35,
            WeatherCondition::AshFall => 0.25,
            WeatherCondition::DustStorm => 0.45,
            WeatherCondition::Storm => 0.1,
            _ => 0.0,
        }
    }
}

impl fmt::Display for WeatherCondition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(self.name()) }
}

/// Warnings shown in the forecast for rare hazards.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HazardWarning {
    Tornado,
    Tsunami,
    Eruption,
    Wildfire,
}

impl fmt::Display for HazardWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HazardWarning::Tornado => write!(f, "Tornado possible"),
            HazardWarning::Tsunami => write!(f, "Tsunami watch: offshore quake"),
            HazardWarning::Eruption => write!(f, "Volcano eruption risk"),
            HazardWarning::Wildfire => write!(f, "Wildfire risk in dry grass"),
        }
    }
}

/// Climate profile of a place. Derived from the world biome and altitude.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Climate {
    pub biome: BiomeKind,
    /// Average daytime temperature in degrees Celsius at sea level.
    pub base_temp_c: f32,
    /// 0..1, how much moisture is in the air.
    pub humidity: f32,
    /// 0..1, how open the land is to wind.
    pub exposure: f32,
}

impl Climate {
    pub fn for_biome(biome: BiomeKind) -> Self {
        let (base_temp_c, humidity, exposure) = match biome {
            BiomeKind::Void => (15.0, 0.4, 0.4),
            BiomeKind::Lake => (17.0, 0.85, 0.6),
            BiomeKind::Grassland => (18.0, 0.55, 0.9),
            BiomeKind::Ocean => (16.0, 0.95, 0.8),
            BiomeKind::Mountain => (6.0, 0.5, 0.7),
            BiomeKind::Snowland => (-8.0, 0.6, 0.8),
            BiomeKind::Desert => (34.0, 0.12, 0.6),
            BiomeKind::Swamp => (22.0, 0.95, 0.35),
            BiomeKind::Jungle => (28.0, 0.9, 0.4),
            BiomeKind::Forest => (17.0, 0.65, 0.45),
            BiomeKind::Savannah => (28.0, 0.3, 0.75),
            BiomeKind::Taiga => (2.0, 0.55, 0.55),
            BiomeKind::Volcano => (42.0, 0.15, 0.5),
        };
        Self {
            biome,
            base_temp_c,
            humidity,
            exposure,
        }
    }

    pub fn with_altitude(mut self, altitude: f32) -> Self {
        // Roughly 0.6 degrees colder per 100 blocks up, never below -45 C.
        self.base_temp_c = (self.base_temp_c - altitude.max(0.0) * 0.006).max(-45.0);
        self
    }
}

fn condition_weights(biome: BiomeKind) -> &'static [(WeatherCondition, u32)] {
    use WeatherCondition::*;
    match biome {
        BiomeKind::Void => &[(Clear, 100)],
        BiomeKind::Lake | BiomeKind::Ocean => {
            &[(Clear, 15), (Cloudy, 20), (Rain, 30), (Storm, 20), (FogBank, 15)]
        },
        BiomeKind::Grassland => &[
            (Clear, 28),
            (Cloudy, 22),
            (Rain, 20),
            (Storm, 14),
            (HeatWave, 8),
            (DustStorm, 3),
            (FogBank, 5),
        ],
        BiomeKind::Mountain => &[
            (Clear, 25),
            (Cloudy, 22),
            (Blizzard, 25),
            (Storm, 15),
            (FogBank, 13),
        ],
        BiomeKind::Snowland => &[
            (Clear, 12),
            (Cloudy, 22),
            (Blizzard, 45),
            (Storm, 11),
            (FogBank, 10),
        ],
        BiomeKind::Desert => &[
            (Clear, 42),
            (Cloudy, 6),
            (HeatWave, 30),
            (DustStorm, 22),
        ],
        BiomeKind::Swamp => &[
            (Clear, 5),
            (Cloudy, 20),
            (Rain, 28),
            (Storm, 15),
            (FogBank, 32),
        ],
        BiomeKind::Jungle => &[
            (Clear, 5),
            (Cloudy, 15),
            (Rain, 40),
            (Storm, 25),
            (FogBank, 15),
        ],
        BiomeKind::Forest => &[
            (Clear, 20),
            (Cloudy, 28),
            (Rain, 24),
            (Storm, 12),
            (FogBank, 16),
        ],
        BiomeKind::Savannah => &[
            (Clear, 28),
            (Cloudy, 12),
            (Rain, 18),
            (Storm, 14),
            (HeatWave, 15),
            (DustStorm, 13),
        ],
        BiomeKind::Taiga => &[
            (Clear, 14),
            (Cloudy, 22),
            (Rain, 18),
            (Storm, 8),
            (Blizzard, 24),
            (FogBank, 14),
        ],
        BiomeKind::Volcano => &[
            (Clear, 25),
            (Cloudy, 25),
            (AshFall, 35),
            (Storm, 15),
        ],
    }
}

/// One day of weather for a place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ForecastEntry {
    pub day: u32,
    pub condition: WeatherCondition,
    /// Peak temperature for the day in degrees Celsius.
    pub temperature_c: f32,
    /// Average wind speed in blocks per second.
    pub wind_speed: f32,
    /// Wind direction (unit vector, plus an unused z component for the sky code).
    pub wind_dir: Vec2<f32>,
    pub cloud: f32,
    pub rain: f32,
    pub snow: f32,
    pub fog: f32,
    pub dust: f32,
    pub ash: f32,
    pub warnings: Vec<HazardWarning>,
}

impl ForecastEntry {
    /// Sky weather used by the existing weather grid, renderer and wind physics.
    pub fn to_weather(&self) -> Weather {
        let wind = self.wind_dir.normalized() * self.wind_speed;
        Weather {
            cloud: self.cloud,
            rain: self.rain,
            wind,
        }
    }

    /// Can a campfire or lightning start a wildfire today?
    pub fn fire_risk(&self) -> bool {
        self.warnings.iter().any(|w| matches!(w, HazardWarning::Wildfire))
            || (self.condition.is_fire_weather() && self.rain < 0.05 && self.temperature_c > 25.0)
    }

    pub fn has_warning(&self, warning: HazardWarning) -> bool { self.warnings.contains(&warning) }
}

/// Multi-day forecast a player can read.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Forecast {
    pub seed: u64,
    pub climate: Climate,
    pub start_day: u32,
    pub entries: Vec<ForecastEntry>,
}

impl Forecast {
    /// Build a deterministic forecast for a place for `days` days starting at
    /// `start_day`.
    pub fn for_place(
        seed: u64,
        start_day: u32,
        biome: BiomeKind,
        altitude: f32,
        days: usize,
    ) -> Self {
        let climate = Climate::for_biome(biome).with_altitude(altitude);
        let entries = (0..days.max(1))
            .map(|i| day_entry(seed, climate, start_day + i as u32))
            .collect();
        Self {
            seed,
            climate,
            start_day,
            entries,
        }
    }

    /// Build a forecast starting from the current world time in seconds.
    pub fn at_time(
        seed: u64,
        biome: BiomeKind,
        altitude: f32,
        time_of_day: f64,
        days: usize,
    ) -> Self {
        let day = day_of(time_of_day);
        Self::for_place(seed, day, biome, altitude, days)
    }

    /// Entry for the day that contains the given world time, adjusted by the
    /// offset from `start_day`.
    pub fn entry_at(&self, time_of_day: f64) -> Option<&ForecastEntry> {
        let day = day_of(time_of_day);
        self.entries.iter().find(|e| e.day == day).or_else(|| self.entries.first())
    }

    /// Player readable forecast lines. The first line is today.
    pub fn readout(&self, place: &str) -> Vec<String> {
        let mut lines = Vec::with_capacity(self.entries.len() + 1);
        lines.push(format!("Forecast for {place}:"));
        for (i, entry) in self.entries.iter().enumerate() {
            let when = if i == 0 { "today".to_owned() } else { format!("day {}", entry.day) };
            let mut line = format!(
                "  {}: {} {:.0}C, rain {:.0}%, wind {:.0} m/s",
                when,
                entry.condition,
                entry.temperature_c,
                entry.rain * 100.0,
                entry.wind_speed,
            );
            if entry.snow > 0.0 {
                line.push_str(&format!(", snow {:.0}%", entry.snow * 100.0));
            }
            for warning in &entry.warnings {
                line.push_str(&format!(" | {warning}"));
            }
            lines.push(line);
        }
        lines
    }
}

/// Day index for a world time in seconds.
pub fn day_of(time_of_day: f64) -> u32 { (time_of_day.max(0.0) / SECONDS_PER_DAY).floor() as u32 }

fn day_entry(seed: u64, climate: Climate, day: u32) -> ForecastEntry {
    let mut rng = ForecastRng::new(mix_seed(seed, day, 0xA11CE));
    let table = condition_weights(climate.biome);
    let total: u32 = table.iter().map(|(_, w)| *w).sum();
    let mut roll = (rng.below(total as u64)) as u32;
    let mut condition = table[0].0;
    for (kind, weight) in table {
        if roll < *weight {
            condition = *kind;
            break;
        }
        roll -= *weight;
    }

    let mut rng = ForecastRng::new(mix_seed(seed, day, 0xBEEF));
    let temp_swing = rng.range(-4.0, 4.0);
    let temperature_c = match condition {
        WeatherCondition::Blizzard => climate.base_temp_c.min(-2.0) + temp_swing.min(0.0),
        WeatherCondition::HeatWave => climate.base_temp_c.max(36.0) + temp_swing.max(0.0),
        WeatherCondition::Storm => climate.base_temp_c - 2.0 + temp_swing,
        _ => climate.base_temp_c + temp_swing,
    };
    let wind_speed = match condition {
        WeatherCondition::Storm => rng.range(26.0, 34.0),
        WeatherCondition::Blizzard => rng.range(18.0, 28.0),
        WeatherCondition::DustStorm => rng.range(16.0, 26.0),
        WeatherCondition::Rain => rng.range(6.0, 14.0),
        WeatherCondition::FogBank => rng.range(0.5, 3.0),
        WeatherCondition::Clear => rng.range(1.0, 6.0),
        _ => rng.range(3.0, 12.0),
    } * (0.6 + climate.exposure * 0.6);
    let angle = rng.range(0.0, std::f32::consts::TAU);
    let wind_dir = Vec2::new(angle.cos(), angle.sin());

    let (cloud, rain, snow, fog, dust, ash) = match condition {
        WeatherCondition::Clear => (rng.range(0.0, 0.15), 0.0, 0.0, 0.0, 0.0, 0.0),
        WeatherCondition::Cloudy => (rng.range(0.3, 0.9), 0.0, 0.0, 0.0, 0.0, 0.0),
        WeatherCondition::Rain => (rng.range(0.6, 1.0), rng.range(0.35, 0.9), 0.0, 0.0, 0.0, 0.0),
        WeatherCondition::Storm => (1.0, rng.range(0.7, 1.0), 0.0, 0.0, 0.0, 0.0),
        WeatherCondition::Blizzard => (1.0, 0.0, rng.range(0.7, 1.0), 0.3, 0.0, 0.0),
        WeatherCondition::FogBank => (rng.range(0.4, 0.8), 0.0, 0.0, rng.range(0.7, 1.0), 0.0, 0.0),
        WeatherCondition::HeatWave => (rng.range(0.0, 0.1), 0.0, 0.0, 0.0, 0.1, 0.0),
        WeatherCondition::DustStorm => (rng.range(0.5, 0.9), 0.0, 0.0, 0.0, rng.range(0.7, 1.0), 0.0),
        WeatherCondition::AshFall => (rng.range(0.6, 1.0), 0.0, 0.0, 0.1, 0.0, rng.range(0.5, 0.9)),
    };

    let mut warnings = Vec::new();
    let mut rng = ForecastRng::new(mix_seed(seed, day, 0xCAFE));
    match condition {
        WeatherCondition::Storm => {
            if climate.biome == BiomeKind::Grassland && rng.chance(0.12) {
                warnings.push(HazardWarning::Tornado);
            }
            if matches!(climate.biome, BiomeKind::Ocean | BiomeKind::Lake) && rng.chance(0.04) {
                warnings.push(HazardWarning::Tsunami);
            }
            if matches!(
                climate.biome,
                BiomeKind::Grassland | BiomeKind::Forest | BiomeKind::Savannah | BiomeKind::Jungle
            ) && rng.chance(0.2)
            {
                warnings.push(HazardWarning::Wildfire);
            }
        },
        WeatherCondition::HeatWave => {
            if matches!(
                climate.biome,
                BiomeKind::Grassland | BiomeKind::Forest | BiomeKind::Savannah | BiomeKind::Desert
            ) && rng.chance(0.35)
            {
                warnings.push(HazardWarning::Wildfire);
            }
        },
        WeatherCondition::AshFall => {
            if rng.chance(0.4) {
                warnings.push(HazardWarning::Eruption);
            }
        },
        _ => {},
    }
    if climate.biome == BiomeKind::Volcano && !warnings.contains(&HazardWarning::Eruption) {
        warnings.push(HazardWarning::Eruption);
    }

    ForecastEntry {
        day,
        condition,
        temperature_c,
        wind_speed,
        wind_dir,
        cloud,
        rain,
        snow,
        fog,
        dust,
        ash,
        warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forecast_is_deterministic_per_seed_and_day() {
        let a = Forecast::for_place(42, 7, BiomeKind::Grassland, 20.0, 10);
        let b = Forecast::for_place(42, 7, BiomeKind::Grassland, 20.0, 10);
        assert_eq!(a, b, "same seed and day must give the same forecast");
        assert_eq!(a.readout("Grassland"), b.readout("Grassland"));
    }

    #[test]
    fn forecast_changes_with_seed_and_biome() {
        let a = Forecast::for_place(42, 7, BiomeKind::Desert, 20.0, 30);
        let b = Forecast::for_place(43, 7, BiomeKind::Desert, 20.0, 30);
        let c = Forecast::for_place(42, 7, BiomeKind::Snowland, 20.0, 30);
        assert_ne!(a.entries, b.entries, "a different seed must change the weather");
        assert_ne!(a.entries, c.entries, "a different biome must change the weather");
        assert!(
            a.entries.iter().any(|e| matches!(e.condition, WeatherCondition::HeatWave | WeatherCondition::DustStorm)),
            "desert must see heat waves or dust storms"
        );
        assert!(
            c.entries.iter().any(|e| e.condition == WeatherCondition::Blizzard),
            "snowland must see blizzards"
        );
    }

    #[test]
    fn forecast_covers_every_condition_across_biomes() {
        use WeatherCondition::*;
        let mut seen = Vec::new();
        for biome in [
            BiomeKind::Grassland,
            BiomeKind::Snowland,
            BiomeKind::Desert,
            BiomeKind::Swamp,
            BiomeKind::Ocean,
            BiomeKind::Volcano,
        ] {
            let forecast = Forecast::for_place(9, 0, biome, 0.0, 200);
            for entry in forecast.entries {
                if !seen.contains(&entry.condition) {
                    seen.push(entry.condition);
                }
            }
        }
        for cond in [Clear, Cloudy, Rain, Storm, Blizzard, FogBank, HeatWave, DustStorm, AshFall] {
            assert!(seen.contains(&cond), "forecast never produced {cond:?}");
        }
    }

    #[test]
    fn forecast_weather_matches_sky_weather() {
        let forecast = Forecast::for_place(3, 1, BiomeKind::Grassland, 0.0, 1);
        let entry = &forecast.entries[0];
        let weather = entry.to_weather();
        assert_eq!(weather.cloud, entry.cloud);
        assert!((weather.wind.magnitude() - entry.wind_speed).abs() < 0.01);
        assert!(forecast.readout("Test").len() >= 2);
    }
}
