//! Applies world mode rules every tick:
//! - Creative: no needs, full health/energy, flight marker, mode synced to the
//!   client so the pause menu and Creative palette appear.
//! - Survival / Hardcore: hunger and thirst decay, resting pauses it, starving
//!   or dehydration deals a small health drain, needs are saved to disk.
//!
//! Damage rules (Creative immunity, Hardcore healing, night danger) live in
//! `events/entity_manipulation.rs` next to `HealthChangeEvent`.

use common::{
    comp::{
        self, CharacterState, HealthChange, Player,
    },
    event::{EmitExt, EventBus, HealthChangeEvent},
    resources::{DeltaTime, Time},
    world_mode::{ActiveWorldMode, CanFly, SurvivalNeeds, WorldMode},
};
use common_ecs::{Job, Origin, Phase, System};
use specs::{
    Entities, Join, Read, ReadExpect, ReadStorage, WriteExpect, WriteStorage,
};

use crate::{
    Settings,
    data_dir::DataDir,
    world_mode::NeedsStore,
};

#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (
        Entities<'a>,
        Read<'a, Settings>,
        Read<'a, DeltaTime>,
        Read<'a, Time>,
        ReadExpect<'a, DataDir>,
        WriteExpect<'a, NeedsStore>,
        ReadStorage<'a, Player>,
        ReadStorage<'a, CharacterState>,
        WriteStorage<'a, comp::Health>,
        WriteStorage<'a, comp::Energy>,
        WriteStorage<'a, ActiveWorldMode>,
        WriteStorage<'a, SurvivalNeeds>,
        WriteStorage<'a, CanFly>,
        Read<'a, EventBus<HealthChangeEvent>>,
    );

    const NAME: &'static str = "world_mode";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (
            entities,
            settings,
            dt,
            time,
            data_dir,
            mut store,
            players,
            character_states,
            mut healths,
            mut energies,
            mut active_modes,
            mut needs_storage,
            mut can_flys,
            health_change_bus,
        ): Self::SystemData,
    ) {
        let mode = settings.gameplay.mode;
        let dt_secs = dt.0.max(0.0);
        let mut health_emitter = health_change_bus.emitter();
        let _ = &data_dir;

        for (entity, player) in (&entities, &players).join() {
            // Keep the synced mode component up to date for every player.
            if active_modes.get(entity).map(|m| m.0) != Some(mode) {
                let _ = active_modes.insert(entity, ActiveWorldMode(mode));
            }

            if mode.is_creative() {
                let _ = needs_storage.remove(entity);
                let _ = can_flys.insert(entity, CanFly);
                if let Some(mut health) = healths.get_mut(entity)
                    && !health.is_dead
                {
                    health.set_fraction(1.0);
                }
                if let Some(mut energy) = energies.get_mut(entity) {
                    energy.refresh();
                }
                continue;
            }

            let _ = can_flys.remove(entity);

            let uuid = player.uuid().to_string();
            let resting = character_states
                .get(entity)
                .is_some_and(|state| matches!(state, CharacterState::Sit));
            if needs_storage.get(entity).is_none() {
                let _ = needs_storage.insert(entity, store.get(&uuid));
            }
            let Some(needs_value) = needs_storage.get_mut(entity).map(|mut needs| {
                needs.tick(dt_secs, mode, resting);
                *needs
            }) else {
                continue;
            };
            store.set(uuid, needs_value);

            // Resting a little restores health slowly in Survival, half as
            // fast in Hardcore.
            if resting && needs_value.starvation_damage_per_sec() <= 0.0 {
                let heal = 0.25 * mode.heal_multiplier() * dt_secs;
                if heal > 0.0
                    && let Some(health) = healths.get_mut(entity)
                    && !health.is_dead
                    && health.current() < health.maximum()
                {
                    health_emitter.emit(HealthChangeEvent {
                        entity,
                        change: HealthChange {
                            amount: heal,
                            by: None,
                            cause: None,
                            time: *time,
                            precise: false,
                            instance: 0,
                        },
                    });
                }
            }

            // Starvation and dehydration drain health when a bar is empty.
            let drain = needs_value.starvation_damage_per_sec();
            if drain > 0.0 && dt_secs > 0.0 {
                health_emitter.emit(HealthChangeEvent {
                    entity,
                    change: HealthChange {
                        amount: -drain * mode.needs_decay_multiplier() * dt_secs,
                        by: None,
                        cause: None,
                        time: *time,
                        precise: false,
                        instance: 0,
                    },
                });
            }

            // Creative has no stamina limit; in Survival/Hardcore sitting also
            // refreshes stamina.
            if resting && let Some(mut energy) = energies.get_mut(entity) {
                energy.refresh();
            }
        }

        let _ = WorldMode::ALL;
        store.maybe_save();
    }
}
