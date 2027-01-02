use std::{collections::HashSet, sync::Arc};

use common::{
    comp::{
        Agent, Alignment, CharacterActivity, Pet, PhysicsState, Pos, Stats, Vel,
    },
    event::{CreateNpcEvent, EventBus},
    outcome::Outcome,
    overworld_round5::PetDef,
    overworld_round6_pets,
    resources::Time,
    terrain::{BlockKind, TerrainGrid},
    uid::IdMaps,
    vol::ReadVol,
};
use common_ecs::{Job, Origin, Phase, System};
use specs::{Entities, Entity, Join, Read, ReadExpect, ReadStorage, WriteStorage};
use vek::Vec3;

use crate::client::Client;
use crate::overworld_pets::{
    emit_pet_sound, follow_sound_due, spawn_missing_wild_pets, step_pet_follow,
};

/// One server tick step used for pet following.
const PET_DT: f32 = 0.05;

/// Handles wild pet spawning near players, owned pet following, lost pet
/// recovery, and per-pet follow sounds.
#[derive(Default)]
pub struct Sys;
impl<'a> System<'a> for Sys {
    type SystemData = (
        Entities<'a>,
        ReadExpect<'a, TerrainGrid>,
        WriteStorage<'a, Pos>,
        WriteStorage<'a, Vel>,
        ReadStorage<'a, Alignment>,
        ReadStorage<'a, Pet>,
        ReadStorage<'a, Agent>,
        ReadStorage<'a, CharacterActivity>,
        ReadStorage<'a, Stats>,
        ReadStorage<'a, PhysicsState>,
        ReadStorage<'a, Client>,
        Read<'a, IdMaps>,
        Read<'a, Time>,
        Read<'a, EventBus<CreateNpcEvent>>,
        Read<'a, EventBus<Outcome>>,
        ReadExpect<'a, Arc<world::World>>,
    );

    const NAME: &'static str = "pets";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (
            entities,
            terrain,
            mut positions,
            mut velocities,
            alignments,
            pets,
            agents,
            activities,
            stats,
            physics,
            clients,
            id_maps,
            time,
            npc_bus,
            outcomes,
            world,
        ): Self::SystemData,
    ) {
        const LOST_PET_DISTANCE_THRESHOLD: f32 = 200.0;

        // Spawn the six Round 5 wild pets at their real places when a player is
        // near and that pet is not already alive in the world.
        let existing_pet_ids: HashSet<String> = (&entities, &stats)
            .join()
            .filter_map(|(_, stats)| stats.overworld_art.clone())
            .filter(|art| overworld_round6_pets::is_round5_pet_art(Some(art.as_str())))
            .collect();
        let players: Vec<Vec3<f32>> = (&positions, &clients)
            .join()
            .map(|(pos, _)| pos.0)
            .collect();
        if !players.is_empty() {
            spawn_missing_wild_pets(
                world.overworld_places(),
                &existing_pet_ids,
                &players,
                &npc_bus,
            );
        }

        // Collect owned Round 5 pets and their owner positions before taking
        // mutable access to positions/velocities.
        let owned_pets: Vec<(
            Entity,
            common::uid::Uid,
            Vec3<f32>,
            Vec3<f32>,
            &'static PetDef,
            bool,
        )> = (&entities, &positions, &alignments, &pets, &stats, &agents, &activities)
            .join()
            .filter_map(|(entity, pos, alignment, _pet, stats, agent, activity)| {
                let Alignment::Owned(owner_uid) = alignment else {
                    return None;
                };
                let def =
                    overworld_round6_pets::round5_pet_def(stats.overworld_art.as_deref())?;
                let owner_entity = id_maps.uid_entity(*owner_uid)?;
                let owner_pos = positions.get(owner_entity)?.0;
                let staying = agent.stay_pos.is_some() || activity.is_pet_staying;
                Some((entity, *owner_uid, owner_pos, pos.0, def, staying))
            })
            .collect();

        for (entity, owner_uid, owner_pos, pet_pos, def, staying) in owned_pets {
            let base_z = pet_pos.z.floor() as i32;

            let ground_at = |x: f32, y: f32| -> Option<f32> {
                let target = Vec3::new(x.floor() as i32, y.floor() as i32, base_z);
                let ground = terrain.try_find_ground(target)?;
                let below = terrain.get(ground - Vec3::unit_z()).ok()?;
                if !below.is_solid() {
                    return None;
                }
                // Do not stand in water.
                let feet = terrain.get(ground).ok()?;
                if matches!(feet.kind(), BlockKind::Water) {
                    return None;
                }
                Some(ground.z as f32)
            };
            let walkable_at = |x: f32, y: f32| -> bool {
                let target = Vec3::new(x.floor() as i32, y.floor() as i32, base_z);
                let Some(ground) = terrain.try_find_ground(target) else {
                    return false;
                };
                let Ok(below) = terrain.get(ground - Vec3::unit_z()) else {
                    return false;
                };
                if !below.is_solid() {
                    return false;
                }
                let Ok(feet) = terrain.get(ground) else {
                    return false;
                };
                let Ok(head) = terrain.get(ground + Vec3::unit_z()) else {
                    return false;
                };
                !matches!(feet.kind(), BlockKind::Water)
                    && !matches!(head.kind(), BlockKind::Water)
            };

            let step = step_pet_follow(
                def,
                owner_pos,
                pet_pos,
                staying,
                PET_DT,
                ground_at,
                walkable_at,
            );

            if step.pos != pet_pos {
                if let Some(pos) = positions.get_mut(entity) {
                    pos.0 = step.pos;
                }
                // Direct follow movement is authoritative; zero velocity so
                // physics does not add a second movement or push entities.
                if let Some(vel) = velocities.get_mut(entity) {
                    vel.0 = Vec3::zero();
                }
            }

            // Keep the old lost-pet safety net for owners that moved very far.
            if !staying
                && physics
                    .get(entity)
                    .is_some_and(|physics| physics.on_ground.is_some())
                && owner_pos.distance_squared(step.pos) > LOST_PET_DISTANCE_THRESHOLD.powi(2)
            {
                let fallback = terrain
                    .try_find_ground(owner_pos.map(|e| e.floor() as i32))
                    .map_or(owner_pos, |ground| Vec3::new(
                        owner_pos.x,
                        owner_pos.y,
                        ground.z as f32,
                    ));
                if let Some(pos) = positions.get_mut(entity) {
                    pos.0 = fallback;
                }
                if let Some(vel) = velocities.get_mut(entity) {
                    vel.0 = Vec3::zero();
                }
            }

            if step.moved && !staying {
                let owner_key = owner_uid.0.get();
                if follow_sound_due(&def.id, owner_key, time.0) {
                    let _ = emit_pet_sound(&outcomes, &def.id, false, step.pos);
                }
            }
        }
    }
}
