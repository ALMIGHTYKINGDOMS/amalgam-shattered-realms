//! Server tick for the fishing line and the blade heat and quench step.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use common::{
    comp::{
        self, ChatType, Content, InventoryUpdateEvent,
        inventory::{
            item::{AbilityMap, MaterialStatManifest},
            slot::InvSlotId,
        },
    },
    fishing::{
        self, FISHING_COOLDOWN_SECS, FISHING_RESULT_SECS, FishingPhase, FishingResultView,
        FishingSession, FishingView, ReelOutcome,
    },
    smithing::{
        self, BladeQuality, GOOD_QUENCH_SECS, HEAT_TIME_SECS, HOT_TIMEOUT_SECS, SmithingPhase,
        SmithingView,
    },
};
use common_ecs::{Job, Origin, Phase, System};
use common_net::msg::ServerGeneral;
use rand::RngExt;
use specs::{ReadExpect, ReadStorage, WriteExpect, WriteStorage};
use vek::Vec3;

use crate::client::Client;

/// One active fishing line for a player.
pub struct FishingRuntime {
    pub session: FishingSession,
    pub cast_at: Instant,
    pub roll: f32,
    pub water_pos: Vec3<i32>,
}

/// One active blade heat and quench step for a player.
pub struct SmithingRuntime {
    pub slot: InvSlotId,
    pub item_id: String,
    pub phase: SmithingPhase,
    pub started: Instant,
    pub pulled_at: Option<Instant>,
    pub heat: f32,
}

/// Runtime state for fishing and smithing sessions. Kept in memory; no file
/// persistence is needed.
#[derive(Default)]
pub struct PlayStore {
    pub fishing_sessions: HashMap<specs::Entity, FishingRuntime>,
    pub fishing_views: HashMap<specs::Entity, (FishingView, Option<Instant>)>,
    pub fishing_cooldowns: HashMap<specs::Entity, Instant>,
    pub smithing_sessions: HashMap<specs::Entity, SmithingRuntime>,
    pub smithing_views: HashMap<specs::Entity, (SmithingView, Option<Instant>)>,
}

pub fn send_view(client: Option<&Client>, store: &mut PlayStore, entity: specs::Entity, view: FishingView) {
    if let Some(client) = client {
        client.send_fallible(ServerGeneral::FishingUpdate(view.clone()));
    }
    let expires = if view.active || view.result.is_none() {
        None
    } else {
        Some(Instant::now() + Duration::from_secs_f32(FISHING_RESULT_SECS))
    };
    store.fishing_views.insert(entity, (view, expires));
}

pub fn send_smithing_view(
    client: Option<&Client>,
    store: &mut PlayStore,
    entity: specs::Entity,
    view: SmithingView,
) {
    if let Some(client) = client {
        client.send_fallible(ServerGeneral::SmithingUpdate(view.clone()));
    }
    let expires = if view.phase == SmithingPhase::Idle && view.quality.is_none() {
        None
    } else if view.phase == SmithingPhase::Idle {
        Some(Instant::now() + Duration::from_secs_f32(smithing::SMITHING_RESULT_SECS))
    } else {
        None
    };
    store.smithing_views.insert(entity, (view, expires));
}

pub fn fishing_view_for(runtime: &FishingRuntime, now: Instant) -> (FishingView, bool) {
    let elapsed = now.duration_since(runtime.cast_at).as_secs_f32();
    let weights = runtime.session.water.rarity_weights();
    if elapsed > runtime.session.bite_end {
        let view = FishingView {
            water: Some(runtime.session.water),
            phase: FishingPhase::Done,
            active: false,
            seconds_left: 0.0,
            rarity_weights: weights,
            result: Some(FishingResultView::Missed),
            cooldown_secs: FISHING_COOLDOWN_SECS,
        };
        return (view, true);
    }
    let (phase, seconds_left) = if elapsed < runtime.session.bite_at {
        (FishingPhase::Waiting, runtime.session.bite_at - elapsed)
    } else {
        (FishingPhase::Biting, runtime.session.bite_end - elapsed)
    };
    (
        FishingView {
            water: Some(runtime.session.water),
            phase,
            active: true,
            seconds_left,
            rarity_weights: weights,
            result: None,
            cooldown_secs: 0.0,
        },
        false,
    )
}

