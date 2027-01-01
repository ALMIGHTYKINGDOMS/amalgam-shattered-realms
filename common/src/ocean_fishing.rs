//! Ocean fishing as a system: catch tables by zone, depth and weather, nets
//! that catch while sailing, fish weight and trophy records, and cooking
//! recipe lookup for the catch.

use crate::fishing::{self, FishRarity, WaterKind};
use crate::ocean_weather::SeaWeather;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

const FISHING_RECIPES_RON: &str = include_str!("../../assets/common/fishing_recipes.ron");
const OCEAN_RECIPES_RON: &str = include_str!("../../assets/common/ocean_crafting_recipes.ron");

pub const TROPHY_WEIGHT_KG: f32 = 8.0;
pub const NET_CATCH_INTERVAL: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CatchContext {
    pub zone: &'static str,
    pub depth: f32,
    pub weather: SeaWeather,
    pub weather_intensity: f32,
    pub tide: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CatchEntry {
    pub item_id: String,
    pub species: String,
    pub weight: f32,
    pub rarity: FishRarity,
    pub deep_only: bool,
}

impl CatchEntry {
    pub fn total_weight(table: &[CatchEntry]) -> f32 {
        table.iter().map(|e| e.weight).sum()
    }
}

/// Catch table for a zone, depth and sea weather. Deep entries only appear at
/// trench depth. Storm and rain favour rare fish; clear weather favours common
/// fish; fog adds blind fish near deep water.
pub fn catch_table(ctx: CatchContext) -> Vec<CatchEntry> {
    let mut table: Vec<CatchEntry> = Vec::new();
    for def in fishing::all_fish().iter().filter(|f| f.water == WaterKind::Sea) {
        let rarity_w = match def.rarity {
            FishRarity::Common => 60.0,
            FishRarity::Uncommon => 28.0,
            FishRarity::Rare => 14.0,
            FishRarity::Epic => 4.0,
        };
        let weather_w = match ctx.weather {
            SeaWeather::Clear => match def.rarity {
                FishRarity::Common => 1.3,
                FishRarity::Uncommon => 1.0,
                FishRarity::Rare => 0.8,
                FishRarity::Epic => 0.6,
            },
            SeaWeather::Fog => match def.rarity {
                FishRarity::Common => 0.9,
                FishRarity::Uncommon => 1.1,
                FishRarity::Rare => 1.1,
                FishRarity::Epic => 0.9,
            },
            SeaWeather::Rain => match def.rarity {
                FishRarity::Common => 1.0,
                FishRarity::Uncommon => 1.1,
                FishRarity::Rare => 1.3,
                FishRarity::Epic => 1.2,
            },
            SeaWeather::Storm => match def.rarity {
                FishRarity::Common => 0.7,
                FishRarity::Uncommon => 0.9,
                FishRarity::Rare => 1.5,
                FishRarity::Epic => 2.2,
            },
        };
        let zone_w = match ctx.zone {
            "tropical_reef" => match def.id.as_str() {
                "coral_grouper" | "sea_sprat" => 1.8,
                "storm_marlin" => 0.6,
                _ => 1.0,
            },
            "polar" => match def.id.as_str() {
                "blue_mackerel" | "sea_sprat" => 1.5,
                "storm_marlin" => 0.4,
                _ => 1.0,
            },
            "deep" => match def.id.as_str() {
                "coral_grouper" | "storm_marlin" => 1.5,
                "sea_sprat" => 0.5,
                _ => 1.0,
            },
            _ => 1.0,
        };
        table.push(CatchEntry {
            item_id: fishing::fish_item_id(&def.id, false),
            species: def.id.clone(),
            weight: rarity_w * weather_w * zone_w,
            rarity: def.rarity,
            deep_only: false,
        });
    }
    // Extra depth-tier species. Each tier opens more fish as water deepens.
    for (species, item, min_depth, rarity) in crate::ocean_round7::DEPTH_EXTRA_SPECIES {
        if ctx.depth >= min_depth {
            let rarity = match rarity {
                "uncommon" => FishRarity::Uncommon,
                "rare" => FishRarity::Rare,
                _ => FishRarity::Common,
            };
            table.push(CatchEntry {
                item_id: item.to_owned(),
                species: species.to_owned(),
                weight: 10.0 * crate::ocean_round7::storm_fish_weight(rarity, ctx.weather, 0.8),
                rarity,
                deep_only: min_depth >= 12.0,
            });
        }
    }
    if ctx.depth >= 22.0 {
        let deep_species = [
            ("common.items.ocean.dive_finds.blind_fish", "blind_fish", 22.0, FishRarity::Uncommon),
            ("common.items.ocean.dive_finds.vent_worm_meat", "vent_worm", 12.0, FishRarity::Uncommon),
            (
                "common.items.ocean.dive_finds.abyss_stalker_tooth",
                "abyss_stalker",
                4.0,
                FishRarity::Rare,
            ),
        ];
        let weather_w = if ctx.weather == SeaWeather::Storm { 2.0 } else { 1.0 };
        for (item, species, weight, rarity) in deep_species {
            table.push(CatchEntry {
                item_id: item.to_owned(),
                species: species.to_owned(),
                weight: weight * weather_w,
                rarity,
                deep_only: true,
            });
        }
    }
    table
}

/// Roll a catch from the table using `roll` in `0..1`.
pub fn roll_catch(ctx: CatchContext, roll: f32) -> Option<CatchEntry> {
    let table = catch_table(ctx);
    let total = CatchEntry::total_weight(&table);
    if total <= 0.0 {
        return None;
    }
    let mut target = roll.clamp(0.0, 0.9999) * total;
    for entry in table {
        if target < entry.weight {
            return Some(entry);
        }
        target -= entry.weight;
    }
    None
}

/// Minimum and maximum weight in kg for a fish species and rarity.
pub fn weight_range(species: &str, rarity: FishRarity) -> (f32, f32) {
    let (lo, hi) = match rarity {
        FishRarity::Common => (0.3, 3.0),
        FishRarity::Uncommon => (0.8, 5.5),
        FishRarity::Rare => (2.0, 12.0),
        FishRarity::Epic => (6.0, 28.0),
    };
    match species {
        "abyss_stalker" => (18.0, 95.0),
        "vent_worm" => (0.5, 4.0),
        "blind_fish" => (0.4, 3.5),
        "storm_marlin" => (8.0, 34.0),
        "coral_grouper" => (2.5, 16.0),
        "ember_koi" => (4.0, 18.0),
        "frost_whale_fry" => (5.0, 24.0),
        "abyss_king" => (30.0, 160.0),
        "tide_oracle" => (8.0, 42.0),
        _ => (lo, hi),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Catch {
    pub item_id: String,
    pub species: String,
    pub rarity: FishRarity,
    pub weight_kg: f32,
    /// A big catch worth showing off.
    pub trophy: bool,
}

/// Build a catch with a weight from a roll in `0..1`. The roll is skewed so
/// big fish are rarer than the average size.
pub fn make_catch(entry: &CatchEntry, roll: f32) -> Catch {
    let (lo, hi) = weight_range(&entry.species, entry.rarity);
    let t = roll.clamp(0.0, 1.0).powf(2.0);
    let weight_kg = ((lo + (hi - lo) * t) * 10.0).round() / 10.0;
    let threshold = (lo + (hi - lo) * 0.72).max(TROPHY_WEIGHT_KG * 0.5);
    let trophy = matches!(entry.species.as_str(), "ember_koi" | "frost_whale_fry" | "abyss_king" | "tide_oracle")
        || (weight_kg >= threshold && (weight_kg >= TROPHY_WEIGHT_KG || entry.rarity >= FishRarity::Rare));
    Catch {
        item_id: entry.item_id.clone(),
        species: entry.species.clone(),
        rarity: entry.rarity,
        weight_kg,
        trophy,
    }
}

/// Best catch per species. A bigger fish replaces the record.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TrophyBook {
    best: HashMap<String, Catch>,
}

impl TrophyBook {
    pub fn new() -> Self { Self::default() }

    /// Record a catch. Returns true when it is a new species or weight record.
    pub fn record(&mut self, catch: &Catch) -> bool {
        let is_record = self
            .best
            .get(&catch.species)
            .is_none_or(|old| catch.weight_kg > old.weight_kg);
        if is_record {
            self.best.insert(catch.species.clone(), catch.clone());
        }
        is_record
    }

    pub fn best(&self, species: &str) -> Option<&Catch> { self.best.get(species) }

    pub fn all(&self) -> Vec<&Catch> { self.best.values().collect() }

    pub fn trophies(&self) -> Vec<&Catch> {
        self.best.values().filter(|c| c.trophy).collect()
    }

    pub fn len(&self) -> usize { self.best.len() }

    pub fn is_empty(&self) -> bool { self.best.is_empty() }
}

/// A fishing net left out while sailing. It catches every `NET_CATCH_INTERVAL`
/// seconds; sailing speeds the soak up a little.
#[derive(Clone, Debug, PartialEq)]
pub struct NetState {
    pub deployed: bool,
    pub soak: f32,
    pub catches: Vec<Catch>,
}

impl Default for NetState {
    fn default() -> Self { Self { deployed: false, soak: 0.0, catches: Vec::new() } }
}

impl NetState {
    pub fn deploy(&mut self) {
        self.deployed = true;
        self.soak = 0.0;
    }

    pub fn haul(&mut self) -> Vec<Catch> {
        self.deployed = false;
        self.soak = 0.0;
        std::mem::take(&mut self.catches)
    }

    /// Advance the net for `dt` seconds. `moved` is true while the boat is
    /// sailing. `roll` returns a number in `0..1` for each catch.
    pub fn tick(
        &mut self,
        dt: f32,
        ctx: CatchContext,
        moved: bool,
        mut roll: impl FnMut() -> f32,
    ) -> Vec<Catch> {
        if !self.deployed || dt <= 0.0 {
            return Vec::new();
        }
        let rate = if moved { 1.25 } else { 1.0 };
        self.soak += dt.max(0.0) * rate;
        let mut new_catches = Vec::new();
        while self.soak >= NET_CATCH_INTERVAL {
            self.soak -= NET_CATCH_INTERVAL;
            if let Some(entry) = roll_catch(ctx, roll()) {
                let catch = make_catch(&entry, roll());
                self.catches.push(catch.clone());
                new_catches.push(catch);
            }
        }
        new_catches
    }
}

/// One of the three new ocean cooking recipes.
#[derive(Clone, Debug, PartialEq)]
pub struct OceanCookingRecipe {
    pub id: &'static str,
    pub output: &'static str,
    pub inputs: &'static [(&'static str, u32)],
}

