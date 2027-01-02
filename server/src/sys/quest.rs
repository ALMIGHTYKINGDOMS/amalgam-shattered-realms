//! Overworld story server system.
//!
//! - spawns the data-defined town givers and every chapter boss,
//! - accepts available quests when the player walks up to a giver,
//! - checks every real step kind (talk, fetch, kill, reach, build, deliver,
//!   wield kill),
//! - grants coins, items and XP, sends a clear chat line on every change and
//!   announces level ups,
//! - resets a boss after its own reset timer when it is killed,
//! - resets the three daily quests on each new in-game day,
//! - syncs a compact quest log to the client for the journal, map and compass.

use common::{
    assets::{AssetExt, Ron},
    comp::{
        self, Alignment, ChatType, Content, Inventory, OverworldQuestLog, Player, Pos, SkillSet,
        inventory::item::{AbilityMap, MaterialStatManifest},
        skillset::SkillGroupKind,
    },
    event::{CreateNpcEvent, EventBus},
    generation::{EntityConfig, EntityInfo},
    quests::{
        self, OverworldStory, QuestListEntry, QuestPlayerState, QuestView, StepAction,
        StepObservation, chapter_progress_list, count_items, kill_matches, place_position,
        step_is_complete, wield_kill_matches,
    },
    resources::TimeOfDay,
    terrain::TerrainChunkSize,
    vol::RectVolSize,
};
use common_ecs::{Job, Origin, Phase, System};
use common_net::msg::ServerGeneral;
use rand::RngExt;
use specs::{
    Entities, Join, Read, ReadExpect, ReadStorage, SystemData, WriteExpect, WriteStorage, shred,
};
use std::{
    collections::HashMap,
    sync::Arc,
    time::Instant,
};
use vek::{Vec2, Vec3};
use world::{IndexOwned, World};

use crate::{
    SpawnPoint,
    client::Client,
    quest::QuestRuntime,
    sys::terrain::SpawnEntityData,
};

const TALK_RANGE: f32 = 5.0;
/// One in-game day in game-time seconds (matches the rest of the server).
const DAY_SECONDS: f64 = 86_400.0;

#[derive(SystemData)]
pub struct QuestData<'a> {
    entities: Entities<'a>,
    spawn_point: ReadExpect<'a, SpawnPoint>,
    ability_map: ReadExpect<'a, AbilityMap>,
    msm: ReadExpect<'a, MaterialStatManifest>,
    time_of_day: ReadExpect<'a, TimeOfDay>,
    players: ReadStorage<'a, Player>,
    positions: ReadStorage<'a, Pos>,
    alignments: ReadStorage<'a, Alignment>,
    clients: ReadStorage<'a, Client>,
    inventories: WriteStorage<'a, Inventory>,
    skill_sets: WriteStorage<'a, SkillSet>,
    quest_logs: WriteStorage<'a, OverworldQuestLog>,
    runtime: WriteExpect<'a, QuestRuntime>,
    create_npc_bus: Read<'a, EventBus<CreateNpcEvent>>,
    #[cfg(feature = "worldgen")]
    world: ReadExpect<'a, Arc<World>>,
    #[cfg(feature = "worldgen")]
    index: ReadExpect<'a, IndexOwned>,
}

