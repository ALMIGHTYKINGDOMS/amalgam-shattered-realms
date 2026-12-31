//! Server tick for garden bed pruning, cooking timers, and snapshot broadcasts.

use std::time::{Duration, Instant};

use common::{
    comp::{self, ChatType, Content, InventoryUpdateEvent, Player},
    crops_food,
    event::EventBus,
    outcome::{Outcome, SurvivalSfxKind},
    survival::{self, SurvivalStore},
    terrain::{Block, SpriteKind, TerrainGrid},
    vol::ReadVol,
};
use common_ecs::{Job, Origin, Phase, System};
use common_net::msg::ServerGeneral;
use common_state::BlockChange;
use specs::{Entities, Join, ReadExpect, ReadStorage, WriteExpect, WriteStorage};
use tracing::warn;
use common::uuid::Uuid;
use vek::Vec3;

use crate::client::Client;

#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (
        WriteExpect<'a, SurvivalStore>,
        ReadStorage<'a, Client>,
        ReadStorage<'a, Player>,
        ReadStorage<'a, comp::Pos>,
        WriteStorage<'a, comp::Inventory>,
        WriteStorage<'a, comp::InventoryUpdateBuffer>,
        ReadExpect<'a, TerrainGrid>,
        WriteExpect<'a, BlockChange>,
        ReadExpect<'a, EventBus<Outcome>>,
        Entities<'a>,
    );

    const NAME: &'static str = "survival";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (
            mut store,
            clients,
            players,
            positions,
            mut inventories,
            mut buffers,
            terrain,
            mut block_change,
            outcomes,
            entities,
        ): Self::SystemData,
    ) {
        let _ = positions;
        let now = survival::now_unix_secs();
        let mut changed = false;
        let mut outcome_emitter = outcomes.emitter();

        // Remove garden plots whose placed bed block is gone (only when the
        // chunk is loaded).
        let stale: Vec<_> = store
            .beds()
            .iter()
            .filter_map(|record| {
                terrain
                    .get(record.pos)
                    .ok()
                    .copied()
                    .and_then(|block| {
                        (!survival::is_garden_bed_block(block)).then_some(record.pos)
                    })
            })
            .collect();
        for pos in stale {
            let above = pos + Vec3::unit_z();
            if terrain
                .get(above)
                .ok()
                .and_then(|block| block.get_sprite())
                .is_some_and(crops_food::is_survival_crop_sprite)
            {
                block_change.set(above, Block::air(SpriteKind::Empty));
            }
            store.remove_plot_at(pos);
            changed = true;
        }

        // Keep each garden bed's plant sprite at the current growth stage.
        for record in store.beds() {
            let Some(plot) = record.plot.as_ref() else {
                continue;
            };
            let Some(sprite) = survival::plot_sprite_for(plot, now) else {
                continue;
            };
            let above = record.pos + Vec3::unit_z();
            let current = terrain.get(above).ok().copied();
            let can_replace = current.map_or(true, |block| {
                block.is_air()
                    || block
                        .get_sprite()
                        .is_some_and(crops_food::is_survival_crop_sprite)
            });
            if can_replace && current.and_then(|block| block.get_sprite()) != Some(sprite) {
                block_change.set(above, Block::air(sprite));
            }
        }

        // Simmer loop for active cooking pots.
        let active_pots: Vec<_> = store
            .cooking_jobs()
            .iter()
            .map(|job| job.pot_pos)
            .collect();
        store
            .last_cooking_loop
            .retain(|pos, _| active_pots.contains(pos));
        let due_loops: Vec<_> = store
            .cooking_jobs()
            .iter()
            .filter_map(|job| {
                let last = store.last_cooking_loop.get(&job.pot_pos).copied();
                last.is_none_or(|t| now - t >= 1.3)
                    .then_some(job.pot_pos)
            })
            .collect();
        for pot_pos in due_loops {
            store.last_cooking_loop.insert(pot_pos, now);
            outcome_emitter.emit(Outcome::SurvivalSfx {
                pos: pot_pos.map(|e| e as f32 + 0.5),
                kind: SurvivalSfxKind::CookingLoop,
            });
        }

        let due_jobs = store.take_due_jobs(now);
        if !due_jobs.is_empty() {
            changed = true;
            for job in due_jobs {
                let owner = job.owner;
                let pot_pos = job.pot_pos;
                let Some(item) = comp::Item::new_from_asset(&job.output_item_id).ok() else {
                    continue;
                };
                let mut pushed = false;
                for (entity, player) in (&entities, &players).join() {
                    if player.uuid() != owner {
                        continue;
                    }
                    if let Some(mut inventory) = inventories.get_mut(entity)
                        && inventory.push(item).is_ok()
                    {
                        if let Some(buffer) = buffers.get_mut(entity) {
                            buffer.push(InventoryUpdateEvent::Craft);
                        }
                        pushed = true;
                    }
                    break;
                }
                if !pushed {
                    // Inventory full or owner offline: try again in a moment.
                    let mut retry = job;
                    retry.finishes_at = now + 2.0;
                    store.requeue_job(retry);
                    if let Some(client) = find_client(&clients, &players, owner) {
                        client.send_fallible(ServerGeneral::server_msg(
                            ChatType::CommandInfo,
                            Content::localized("hud-survival-cooking-inventory-full"),
                        ));
                    }
                } else {
                    outcome_emitter.emit(Outcome::SurvivalSfx {
                        pos: pot_pos.map(|e| e as f32 + 0.5),
                        kind: SurvivalSfxKind::CookingFinish,
                    });
                    if let Some(client) = find_client(&clients, &players, owner) {
                        client.send_fallible(ServerGeneral::server_msg(
                            ChatType::CommandInfo,
                            Content::localized("hud-survival-cooking-done-simple"),
                        ));
                    }
                }
            }
        }

        if let Err(error) = store.flush() {
            warn!(?error, "Could not persist survival state");
        }

        let should_broadcast = store
            .last_broadcast
            .map_or(true, |last| last.elapsed() >= Duration::from_millis(500));
        if should_broadcast || changed {
            store.last_broadcast = Some(Instant::now());
            let snapshot = store.snapshot(now);
            for client in (&clients).join() {
                client.send_fallible(ServerGeneral::SurvivalUpdate(snapshot.clone()));
            }
        }
    }
}

fn find_client<'a>(
    clients: &'a ReadStorage<'a, Client>,
    players: &'a ReadStorage<'a, Player>,
    owner: Uuid,
) -> Option<&'a Client> {
    (players, clients)
        .join()
        .find_map(|(player, client)| (player.uuid() == owner).then_some(client))
}
