//! Handlers for player fishing and blade heat/quench actions.

use std::time::{Duration, Instant};

use common::{
    comp::{
        self, ChatType, Content,
        inventory::item::{AbilityMap, MaterialStatManifest},
    },
    event::{EventBus, FishingActionEvent, SmithingActionEvent},
    fishing::{
        self, FISHING_CAST_RANGE, FISHING_COOLDOWN_SECS, FishingAction,
        FishingPhase, FishingResultView, FishingSession, FishingView, ReelOutcome,
    },
    smithing::{
        self, GOOD_QUENCH_SECS, HEAT_TIME_SECS, SMITHING_RANGE, SMITHING_RESULT_SECS,
        SmithingAction, SmithingPhase, SmithingView,
    },
    terrain::{SpriteKind, TerrainGrid},
    vol::ReadVol,
};
use common_net::msg::ServerGeneral;
use rand::RngExt;
use specs::{ReadExpect, ReadStorage, WriteExpect, WriteStorage};
use vek::Vec3;

use crate::{
    client::Client,
    sys::play::{
        PlayStore, SmithingRuntime, FishingRuntime, reel_session, send_view,
        send_smithing_view,
    },
};

use super::{ServerEvent, event_dispatch};

pub(super) fn register_event_systems(builder: &mut specs::DispatcherBuilder) {
    event_dispatch::<FishingActionEvent>(builder, &[]);
    event_dispatch::<SmithingActionEvent>(builder, &[]);
}

fn send_info(client: Option<&Client>, content: Content) {
    if let Some(client) = client {
        client.send_fallible(ServerGeneral::server_msg(ChatType::CommandInfo, content));
    }
}

fn target_center(pos: Vec3<i32>) -> Vec3<f32> { pos.map(|e| e as f32 + 0.5) }

fn eye_distance(
    pos: Option<&comp::Pos>,
    body: Option<&comp::Body>,
    scale: Option<&comp::Scale>,
    target: Vec3<f32>,
) -> f32 {
    let Some(pos) = pos else {
        return f32::MAX;
    };
    let scale = scale.map_or(1.0, |scale| scale.0);
    let eye = pos.0 + Vec3::unit_z() * body.map_or(1.6, |b| b.eye_height(scale));
    eye.distance(target)
}

