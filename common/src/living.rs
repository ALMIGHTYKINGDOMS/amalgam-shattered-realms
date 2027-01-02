//! Shared living-world data and small types: job routines, household stock,
//! mood and memory lines. Used by rtsim and the server villager layer.

use crate::{
    assets::{AssetExt, Ron},
    kingdom::{BuildingKind, StructureKind, TownBuildingKind},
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
pub const PRICE_FLOOR_PERCENT: u32 = 50;
pub const PRICE_CEILING_PERCENT: u32 = 200;

/// Price for one item from real shop supply. Scarce stock costs more, plenty
/// costs less, with a floor and a ceiling.
pub fn supply_price(base_price: u32, stock: u32, target: u32) -> u32 {
    if base_price == 0 {
        return 0;
    }
    let target = target.max(1) as u64;
    let stock = stock as u64;
    let percent = if stock <= target {
        100 + ((target - stock) * 100 / target) as u32
    } else {
        let excess = stock - target;
        let drop = (excess * 100 / (target * 2)) as u32;
        100u32.saturating_sub(drop)
    };
    let percent = percent.clamp(PRICE_FLOOR_PERCENT, PRICE_CEILING_PERCENT);
    (base_price.saturating_mul(percent) / 100).max(1)
}

/// Base coin price for a shop item from the villager job goods list.
pub fn item_base_price(item: &str) -> u32 {
    for job in VillagerJob::ALL {
        if let Some(offer) = job.goods().iter().find(|offer| offer.item == item) {
            return offer.price;
        }
    }
    8
}

/// A real building id from the kingdom building lists, or an alias.
pub fn canonical_building_id(id: &str) -> Option<&'static str> {
    let id = id.trim().to_ascii_lowercase();
    let alias = match id.as_str() {
        "forge" => "smithy",
        "shop" => "general_store",
        "mill" => "windmill",
        "market" => "market_square",
        "watchtower" => "barracks",
        "forest" => "sawmill",
        "farm" => "farm",
        "keep" => "town_hall",
        other => other,
    };
    if let Some(kind) = BuildingKind::from_id(alias) {
        return Some(kind.id());
    }
    if let Some(kind) = TownBuildingKind::from_id(alias) {
        return Some(kind.id());
    }
    for kind in [
        StructureKind::Mine,
        StructureKind::Sawmill,
        StructureKind::Quarry,
        StructureKind::Tavern,
        StructureKind::WallSegment,
        StructureKind::Gate,
    ] {
        if kind.id() == alias {
            return Some(kind.id());
        }
    }
    None
}

pub fn building_exists(id: &str) -> bool { canonical_building_id(id).is_some() }

/// Workplace building id for a living-world job id in `npc_life.ron`.
pub fn workplace_for_job(job_id: &str) -> Option<&'static str> {
    let workplace = match job_id {
        "farmer" => "grain_farm",
        "miner" => "mine",
        "lumberjack" => "sawmill",
        "smith" => "smithy",
        "trader" => "market_square",
        "guard" => "barracks",
        "noble" | "king" => "town_hall",
        _ => return None,
    };
    canonical_building_id(workplace)
}

