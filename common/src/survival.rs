//! Runtime state for survival crops and cooking.
//!
//! Garden beds and cooking pots are keyed by block position. A garden bed
//! keeps a timestamp, so growth continues while the player is away. A cooking
//! pot holds at most one active job at a time.

use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vek::{Rgb, Vec2, Vec3};

use crate::{
    comp::inventory::slot::InvSlotId,
    crops_food::{self, CropDef, CropsFoodData, FoodEffect},
    terrain::{Block, BlockKind},
};

pub const GARDEN_BED_ITEM_ID: &str = "common.items.survival.garden_bed";
pub const GARDEN_BED_COLOR: [u8; 3] = [120, 76, 48];
pub const EMPTY_VIAL_ITEM_ID: &str = "common.items.crafting_ing.empty_vial";
pub const COOKING_TIME_SECS: f64 = 5.0;
pub const WATER_SPEED_MULTIPLIER: f32 = 0.5;

pub fn garden_bed_block() -> Block {
    Block::new(BlockKind::Earth, Rgb::new(
        GARDEN_BED_COLOR[0],
        GARDEN_BED_COLOR[1],
        GARDEN_BED_COLOR[2],
    ))
}

pub fn is_garden_bed_block(block: Block) -> bool { block == garden_bed_block() }

pub fn now_unix_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs_f64())
        .unwrap_or(0.0)
}

fn data() -> &'static CropsFoodData { crops_food::data() }

/// The survival realm for a world position. Falls back to the first realm when
/// the nearest realm is one of the legacy endgame realms.
pub fn survival_realm_for_position(pos: Vec2<f32>) -> &'static str {
    crate::bosses::realm_at_position(pos)
        .and_then(|realm| data().realm(realm.id).map(|_| realm.id))
        .unwrap_or_else(|| data().realms[0].id.as_str())
}

/// Common seed pool for a realm (the first three crops in its table).
pub fn common_seed_pool(realm_id: &str) -> Vec<&'static CropDef> {
    data()
        .realm(realm_id)
        .map(|realm| realm.crops.iter().take(3).collect())
        .unwrap_or_default()
}

/// Rare seed pool for a realm (the last three crops in its table).
pub fn rare_seed_pool(realm_id: &str) -> Vec<&'static CropDef> {
    data()
        .realm(realm_id)
        .map(|realm| realm.crops.iter().skip(3).collect())
        .unwrap_or_default()
}

/// Seed dropped by grass at a world position. `roll` is in `[0, 1)`.
pub fn common_seed_for_position(pos: Vec2<f32>, roll: f32) -> Option<String> {
    let realm_id = survival_realm_for_position(pos);
    pick_seed(&common_seed_pool(realm_id), realm_id, roll)
}

/// Seed dropped by a realm resource node at a world position. `roll` is in
/// `[0, 1)`.
pub fn rare_seed_for_position(pos: Vec2<f32>, roll: f32) -> Option<String> {
    let realm_id = survival_realm_for_position(pos);
    pick_seed(&rare_seed_pool(realm_id), realm_id, roll)
}

fn pick_seed(pool: &[&'static CropDef], realm_id: &str, roll: f32) -> Option<String> {
    if pool.is_empty() {
        return None;
    }
    let roll = roll.clamp(0.0, 0.999_999);
    let index = (roll * pool.len() as f32).floor() as usize;
    Some(crops_food::seed_item_id(realm_id, &pool[index].id))
}

/// Crop eaten by a village farm plot daily yield in the realm of `pos`.
pub fn village_farm_crop_item_for_position(pos: Vec2<f32>) -> Option<String> {
    let realm_id = survival_realm_for_position(pos);
    let pool = common_seed_pool(realm_id);
    pool.get(0)
        .map(|crop| crops_food::crop_item_id(realm_id, &crop.id))
}

/// Find the crop that belongs to a seed item id.
pub fn crop_for_seed_item(seed_item_id: &str) -> Option<(&'static str, &'static CropDef)> {
    for realm in &data().realms {
        for crop in &realm.crops {
            if crops_food::seed_item_id(&realm.id, &crop.id) == seed_item_id {
                return Some((realm.id.as_str(), crop));
            }
        }
    }
    None
}

pub fn is_seed_item_id(item_id: &str) -> bool { crop_for_seed_item(item_id).is_some() }

pub fn crop_definition(realm_id: &str, crop_id: &str) -> Option<&'static CropDef> {
    data().crop(realm_id, crop_id)
}

