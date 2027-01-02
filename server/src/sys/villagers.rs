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
    resources::{Time, TimeOfDay},
    rtsim::NpcActivity,
    trade::{SiteId, SitePrices},
    uid::IdMaps,
    villagers::{
        Activity, PlaceInfo, PlaceKind, RealmStyle, Villager, VillagerJob, hour_from_time_of_day,
        nearest_hostile, plan_residents, site_prices,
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

#[derive(Clone, Debug, Serialize, Deserialize)]
struct VillagerSave {
    villagers: Vec<Villager>,
    #[serde(default)]
    households: BTreeMap<String, VillagerHousehold>,
}

/// Persistent household for a villager: home, shared storehouse and coins.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct VillagerHousehold {
    home: Vec3<f32>,
    #[serde(default)]
    members: Vec<String>,
    #[serde(default)]
    storehouse: BTreeMap<String, u32>,
    #[serde(default)]
    coins: u32,
}

impl VillagerHousehold {
    fn from_villager(villager: &Villager) -> Self {
        let mut storehouse = BTreeMap::new();
        for offer in villager.goods() {
            storehouse.insert(offer.item.to_string(), offer.stock);
        }
        Self {
            home: villager.home,
            members: vec![villager.id.clone()],
            storehouse,
            coins: 600,
        }
    }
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
    households: BTreeMap<String, VillagerHousehold>,
    dirty: bool,
    last_save: Instant,
}

impl Default for VillagerStore {
    fn default() -> Self { Self::load_from(PathBuf::new()) }
}

impl VillagerStore {
    pub fn load_from(path: PathBuf) -> Self {
        let save = fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<VillagerSave>(&text).ok());
        let (saved, households) = save
            .map(|save| {
                (
                    save.villagers
                        .into_iter()
                        .map(|v| (v.id.clone(), v))
                        .collect(),
                    save.households,
                )
            })
            .unwrap_or_default();
        Self {
            path,
            world_seed: None,
            infos: Vec::new(),
            rosters: HashMap::new(),
            spawned: HashMap::new(),
            live: HashMap::new(),
            saved_pool: saved,
            households,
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
            let roster = plan_residents(&info)
                .into_iter()
                .map(|planned| {
                    if let Some(saved) = self.saved_pool.get(&planned.id) {
                        let mut merged = planned;
                        merged.alive = saved.alive;
                        merged.last_pos = saved.last_pos;
                        merged
                    } else {
                        planned
                    }
                })
                .collect::<Vec<_>>();
            self.rosters.insert(info.id.clone(), roster);
        }
        for roster in self.rosters.values() {
            for villager in roster {
                let household = self
                    .households
                    .entry(villager.id.clone())
                    .or_insert_with(|| VillagerHousehold::from_villager(villager));
                household.home = villager.home;
                if !household.members.contains(&villager.id) {
                    household.members.push(villager.id.clone());
                }
            }
        }
        self.world_seed = Some(seed);
        self.dirty = true;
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

    /// Update the villager's household storehouse/coins after a completed
    /// player trade. `given` left the villager, `received` went to them.
    pub fn record_trade(
        &mut self,
        entity: Entity,
        given: &[(String, u32)],
        received: &[(String, u32)],
    ) {
        let Some(villager_id) = self.live.get(&entity).map(|live| live.villager_id.clone())
        else {
            return;
        };
        let Some(household) = self.households.get_mut(&villager_id) else {
            return;
        };
        apply_household_trade(household, given, received);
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

fn apply_household_trade(
    household: &mut VillagerHousehold,
    given: &[(String, u32)],
    received: &[(String, u32)],
) {
    for (item, qty) in given {
        if item == COIN_ITEM {
            household.coins = household.coins.saturating_sub(*qty);
        } else if let Some(stock) = household.storehouse.get_mut(item) {
            *stock = stock.saturating_sub(*qty);
            if *stock == 0 {
                household.storehouse.remove(item);
            }
        }
    }
    for (item, qty) in received {
        if item == COIN_ITEM {
            household.coins = household.coins.saturating_add(*qty);
        } else if *qty > 0 {
            *household.storehouse.entry(item.clone()).or_insert(0) += *qty;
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
    household: Option<&VillagerHousehold>,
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
            for (item, stock) in &household.storehouse {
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

            let target = match villager.activity(hour) {
                Activity::Work => work_patrol_pos(villager, time.0),
                Activity::Home | Activity::Social => villager.home,
            };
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

fn spawn_place(
    info: &PlaceInfo,
    roster: &[Villager],
    hour: f32,
    entities: &Entities,
    lazy: &LazyUpdate,
    id_maps: &mut IdMaps,
    time: &Time,
    households: &BTreeMap<String, VillagerHousehold>,
) -> Vec<(Villager, Entity)> {
    let mut placed = Vec::new();
    for villager in roster.iter().filter(|v| v.alive) {
        let start = villager.last_pos.unwrap_or_else(|| {
            let base = match villager.activity(hour) {
                Activity::Work => villager.work,
                Activity::Home | Activity::Social => villager.home,
            };
            Vec3::new(base.x, base.y, info.base_z as f32 + 1.0)
        });
        let seed = seed_hash(&villager.id);
        let mut rng = rand::rng();
        let species = humanoid::ALL_SPECIES[(seed as usize) % humanoid::ALL_SPECIES.len()];
        let body = Body::Humanoid(humanoid::Body::random_with(&mut rng, &species));
        let inventory = build_inventory(villager, &body, time, households.get(&villager.id));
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
    fn household_trade_deducts_stock_and_adds_coins() {
        let mut household = VillagerHousehold {
            home: Vec3::zero(),
            members: vec!["v#000".to_string()],
            storehouse: BTreeMap::new(),
            coins: 10,
        };
        household
            .storehouse
            .insert("common.items.food.carrot".to_string(), 5);
        apply_household_trade(
            &mut household,
            &[
                ("common.items.food.carrot".to_string(), 2),
                (COIN_ITEM.to_string(), 3),
            ],
            &[(COIN_ITEM.to_string(), 9)],
        );
        assert_eq!(
            household.storehouse.get("common.items.food.carrot"),
            Some(&3)
        );
        assert_eq!(household.coins, 16);
    }

    #[test]
    fn old_villager_save_without_households_loads() {
        let save: VillagerSave = serde_json::from_str(r#"{"villagers":[]}"#).unwrap();
        assert!(save.villagers.is_empty());
        assert!(save.households.is_empty());
    }
}
