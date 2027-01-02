//! Overworld villagers: people spawn when a player comes near a place, do
//! their job by day, go home at night, save to disk, sell local goods, speak
//! a voice line and guards fight nearby hostiles.
//!
//! The roster and prices come from `common::villagers`, so the same place
//! always has the same people. The saved file keeps their alive state and last
//! position between server runs.

use common::{
    comp::{
        self, Agent, Alignment, Body, CharacterActivity, CharacterState, Controller, Energy,
        Health, Inventory, Ori, Poise, Pos, Scale, SkillSet, Stats, Vel,
        agent::{Behavior, BehaviorCapability, Mark, Target, TradingBehavior},
        body::humanoid,
        inventory::{loadout_builder::LoadoutBuilder, slot::EquipSlot},
        item::Item,
    },
    event::{DeleteEvent, EventBus},
    living::{
        ADULT_AGE_DAYS, Household, RoutinePlace, SHOP_SHORTFALL, Storehouse, job_def,
        npc_life_data, store_add, store_take,
    },
    resources::{Time, TimeOfDay},
    rtsim::NpcActivity,
    trade::{SiteId, SitePrices},
    uid::IdMaps,
    villagers::{
        PlaceInfo, PlaceKind, RealmStyle, Villager, VillagerJob, hour_from_time_of_day,
        nearest_hostile, plan_families, plan_residents, site_prices,
    },
};
use common_ecs::{Job, Origin, Phase, System};
use serde::{Deserialize, Serialize};
use specs::{
    Builder, Entities, Entity, Join, LazyUpdate, Read, ReadExpect, ReadStorage, WriteExpect,
    WriteStorage,
};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use tracing::warn;
use vek::Vec3;

use crate::client::Client;

const COIN_ITEM: &str = "common.items.utility.coins";
const SPAWN_MARGIN: f32 = 96.0;
const DESPAWN_MARGIN: f32 = 150.0;
const GUARD_RANGE: f32 = 28.0;

fn default_purse() -> u32 { 1000 }

#[derive(Clone, Debug, Serialize, Deserialize)]
struct VillagerSave {
    villagers: Vec<Villager>,
    #[serde(default)]
    households: BTreeMap<u32, Household<String>>,
    #[serde(default = "default_purse")]
    kingdom_purse: u32,
    #[serde(default)]
    next_household_id: u32,
}

/// Old round-one save shape: one household record keyed by villager id.
#[derive(Deserialize)]
struct LegacyVillagerHousehold {
    #[serde(default)]
    home: Vec3<f32>,
    #[serde(default)]
    members: Vec<String>,
    #[serde(default)]
    storehouse: BTreeMap<String, u32>,
    #[serde(default)]
    coins: u32,
}

#[derive(Deserialize)]
struct LegacyVillagerSave {
    villagers: Vec<Villager>,
    #[serde(default)]
    households: BTreeMap<String, LegacyVillagerHousehold>,
}

#[derive(Clone, Debug)]
struct SpawnedVillager {
    entity: Entity,
    villager_id: String,
}

#[derive(Clone, Debug)]
struct LiveVillager {
    place_id: String,
    villager_id: String,
    villager: Villager,
}

/// Survives on the server ECS and is saved under the server data dir.
pub struct VillagerStore {
    path: PathBuf,
    world_seed: Option<u32>,
    infos: Vec<PlaceInfo>,
    rosters: HashMap<String, Vec<Villager>>,
    spawned: HashMap<String, Vec<SpawnedVillager>>,
    live: HashMap<Entity, LiveVillager>,
    saved_pool: HashMap<String, Villager>,
    households: BTreeMap<u32, Household<String>>,
    kingdom_purse: u32,
    next_household_id: u32,
    last_day: u64,
    dirty: bool,
    last_save: Instant,
}

impl Default for VillagerStore {
    fn default() -> Self { Self::load_from(PathBuf::new()) }
}

impl VillagerStore {
    pub fn load_from(path: PathBuf) -> Self {
        let text = fs::read_to_string(&path).ok();
        let (villagers, households, kingdom_purse, next_household_id) = text
            .as_deref()
            .map(parse_villager_save)
            .unwrap_or_else(|| (Vec::new(), BTreeMap::new(), default_purse(), 1));
        let saved_pool = villagers
            .into_iter()
            .map(|v| (v.id.clone(), v))
            .collect();
        Self {
            path,
            world_seed: None,
            infos: Vec::new(),
            rosters: HashMap::new(),
            spawned: HashMap::new(),
            live: HashMap::new(),
            saved_pool,
            households,
            kingdom_purse,
            next_household_id,
            last_day: 0,
            dirty: false,
            last_save: Instant::now(),
        }
    }