pub fn effective_growth_secs(crop: &CropDef, watered: bool) -> f32 {
    crop.grow_time_secs
        * if watered { WATER_SPEED_MULTIPLIER } else { 1.0 }
}

pub fn growth_progress(crop: &CropDef, planted_at: f64, watered: bool, now: f64) -> f32 {
    let duration = f64::from(effective_growth_secs(crop, watered)).max(0.001);
    (((now - planted_at) / duration).clamp(0.0, 1.0)) as f32
}

/// Stage index: `0` right after planting, `crop.stages` when ready.
pub fn growth_stage(crop: &CropDef, planted_at: f64, watered: bool, now: f64) -> u8 {
    let progress = growth_progress(crop, planted_at, watered, now);
    if progress >= 1.0 {
        crop.stages
    } else {
        ((progress * f32::from(crop.stages)).floor() as u8).min(crop.stages.saturating_sub(1))
    }
}

/// One of the four visual growth stages used by the garden-bed plant sprites.
pub fn growth_visual_stage(crop: &CropDef, planted_at: f64, watered: bool, now: f64) -> u8 {
    let progress = growth_progress(crop, planted_at, watered, now);
    (progress * 4.0).floor().min(3.0) as u8
}

/// Sprite block shown above a garden bed for the current crop family and stage.
pub fn plot_sprite_for(plot: &PlacedGarden, now: f64) -> Option<crate::terrain::SpriteKind> {
    let crop = plot.crop()?;
    let family = crops_food::crop_family(&plot.crop_id)?;
    let stage = growth_visual_stage(crop, plot.planted_at, plot.watered, now);
    Some(crops_food::crop_sprite(family, stage))
}

pub fn growth_time_left(crop: &CropDef, planted_at: f64, watered: bool, now: f64) -> f32 {
    let duration = f64::from(effective_growth_secs(crop, watered));
    ((planted_at + duration - now).max(0.0)) as f32
}

pub fn growth_ready(crop: &CropDef, planted_at: f64, watered: bool, now: f64) -> bool {
    now >= planted_at + f64::from(effective_growth_secs(crop, watered))
}

