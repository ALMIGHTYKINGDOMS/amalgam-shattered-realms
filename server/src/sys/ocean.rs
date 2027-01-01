//! Server tick for swimming: breath, drowning, pressure, buoyancy, currents
//! and drinking fresh water. Uses the shared rules in `common::ocean`.

use common::{
    comp::{self, HealthChange, Player},
    ocean::{self, Salinity},
    resources::{ProgramTime, Time},
    terrain::{BlockKind, TerrainGrid},
    uid::Uid,
    vol::ReadVol,
};
use common_ecs::{Job, Origin, Phase, System};
use hashbrown::HashMap;
use specs::{Entities, Join, ReadExpect, ReadStorage, WriteStorage};
use vek::Vec3;

/// Runtime swim state kept per player. Not saved.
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
                for dz in 1..=64 {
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
            let fresh_water = ocean::water_at(&terrain, pos.map(|e| e.floor() as i32))
                .is_some_and(|(_, salinity)| salinity == Salinity::Fresh);
            let has_bell = inventory.slots().flatten().any(|item| {
                item.item_definition_id().itemdef_id() == Some(ocean::DIVING_BELL_ITEM_ID)
            });
            let ctx = ocean::SwimContext {
                submerged,
                depth,
                has_diving_bell: has_bell,
                fresh_water,
                pos,
                time: now as f32,
            };
            let swim = state.swimmers.entry(*uid).or_default();
            let step = ocean::step_swimming(swim, &ctx, dt);
            if submerged
                && let Some(vel) = velocities.get_mut(entity)
            {
                vel.0 = ocean::apply_swim_motion(vel.0, &step, dt);
            }
            let damage = step.drowning_damage + step.pressure_damage;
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