pub const OCEAN_COOKING_RECIPES: [OceanCookingRecipe; 7] = [
    OceanCookingRecipe {
        id: "ocean_life_vent_worm_skillet",
        output: "common.items.food.fish.blue_mackerel_cooked",
        inputs: &[
            ("common.items.ocean.dive_finds.vent_worm_meat", 1),
            ("common.items.food.fish.blue_mackerel", 1),
        ],
    },
    OceanCookingRecipe {
        id: "ocean_life_blind_fish_stew",
        output: "common.items.food.fish.sea_sprat_cooked",
        inputs: &[
            ("common.items.ocean.dive_finds.blind_fish", 1),
            ("common.items.food.fish.sea_sprat", 1),
        ],
    },
    OceanCookingRecipe {
        id: "ocean_life_abyss_stalker_steak",
        output: "common.items.food.fish.storm_marlin_cooked",
        inputs: &[
            ("common.items.ocean.dive_finds.abyss_stalker_tooth", 1),
            ("common.items.food.fish.storm_marlin", 1),
        ],
    },
    OceanCookingRecipe {
        id: "ocean_life_ember_koi_grill",
        output: "common.items.food.fish.coral_grouper_cooked",
        inputs: &[("common.items.ocean.dive_finds.legendary_ember_koi", 1)],
    },
    OceanCookingRecipe {
        id: "ocean_life_frost_whale_fry_stew",
        output: "common.items.food.fish.ice_cod_cooked",
        inputs: &[("common.items.ocean.dive_finds.legendary_frost_whale_fry", 1)],
    },
    OceanCookingRecipe {
        id: "ocean_life_abyss_king_feast",
        output: "common.items.food.fish.abyssal_eel_cooked",
        inputs: &[("common.items.ocean.dive_finds.legendary_abyss_king", 1)],
    },
    OceanCookingRecipe {
        id: "ocean_life_tide_oracle_plate",
        output: "common.items.food.fish.golden_carp_cooked",
        inputs: &[("common.items.ocean.dive_finds.legendary_tide_oracle", 1)],
    },
];