    #[cfg(test)]
    pub fn test_default() -> Self {
        Self::load_from(PathBuf::new())
    }

    fn write(&self) -> std::io::Result<()> {
        if self.path.as_os_str().is_empty() {
            return Ok(());
        }
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut villagers = Vec::new();
        for info in &self.infos {
            if let Some(roster) = self.rosters.get(&info.id) {
                villagers.extend(roster.iter().cloned());
            }
        }
        let text = serde_json::to_string_pretty(&VillagerSave {
            villagers,
            households: self.households.clone(),
            kingdom_purse: self.kingdom_purse,
            next_household_id: self.next_household_id,
        })
        .map_err(|error| std::io::Error::other(error.to_string()))?;
        fs::write(&self.path, text)
    }

    fn save_if_due(&mut self) {
        if self.path.as_os_str().is_empty() {
            return;
        }
        if self.dirty && self.last_save.elapsed() > Duration::from_secs(3) {
            if let Err(error) = self.write() {
                warn!(?error, "Could not save villagers");
            }
            self.dirty = false;
            self.last_save = Instant::now();
        }
    }


    /// Build place descriptions and rosters once for the loaded world. Any
    /// saved alive state and last position is restored here.
    fn ensure_world(&mut self, world: &world::World) {
        let seed = world.overworld_places().seed;
        if self.world_seed == Some(seed) && !self.infos.is_empty() {
            return;
        }
        self.infos = world
            .overworld_places()
            .places
            .iter()
            .enumerate()
            .map(|(i, place)| place.villager_info(seed, i))
            .collect();
        self.rosters.clear();
        self.spawned.clear();
        self.live.clear();
        for info in self.infos.clone() {
            let mut roster = plan_residents(&info);
            let groups = plan_families(&mut roster);
            for planned in &mut roster {
                if let Some(saved) = self.saved_pool.get(&planned.id) {
                    planned.alive = saved.alive;
                    planned.last_pos = saved.last_pos;
                    if saved.household.is_some() {
                        planned.household = saved.household;
                        planned.spouse = saved.spouse.clone();
                        planned.children = saved.children.clone();
                        planned.parents = saved.parents.clone();
                        planned.age_days = saved.age_days;
                        planned.sex = saved.sex;
                        planned.coins = saved.coins;
                    }
                }
            }
            self.assign_family_households(&info.id, &mut roster, &groups);
            self.rosters.insert(info.id.clone(), roster);
        }
        self.world_seed = Some(seed);
        self.dirty = true;
    }

    /// Make sure every planned family group points at one shared household.
    fn assign_family_households(
        &mut self,
        place_id: &str,
        roster: &mut [Villager],
        groups: &[Vec<String>],
    ) {
        for group in groups {
            let existing = group
                .iter()
                .find_map(|id| {
                    roster
                        .iter()
                        .find(|v| &v.id == id)
                        .and_then(|v| v.household)
                })
                .filter(|hh| self.households.contains_key(hh));
            let members: Vec<&Villager> = roster
                .iter()
                .filter(|v| group.iter().any(|id| id == &v.id))
                .collect();
            let Some(first) = members.first() else {
                continue;
            };
            let hh_id = if let Some(hh_id) = existing {
                hh_id
            } else {
                let hh_id = self.next_household_id.max(1);
                self.next_household_id = hh_id + 1;
                let mut storehouse = Storehouse::new();
                let mut shop_stock = Storehouse::new();
                for villager in &members {
                    if let Some(job) = job_def(villager.job.life_job_id()) {
                        let target = job.shop_target();
                        for (item, amount) in &target {
                            store_add(&mut storehouse, item, amount.saturating_mul(3));
                            let slot = shop_stock.entry(item.clone()).or_insert(0);
                            if *amount > *slot {
                                *slot = *amount;
                            }
                        }
                        for item in &job.produces {
                            store_add(&mut storehouse, &item.item, item.amount.saturating_mul(2));
                        }
                    }
                }
                let mut household = Household::new(
                    hh_id,
                    place_id.to_string(),
                    household_home(first),
                    storehouse,
                    shop_stock,
                    600,
                );
                household.members = group.clone();
                household.owner = Some(group[0].clone());
                self.households.insert(hh_id, household);
                hh_id
            };
            if let Some(household) = self.households.get_mut(&hh_id) {
                for id in group {
                    if !household.members.contains(id) {
                        household.members.push(id.clone());
                    }
                }
                if household.owner.is_none() {
                    household.owner = Some(group[0].clone());
                }
            }
            for villager in roster.iter_mut() {
                if group.iter().any(|id| id == &villager.id) {
                    villager.household = Some(hh_id);
                }
            }
        }
        // Fallback for any villager not in a group (for example odd old saves).
        let missing: Vec<String> = roster
            .iter()
            .filter(|v| v.household.is_none_or(|hh| !self.households.contains_key(&hh)))
            .map(|v| v.id.clone())
            .collect();
        for id in missing {
            let hh_id = self.next_household_id.max(1);
            self.next_household_id = hh_id + 1;
            if let Some(villager) = roster.iter_mut().find(|v| v.id == id) {
                let household = Household::new(
                    hh_id,
                    place_id.to_string(),
                    household_home(villager),
                    Storehouse::new(),
                    Storehouse::new(),
                    200,
                );
                let mut household = household;
                household.members.push(id.clone());
                household.owner = Some(id.clone());
                self.households.insert(hh_id, household);
                villager.household = Some(hh_id);
            }
        }
    }

