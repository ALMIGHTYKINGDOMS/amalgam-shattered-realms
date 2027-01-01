//! Server tick for swimming: breath, drowning, pressure, buoyancy, currents
//! and drinking fresh water. Uses the shared rules in `common::ocean`.

use common::{
    comp::{self, HealthChange, Player},
    ocean::{self, Salinity},
    ocean_depths::{self, BaitKind, FishingSkill, RodTier, TreasureSpot},
    ocean_round5,
    ocean_round6,
    ocean_fishing::{NetState, TrophyBook},
    ocean_trench,
    ocean_weather::{self, TsunamiFront},
    resources::{ProgramTime, Time},
    terrain::{BlockKind, TerrainGrid},
    uid::Uid,
    vol::ReadVol,
};
use common_ecs::{Job, Origin, Phase, System};
use hashbrown::{HashMap, HashSet};
use serde::{Deserialize, Serialize};
use specs::{Entities, Join, ReadExpect, ReadStorage, WriteStorage};
use std::{
    fs,
    path::PathBuf,
};
use vek::{Vec2, Vec3};

/// Runtime fishing cast waiting to resolve.
pub struct PendingCast {
    pub ready_at: f64,
    pub zone: &'static str,
    pub depth: f32,
    pub rod: RodTier,
    pub bait: BaitKind,
}

/// Playable ocean state for one player. Trophies are saved; cast/net/dive
/// state is session state.
#[derive(Default)]
pub struct PlayerOceanRuntime {
    pub cast: Option<PendingCast>,
    pub net: NetState,
    pub dive_mode: bool,
    pub trophies: TrophyBook,
    pub last_pos: Option<Vec3<f32>>,
    pub tide_z: Option<i32>,
    pub skill: FishingSkill,
    pub quest_stage: usize,
    pub treasure: Option<TreasureSpot>,
    pub siren_resist_until: f64,
    pub raid_day: u32,
    pub raid_hits: u32,
    pub raid_done: bool,
    pub last_siren_msg: Option<f64>,
    pub last_fog_msg: Option<f64>,
    pub freight: Option<FreightState>,
    pub last_pirate_check: f64,
    pub freight_brace_until: f64,
    pub city_return: Option<Vec3<f32>>,
}

/// One active sea freight job carried by a player.
pub struct FreightState {
    pub job_id: &'static str,
    pub from_port: usize,
    pub to_port: usize,
    pub cargo_item: &'static str,
    pub qty: u32,
    pub cargo_held: bool,
    pub last_event: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct OceanSave {
    #[serde(default)]
    trophies: HashMap<String, TrophyBook>,
    #[serde(default)]
    skills: HashMap<String, FishingSkill>,
    #[serde(default)]
    quest_stages: HashMap<String, usize>,
}

/// A running tsunami warning and front.
pub struct TsunamiRuntime {
    pub front: TsunamiFront,
    pub announced: bool,
    pub name: String,
}

/// Runtime ocean state shared by systems and player commands.
#[derive(Default)]
pub struct OceanState {
    swimmers: HashMap<Uid, ocean::SwimState>,
    thirst: HashMap<Uid, ocean::Thirst>,
    last_time: Option<f64>,
    pub boats: HashMap<Uid, ocean::BoatHull>,
    pub bosses: HashMap<Uid, super::ocean_bosses::OceanBossRuntime>,
    pub last_boat_time: Option<f64>,
    pub last_boss_time: Option<f64>,
    pub boss_spawn_timer: f32,
    pub players: HashMap<Uid, PlayerOceanRuntime>,
    pub opened_chests: HashSet<String>,
    pub carved_caves: HashMap<Uid, ocean_round5::CavePlan>,
    pub cave_mouth_open: HashMap<Uid, bool>,
    pub vaults: HashMap<String, ocean::VaultState>,
    pub last_runtime_time: Option<f64>,
    pub trench_spawn_timer: f32,
    pub tsunami: Option<TsunamiRuntime>,
    pub contest: ocean_round6::ContestState,
    pub walker_anchors: HashMap<Uid, Vec3<f32>>,
    save_path: Option<PathBuf>,
    saved_trophies: HashMap<String, TrophyBook>,
    saved_skills: HashMap<String, FishingSkill>,
    saved_quests: HashMap<String, usize>,
}

impl OceanState {
    pub fn load_from(path: PathBuf) -> Self {
        let save = fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<OceanSave>(&text).ok())
            .unwrap_or_default();
        Self {
            save_path: Some(path),
            saved_trophies: save.trophies,
            saved_skills: save.skills,
            saved_quests: save.quest_stages,
            ..Default::default()
        }
    }

