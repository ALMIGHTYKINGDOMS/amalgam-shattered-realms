pub use common::event::{
    ArcingEvent, AssignClassSkillEvent, AuraEvent, BonkEvent, BuffEvent, CastClassSkillEvent,
    ChangeAbilityEvent, ChangeBodyEvent, PickClassEvent, PickRaceEvent, UnlockClassSkillEvent,
    ChangeStanceEvent, ChatEvent, ClientDisconnectEvent, ClientDisconnectWithoutPersistenceEvent,
    ComboChangeEvent, CommandEvent, CommRequestEvent, CreateAuraEntityEvent, CreateItemDropEvent,
    CreateKingdomCaravanEvent, CreateKingdomUnitEvent, CreateKingdomUnitSpawnEvent, CreateKingdomVillagerEvent, CreateKingdomWarHostEvent, CreateNpcEvent,
    CreateNpcGroupEvent, CreateObjectEvent, CreatePoolEvent, CreateShipEvent,
    CreateSpecialEntityEvent, CreateSpriteEvent, DeleteCharacterEvent, DeleteEvent, DestroyEvent,
    DialogueEvent, DownedEvent, EnergyChangeEvent, EntityAttackedHookEvent, EventBus,
    ExitIngameEvent, ExplosionEvent, FinishOutfitEvent, FishingActionEvent, GroupManipEvent,
    HealthChangeEvent, HelpDownedEvent,
    InitializeCharacterEvent, InitializeSpectatorEvent, InitiateInviteEvent, InventoryManipEvent,
    InviteResponseEvent, KillEvent, KingdomActionEvent, KnockbackEvent, LandOnGroundEvent,
    MakeAdminEvent,
    MineBlockEvent, MountEvent, NpcInteractEvent, ParryHookEvent, PlaceBlockIntentEvent,
    PoiseChangeEvent, PossessEvent, ProcessTradeActionEvent, RegrowHeadEvent,
    RemoveLightEmitterEvent, RequestSiteInfoEvent,
    RespawnEvent, SetBattleModeEvent, SetCosmeticEvent, SetLanternEvent, SetPetStayEvent,
    ShockwaveEvent, ShootEvent,
    SoundEvent, StartInteractionEvent, StartTeleportingEvent, StorageRequestEvent,
    SurvivalRequestEvent, SmithingActionEvent,
    SummonBeamPillarsEvent, TamePetEvent,
    TeleportToEvent, TeleportToPositionEvent, ThrowEvent, ToggleSpriteLightEvent, TransformEvent,
    UpdateCharacterDataEvent, UpdateMapMarkerEvent,
};

#[cfg(feature = "plugins")]
pub use common::event::RequestPluginsEvent;

/// X-macro that provides list of server events to the macro this is called
/// with.
macro_rules! server_events {
    ($macro:ident) => {
        $macro! {
            ClientDisconnectEvent
            ClientDisconnectWithoutPersistenceEvent
            ChatEvent
            CommandEvent
            CastClassSkillEvent
            PickRaceEvent
            PickClassEvent
            UnlockClassSkillEvent
            AssignClassSkillEvent
            CreateSpecialEntityEvent
            CreateNpcEvent
            CreateKingdomUnitEvent
            CreateKingdomCaravanEvent
            CreateKingdomVillagerEvent
            CreateKingdomUnitSpawnEvent
            CreateKingdomWarHostEvent
            CreateNpcGroupEvent
            CreateShipEvent
            CreateItemDropEvent
            CreateObjectEvent
            ExplosionEvent
            BonkEvent
            HealthChangeEvent
            KillEvent
            HelpDownedEvent
            DownedEvent
            PoiseChangeEvent
            DeleteEvent
            DestroyEvent
            InventoryManipEvent
            GroupManipEvent
            RespawnEvent
            ShootEvent
            ThrowEvent
            ShockwaveEvent
            KnockbackEvent
            LandOnGroundEvent
            SetLanternEvent
            NpcInteractEvent
            DialogueEvent
            InviteResponseEvent
            InitiateInviteEvent
            ProcessTradeActionEvent
            MountEvent
            SetPetStayEvent
            PossessEvent
            InitializeCharacterEvent
            InitializeSpectatorEvent
            UpdateCharacterDataEvent
            ExitIngameEvent
            AuraEvent
            BuffEvent
            EnergyChangeEvent
            ComboChangeEvent
            ParryHookEvent
            RequestSiteInfoEvent
            MineBlockEvent
            PlaceBlockIntentEvent
            StorageRequestEvent
            SurvivalRequestEvent
            FishingActionEvent
            SmithingActionEvent
            CommRequestEvent
            TeleportToEvent
            SoundEvent
            CreateSpriteEvent
            TamePetEvent
            EntityAttackedHookEvent
            ChangeAbilityEvent
            UpdateMapMarkerEvent
            MakeAdminEvent
            DeleteCharacterEvent
            ChangeStanceEvent
            ChangeBodyEvent
            RemoveLightEmitterEvent
            TeleportToPositionEvent
            StartTeleportingEvent
            ToggleSpriteLightEvent
            TransformEvent
            StartInteractionEvent
            CreateAuraEntityEvent
            RegrowHeadEvent
            SetBattleModeEvent
            SummonBeamPillarsEvent
            ArcingEvent
            CreatePoolEvent
            KingdomActionEvent
            SetCosmeticEvent
            FinishOutfitEvent
        }

        #[cfg(feature = "plugins")]
        $macro! {
            RequestPluginsEvent
        }
    };
}

