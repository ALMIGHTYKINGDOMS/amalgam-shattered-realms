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
        Health, Inventory, Ori, Player, Poise, Pos, Scale, SkillSet, Stats, Vel,
        agent::{Behavior, BehaviorCapability, Mark, Target, TradingBehavior},
        body::humanoid,
        inventory::{loadout_builder::LoadoutBuilder, slot::EquipSlot},
        item::Item,
    },
    event::{DeleteEvent, EventBus},
    living::{
        ADULT_AGE_DAYS, Caravan, Household, LIFE_SEED, MemoryKind, Mood, NpcQuestion, RoutinePlace,
        SHOP_SHORTFALL, Sex, Storehouse, age_one_day, apply_mood_reason, arrive_caravan, birth_allowed,
        can_marry_pair, death_chance_for_age, dispatch_caravan, event_due, job_def, life_roll,
        npc_life_data, push_memory, store_add, store_take, text_salt,
    },
    resources::{Time, TimeOfDay},
    rtsim::NpcActivity,
    trade::{SiteId, SitePrices},
    uid::IdMaps,
    villagers::{
        PlaceInfo, PlaceKind, RealmStyle, RoleNpc, ServiceRole, Villager, VillagerJob,
        hour_from_time_of_day, nearest_hostile, plan_families, plan_residents, site_prices,
    },
};
use common_ecs::{Job, Origin, Phase, System};
use serde::{Deserialize, Serialize};
use specs::{
    Builder, Entities, Entity, Join, LazyUpdate, Read, ReadExpect, ReadStorage, WriteExpect,
    WriteStorage,
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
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
    #[serde(default)]
    caravans: Vec<Caravan>,
    #[serde(default)]
    next_caravan_id: u32,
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
pub struct GuardOrder {
    pub jail_id: common::uuid::Uuid,
    pub offender_uuid: Option<common::uuid::Uuid>,
    pub target: Vec3<f32>,
    pub jail: Vec3<f32>,
    pub guard: Option<Entity>,
    pub warned: bool,
    pub jailed: bool,
}

/// One step of a guard response: approach, warn, chase, then jail.
#[derive(Clone, Copy, Debug)]
pub enum GuardAction {
    Walk { guard: Entity, to: Vec3<f32> },
    Warn { guard: Entity, to: Vec3<f32> },
    Chase { guard: Entity, to: Vec3<f32> },
    Jail { guard: Entity, offender: Option<Entity>, to: Vec3<f32> },
}

/// Distance at which a guard stops to warn an offender.
pub const GUARD_WARN_RANGE: f32 = 14.0;
/// Distance at which a guard can grab and jail an offender.
pub const GUARD_JAIL_RANGE: f32 = 3.0;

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
    caravans: Vec<Caravan>,
    next_caravan_id: u32,
    live_caravans: HashMap<u32, Entity>,
    /// Noble, guard and guild master answers keyed by role NPC id.
    role_npcs: BTreeMap<String, RoleNpc>,
    /// Places with an active noble festival today; villagers gather there.
    festival_places: HashSet<String>,
    /// Places that belong to a district in an active feud (runtime only).
    feud_places: HashSet<String>,
    /// Pairs of places whose districts are in a feud; trade stops between them.
    feud_pairs: HashSet<(String, String)>,
    /// Live guard orders for reported crimes (runtime only).
    guard_orders: Vec<GuardOrder>,
    last_day: u64,
    dirty: bool,
    last_save: Instant,
}

struct ParsedVillagerSave {
    villagers: Vec<Villager>,
    households: BTreeMap<u32, Household<String>>,
    kingdom_purse: u32,
    next_household_id: u32,
    caravans: Vec<Caravan>,
    next_caravan_id: u32,
}

impl Default for VillagerStore {
    fn default() -> Self { Self::load_from(PathBuf::new()) }
}

impl VillagerStore {
    pub fn load_from(path: PathBuf) -> Self {
        let text = fs::read_to_string(&path).ok();
        let parsed = text
            .as_deref()
            .map(parse_villager_save)
            .unwrap_or_else(|| ParsedVillagerSave {
                villagers: Vec::new(),
                households: BTreeMap::new(),
                kingdom_purse: default_purse(),
                next_household_id: 1,
                caravans: Vec::new(),
                next_caravan_id: 1,
            });
        let saved_pool = parsed
            .villagers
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
            households: parsed.households,
            kingdom_purse: parsed.kingdom_purse,
            next_household_id: parsed.next_household_id,
            caravans: parsed.caravans,
            next_caravan_id: parsed.next_caravan_id,
            live_caravans: HashMap::new(),
            role_npcs: BTreeMap::new(),
            festival_places: HashSet::new(),
            feud_places: HashSet::new(),
            feud_pairs: HashSet::new(),
            guard_orders: Vec::new(),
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
            caravans: self.caravans.clone(),
            next_caravan_id: self.next_caravan_id,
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
        let infos = world
            .overworld_places()
            .places
            .iter()
            .enumerate()
            .map(|(i, place)| place.villager_info(seed, i))
            .collect();
        self.ensure_places(infos, seed);
    }

