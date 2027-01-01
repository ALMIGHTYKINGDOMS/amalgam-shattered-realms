//! Server systems for the sky island chain and the active mine.
//!
//! - Lighthouse lamp: lit at night with a turning light beam entity, dark by
//!   day. At night the beam gently steers nearby gliders and ships toward the
//!   lighthouse harbour.
//! - Mine crew: delver miners in the active mine swing at the tunnel wall with
//!   mining sound and block hit feedback on a timer.

use common::{
    comp::{
        Body, CharacterState, LightEmitter, Ori, Pos, Stats, Vel,
        agent::{Sound, SoundKind},
        item::ToolKind,
    },
    event::{EventBus, SoundEvent},
    outcome::Outcome,
    resources::{DeltaTime, Time, TimeOfDay},
    sky_caves::{self, ISLAND_CHAINS, MINES},
    terrain::TerrainGrid,
    vol::ReadVol,
};
use common_ecs::{Job, Origin, Phase, System};
use hashbrown::HashMap;
use specs::{
    Builder, Entities, Entity, Join, LazyUpdate, Read, ReadExpect, ReadStorage, WriteExpect,
    WriteStorage,
};
use vek::Vec3;

/// Runtime state for the sky/cave server system.
#[derive(Default)]
pub struct SkyCaveState {
    lights: HashMap<&'static str, Entity>,
    lamp_heights: HashMap<&'static str, f32>,
    last_height_scan: f64,
    miner_next_swing: HashMap<Entity, f64>,
}

#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (
        Entities<'a>,
        Read<'a, DeltaTime>,
        Read<'a, Time>,
        Read<'a, TimeOfDay>,
        Read<'a, LazyUpdate>,
        Read<'a, EventBus<SoundEvent>>,
        Read<'a, EventBus<Outcome>>,
        ReadExpect<'a, TerrainGrid>,
        ReadStorage<'a, Stats>,
        ReadStorage<'a, Pos>,
        ReadStorage<'a, Body>,
        ReadStorage<'a, CharacterState>,
        WriteStorage<'a, Vel>,
        WriteStorage<'a, LightEmitter>,
        WriteExpect<'a, SkyCaveState>,
    );

    const NAME: &'static str = "sky_caves";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (
            entities,
            dt,
            time,
            time_of_day,
            lazy,
            sound_events,
            outcome_events,
            terrain,
            stats,
            positions,
            bodies,
            character_states,
            mut velocities,
            mut light_emitters,
            mut state,
        ): Self::SystemData,
    ) {
        let hour = (time_of_day.day() / 3600.0) as f32;
        let lamp_strength = sky_caves::lighthouse_lamp_strength(hour);
        let night = lamp_strength > 0.0;

        // Lighthouse lamp position and beam.
        if state.last_height_scan == 0.0 || time.0 - state.last_height_scan > 2.0 {
            state.last_height_scan = time.0;
            for chain in &ISLAND_CHAINS {
                let [x, y] = chain.lighthouse.position;
                if state.lamp_heights.contains_key(chain.id) {
                    continue;
                }
                // Find the ground top under the lighthouse tower.
                let mut found = None;
                for z in (1..=260).rev() {
                    if let Ok(block) = terrain.get(Vec3::new(x, y, z))
                        && block.is_solid()
                    {
                        found = Some(z as f32);
                        break;
                    }
                }
                if let Some(ground) = found {
                    let lamp_y = ground + 1.0 + chain.lighthouse.height as f32 + 1.5;
                    state.lamp_heights.insert(chain.id, lamp_y);
                }
            }
        }

        for chain in &ISLAND_CHAINS {
            let Some(&lamp_y) = state.lamp_heights.get(chain.id) else {
                continue;
            };
            let lamp_pos = Vec3::new(
                chain.lighthouse.position[0] as f32 + 0.5,
                chain.lighthouse.position[1] as f32 + 0.5,
                lamp_y,
            );
            // Beam turns a full circle in about 12 seconds.
            let angle = (time.0 * std::f64::consts::TAU / 12.0) as f32;
            let beam_dir = sky_caves::lighthouse_beam_dir(angle);
            let beam = (beam_dir, 0.82_f32);
            let light_entity = *state.lights.entry(chain.id).or_insert_with(|| {
                let builder = lazy.create_entity(&entities);
                let entity = builder.entity;
                builder
                    .with(Pos(lamp_pos))
                    .with(Vel(Vec3::zero()))
                    .with(Ori::default())
                    .with(LightEmitter {
                        col: vek::Rgb::new(1.0, 0.88, 0.55),
                        strength: 0.0,
                        flicker: 0.15,
                        animated: true,
                        dir: Some(beam),
                    });
                entity
            });
            if let Some(mut emitter) = light_emitters.get_mut(light_entity) {
                emitter.strength = lamp_strength;
                emitter.dir = Some(beam);
            }
        }

        // At night the lighthouse beam guides nearby gliders and ships toward
        // the lighthouse harbour.
        if night {
            for (entity, pos, vel) in (&entities, &positions, &mut velocities).join() {
                let gliding = character_states
                    .get(entity)
                    .is_some_and(|state| state.is_glide() || state.is_glide_wielded());
                let ship = matches!(bodies.get(entity), Some(Body::Ship(_)));
                if !gliding && !ship {
                    continue;
                }
                for chain in &ISLAND_CHAINS {
                    let guides = sky_caves::lighthouse_guides(chain, pos.0, hour);
                    if !guides {
                        continue;
                    }
                    let to = Vec3::new(
                        chain.lighthouse.position[0] as f32 + 0.5 - pos.0.x,
                        chain.lighthouse.position[1] as f32 + 0.5 - pos.0.y,
                        0.0,
                    );
                    if to.magnitude_squared() > 36.0
                        && let Some(dir) = to.try_normalized()
                    {
                        vel.0 += dir * 2.2 * dt.0;
                    }
                    break;
                }
            }
        }

        // Miners in the active mine swing at the tunnel wall on a timer.
        let Some(active_mine) = MINES.iter().find(|mine| mine.is_active()) else {
            return;
        };
        let mut sound_emitter = sound_events.emitter();
        let mut outcome_emitter = outcome_events.emitter();
        let reach = (active_mine.tunnel_length + active_mine.radius) as f32;
        for (entity, stats, pos) in (&entities, &stats, &positions).join() {
            if stats.overworld_art.as_deref() != Some("delver_miner") {
                continue;
            }
            let dx = pos.0.x - active_mine.center[0] as f32;
            let dy = pos.0.y - active_mine.center[1] as f32;
            if dx * dx + dy * dy > reach * reach {
                continue;
            }
            let next = state.miner_next_swing.entry(entity).or_insert(0.0);
            if time.0 < *next {
                continue;
            }
            *next = time.0 + 2.4;
            // Hit the rock face on the outer side of the tunnel.
            let dist = (dx * dx + dy * dy).sqrt().max(0.001);
            let face = Vec3::new(
                (pos.0.x + dx / dist) as i32,
                (pos.0.y + dy / dist) as i32,
                (pos.0.z + 0.4) as i32,
            );
            outcome_emitter.emit(Outcome::DamagedBlock {
                pos: face,
                tool: Some(ToolKind::Pick),
                stage_changed: false,
            });
            sound_emitter.emit(SoundEvent {
                sound: Sound::new(SoundKind::Mine, face.map(|e| e as f32), 6.0, time.0),
            });
        }
        // Remove swing timers for entities that no longer exist.
        state
            .miner_next_swing
            .retain(|entity, _| entities.is_alive(*entity));
    }
}