    fn info(&self, place_id: &str) -> Option<&PlaceInfo> {
        self.infos.iter().find(|info| info.id == place_id)
    }

    fn villager_mut(&mut self, place_id: &str, villager_id: &str) -> Option<&mut Villager> {
        self.rosters
            .get_mut(place_id)?
            .iter_mut()
            .find(|v| v.id == villager_id)
    }

    fn store_position(&mut self, place_id: &str, villager_id: &str, pos: Vec3<f32>, alive: bool) {
        if let Some(v) = self.villager_mut(place_id, villager_id) {
            v.last_pos = Some(pos);
            v.alive = alive;
            self.dirty = true;
        }
    }

    pub fn villager_for_entity(&self, entity: Entity) -> Option<&Villager> {
        self.live.get(&entity).map(|live| &live.villager)
    }

    pub fn is_villager(&self, entity: Entity) -> bool { self.live.contains_key(&entity) }

    /// Update the family household's shop counter/storehouse/coins after a
    /// completed player trade. `given` left the villager, `received` went to
    /// them.
    pub fn record_trade(
        &mut self,
        entity: Entity,
        given: &[(String, u32)],
        received: &[(String, u32)],
    ) {
        let Some(hh_id) = self
            .live
            .get(&entity)
            .and_then(|live| live.villager.household)
        else {
            return;
        };
        let Some(household) = self.households.get_mut(&hh_id) else {
            return;
        };
        apply_household_trade(household, given, received);
        self.dirty = true;
    }

    /// Once per in-game day: wages, work goods, shop restock from own
    /// storehouse, and villagers buying food from each other. Coins and goods
    /// are only moved between purses, never created.
    pub fn daily_tick(&mut self, day: u64) {
        if self.last_day == day || day == 0 {
            return;
        }
        self.last_day = day;
        let life = npc_life_data();
        let price = life.household.coins_per_food_purchase.max(1);
        let all_goods = |roster: &[Villager], v: &Villager| {
            let _ = roster;
            job_def(v.job.life_job_id()).map(|job| job.shop_target())
        };

        // Wages and work production.
        for roster in self.rosters.values_mut() {
            for v in roster.iter_mut().filter(|v| v.alive) {
                v.age_days = v.age_days.saturating_add(1);
                if v.age_days < ADULT_AGE_DAYS {
                    continue;
                }
                let Some(job) = job_def(v.job.life_job_id()) else {
                    continue;
                };
                let wage = job.wage_coins_per_day;
                let Some(hh_id) = v.household else {
                    continue;
                };
                let mut paid = false;
                if let Some(hh) = self.households.get_mut(&hh_id) {
                    if hh.coins >= wage {
                        hh.coins = hh.coins.saturating_sub(wage);
                        paid = true;
                    }
                    for item in &job.produces {
                        if item.amount > 0 {
                            store_add(&mut hh.storehouse, &item.item, item.amount);
                        }
                    }
                }
                if !paid && self.kingdom_purse >= wage {
                    self.kingdom_purse = self.kingdom_purse.saturating_sub(wage);
                    paid = true;
                }
                if paid {
                    v.coins = v.coins.saturating_add(wage);
                }
            }
        }

        // Restock shop counters from each household's own storehouse.
        let mut targets: HashMap<u32, Storehouse> = HashMap::new();
        for roster in self.rosters.values() {
            for v in roster.iter().filter(|v| v.alive) {
                let Some(hh_id) = v.household else {
                    continue;
                };
                if let Some(target) = all_goods(roster, v) {
                    let entry = targets.entry(hh_id).or_default();
                    for (item, amount) in target {
                        let slot = entry.entry(item).or_insert(0);
                        if amount > *slot {
                            *slot = amount;
                        }
                    }
                }
            }
        }
        for (hh_id, target) in targets {
            if let Some(hh) = self.households.get_mut(&hh_id) {
                hh.restock_shop(&target);
                self.dirty = true;
            }
        }

        // Food purchases between households.
        let hh_ids: Vec<u32> = self.households.keys().copied().collect();
        for roster in self.rosters.values_mut() {
            for v in roster.iter_mut() {
                if !v.alive || v.age_days < ADULT_AGE_DAYS || v.coins < price {
                    continue;
                }
                let Some(buyer_hh) = v.household else {
                    continue;
                };
                let mut sale = None;
                for seller_hh in hh_ids.iter().copied() {
                    if seller_hh == buyer_hh {
                        continue;
                    }
                    if let Some(hh) = self.households.get(&seller_hh)
                        && let Some(item) = hh
                            .storehouse
                            .iter()
                            .find(|(item, amount)| {
                                **amount > 0 && item.starts_with("common.items.food.")
                            })
                            .map(|(item, _)| item.clone())
                    {
                        sale = Some((seller_hh, item));
                        break;
                    }
                }
                let Some((seller_hh, item)) = sale else {
                    continue;
                };
                if self
                    .households
                    .get_mut(&seller_hh)
                    .is_some_and(|hh| store_take(&mut hh.storehouse, &item, 1))
                {
                    if let Some(hh) = self.households.get_mut(&seller_hh) {
                        hh.coins = hh.coins.saturating_add(price);
                    }
                    if let Some(hh) = self.households.get_mut(&buyer_hh) {
                        store_add(&mut hh.storehouse, &item, 1);
                    }
                    v.coins = v.coins.saturating_sub(price);
                    self.dirty = true;
                }
            }
        }
        self.dirty = true;
    }