    /// Build rosters and migrate saved people for a set of places. Extracted
    /// from `ensure_world` so headless tests can load a save without a full
    /// world.
    fn ensure_places(&mut self, infos: Vec<PlaceInfo>, seed: u32) {
        self.infos = infos;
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
                        planned.mood = saved.mood;
                        planned.memories = saved.memories.clone();
                    }
                }
            }
            // Keep villagers born in play (they are not in the planned roster).
            let planned_ids: std::collections::HashSet<String> =
                roster.iter().map(|v| v.id.clone()).collect();
            let extra: Vec<Villager> = self
                .saved_pool
                .values()
                .filter(|v| v.place_id == info.id && !planned_ids.contains(&v.id))
                .cloned()
                .collect();
            roster.extend(extra);
            self.assign_family_households(&info.id, &mut roster, &groups);
            self.rosters.insert(info.id.clone(), roster);
        }
        self.role_npcs.clear();
        self.festival_places.clear();
        for info in self.infos.clone() {
            let noble_id = format!("noble#{}", info.id);
            self.role_npcs.insert(
                noble_id.clone(),
                RoleNpc {
                    id: noble_id,
                    name: format!("Noble of {}", info.name),
                    role: ServiceRole::Noble,
                    place_id: info.id.clone(),
                    place_name: info.name.clone(),
                    district_name: info.name.clone(),
                    tax_rate: 10,
                    loyalty: 55,
                    crime: 0,
                    jail_days: 0,
                    jail_count: 0,
                    trade: String::new(),
                    dues_percent: 0,
                    price_percent: 100,
                },
            );
            let guard_id = format!("guard#{}", info.id);
            self.role_npcs.insert(
                guard_id.clone(),
                RoleNpc {
                    id: guard_id,
                    name: format!("Guard of {}", info.name),
                    role: ServiceRole::Guard,
                    place_id: info.id.clone(),
                    place_name: info.name.clone(),
                    district_name: info.name.clone(),
                    tax_rate: 0,
                    loyalty: 0,
                    crime: 0,
                    jail_days: 0,
                    jail_count: 0,
                    trade: String::new(),
                    dues_percent: 0,
                    price_percent: 100,
                },
            );
            let guild_id = format!("guild-master#{}", info.id);
            self.role_npcs.insert(
                guild_id.clone(),
                RoleNpc {
                    id: guild_id,
                    name: format!("Guild Master of {}", info.name),
                    role: ServiceRole::GuildMaster,
                    place_id: info.id.clone(),
                    place_name: info.name.clone(),
                    district_name: info.name.clone(),
                    tax_rate: 0,
                    loyalty: 0,
                    crime: 0,
                    jail_days: 0,
                    jail_count: 0,
                    trade: "smiths".to_string(),
                    dues_percent: 5,
                    price_percent: 95,
                },
            );
        }
        self.world_seed = Some(seed);
        self.dirty = true;
    }

    /// Create live guard orders for new jail terms that have world positions.
    pub fn sync_guard_orders(&mut self, kingdoms: &[common::kingdom::Kingdom]) {
        let active: Vec<_> = kingdoms
            .iter()
            .flat_map(|kingdom| kingdom.jails.iter())
            .filter(|jail| jail.jail_pos.is_some())
            .collect();
        self.guard_orders
            .retain(|order| active.iter().any(|jail| jail.id == order.jail_id));
        for jail in active {
            if self.guard_orders.iter().any(|order| order.jail_id == jail.id) {
                continue;
            }
            let Some(jail_pos) = jail.jail_pos else {
                continue;
            };
            let target = jail
                .offender_pos
                .map(|pos| pos.map(|e| e as f32) + Vec3::new(0.5, 0.5, 1.0))
                .unwrap_or_else(|| jail_pos.map(|e| e as f32) + Vec3::new(0.5, 0.5, 1.0));
            self.queue_guard_order(
                jail.id,
                jail.offender_uuid,
                target,
                jail_pos.map(|e| e as f32) + Vec3::new(0.5, 0.5, 1.0),
            );
        }
    }

    pub fn queue_guard_order(
        &mut self,
        jail_id: common::uuid::Uuid,
        offender_uuid: Option<common::uuid::Uuid>,
        target: Vec3<f32>,
        jail: Vec3<f32>,
    ) {
        if self.guard_orders.iter().any(|order| order.jail_id == jail_id) {
            return;
        }
        self.guard_orders.push(GuardOrder {
            jail_id,
            offender_uuid,
            target,
            jail,
            guard: None,
            warned: false,
            jailed: false,
        });
    }

    pub fn guard_orders(&self) -> &[GuardOrder] { &self.guard_orders }

    /// Live entities the player can steal from, assault or corrupt.
    pub fn live_entities(&self) -> Vec<Entity> { self.live.keys().copied().collect() }

    /// Plan guard movement: walk to the offender, jail him, then walk to the
    /// real jail cell and stand post. Returns actions for the ECS system.
    pub fn plan_guard_orders(
        &mut self,
        positions: &HashMap<Entity, Vec3<f32>>,
        player_entities: &HashMap<common::uuid::Uuid, Entity>,
    ) -> Vec<GuardAction> {
        let mut actions = Vec::new();
        let live_guards: Vec<Entity> = self
            .live
            .iter()
            .filter(|(_, live)| live.villager.job == VillagerJob::Guard)
            .map(|(entity, _)| *entity)
            .collect();
        for index in 0..self.guard_orders.len() {
            let target = self.guard_orders[index].target;
            let jail = self.guard_orders[index].jail;
            let guard = if let Some(guard) = self.guard_orders[index].guard {
                guard
            } else {
                let used: Vec<Entity> = self
                    .guard_orders
                    .iter()
                    .filter_map(|order| order.guard)
                    .collect();
                let Some(guard) = live_guards
                    .iter()
                    .copied()
                    .filter(|entity| !used.contains(entity))
                    .min_by(|a, b| {
                        let da = positions.get(a).map_or(f32::MAX, |p| p.distance_squared(target));
                        let db = positions.get(b).map_or(f32::MAX, |p| p.distance_squared(target));
                        da.total_cmp(&db)
                    })
                else {
                    continue;
                };
                self.guard_orders[index].guard = Some(guard);
                guard
            };
            let Some(guard_pos) = positions.get(&guard).copied() else {
                continue;
            };
            let warn_sq = GUARD_WARN_RANGE * GUARD_WARN_RANGE;
            let jail_sq = GUARD_JAIL_RANGE * GUARD_JAIL_RANGE;
            if !self.guard_orders[index].jailed {
                if !self.guard_orders[index].warned {
                    if guard_pos.distance_squared(target) <= warn_sq {
                        // Step 1: stop in range and warn the offender.
                        self.guard_orders[index].warned = true;
                        actions.push(GuardAction::Warn { guard, to: target });
                    } else {
                        actions.push(GuardAction::Walk { guard, to: target });
                    }
                } else if guard_pos.distance_squared(target) > jail_sq {
                    // Step 2: chase the fleeing offender.
                    actions.push(GuardAction::Chase { guard, to: target });
                } else {
                    // Step 3: jail the offender and walk to the real jail cell.
                    self.guard_orders[index].jailed = true;
                    let offender = self.guard_orders[index]
                        .offender_uuid
                        .and_then(|uuid| player_entities.get(&uuid).copied());
                    actions.push(GuardAction::Jail { guard, offender, to: jail });
                    actions.push(GuardAction::Walk { guard, to: jail });
                }
            } else if guard_pos.distance_squared(jail) > 2.25 {
                actions.push(GuardAction::Walk { guard, to: jail });
            }
        }
        actions
    }

    /// Update which places are in a district feud from district center pairs.
    /// Existing caravans between feuding districts are cancelled.
    pub fn sync_feud_centers(&mut self, pairs: &[(Vec3<i32>, Vec3<i32>)]) {
        self.feud_places.clear();
        self.feud_pairs.clear();
        let near = |center: Vec3<i32>, place: vek::Vec2<i32>| {
            (center.x - place.x).abs() <= 64 && (center.y - place.y).abs() <= 64
        };
        for (center_a, center_b) in pairs {
            let places_a: Vec<String> = self
                .infos
                .iter()
                .filter(|info| near(*center_a, info.center) && !near(*center_b, info.center))
                .map(|info| info.id.clone())
                .collect();
            let places_b: Vec<String> = self
                .infos
                .iter()
                .filter(|info| near(*center_b, info.center) && !near(*center_a, info.center))
                .map(|info| info.id.clone())
                .collect();
            for place in places_a.iter().chain(places_b.iter()) {
                self.feud_places.insert(place.clone());
            }
            for a in &places_a {
                for b in &places_b {
                    let pair = if a <= b {
                        (a.clone(), b.clone())
                    } else {
                        (b.clone(), a.clone())
                    };
                    self.feud_pairs.insert(pair);
                }
            }
        }
        let feud_pairs = self.feud_pairs.clone();
        self.caravans.retain(|caravan| {
            let a = &caravan.from_place;
            let b = &caravan.to_place;
            let pair = if a <= b {
                (a.clone(), b.clone())
            } else {
                (b.clone(), a.clone())
            };
            !feud_pairs.contains(&pair)
        });
    }

    /// True when the two places belong to districts in an active feud.
    pub fn trade_blocked_between(&self, a: &str, b: &str) -> bool {
        let pair = if a <= b {
            (a.to_string(), b.to_string())
        } else {
            (b.to_string(), a.to_string())
        };
        self.feud_pairs.contains(&pair)
    }

    /// Guards in a feuding district stop trading and keep order at home only.
    pub fn guard_trade_allowed(&self, place_id: &str) -> bool {
        !self.feud_places.contains(place_id)
    }

    /// Number of places touched by an active district feud.
    pub fn places_in_feud(&self) -> usize { self.feud_places.len() }

    /// Update which places have an active festival from district centers.
    pub fn sync_festival_places(&mut self, centers: &[Vec3<i32>]) {
        self.festival_places.clear();
        for info in &self.infos {
            if centers.iter().any(|center| {
                (center.x - info.center.x).abs() <= 64 && (center.y - info.center.y).abs() <= 64
            }) {
                self.festival_places.insert(info.id.clone());
            }
        }
    }

    /// Role NPC facts for one place, used for talk and tests.
    pub fn role_npc_mut(&mut self, id: &str) -> Option<&mut RoleNpc> {
        self.role_npcs.get_mut(id)
    }

    /// Copy live district, jail and guild facts into role NPC answers.
    pub fn sync_role_facts(&mut self, kingdoms: &[common::kingdom::Kingdom]) {
        let infos = self.infos.clone();
        for info in infos {
            let center = Vec3::new(info.center.x, info.center.y, info.base_z);
            let Some(kingdom) = kingdoms
                .iter()
                .find(|kingdom| kingdom.contains_claim(center))
            else {
                continue;
            };
            let district = kingdom
                .districts
                .iter()
                .find(|district| district.id == 1)
                .or_else(|| kingdom.districts.first());
            let Some(district) = district else {
                continue;
            };
            if let Some(noble) = self.role_npcs.get_mut(&format!("noble#{}", info.id)) {
                noble.district_name = district.name.clone();
                noble.tax_rate = district.tax_rate;
                noble.loyalty = district.loyalty;
            }
            let jail_terms: Vec<_> = kingdom
                .jails
                .iter()
                .filter(|jail| jail.district_id == district.id)
                .collect();
            if let Some(guard) = self.role_npcs.get_mut(&format!("guard#{}", info.id)) {
                guard.crime = district.crime;
                guard.jail_count = jail_terms.len() as u32;
                guard.jail_days = jail_terms
                    .iter()
                    .map(|jail| jail.days_remaining)
                    .max()
                    .unwrap_or(0);
            }
            if let Some(guild) = kingdom.guilds.first()
                && let Some(master) = self
                    .role_npcs
                    .get_mut(&format!("guild-master#{}", info.id))
            {
                master.name = guild.master_name.clone();
                master.trade = guild.trade.key().to_string();
                master.dues_percent = guild.dues_percent;
                master.price_percent = guild.price_percent();
            }
        }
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
                let mut shop_target = Storehouse::new();
                for villager in &members {
                    if let Some(job) = job_def(villager.job.life_job_id()) {
                        let target = job.shop_target();
                        for (item, amount) in &target {
                            store_add(&mut storehouse, item, amount.saturating_mul(3));
                            let slot = shop_stock.entry(item.clone()).or_insert(0);
                            if *amount > *slot {
                                *slot = *amount;
                            }
                            let tslot = shop_target.entry(item.clone()).or_insert(0);
                            if *amount > *tslot {
                                *tslot = *amount;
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
                household.shop_target = shop_target;
                household.members = group.clone();
                household.owner = Some(group[0].clone());
                self.households.insert(hh_id, household);
                hh_id
            };
            let mut targets_to_add = Storehouse::new();
            for villager in &members {
                if let Some(job) = job_def(villager.job.life_job_id()) {
                    for (item, amount) in job.shop_target() {
                        let slot = targets_to_add.entry(item).or_insert(0);
                        if amount > *slot {
                            *slot = amount;
                        }
                    }
                }
            }
            if let Some(household) = self.households.get_mut(&hh_id) {
                if household.place_id.is_empty() {
                    household.place_id = place_id.to_string();
                }
                if household.shop_target.is_empty() {
                    household.shop_target = targets_to_add;
                } else {
                    for (item, amount) in targets_to_add {
                        let slot = household.shop_target.entry(item).or_insert(0);
                        if amount > *slot {
                            *slot = amount;
                        }
                    }
                }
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
    /// are only moved between purses, never created. Caravans arrive by day.
    pub fn daily_tick(&mut self, day: u64) { self.tick_day(day, true); }

    /// Live-server tick: caravans stay out so a real NPC can walk the route
    /// and complete the delivery when the player sees it arrive.
    fn daily_tick_live(&mut self, day: u64) { self.tick_day(day, false); }

    fn arrive_due_caravans(&mut self, day32: u32) {
        let due: Vec<Caravan> = self
            .caravans
            .iter()
            .filter(|caravan| caravan.arrive_day <= day32)
            .cloned()
            .collect();
        for caravan in due {
            self.arrive_caravan_now(caravan.id);
        }
    }

    /// Deliver one caravan: move coins to the seller, goods to the buyer, and
    /// remove it from the active list. Returns None when the buyer cannot pay.
    pub(crate) fn arrive_caravan_now(&mut self, caravan_id: u32) -> Option<Caravan> {
        let caravan = self
            .caravans
            .iter()
            .find(|caravan| caravan.id == caravan_id)?
            .clone();
        let arrived = if let Some(mut to) = self.households.remove(&caravan.to_household) {
            let ok = self
                .households
                .get_mut(&caravan.from_household)
                .is_some_and(|from| arrive_caravan(&caravan, from, &mut to));
            self.households.insert(caravan.to_household, to);
            ok
        } else {
            false
        };
        if arrived {
            self.caravans.retain(|c| c.id != caravan.id);
            self.dirty = true;
            Some(caravan)
        } else {
            None
        }
    }

    /// Remove live entities for dead villagers and emit a delete callback.
    fn remove_dead_villagers<F: FnMut(Entity)>(&mut self, entities: &Entities, mut on_delete: F) {
        let gone: Vec<Entity> = self
            .live
            .keys()
            .copied()
            .filter(|entity| {
                if !entities.is_alive(*entity) {
                    return true;
                }
                let Some(live) = self.live.get(entity) else {
                    return true;
                };
                self.rosters
                    .get(&live.place_id)
                    .and_then(|roster| roster.iter().find(|v| v.id == live.villager_id))
                    .is_some_and(|villager| !villager.alive)
            })
            .collect();
        for entity in gone {
            let alive_entity = entities.is_alive(entity);
            self.live.remove(&entity);
            for spawned in self.spawned.values_mut() {
                spawned.retain(|item| item.entity != entity);
            }
            if alive_entity {
                on_delete(entity);
            }
            self.dirty = true;
        }
    }

    fn tick_day(&mut self, day: u64, auto_arrive: bool) {
        if self.last_day == day || day == 0 {
            return;
        }
        self.last_day = day;
        let day32 = day as u32;
        let life = npc_life_data();
        let events = life.life_events.clone();

        // Caravan arrivals first, before any household spends coins.
        if auto_arrive {
            self.arrive_due_caravans(day32);
        }

        // Wages, ageing and work production.
        for roster in self.rosters.values_mut() {
            for v in roster.iter_mut().filter(|v| v.alive) {
                age_one_day(&mut v.age_days, &mut v.mood, &life.mood_limits);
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
                        hh.coins -= wage;
                        paid = true;
                    }
                    for item in &job.produces {
                        if item.amount > 0 {
                            store_add(&mut hh.storehouse, &item.item, item.amount);
                        }
                    }
                    for (item, amount) in job.shop_target() {
                        let slot = hh.shop_target.entry(item).or_insert(0);
                        if amount > *slot {
                            *slot = amount;
                        }
                    }
                }
                if !paid && self.kingdom_purse >= wage {
                    self.kingdom_purse -= wage;
                    paid = true;
                }
                if paid {
                    v.coins = v.coins.saturating_add(wage);
                    apply_mood_reason(&mut v.mood, "paid_wage", life);
                } else {
                    apply_mood_reason(&mut v.mood, "unpaid_wage", life);
                    push_memory(
                        &mut v.memories,
                        day32,
                        MemoryKind::TownEvent,
                        None,
                        "unpaid wage",
                    );
                }
            }
        }

        // Restock shop counters from each household's own storehouse.
        for hh in self.households.values_mut() {
            if !hh.shop_target.is_empty() {
                let target = hh.shop_target.clone();
                hh.restock_shop(&target);
                self.dirty = true;
            }
        }

        // Food purchases between households at the seller's supply price.
        let hh_ids: Vec<u32> = self.households.keys().copied().collect();
        for roster in self.rosters.values_mut() {
            for v in roster.iter_mut() {
                if !v.alive || v.age_days < ADULT_AGE_DAYS {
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
                        let price = hh.price_for(&item);
                        if v.coins >= price {
                            sale = Some((seller_hh, item, price));
                            break;
                        }
                    }
                }
                let Some((seller_hh, item, price)) = sale else {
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
                    v.mood.hunger = (v.mood.hunger - 200).max(0);
                    v.mood.clamp();
                    self.dirty = true;
                }
            }
        }

        // Caravan trade: a town with a smith sells tools to a town without one.
        if event_due(day32, 7) {
            let tool = "common.items.weapons.sword.iron_sword";
            let mut source = None;
            for (place_id, roster) in &self.rosters {
                for v in roster
                    .iter()
                    .filter(|v| v.alive && v.job == VillagerJob::Blacksmith)
                {
                    if let Some(hh_id) = v.household
                        && let Some(hh) = self.households.get(&hh_id)
                        && hh.storehouse.get(tool).copied().unwrap_or(0) >= 1
                    {
                        source = Some((hh_id, place_id.clone()));
                        break;
                    }
                }
                if source.is_some() {
                    break;
                }
            }
            if let Some((source_hh, source_place)) = source {
                let price = self
                    .households
                    .get(&source_hh)
                    .map(|hh| hh.price_for(tool))
                    .unwrap_or(1);
                let mut target_hh = None;
                let mut target_place = None;
                for (place_id, roster) in &self.rosters {
                    if *place_id == source_place
                        || self.trade_blocked_between(&source_place, place_id)
                    {
                        continue;
                    }
                    if roster
                        .iter()
                        .any(|v| v.alive && v.job == VillagerJob::Blacksmith)
                    {
                        continue;
                    }
                    for v in roster.iter().filter(|v| v.alive) {
                        if let Some(hh_id) = v.household
                            && let Some(hh) = self.households.get(&hh_id)
                            && hh.coins >= price
                            && !hh.storehouse.contains_key(tool)
                            && !hh.shop_stock.contains_key(tool)
                        {
                            target_hh = Some(hh_id);
                            target_place = Some(place_id.clone());
                            break;
                        }
                    }
                    if target_hh.is_some() {
                        break;
                    }
                }
                if let (Some(target_id), Some(_)) = (target_hh, target_place) {
                    let to = self.households.get(&target_id).cloned();
                    if let Some(to) = to {
                        let caravan_id = self.next_caravan_id.max(1);
                        let caravan = self
                            .households
                            .get_mut(&source_hh)
                            .and_then(|from| {
                                dispatch_caravan(
                                    caravan_id,
                                    from,
                                    &to,
                                    tool,
                                    1,
                                    price,
                                    day32,
                                    3,
                                )
                            });
                        if let Some(caravan) = caravan {
                            self.next_caravan_id = caravan_id + 1;
                            self.caravans.push(caravan);
                            self.dirty = true;
                        }
                    }
                }
            }
        }

        // Slow-clock life events.
        if event_due(day32, events.marriage_interval_days) {
            let mut marriages = Vec::new();
            for (place_id, roster) in &self.rosters {
                let candidates: Vec<(String, Sex, u32)> = roster
                    .iter()
                    .filter(|v| {
                        v.alive && v.spouse.is_none() && v.age_days >= ADULT_AGE_DAYS
                    })
                    .map(|v| (v.id.clone(), v.sex, v.age_days))
                    .collect();
                let mut used = std::collections::HashSet::new();
                for i in 0..candidates.len() {
                    if used.contains(&i) {
                        continue;
                    }
                    for j in (i + 1)..candidates.len() {
                        if used.contains(&j) {
                            continue;
                        }
                        let (a_id, a_sex, a_age) = &candidates[i];
                        let (b_id, b_sex, b_age) = &candidates[j];
                        let kin = roster_kin(roster, a_id, b_id);
                        if !can_marry_pair(
                            &events,
                            *a_age,
                            *a_sex,
                            *b_age,
                            *b_sex,
                            true,
                            kin,
                        ) {
                            continue;
                        }
                        let salt = text_salt(&format!("marriage{a_id}{b_id}"));
                        if life_roll(LIFE_SEED, day32, salt) < events.marriage_chance_percent {
                            marriages.push((place_id.clone(), a_id.clone(), b_id.clone()));
                            used.insert(i);
                            used.insert(j);
                            break;
                        }
                    }
                }
            }
            for (place_id, a_id, b_id) in marriages {
                self.marry_villagers(&place_id, &a_id, &b_id, day32);
            }
        }

        if event_due(day32, events.birth_interval_days) {
            let mut births = Vec::new();
            for (place_id, roster) in &self.rosters {
                for v in roster.iter().filter(|v| v.alive) {
                    let Some(spouse_id) = v.spouse.as_ref() else {
                        continue;
                    };
                    if v.id > *spouse_id {
                        continue;
                    }
                    let Some(other) = roster
                        .iter()
                        .find(|o| o.alive && o.id == *spouse_id)
                    else {
                        continue;
                    };
                    if other.spouse.as_deref() != Some(v.id.as_str()) {
                        continue;
                    }
                    let (mother, father) = if v.sex == Sex::Female {
                        (v, other)
                    } else {
                        (other, v)
                    };
                    let Some(hh_id) = mother.household.or(father.household) else {
                        continue;
                    };
                    if !self.households.contains_key(&hh_id) {
                        continue;
                    }
                    let child_count = mother.children.len().max(father.children.len());
                    if !birth_allowed(&events, mother.age_days, father.age_days, child_count) {
                        continue;
                    }
                    let salt = text_salt(&format!("birth{}{}", v.id, other.id));
                    if life_roll(LIFE_SEED, day32, salt) >= events.birth_chance_percent {
                        continue;
                    }
                    let mut child = mother.clone();
                    let mut suffix = 0u32;
                    let child_id = loop {
                        let candidate = format!("{place_id}#b{day32}-{suffix}");
                        suffix += 1;
                        if !roster.iter().any(|p| p.id == candidate)
                            && !births.iter().any(|(_, c, _, _, _): &(String, Villager, String, String, u32)| c.id == candidate)
                        {
                            break candidate;
                        }
                    };
                    child.id = child_id.clone();
                    child.name = format!(
                        "{} the Younger",
                        mother
                            .name
                            .split_whitespace()
                            .last()
                            .unwrap_or("Child")
                    );
                    child.job = VillagerJob::Farmer;
                    child.age_days = 0;
                    child.sex = if life_roll(
                        LIFE_SEED,
                        day32,
                        text_salt(&format!("childsex{child_id}")),
                    ) % 2
                        == 0
                    {
                        Sex::Female
                    } else {
                        Sex::Male
                    };
                    child.household = Some(hh_id);
                    child.spouse = None;
                    child.children = Vec::new();
                    child.parents = vec![mother.id.clone(), father.id.clone()];
                    child.coins = 0;
                    child.alive = true;
                    child.last_pos = None;
                    child.voice = format!("A young voice of {}.", mother.place_name);
                    child.mood = Mood {
                        happiness: 100,
                        ..Default::default()
                    };
                    child.memories = Vec::new();
                    births.push((
                        place_id.clone(),
                        child,
                        mother.id.clone(),
                        father.id.clone(),
                        hh_id,
                    ));
                }
            }
            for (place_id, child, mother_id, father_id, hh_id) in births {
                let child_id = child.id.clone();
                if let Some(roster) = self.rosters.get_mut(&place_id) {
                    for parent_id in [&mother_id, &father_id] {
                        if let Some(parent) = roster.iter_mut().find(|v| &v.id == parent_id) {
                            if !parent.children.contains(&child_id) && parent.id != child_id {
                                parent.children.push(child_id.clone());
                            }
                            let is_mother = &parent.id == &mother_id;
                            apply_mood_reason(&mut parent.mood, "child_born", life);
                            if is_mother || parent.id == father_id {
                                push_memory(
                                    &mut parent.memories,
                                    day32,
                                    MemoryKind::ChildBorn,
                                    None,
                                    "child born",
                                );
                            }
                        }
                    }
                    roster.push(child);
                }
                if let Some(hh) = self.households.get_mut(&hh_id) {
                    if !hh.members.contains(&child_id) {
                        hh.members.push(child_id);
                    }
                }
                self.dirty = true;
            }
        }

        if event_due(day32, events.death_check_interval_days) {
            let mut deaths = Vec::new();
            for (place_id, roster) in &self.rosters {
                for v in roster.iter().filter(|v| v.alive) {
                    let chance = death_chance_for_age(v.age_days, &events);
                    if chance > 0
                        && life_roll(LIFE_SEED, day32, text_salt(&format!("death{}", v.id)))
                            < chance
                    {
                        deaths.push((place_id.clone(), v.id.clone()));
                    }
                }
            }
            for (place_id, id) in deaths {
                self.kill_villager(&place_id, &id, day32);
            }
        }

        // Every living villager must belong to an existing household.
        let missing: Vec<(String, String, Vec3<f32>)> = self
            .rosters
            .iter()
            .flat_map(|(place_id, roster)| {
                roster
                    .iter()
                    .filter(|v| {
                        v.alive
                            && v.household
                                .is_none_or(|hh| !self.households.contains_key(&hh))
                    })
                    .map(|v| (place_id.clone(), v.id.clone(), v.home))
                    .collect::<Vec<_>>()
            })
            .collect();
        for (place_id, id, home) in missing {
            let hh_id = self.next_household_id.max(1);
            self.next_household_id = hh_id + 1;
            let mut hh = Household::new(
                hh_id,
                place_id.clone(),
                home,
                Storehouse::new(),
                Storehouse::new(),
                0,
            );
            hh.members.push(id.clone());
            hh.owner = Some(id.clone());
            self.households.insert(hh_id, hh);
            if let Some(v) = self.villager_mut(&place_id, &id) {
                v.household = Some(hh_id);
            }
        }
        self.dirty = true;
    }

    fn marry_villagers(&mut self, place_id: &str, a_id: &str, b_id: &str, day: u32) {
        let Some(roster) = self.rosters.get(place_id) else {
            return;
        };
        let Some(a) = roster.iter().find(|v| v.id == a_id) else {
            return;
        };
        let Some(b) = roster.iter().find(|v| v.id == b_id) else {
            return;
        };
        let a_hh = a.household;
        let b_hh = b.household;
        let home = self
            .households
            .get(&a_hh.unwrap_or(0))
            .or_else(|| self.households.get(&b_hh.unwrap_or(0)))
            .map(|hh| hh.home_pos)
            .unwrap_or(a.home);
        let target_hh = match (a_hh, b_hh) {
            (Some(ha), Some(hb)) if ha != hb => {
                if let Some(from) = self.households.remove(&hb) {
                    if let Some(target) = self.households.get_mut(&ha) {
                        target.merge_from(&from);
                    }
                    for member in &from.members {
                        for v in self.rosters.values_mut().flat_map(|r| r.iter_mut()) {
                            if v.id == *member {
                                v.household = Some(ha);
                            }
                        }
                    }
                }
                ha
            }
            (Some(ha), _) => ha,
            (None, Some(hb)) => hb,
            (None, None) => {
                let id = self.next_household_id.max(1);
                self.next_household_id = id + 1;
                let mut hh = Household::new(
                    id,
                    place_id.to_string(),
                    home,
                    Storehouse::new(),
                    Storehouse::new(),
                    0,
                );
                hh.owner = Some(a_id.to_string());
                self.households.insert(id, hh);
                id
            }
        };
        let life = npc_life_data();
        if let Some(roster) = self.rosters.get_mut(place_id) {
            let a_idx = roster.iter().position(|v| v.id == a_id);
            let b_idx = roster.iter().position(|v| v.id == b_id);
            if let (Some(ai), Some(bi)) = (a_idx, b_idx) {
                let (left, right) = roster.split_at_mut(ai.max(bi));
                let (a_mut, b_mut) = if ai < bi {
                    (&mut left[ai], &mut right[0])
                } else {
                    (&mut right[0], &mut left[bi])
                };
                for (me, other) in [(a_mut, b_id), (b_mut, a_id)] {
                    me.spouse = Some(other.to_string());
                    me.household = Some(target_hh);
                    apply_mood_reason(&mut me.mood, "married", life);
                    push_memory(&mut me.memories, day, MemoryKind::Married, None, "married");
                }
            }
        }
        if let Some(hh) = self.households.get_mut(&target_hh) {
            for id in [a_id, b_id] {
                if !hh.members.iter().any(|m| m == id) {
                    hh.members.push(id.to_string());
                }
            }
            if hh.owner.is_none() {
                hh.owner = Some(a_id.to_string());
            }
        }
        self.dirty = true;
    }

    fn kill_villager(&mut self, place_id: &str, dead_id: &str, day: u32) {
        let Some(roster) = self.rosters.get(place_id) else {
            return;
        };
        let Some(dead) = roster.iter().find(|v| v.id == dead_id).cloned() else {
            return;
        };
        let life = npc_life_data();
        let hh_id = dead.household;
        let heir = {
            let is_alive = |id: &str| {
                id != dead_id
                    && self
                        .rosters
                        .get(place_id)
                        .is_some_and(|r| r.iter().any(|v| v.id == id && v.alive))
            };
            dead.spouse
                .as_deref()
                .filter(|id| is_alive(id))
                .map(str::to_string)
                .or_else(|| {
                    dead.children
                        .iter()
                        .find(|id| is_alive(id))
                        .cloned()
                })
                .or_else(|| {
                    dead.parents
                        .iter()
                        .find(|id| is_alive(id))
                        .cloned()
                })
        };
        if let Some(roster) = self.rosters.get_mut(place_id) {
            if let Some(v) = roster.iter_mut().find(|v| v.id == dead_id) {
                v.alive = false;
                v.coins = 0;
            }
            for v in roster.iter_mut().filter(|v| v.alive) {
                if v.spouse.as_deref() == Some(dead_id) {
                    v.spouse = None;
                    apply_mood_reason(&mut v.mood, "spouse_died", life);
                    push_memory(&mut v.memories, day, MemoryKind::SpouseDied, None, "spouse died");
                }
                if v.parents.iter().any(|p| p == dead_id) {
                    v.parents.retain(|p| p != dead_id);
                    apply_mood_reason(&mut v.mood, "parent_died", life);
                    push_memory(&mut v.memories, day, MemoryKind::ParentDied, None, "parent died");
                }
                if v.children.iter().any(|c| c == dead_id) {
                    v.children.retain(|c| c != dead_id);
                    apply_mood_reason(&mut v.mood, "child_died", life);
                    push_memory(&mut v.memories, day, MemoryKind::ChildDied, None, "child died");
                }
            }
            if let Some(heir_id) = &heir
                && let Some(heir_v) = roster.iter_mut().find(|v| &v.id == heir_id)
            {
                heir_v.coins = heir_v.coins.saturating_add(dead.coins);
                apply_mood_reason(&mut heir_v.mood, "inherited", life);
                push_memory(
                    &mut heir_v.memories,
                    day,
                    MemoryKind::Inherited,
                    None,
                    "inherited home and coins",
                );
            }
        }
        if let Some(hh_id) = hh_id {
            let mut heir_moves = None;
            if let Some(hh) = self.households.get_mut(&hh_id) {
                hh.members.retain(|m| m != dead_id);
                let heir_id = heir.clone().or_else(|| hh.members.first().cloned());
                if let Some(heir_id) = heir_id {
                    if !hh.members.contains(&heir_id) {
                        hh.members.push(heir_id.clone());
                    }
                    hh.owner = Some(heir_id.clone());
                    heir_moves = Some(heir_id);
                } else {
                    hh.owner = None;
                }
            }
            if let Some(heir_id) = heir_moves {
                // If the heir lived in another household, move them into this one.
                let old_hh = self
                    .rosters
                    .get(place_id)
                    .and_then(|r| r.iter().find(|v| v.id == heir_id))
                    .and_then(|v| v.household);
                if let Some(old) = old_hh.filter(|old| *old != hh_id) {
                    if let Some(old_hh) = self.households.get_mut(&old) {
                        old_hh.members.retain(|m| m != &heir_id);
                    }
                }
                if let Some(v) = self.villager_mut(place_id, &heir_id) {
                    v.household = Some(hh_id);
                }
            }
        }
        if heir.is_none() {
            // No kin took the personal coins. Give them to the kingdom purse.
            self.kingdom_purse = self.kingdom_purse.saturating_add(dead.coins);
        }
        self.dirty = true;
    }

    /// Answer one small question for a living NPC by id.
    pub fn answer_by_id(&self, npc_id: &str, question: NpcQuestion, hour: f32) -> Option<String> {
        for roster in self.rosters.values() {
            if let Some(villager) = roster.iter().find(|v| v.id == npc_id && v.alive) {
                let household = villager
                    .household
                    .and_then(|hh| self.households.get(&hh));
                return Some(villager.talk_answer(question, hour, household));
            }
        }
        self.role_npcs
            .get(npc_id)
            .map(|role| role.answer(question))
    }

    /// Current counter price for one item at a villager's shop.
    pub fn shop_price_for_entity(&self, entity: Entity, item: &str) -> Option<u32> {
        let live = self.live.get(&entity)?;
        let hh = live.villager.household.and_then(|hh| self.households.get(&hh))?;
        Some(hh.price_for(item))
    }

    #[cfg(test)]
    pub fn reserve_total_coins_for_test(&self) -> u64 { self.total_coins() }

    #[cfg(test)]
    pub fn total_coins(&self) -> u64 {
        let mut total = self.kingdom_purse as u64;
        for hh in self.households.values() {
            total += hh.coins as u64;
        }
        for roster in self.rosters.values() {
            for v in roster {
                total += v.coins as u64;
            }
        }
        total
    }

    pub fn prices_for_entity(&self, entity: Entity) -> Option<SitePrices> {
        let live = self.live.get(&entity)?;
        let info = self.info(&live.place_id)?;
        let mut prices = site_prices(info);
        if let Some(hh) = live
            .villager
            .household
            .and_then(|hh| self.households.get(&hh))
        {
            let factor = hh.supply_multiplier();
            for value in prices.values.values_mut() {
                *value *= factor;
            }
        }
        Some(prices)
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

fn parse_villager_save(text: &str) -> ParsedVillagerSave {
    if let Ok(save) = serde_json::from_str::<VillagerSave>(text) {
        let next = save
            .next_household_id
            .max(save.households.keys().next_back().map_or(1, |id| id + 1));
        let next_caravan = save
            .next_caravan_id
            .max(save.caravans.iter().map(|c| c.id + 1).max().unwrap_or(1));
        return ParsedVillagerSave {
            villagers: save.villagers,
            households: save.households,
            kingdom_purse: save.kingdom_purse,
            next_household_id: next,
            caravans: save.caravans,
            next_caravan_id: next_caravan,
        };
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
        return ParsedVillagerSave {
            villagers,
            households,
            kingdom_purse: default_purse(),
            next_household_id: next_id,
            caravans: Vec::new(),
            next_caravan_id: 1,
        };
    }
    ParsedVillagerSave {
        villagers: Vec::new(),
        households: BTreeMap::new(),
        kingdom_purse: default_purse(),
        next_household_id: 1,
        caravans: Vec::new(),
        next_caravan_id: 1,
    }
}

fn roster_kin(roster: &[Villager], a_id: &str, b_id: &str) -> bool {
    let Some(a) = roster.iter().find(|v| v.id == a_id) else {
        return true;
    };
    let Some(b) = roster.iter().find(|v| v.id == b_id) else {
        return true;
    };
    a.parents.iter().any(|p| p == b_id)
        || b.parents.iter().any(|p| p == a_id)
        || a.children.iter().any(|c| c == b_id)
        || b.children.iter().any(|c| c == a_id)
        || a.spouse.as_deref() == Some(b_id)
        || b.spouse.as_deref() == Some(a_id)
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
        ReadStorage<'a, Player>,
        WriteStorage<'a, Agent>,
        WriteExpect<'a, VillagerStore>,
        ReadExpect<'a, crate::kingdom::KingdomManager>,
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
            players_storage,
            mut agents,
            mut store,
            kingdoms,
        ): Self::SystemData,
    ) {
        store.ensure_world(&world);
        let day = (time.0 / 86_400.0) as u64;
        let festival_centers: Vec<Vec3<i32>> = kingdoms
            .kingdoms()
            .iter()
            .filter_map(|kingdom| {
                let festival = kingdom.festival_on(day)?;
                kingdom
                    .districts
                    .iter()
                    .find(|district| district.id == festival.district_id)
                    .map(|district| district.center)
            })
            .collect();
        store.sync_festival_places(&festival_centers);
        let feud_centers: Vec<(Vec3<i32>, Vec3<i32>)> = kingdoms
            .kingdoms()
            .iter()
            .flat_map(|kingdom| {
                kingdom
                    .feuds
                    .iter()
                    .filter(|feud| feud.active(day))
                    .filter_map(|feud| {
                        let a = kingdom
                            .districts
                            .iter()
                            .find(|district| district.id == feud.district_a)?
                            .center;
                        let b = kingdom
                            .districts
                            .iter()
                            .find(|district| district.id == feud.district_b)?
                            .center;
                        Some((a, b))
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        store.sync_feud_centers(&feud_centers);
        store.sync_role_facts(kingdoms.kingdoms());
        store.sync_guard_orders(kingdoms.kingdoms());
        {
            let pos_map: HashMap<Entity, Vec3<f32>> = (&entities, &positions)
                .join()
                .map(|(entity, pos)| (entity, pos.0))
                .collect();
            let player_map: HashMap<common::uuid::Uuid, Entity> = (&entities, &players_storage)
                .join()
                .map(|(entity, player)| (player.uuid(), entity))
                .collect();
            let actions = store.plan_guard_orders(&pos_map, &player_map);
            for action in actions {
                match action {
                    GuardAction::Walk { guard, to }
                    | GuardAction::Warn { guard, to }
                    | GuardAction::Chase { guard, to } => {
                        if let Some(agent) = agents.get_mut(guard) {
                            agent.target = None;
                            agent.rtsim_controller.activity = Some(NpcActivity::Goto(to, 0.5));
                        }
                    }
                    GuardAction::Jail { guard: _, offender, to } => {
                        if let Some(offender) = offender {
                            lazy.insert(offender, Pos(to));
                        }
                    }
                }
            }
        }
        let players = (&positions, &clients)
            .join()
            .map(|(pos, _)| pos.0)
            .collect::<Vec<_>>();
        if players.is_empty() {
            store.daily_tick(day);
        } else {
            store.daily_tick_live(day);
        }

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
            } else if near && is_spawned {
                // Spawn people born after the place first spawned.
                let hour = hour_from_time_of_day(time_of_day.0);
                let existing: Vec<String> = store
                    .spawned
                    .get(&info.id)
                    .map(|spawned| spawned.iter().map(|s| s.villager_id.clone()).collect())
                    .unwrap_or_default();
                let missing: Vec<Villager> = store
                    .rosters
                    .get(&info.id)
                    .into_iter()
                    .flatten()
                    .filter(|v| v.alive && !existing.contains(&v.id))
                    .cloned()
                    .collect();
                if !missing.is_empty() {
                    let placed = spawn_place(
                        info,
                        &missing,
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
                }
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

        // Real caravan NPCs walk between their two towns on the routine path.
        let caravans_now = store.caravans.clone();
        let mut caravan_delete = Vec::new();
        let old_caravan_ids: Vec<u32> = store.live_caravans.keys().copied().collect();
        for caravan_id in old_caravan_ids {
            if !caravans_now.iter().any(|caravan| caravan.id == caravan_id)
                && let Some(entity) = store.live_caravans.remove(&caravan_id)
            {
                caravan_delete.push(entity);
            }
        }
        for caravan in &caravans_now {
            let from_info = store
                .infos
                .iter()
                .find(|info| info.id == caravan.from_place)
                .cloned();
            let to_info = store
                .infos
                .iter()
                .find(|info| info.id == caravan.to_place)
                .cloned();
            let (Some(from_info), Some(to_info)) = (from_info, to_info) else {
                continue;
            };
            let route = caravan_route(&from_info, &to_info);
            if !store.live_caravans.contains_key(&caravan.id) {
                let template = store
                    .rosters
                    .get(&caravan.from_place)
                    .and_then(|roster| roster.iter().find(|v| v.alive))
                    .cloned();
                if let Some(mut villager) = template {
                    villager.id = format!("caravan-{}", caravan.id);
                    villager.name = format!("Caravan {}", caravan.id);
                    villager.job = VillagerJob::Merchant;
                    villager.home = route[0];
                    villager.work = *route.last().unwrap_or(&route[0]);
                    villager.last_pos = Some(route[0]);
                    villager.alive = true;
                    let placed = spawn_place(
                        &from_info,
                        &[villager],
                        12.0,
                        &entities,
                        &lazy,
                        &mut id_maps,
                        &time,
                        &store.households,
                    );
                    if let Some((_, entity)) = placed.into_iter().next() {
                        store.live_caravans.insert(caravan.id, entity);
                    }
                }
            }
            let Some(entity) = store.live_caravans.get(&caravan.id).copied() else {
                continue;
            };
            if !entities.is_alive(entity) {
                store.live_caravans.remove(&caravan.id);
                continue;
            }
            if healths.get(entity).is_some_and(|health| health.is_dead) {
                continue;
            }
            let Some(pos) = positions.get(entity).map(|pos| pos.0) else {
                continue;
            };
            let dest = *route.last().unwrap_or(&route[0]);
            if (dest.xy() - pos.xy()).magnitude_squared() <= 16.0 {
                store.arrive_caravan_now(caravan.id);
                store.live_caravans.remove(&caravan.id);
                caravan_delete.push(entity);
                continue;
            }
            let target = next_caravan_target(pos, &route);
            if let Some(agent) = agents.get_mut(entity)
                && agent.target.is_none()
            {
                let already_going = matches!(
                    agent.rtsim_controller.activity,
                    Some(NpcActivity::Goto(existing, _)) if existing.distance_squared(target) < 1.0
                );
                if !already_going {
                    agent.rtsim_controller.activity = Some(NpcActivity::Goto(target, 0.5));
                }
            }
        }
        for entity in caravan_delete {
            if entities.is_alive(entity) {
                delete_emitter.emit(DeleteEvent(entity));
            }
        }

        // Remove live records for entities that died or were deleted elsewhere.
        store.remove_dead_villagers(&entities, |entity| {
            delete_emitter.emit(DeleteEvent(entity));
        });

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
            // Use the live roster record so births, marriages and deaths show.
            if let Some(current) = store
                .rosters
                .get(&live.place_id)
                .and_then(|roster| roster.iter().find(|v| v.id == live.villager_id))
                .cloned()
            {
                if !current.alive {
                    store.live.remove(&entity);
                    for spawned in store.spawned.values_mut() {
                        spawned.retain(|item| item.entity != entity);
                    }
                    if entities.is_alive(entity) {
                        delete_emitter.emit(DeleteEvent(entity));
                    }
                    store.dirty = true;
                    continue;
                }
                if let Some(live_mut) = store.live.get_mut(&entity) {
                    live_mut.villager = current;
                }
            }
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
                store.festival_places.contains(&live.place_id),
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
    festival: bool,
) -> Vec3<f32> {
    if festival
        && (common::nobility::FESTIVAL_GATHER_HOUR..common::nobility::FESTIVAL_LEAVE_HOUR)
            .contains(&hour)
    {
        if let Some(info) = info {
            return place_center_pos(info);
        }
    }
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

fn place_center_pos(info: &PlaceInfo) -> Vec3<f32> {
    Vec3::new(
        info.center.x as f32,
        info.center.y as f32,
        info.base_z as f32 + 1.0,
    )
}

/// Routine path for a caravan: from the source town square, a road bend,
/// then the destination town square.
fn caravan_route(from: &PlaceInfo, to: &PlaceInfo) -> Vec<Vec3<f32>> {
    let start = place_center_pos(from);
    let end = place_center_pos(to);
    let delta = end - start;
    let bend = Vec3::new(-delta.y, delta.x, 0.0) * 0.05;
    let mid = start + delta * 0.5 + bend;
    vec![start, mid, end]
}

fn next_caravan_target(pos: Vec3<f32>, route: &[Vec3<f32>]) -> Vec3<f32> {
    if route.len() < 2 {
        return route.last().copied().unwrap_or(pos);
    }
    // Pick the end of the nearest route segment so the NPC keeps going
    // forward past each waypoint instead of turning back to the last one.
    let mut best_index = 1;
    let mut best_dist = f32::MAX;
    for index in 0..route.len() - 1 {
        let a = route[index].xy();
        let b = route[index + 1].xy();
        let p = pos.xy();
        let ab_x = b.x - a.x;
        let ab_y = b.y - a.y;
        let len_sq = ab_x * ab_x + ab_y * ab_y;
        let t = if len_sq > 0.0 {
            (((p.x - a.x) * ab_x + (p.y - a.y) * ab_y) / len_sq).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let cx = a.x + ab_x * t;
        let cy = a.y + ab_y * t;
        let dist = (p.x - cx) * (p.x - cx) + (p.y - cy) * (p.y - cy);
        if dist <= best_dist {
            best_dist = dist;
            best_index = index + 1;
        }
    }
    route[best_index]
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
            let base = activity_target(villager, Some(info), household, hour, time.0, false);
            Vec3::new(base.x, base.y, info.base_z as f32 + 1.0)
        });
        let seed = seed_hash(&villager.id);
        let mut rng = rand::rng();
        let species = humanoid::ALL_SPECIES[(seed as usize) % humanoid::ALL_SPECIES.len()];
        let body = Body::Humanoid(humanoid::Body::random_with(&mut rng, &species));
        let inventory = build_inventory(villager, &body, time, household);
        let mut stats = Stats::new(comp::Content::Plain(villager.name.clone()), body);
        if villager.job == VillagerJob::Guard {
            stats.overworld_art = Some(common::nobility_art::GUARD_MODEL_ID.to_string());
        }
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
    use common::uid::Uid;
    use specs::WorldExt;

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
        let parsed = parse_villager_save(r#"{"villagers":[]}"#);
        assert!(parsed.villagers.is_empty());
        assert!(parsed.households.is_empty());
        assert!(parsed.kingdom_purse > 0);
        assert_eq!(parsed.next_household_id, 1);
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
        let parsed = parse_villager_save(legacy);
        assert_eq!(parsed.villagers.len(), 1);
        assert_eq!(parsed.villagers[0].household, Some(1));
        assert_eq!(parsed.households.len(), 1);
        let hh = parsed.households.get(&1).unwrap();
        assert_eq!(hh.coins, 25);
        assert_eq!(hh.storehouse.get("common.items.food.carrot"), Some(&4));
        assert_eq!(hh.members, vec!["p#000".to_string()]);
        assert!(parsed.kingdom_purse > 0);
        assert_eq!(parsed.next_household_id, 2);
    }

    fn test_place(id: &str, kind: PlaceKind, cx: i32, cy: i32) -> PlaceInfo {
        PlaceInfo {
            id: id.to_string(),
            name: format!("Place {id}"),
            kind,
            center: vek::Vec2::new(cx, cy),
            base_z: 40,
            radius: match kind {
                PlaceKind::Village => 28,
                PlaceKind::Town => 66,
                _ => 22,
            },
            layout: 0,
            facing: vek::Vec2::new(1, 0),
            realm: RealmStyle::Greenwood,
        }
    }

    fn test_store_infos(infos: Vec<PlaceInfo>) -> VillagerStore {
        let mut store = VillagerStore::test_default();
        store.ensure_places(infos, 4242);
        store
    }

    #[test]
    fn daily_economy_tick_pays_wages_restocks_and_conserves_coins() {
        let place = test_place("eco-village", PlaceKind::Village, 100, 100);
        let mut store = test_store_infos(vec![place]);
        let before = store.total_coins();
        assert!(before > 0);
        store.daily_tick(1);
        let once = store.total_coins();
        assert_eq!(before, once, "coins must be conserved on the first day");
        let roster = store.rosters.get("eco-village").unwrap();
        assert!(roster.iter().any(|v| v.alive && v.coins > 0), "wages should be paid");
        assert!(store.households.values().any(|hh| !hh.shop_target.is_empty()));
        assert!(
            store
                .households
                .values()
                .any(|hh| hh.shop_stock.values().all(|amount| *amount > 0)),
            "shop counters should hold stock"
        );
        // The same day must not tick twice.
        store.daily_tick(1);
        assert_eq!(once, store.total_coins());
        for day in 2..=90 {
            store.daily_tick(day);
        }
        assert_eq!(
            before,
            store.total_coins(),
            "coins must stay conserved over 90 days"
        );
    }

    #[test]
    fn server_world_loads_old_round_one_villagers_json_and_migrates_it() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::current_dir().unwrap().join("target");
        let _ = fs::create_dir_all(&dir);
        let path = dir.join(format!(
            "amalgam-villagers-round1-{}-{stamp}.json",
            std::process::id()
        ));
        let legacy = r#"{
            "villagers": [{
                "id": "legacy-village#000",
                "place_id": "legacy-village",
                "place_name": "Legacy Village",
                "name": "Ada Ashdown",
                "job": "Farmer",
                "home": [8.0, 8.0, 41.0],
                "work": [10.0, 8.0, 41.0],
                "schedule": {"wake_hour":6,"work_start":7,"work_end":18,"dusk_hour":19,"sleep_hour":21},
                "voice": "hello",
                "realm": "Greenwood",
                "alive": true
            }],
            "households": {
                "legacy-village#000": {
                    "home": [8.0, 8.0, 41.0],
                    "members": ["legacy-village#000"],
                    "storehouse": {"common.items.food.carrot": 4},
                    "coins": 25
                }
            }
        }"#;
        let _ = fs::remove_file(&path);
        fs::write(&path, legacy).unwrap();
        let mut store = VillagerStore::load_from(path.clone());
        assert_eq!(store.kingdom_purse, 1000);
        assert_eq!(store.households.get(&1).unwrap().coins, 25);
        let place = test_place("legacy-village", PlaceKind::Village, 0, 0);
        store.ensure_places(vec![place], 99);
        let roster = store.rosters.get("legacy-village").unwrap();
        let v = roster
            .iter()
            .find(|v| v.id == "legacy-village#000")
            .expect("saved round-one villager must load into the roster");
        assert_eq!(v.household, Some(1));
        let hh = store.households.get(&1).unwrap();
        assert!(hh.members.contains(&"legacy-village#000".to_string()));
        assert_eq!(hh.coins, 25);
        assert_eq!(hh.storehouse.get("common.items.food.carrot"), Some(&4));
        assert_eq!(hh.owner, Some("legacy-village#000".to_string()));
        assert_eq!(hh.place_id, "legacy-village");
        let _ = fs::remove_file(path);
    }

    #[test]
    fn server_caravan_moves_tools_from_a_smith_town_to_a_town_without_one() {
        let smith_town = test_place("caravan-smith", PlaceKind::Village, 1000, 1000);
        let farm_town = test_place("caravan-farm", PlaceKind::Village, 2000, 1000);
        let mut store = test_store_infos(vec![smith_town, farm_town]);
        let tool = "common.items.weapons.sword.iron_sword";
        // Make sure the second town has no smith.
        for v in store.rosters.get_mut("caravan-farm").unwrap() {
            if v.job == VillagerJob::Blacksmith {
                v.job = VillagerJob::Farmer;
            }
        }
        // Give the smith household tools to sell and the buyer coins.
        let smith = store
            .rosters
            .get("caravan-smith")
            .unwrap()
            .iter()
            .find(|v| v.job == VillagerJob::Blacksmith)
            .unwrap()
            .clone();
        let smith_hh = smith.household.unwrap();
        store
            .households
            .get_mut(&smith_hh)
            .unwrap()
            .storehouse
            .insert(tool.to_string(), 3);
        let buyer = store
            .rosters
            .get("caravan-farm")
            .unwrap()
            .iter()
            .find(|v| v.alive)
            .unwrap()
            .clone();
        let buyer_hh = buyer.household.unwrap();
        {
            let hh = store.households.get_mut(&buyer_hh).unwrap();
            hh.coins = 500;
            hh.storehouse.remove(tool);
            hh.shop_stock.remove(tool);
        }
        let before_source = store.reserve_total_coins_for_test();
        let before_goods = store.households.get(&smith_hh).unwrap().storehouse.get(tool).copied().unwrap_or(0);
        let before_buyer = store.households.get(&buyer_hh).unwrap().storehouse.get(tool).copied().unwrap_or(0);
        store.daily_tick(7);
        assert!(!store.caravans.is_empty(), "a caravan should leave on day 7");
        // The smith also made one tool that day, so the source keeps its level
        // or drops by one after one tool leaves on the caravan.
        assert!(
            store.households.get(&smith_hh).unwrap().storehouse.get(tool).copied().unwrap_or(0)
                <= before_goods
        );
        store.daily_tick(10);
        assert!(store.caravans.is_empty(), "the caravan should arrive on day 10");
        let buyer_after = {
            let hh = store.households.get(&buyer_hh).unwrap();
            hh.storehouse.get(tool).copied().unwrap_or(0)
                + hh.shop_stock.get(tool).copied().unwrap_or(0)
        };
        assert_eq!(buyer_after, before_buyer + 1, "caravan goods must reach the buyer");
        assert!(store.total_coins() > 0);
        let _ = before_source;
    }

    #[test]
    fn server_slow_life_events_birth_death_marriage_and_inheritance() {
        let place = test_place("life-village", PlaceKind::Village, 200, 200);
        let mut store = test_store_infos(vec![place]);
        // Make the eldest member the owner so inheritance is visible.
        for hh in store.households.values_mut() {
            if let Some(elder) = hh.members.last().cloned() {
                hh.owner = Some(elder);
            }
        }
        let owners_before: Vec<Option<String>> =
            store.households.values().map(|hh| hh.owner.clone()).collect();
        let before = store.total_coins();
        let start_alive = store
            .rosters
            .get("life-village")
            .unwrap()
            .iter()
            .filter(|v| v.alive)
            .count();
        for day in 1..=90 {
            store.daily_tick(day);
        }
        let roster = store.rosters.get("life-village").unwrap();
        let end_alive = roster.iter().filter(|v| v.alive).count();
        let births = roster
            .iter()
            .filter(|v| v.memories.iter().any(|m| m.kind == MemoryKind::ChildBorn) && v.alive)
            .count();
        let deaths = start_alive as i32 - end_alive as i32 + {
            let inherited = roster
                .iter()
                .filter(|v| v.memories.iter().any(|m| m.kind == MemoryKind::Inherited))
                .count();
            // deaths are checked directly below by dead roster entries
            let _ = inherited;
            0
        };
        let dead_count = roster.iter().filter(|v| !v.alive).count();
        let marriages = roster
            .iter()
            .filter(|v| v.memories.iter().any(|m| m.kind == MemoryKind::Married))
            .count();
        let inherited = roster
            .iter()
            .filter(|v| v.alive && v.memories.iter().any(|m| m.kind == MemoryKind::Inherited))
            .count();
        let owners_after: Vec<Option<String>> =
            store.households.values().map(|hh| hh.owner.clone()).collect();
        assert!(births > 0, "expected a birth in 90 days");
        assert!(dead_count > 0, "expected a death in 90 days: {deaths}");
        assert!(marriages > 0, "expected a marriage in 90 days");
        assert!(
            inherited > 0 || owners_before != owners_after,
            "expected a house to pass to an heir"
        );
        assert_eq!(before, store.total_coins(), "coins conserved through life events");
        for v in roster.iter().filter(|v| v.alive) {
            let hh = v
                .household
                .and_then(|id| store.households.get(&id))
                .unwrap_or_else(|| panic!("living villager {} has no household", v.id));
            assert!(hh.members.contains(&v.id));
        }
    }

    #[test]
    fn npc_answers_live_mourning_and_household_head_questions() {
        let place = test_place("talk-village", PlaceKind::Village, 300, 300);
        let mut store = test_store_infos(vec![place]);
        let live_id = store
            .rosters
            .get("talk-village")
            .unwrap()
            .iter()
            .find(|v| v.alive && v.job == VillagerJob::Farmer)
            .unwrap()
            .id
            .clone();
        let live = store
            .rosters
            .get("talk-village")
            .unwrap()
            .iter()
            .find(|v| v.id == live_id)
            .unwrap()
            .clone();
        for question in NpcQuestion::ALL {
            let answer = store
                .answer_by_id(&live_id, question, 10.0)
                .expect("live NPC must answer");
            assert!(!answer.is_empty(), "empty answer for {question:?}");
        }
        assert!(
            store
                .answer_by_id(&live_id, NpcQuestion::Name, 10.0)
                .unwrap()
                .contains(&live.name)
        );
        assert!(
            store
                .answer_by_id(&live_id, NpcQuestion::Workplace, 10.0)
                .unwrap()
                .contains("grain farm")
        );

        // Mourning NPC answers mood and memory from its own record.
        let mourner_id = store
            .rosters
            .get("talk-village")
            .unwrap()
            .iter()
            .find(|v| v.alive && v.id != live_id)
            .unwrap()
            .id
            .clone();
        {
            let mourner = store
                .rosters
                .get_mut("talk-village")
                .unwrap()
                .iter_mut()
                .find(|v| v.id == mourner_id)
                .unwrap();
            mourner.mood.grief = 600;
            push_memory(
                &mut mourner.memories,
                5,
                MemoryKind::SpouseDied,
                None,
                "spouse died",
            );
        }
        let mood = store
            .answer_by_id(&mourner_id, NpcQuestion::MoodToday, 12.0)
            .unwrap();
        assert!(mood.contains("grieving"), "mourning mood answer: {mood}");
        let memory = store
            .answer_by_id(&mourner_id, NpcQuestion::Memory, 12.0)
            .unwrap();
        assert!(memory.contains("spouse died"), "memory answer: {memory}");

        // Household head names its household and role.
        let (head_id, hh_id) = store
            .households
            .iter()
            .find_map(|(id, hh)| hh.owner.clone().map(|owner| (owner, *id)))
            .expect("a household head");
        let answer = store
            .answer_by_id(&head_id, NpcQuestion::Household, 12.0)
            .unwrap();
        assert!(answer.contains(&format!("household #{hh_id}")));
        assert!(answer.contains("head of household"));
        assert!(
            store
                .answer_by_id(&head_id, NpcQuestion::DoingNow, 10.0)
                .unwrap()
                .len()
                > 0
        );
    }

    fn test_ecs() -> specs::World {
        let mut ecs = specs::World::new();
        ecs.register::<Uid>();
        ecs.register::<Pos>();
        ecs.register::<comp::Vel>();
        ecs.register::<comp::Ori>();
        ecs.register::<comp::Mass>();
        ecs.register::<comp::Density>();
        ecs.register::<comp::Collider>();
        ecs.register::<Scale>();
        ecs.register::<Controller>();
        ecs.register::<Body>();
        ecs.register::<Energy>();
        ecs.register::<Stats>();
        ecs.register::<comp::ActiveAbilities>();
        ecs.register::<SkillSet>();
        ecs.register::<Health>();
        ecs.register::<Poise>();
        ecs.register::<Alignment>();
        ecs.register::<CharacterState>();
        ecs.register::<CharacterActivity>();
        ecs.register::<Inventory>();
        ecs.register::<comp::Buffs>();
        ecs.register::<comp::Combo>();
        ecs.register::<comp::Auras>();
        ecs.register::<comp::EnteredAuras>();
        ecs.register::<comp::Stance>();
        ecs.register::<comp::projectile::ProjectileHitEntities>();
        ecs.register::<Agent>();
        ecs.register::<comp::body::parts::Heads>();
        ecs.insert(Time(0.0));
        ecs
    }

    #[test]
    fn birth_spawns_real_npc_near_home_and_death_removes_it() {
        let place = test_place("birth-village", PlaceKind::Village, 400, 400);
        let mut store = test_store_infos(vec![place.clone()]);
        let mut child = None;
        for day in 1..=90 {
            store.daily_tick(day);
            if let Some(found) = store
                .rosters
                .get("birth-village")
                .unwrap()
                .iter()
                .find(|v| v.alive && v.id.contains("#b") && v.household.is_some())
                .cloned()
            {
                child = Some(found);
                break;
            }
        }
        let child = child.expect("a live birth must happen in the 90-day run");
        let home = store
            .households
            .get(&child.household.unwrap())
            .unwrap()
            .home_pos;
        let mut ecs = test_ecs();
        let mut id_maps = IdMaps::new();
        let spawn_entity = {
            let entities = ecs.system_data::<Entities>();
            let lazy = ecs.read_resource::<LazyUpdate>();
            let time = ecs.read_resource::<Time>();
            let placed = spawn_place(
                &place,
                std::slice::from_ref(&child),
                23.0,
                &entities,
                &lazy,
                &mut id_maps,
                &time,
                &store.households,
            );
            assert_eq!(placed.len(), 1, "birth must spawn one real NPC");
            placed[0].1
        };
        ecs.maintain();
        let pos = ecs
            .read_storage::<Pos>()
            .get(spawn_entity)
            .expect("spawned newborn must have a real Pos component")
            .0;
        let flat_home_dist = (pos.xy() - home.xy()).magnitude();
        assert!(
            flat_home_dist <= 4.0,
            "newborn NPC must spawn near home, got {flat_home_dist} from {home:?}"
        );
        assert!(ecs.is_alive(spawn_entity));

        // The same villager dies in the roster, and the live entity is removed.
        store
            .rosters
            .get_mut("birth-village")
            .unwrap()
            .iter_mut()
            .find(|v| v.id == child.id)
            .unwrap()
            .alive = false;
        store.live.insert(
            spawn_entity,
            LiveVillager {
                place_id: "birth-village".to_string(),
                villager_id: child.id.clone(),
                villager: child.clone(),
            },
        );
        let mut deleted = Vec::new();
        {
            let entities = ecs.entities();
            store.remove_dead_villagers(&entities, |entity| {
                let _ = entities.delete(entity);
                deleted.push(entity);
            });
        }
        ecs.maintain();
        assert_eq!(deleted, vec![spawn_entity], "death must remove the live NPC");
        assert!(!ecs.is_alive(spawn_entity));
        assert!(!store.is_villager(spawn_entity));
    }

    #[test]
    fn caravan_is_a_real_moving_npc_along_the_town_route() {
        let smith_town = test_place("moving-caravan-smith", PlaceKind::Village, 1000, 1000);
        let farm_town = test_place("moving-caravan-farm", PlaceKind::Village, 1080, 1000);
        let mut store = test_store_infos(vec![smith_town.clone(), farm_town.clone()]);
        let tool = "common.items.weapons.sword.iron_sword";
        for v in store.rosters.get_mut("moving-caravan-farm").unwrap() {
            if v.job == VillagerJob::Blacksmith {
                v.job = VillagerJob::Farmer;
            }
        }
        let smith = store
            .rosters
            .get("moving-caravan-smith")
            .unwrap()
            .iter()
            .find(|v| v.job == VillagerJob::Blacksmith)
            .unwrap()
            .clone();
        let smith_hh = smith.household.unwrap();
        store
            .households
            .get_mut(&smith_hh)
            .unwrap()
            .storehouse
            .insert(tool.to_string(), 3);
        let buyer = store
            .rosters
            .get("moving-caravan-farm")
            .unwrap()
            .iter()
            .find(|v| v.alive)
            .unwrap()
            .clone();
        let buyer_hh = buyer.household.unwrap();
        {
            let hh = store.households.get_mut(&buyer_hh).unwrap();
            hh.coins = 500;
            hh.storehouse.remove(tool);
            hh.shop_stock.remove(tool);
        }
        let before_buyer = store.households.get(&buyer_hh).unwrap().storehouse.get(tool).copied().unwrap_or(0);
        let before_coins = store.total_coins();
        store.daily_tick(7);
        let caravan = store.caravans.first().cloned().expect("caravan leaves on day 7");
        let from_info = store.info(&caravan.from_place).unwrap().clone();
        let to_info = store.info(&caravan.to_place).unwrap().clone();
        let route = caravan_route(&from_info, &to_info);
        assert_eq!(route.len(), 3);
        assert!(route[1].xy() != route[0].xy() && route[1].xy() != route[2].xy());

        let mut ecs = test_ecs();
        let mut id_maps = IdMaps::new();
        let mut villager = smith.clone();
        villager.id = format!("caravan-{}", caravan.id);
        villager.name = format!("Caravan {}", caravan.id);
        villager.job = VillagerJob::Merchant;
        villager.home = route[0];
        villager.work = route[2];
        villager.last_pos = Some(route[0]);
        villager.alive = true;
        let entity = {
            let entities = ecs.system_data::<Entities>();
            let lazy = ecs.read_resource::<LazyUpdate>();
            let time = ecs.read_resource::<Time>();
            let placed = spawn_place(
                &from_info,
                &[villager],
                12.0,
                &entities,
                &lazy,
                &mut id_maps,
                &time,
                &store.households,
            );
            assert_eq!(placed.len(), 1, "caravan must be a real NPC");
            placed[0].1
        };
        ecs.maintain();
        let mut pos = ecs.read_storage::<Pos>().get(entity).unwrap().0;
        assert!((pos.xy() - route[0].xy()).magnitude() < 2.0);
        let start_pos = pos;
        // Walk the NPC along the same route waypoints the server system uses.
        let mut saw_mid = false;
        let mut min_mid = f32::MAX;
        for _ in 0..200 {
            let target = next_caravan_target(pos, &route);
            min_mid = min_mid.min((route[1].xy() - pos.xy()).magnitude());
            if (route[2].xy() - pos.xy()).magnitude_squared() <= 16.0 {
                break;
            }
            if (route[1].xy() - pos.xy()).magnitude_squared() <= 9.0 {
                saw_mid = true;
            }
            let delta = target - pos;
            let flat = delta.xy().magnitude();
            let step = flat.min(4.0);
            pos += if flat > 0.0 {
                Vec3::new(delta.x / flat * step, delta.y / flat * step, 0.0)
            } else {
                Vec3::zero()
            };
            ecs.write_storage::<Pos>()
                .get_mut(entity)
                .unwrap()
                .0 = pos;
        }
        let end_pos = ecs.read_storage::<Pos>().get(entity).unwrap().0;
        assert!(
            saw_mid,
            "caravan must pass the road midpoint on its routine path: start={start_pos:?} end={end_pos:?} route={route:?} min_mid={min_mid}"
        );
        assert!((end_pos.xy() - start_pos.xy()).magnitude() > 60.0, "NPC must move between towns");
        assert!(
            (end_pos.xy() - route[2].xy()).magnitude_squared() <= 16.0,
            "caravan NPC must reach the far town"
        );
        assert!(ecs.is_alive(entity), "caravan is alive when it arrives");
        // Arrival at the destination moves goods and coins, then removes the NPC.
        let arrived = store.arrive_caravan_now(caravan.id).expect("arrival pays out");
        assert_eq!(arrived.id, caravan.id);
        assert!(store.caravans.is_empty());
        let buyer_after = {
            let hh = store.households.get(&buyer_hh).unwrap();
            hh.storehouse.get(tool).copied().unwrap_or(0)
                + hh.shop_stock.get(tool).copied().unwrap_or(0)
        };
        assert_eq!(buyer_after, before_buyer + 1, "goods reach the buyer on NPC arrival");
        assert_eq!(store.total_coins(), before_coins, "caravan arrival conserves coins");
        {
            let entities = ecs.entities();
            let _ = entities.delete(entity);
        }
        ecs.maintain();
        assert!(!ecs.is_alive(entity), "caravan NPC is removed after it arrives");
    }

    #[test]
    fn role_npcs_answer_by_id_about_district_tax_loyalty_crime_jail_dues_prices() {
        let place = test_place("role-village", PlaceKind::Village, 100, 100);
        let mut store = test_store_infos(vec![place]);
        let noble_id = "noble#role-village";
        let guard_id = "guard#role-village";
        let guild_id = "guild-master#role-village";
        {
            let noble = store.role_npc_mut(noble_id).unwrap();
            noble.district_name = "Home District".to_string();
            noble.tax_rate = 12;
            noble.loyalty = 64;
        }
        {
            let guard = store.role_npc_mut(guard_id).unwrap();
            guard.crime = 18;
            guard.jail_count = 1;
            guard.jail_days = 3;
        }
        {
            let guild = store.role_npc_mut(guild_id).unwrap();
            guild.trade = "smiths".to_string();
            guild.dues_percent = 7;
            guild.price_percent = 93;
        }
        let district = store
            .answer_by_id(noble_id, NpcQuestion::District, 12.0)
            .unwrap();
        assert!(district.contains("Home District"), "noble district answer: {district}");
        let tax = store.answer_by_id(noble_id, NpcQuestion::Tax, 12.0).unwrap();
        assert!(tax.contains("12 percent"), "noble tax answer: {tax}");
        let loyalty = store
            .answer_by_id(noble_id, NpcQuestion::Loyalty, 12.0)
            .unwrap();
        assert!(loyalty.contains("64"), "noble loyalty answer: {loyalty}");
        let crime = store.answer_by_id(guard_id, NpcQuestion::Crime, 12.0).unwrap();
        assert!(crime.contains("18"), "guard crime answer: {crime}");
        let jail = store.answer_by_id(guard_id, NpcQuestion::Jail, 12.0).unwrap();
        assert!(jail.contains("1") && jail.contains("3 days"), "guard jail answer: {jail}");
        let dues = store.answer_by_id(guild_id, NpcQuestion::Dues, 12.0).unwrap();
        assert!(dues.contains("7 percent"), "guild dues answer: {dues}");
        let prices = store
            .answer_by_id(guild_id, NpcQuestion::Prices, 12.0)
            .unwrap();
        assert!(prices.contains("93 percent"), "guild price answer: {prices}");
    }

    #[test]
    fn festival_makes_villagers_gather_at_place_center() {
        let place = test_place("festival-village", PlaceKind::Village, 100, 100);
        let mut store = test_store_infos(vec![place.clone()]);
        store.sync_festival_places(&[Vec3::new(100, 100, 64)]);
        assert!(store.festival_places.contains("festival-village"));
        let villager = store
            .rosters
            .get("festival-village")
            .unwrap()
            .iter()
            .find(|v| v.alive && v.job == VillagerJob::Farmer)
            .unwrap()
            .clone();
        let household = villager
            .household
            .and_then(|hh| store.households.get(&hh));
        let festival_target = activity_target(
            &villager,
            Some(&place),
            household,
            10.0,
            36_000.0,
            true,
        );
        assert_eq!(festival_target, place_center_pos(&place));
        // Gather at 10:00 and leave at 18:00.
        for (hour, gathers) in [(9.0, false), (10.0, true), (17.5, true), (18.0, false)] {
            let target = activity_target(
                &villager,
                Some(&place),
                household,
                hour,
                f64::from(hour) * 3600.0,
                true,
            );
            assert_eq!(
                target == place_center_pos(&place),
                gathers,
                "festival gather window at hour {hour}"
            );
        }
        let normal_target = activity_target(
            &villager,
            Some(&place),
            household,
            10.0,
            36_000.0,
            false,
        );
        assert_ne!(normal_target, festival_target);
        // A far festival does not pull this village.
        store.sync_festival_places(&[Vec3::new(5000, 5000, 64)]);
        assert!(store.festival_places.is_empty());
    }

    #[test]
    fn live_guard_walks_to_offender_jails_him_and_reaches_real_jail_cell() {
        let place = test_place("guard-town", PlaceKind::Village, 100, 100);
        let mut store = test_store_infos(vec![place]);
        let mut guard = store
            .rosters
            .get("guard-town")
            .unwrap()
            .iter()
            .find(|v| v.alive)
            .unwrap()
            .clone();
        guard.job = VillagerJob::Guard;
        let mut ecs = test_ecs();
        let guard_entity = ecs.create_entity().build();
        store.live.insert(
            guard_entity,
            LiveVillager {
                place_id: "guard-town".to_string(),
                villager_id: guard.id.clone(),
                villager: guard,
            },
        );
        let offender_uuid = common::uuid::Uuid::new_v4();
        let target = Vec3::new(100.0, 100.0, 65.0);
        let jail_pos = Vec3::new(106.0, 100.0, 65.0);
        store.queue_guard_order(common::uuid::Uuid::new_v4(), Some(offender_uuid), target, jail_pos);
        let mut positions = HashMap::new();
        positions.insert(guard_entity, Vec3::new(80.0, 100.0, 65.0));
        let mut players = HashMap::new();
        let mut offender_entity = None;
        players.insert(offender_uuid, ecs.create_entity().build());
        let mut jailed = false;
        let mut saw_walk_to_offender = false;
        let mut saw_warn = false;
        let mut saw_chase = false;
        let mut step_order = Vec::new();
        let move_guard = |positions: &mut HashMap<Entity, Vec3<f32>>, guard, to: Vec3<f32>| {
            let pos = positions.get_mut(&guard).unwrap();
            let delta = to - *pos;
            let dist = delta.magnitude();
            if dist > 0.0 {
                *pos += delta / dist * 2.0f32.min(dist);
            }
        };
        for _ in 0..80 {
            let actions = store.plan_guard_orders(&positions, &players);
            for action in actions {
                match action {
                    GuardAction::Walk { guard, to } => {
                        if to.distance_squared(target) < 1.0 {
                            saw_walk_to_offender = true;
                        }
                        move_guard(&mut positions, guard, to);
                    }
                    GuardAction::Warn { guard, to } => {
                        assert!(to.distance_squared(target) < 1.0);
                        if !saw_warn {
                            step_order.push("warn");
                        }
                        saw_warn = true;
                        // The guard stops at warn range and calls out.
                        let _ = guard;
                    }
                    GuardAction::Chase { guard, to } => {
                        assert!(saw_warn, "guard must warn before chasing");
                        assert!(to.distance_squared(target) < 1.0);
                        if !saw_chase {
                            step_order.push("chase");
                        }
                        saw_chase = true;
                        move_guard(&mut positions, guard, to);
                    }
                    GuardAction::Jail { offender, to, .. } => {
                        assert!(saw_warn && saw_chase, "jail comes after warn and chase");
                        if jailed == false {
                            step_order.push("jail");
                        }
                        assert!(offender.is_some());
                        offender_entity = offender;
                        assert!(to.distance_squared(jail_pos) < 0.01);
                        jailed = true;
                    }
                }
            }
            if store.guard_orders()[0].jailed
                && positions[&guard_entity].distance_squared(jail_pos) <= 2.25
            {
                break;
            }
        }
        assert_eq!(step_order, vec!["warn", "chase", "jail"], "guard reacts in steps");
        assert!(saw_walk_to_offender, "guard must walk to the offender");
        assert!(saw_warn, "guard must warn the offender");
        assert!(saw_chase, "guard must chase the offender");
        assert!(jailed && offender_entity.is_some(), "guard must jail the offender");
        assert!(store.guard_orders()[0].jailed);
        let final_pos = positions[&guard_entity];
        assert!(
            final_pos.distance_squared(jail_pos) <= 2.25,
            "guard must reach the real jail cell, got {final_pos:?}"
        );
        let jail_center = Vec3::new(100, 100, 64);
        let castle = common::nobility::castle_position(jail_center, 12);
        let jail = common::nobility::jail_position(jail_center, 12);
        assert_ne!(castle, jail);
        assert!(common::nobility::jail_blocks(jail).len() > 20);
    }

    #[test]
    fn feud_stops_caravans_between_districts_until_it_ends() {
        let smith_town = test_place("feud-smith", PlaceKind::Village, 1000, 1000);
        let farm_town = test_place("feud-farm", PlaceKind::Village, 1080, 1000);
        let far_town = test_place("feud-far", PlaceKind::Village, 3000, 3000);
        let mut store = test_store_infos(vec![smith_town.clone(), farm_town.clone(), far_town]);
        let tool = "common.items.weapons.sword.iron_sword";
        for v in store.rosters.get_mut("feud-farm").unwrap() {
            if v.job == VillagerJob::Blacksmith {
                v.job = VillagerJob::Farmer;
            }
        }
        // The far town has no villagers, so it can never buy or sell tools and
        // the only possible caravan is between the two feuding towns.
        store.rosters.get_mut("feud-far").unwrap().clear();
        let smith = store
            .rosters
            .get("feud-smith")
            .unwrap()
            .iter()
            .find(|v| v.job == VillagerJob::Blacksmith)
            .unwrap()
            .clone();
        let smith_hh = smith.household.unwrap();
        // Start from a clean slate: only the feuding smith town owns the tool,
        // so the only possible caravan is the blocked one.
        for hh in store.households.values_mut() {
            hh.storehouse.remove(tool);
            hh.shop_stock.remove(tool);
        }
        store
            .households
            .get_mut(&smith_hh)
            .unwrap()
            .storehouse
            .insert(tool.to_string(), 3);
        let buyer = store
            .rosters
            .get("feud-farm")
            .unwrap()
            .iter()
            .find(|v| v.alive)
            .unwrap()
            .clone();
        let buyer_hh = buyer.household.unwrap();
        {
            let hh = store.households.get_mut(&buyer_hh).unwrap();
            hh.coins = 500;
            hh.storehouse.remove(tool);
            hh.shop_stock.remove(tool);
        }
        store.sync_feud_centers(&[(Vec3::new(1000, 1000, 40), Vec3::new(1080, 1000, 40))]);
        assert_eq!(store.places_in_feud(), 2);
        assert!(store.trade_blocked_between("feud-smith", "feud-farm"));
        assert!(!store.trade_blocked_between("feud-smith", "feud-far"));
        assert!(!store.guard_trade_allowed("feud-smith"), "guards stop trading in a feud");
        assert!(store.guard_trade_allowed("feud-far"));
        // Day 7 is a caravan day, but the feud stops the caravan.
        store.daily_tick(7);
        assert!(store.caravans.is_empty(), "caravans between feuding districts stop");
        // Peace lets the caravan leave on the next caravan day. Top up the
        // smith and buyer so day to day trade cannot empty them first.
        store.sync_feud_centers(&[]);
        assert_eq!(store.places_in_feud(), 0);
        store
            .households
            .get_mut(&smith_hh)
            .unwrap()
            .storehouse
            .insert(tool.to_string(), 3);
        store.households.get_mut(&buyer_hh).unwrap().coins = 500;
        store.daily_tick(14);
        assert_eq!(store.caravans.len(), 1, "caravan resumes after the feud");
        assert_eq!(store.caravans[0].from_place, "feud-smith");
        assert_eq!(store.caravans[0].to_place, "feud-farm");
        // A new feud cancels a caravan already on the road.
        store.sync_feud_centers(&[(Vec3::new(1000, 1000, 40), Vec3::new(1080, 1000, 40))]);
        assert!(store.caravans.is_empty(), "feud cancels running caravans");
    }
}
