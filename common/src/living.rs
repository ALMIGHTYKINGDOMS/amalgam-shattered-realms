//! Shared living-world data and small types: job routines, household stock,
//! mood and memory lines. Used by rtsim and the server villager layer.

use crate::{
    assets::{AssetExt, Ron},
    rtsim::ActorId,
    villagers::VillagerJob,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    sync::OnceLock,
};
use vek::Vec3;

pub const DAYS_PER_YEAR: u32 = 40;
pub const ADULT_AGE_DAYS: u32 = 18 * DAYS_PER_YEAR;
pub const ELDER_AGE_DAYS: u32 = 65 * DAYS_PER_YEAR;
pub const MAX_MEMORY_LINES: usize = 12;

pub type Storehouse = BTreeMap<String, u32>;

pub const SHOP_SHORTFALL: &str = "Shortfall: this shop has nothing to sell.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaleError {
    NoSuchHousehold,
    NotEnoughStock,
    Overflow,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RestockResult {
    pub moved: u32,
    pub shortfall: bool,
}

/// A family household shared by rtsim and the server villager layer.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Household<M = String> {
    pub id: u32,
    #[serde(default)]
    pub place_id: String,
    pub home_pos: Vec3<f32>,
    #[serde(default)]
    pub members: Vec<M>,
    #[serde(default)]
    pub storehouse: Storehouse,
    /// Goods currently on the shop counter. Restocked only from `storehouse`.
    #[serde(default)]
    pub shop_stock: Storehouse,
    #[serde(default)]
    pub coins: u32,
    #[serde(default)]
    pub owner: Option<M>,
}

impl<M> Household<M> {
    pub fn new(id: u32, place_id: String, home_pos: Vec3<f32>, storehouse: Storehouse, shop_stock: Storehouse, coins: u32) -> Self {
        Self {
            id,
            place_id,
            home_pos,
            members: Vec::new(),
            storehouse,
            shop_stock,
            coins,
            owner: None,
        }
    }

    /// Move shop goods from this household's own storehouse to the counter.
    /// Goods are never created, only moved.
    pub fn restock_shop(&mut self, target: &Storehouse) -> RestockResult {
        let mut moved = 0;
        for (item, wanted) in target {
            let have = self.shop_stock.get(item).copied().unwrap_or(0);
            if have >= *wanted {
                continue;
            }
            let need = *wanted - have;
            let available = self.storehouse.get(item).copied().unwrap_or(0);
            let take = available.min(need);
            if take > 0 {
                store_take(&mut self.storehouse, item, take);
                store_add(&mut self.shop_stock, item, take);
                moved += take;
            }
        }
        RestockResult {
            moved,
            shortfall: self.shop_stock.is_empty(),
        }
    }

