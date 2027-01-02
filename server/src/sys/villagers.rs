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
        item::{Item, tool::AbilityMap},
        inventory::item::MaterialStatManifest,
    },
    event::{DeleteEvent, EventBus},
    outcome::Outcome,
    overworld_round6_voice::{VoiceEvent, VoiceRole, rare_idle_roll},
    resources::{Time, TimeOfDay},
    rtsim::NpcActivity,
    trade::{SiteId, SitePrices},
    uid::IdMaps,
    villagers::{
        Activity, PlaceInfo, PlaceKind, RealmEconomy, RealmStyle, Villager, VillagerJob,
        hour_from_time_of_day, nearest_hostile, plan_residents, site_prices,
    },
};
use common_ecs::{Job, Origin, Phase, System};
use serde::{Deserialize, Serialize};
use specs::{
    Builder, Entities, Entity, Join, LazyUpdate, Read, ReadExpect, ReadStorage, WriteExpect,
    WriteStorage,
};
use std::{
    collections::HashMap,
    fs,
    num::NonZeroU32,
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
    last_wage_day: Option<u64>,
}

#[derive(Clone, Debug)]
struct VoiceRequest {
    event: VoiceEvent,
    role: VoiceRole,
    town_id: String,
    speaker_key: String,
    pos: Vec3<f32>,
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
    economy: RealmEconomy,
    voice_prev_health: HashMap<Entity, f32>,
    voice_targets: HashMap<Entity, Entity>,
    dirty: bool,
    last_save: Instant,
}

impl Default for VillagerStore {
    fn default() -> Self { Self::load_from(PathBuf::new()) }
}

