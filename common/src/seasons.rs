//! Round 8 seasons. Four seasons turn on the world clock. Each season has its
//! own ground and leaf look, two crops, its own festival, and its own day
//! length. Crops only grow in the season they belong to, so a season changes
//! what grows, not just the colour of the world.

use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// Days in one world year.
pub const DAYS_PER_YEAR: u32 = 40;
/// Days in one season.
pub const DAYS_PER_SEASON: u32 = 10;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

impl Season {
    pub const ALL: [Season; 4] = [
        Season::Spring,
        Season::Summer,
        Season::Autumn,
        Season::Winter,
    ];

    pub fn index(self) -> usize {
        match self {
            Season::Spring => 0,
            Season::Summer => 1,
            Season::Autumn => 2,
            Season::Winter => 3,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Season::Spring => "Spring",
            Season::Summer => "Summer",
            Season::Autumn => "Autumn",
            Season::Winter => "Winter",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SeasonCrop {
    pub id: String,
    pub name: String,
    pub texture: String,
    pub growth_days: u32,
    pub yield_item: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SeasonFestival {
    pub name: String,
    pub day_index: u32,
    pub banner_color: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SeasonDef {
    pub season: Season,
    pub name: String,
    pub ground_tint: [u8; 3],
    pub grass_tint: [u8; 3],
    pub leaf_tint: [u8; 3],
    pub ground_texture: String,
    pub leaf_texture: String,
    pub day_light_factor: f32,
    pub festival: SeasonFestival,
    pub crops: Vec<SeasonCrop>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SeasonTable {
    pub schema_version: u32,
    pub days_per_season: u32,
    pub base_day_minutes: f32,
    pub seasons: Vec<SeasonDef>,
}

const SEASON_DATA: &str = include_str!("../../assets/common/living_world/seasons.ron");

/// Loaded season data from `assets/common/living_world/seasons.ron`.
pub fn table() -> &'static SeasonTable {
    static TABLE: OnceLock<SeasonTable> = OnceLock::new();
    TABLE.get_or_init(|| ron::from_str(SEASON_DATA).expect("valid season data"))
}

impl SeasonTable {
    pub fn def(&self, season: Season) -> &SeasonDef {
        self.seasons
            .iter()
            .find(|def| def.season == season)
            .expect("every season has a definition")
    }

    /// Season of a world day. Day 0 starts the first spring.
    pub fn season_for_day(&self, day: u32) -> Season {
        let days = self.days_per_season.max(1);
        Season::ALL[((day / days) % 4) as usize]
    }

    /// Day index inside the current season, from 0 to days_per_season - 1.
    pub fn day_in_season(&self, day: u32) -> u32 {
        day % self.days_per_season.max(1)
    }

    /// Length of one full day in minutes for the given world day. Winter days
    /// are short and summer days are long.
    pub fn day_minutes(&self, day: u32) -> f32 {
        let def = self.def(self.season_for_day(day));
        self.base_day_minutes * def.day_light_factor
    }

    /// Festival of the current season, or None when today is not festival day.
    pub fn festival_today(&self, day: u32) -> Option<&SeasonFestival> {
        let def = self.def(self.season_for_day(day));
        (self.day_in_season(day) == def.festival.day_index).then_some(&def.festival)
    }

    pub fn is_festival_day(&self, day: u32) -> bool {
        self.festival_today(day).is_some()
    }

    pub fn crops_for(&self, season: Season) -> &[SeasonCrop] {
        &self.def(season).crops
    }

    /// How much growth a crop adds in one day in the given season. A crop only
    /// grows in its own season, with one growth point per day.
    pub fn crop_growth_per_day(&self, crop_season: Season, current: Season) -> f32 {
        if crop_season == current { 1.0 } else { 0.0 }
    }

    /// Advance one planted crop by the given number of days. Planting in the
    /// wrong season, or leaving the right season, stops growth.
    pub fn advance_crop(
        &self,
        crop: &SeasonCrop,
        crop_season: Season,
        current: Season,
        growth: f32,
        days: u32,
    ) -> f32 {
        if current != crop_season {
            return growth.clamp(0.0, crop.growth_days as f32);
        }
        let rate = self.crop_growth_per_day(crop_season, current);
        (growth + days as f32 * rate).clamp(0.0, crop.growth_days as f32)
    }
}

pub fn season_for_day(day: u32) -> Season {
    table().season_for_day(day)
}

pub fn day_minutes(day: u32) -> f32 {
    table().day_minutes(day)
}

pub fn festival_today(day: u32) -> Option<&'static SeasonFestival> {
    table().festival_today(day)
}

pub fn is_festival_day(day: u32) -> bool {
    table().is_festival_day(day)
}

pub fn crops_for(season: Season) -> &'static [SeasonCrop] {
    table().crops_for(season)
}

pub fn ground_tint(season: Season) -> [u8; 3] {
    table().def(season).ground_tint
}

pub fn leaf_tint(season: Season) -> [u8; 3] {
    table().def(season).leaf_tint
}
