//! Overworld starter features server system:
//! - spawns the starter trader at the first town once,
//! - syncs the saved world spawn point to players,
//! - tells the client when a player is near the trader,
//! - adds extra hostile spawns on Hard difficulty.

use common::{
    assets::{AssetExt, Ron},
    comp::{self, Player},
    event::{CreateNpcEvent, EventBus},
    generation::{EntityConfig, EntityInfo},
    resources::DeltaTime,
    trader,
    world_mode::{
        Difficulty, TRADER_RANGE, TraderNear, WorldSpawnPoint,
    },
};
use common_ecs::{Job, Origin, Phase, System};
use rand::RngExt;
use specs::{
    Entities, Join, Read, ReadExpect, ReadStorage, WriteExpect, WriteStorage,
};
use vek::Vec3;

use crate::{
    Settings, SpawnPoint,
    data_dir::DataDir,
    sys::terrain::SpawnEntityData,
};

/// Tracks whether the starter trader was already placed in this server run.
#[derive(Default)]
pub struct StarterTraderState {
    pub spawned: bool,
}

#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (
        Entities<'a>,
        Read<'a, Settings>,
        Read<'a, DeltaTime>,
        ReadExpect<'a, DataDir>,
        ReadExpect<'a, SpawnPoint>,
        WriteExpect<'a, StarterTraderState>,
        ReadStorage<'a, Player>,
        ReadStorage<'a, comp::Pos>,
        WriteStorage<'a, WorldSpawnPoint>,
        WriteStorage<'a, TraderNear>,
        Read<'a, EventBus<CreateNpcEvent>>,
    );

    const NAME: &'static str = "overworld_starter";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (
            entities,
            settings,
            dt,
            data_dir,
            spawn_point,
            mut trader_state,
            players,
            positions,
            mut spawn_points,
            mut trader_near,
            create_npc_bus,
        ): Self::SystemData,
    ) {
        let mut npc_emitter = create_npc_bus.emitter();
        let mut rng = rand::rng();
        let spawn_pos = spawn_point.0;

        // Place the starter trader in the first town once per server run.
        if !trader_state.spawned {
            trader_state.spawned = true;
            if let Ok(asset) = Ron::<EntityConfig>::load(trader::TRADER_ENTITY_CONFIG) {
                let config = asset.read();
                let pos = spawn_pos + Vec3::new(2.5, 0.0, 0.0);
                let entity_info = EntityInfo::at(pos).with_entity_config(
                    config.clone().into_inner(),
                    Some(trader::TRADER_ENTITY_CONFIG),
                    &mut rng,
                    None,
                );
                if let SpawnEntityData::Npc(data) = SpawnEntityData::from_entity_info(entity_info)
                {
                    let (npc, pos) = data.to_npc_builder();
                    npc_emitter.emit(CreateNpcEvent {
                        pos,
                        ori: comp::Ori::default(),
                        npc,
                    });
                }
            }
        }

        let saved_spawn = common::world_mode::load_world_spawn(&data_dir.path)
            .pos
            .map(|pos| Vec3::new(pos[0], pos[1], pos[2]));
        let difficulty = settings.gameplay.effective_difficulty();
        let mode = settings.gameplay.mode;

        for (_entity, _player) in (&entities, &players).join() {
            let Some(pos) = positions.get(_entity) else {
                continue;
            };
            if spawn_points.get(_entity).map(|p| p.0) != Some(saved_spawn) {
                let _ = spawn_points.insert(_entity, WorldSpawnPoint(saved_spawn));
            }
            let near = pos.0.distance(spawn_pos) <= TRADER_RANGE;
            if trader_near.get(_entity).map(|t| t.0) != Some(near) {
                let _ = trader_near.insert(_entity, TraderNear(near));
            }

            // Hard difficulty: extra hostile spawns near the player.
            if difficulty == Difficulty::Hard
                && !mode.is_creative()
                && dt.0 > 0.0
                && rng.random::<f32>() < 0.06 * dt.0
            {
                let angle = rng.random::<f32>() * std::f32::consts::TAU;
                let dist = 22.0 + rng.random::<f32>() * 14.0;
                let offset = Vec3::new(angle.cos() * dist, angle.sin() * dist, 0.0);
                let pos = pos.0 + offset;
                if let Ok(asset) = Ron::<EntityConfig>::load(
                    "common.entity.wild.aggressive.wolf",
                ) {
                    let config = asset.read();
                    let entity_info = EntityInfo::at(pos).with_entity_config(
                        config.clone().into_inner(),
                        Some("common.entity.wild.aggressive.wolf"),
                        &mut rng,
                        None,
                    );
                    if let SpawnEntityData::Npc(data) =
                        SpawnEntityData::from_entity_info(entity_info)
                    {
                        let (npc, pos) = data.to_npc_builder();
                        npc_emitter.emit(CreateNpcEvent {
                            pos,
                            ori: comp::Ori::default(),
                            npc,
                        });
                    }
                }
            }
        }
    }
}