#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (
        WriteExpect<'a, PlayStore>,
        ReadStorage<'a, Client>,
        WriteStorage<'a, comp::Inventory>,
        WriteStorage<'a, comp::InventoryUpdateBuffer>,
        ReadExpect<'a, AbilityMap>,
        ReadExpect<'a, MaterialStatManifest>,
        ReadStorage<'a, comp::Player>,
    );

    const NAME: &'static str = "play";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (mut store, clients, mut inventories, mut buffers, ability_map, msm, players): Self::SystemData,
    ) {
        let _ = (&players, &ability_map, &msm);
        let now = Instant::now();
        let store = &mut *store;

        // Fishing: send phase and countdown updates; time out a missed bite.
        let mut fishing_sends: Vec<(specs::Entity, FishingView, bool)> = Vec::new();
        for (&entity, runtime) in store.fishing_sessions.iter() {
            let (view, missed) = fishing_view_for(runtime, now);
            fishing_sends.push((entity, view, missed));
        }
        for (entity, view, missed) in fishing_sends {
            let client = clients.get(entity);
            if missed {
                store.fishing_sessions.remove(&entity);
                store
                    .fishing_cooldowns
                    .insert(entity, now + Duration::from_secs_f32(FISHING_COOLDOWN_SECS));
                if let Some(client) = client {
                    client.send_fallible(ServerGeneral::server_msg(
                        ChatType::CommandInfo,
                        Content::localized("hud-fishing-missed"),
                    ));
                }
            }
            send_view(client, store, entity, view);
        }

        // Smithing: show heat and quench window; cool an ignored hot blade to Poor.
        let mut smithing_sends: Vec<(specs::Entity, SmithingView)> = Vec::new();
        let mut cooled: Vec<specs::Entity> = Vec::new();
        for (&entity, runtime) in store.smithing_sessions.iter() {
            let view = match runtime.phase {
                SmithingPhase::Heating => {
                    let elapsed = now.duration_since(runtime.started).as_secs_f32();
                    let heat = (elapsed / HEAT_TIME_SECS).clamp(0.0, 1.0);
                    SmithingView {
                        phase: SmithingPhase::Heating,
                        heat,
                        seconds_left: (HEAT_TIME_SECS - elapsed).max(0.0),
                        quality: None,
                        item_id: Some(runtime.item_id.clone()),
                    }
                },
                SmithingPhase::Hot => {
                    let pulled = runtime.pulled_at.unwrap_or(runtime.started);
                    let delay = now.duration_since(pulled).as_secs_f32();
                    if delay > HOT_TIMEOUT_SECS {
                        cooled.push(entity);
                        SmithingView {
                            phase: SmithingPhase::Idle,
                            heat: 0.0,
                            seconds_left: 0.0,
                            quality: Some(BladeQuality::Poor),
                            item_id: Some(runtime.item_id.clone()),
                        }
                    } else {
                        SmithingView {
                            phase: SmithingPhase::Hot,
                            heat: runtime.heat,
                            seconds_left: (GOOD_QUENCH_SECS - delay).max(0.0),
                            quality: None,
                            item_id: Some(runtime.item_id.clone()),
                        }
                    }
                },
                SmithingPhase::Idle => SmithingView::default(),
            };
            smithing_sends.push((entity, view));
        }
        for &entity in &cooled {
            let Some(runtime) = store.smithing_sessions.remove(&entity) else {
                continue;
            };
            let mut quality = BladeQuality::Poor;
            if let Some(mut inventory) = inventories.get_mut(entity)
                && let Some(Some(item)) = inventory.slot_mut(runtime.slot)
                && let Some(q) = smithing::quench_blade(
                    item,
                    runtime.heat,
                    HOT_TIMEOUT_SECS + 1.0,
                    &ability_map,
                    &msm,
                )
            {
                quality = q;
                if let Some(buffer) = buffers.get_mut(entity) {
                    buffer.push(InventoryUpdateEvent::Craft);
                }
            }
            if let Some(client) = clients.get(entity) {
                client.send_fallible(ServerGeneral::server_msg(
                    ChatType::CommandInfo,
                    Content::localized("hud-smith-cooled"),
                ));
            }
            let view = SmithingView {
                phase: SmithingPhase::Idle,
                heat: runtime.heat,
                seconds_left: 0.0,
                quality: Some(quality),
                item_id: Some(runtime.item_id),
            };
            send_smithing_view(clients.get(entity), &mut *store, entity, view);
        }
        for (entity, view) in smithing_sends {
            if view.phase == SmithingPhase::Idle && cooled.contains(&entity) {
                continue;
            }
            send_smithing_view(clients.get(entity), &mut *store, entity, view);
        }

        // Clear old result views after their display time.
        let expired_fishing: Vec<_> = store
            .fishing_views
            .iter()
            .filter_map(|(&entity, (_, expires))| {
                expires.is_some_and(|expires| now >= expires).then_some(entity)
            })
            .collect();
        for entity in expired_fishing {
            store.fishing_views.remove(&entity);
            if let Some(client) = clients.get(entity) {
                client.send_fallible(ServerGeneral::FishingUpdate(FishingView::default()));
            }
        }
        let expired_smithing: Vec<_> = store
            .smithing_views
            .iter()
            .filter_map(|(&entity, (_, expires))| {
                expires.is_some_and(|expires| now >= expires).then_some(entity)
            })
            .collect();
        for entity in expired_smithing {
            store.smithing_views.remove(&entity);
            if let Some(client) = clients.get(entity) {
                client.send_fallible(ServerGeneral::SmithingUpdate(SmithingView::default()));
            }
        }
    }
}