    pub fn prices_for_entity(&self, entity: Entity) -> Option<SitePrices> {
        let live = self.live.get(&entity)?;
        let info = self.info(&live.place_id)?;
        Some(site_prices(info))
    }

    /// Line said when a player talks to a villager. The town crier also names
    /// nearby places with news or quests.
    pub fn talk_line(&self, entity: Entity) -> Option<String> {
        let live = self.live.get(&entity)?;
        if live.villager.trades()
            && live
                .villager
                .household
                .and_then(|hh| self.households.get(&hh))
                .is_some_and(|hh| hh.shop_shortfall())
        {
            return Some(SHOP_SHORTFALL.to_string());
        }
        if live.villager.job != VillagerJob::TownCrier {
            return Some(live.villager.voice.clone());
        }
        let place = self.info(&live.place_id)?;
        let mut nearby = self
            .infos
            .iter()
            .filter(|info| info.id != place.id && info.kind != PlaceKind::Other)
            .collect::<Vec<_>>();
        nearby.sort_by_key(|info| {
            (info.center.x - place.center.x).pow(2) + (info.center.y - place.center.y).pow(2)
        });
        let mut parts = Vec::new();
        for info in nearby.into_iter().take(3) {
            let dx = info.center.x - place.center.x;
            let dy = info.center.y - place.center.y;
            let dir = if dx.abs() > dy.abs() * 2 {
                if dx >= 0 { "east" } else { "west" }
            } else if dy.abs() > dx.abs() * 2 {
                if dy >= 0 { "north" } else { "south" }
            } else if dx >= 0 && dy >= 0 {
                "north-east"
            } else if dx >= 0 {
                "south-east"
            } else if dy >= 0 {
                "north-west"
            } else {
                "south-west"
            };
            let dist = ((dx as f32).hypot(dy as f32)).round() as i32;
            parts.push(format!(
                "{} {} is {} m {}",
                place_label(info.kind),
                info.name,
                dist,
                dir
            ));
        }
        if parts.is_empty() {
            Some(format!(
                "Hear the news of {}! Quests are posted at the square.",
                place.name
            ))
        } else {
            Some(format!(
                "Hear the news of {}! Quests and news nearby: {}.",
                place.name,
                parts.join("; ")
            ))
        }
    }
}

fn parse_villager_save(
    text: &str,
) -> (Vec<Villager>, BTreeMap<u32, Household<String>>, u32, u32) {
    if let Ok(save) = serde_json::from_str::<VillagerSave>(text) {
        let next = save
            .next_household_id
            .max(save.households.keys().next_back().map_or(1, |id| id + 1));
        return (save.villagers, save.households, save.kingdom_purse, next);
    }
    if let Ok(legacy) = serde_json::from_str::<LegacyVillagerSave>(text) {
        let mut households = BTreeMap::new();
        let mut by_member = HashMap::new();
        let mut next_id = 1u32;
        for (member_id, old) in legacy.households {
            let id = next_id;
            next_id += 1;
            let members = if old.members.is_empty() {
                vec![member_id.clone()]
            } else {
                old.members
            };
            let mut household = Household::new(
                id,
                String::new(),
                old.home,
                old.storehouse,
                Storehouse::new(),
                old.coins,
            );
            household.owner = members.first().cloned();
            household.members = members.clone();
            for member in &members {
                by_member.insert(member.clone(), id);
            }
            households.insert(id, household);
        }
        let mut villagers = legacy.villagers;
        for v in &mut villagers {
            if v.household.is_none() {
                v.household = by_member.get(&v.id).copied();
            }
        }
        return (villagers, households, default_purse(), next_id);
    }
    (Vec::new(), BTreeMap::new(), default_purse(), 1)
}