pub fn ocean_recipe(id: &str) -> Option<&'static OceanCookingRecipe> {
    OCEAN_COOKING_RECIPES.iter().find(|r| r.id == id)
}

/// True when all species in `ocean_life.ron` have their own model, texture,
/// animation set and sound files (no shared placeholder assets).
pub fn species_asset_uniqueness_errors() -> Vec<String> {
    use crate::ocean_life::all_life;
    let mut errors = Vec::new();
    let mut models = HashSet::new();
    let mut textures = HashSet::new();
    let mut animations = HashSet::new();
    let mut sounds = HashSet::new();
    for def in all_life() {
        if !models.insert(def.model.clone()) {
            errors.push(format!("{} reuses model {}", def.id, def.model));
        }
        if !textures.insert(def.texture.clone()) {
            errors.push(format!("{} reuses texture {}", def.id, def.texture));
        }
        if !animations.insert(def.animation.clone()) {
            errors.push(format!("{} reuses animation {}", def.id, def.animation));
        }
        if def.sounds.is_empty() {
            errors.push(format!("{} has no sounds", def.id));
        }
        for sound in &def.sounds {
            if !sound.contains(&def.id) {
                errors.push(format!("{} reuses shared sound {}", def.id, sound));
            }
            if !sounds.insert(sound.clone()) {
                errors.push(format!("{} reuses sound {}", def.id, sound));
            }
        }
        if def.kind != "plant" {
            let path = crate::ocean_life::repo_path(&def.animation);
            let Ok(text) = std::fs::read_to_string(path) else { continue };
            for clip in ["swim", "turn", "death"] {
                if !text.contains(&format!("clip: \"{clip}\"")) {
                    errors.push(format!("{} animation missing clip {clip}", def.id));
                }
            }
            if def.damage > 0.0 && !text.contains("clip: \"attack\"") {
                errors.push(format!("{} biting species missing attack clip", def.id));
            }
        }
    }
    errors
}