/// Pick a random catch for a water type.
pub fn pick_roll() -> f32 {
    let mut rng = rand::rng();
    let roll: f32 = rng.random();
    roll.clamp(0.0, 0.999_999)
}

/// Outcome for a reel, shared by the event handler.
pub fn reel_session(runtime: &FishingRuntime, now: Instant) -> (ReelOutcome, FishingView) {
    let elapsed = now.duration_since(runtime.cast_at).as_secs_f32();
    let (_, outcome) = runtime.session.reel(elapsed, runtime.roll);
    let weights = runtime.session.water.rarity_weights();
    let view = match outcome {
        ReelOutcome::Catch(catch) => {
            let result = match catch {
                fishing::Catch::Fish(id) => {
                    let fish = fishing::fish(id);
                    FishingResultView::Caught {
                        item_id: catch.item_id().to_string(),
                        rarity: fish.map(|fish| fish.rarity),
                        bycatch: false,
                    }
                },
                fishing::Catch::Bycatch => FishingResultView::Caught {
                    item_id: catch.item_id().to_string(),
                    rarity: None,
                    bycatch: true,
                },
            };
            FishingView {
                water: Some(runtime.session.water),
                phase: FishingPhase::Done,
                active: false,
                seconds_left: 0.0,
                rarity_weights: weights,
                result: Some(result),
                cooldown_secs: FISHING_COOLDOWN_SECS,
            }
        },
        ReelOutcome::TooEarly => FishingView {
            water: Some(runtime.session.water),
            phase: FishingPhase::Done,
            active: false,
            seconds_left: 0.0,
            rarity_weights: weights,
            result: Some(FishingResultView::Spooked),
            cooldown_secs: FISHING_COOLDOWN_SECS,
        },
        ReelOutcome::TooLate => FishingView {
            water: Some(runtime.session.water),
            phase: FishingPhase::Done,
            active: false,
            seconds_left: 0.0,
            rarity_weights: weights,
            result: Some(FishingResultView::Missed),
            cooldown_secs: FISHING_COOLDOWN_SECS,
        },
        ReelOutcome::Ended => FishingView::default(),
    };
    (outcome, view)
}