fn household_home(villager: &Villager) -> Vec3<f32> { villager.home }

fn apply_household_trade(
    household: &mut Household<String>,
    given: &[(String, u32)],
    received: &[(String, u32)],
) {
    for (item, qty) in given {
        if item == COIN_ITEM {
            household.coins = household.coins.saturating_sub(*qty);
        } else if !store_take(&mut household.shop_stock, item, *qty) {
            store_take(&mut household.storehouse, item, *qty);
        }
    }
    for (item, qty) in received {
        if item == COIN_ITEM {
            household.coins = household.coins.saturating_add(*qty);
        } else if *qty > 0 {
            store_add(&mut household.storehouse, item, *qty);
        }
    }
}

fn place_label(kind: PlaceKind) -> &'static str {
    match kind {
        PlaceKind::Village => "village",
        PlaceKind::Town => "town",
        PlaceKind::City => "city",
        PlaceKind::Capital => "capital",
        PlaceKind::Farmstead => "farmstead",
        PlaceKind::Shrine => "shrine",
        PlaceKind::Watchtower => "watchtower",
        PlaceKind::Dock => "dock",
        PlaceKind::Other => "place",
    }
}

fn seed_hash(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5u32, |a, b| {
        (a ^ b as u32).wrapping_mul(0x0100_0193)
    })
}

fn build_agent(villager: &Villager, body: &Body) -> Agent {
    let mut behavior = Behavior::default();
    behavior.allow(BehaviorCapability::SPEAK);
    if villager.trades() {
        behavior.allow(BehaviorCapability::TRADE);
        behavior.trading_behavior = TradingBehavior::RequireBalanced {
            trade_site: SiteId::MAX,
        };
    }
    let mut agent = Agent::from_body(body)
        .with_behavior(behavior)
        .with_patrol_origin(villager.work)
        .with_no_flee_if(true)
        .with_idle_wander_factor(0.12)
        .with_aggro_range_multiplier(if villager.job == VillagerJob::Guard {
            1.25
        } else {
            0.5
        });
    if villager.job == VillagerJob::Guard {
        agent.mark = Some(Mark::Guard);
    } else if villager.trades() {
        agent.mark = Some(Mark::Merchant);
    }
    agent
}

fn build_inventory(
    villager: &Villager,
    body: &Body,
    time: &Time,
    household: Option<&Household<String>>,
) -> Inventory {
    let mut rng = rand::rng();
    let loadout = LoadoutBuilder::empty()
        .with_asset_expect(villager.job.loadout_asset(), &mut rng, None)
        .build();
    let mut inventory = Inventory::with_loadout(loadout, *body);
    if !RealmStyle::keeps_uniform(villager.job) {
        let _ = inventory.replace_loadout_item(
            EquipSlot::Armor(comp::inventory::slot::ArmorSlot::Chest),
            Some(Item::new_from_asset_expect(villager.realm.shirt_asset())),
            *time,
        );
    }
    let mut add = |asset: &str, amount: u32| {
        if amount == 0 {
            return;
        }
        let mut item = Item::new_from_asset_expect(asset);
        if item.set_amount(amount).is_ok() {
            let _ = inventory.push(item);
        }
    };
    if villager.trades() {
        if let Some(household) = household {
            add(COIN_ITEM, household.coins);
            for (item, stock) in &household.shop_stock {
                add(item, *stock);
            }
        } else {
            add(COIN_ITEM, 600);
            for offer in villager.goods() {
                add(offer.item, offer.stock);
            }
        }
    }
    inventory
}

fn work_patrol_pos(villager: &Villager, time_secs: f64) -> Vec3<f32> {
    let radius = match villager.job {
        VillagerJob::Guard => 9.0,
        VillagerJob::Blacksmith
        | VillagerJob::Baker
        | VillagerJob::Butcher
        | VillagerJob::Merchant
        | VillagerJob::Innkeeper
        | VillagerJob::Priest
        | VillagerJob::TownCrier => 0.9,
        _ => 2.8,
    };
    let phase = (seed_hash(&villager.id) % 360) as f32 * 0.017_453_3;
    let angle = (time_secs * 0.035) as f32 + phase;
    villager.work
        + Vec3::new(angle.cos() * radius, angle.sin() * radius, 0.0)
}