/// Find sea water near a player for a fishing cast or net. Returns the water
/// block, its depth in blocks, and the life zone.
pub fn nearby_sea_water(
    terrain: &crate::terrain::TerrainGrid,
    pos: vek::Vec3<f32>,
) -> Option<(vek::Vec3<i32>, f32, &'static str)> {
    use crate::ocean;
    use crate::terrain::BlockKind;
    use crate::vol::ReadVol;
    let origin = pos.map(|e| e.floor() as i32);
    let mut best: Option<(vek::Vec3<i32>, f32, f32)> = None;
    for dx in -10..=10 {
        for dy in -10..=10 {
            let dist = ((dx * dx + dy * dy) as f32).sqrt();
            if dist > 10.0 {
                continue;
            }
            for dz in -4..=10 {
                let p = origin + vek::Vec3::new(dx, dy, dz);
                let is_water = terrain
                    .get(p)
                    .ok()
                    .is_some_and(|b| b.kind() == BlockKind::Water);
                if !is_water {
                    continue;
                }
                let above_air = !terrain
                    .get(p + vek::Vec3::unit_z())
                    .ok()
                    .is_some_and(|b| b.kind() == BlockKind::Water);
                if !above_air {
                    continue;
                }
                if ocean::water_at(terrain, p).is_none_or(|(w, _)| w != WaterKind::Sea) {
                    continue;
                }
                let mut depth = 0.0;
                for d in 0..64 {
                    let q = p - vek::Vec3::unit_z() * d;
                    if terrain
                        .get(q)
                        .ok()
                        .is_some_and(|b| b.kind() == BlockKind::Water)
                    {
                        depth += 1.0;
                    } else {
                        break;
                    }
                }
                if best.is_none_or(|(_, _, bd)| dist < bd) {
                    best = Some((p, depth, dist));
                }
            }
        }
    }
    best.map(|(p, depth, _)| {
        let zone = crate::ocean_life::zone_for(0.2, depth, depth <= 20.0);
        (p, depth, zone)
    })
}