    pub fn shop_shortfall(&self) -> bool { self.shop_stock.is_empty() }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sex {
    #[default]
    Female,
    Male,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mood {
    pub happiness: i32,
    pub grief: i32,
    pub hunger: i32,
    pub tiredness: i32,
    pub safety: i32,
    pub loneliness: i32,
}

impl Mood {
    pub fn clamp(&mut self) {
        self.happiness = self.happiness.clamp(-500, 1000);
        self.grief = self.grief.clamp(0, 1000);
        self.hunger = self.hunger.clamp(0, 1000);
        self.tiredness = self.tiredness.clamp(0, 1000);
        self.safety = self.safety.clamp(-500, 500);
        self.loneliness = self.loneliness.clamp(0, 1000);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemoryKind {
    MetPlayer,
    Traded,
    SoldGood,
    TownEvent,
    SpouseDied,
    ParentDied,
    ChildDied,
    Married,
    ChildBorn,
    Inherited,
    TaughtRecipe,
}

/// One short memory line. Kept small on purpose; the list is capped.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MemoryLine {
    pub day: u32,
    pub kind: MemoryKind,
    #[serde(default)]
    pub other: Option<ActorId>,
    #[serde(default)]
    pub note: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoutineActivity {
    Wake,
    Work,
    Meal,
    Market,
    Evening,
    Bed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoutinePlace {
    Home,
    Work,
    Market,
    Tavern,
    TownHall,
    Shrine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutineState {
    pub activity: RoutineActivity,
    pub place: RoutinePlace,
    pub block_index: u16,
}

impl Default for RoutineState {
    fn default() -> Self {
        Self {
            activity: RoutineActivity::Bed,
            place: RoutinePlace::Home,
            block_index: 0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoutineBlock {
    pub start_hour: u8,
    pub end_hour: u8,
    pub activity: RoutineActivity,
    pub place: RoutinePlace,
}

impl RoutineBlock {
    pub fn contains(&self, hour: f32) -> bool {
        let hour = hour.rem_euclid(24.0);
        let start = self.start_hour as f32;
        let end = self.end_hour as f32;
        if start < end {
            hour >= start && hour < end
        } else if start > end {
            hour >= start || hour < end
        } else {
            true
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoutineDef {
    pub id: String,
    pub blocks: Vec<RoutineBlock>,
}

impl RoutineDef {
    pub fn state_at(&self, hour: f32) -> Option<RoutineState> {
        self.blocks
            .iter()
            .enumerate()
            .find(|(_, block)| block.contains(hour))
            .map(|(i, block)| RoutineState {
                activity: block.activity,
                place: block.place,
                block_index: i as u16,
            })
    }

    /// Advance a state machine state to the given hour. Returns true if the
    /// block/activity changed.
    pub fn advance(&self, hour: f32, state: &mut RoutineState) -> bool {
        let Some(next) = self.state_at(hour) else {
            return false;
        };
        let changed = *state != next;
        *state = next;
        changed
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ItemAmount {
    pub item: String,
    pub amount: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct JobDef {
    pub id: String,
    pub label_key: String,
    pub routine: String,
    pub workplace: String,
    #[serde(default)]
    pub wage_coins_per_day: u32,
    #[serde(default)]
    pub skill: String,
    /// Goods made by one working day into the household storehouse.
    #[serde(default)]
    pub produces: Vec<ItemAmount>,
    /// Target stock on the shop counter, restocked from the storehouse.
    #[serde(default)]
    pub shop_stock: Vec<ItemAmount>,
}

impl JobDef {
    pub fn shop_target(&self) -> Storehouse {
        let mut target = Storehouse::new();
        for item in &self.shop_stock {
            store_add(&mut target, &item.item, item.amount);
        }
        target
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LifeEventsData {
    #[serde(default = "default_marriage_interval")]
    pub marriage_interval_days: u32,
    #[serde(default = "default_marriage_chance")]
    pub marriage_chance_percent: u32,
    #[serde(default = "default_birth_interval")]
    pub birth_interval_days: u32,
    #[serde(default = "default_birth_chance")]
    pub birth_chance_percent: u32,
    #[serde(default = "default_death_interval")]
    pub death_check_interval_days: u32,
    #[serde(default = "default_adult_death")]
    pub adult_death_chance_percent: u32,
    #[serde(default = "default_elder_death")]
    pub elder_death_chance_percent: u32,
    #[serde(default = "default_mourning_days")]
    pub mourning_days: u32,
    #[serde(default = "default_max_children")]
    pub max_children_per_household: u32,
    #[serde(default = "default_max_birth_age")]
    pub max_birth_age_days: u32,
}

fn default_marriage_interval() -> u32 { 20 }
fn default_marriage_chance() -> u32 { 55 }
fn default_birth_interval() -> u32 { 12 }
fn default_birth_chance() -> u32 { 35 }
fn default_death_interval() -> u32 { 10 }
fn default_adult_death() -> u32 { 2 }
fn default_elder_death() -> u32 { 30 }
fn default_mourning_days() -> u32 { 10 }
fn default_max_children() -> u32 { 5 }
fn default_max_birth_age() -> u32 { 55 * DAYS_PER_YEAR }

impl Default for LifeEventsData {
    fn default() -> Self {
        Self {
            marriage_interval_days: default_marriage_interval(),
            marriage_chance_percent: default_marriage_chance(),
            birth_interval_days: default_birth_interval(),
            birth_chance_percent: default_birth_chance(),
            death_check_interval_days: default_death_interval(),
            adult_death_chance_percent: default_adult_death(),
            elder_death_chance_percent: default_elder_death(),
            mourning_days: default_mourning_days(),
            max_children_per_household: default_max_children(),
            max_birth_age_days: default_max_birth_age(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AgeingData {
    #[serde(default = "default_days_per_year")]
    pub days_per_year: u32,
    #[serde(default = "default_adult_years")]
    pub adult_years: u32,
    #[serde(default = "default_elder_years")]
    pub elder_years: u32,
    #[serde(default)]
    pub base_death_chance_per_year: f32,
    #[serde(default)]
    pub elder_death_chance_per_year: f32,
}

fn default_days_per_year() -> u32 { DAYS_PER_YEAR }
fn default_adult_years() -> u32 { 18 }
fn default_elder_years() -> u32 { 65 }

impl Default for AgeingData {
    fn default() -> Self {
        Self {
            days_per_year: DAYS_PER_YEAR,
            adult_years: 18,
            elder_years: 65,
            base_death_chance_per_year: 0.0,
            elder_death_chance_per_year: 0.0,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct InheritanceData {
    #[serde(default)]
    pub order: Vec<String>,
    #[serde(default)]
    pub spouse_share_percent: u8,
    #[serde(default)]
    pub town_share_percent: u8,
    #[serde(default)]
    pub debt_first: bool,
    #[serde(default)]
    pub teach_to_heir_only: bool,
    #[serde(default)]
    pub min_teach_skill: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MoodLimitsData {
    #[serde(default)]
    pub min: i32,
    #[serde(default)]
    pub max: i32,
    #[serde(default)]
    pub happy_above: i32,
    #[serde(default)]
    pub grieving_above: i32,
    #[serde(default)]
    pub hunger_warn_above: i32,
    #[serde(default)]
    pub grief_decay_per_day: i32,
    #[serde(default)]
    pub hunger_rise_per_day_without_food: i32,
    #[serde(default)]
    pub tiredness_rise_per_work_hour: i32,
    #[serde(default)]
    pub social_block_days_after_spouse_death: u32,
    #[serde(default)]
    pub max_work_slow_percent: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MoodDelta {
    pub reason: String,
    #[serde(default)]
    pub happiness: i32,
    #[serde(default)]
    pub grief: i32,
    #[serde(default)]
    pub hunger: i32,
    #[serde(default)]
    pub tiredness: i32,
    #[serde(default)]
    pub safety: i32,
    #[serde(default)]
    pub loneliness: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HouseholdData {
    #[serde(default)]
    pub food_days_min: u32,
    #[serde(default)]
    pub max_members: u32,
    #[serde(default)]
    pub shop_restock_hour: u8,
    #[serde(default)]
    pub wage_pay_hour: u8,
    #[serde(default)]
    pub coins_per_food_purchase: u32,
    #[serde(default)]
    pub starting_coins: u32,
}

impl Default for HouseholdData {
    fn default() -> Self {
        Self {
            food_days_min: 2,
            max_members: 8,
            shop_restock_hour: 17,
            wage_pay_hour: 18,
            coins_per_food_purchase: 3,
            starting_coins: 80,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NpcLifeData {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub ageing: AgeingData,
    #[serde(default)]
    pub inheritance: InheritanceData,
    #[serde(default)]
    pub mood_limits: MoodLimitsData,
    #[serde(default)]
    pub mood_deltas: Vec<MoodDelta>,
    #[serde(default)]
    pub jobs: Vec<JobDef>,
    #[serde(default)]
    pub routines: Vec<RoutineDef>,
    #[serde(default)]
    pub household: HouseholdData,
    #[serde(default)]
    pub life_events: LifeEventsData,
}

fn default_schema_version() -> u32 { 1 }

impl NpcLifeData {
    pub fn job(&self, id: &str) -> Option<&JobDef> {
        self.jobs.iter().find(|job| job.id == id)
    }

    pub fn routine(&self, id: &str) -> Option<&RoutineDef> {
        self.routines.iter().find(|routine| routine.id == id)
    }

    pub fn routine_for_job(&self, job_id: &str) -> Option<&RoutineDef> {
        let job = self.job(job_id)?;
        self.routine(&job.routine)
    }

    pub fn fallback_routine(&self) -> Option<&RoutineDef> {
        self.routine_for_job("farmer").or_else(|| self.routines.first())
    }

    pub fn routine_state_for_job(&self, job_id: &str, hour: f32) -> Option<RoutineState> {
        self.routine_for_job(job_id)
            .or_else(|| self.fallback_routine())?
            .state_at(hour)
    }
}

pub fn routine_state_for_job(job_id: &str, hour: f32) -> Option<RoutineState> {
    npc_life_data().routine_state_for_job(job_id, hour)
}

pub fn job_def(job_id: &str) -> Option<&'static JobDef> { npc_life_data().job(job_id) }


static NPC_LIFE_DATA: OnceLock<NpcLifeData> = OnceLock::new();

pub fn npc_life_data() -> &'static NpcLifeData {
    NPC_LIFE_DATA.get_or_init(|| {
        Ron::<NpcLifeData>::load_expect("common.living_world.npc_life")
            .read()
            .0
            .clone()
    })
}

/// Map the existing villager job list onto the new living-world job ids.
pub fn job_id_for_villager(job: VillagerJob) -> &'static str {
    match job {
        VillagerJob::Farmer => "farmer",
        VillagerJob::Miner => "miner",
        VillagerJob::Woodcutter => "lumberjack",
        VillagerJob::Blacksmith => "smith",
        VillagerJob::Merchant => "trader",
        VillagerJob::Guard => "guard",
        // Jobs without their own routine use the closest existing routine.
        VillagerJob::Baker | VillagerJob::Butcher | VillagerJob::Fisherman
        | VillagerJob::Innkeeper | VillagerJob::Priest | VillagerJob::TownCrier => "trader",
    }
}

pub fn store_add(store: &mut Storehouse, item: &str, amount: u32) {
    if amount == 0 {
        return;
    }
    *store.entry(item.to_string()).or_insert(0) += amount;
}

pub fn store_take(store: &mut Storehouse, item: &str, amount: u32) -> bool {
    let Some(stock) = store.get_mut(item) else {
        return false;
    };
    if *stock < amount {
        return false;
    }
    *stock -= amount;
    if *stock == 0 {
        store.remove(item);
    }
    true
}