#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (
        Entities<'a>,
        Read<'a, LazyUpdate>,
        Read<'a, Time>,
        ReadExpect<'a, TimeOfDay>,
        ReadExpect<'a, Arc<world::World>>,
        WriteExpect<'a, IdMaps>,
        Read<'a, EventBus<DeleteEvent>>,
        ReadStorage<'a, Pos>,
        ReadStorage<'a, Client>,
        ReadStorage<'a, Alignment>,
        ReadStorage<'a, Health>,
        WriteStorage<'a, Agent>,
        WriteExpect<'a, VillagerStore>,
    );

    const NAME: &'static str = "villagers";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (
            entities,
            lazy,
            time,
            time_of_day,
            world,
            mut id_maps,
            delete_events,
            positions,
            clients,
            alignments,
            healths,
            mut agents,
            mut store,
        ): Self::SystemData,
    ) {
        store.ensure_world(&world);
        let day = (time.0 / 86_400.0) as u64;
        store.daily_tick(day);

        let players = (&positions, &clients)
            .join()
            .map(|(pos, _)| pos.0)
            .collect::<Vec<_>>();

        // Spawn villagers at places with a player near, and remove them when
        // every player has gone far away. Save their last position on removal.
        let infos = store.infos.clone();
        let mut delete_emitter = delete_events.emitter();
        for info in &infos {
            if store.rosters.get(&info.id).is_none_or(Vec::is_empty) {
                continue;
            }
            let near = players.iter().any(|pos| {
                let dx = pos.x - info.center.x as f32;
                let dy = pos.y - info.center.y as f32;
                dx * dx + dy * dy <= (info.radius as f32 + SPAWN_MARGIN).powi(2)
            });
            let is_spawned = store.spawned.get(&info.id).is_some_and(|v| !v.is_empty());
            if near && !is_spawned {
                let hour = hour_from_time_of_day(time_of_day.0);
                let roster = store.rosters.get(&info.id).cloned().unwrap_or_default();
                let placed = spawn_place(
                    info,
                    &roster,
                    hour,
                    &entities,
                    &lazy,
                    &mut id_maps,
                    &time,
                    &store.households,
                );
                for (v, entity) in placed {
                    store.spawned.entry(info.id.clone()).or_default().push(
                        SpawnedVillager {
                            entity,
                            villager_id: v.id.clone(),
                        },
                    );
                    store.live.insert(entity, LiveVillager {
                        place_id: info.id.clone(),
                        villager_id: v.id.clone(),
                        villager: v,
                    });
                }
                store.dirty = true;
            } else if !near && is_spawned {
                let close = players.iter().any(|pos| {
                    let dx = pos.x - info.center.x as f32;
                    let dy = pos.y - info.center.y as f32;
                    dx * dx + dy * dy <= (info.radius as f32 + DESPAWN_MARGIN).powi(2)
                });
                if !close {
                    let spawned = store.spawned.remove(&info.id).unwrap_or_default();
                    for item in spawned {
                        let pos = positions.get(item.entity).map(|p| p.0);
                        let alive = healths
                            .get(item.entity)
                            .is_none_or(|health| !health.is_dead);
                        if let Some(pos) = pos {
                            store.store_position(&info.id, &item.villager_id, pos, alive);
                        }
                        store.live.remove(&item.entity);
                        if entities.is_alive(item.entity) {
                            delete_emitter.emit(DeleteEvent(item.entity));
                        }
                    }
                    store.dirty = true;
                }
            }
        }

        // Remove live records for entities that died or were deleted elsewhere.
        let gone = store
            .live
            .keys()
            .copied()
            .filter(|entity| !entities.is_alive(*entity))
            .collect::<Vec<_>>();
        for entity in gone {
            store.live.remove(&entity);
            for spawned in store.spawned.values_mut() {
                spawned.retain(|item| item.entity != entity);
            }
        }

        // Guard targets, schedule movement and work loops.
        let hour = hour_from_time_of_day(time_of_day.0);
        let live_entities = store.live.keys().copied().collect::<Vec<_>>();
        for entity in live_entities {
            let Some(live) = store.live.get(&entity).cloned() else {
                continue;
            };
            let Some(pos) = positions.get(entity).map(|p| p.0) else {
                continue;
            };
            if healths.get(entity).is_some_and(|health| health.is_dead) {
                store.store_position(&live.place_id, &live.villager_id, pos, false);
                continue;
            }
            let villager = &live.villager;

            if villager.job == VillagerJob::Guard {
                let current_valid = agents.get(entity).and_then(|a| a.target).is_some_and(|t| {
                    t.hostile && healths.get(t.target).is_some_and(|h| !h.is_dead)
                });
                if !current_valid {
                    let candidates = (&entities, &positions, &healths, &alignments)
                        .join()
                        .filter(|(e, _, health, alignment)| {
                            *e != entity
                                && !health.is_dead
                                && alignment.hostile_towards(Alignment::Npc)
                        })
                        .map(|(e, p, _, _)| (e, p.0))
                        .collect::<Vec<_>>();
                    if let Some(target) = nearest_hostile(pos, candidates, GUARD_RANGE) {
                        let target_pos = positions.get(target).map(|p| p.0);
                        if let Some(agent) = agents.get_mut(entity) {
                            agent.target = Some(Target::new(
                                target,
                                true,
                                time.0,
                                true,
                                target_pos,
                            ));
                            agent.rtsim_controller.activity = None;
                        }
                    }
                }
            }

            let Some(agent) = agents.get_mut(entity) else {
                continue;
            };
            if agent.target.is_some() {
                continue;
            }

            let info = store.info(&live.place_id).cloned();
            let household = villager
                .household
                .and_then(|hh| store.households.get(&hh));
            let target = activity_target(
                villager,
                info.as_ref(),
                household,
                hour,
                time.0,
            );
            let flat_dist_sq = (target - pos).xy().magnitude_squared();
            if flat_dist_sq > 3.0 {
                let need_update = match agent.rtsim_controller.activity {
                    Some(NpcActivity::Goto(dest, _)) => dest.distance_squared(target) > 6.0,
                    _ => true,
                };
                if need_update {
                    agent.rtsim_controller.activity = Some(NpcActivity::Goto(target, 0.45));
                }
            } else if matches!(agent.rtsim_controller.activity, Some(NpcActivity::Goto(..))) {
                agent.rtsim_controller.activity = None;
            }
        }

        if store.last_save.elapsed() > Duration::from_secs(3) {
            for entity in store.live.keys().copied().collect::<Vec<_>>() {
                let Some((place_id, villager_id)) = store
                    .live
                    .get(&entity)
                    .map(|live| (live.place_id.clone(), live.villager_id.clone()))
                else {
                    continue;
                };
                if let Some(pos) = positions.get(entity).map(|p| p.0) {
                    let alive = healths
                        .get(entity)
                        .is_none_or(|health| !health.is_dead);
                    store.store_position(&place_id, &villager_id, pos, alive);
                }
            }
            store.save_if_due();
        }
    }
}

