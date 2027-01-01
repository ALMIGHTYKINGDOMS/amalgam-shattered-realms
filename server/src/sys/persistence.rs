use crate::{persistence::character_updater, sys::SysScheduler};
#[cfg(feature = "persistent_world")]
use crate::terrain_persistence::TerrainPersistence;
use common::{
    comp::{
        ActiveAbilities, Alignment, Body, CharacterCreation, ClassPath, Inventory, MapMarker,
        Outfit, Presence, PresenceKind, Race, SkillSet, Stats, TechEra, Waypoint,
        pet::{Pet, is_tameable},
    },
    uid::Uid,
};
use common_ecs::{Job, Origin, Phase, System};
#[cfg(feature = "persistent_world")]
use specs::ReadExpect;
use specs::{Join, LendJoin, ReadStorage, Write, WriteExpect};
use tracing::error;

#[derive(Default)]
pub struct Sys;

#[cfg(feature = "persistent_world")]
type TerrainPersistenceData<'a> = ReadExpect<'a, TerrainPersistence>;
#[cfg(not(feature = "persistent_world"))]
type TerrainPersistenceData<'a> = ();

impl<'a> System<'a> for Sys {
    type SystemData = (
        ReadStorage<'a, Alignment>,
        ReadStorage<'a, Body>,
        ReadStorage<'a, Presence>,
        ReadStorage<'a, SkillSet>,
        ReadStorage<'a, Inventory>,
        ReadStorage<'a, Uid>,
        ReadStorage<'a, Waypoint>,
        ReadStorage<'a, MapMarker>,
        ReadStorage<'a, Pet>,
        ReadStorage<'a, Stats>,
        ReadStorage<'a, ActiveAbilities>,
        ReadStorage<'a, ClassPath>,
        ReadStorage<'a, Race>,
        ReadStorage<'a, Outfit>,
        ReadStorage<'a, TechEra>,
        ReadStorage<'a, CharacterCreation>,
        TerrainPersistenceData<'a>,
        WriteExpect<'a, character_updater::CharacterUpdater>,
        Write<'a, SysScheduler<Self>>,
    );

    const NAME: &'static str = "persistence";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (
            alignments,
            bodies,
            presences,
            player_skill_set,
            player_inventories,
            uids,
            player_waypoints,
            map_markers,
            pets,
            stats,
            active_abilities,
            class_paths,
            races,
            outfits,
            tech_eras,
            creations,
            _terrain_persistence,
            mut updater,
            mut scheduler,
        ): Self::SystemData,
    ) {
        if scheduler.should_run() {
            updater.batch_update(
                (
                    &presences,
                    &player_skill_set,
                    &player_inventories,
                    &uids,
                    player_waypoints.maybe(),
                    &active_abilities,
                    map_markers.maybe(),
                    &class_paths,
                    &races,
                    &outfits,
                    &tech_eras,
                    &creations,
                )
                    .join()
                    .filter_map(
                        |(
                            presence,
                            skill_set,
                            inventory,
                            player_uid,
                            waypoint,
                            active_abilities,
                            map_marker,
                            class_path,
                            race,
                            outfit,
                            tech_era,
                            creation,
                        )| match presence.kind {
                            PresenceKind::LoadingCharacter(_char_id) => {
                                error!(
                                    "Unexpected state when persisting characters! Some of the \
                                     components required above should only be present after a \
                                     character is loaded!"
                                );
                                None
                            },
                            PresenceKind::Character(id) => {
                                #[cfg(feature = "persistent_world")]
                                let (world_id, edit_cursor) = (
                                    _terrain_persistence.world_id(),
                                    _terrain_persistence.latest_sequence(),
                                );
                                #[cfg(not(feature = "persistent_world"))]
                                let (world_id, edit_cursor) =
                                    (common::uuid::Uuid::nil(), 0);

                                let pets = (&alignments, &bodies, &stats, &pets)
                                    .join()
                                    .filter_map(|(alignment, body, stats, pet)| match alignment {
                                        // Don't try to persist non-tameable pets (likely spawned
                                        // using /spawn) since there isn't any code to handle
                                        // persisting them
                                        Alignment::Owned(pet_owner)
                                            if pet_owner == player_uid && is_tameable(body) =>
                                        {
                                            Some(((*pet).clone(), *body, stats.clone()))
                                        },
                                        _ => None,
                                    })
                                    .collect();

                                Some((
                                    id,
                                    skill_set.clone(),
                                    inventory.clone(),
                                    pets,
                                    waypoint.cloned(),
                                    active_abilities.clone(),
                                    map_marker.cloned(),
                                    class_path.clone(),
                                    race.clone(),
                                    outfit.clone(),
                                    tech_era.clone(),
                                    creation.clone(),
                                    world_id,
                                    edit_cursor,
                                ))
                            },
                            PresenceKind::Spectator | PresenceKind::Possessor => None,
                        },
                    ),
            );
        }
    }
}