/// True when a raw catch has a cooking recipe.
pub fn has_cooking_recipe(raw_item_id: &str) -> bool {
    let needle = format!("Item(\"{raw_item_id}\")");
    if FISHING_RECIPES_RON.contains(&needle) {
        return true;
    }
    // Deep ocean / catch recipes use ocean_crafting_recipes.
    let mut offset = 0;
    while let Some(rel) = OCEAN_RECIPES_RON[offset..].find(&needle) {
        let pos = offset + rel;
        let end = (pos + 400).min(OCEAN_RECIPES_RON.len());
        if OCEAN_RECIPES_RON[pos..end].contains("CookingPot") {
            return true;
        }
        offset = pos + needle.len();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ocean_weather::SeaWeather;

    fn ctx(zone: &'static str, depth: f32, weather: SeaWeather) -> CatchContext {
        CatchContext { zone, depth, weather, weather_intensity: 0.7, tide: 0.0 }
    }

    #[test]
    fn catch_tables_change_by_zone_depth_and_weather() {
        let shallow = catch_table(ctx("temperate", 6.0, SeaWeather::Clear));
        let deep = catch_table(ctx("deep", 40.0, SeaWeather::Clear));
        assert!(shallow.iter().all(|e| !e.deep_only));
        assert!(shallow.iter().all(|e| e.item_id.starts_with("common.items.food.fish.")));
        assert!(deep.iter().any(|e| e.species == "blind_fish"));
        assert!(deep.iter().any(|e| e.species == "abyss_stalker"));
        assert!(deep.iter().any(|e| e.species == "vent_worm"));
        let storm = catch_table(ctx("deep", 40.0, SeaWeather::Storm));
        let weight = |t: &[CatchEntry], s: &str| t.iter().find(|e| e.species == s).map(|e| e.weight).unwrap_or(0.0);
        assert!(weight(&storm, "abyss_stalker") > weight(&deep, "abyss_stalker"));
        assert!(weight(&storm, "storm_marlin") > weight(&deep, "storm_marlin"));
        let reef = catch_table(ctx("tropical_reef", 8.0, SeaWeather::Clear));
        let polar = catch_table(ctx("polar", 8.0, SeaWeather::Clear));
        assert!(weight(&reef, "coral_grouper") > weight(&polar, "coral_grouper"));
        assert_ne!(catch_table(ctx("temperate", 6.0, SeaWeather::Clear)).len(), deep.len());
        let a = roll_catch(ctx("deep", 40.0, SeaWeather::Storm), 0.45).expect("catch");
        assert!(!a.item_id.is_empty());
        assert!(roll_catch(ctx("deep", 40.0, SeaWeather::Clear), 0.999).is_some());
    }

    #[test]
    fn nets_catch_while_sailing_and_catches_have_weight_and_trophies() {
        let mut net = NetState::default();
        net.deploy();
        let c = ctx("deep", 40.0, SeaWeather::Storm);
        let rolled = net.tick(4.0, c, true, || 0.5);
        assert!(rolled.is_empty());
        // Sailing multiplies soak, so 7 seconds at 1.25 rate reaches 8.75.
        let rolled = net.tick(3.5, c, true, || 0.55);
        assert!(!rolled.is_empty(), "net should catch after soaking while sailing");
        assert!(rolled[0].weight_kg > 0.0);
        let hauled = net.haul();
        assert!(!hauled.is_empty());
        assert!(!net.deployed);

        let entry = CatchEntry {
            item_id: "common.items.food.fish.storm_marlin".to_owned(),
            species: "storm_marlin".to_owned(),
            weight: 1.0,
            rarity: FishRarity::Epic,
            deep_only: false,
        };
        let small = make_catch(&entry, 0.1);
        let big = make_catch(&entry, 0.98);
        assert!(big.weight_kg > small.weight_kg);
        assert!(big.trophy, "a very big catch is a trophy");
        let mut book = TrophyBook::new();
        assert!(book.record(&small));
        assert!(!book.record(&make_catch(&entry, 0.05)));
        assert!(book.record(&big));
        assert_eq!(book.best("storm_marlin").unwrap().weight_kg, big.weight_kg);
        assert!(!book.trophies().is_empty());
        assert_eq!(book.len(), 1);
    }

    #[test]
    fn ocean_cooking_recipes_match_assets_and_trophy_book_serializes() {
        for recipe in &OCEAN_COOKING_RECIPES {
            assert!(ocean_recipe(recipe.id).is_some());
            assert!(OCEAN_RECIPES_RON.contains(recipe.id), "recipe {} missing from ron", recipe.id);
            assert!(OCEAN_RECIPES_RON.contains(recipe.output));
            for (input, _) in recipe.inputs {
                assert!(OCEAN_RECIPES_RON.contains(input));
            }
        }
        let entry = Catch {
            item_id: "common.items.food.fish.sea_sprat".to_string(),
            species: "sea_sprat".to_string(),
            rarity: FishRarity::Common,
            weight_kg: 3.0,
            trophy: false,
        };
        let mut book = TrophyBook::new();
        assert!(book.record(&entry));
        let text = serde_json::to_string(&book).expect("serialize trophy book");
        let back: TrophyBook = serde_json::from_str(&text).expect("deserialize trophy book");
        assert_eq!(back.best("sea_sprat").map(|c| c.weight_kg), Some(3.0));
    }

    #[test]
    fn every_catch_has_a_cooking_recipe() {
        for def in fishing::all_fish() {
            let raw = fishing::fish_item_id(&def.id, false);
            assert!(
                has_cooking_recipe(&raw),
                "raw catch {raw} should have a cooking recipe"
            );
        }
        for item in [
            "common.items.ocean.dive_finds.vent_worm_meat",
            "common.items.ocean.dive_finds.blind_fish",
            "common.items.ocean.dive_finds.abyss_stalker_tooth",
        ] {
            assert!(has_cooking_recipe(item), "deep catch {item} should cook");
        }
    }
}