    pub fn player_mut(&mut self, uid: Uid) -> &mut PlayerOceanRuntime {
        if !self.players.contains_key(&uid) {
            let mut runtime = PlayerOceanRuntime::default();
            let key = uid.0.to_string();
            if let Some(trophies) = self.saved_trophies.remove(&key) {
                runtime.trophies = trophies;
            }
            if let Some(skill) = self.saved_skills.remove(&key) {
                runtime.skill = skill;
            }
            if let Some(stage) = self.saved_quests.remove(&key) {
                runtime.quest_stage = stage;
            }
            self.players.insert(uid, runtime);
        }
        self.players.get_mut(&uid).expect("player runtime inserted")
    }

    pub fn player(&self, uid: Uid) -> Option<&PlayerOceanRuntime> {
        self.players.get(&uid)
    }

    /// Current breath seconds, maximum and drowning flag for a player.
    pub fn dive_breath(&self, uid: Uid) -> Option<(f32, f32, bool)> {
        self.swimmers
            .get(&uid)
            .map(|s| (s.breath, s.max_breath, s.is_drowning()))
    }

    pub fn save(&self) {
        let Some(path) = &self.save_path else { return };
        let mut trophies = self.saved_trophies.clone();
        let mut skills = self.saved_skills.clone();
        let mut quest_stages = self.saved_quests.clone();
        for (uid, runtime) in &self.players {
            let key = uid.0.to_string();
            if !runtime.trophies.is_empty() {
                trophies.insert(key.clone(), runtime.trophies.clone());
            }
            if runtime.skill != FishingSkill::default() {
                skills.insert(key.clone(), runtime.skill);
            }
            if runtime.quest_stage != 0 {
                quest_stages.insert(key, runtime.quest_stage);
            }
        }
        let save = OceanSave { trophies, skills, quest_stages };
        if let Ok(text) = serde_json::to_string_pretty(&save) {
            let _ = fs::write(path, text);
        }
    }
}