/// Workplace building id for every job name in `docs/amalgam/KINGDOM_JOBS.md`.
pub fn workplace_for_documented_job(name: &str) -> Option<&'static str> {
    let id = match name.trim().to_ascii_lowercase().as_str() {
        "builder" => "town_hall",
        "lumberjack" => "sawmill",
        "miner" => "mine",
        "quarryman" => "quarry",
        "farmer" => "grain_farm",
        "fisher" => "fishing_dock",
        "hunter" => "general_store",
        "herbalist" | "healer" => "healers_clinic",
        "carpenter" | "mason" | "courier" => "warehouse",
        "blacksmith" => "smithy",
        "tailor" => "tailor",
        "cook" | "brewer" => "tavern",
        "enchanter" => "enchanter",
        "baker" => "bakery",
        "innkeeper" | "stablehand" => "inn",
        "shopkeeper" => "general_store",
        "merchant" => "market_square",
        "clerk" | "captain" => "town_hall",
        "teacher" => "school",
        "bard" | "actor" => "drama_stage",
        "guard" | "militia" | "archer" | "knight" => "barracks",
        _ => return None,
    };
    canonical_building_id(id)
}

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
    /// Per-item stock target for the shop counter.
    #[serde(default)]
    pub shop_target: Storehouse,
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
            shop_target: Storehouse::new(),
            coins,
            owner: None,
        }
    }

    /// Current price for one item, driven by the counter stock against its
    /// target. Scarce costs more; plenty costs less; floor and ceiling apply.
    pub fn price_for(&self, item: &str) -> u32 {
        let stock = self.shop_stock.get(item).copied().unwrap_or(0);
        let target = self.shop_target.get(item).copied().unwrap_or(10);
        supply_price(item_base_price(item), stock, target)
    }

    /// Price list for every item this shop has ever stocked.
    pub fn shop_prices(&self) -> BTreeMap<String, u32> {
        let mut items: Vec<String> = self
            .shop_target
            .keys()
            .chain(self.shop_stock.keys())
            .cloned()
            .collect();
        items.sort();
        items.dedup();
        items
            .into_iter()
            .map(|item| {
                let price = self.price_for(&item);
                (item, price)
            })
            .collect()
    }

    /// Average supply price factor for the existing Good-based trade window.
    pub fn supply_multiplier(&self) -> f32 {
        let mut total = 0u32;
        let mut count = 0u32;
        for (item, target) in &self.shop_target {
            if *target == 0 {
                continue;
            }
            let base = item_base_price(item).max(1);
            let price = self.price_for(item);
            total += price * 100 / base;
            count += 1;
        }
        if count == 0 {
            1.0
        } else {
            (total as f32 / count as f32 / 100.0).clamp(0.5, 2.0)
        }
    }

    /// Add another household's goods, stock and coins into this one.
    pub fn merge_from(&mut self, from: &Household<M>)
    where M: Clone + PartialEq {
        for (item, amount) in &from.storehouse {
            store_add(&mut self.storehouse, item, *amount);
        }
        for (item, amount) in &from.shop_stock {
            store_add(&mut self.shop_stock, item, *amount);
        }
        for (item, amount) in &from.shop_target {
            let slot = self.shop_target.entry(item.clone()).or_insert(0);
            if *amount > *slot {
                *slot = *amount;
            }
        }
        self.coins = self.coins.saturating_add(from.coins);
        for member in &from.members {
            if !self.members.contains(member) {
                self.members.push(member.clone());
            }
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

/// One realm trade shipment carried from one household to another. Coins stay
/// in the two households and move on arrival; goods are removed from the
/// source storehouse when the caravan leaves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Caravan {
    pub id: u32,
    pub from_household: u32,
    pub to_household: u32,
    pub from_place: String,
    pub to_place: String,
    pub item: String,
    pub amount: u32,
    pub coins: u32,
    pub depart_day: u32,
    pub arrive_day: u32,
}

/// Send a caravan. Returns None when the source lacks goods or the buyer
/// cannot pay. The goods leave the source storehouse at once.
pub fn dispatch_caravan<M>(
    id: u32,
    from: &mut Household<M>,
    to: &Household<M>,
    item: &str,
    amount: u32,
    price_per_item: u32,
    depart_day: u32,
    travel_days: u32,
) -> Option<Caravan> {
    if amount == 0 || from.id == to.id {
        return None;
    }
    let coins = amount.checked_mul(price_per_item.max(1))?;
    if to.coins < coins {
        return None;
    }
    if !store_take(&mut from.storehouse, item, amount) {
        return None;
    }
    Some(Caravan {
        id,
        from_household: from.id,
        to_household: to.id,
        from_place: from.place_id.clone(),
        to_place: to.place_id.clone(),
        item: item.to_string(),
        amount,
        coins,
        depart_day,
        arrive_day: depart_day.saturating_add(travel_days.max(1)),
    })
}

/// Deliver a caravan. Moves coins from buyer to seller and adds the goods to
/// the buyer storehouse. Returns false when the buyer no longer has the coins;
/// the caller can keep the caravan and try again later.
pub fn arrive_caravan<M>(
    caravan: &Caravan,
    from: &mut Household<M>,
    to: &mut Household<M>,
) -> bool {
    if from.id != caravan.from_household || to.id != caravan.to_household {
        return false;
    }
    if to.coins < caravan.coins {
        return false;
    }
    to.coins -= caravan.coins;
    from.coins = from.coins.saturating_add(caravan.coins);
    store_add(&mut to.storehouse, &caravan.item, caravan.amount);
    true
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

/// SplitMix64 step, used by the shared slow life-event clock.
pub fn life_hash(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

pub const LIFE_SEED: u64 = 0x9e37_79b9_7f4a_7c15;

/// Shared deterministic 0..100 roll for slow life events. Both rtsim and the
/// server use this exact function so the same day seed gives the same chance.
pub fn life_roll(seed: u64, day: u32, salt: u64) -> u32 {
    (life_hash(seed ^ (day as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ salt) % 100) as u32
}

/// Hash a text id into a salt for `life_roll`.
pub fn text_salt(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |a, b| {
        (a ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

pub fn event_due(day: u32, interval_days: u32) -> bool {
    interval_days > 0 && day % interval_days == 0
}

pub fn death_chance_for_age(age_days: u32, events: &LifeEventsData) -> u32 {
    if age_days >= ELDER_AGE_DAYS {
        events.elder_death_chance_percent
    } else if age_days >= ADULT_AGE_DAYS {
        events.adult_death_chance_percent
    } else {
        0
    }
}

pub fn can_marry_pair(
    events: &LifeEventsData,
    age_a: u32,
    sex_a: Sex,
    age_b: u32,
    sex_b: Sex,
    same_town: bool,
    close_kin: bool,
) -> bool {
    let _ = events;
    same_town
        && !close_kin
        && sex_a != sex_b
        && age_a >= ADULT_AGE_DAYS
        && age_b >= ADULT_AGE_DAYS
        && age_a <= 70 * DAYS_PER_YEAR
        && age_b <= 70 * DAYS_PER_YEAR
}

pub fn birth_allowed(
    events: &LifeEventsData,
    mother_age: u32,
    father_age: u32,
    child_count: usize,
) -> bool {
    mother_age >= ADULT_AGE_DAYS
        && mother_age <= events.max_birth_age_days
        && father_age >= ADULT_AGE_DAYS
        && child_count < events.max_children_per_household as usize
}

/// One shared ageing step: grow one day, fade grief, clamp mood.
pub fn age_one_day(age_days: &mut u32, mood: &mut Mood, limits: &MoodLimitsData) {
    *age_days = age_days.saturating_add(1);
    mood.grief = (mood.grief - limits.grief_decay_per_day).max(0);
    mood.clamp();
}

/// Add a death or wedding mood change using the data table when present.
pub fn apply_mood_reason(mood: &mut Mood, reason: &str, data: &NpcLifeData) {
    if let Some(delta) = data.mood_deltas.iter().find(|delta| delta.reason == reason) {
        mood.happiness += delta.happiness;
        mood.grief += delta.grief;
        mood.hunger += delta.hunger;
        mood.tiredness += delta.tiredness;
        mood.safety += delta.safety;
        mood.loneliness += delta.loneliness;
    }
    mood.clamp();
}

pub fn push_memory(
    memories: &mut Vec<MemoryLine>,
    day: u32,
    kind: MemoryKind,
    other: Option<ActorId>,
    note: &str,
) {
    if memories.len() >= MAX_MEMORY_LINES {
        memories.remove(0);
    }
    memories.push(MemoryLine {
        day,
        kind,
        other,
        note: note.to_string(),
    });
}

pub fn memory_kind_label(kind: MemoryKind) -> &'static str {
    match kind {
        MemoryKind::MetPlayer => "met a traveller",
        MemoryKind::Traded => "traded goods",
        MemoryKind::SoldGood => "sold goods",
        MemoryKind::TownEvent => "town news",
        MemoryKind::SpouseDied => "my spouse died",
        MemoryKind::ParentDied => "my parent died",
        MemoryKind::ChildDied => "my child died",
        MemoryKind::Married => "I was married",
        MemoryKind::ChildBorn => "a child was born to my family",
        MemoryKind::Inherited => "I inherited a home",
        MemoryKind::TaughtRecipe => "I learned a recipe",
    }
}

pub fn mood_label(mood: &Mood) -> &'static str {
    if mood.grief > 200 {
        "grieving"
    } else if mood.hunger > 600 {
        "hungry"
    } else if mood.tiredness > 600 {
        "tired"
    } else if mood.happiness >= 550 {
        "happy"
    } else if mood.happiness < 0 {
        "low"
    } else {
        "calm"
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NpcQuestion {
    Name,
    Household,
    Job,
    Workplace,
    MoodToday,
    DoingNow,
    Memory,
    District,
    Tax,
    Loyalty,
    Crime,
    Jail,
    Dues,
    Prices,
}

impl NpcQuestion {
    pub const ALL: [NpcQuestion; 14] = [
        NpcQuestion::Name,
        NpcQuestion::Household,
        NpcQuestion::Job,
        NpcQuestion::Workplace,
        NpcQuestion::MoodToday,
        NpcQuestion::DoingNow,
        NpcQuestion::Memory,
        NpcQuestion::District,
        NpcQuestion::Tax,
        NpcQuestion::Loyalty,
        NpcQuestion::Crime,
        NpcQuestion::Jail,
        NpcQuestion::Dues,
        NpcQuestion::Prices,
    ];

    pub fn id(self) -> &'static str {
        match self {
            NpcQuestion::Name => "name",
            NpcQuestion::Household => "household",
            NpcQuestion::Job => "job",
            NpcQuestion::Workplace => "workplace",
            NpcQuestion::MoodToday => "mood_today",
            NpcQuestion::DoingNow => "doing_now",
            NpcQuestion::Memory => "memory",
            NpcQuestion::District => "district",
            NpcQuestion::Tax => "tax",
            NpcQuestion::Loyalty => "loyalty",
            NpcQuestion::Crime => "crime",
            NpcQuestion::Jail => "jail",
            NpcQuestion::Dues => "dues",
            NpcQuestion::Prices => "prices",
        }
    }

    pub fn question(self) -> &'static str {
        match self {
            NpcQuestion::Name => "What is your name?",
            NpcQuestion::Household => "Who is in your household?",
            NpcQuestion::Job => "What is your job?",
            NpcQuestion::Workplace => "Where do you work?",
            NpcQuestion::MoodToday => "How do you feel today?",
            NpcQuestion::DoingNow => "What are you doing now?",
            NpcQuestion::Memory => "What do you remember?",
            NpcQuestion::District => "What district do you rule?",
            NpcQuestion::Tax => "What is the tax rate?",
            NpcQuestion::Loyalty => "How loyal is the district?",
            NpcQuestion::Crime => "How much crime is there?",
            NpcQuestion::Jail => "Who is in the jail?",
            NpcQuestion::Dues => "What are the guild dues?",
            NpcQuestion::Prices => "What are guild prices?",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|q| q.id() == id.trim().to_ascii_lowercase())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scarce_costs_more_and_plentiful_costs_less_with_floor_and_ceiling() {
        let base = 20;
        let target = 10;
        let scarce = supply_price(base, 0, target);
        let low = supply_price(base, 2, target);
        let normal = supply_price(base, target, target);
        let plenty = supply_price(base, 20, target);
        let flooded = supply_price(base, 10_000, target);
        assert_eq!(normal, base);
        assert_eq!(scarce, base * PRICE_CEILING_PERCENT / 100);
        assert_eq!(plenty, plenty.min(low).max(normal / 2));
        assert!(low > normal, "low stock {low} should cost more than {normal}");
        assert!(scarce >= low, "empty shop {scarce} should cost at least {low}");
        assert!(plenty < normal, "plenty {plenty} should cost less than {normal}");
        assert_eq!(flooded, base * PRICE_FLOOR_PERCENT / 100);
    }

    #[test]
    fn caravan_dispatch_and_arrival_move_stock_and_conserve_coins() {
        let mut from: Household<String> = Household::new(
            1,
            "smith_town".to_string(),
            Vec3::zero(),
            Storehouse::from([("common.items.weapons.sword.iron_sword".to_string(), 10)]),
            Storehouse::new(),
            0,
        );
        let mut to: Household<String> = Household::new(
            2,
            "farm_town".to_string(),
            Vec3::zero(),
            Storehouse::new(),
            Storehouse::new(),
            100,
        );
        let item = "common.items.weapons.sword.iron_sword";
        let caravan = dispatch_caravan(7, &mut from, &to, item, 2, 15, 5, 2).unwrap();
        assert_eq!(caravan.arrive_day, 7);
        assert_eq!(from.storehouse.get(item), Some(&8));
        assert_eq!(to.storehouse.get(item), None);
        assert_eq!(from.coins + to.coins, 100);
        assert!(arrive_caravan(&caravan, &mut from, &mut to));
        assert_eq!(to.storehouse.get(item), Some(&2));
        assert_eq!(to.coins, 70);
        assert_eq!(from.coins, 30);
        assert_eq!(from.coins + to.coins, 100);
    }
}