/// Harvest gives `yield_min..=yield_max` produce and spare seeds. `roll` is in
/// `[0, 1)`.
pub fn harvest_yield(crop: &CropDef, roll: f32) -> (u32, u32) {
    let span = crop.yield_max.saturating_sub(crop.yield_min) + 1;
    let roll = roll.clamp(0.0, 0.999_999);
    let produce = crop.yield_min + (roll * span as f32).floor() as u32;
    let produce = produce.min(crop.yield_max);
    let spare_seeds = 1 + produce / 2;
    (produce, spare_seeds)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlacedGarden {
    pub owner: Uuid,
    pub owner_name: String,
    pub realm_id: String,
    pub crop_id: String,
    pub seed_item_id: String,
    pub crop_item_id: String,
    pub planted_at: f64,
    pub watered: bool,
}

impl PlacedGarden {
    pub fn crop(&self) -> Option<&'static CropDef> { crop_definition(&self.realm_id, &self.crop_id) }

    pub fn stage(&self, now: f64) -> u8 {
        self.crop()
            .map(|crop| growth_stage(crop, self.planted_at, self.watered, now))
            .unwrap_or(0)
    }

    pub fn ready(&self, now: f64) -> bool {
        self.crop()
            .is_some_and(|crop| growth_ready(crop, self.planted_at, self.watered, now))
    }

    /// Water once. Returns false if already watered or ready.
    pub fn water(&mut self, now: f64) -> bool {
        if self.watered || self.ready(now) {
            return false;
        }
        self.watered = true;
        true
    }

    pub fn view(&self, pos: Vec3<i32>, now: f64) -> GardenView {
        let Some(crop) = self.crop() else {
            return GardenView {
                pos,
                owner: self.owner,
                owner_name: self.owner_name.clone(),
                crop_item_id: self.crop_item_id.clone(),
                name_key: crops_food::i18n_key(&self.crop_item_id),
                seed_item_id: self.seed_item_id.clone(),
                stage: 0,
                stages: 1,
                progress: 0.0,
                time_left_secs: 0.0,
                ready: false,
                watered: self.watered,
            };
        };
        let progress = growth_progress(crop, self.planted_at, self.watered, now);
        let ready = progress >= 1.0;
        GardenView {
            pos,
            owner: self.owner,
            owner_name: self.owner_name.clone(),
            crop_item_id: self.crop_item_id.clone(),
            name_key: crops_food::i18n_key(&self.crop_item_id),
            seed_item_id: self.seed_item_id.clone(),
            stage: growth_stage(crop, self.planted_at, self.watered, now),
            stages: crop.stages,
            progress,
            time_left_secs: growth_time_left(crop, self.planted_at, self.watered, now),
            ready,
            watered: self.watered,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GardenView {
    pub pos: Vec3<i32>,
    pub owner: Uuid,
    pub owner_name: String,
    pub crop_item_id: String,
    /// Localization key for the crop name.
    pub name_key: String,
    pub seed_item_id: String,
    pub stage: u8,
    pub stages: u8,
    pub progress: f32,
    pub time_left_secs: f32,
    pub ready: bool,
    pub watered: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CookingJob {
    pub pot_pos: Vec3<i32>,
    pub owner: Uuid,
    pub owner_name: String,
    pub recipe_key: String,
    pub output_item_id: String,
    pub started_at: f64,
    pub finishes_at: f64,
}

impl CookingJob {
    pub fn progress(&self, now: f64) -> f32 {
        let duration = (self.finishes_at - self.started_at).max(0.001);
        (((now - self.started_at) / duration).clamp(0.0, 1.0)) as f32
    }

    pub fn remaining_secs(&self, now: f64) -> f32 { ((self.finishes_at - now).max(0.0)) as f32 }

    pub fn done(&self, now: f64) -> bool { now >= self.finishes_at }

    pub fn view(&self, now: f64) -> CookingView {
        CookingView {
            pot_pos: self.pot_pos,
            owner: self.owner,
            owner_name: self.owner_name.clone(),
            recipe_key: self.recipe_key.clone(),
            output_item_id: self.output_item_id.clone(),
            output_name_key: crops_food::i18n_key(&self.output_item_id),
            progress: self.progress(now),
            remaining_secs: self.remaining_secs(now),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CookingView {
    pub pot_pos: Vec3<i32>,
    pub owner: Uuid,
    pub owner_name: String,
    pub recipe_key: String,
    pub output_item_id: String,
    pub output_name_key: String,
    pub progress: f32,
    pub remaining_secs: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct SurvivalSnapshot {
    pub server_time_secs: f64,
    pub beds: Vec<GardenView>,
    pub cooking: Vec<CookingView>,
}

/// One cooking recipe in the survival set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CookingRecipeDef {
    pub key: String,
    pub output_item_id: String,
    pub output_name_key: String,
    /// `(item id, amount)` pairs needed to cook one dish.
    pub inputs: Vec<(String, u32)>,
}

impl CookingRecipeDef {
    pub fn can_cook(&self, counts: &HashMap<String, u32>) -> bool {
        self.inputs
            .iter()
            .all(|(item_id, amount)| counts.get(item_id).copied().unwrap_or(0) >= *amount)
    }
}

/// All survival food, cure and drink recipes.
pub fn all_cooking_recipes() -> Vec<CookingRecipeDef> {
    let mut recipes = Vec::new();
    for realm in &data().realms {
        for food in &realm.foods {
            let output_item_id = crops_food::item_id(&realm.id, &food.id);
            recipes.push(CookingRecipeDef {
                key: crops_food::recipe_key(&realm.id, &food.id),
                output_name_key: crops_food::i18n_key(&output_item_id),
                output_item_id,
                inputs: food
                    .ingredients
                    .iter()
                    .map(|ing| (crops_food::crop_item_id(&realm.id, &ing.crop), ing.amount))
                    .collect(),
            });
        }
        for cure in &realm.cures_drinks {
            let output_item_id = crops_food::item_id(&realm.id, &cure.id);
            let mut inputs: Vec<(String, u32)> = cure
                .ingredients
                .iter()
                .map(|ing| (crops_food::crop_item_id(&realm.id, &ing.crop), ing.amount))
                .collect();
            inputs.push((EMPTY_VIAL_ITEM_ID.to_string(), 1));
            recipes.push(CookingRecipeDef {
                key: crops_food::recipe_key(&realm.id, &cure.id),
                output_name_key: crops_food::i18n_key(&output_item_id),
                output_item_id,
                inputs,
            });
        }
    }
    recipes
}

pub fn cooking_recipe(key: &str) -> Option<CookingRecipeDef> {
    all_cooking_recipes().into_iter().find(|recipe| recipe.key == key)
}

/// Filter cooking recipes to those the inventory can cook right now.
pub fn filter_cookable_recipes(input: &[CookingRecipeDef], counts: &HashMap<String, u32>) -> Vec<CookingRecipeDef> {
    input
        .iter()
        .filter(|recipe| recipe.can_cook(counts))
        .cloned()
        .collect()
}

/// Localization key for the HUD buff line of a food effect.
pub fn effect_name_key(effect: FoodEffect) -> &'static str {
    match effect {
        FoodEffect::Heal => "survival-buff-heal",
        FoodEffect::Stamina => "survival-buff-stamina",
        FoodEffect::Warmth => "survival-buff-warmth",
        FoodEffect::HeatResist => "survival-buff-heat-resist",
        FoodEffect::StormResist => "survival-buff-storm-resist",
        FoodEffect::TideResist => "survival-buff-tide-resist",
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum SurvivalAction {
    PlantSeed { pos: Vec3<i32>, slot: InvSlotId },
    Water { pos: Vec3<i32> },
    Harvest { pos: Vec3<i32> },
    Cook { pos: Vec3<i32>, recipe_key: String },
    /// Rest at a furniture bed: restores half of maximum health.
    Rest { pos: Vec3<i32> },
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct BedRecord {
    pub pos: Vec3<i32>,
    pub plot: Option<PlacedGarden>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct CookingSave {
    pub beds: Vec<BedRecord>,
    pub cooking: Vec<CookingJob>,
}

/// File-backed garden beds and cooking jobs.
#[derive(Clone, Debug)]
pub struct SurvivalStore {
    path: PathBuf,
    save: CookingSave,
    dirty: bool,
    /// Time of the last snapshot broadcast (runtime only).
    pub last_broadcast: Option<Instant>,
    /// Last cooking loop sound emitted per pot (runtime only).
    pub last_cooking_loop: HashMap<Vec3<i32>, f64>,
}

impl SurvivalStore {
    pub fn load_from(path: PathBuf) -> Self {
        let save = fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<CookingSave>(&text).ok())
            .unwrap_or_default();
        Self {
            path,
            save,
            dirty: false,
            last_broadcast: None,
            last_cooking_loop: HashMap::new(),
        }
    }

    pub fn path(&self) -> &Path { &self.path }

    pub fn beds(&self) -> &[BedRecord] { &self.save.beds }

    pub fn cooking_jobs(&self) -> &[CookingJob] { &self.save.cooking }

    pub fn bed(&self, pos: Vec3<i32>) -> Option<&PlacedGarden> {
        self.save
            .beds
            .iter()
            .find(|record| record.pos == pos)
            .and_then(|record| record.plot.as_ref())
    }

    pub fn bed_mut(&mut self, pos: Vec3<i32>) -> Option<&mut PlacedGarden> {
        self.save
            .beds
            .iter_mut()
            .find(|record| record.pos == pos)
            .and_then(|record| record.plot.as_mut())
    }

    pub fn plant(&mut self, pos: Vec3<i32>, plot: PlacedGarden) -> bool {
        if self.bed(pos).is_some() {
            return false;
        }
        self.dirty = true;
        if let Some(record) = self.save.beds.iter_mut().find(|record| record.pos == pos) {
            record.plot = Some(plot);
        } else {
            self.save.beds.push(BedRecord { pos, plot: Some(plot) });
        }
        true
    }

    pub fn remove_bed(&mut self, pos: Vec3<i32>) -> Option<PlacedGarden> {
        let record = self.save.beds.iter_mut().find(|record| record.pos == pos)?;
        let removed = record.plot.take();
        if removed.is_some() {
            self.dirty = true;
        }
        self.save.beds.retain(|record| record.plot.is_some());
        removed
    }

    pub fn remove_plot_at(&mut self, pos: Vec3<i32>) {
        if self.remove_bed(pos).is_some() {
            self.dirty = true;
        }
    }

    pub fn job_at(&self, pot_pos: Vec3<i32>) -> Option<&CookingJob> {
        self.save.cooking.iter().find(|job| job.pot_pos == pot_pos)
    }

    /// Start one job at a pot. Returns false if that pot is already busy.
    pub fn start_cooking(
        &mut self,
        pot_pos: Vec3<i32>,
        owner: Uuid,
        owner_name: String,
        recipe_key: String,
        output_item_id: String,
        now: f64,
    ) -> bool {
        if self.job_at(pot_pos).is_some() {
            return false;
        }
        self.dirty = true;
        self.save.cooking.push(CookingJob {
            pot_pos,
            owner,
            owner_name,
            recipe_key,
            output_item_id,
            started_at: now,
            finishes_at: now + COOKING_TIME_SECS,
        });
        true
    }

    /// Remove and return jobs that finished at `now`.
    pub fn take_due_jobs(&mut self, now: f64) -> Vec<CookingJob> {
        let mut done = Vec::new();
        let mut remaining = Vec::new();
        for job in self.save.cooking.drain(..) {
            if job.done(now) {
                done.push(job);
            } else {
                remaining.push(job);
            }
        }
        self.save.cooking = remaining;
        if !done.is_empty() {
            self.dirty = true;
        }
        done
    }

    /// Put a finished job back when the owner's inventory has no space.
    pub fn requeue_job(&mut self, job: CookingJob) {
        if self.job_at(job.pot_pos).is_none() {
            self.save.cooking.push(job);
            self.dirty = true;
        }
    }

    pub fn snapshot(&self, now: f64) -> SurvivalSnapshot {
        let mut beds = Vec::with_capacity(self.save.beds.len());
        for record in &self.save.beds {
            if let Some(plot) = record.plot.as_ref() {
                beds.push(plot.view(record.pos, now));
            }
        }
        let cooking = self
            .save
            .cooking
            .iter()
            .map(|job| job.view(now))
            .collect();
        SurvivalSnapshot {
            server_time_secs: now,
            beds,
            cooking,
        }
    }

    pub fn save(&self) -> io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(&self.save)
            .map_err(|error| io::Error::other(error.to_string()))?;
        fs::write(&self.path, text)
            .map_err(|error| io::Error::new(error.kind(), format!("{}: {error}", self.path.display())))
    }

    pub fn flush(&mut self) -> io::Result<()> {
        if self.dirty {
            self.save()?;
            self.dirty = false;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn test_crop(realm_id: &str, crop_id: &str) -> &'static CropDef {
        crop_definition(realm_id, crop_id).expect("crop exists")
    }

    fn temp_path(name: &str) -> PathBuf {
        let unique = format!(
            "veloren-survival-{}-{}-{}.json",
            name,
            std::process::id(),
            now_unix_secs().to_bits()
        );
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target");
        let _ = fs::create_dir_all(&dir);
        dir.join(unique)
    }

    #[test]
    fn growth_moves_through_stages_and_watering_speeds_it_up() {
        let crop = test_crop("hearthwake_reach", "barley");
        let start = 1_000.0;
        assert_eq!(growth_stage(crop, start, false, start), 0);
        assert_eq!(growth_progress(crop, start, false, start), 0.0);
        assert!(!growth_ready(crop, start, false, start));

        let half = start + f64::from(crop.grow_time_secs) * 0.5;
        assert_eq!(growth_stage(crop, start, false, half), crop.stages / 2);
        assert!(!growth_ready(crop, start, false, half));
        assert!(growth_time_left(crop, start, false, half) > 0.0);

        let end = start + f64::from(crop.grow_time_secs) - 0.01;
        assert!(growth_stage(crop, start, false, end) < crop.stages);
        assert!(growth_ready(crop, start, false, start + f64::from(crop.grow_time_secs)));

        // One watering halves the growth time.
        let watered_time = start + f64::from(effective_growth_secs(crop, true));
        assert!(growth_ready(crop, start, true, watered_time));
        assert!(growth_stage(crop, start, true, half) > growth_stage(crop, start, false, half));
    }

    #[test]
    fn watering_works_only_once() {
        let crop = test_crop("frostmere_expanse", "frost_wheat");
        let mut plot = PlacedGarden {
            owner: Uuid::from_u128(1),
            owner_name: "Gardener".to_string(),
            realm_id: "frostmere_expanse".to_string(),
            crop_id: "frost_wheat".to_string(),
            seed_item_id: crops_food::seed_item_id("frostmere_expanse", "frost_wheat"),
            crop_item_id: crops_food::crop_item_id("frostmere_expanse", "frost_wheat"),
            planted_at: 100.0,
            watered: false,
        };
        assert!(plot.water(110.0));
        assert!(plot.watered);
        assert!(!plot.water(120.0), "second watering is rejected");
        assert!(!plot.water(100.0 + f64::from(crop.grow_time_secs) * 2.0), "ready crop cannot be watered");
        let view = plot.view(Vec3::new(1, 2, 3), 120.0);
        assert!(view.stage < view.stages);
        assert!(view.stage > growth_stage(crop, 100.0, false, 120.0));
        assert!(view.watered);
        assert!(view.progress > 0.0);
    }

    #[test]
    fn harvest_yield_stays_in_range_and_gives_spare_seeds() {
        for realm in &data().realms {
            for crop in &realm.crops {
                let (min_produce, min_seeds) = harvest_yield(crop, 0.0);
                assert_eq!(min_produce, crop.yield_min);
                assert!(min_seeds >= 1);

                let (max_produce, max_seeds) = harvest_yield(crop, 0.999_999);
                assert_eq!(max_produce, crop.yield_max);
                assert_eq!(max_seeds, 1 + max_produce / 2);

                for roll in [0.0, 0.25, 0.5, 0.75, 0.99] {
                    let (produce, seeds) = harvest_yield(crop, roll);
                    assert!((crop.yield_min..=crop.yield_max).contains(&produce));
                    assert_eq!(seeds, 1 + produce / 2);
                }
            }
        }
    }

    #[test]
    fn recipe_filter_lists_only_recipes_you_can_cook() {
        let all = all_cooking_recipes();
        assert_eq!(all.len(), 84);
        let mut counts = HashMap::new();
        let empty = filter_cookable_recipes(&all, &counts);
        assert!(empty.is_empty(), "an empty bag cooks nothing");

        let recipe = all
            .iter()
            .find(|recipe| recipe.key == "survival_hearthwake_reach_coastal_barley_soup")
            .expect("recipe exists");
        for (item_id, amount) in &recipe.inputs {
            counts.insert(item_id.clone(), *amount);
        }
        let cookable = filter_cookable_recipes(&all, &counts);
        assert_eq!(cookable.len(), 1);
        assert_eq!(cookable[0].key, recipe.key);

        // One missing ingredient hides the recipe again.
        let (item_id, amount) = &recipe.inputs[0];
        counts.insert(item_id.clone(), amount.saturating_sub(1));
        if *amount > 1 {
            assert!(filter_cookable_recipes(&all, &counts).is_empty());
        } else {
            counts.remove(item_id);
            assert!(filter_cookable_recipes(&all, &counts).is_empty());
        }

        // Drinks also need an empty vial.
        let drink = all
            .iter()
            .find(|recipe| recipe.key == "survival_frostmere_expanse_long_night_cocoa")
            .unwrap();
        assert!(drink.inputs.iter().any(|(id, _)| id == EMPTY_VIAL_ITEM_ID));
    }

    #[test]
    fn cooking_timer_progresses_and_one_job_per_pot() {
        let mut store = SurvivalStore::load_from(temp_path("cook"));
        let pot = Vec3::new(5, 6, 7);
        let owner = Uuid::from_u128(9);
        let now = 2_000.0;
        assert!(store.start_cooking(
            pot,
            owner,
            "Cook".to_string(),
            "survival_hearthwake_reach_coastal_barley_soup".to_string(),
            "common.items.survival.hearthwake_reach.coastal_barley_soup".to_string(),
            now,
        ));
        assert!(
            !store.start_cooking(
                pot,
                owner,
                "Cook".to_string(),
                "survival_hearthwake_reach_sea_oat_porridge".to_string(),
                "common.items.survival.hearthwake_reach.sea_oat_porridge".to_string(),
                now,
            ),
            "one cooking at a time per pot"
        );
        assert!(store.start_cooking(
            Vec3::new(6, 6, 7),
            owner,
            "Cook".to_string(),
            "survival_hearthwake_reach_sea_oat_porridge".to_string(),
            "common.items.survival.hearthwake_reach.sea_oat_porridge".to_string(),
            now,
        ));

        let job = store.job_at(pot).unwrap();
        assert_eq!(job.progress(now), 0.0);
        assert!((job.progress(now + COOKING_TIME_SECS * 0.5) - 0.5).abs() < 0.001);
        assert!(!job.done(now + COOKING_TIME_SECS - 0.1));
        assert!(job.done(now + COOKING_TIME_SECS));
        assert!(job.remaining_secs(now + 1.0) > 3.0);
        assert!(store.take_due_jobs(now + 1.0).is_empty());
        let done = store.take_due_jobs(now + COOKING_TIME_SECS);
        assert_eq!(done.len(), 2);
        assert!(store.job_at(pot).is_none());
        assert!(store.start_cooking(
            pot,
            owner,
            "Cook".to_string(),
            "survival_hearthwake_reach_coastal_barley_soup".to_string(),
            "common.items.survival.hearthwake_reach.coastal_barley_soup".to_string(),
            now + COOKING_TIME_SECS,
        ));
    }

    #[test]
    fn seed_drops_cover_every_survival_realm_and_garden_state_saves() {
        for realm in &data().realms {
            let center = Vec2::new(
                crate::bosses::realm_by_id(&realm.id).unwrap().center[0] as f32,
                crate::bosses::realm_by_id(&realm.id).unwrap().center[1] as f32,
            );
            let common = common_seed_pool(&realm.id);
            let rare = rare_seed_pool(&realm.id);
            assert_eq!(common.len(), 3, "{} common seeds", realm.id);
            assert_eq!(rare.len(), 3, "{} rare seeds", realm.id);
            for roll in [0.0, 0.5, 0.99] {
                let common_seed = common_seed_for_position(center, roll).unwrap();
                let rare_seed = rare_seed_for_position(center, roll).unwrap();
                assert!(is_seed_item_id(&common_seed));
                assert!(is_seed_item_id(&rare_seed));
                assert!(common_seed.ends_with("_seed"));
                assert!(rare_seed.ends_with("_seed"));
            }
            assert!(village_farm_crop_item_for_position(center).is_some());
        }

        let path = temp_path("save");
        let pos = Vec3::new(3, 4, 5);
        let mut store = SurvivalStore::load_from(path.clone());
        let plot = PlacedGarden {
            owner: Uuid::from_u128(7),
            owner_name: "Farmer".to_string(),
            realm_id: "hearthwake_reach".to_string(),
            crop_id: "barley".to_string(),
            seed_item_id: crops_food::seed_item_id("hearthwake_reach", "barley"),
            crop_item_id: crops_food::crop_item_id("hearthwake_reach", "barley"),
            planted_at: 1_000.0,
            watered: false,
        };
        assert!(store.plant(pos, plot));
        store.flush().unwrap();
        let reloaded = SurvivalStore::load_from(path.clone());
        let loaded = reloaded.bed(pos).expect("bed survived reload");
        assert_eq!(loaded.crop_id, "barley");
        assert_eq!(loaded.owner, Uuid::from_u128(7));
        // Growth is computed from the timestamp, so it continues while away.
        let crop = test_crop("hearthwake_reach", "barley");
        assert!(reloaded.bed(pos).unwrap().ready(1_000.0 + f64::from(crop.grow_time_secs)));
        let _ = fs::remove_file(path);
    }
}