impl VillagerStore {
    pub fn load_from(path: PathBuf) -> Self {
        let saved = fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<VillagerSave>(&text).ok())
            .map(|save| {
                save.villagers
                    .into_iter()
                    .map(|v| (v.id.clone(), v))
                    .collect()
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
            economy: RealmEconomy::new(),
            voice_prev_health: HashMap::new(),
            voice_targets: HashMap::new(),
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
        let text = serde_json::to_string_pretty(&VillagerSave { villagers })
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
        let land = world::land::Land::from_sim(world.sim());
        self.infos.extend(common::villagers::hearthwake_place_infos(|center| {
            land.get_surface_alt_approx(center).floor() as i32 + 1
        }));
        self.rosters.clear();
        self.spawned.clear();
        self.live.clear();
        self.voice_prev_health.clear();
        self.voice_targets.clear();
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

    /// Live place, villager id and guard flag for a spawned villager entity.
    /// Used by trade voice hooks and tests.
    pub fn live_identity(&self, entity: Entity) -> Option<(String, String, bool)> {
        let live = self.live.get(&entity)?;
        Some((
            live.place_id.clone(),
            live.villager_id.clone(),
            live.villager.job == VillagerJob::Guard,
        ))
    }

    /// Shared Hearthwake realm economy: worker wages and tavern meal buys.
    pub fn economy(&self) -> &RealmEconomy { &self.economy }

    /// A Hearthwake tavern worker buys all cooked realm meals in the player's
    /// inventory and pays coins. Returns `(meals_sold, coins_paid)`.
    pub fn sell_cooked_meals_to_player(
        &mut self,
        entity: Entity,
        inventory: &mut Inventory,
        ability_map: &AbilityMap,
        msm: &MaterialStatManifest,
    ) -> Option<(u32, u32)> {
        let live = self.live.get(&entity)?;
        if !live.villager.job.buys_cooked_meals() {
            return None;
        }
        let place_kind = self.info(&live.place_id)?.kind;
        let meals: Vec<_> = inventory
            .slots_with_id()
            .filter_map(|(slot_id, slot)| {
                let item = slot.as_ref()?;
                let item_id = item.item_definition_id().itemdef_id()?.to_owned();
                common::realm_blocks::tavern_buy_offer(&item_id)?;
                Some((slot_id, item_id, item.amount()))
            })
            .collect();
        if meals.is_empty() {
            return None;
        }
        let mut sold = 0u32;
        let mut coins = 0u32;
        for (slot_id, item_id, amount) in meals {
            let Some(sale) = self.economy.sell_cooked_meal(&item_id, amount, place_kind) else {
                continue;
            };
            let Some(amount_nz) = NonZeroU32::new(amount) else {
                continue;
            };
            let _ = inventory.take_amount(slot_id, amount_nz, ability_map, msm);
            sold = sold.saturating_add(amount);
            coins = coins.saturating_add(sale.total);
        }
        if sold == 0 {
            return None;
        }
        if let Ok(mut coin) = Item::new_from_asset(COIN_ITEM) {
            let _ = coin.set_amount(coins);
            let _ = inventory.push(coin);
        }
        Some((sold, coins))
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

fn build_inventory(villager: &Villager, body: &Body, time: &Time) -> Inventory {
    let mut rng = rand::rng();
    let loadout = LoadoutBuilder::empty()
        .with_asset_expect(villager.job.loadout_asset_for(villager.realm), &mut rng, None)
        .build();
    let mut inventory = Inventory::with_loadout(loadout, *body);
    if villager.realm != RealmStyle::Hearthwake && !RealmStyle::keeps_uniform(villager.job) {
        let _ = inventory.replace_loadout_item(
            EquipSlot::Armor(comp::inventory::slot::ArmorSlot::Chest),
            Some(Item::new_from_asset_expect(villager.realm.shirt_asset())),
            *time,
        );
    }
    let mut add = |asset: &str, amount: u32| {
        let mut item = Item::new_from_asset_expect(asset);
        if item.set_amount(amount).is_ok() {
            let _ = inventory.push(item);
        }
    };
    if villager.trades() {
        add(COIN_ITEM, 600);
        // Stock comes from the shop's stock spots (multiplier from markers).
        let mult = villager.stock_multiplier.max(1);
        for offer in villager.goods() {
            add(offer.item, offer.stock.saturating_mul(mult));
        }
    }
    inventory
}

fn work_patrol_pos(villager: &Villager, time_secs: f64) -> Vec3<f32> {
    let radius = villager.job.work_loop_radius();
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
        Read<'a, EventBus<Outcome>>,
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
            outcomes,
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
        let mut voice_requests: Vec<VoiceRequest> = Vec::new();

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
                        last_wage_day: None,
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
            store.voice_prev_health.remove(&entity);
            store.voice_targets.remove(&entity);
            for spawned in store.spawned.values_mut() {
                spawned.retain(|item| item.entity != entity);
            }
        }

        // Guard targets, schedule movement and work loops.
        let hour = hour_from_time_of_day(time_of_day.0);
        let live_entities = store.live.keys().copied().collect::<Vec<_>>();
        let idle_candidate = if live_entities.is_empty() {
            None
        } else {
            Some(live_entities[(time.0 * 4.0).rem_euclid(live_entities.len() as f64) as usize])
        };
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
            let role = if villager.job == VillagerJob::Guard {
                VoiceRole::Guard
            } else {
                VoiceRole::Villager
            };

            // Voice triggers: greeting, warning on hurt villagers, crime seen
            // on health loss, and a rare idle line from one live speaker.
            let current_health = healths
                .get(entity)
                .map(|health| health.current())
                .unwrap_or(0.0);
            if let Some(prev_health) = store.voice_prev_health.insert(entity, current_health)
                && current_health + 0.5 < prev_health
            {
                let nearest_guard = store
                    .live
                    .iter()
                    .filter(|(_, other)| other.villager.job == VillagerJob::Guard)
                    .filter_map(|(guard_entity, guard)| {
                        positions
                            .get(*guard_entity)
                            .map(|guard_pos| (guard, guard_pos.0))
                    })
                    .filter(|(_, guard_pos)| guard_pos.distance(pos) <= 64.0)
                    .min_by(|a, b| {
                        a.1.distance(pos)
                            .partial_cmp(&b.1.distance(pos))
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                let (speaker_key, speaker_pos) = nearest_guard
                    .map(|(guard, guard_pos)| (guard.villager_id.clone(), guard_pos))
                    .unwrap_or_else(|| (format!("{}_guard", live.villager_id), pos));
                voice_requests.push(VoiceRequest {
                    event: VoiceEvent::CrimeSeen,
                    role: VoiceRole::Guard,
                    town_id: live.place_id.clone(),
                    speaker_key,
                    pos: speaker_pos,
                });
            }
            let max_health = healths
                .get(entity)
                .map(|health| health.maximum())
                .unwrap_or(1.0);
            if current_health > 0.0 && current_health < max_health * 0.4 {
                voice_requests.push(VoiceRequest {
                    event: VoiceEvent::Warning,
                    role,
                    town_id: live.place_id.clone(),
                    speaker_key: live.villager_id.clone(),
                    pos,
                });
            }
            if players.iter().any(|player| player.distance(pos) <= 12.0) {
                voice_requests.push(VoiceRequest {
                    event: VoiceEvent::Greeting,
                    role,
                    town_id: live.place_id.clone(),
                    speaker_key: live.villager_id.clone(),
                    pos,
                });
            }
            if idle_candidate == Some(entity)
                && rare_idle_roll((entity.id() as u64) ^ time.0.to_bits())
            {
                voice_requests.push(VoiceRequest {
                    event: VoiceEvent::RareIdle,
                    role,
                    town_id: live.place_id.clone(),
                    speaker_key: live.villager_id.clone(),
                    pos,
                });
            }

            // Hearthwake workers pay one daily wage into the realm economy.
            let day = (time.0 / 86_400.0).floor() as u64;
            if villager.realm == RealmStyle::Hearthwake
                && villager.activity(hour) == Activity::Work
                && store
                    .live
                    .get(&entity)
                    .is_some_and(|entry| entry.last_wage_day != Some(day))
            {
                let place_kind = store
                    .info(&live.place_id)
                    .map(|info| info.kind)
                    .unwrap_or(PlaceKind::Village);
                if let Some(entry) = store.live.get_mut(&entity) {
                    entry.last_wage_day = Some(day);
                }
                store.economy.pay_wage(villager.job, place_kind);
            }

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

            // Guard target tracking: warning while engaging a hostile target,
            // arrest once that target is dead or gone (subdued).
            let current_target = agents
                .get(entity)
                .and_then(|agent| agent.target)
                .map(|target| target.target)
                .filter(|target| {
                    healths
                        .get(*target)
                        .is_some_and(|health| !health.is_dead)
                });
            if let Some(prev_target) = store.voice_targets.get(&entity).copied() {
                let subdued = !entities.is_alive(prev_target)
                    || healths
                        .get(prev_target)
                        .is_none_or(|health| health.is_dead);
                if subdued {
                    voice_requests.push(VoiceRequest {
                        event: VoiceEvent::Arrest,
                        role: VoiceRole::Guard,
                        town_id: live.place_id.clone(),
                        speaker_key: live.villager_id.clone(),
                        pos,
                    });
                    store.voice_targets.remove(&entity);
                } else if current_target != Some(prev_target) {
                    store.voice_targets.remove(&entity);
                }
            }
            if let Some(target) = current_target {
                store.voice_targets.insert(entity, target);
                voice_requests.push(VoiceRequest {
                    event: VoiceEvent::Warning,
                    role,
                    town_id: live.place_id.clone(),
                    speaker_key: live.villager_id.clone(),
                    pos,
                });
            }

            let Some(agent) = agents.get_mut(entity) else {
                continue;
            };
            if agent.target.is_some() {
                continue;
            }

            let target = match villager.activity(hour) {
                Activity::Work => {
                    // Shopkeepers, smiths, bakers and innkeepers stand at
                    // their counter, forge, oven or bar; guards and outdoor
                    // workers patrol around their work spot.
                    if villager.job.work_loop_radius() <= 1.4 {
                        villager.work
                    } else {
                        work_patrol_pos(villager, time.0)
                    }
                }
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

        if !players.is_empty() && !voice_requests.is_empty() {
            // Urgent events get the town's voice before greetings and idle.
            voice_requests.sort_by_key(|request| match request.event {
                VoiceEvent::CrimeSeen | VoiceEvent::Arrest => 0,
                VoiceEvent::Warning => 1,
                VoiceEvent::Greeting => 2,
                VoiceEvent::Trade | VoiceEvent::Festival => 3,
                VoiceEvent::RareIdle => 4,
            });
            let mut outcome_emitter = outcomes.emitter();
            for request in voice_requests {
                if let Some(cue) = crate::overworld_voice::trigger_voice(
                    request.event,
                    request.role,
                    &request.town_id,
                    &request.speaker_key,
                    request.pos,
                    &players,
                    time.0,
                ) {
                    crate::overworld_voice::emit_cue(&mut outcome_emitter, &cue);
                }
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
        let inventory = build_inventory(villager, &body, time);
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