pub(crate) fn register_event_busses(ecs: &mut specs::World) {
    macro_rules! register_events {
        ($($event:ty)*) => {
            $(
                ecs.insert(EventBus::<$event>::default());
            )*
        };
    }
    server_events!(register_events);
}

/// Checks that every server event has been handled and that there aren't
/// duplicate handlers.
///
/// Also asserts that the event busses have all been registered.
///
/// Needs to be called on the first tick after all event handlers have run.
/// After the initial call this does nothing.
#[cfg(debug_assertions)]
pub(super) fn check_event_handlers(ecs: &mut specs::World) {
    struct CheckedEventHandlers;
    if ecs.get_mut::<CheckedEventHandlers>().is_some() {
        return;
    }
    ecs.insert(CheckedEventHandlers);

    fn not_consumed<T>() -> ! {
        panic!("Server event not consumed: {}", core::any::type_name::<T>());
    }
    fn multiple_handlers<T>() -> ! {
        panic!(
            "Server event has multiple handlers, only the first will receive events: {}",
            core::any::type_name::<T>()
        );
    }

    macro_rules! check_events {
        ($($event:ty)*) => {
            $(
                let recv_count = ecs.get_mut::<EventBus<$event>>().expect("event bus not registered").recv_count();
                match recv_count {
                    0 => not_consumed::<$event>(),
                    1 => {},
                    _ => multiple_handlers::<$event>(),
                }
            )*
        };
    }
    server_events!(check_events);
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::{
        comp,
        resources::GameMode,
        terrain::{MapSizeLg, TerrainChunk},
    };
    use common_state::State;
    use specs::{Builder, DispatcherBuilder, WorldExt};
    use std::sync::Arc;

    /// Builds the same server-side ECS world that a singleplayer world uses
    /// (`State::server`), registers every server event bus and runs the
    /// character-creation / cosmetic event systems that read the new buses.
    #[test]
    fn singleplayer_server_world_registers_event_busses_and_runs_cosmetic_systems() {
        let pools = State::pools(GameMode::Server);
        let mut state = State::server(
            pools,
            MapSizeLg::new(vek::Vec2 { x: 8, y: 8 }).unwrap(),
            Arc::new(TerrainChunk::water(0)),
            |_| {},
            #[cfg(feature = "plugins")]
            common_state::plugin::PluginMgr::default(),
        );
        // Server-only components that the real Server::new registers as well.
        state.ecs_mut().register::<crate::client::Client>();
        let registry = prometheus::Registry::new();
        state
            .ecs_mut()
            .insert(crate::metrics::ServerEventMetrics::new(&registry).unwrap());
        register_event_busses(state.ecs_mut());

        macro_rules! assert_bus {
            ($($event:ty)*) => {
                $(
                    assert!(
                        state.ecs_mut().get_mut::<EventBus<$event>>().is_some(),
                        "missing event bus {}",
                        std::any::type_name::<$event>()
                    );
                )*
            };
        }
        server_events!(assert_bus);

        // Character-creation component storages must all exist in the server world.
        let _ = state.ecs().read_storage::<comp::ClassPath>();
        let _ = state.ecs().read_storage::<comp::Race>();
        let _ = state.ecs().read_storage::<comp::Outfit>();
        let _ = state.ecs().read_storage::<comp::CharacterCreation>();
        let _ = state.ecs().read_storage::<comp::TechEra>();

        // Run only the cosmetic event systems (these read the two buses that
        // were missing and caused the "Authenticating..." crash).
        let mut builder = DispatcherBuilder::new();
        super::super::cosmetic::register_event_systems(&mut builder);
        let mut dispatcher = builder.build();

        let entity = state
            .ecs_mut()
            .create_entity()
            .with(comp::Outfit::default())
            .build();
        state
            .ecs_mut()
            .write_resource::<EventBus<FinishOutfitEvent>>()
            .emit_now(FinishOutfitEvent { entity });
        state
            .ecs_mut()
            .write_resource::<EventBus<SetCosmeticEvent>>()
            .emit_now(SetCosmeticEvent {
                entity,
                slot: 0,
                cosmetic_id: None,
            });
        dispatcher.dispatch(state.ecs());

        assert!(
            state
                .ecs()
                .read_storage::<comp::Outfit>()
                .get(entity)
                .unwrap()
                .prompted
        );
    }
}