impl ServerEvent for FishingActionEvent {
    type SystemData<'a> = (
        ReadExpect<'a, TerrainGrid>,
        WriteExpect<'a, PlayStore>,
        ReadStorage<'a, comp::Pos>,
        ReadStorage<'a, comp::Body>,
        ReadStorage<'a, comp::Scale>,
        ReadStorage<'a, Client>,
        WriteStorage<'a, comp::Inventory>,
        WriteStorage<'a, comp::InventoryUpdateBuffer>,
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (terrain, mut store, positions, bodies, scales, clients, mut inventories, mut buffers): Self::SystemData<'_>,
    ) {
        let now = Instant::now();
        let mut rng = rand::rng();
        let store = &mut *store;

        for ev in events {
            let client = clients.get(ev.entity);
            match ev.action {
                FishingAction::Cast { pos } => {
                    let Some(inventory) = inventories.get(ev.entity) else {
                        continue;
                    };
                    if !fishing::is_holding_rod(inventory) {
                        send_info(client, Content::localized("hud-fishing-need-rod"));
                        continue;
                    }
                    if store.fishing_sessions.contains_key(&ev.entity) {
                        send_info(client, Content::localized("hud-fishing-busy"));
                        continue;
                    }
                    if let Some(until) = store.fishing_cooldowns.get(&ev.entity)
                        && *until > now
                    {
                        send_info(client, Content::localized("hud-fishing-cooldown-msg"));
                        continue;
                    }
                    if eye_distance(
                        positions.get(ev.entity),
                        bodies.get(ev.entity),
                        scales.get(ev.entity),
                        target_center(pos),
                    ) > FISHING_CAST_RANGE
                    {
                        send_info(client, Content::localized("hud-fishing-too-far"));
                        continue;
                    }
                    let Some((water, water_pos)) = fishing::find_water(&terrain, pos) else {
                        send_info(client, Content::localized("hud-fishing-not-water"));
                        continue;
                    };
                    let Ok(session) = FishingSession::cast(water, 0.0, fishing::CAST_TO_BITE_SECS) else {
                        send_info(client, Content::localized("hud-fishing-not-water"));
                        continue;
                    };
                    let roll: f32 = rng.random();
                    let runtime = FishingRuntime {
                        session,
                        cast_at: now,
                        roll: roll.clamp(0.0, 0.999_999),
                        water_pos,
                    };
                    let view = FishingView {
                        water: Some(runtime.session.water),
                        phase: FishingPhase::Waiting,
                        active: true,
                        seconds_left: runtime.session.bite_at,
                        rarity_weights: runtime.session.water.rarity_weights(),
                        result: None,
                        cooldown_secs: 0.0,
                    };
                    store.fishing_sessions.insert(ev.entity, runtime);
                    send_view(client, store, ev.entity, view);
                },
                FishingAction::Reel => {
                    let Some(runtime) = store.fishing_sessions.remove(&ev.entity) else {
                        send_info(client, Content::localized("hud-fishing-no-cast"));
                        continue;
                    };
                    let (outcome, view) = reel_session(&runtime, now);
                    store
                        .fishing_cooldowns
                        .insert(ev.entity, now + Duration::from_secs_f32(FISHING_COOLDOWN_SECS));
                    match outcome {
                        ReelOutcome::Catch(catch) => {
                            let drops = catch.capture_items((runtime.roll * 65535.0) as u32);
                            let mut pushed = false;
                            if !drops.is_empty()
                                && let Some(mut inventory) = inventories.get_mut(ev.entity)
                            {
                                let mut all_ok = true;
                                for (_, item) in drops {
                                    if inventory.push(item).is_err() {
                                        all_ok = false;
                                        break;
                                    }
                                }
                                if all_ok {
                                    if let Some(buffer) = buffers.get_mut(ev.entity) {
                                        buffer.push(comp::InventoryUpdateEvent::Craft);
                                    }
                                    pushed = true;
                                }
                            }
                            if pushed {
                                send_info(client, Content::localized("hud-fishing-caught"));
                                send_view(client, store, ev.entity, view);
                            } else {
                                send_info(client, Content::localized("hud-fishing-inventory-full"));
                                let missed = FishingView {
                                    result: Some(FishingResultView::Missed),
                                    ..view.clone()
                                };
                                send_view(client, store, ev.entity, missed);
                            }
                        },
                        ReelOutcome::TooEarly => {
                            send_info(client, Content::localized("hud-fishing-too-early"));
                            send_view(client, store, ev.entity, view);
                        },
                        ReelOutcome::TooLate => {
                            send_info(client, Content::localized("hud-fishing-missed"));
                            send_view(client, store, ev.entity, view);
                        },
                        ReelOutcome::Ended => {
                            send_view(client, store, ev.entity, view);
                        },
                    }
                },
            }
        }
    }
}