fn activity_target(
    villager: &Villager,
    info: Option<&PlaceInfo>,
    household: Option<&Household<String>>,
    hour: f32,
    time_secs: f64,
) -> Vec3<f32> {
    let place = villager
        .routine_place(hour)
        .unwrap_or(RoutinePlace::Home);
    match place {
        RoutinePlace::Work => work_patrol_pos(villager, time_secs),
        RoutinePlace::Home => household
            .map(|hh| hh.home_pos)
            .unwrap_or(villager.home),
        RoutinePlace::Market
        | RoutinePlace::Tavern
        | RoutinePlace::TownHall
        | RoutinePlace::Shrine => info
            .map(|info| {
                Vec3::new(
                    info.center.x as f32,
                    info.center.y as f32,
                    info.base_z as f32 + 1.0,
                )
            })
            .unwrap_or(villager.home),
    }
}

fn spawn_place(
    info: &PlaceInfo,
    roster: &[Villager],
    hour: f32,
    entities: &Entities,
    lazy: &LazyUpdate,
    id_maps: &mut IdMaps,
    time: &Time,
    households: &BTreeMap<u32, Household<String>>,
) -> Vec<(Villager, Entity)> {
    let mut placed = Vec::new();
    for villager in roster.iter().filter(|v| v.alive) {
        let household = villager
            .household
            .and_then(|hh| households.get(&hh));
        let start = villager.last_pos.unwrap_or_else(|| {
            let base = activity_target(villager, Some(info), household, hour, time.0);
            Vec3::new(base.x, base.y, info.base_z as f32 + 1.0)
        });
        let seed = seed_hash(&villager.id);
        let mut rng = rand::rng();
        let species = humanoid::ALL_SPECIES[(seed as usize) % humanoid::ALL_SPECIES.len()];
        let body = Body::Humanoid(humanoid::Body::random_with(&mut rng, &species));
        let inventory = build_inventory(villager, &body, time, household);
        let stats = Stats::new(comp::Content::Plain(villager.name.clone()), body);
        let agent = build_agent(villager, &body);
        let builder = lazy.create_entity(entities);
        let entity = builder.entity;
        let uid = id_maps.allocate(entity);
        builder
            .with(uid)
            .with(Pos(start))
            .with(Vel(Vec3::zero()))
            .with(Ori::default())
            .with(comp::Mass(body.mass().0))
            .with(body.density())
            .with(body.collider())
            .with(Scale(1.0))
            .with(Controller::default())
            .with(body)
            .with(Energy::new(body))
            .with(stats)
            .with(comp::ActiveAbilities::default_limited(
                comp::BASE_ABILITY_LIMIT,
            ))
            .with(SkillSet::default())
            .with(Health::new(body))
            .with(Poise::new(body))
            .with(Alignment::Npc)
            .with(CharacterState::default())
            .with(CharacterActivity::default())
            .with(inventory)
            .with(comp::Buffs::default())
            .with(comp::Combo::default())
            .with(comp::Auras::default())
            .with(comp::EnteredAuras::default())
            .with(comp::Stance::default())
            .with(comp::projectile::ProjectileHitEntities::default())
            .with(agent)
            .maybe_with(body.heads().map(comp::body::parts::Heads::new))
            .build();
        placed.push((villager.clone(), entity));
    }
    placed
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn household_trade_uses_shop_counter_and_storehouse() {
        let mut household = Household::new(
            1,
            "place".to_string(),
            Vec3::zero(),
            Storehouse::new(),
            Storehouse::new(),
            10,
        );
        household
            .shop_stock
            .insert("common.items.food.carrot".to_string(), 5);
        apply_household_trade(
            &mut household,
            &[
                ("common.items.food.carrot".to_string(), 2),
                (COIN_ITEM.to_string(), 3),
            ],
            &[
                (COIN_ITEM.to_string(), 9),
                ("common.items.log.wood".to_string(), 4),
            ],
        );
        assert_eq!(
            household.shop_stock.get("common.items.food.carrot"),
            Some(&3)
        );
        assert_eq!(household.storehouse.get("common.items.log.wood"), Some(&4));
        assert_eq!(household.coins, 16);
    }

    #[test]
    fn shop_restocks_only_from_own_storehouse() {
        let mut household: Household<String> = Household::new(
            1,
            "place".to_string(),
            Vec3::zero(),
            Storehouse::new(),
            Storehouse::new(),
            0,
        );
        household
            .storehouse
            .insert("common.items.food.carrot".to_string(), 5);
        let target = Storehouse::from([("common.items.food.carrot".to_string(), 3)]);
        let first = household.restock_shop(&target);
        assert_eq!(first.moved, 3);
        assert!(!first.shortfall);
        assert_eq!(household.shop_stock.get("common.items.food.carrot"), Some(&3));
        assert_eq!(household.storehouse.get("common.items.food.carrot"), Some(&2));
        // Sell all stock on the counter, then restock only from the reserve.
        household.shop_stock.clear();
        let second = household.restock_shop(&target);
        assert_eq!(second.moved, 2);
        assert_eq!(household.shop_stock.get("common.items.food.carrot"), Some(&2));
        assert!(!household.storehouse.contains_key("common.items.food.carrot"));
        household.shop_stock.clear();
        let third = household.restock_shop(&target);
        assert_eq!(third.moved, 0);
        assert!(third.shortfall);
        assert_eq!(household.shop_shortfall(), true);
    }

    #[test]
    fn old_villager_save_without_households_loads() {
        let (villagers, households, purse, next) = parse_villager_save(r#"{"villagers":[]}"#);
        assert!(villagers.is_empty());
        assert!(households.is_empty());
        assert!(purse > 0);
        assert_eq!(next, 1);
    }

    #[test]
    fn legacy_one_member_household_save_migrates_to_shared_model() {
        let legacy = r#"{
            "villagers": [{
                "id": "p#000",
                "place_id": "p",
                "place_name": "P",
                "name": "Ada",
                "job": "Farmer",
                "home": [1.0, 2.0, 3.0],
                "work": [4.0, 5.0, 6.0],
                "schedule": {"wake_hour":6,"work_start":7,"work_end":18,"dusk_hour":19,"sleep_hour":21},
                "voice": "hello",
                "realm": "Greenwood",
                "alive": true
            }],
            "households": {
                "p#000": {"home": [1.0,2.0,3.0], "members": ["p#000"], "storehouse": {"common.items.food.carrot": 4}, "coins": 25}
            }
        }"#;
        let (villagers, households, purse, next) = parse_villager_save(legacy);
        assert_eq!(villagers.len(), 1);
        assert_eq!(villagers[0].household, Some(1));
        assert_eq!(households.len(), 1);
        let hh = households.get(&1).unwrap();
        assert_eq!(hh.coins, 25);
        assert_eq!(hh.storehouse.get("common.items.food.carrot"), Some(&4));
        assert_eq!(hh.members, vec!["p#000".to_string()]);
        assert!(purse > 0);
        assert_eq!(next, 2);
    }
}