#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = QuestData<'a>;

    const NAME: &'static str = "overworld_story";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(_job: &mut Job<Self>, mut data: Self::SystemData) {
        let spawn_pos = data.spawn_point.0;
        let mut rng = rand::rng();

        // Resolve the real world places once: town givers near spawn and one
        // real overworld dungeon site for each chapter boss place.
        if !data.runtime.world_ready {
            let giver_points = data
                .runtime
                .story
                .givers
                .iter()
                .map(|giver| {
                    (
                        giver.id.clone(),
                        spawn_pos + Vec3::new(giver.offset[0], giver.offset[1], 0.0),
                    )
                })
                .collect::<HashMap<_, _>>();
            let bosses = data.runtime.story.bosses.clone();
            let place_points = bosses
                .iter()
                .map(|boss| {
                    let place = resolve_boss_place(
                        spawn_pos,
                        boss.site_rank,
                        #[cfg(feature = "worldgen")]
                        &data.world,
                        #[cfg(feature = "worldgen")]
                        &data.index,
                    );
                    (boss.place.clone(), place)
                })
                .collect::<HashMap<_, _>>();
            data.runtime.mark_world_ready(giver_points, place_points);
        }

        // Spawn the real town givers once.
        if !data.runtime.givers_spawned() {
            let givers = data.runtime.story.givers.clone();
            for giver in &givers {
                if let Some(pos) = data.runtime.giver_points.get(&giver.id).copied() {
                    spawn_npc(
                        &data.create_npc_bus,
                        &mut rng,
                        &giver.entity_config,
                        pos,
                        &giver.name,
                    );
                }
            }
            data.runtime.mark_givers_spawned();
        }

        // Spawn every chapter boss at its own place, and again after its own
        // reset timer runs out.
        let boss_count = data.runtime.story.bosses.len().min(data.runtime.bosses.len());
        for index in 0..boss_count {
            if data.runtime.boss_can_spawn(index) {
                let boss = data.runtime.story.bosses[index].clone();
                if let Some(pos) = data.runtime.place_points.get(&boss.place).copied() {
                    spawn_npc(
                        &data.create_npc_bus,
                        &mut rng,
                        &boss.entity_config,
                        pos,
                        &boss.name,
                    );
                    data.runtime.mark_boss_spawned(index);
                }
            }
        }

        // Take event hook records for this tick and start boss reset timers.
        let kills = std::mem::take(&mut data.runtime.kills);
        let builds = std::mem::take(&mut data.runtime.builds);
        for kill in &kills {
            if let Some(boss_id) = &kill.boss_id {
                data.runtime.reset_boss_timer(boss_id);
            }
        }

        let story = data.runtime.story.clone();
        let giver_points = data.runtime.giver_points.clone();
        let place_points = data.runtime.place_points.clone();
        let now_ms = QuestRuntime::now_ms();
        let day = (data.time_of_day.0 / DAY_SECONDS).floor().max(0.0) as u64;

        // Hostile positions for the "kill wild" journal marker.
        let hostiles = (&data.positions, &data.alignments)
            .join()
            .filter(|(_, alignment)| matches!(alignment, Alignment::Wild | Alignment::Enemy))
            .map(|(pos, _)| pos.0)
            .collect::<Vec<_>>();

        for (entity, player, pos) in (&data.entities, &data.players, &data.positions).join() {
            let Some(mut inventory) = data.inventories.get_mut(entity) else {
                continue;
            };
            let key = player.uuid().to_string();
            let mut changed = false;
            let mut chats: Vec<String> = Vec::new();
            let player_kills = kills
                .iter()
                .filter(|kill| kill.player == key)
                .collect::<Vec<_>>();
            let player_builds = builds
                .iter()
                .filter(|build| build.player == key)
                .collect::<Vec<_>>();

            let mut state = data
                .runtime
                .save
                .players
                .get(&key)
                .cloned()
                .unwrap_or_default();

            // New in-game day: daily quests reset and today's set is named.
            if state.begin_day(&story, day) {
                changed = true;
                let names = story
                    .daily_set(day)
                    .iter()
                    .map(|quest| quest.name.clone())
                    .collect::<Vec<_>>()
                    .join(", ");
                chats.push(format!(
                    "A new day begins (day {day}). Daily quests reset: {names}."
                ));
            }

            // Check the current step of every active quest.
            for quest in &story.quests {
                if quest.outline {
                    continue;
                }
                let Some(active) = state.active.get(&quest.id).cloned() else {
                    continue;
                };
                let Some(step) = quest.step(active.step) else {
                    continue;
                };
                let near_giver = |giver: &str| {
                    giver_points
                        .get(giver)
                        .is_some_and(|giver_pos| pos.0.distance(*giver_pos) <= TALK_RANGE)
                };
                let boss_pos = |target: &str| {
                    story
                        .bosses
                        .iter()
                        .find(|boss| {
                            target == "boss"
                                || target.eq_ignore_ascii_case(&boss.id)
                                || target.eq_ignore_ascii_case(&boss.name)
                        })
                        .and_then(|boss| place_points.get(&boss.place).copied())
                };
                let kill_counts = |target: &str| {
                    player_kills
                        .iter()
                        .filter(|kill| {
                            kill_matches(
                                target,
                                &kill.victim,
                                kill.wild_or_enemy,
                                kill.boss_id.is_some(),
                            ) || kill
                                .boss_id
                                .as_deref()
                                .is_some_and(|id| target.eq_ignore_ascii_case(id))
                        })
                        .count() as u32
                };
                let mut progress = active.progress;
                let complete;
                let mut consume_delivery: Option<(String, u32)> = None;
                match &step.action {
                    StepAction::Talk { giver } => {
                        complete = step_is_complete(
                            step,
                            &StepObservation {
                                near_giver: near_giver(giver).then(|| giver.clone()),
                                ..Default::default()
                            },
                        );
                    },
                    StepAction::Fetch { item, count } => {
                        complete = step_is_complete(
                            step,
                            &StepObservation {
                                item_count: count_items(&inventory, item),
                                ..Default::default()
                            },
                        );
                        progress = count_items(&inventory, item).min(*count);
                    },
                    StepAction::Deliver { giver, item, count } => {
                        complete = step_is_complete(
                            step,
                            &StepObservation {
                                near_giver: near_giver(giver).then(|| giver.clone()),
                                item_count: count_items(&inventory, item),
                                ..Default::default()
                            },
                        );
                        progress = count_items(&inventory, item).min(*count);
                        if complete {
                            consume_delivery = Some((item.clone(), *count));
                        }
                    },
                    StepAction::Kill { target, count } => {
                        let add = kill_counts(target);
                        progress = (active.progress + add).min(*count);
                        complete = step_is_complete(
                            step,
                            &StepObservation {
                                progress,
                                ..Default::default()
                            },
                        );
                    },
                    StepAction::WieldKill { weapon, target, count } => {
                        let add = player_kills
                            .iter()
                            .filter(|kill| {
                                wield_kill_matches(
                                    weapon,
                                    kill.weapon.as_deref(),
                                    target,
                                    &kill.victim,
                                    kill.wild_or_enemy,
                                    kill.boss_id.is_some(),
                                ) || (boss_pos(target).is_some()
                                    && kill_matches(
                                        target,
                                        &kill.victim,
                                        kill.wild_or_enemy,
                                        kill.boss_id.is_some(),
                                    )
                                    && quests::weapon_matches(weapon, kill.weapon.as_deref()))
                            })
                            .count() as u32;
                        progress = (active.progress + add).min(*count);
                        complete = step_is_complete(
                            step,
                            &StepObservation {
                                progress,
                                ..Default::default()
                            },
                        );
                    },
                    StepAction::Reach { place, radius } => {
                        complete = place_position(place, spawn_pos, &place_points)
                            .is_some_and(|target| pos.0.distance(target) <= *radius);
                    },
                    StepAction::Build { place, radius, count } => {
                        let add = player_builds
                            .iter()
                            .filter(|build| {
                                place_position(place, spawn_pos, &place_points)
                                    .is_some_and(|target| build.pos.distance(target) <= *radius)
                            })
                            .count() as u32;
                        progress = (active.progress + add).min(*count);
                        complete = step_is_complete(
                            step,
                            &StepObservation {
                                progress,
                                ..Default::default()
                            },
                        );
                    },
                }
                if !complete {
                    if let Some(active_mut) = state.active.get_mut(&quest.id)
                        && active_mut.progress != progress
                    {
                        active_mut.progress = progress;
                        changed = true;
                    }
                    continue;
                }

                if quest.is_final_step(active.step) {
                    // Give the reward before changing the quest, so a full
                    // inventory does not lose the reward or the delivery item.
                    let old_level = state.level(&story);
                    match quests::grant_rewards(
                        &mut inventory,
                        &quest.rewards,
                        &data.ability_map,
                        &data.msm,
                    ) {
                        Ok(summary) => {
                            if let Some((item, count)) = &consume_delivery {
                                let _ = quests::consume_items(
                                    &mut inventory,
                                    item,
                                    *count,
                                    &data.ability_map,
                                    &data.msm,
                                );
                            }
                            if quest.rewards.xp > 0
                                && let Some(mut skill_set) = data.skill_sets.get_mut(entity)
                            {
                                skill_set.add_experience(
                                    SkillGroupKind::General,
                                    quest.rewards.xp,
                                );
                            }
                            state.finish(&story, &quest.id, now_ms);
                            chats.push(format!(
                                "Quest finished: {}. Reward: {}.",
                                quest.name,
                                summary.line()
                            ));
                            let new_level = state.level(&story);
                            if new_level > old_level {
                                chats.push(format!(
                                    "Level up! You are now level {new_level}."
                                ));
                            }
                            changed = true;
                        },
                        Err(error) => {
                            if let Some(active_mut) = state.active.get_mut(&quest.id) {
                                active_mut.progress = progress;
                            }
                            chats.push(format!(
                                "Could not give reward for {}: {}",
                                quest.name, error
                            ));
                            changed = true;
                        },
                    }
                } else {
                    if let Some((item, count)) = &consume_delivery {
                        let _ = quests::consume_items(
                            &mut inventory,
                            item,
                            *count,
                            &data.ability_map,
                            &data.msm,
                        );
                    }
                    let next_step = active.step + 1;
                    if let Some(active_mut) = state.active.get_mut(&quest.id) {
                        active_mut.step = next_step;
                        active_mut.progress = 0;
                    }
                    let next_text = quest.step_text(next_step).unwrap_or("Turn in the quest.");
                    chats.push(format!(
                        "Quest advanced: {}. Next: {}",
                        quest.name, next_text
                    ));
                    changed = true;
                }
            }

            // Accept any available quest whose real giver the player is near.
            let available = state.available_quests(&story, now_ms);
            for quest in available {
                let near = giver_points
                    .get(&quest.giver)
                    .is_some_and(|giver_pos| pos.0.distance(*giver_pos) <= TALK_RANGE);
                if !near {
                    continue;
                }
                let first_step = quest.step_text(0).unwrap_or("Start the quest.");
                if let Some(accepted) = state.accept(&story, &quest.id, now_ms) {
                    chats.push(format!(
                        "Quest accepted: {}. {} Next: {}",
                        accepted.name, accepted.summary, first_step
                    ));
                    changed = true;
                }
            }

            // Always keep a useful tracked quest when one is active.
            let tracked_valid = state
                .tracked
                .as_deref()
                .is_some_and(|id| state.active.contains_key(id));
            if !tracked_valid {
                let next = story
                    .quests
                    .iter()
                    .find(|quest| state.active.contains_key(&quest.id))
                    .map(|quest| quest.id.clone());
                if state.tracked != next {
                    state.tracked = next;
                    changed = true;
                }
            }

            if changed {
                data.runtime.save.players.insert(key, state.clone());
            }
            data.runtime.dirty |= changed;

            // Build the client view: journal, map marker and HUD tracker.
            let log = build_log(
                &story,
                &state,
                &inventory,
                &giver_points,
                &place_points,
                spawn_pos,
                pos.0,
                &hostiles,
            );
            if data.quest_logs.get(entity) != Some(&log) {
                let _ = data.quest_logs.insert(entity, log);
            }

            if let Some(client) = data.clients.get(entity) {
                for line in chats {
                    let _ = client.send_fallible(ServerGeneral::server_msg(
                        ChatType::CommandInfo,
                        Content::Plain(line),
                    ));
                }
            }
        }

        data.runtime.save_if_dirty();
    }
}