impl ServerEvent for SmithingActionEvent {
    type SystemData<'a> = (
        ReadExpect<'a, TerrainGrid>,
        WriteExpect<'a, PlayStore>,
        ReadStorage<'a, comp::Pos>,
        ReadStorage<'a, comp::Body>,
        ReadStorage<'a, comp::Scale>,
        ReadStorage<'a, Client>,
        WriteStorage<'a, comp::Inventory>,
        WriteStorage<'a, comp::InventoryUpdateBuffer>,
        ReadExpect<'a, AbilityMap>,
        ReadExpect<'a, MaterialStatManifest>,
        ReadExpect<'a, EventBus<common::outcome::Outcome>>,
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (
            terrain,
            mut store,
            positions,
            bodies,
            scales,
            clients,
            mut inventories,
            mut buffers,
            ability_map,
            msm,
            _outcomes,
        ): Self::SystemData<'_>,
    ) {
        let now = Instant::now();
        let store = &mut *store;

        for ev in events {
            let client = clients.get(ev.entity);
            match ev.action {
                SmithingAction::Heat { pos } => {
                    let Some(inventory) = inventories.get(ev.entity) else {
                        continue;
                    };
                    let Some(slot) = smithing::held_blade_slot(inventory) else {
                        send_info(client, Content::localized("hud-smith-need-blade"));
                        continue;
                    };
                    if store.smithing_sessions.contains_key(&ev.entity) {
                        send_info(client, Content::localized("hud-smith-busy"));
                        continue;
                    }
                    if eye_distance(
                        positions.get(ev.entity),
                        bodies.get(ev.entity),
                        scales.get(ev.entity),
                        target_center(pos),
                    ) > SMITHING_RANGE
                    {
                        send_info(client, Content::localized("hud-smith-too-far"));
                        continue;
                    }
                    let is_forge = terrain
                        .get(pos)
                        .ok()
                        .and_then(|block| block.get_sprite())
                        == Some(SpriteKind::Forge);
                    if !is_forge {
                        send_info(client, Content::localized("hud-smith-need-forge"));
                        continue;
                    }
                    let item_id = inventory
                        .get(slot)
                        .map(|item| {
                            item.item_definition_id()
                                .itemdef_id()
                                .unwrap_or("blade")
                                .to_string()
                        })
                        .unwrap_or_else(|| "blade".to_string());
                    let runtime = SmithingRuntime {
                        slot,
                        item_id,
                        phase: SmithingPhase::Heating,
                        started: now,
                        pulled_at: None,
                        heat: 0.0,
                    };
                    let view = SmithingView {
                        phase: SmithingPhase::Heating,
                        heat: 0.0,
                        seconds_left: HEAT_TIME_SECS,
                        quality: None,
                        item_id: Some(runtime.item_id.clone()),
                    };
                    store.smithing_sessions.insert(ev.entity, runtime);
                    send_smithing_view(client, store, ev.entity, view);
                },
                SmithingAction::Pull => {
                    let Some(runtime) = store.smithing_sessions.get_mut(&ev.entity) else {
                        send_info(client, Content::localized("hud-smith-no-session"));
                        continue;
                    };
                    if runtime.phase != SmithingPhase::Heating {
                        send_info(client, Content::localized("hud-smith-busy"));
                        continue;
                    }
                    let elapsed = now.duration_since(runtime.started).as_secs_f32();
                    let heat = (elapsed / HEAT_TIME_SECS).clamp(0.0, 1.0);
                    runtime.heat = heat;
                    runtime.pulled_at = Some(now);
                    runtime.phase = SmithingPhase::Hot;
                    let view = SmithingView {
                        phase: SmithingPhase::Hot,
                        heat,
                        seconds_left: GOOD_QUENCH_SECS,
                        quality: None,
                        item_id: Some(runtime.item_id.clone()),
                    };
                    send_smithing_view(client, store, ev.entity, view);
                },
                SmithingAction::Quench { pos } => {
                    if eye_distance(
                        positions.get(ev.entity),
                        bodies.get(ev.entity),
                        scales.get(ev.entity),
                        target_center(pos),
                    ) > FISHING_CAST_RANGE
                    {
                        send_info(client, Content::localized("hud-smith-too-far"));
                        continue;
                    }
                    if fishing::find_water(&terrain, pos).is_none() {
                        send_info(client, Content::localized("hud-smith-need-water"));
                        continue;
                    }
                    let Some(runtime) = store.smithing_sessions.remove(&ev.entity) else {
                        send_info(client, Content::localized("hud-smith-no-session"));
                        continue;
                    };
                    let delay = if runtime.phase == SmithingPhase::Hot {
                        runtime
                            .pulled_at
                            .map(|pulled| now.duration_since(pulled).as_secs_f32())
                            .unwrap_or(0.0)
                    } else {
                        let elapsed = now.duration_since(runtime.started).as_secs_f32();
                        let heat = (elapsed / HEAT_TIME_SECS).clamp(0.0, 1.0);
                        // Quenching straight from the forge counts as a zero-delay quench.
                        let _ = heat;
                        0.0
                    };
                    let heat = if runtime.phase == SmithingPhase::Hot {
                        runtime.heat
                    } else {
                        let elapsed = now.duration_since(runtime.started).as_secs_f32();
                        (elapsed / HEAT_TIME_SECS).clamp(0.0, 1.0)
                    };
                    let quality = inventories
                        .get_mut(ev.entity)
                        .and_then(|mut inventory| {
                            let item = inventory.slot_mut(runtime.slot)?.as_mut()?;
                            smithing::quench_blade(item, heat, delay, &ability_map, &msm)
                        });
                    let Some(quality) = quality else {
                        send_info(client, Content::localized("hud-smith-no-session"));
                        continue;
                    };
                    if let Some(buffer) = buffers.get_mut(ev.entity) {
                        buffer.push(comp::InventoryUpdateEvent::Craft);
                    }
                    send_info(
                        client,
                        Content::localized_with_args(
                            "hud-smith-result-chat",
                            [("quality", quality.name())],
                        ),
                    );
                    let view = SmithingView {
                        phase: SmithingPhase::Idle,
                        heat,
                        seconds_left: 0.0,
                        quality: Some(quality),
                        item_id: Some(runtime.item_id),
                    };
                    store.smithing_views.insert(
                        ev.entity,
                        (view.clone(), Some(now + Duration::from_secs_f32(SMITHING_RESULT_SECS))),
                    );
                    if let Some(client) = client {
                        client.send_fallible(ServerGeneral::SmithingUpdate(view));
                    }
                },
            }
        }
    }
}
