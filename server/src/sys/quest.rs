//! Periodically spawns quest givers near players and tracks Reach objectives.

use std::{collections::HashSet, sync::Arc};

use common::{
    bosses::{BOSSES, REALM_PORTALS},
    event::{CreateQuestGiverEvent, EventBus},
    quest::{HEARTHWAKE_REALM, QuestEvent, database},
    uid::Uid,
};
use common_ecs::{Job, Origin, Phase, System};
use specs::{Entities, Join, ReadExpect, ReadStorage, WriteExpect};
use vek::{Vec2, Vec3};

use crate::quest::QuestManager;

#[derive(Default)]
pub struct Sys;

#[cfg(feature = "worldgen")]
use world::layer::overworld_places::PlaceKind;

#[cfg(feature = "worldgen")]
fn kind_for(settlement: &str) -> Option<PlaceKind> {
    Some(match settlement {
        "village" | "start" => PlaceKind::Village,
        "town" => PlaceKind::Town,
        "city" => PlaceKind::City,
        "capital" => PlaceKind::Capital,
        "farmstead" => PlaceKind::Farmstead,
        "shrine" => PlaceKind::Shrine,
        "ruin_small" | "ruin" => PlaceKind::RuinSmall,
        "dungeon_entrance" | "dungeon" => PlaceKind::DungeonEntrance,
        "bandit_camp" => PlaceKind::BanditCamp,
        "bridge" => PlaceKind::Bridge,
        "dock" => PlaceKind::Dock,
        "watchtower" => PlaceKind::Watchtower,
        _ => return None,
    })
}

#[cfg(feature = "worldgen")]
fn resolve_xy(
    world: &world::World,
    index: &world::IndexOwned,
    settlement: &str,
    place_index: u32,
    offset: [i32; 2],
    anchor: &str,
) -> Option<Vec3<f32>> {
    if let Some(rest) = anchor.strip_prefix("boss:") {
        let boss = BOSSES.iter().find(|boss| boss.id == rest)?;
        let xy = Vec2::new(boss.arena_pos[0], boss.arena_pos[1])
            + Vec2::new(offset[0], offset[1]);
        return Some(world.find_accessible_pos(index.as_index_ref(), xy, true));
    }
    if let Some(rest) = anchor.strip_prefix("portal:") {
        let portal = REALM_PORTALS.iter().find(|portal| portal.id == rest)?;
        let xy = Vec2::new(portal.frame_pos[0], portal.frame_pos[1])
            + Vec2::new(offset[0], offset[1]);
        return Some(world.find_accessible_pos(index.as_index_ref(), xy, true));
    }
    if settlement == "hearthwake" || settlement == "hearthwake_camp" {
        let portal = REALM_PORTALS
            .iter()
            .find(|portal| portal.id == "ashen_gate")
            .or_else(|| REALM_PORTALS.first())?;
        let xy =
            Vec2::new(portal.target_pos[0], portal.target_pos[1]) + Vec2::new(offset[0], offset[1]);
        return Some(world.find_accessible_pos(index.as_index_ref(), xy, true));
    }
    let kind = kind_for(settlement)?;
    let place = world
        .overworld_places()
        .places_of(kind)
        .nth(place_index as usize)
        .or_else(|| world.overworld_places().places_of(kind).next())?;
    let xy = place.center + Vec2::new(offset[0], offset[1]);
    Some(world.find_accessible_pos(index.as_index_ref(), xy, true))
}

#[cfg(not(feature = "worldgen"))]
fn resolve_xy(
    _world: &world::World,
    _index: &world::IndexOwned,
    _settlement: &str,
    _place_index: u32,
    offset: [i32; 2],
    _anchor: &str,
) -> Option<Vec3<f32>> {
    Some(Vec3::new(offset[0] as f32, offset[1] as f32, 64.0))
}

const SPAWN_RADIUS: f32 = 256.0;

impl<'a> System<'a> for Sys {
    type SystemData = (
        WriteExpect<'a, QuestManager>,
        ReadExpect<'a, Arc<world::World>>,
        ReadExpect<'a, world::IndexOwned>,
        ReadExpect<'a, EventBus<CreateQuestGiverEvent>>,
        ReadStorage<'a, common::comp::Player>,
        ReadStorage<'a, common::comp::Pos>,
        ReadStorage<'a, Uid>,
        Entities<'a>,
    );

    const NAME: &'static str = "quest";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (mut quests, world, index, create_giver_events, players, positions, uids, entities): Self::SystemData,
    ) {
        let db = database();
        let player_positions: Vec<Vec3<f32>> = (&players, &positions)
            .join()
            .map(|(_, pos)| pos.0)
            .collect();
        if player_positions.is_empty() {
            return;
        }

        let live_uids: HashSet<Uid> = (&entities, &uids).join().map(|(_, uid)| *uid).collect();
        quests.retain_live_givers(&live_uids);
        let live_givers = quests.live_giver_ids();

        for giver in db.givers() {
            if live_givers.contains(&giver.id) {
                continue;
            }
            let Some(pos) = resolve_xy(
                &world,
                &index,
                &giver.settlement,
                giver.index,
                giver.offset,
                "",
            ) else {
                continue;
            };
            if giver.realm == HEARTHWAKE_REALM {
                let pos = resolve_xy(
                    &world,
                    &index,
                    "hearthwake",
                    0,
                    giver.offset,
                    "",
                )
                .unwrap_or(pos);
                if player_positions
                    .iter()
                    .any(|p| p.distance_squared(pos) <= SPAWN_RADIUS.powi(2))
                {
                    create_giver_events.emit_now(CreateQuestGiverEvent {
                        giver: giver.id.clone(),
                        pos,
                    });
                }
                continue;
            }
            if player_positions
                .iter()
                .any(|p| p.distance_squared(pos) <= SPAWN_RADIUS.powi(2))
            {
                create_giver_events.emit_now(CreateQuestGiverEvent {
                    giver: giver.id.clone(),
                    pos,
                });
            }
        }

        // Reach objectives for each online player.
        let player_entities: Vec<(common::uuid::Uuid, Vec3<f32>)> = (
            &players,
            &positions,
        )
            .join()
            .map(|(player, pos)| (player.uuid(), pos.0))
            .collect();
        for (uuid, pos) in player_entities {
            let Some(book) = quests.book(uuid).cloned() else {
                continue;
            };
            for (quest_id, active) in &book.active {
                let Some(quest) = db.quest(quest_id) else {
                    continue;
                };
                for (objective_index, objective) in quest.objectives.iter().enumerate() {
                    if active.progress.get(objective_index).copied().unwrap_or(0)
                        >= objective.count()
                    {
                        continue;
                    }
                    if let common::quest::ObjectiveDef::Reach { place } = objective
                        && let Some(def) = db.place(place)
                        && let Some(target) = resolve_xy(
                            &world,
                            &index,
                            &def.settlement,
                            def.index,
                            def.offset,
                            &def.anchor,
                        )
                        && pos.distance_squared(Vec3::new(target.x, target.y, pos.z))
                            <= (def.radius.max(8) as f32).powi(2)
                    {
                        quests.record_event(
                            uuid,
                            &QuestEvent::Reach {
                                place: place.clone(),
                            },
                        );
                    }
                }
            }
        }
    }
}