#[allow(clippy::too_many_arguments)]
fn build_log(
    story: &OverworldStory,
    state: &QuestPlayerState,
    inventory: &Inventory,
    giver_points: &HashMap<String, Vec3<f32>>,
    place_points: &HashMap<String, Vec3<f32>>,
    spawn_pos: Vec3<f32>,
    player_pos: Vec3<f32>,
    hostiles: &[Vec3<f32>],
) -> OverworldQuestLog {
    let level = state.level(story);
    let mut log = OverworldQuestLog {
        tracked: state.tracked.clone(),
        level,
        xp: state.xp,
        next_level_xp: story.next_level_xp(level),
        daily_day: state.daily_day,
        chapters: chapter_progress_list(story, state),
        ..Default::default()
    };
    for quest in &story.quests {
        if let Some(active) = state.active.get(&quest.id) {
            if !quest.show.journal && !quest.show.map_marker && !quest.show.hud_tracker {
                continue;
            }
            let Some(step) = quest.step(active.step) else {
                continue;
            };
            let boss_target = |target: &str| {
                story
                    .bosses
                    .iter()
                    .find(|boss| {
                        target == "boss"
                            || target.eq_ignore_ascii_case(&boss.id)
                            || target.eq_ignore_ascii_case(&boss.name)
                    })
                    .and_then(|boss| place_points.get(&boss.place).copied())
            };
            let nearest_hostile = || {
                hostiles
                    .iter()
                    .min_by(|a, b| {
                        a.distance_squared(player_pos)
                            .total_cmp(&b.distance_squared(player_pos))
                    })
                    .copied()
                    .or(Some(spawn_pos))
            };
            let (progress, count, target_pos) = match &step.action {
                StepAction::Talk { giver } => (0, 1, giver_points.get(giver).copied()),
                StepAction::Fetch { item, count } => (
                    count_items(inventory, item).min(*count),
                    *count,
                    giver_points.get(&quest.giver).copied(),
                ),
                StepAction::Deliver { giver, item, count } => (
                    count_items(inventory, item).min(*count),
                    *count,
                    giver_points.get(giver).copied(),
                ),
                StepAction::Kill { target, count } => {
                    let target_pos = boss_target(target).or_else(nearest_hostile);
                    (active.progress.min(*count), *count, target_pos)
                },
                StepAction::WieldKill { target, count, .. } => {
                    let target_pos = boss_target(target).or_else(nearest_hostile);
                    (active.progress.min(*count), *count, target_pos)
                },
                StepAction::Reach { place, .. } => {
                    (0, 1, place_position(place, spawn_pos, place_points))
                },
                StepAction::Build { place, count, .. } => (
                    active.progress.min(*count),
                    *count,
                    place_position(place, spawn_pos, place_points),
                ),
            };
            log.active.push(QuestView {
                id: quest.id.clone(),
                name: quest.name.clone(),
                summary: quest.summary.clone(),
                chapter: quest.chapter,
                chapter_name: if quest.daily {
                    "Daily quest".to_owned()
                } else {
                    story.chapter_name(quest.chapter)
                },
                giver_name: story.giver_name(&quest.giver),
                step_text: step.text.clone(),
                progress,
                count,
                target_pos: target_pos.map(|p| [p.x, p.y, p.z]),
                journal: quest.show.journal,
                hud_tracker: quest.show.hud_tracker,
                map_marker: quest.show.map_marker,
                repeatable: quest.repeatable,
                daily: quest.daily,
                level_req: quest.level_req,
            });
        }
    }
    for quest in &story.quests {
        if state.completed.contains_key(&quest.id) && (quest.show.journal || !quest.outline) {
            log.completed.push(QuestListEntry {
                id: quest.id.clone(),
                name: quest.name.clone(),
                chapter: quest.chapter,
                chapter_name: story.chapter_name(quest.chapter),
            });
        }
        if state.failed.contains(&quest.id) {
            log.failed.push(QuestListEntry {
                id: quest.id.clone(),
                name: quest.name.clone(),
                chapter: quest.chapter,
                chapter_name: story.chapter_name(quest.chapter),
            });
        }
    }
    log
}