#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (
        specs::WriteExpect<'a, OceanState>,
        Entities<'a>,
        ReadStorage<'a, Player>,
        ReadStorage<'a, Uid>,
        ReadStorage<'a, comp::Pos>,
        ReadStorage<'a, comp::Body>,
        ReadStorage<'a, comp::Inventory>,
        WriteStorage<'a, comp::Vel>,
        WriteStorage<'a, comp::Health>,
        ReadExpect<'a, TerrainGrid>,
        ReadExpect<'a, ProgramTime>,
    );

    const NAME: &'static str = "ocean";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (
            mut ocean_state,
            entities,
            players,
            uids,
            positions,
            bodies,
            inventories,
            mut velocities,
            mut healths,
            terrain,
            program_time,
        ): Self::SystemData,
    ) {
        let now = program_time.0;
        let dt = ocean_state
            .last_time
            .map_or(0.0, |last| (now - last).clamp(0.0, 0.25) as f32);
        ocean_state.last_time = Some(now);
        if dt <= 0.0 {
            return;
        }
        let state = &mut *ocean_state;
        for (entity, _, uid, pos, body, inventory) in (
            &entities,
            &players,
            &uids,
            &positions,
            &bodies,
            &inventories,
        )
            .join()
        {
            let pos = pos.0;
            let head = pos + Vec3::unit_z() * body.eye_height(1.0);
            let head_block = head.map(|e| e.floor() as i32);
            let head_kind = terrain.get(head_block).ok().map(|block| block.kind());
            let submerged = head_kind == Some(BlockKind::Water);
            // Count water blocks from the head to the surface.
            let mut depth = 0.0f32;
            if submerged {
                for dz in 1..=100 {
                    let sample = head_block + Vec3::unit_z() * dz;
                    if terrain
                        .get(sample)
                        .ok()
                        .is_some_and(|block| block.kind() == BlockKind::Water)
                    {
                        depth += 1.0;
                    } else {
                        break;
                    }
                }
            }
            // Find the sea floor below the head to get total depth and height
            // above the floor for trench vents and pressure.
            let mut floor_z = head_block.z;
            let mut below = 0.0f32;
            if submerged {
                for dz in 1..=80 {
                    let sample = head_block - Vec3::unit_z() * dz;
                    if terrain
                        .get(sample)
                        .ok()
                        .is_some_and(|block| block.kind() == BlockKind::Water)
                    {
                        below += 1.0;
                    } else {
                        floor_z = head_block.z - dz;
                        break;
                    }
                }
            }
            let total_depth = depth + below + if submerged { 1.0 } else { 0.0 };
            let fresh_water = ocean::water_at(&terrain, pos.map(|e| e.floor() as i32))
                .is_some_and(|(_, salinity)| salinity == Salinity::Fresh);
            let has_bell = inventory.slots().flatten().any(|item| {
                item.item_definition_id().itemdef_id() == Some(ocean::DIVING_BELL_ITEM_ID)
            });
            let has_suit = inventory.slots().flatten().any(|item| {
                item.item_definition_id().itemdef_id() == Some("common.items.ocean.tools.pressure_suit")
            });
            let has_heat_gear = inventory.slots().flatten().any(|item| {
                item.item_definition_id().itemdef_id() == Some("common.items.ocean.tools.heat_suit")
            });
            let has_gear = |id: &str| {
                inventory
                    .slots()
                    .flatten()
                    .any(|item| item.item_definition_id().itemdef_id() == Some(id))
            };
            let gear = ocean_round6::DivingGear {
                mask: has_gear(ocean_round6::MASK_ITEM),
                fins: has_gear(ocean_round6::FINS_ITEM),
                lantern: has_gear(ocean_round6::LANTERN_ITEM),
                air_bladder: has_gear(ocean_round6::BLADDER_ITEM),
                pressure_suit: has_suit,
                heat_suit: has_heat_gear,
                diving_bell: has_bell,
            };
            let ctx = ocean::SwimContext {
                submerged,
                depth: total_depth,
                has_diving_bell: has_bell,
                fresh_water,
                pos,
                time: now as f32,
            };
            let swim = state.swimmers.entry(*uid).or_default();
            let step = ocean::step_swimming(swim, &ctx, dt);
            // Round 6 gear sets the breath meter and fins boost swimming.
            swim.max_breath = ocean_round6::breath_capacity(&gear);
            swim.breath = swim.breath.min(swim.max_breath);
            let dive_mode = state.players.get(uid).is_some_and(|p| p.dive_mode);
            if submerged
                && let Some(vel) = velocities.get_mut(entity)
            {
                vel.0 = ocean::apply_swim_motion(vel.0, &step, dt);
                if gear.fins {
                    let boost = ocean_round6::swim_speed(&gear);
                    vel.0.x *= boost;
                    vel.0.y *= boost;
                }
                if dive_mode {
                    vel.0.z -= 3.0 * dt;
                }
            }
            // Trench pressure replaces the generic rule so gear gating is real.
            let pressure = if submerged {
                ocean_trench::trench_pressure_damage(total_depth, has_bell, has_suit, dt)
            } else {
                0.0
            };
            let mut plume = 0.0f32;
            if submerged && total_depth >= ocean_trench::TRENCH_MIN_DEPTH {
                let chunk_pos = Vec2::new(
                    head_block.x.div_euclid(32),
                    head_block.y.div_euclid(32),
                );
                if let Some(site) = ocean_trench::trench_for_chunk(chunk_pos, total_depth, 0.2) {
                    let local = Vec2::new(
                        pos.x - (chunk_pos.x * 32) as f32,
                        pos.y - (chunk_pos.y * 32) as f32,
                    );
                    let height = (head_block.z - floor_z) as f32;
                    for vent in &site.vents {
                        plume += ocean_trench::plume_damage(vent, local, height, has_heat_gear);
                    }
                }
            }
            let tier_damage = if submerged {
                ocean_round6::depth_damage(total_depth, &gear, dt)
            } else {
                0.0
            };
            let damage = step.drowning_damage + pressure + plume * dt + tier_damage;
            if damage > 0.0
                && let Some(mut health) = healths.get_mut(entity)
            {
                health.change_by(HealthChange {
                    amount: -damage,
                    by: None,
                    cause: None,
                    time: Time(now),
                    precise: false,
                    instance: 0,
                });
            }
            let thirst = state.thirst.entry(*uid).or_default();
            let dehydrated = thirst.tick(dt);
            if step.can_drink && thirst.is_thirsty() {
                let _ = thirst.drink(common::fishing::WaterKind::River);
            }
            if dehydrated && !fresh_water
                && let Some(mut health) = healths.get_mut(entity)
            {
                let after = health.current();
                if after > 1.0 {
                    health.change_by(HealthChange {
                        amount: -ocean::THIRST_DAMAGE_PER_SEC * dt,
                        by: None,
                        cause: None,
                        time: Time(now),
                        precise: false,
                        instance: 0,
                    });
                }
            }
        }
    }
}