/// Resolve one boss place to a real overworld dungeon site: the `site_rank`th
/// nearest dungeon site to the first town (1 = nearest). Falls back to a point
/// away from town when the world has no dungeon sites.
fn resolve_boss_place(
    spawn_pos: Vec3<f32>,
    site_rank: usize,
    #[cfg(feature = "worldgen")] world: &Arc<World>,
    #[cfg(feature = "worldgen")] index: &IndexOwned,
) -> Vec3<f32> {
    #[cfg(feature = "worldgen")]
    {
        let spawn_chunk = Vec2::from(spawn_pos.xy()).map2(
            TerrainChunkSize::RECT_SIZE,
            |e: f32, size: u32| (e as u32).div_euclid(size) as i32,
        );
        let mut sites = world
            .civs()
            .sites()
            .filter(|site| site.is_dungeon())
            .collect::<Vec<_>>();
        sites.sort_by_key(|site| site.center.distance_squared(spawn_chunk));
        if let Some(site) = sites
            .get(site_rank.saturating_sub(1))
            .or_else(|| sites.last())
        {
            return world.find_accessible_pos(
                index.as_index_ref(),
                TerrainChunkSize::center_wpos(site.center),
                false,
            );
        }
    }
    spawn_pos + Vec3::new(140.0 * site_rank.max(1) as f32, 140.0 * site_rank.max(1) as f32, 0.0)
}

fn spawn_npc(
    bus: &EventBus<CreateNpcEvent>,
    rng: &mut impl RngExt,
    config_path: &str,
    pos: Vec3<f32>,
    name: &str,
) {
    let Ok(asset) = Ron::<EntityConfig>::load(config_path) else {
        return;
    };
    let config = asset.read().clone().into_inner();
    let mut entity_info =
        EntityInfo::at(pos).with_entity_config(config, Some(config_path), rng, None);
    entity_info.name = Some(Content::Plain(name.to_string()));
    if let SpawnEntityData::Npc(data) = SpawnEntityData::from_entity_info(entity_info) {
        let (npc, pos) = data.to_npc_builder();
        let mut emitter = bus.emitter();
        emitter.emit(CreateNpcEvent {
            pos,
            ori: comp::Ori::default(),
            npc,
        });
    }
}
