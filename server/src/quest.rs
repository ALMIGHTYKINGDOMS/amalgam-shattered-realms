//! Server-side state and commands for the data-driven overworld story.
//!
//! Quest definitions come from `common::quests` (loaded from
//! `assets/common/quests/overworld.ron`). This module keeps per-player
//! progress, records kills/builds from event hooks, tracks one timer per
//! chapter boss and handles `/story`.

use common::{
    comp::{ChatType, Content, Player},
    quests::{self, OverworldStory, QuestPlayerState, QuestSave},
};
use common_net::msg::ServerGeneral;
use specs::WorldExt;
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tracing::warn;
use vek::Vec3;

use crate::Server;

#[derive(Clone, Debug)]
pub struct KillRecord {
    pub player: String,
    pub victim: String,
    pub wild_or_enemy: bool,
    /// Boss id when the victim is one of the story bosses.
    pub boss_id: Option<String>,
    /// Active mainhand item id of the attacker at the killing blow.
    pub weapon: Option<String>,
}

#[derive(Clone, Debug)]
pub struct BuildRecord {
    pub player: String,
    pub pos: Vec3<f32>,
}

/// Spawn and reset state of one chapter boss.
#[derive(Clone, Debug)]
pub struct BossState {
    pub id: String,
    pub spawned: bool,
    pub dead_until: Option<Instant>,
}

pub struct QuestRuntime {
    pub story: OverworldStory,
    pub save: QuestSave,
    pub path: PathBuf,
    pub dirty: bool,
    pub world_ready: bool,
    givers_spawned: bool,
    pub giver_points: HashMap<String, Vec3<f32>>,
    /// Real world position for every boss place id.
    pub place_points: HashMap<String, Vec3<f32>>,
    /// One timer per boss, in story order.
    pub bosses: Vec<BossState>,
    pub kills: Vec<KillRecord>,
    pub builds: Vec<BuildRecord>,
}

impl QuestRuntime {
    pub fn new(data_dir: &Path) -> Self {
        let path = data_dir.join("overworld_quests.json");
        let save = fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let story = quests::load_story();
        let bosses = story
            .bosses
            .iter()
            .map(|boss| BossState {
                id: boss.id.clone(),
                spawned: false,
                dead_until: None,
            })
            .collect();
        Self {
            story,
            save,
            path,
            dirty: false,
            world_ready: false,
            givers_spawned: false,
            giver_points: HashMap::new(),
            place_points: HashMap::new(),
            bosses,
            kills: Vec::new(),
            builds: Vec::new(),
        }
    }

    pub fn now_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis() as u64)
            .unwrap_or(0)
    }

    /// Boss id whose data name matches `name`, if any.
    pub fn boss_id_for_name(&self, name: &str) -> Option<String> {
        let name = name.trim();
        self.story
            .bosses
            .iter()
            .find(|boss| boss.name.eq_ignore_ascii_case(name))
            .map(|boss| boss.id.clone())
    }

    pub fn record_kill(
        &mut self,
        player_uuid: common::uuid::Uuid,
        victim: String,
        wild_or_enemy: bool,
        boss_id: Option<String>,
        weapon: Option<String>,
    ) {
        self.kills.push(KillRecord {
            player: player_uuid.to_string(),
            victim,
            wild_or_enemy,
            boss_id,
            weapon,
        });
    }

    pub fn record_build(&mut self, player_uuid: common::uuid::Uuid, pos: Vec3<f32>) {
        self.builds.push(BuildRecord {
            player: player_uuid.to_string(),
            pos,
        });
    }

    pub fn save_if_dirty(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        match serde_json::to_string_pretty(&self.save) {
            Ok(text) => {
                if let Some(parent) = self.path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                if let Err(error) = fs::write(&self.path, text) {
                    warn!(?error, path = ?self.path, "Could not save overworld quest state");
                }
            },
            Err(error) => warn!(?error, "Could not encode overworld quest state"),
        }
    }

    pub fn givers_spawned(&self) -> bool { self.givers_spawned }

    pub fn mark_world_ready(
        &mut self,
        giver_points: HashMap<String, Vec3<f32>>,
        place_points: HashMap<String, Vec3<f32>>,
    ) {
        self.giver_points = giver_points;
        self.place_points = place_points;
        self.world_ready = true;
    }

    pub fn mark_givers_spawned(&mut self) { self.givers_spawned = true; }

    /// True when this boss can spawn now (never spawned or reset timer done).
    pub fn boss_can_spawn(&self, index: usize) -> bool {
        self.bosses.get(index).is_some_and(|boss| {
            !boss.spawned
                && boss
                    .dead_until
                    .is_none_or(|dead_until| Instant::now() >= dead_until)
        })
    }

    pub fn mark_boss_spawned(&mut self, index: usize) {
        if let Some(boss) = self.bosses.get_mut(index) {
            boss.spawned = true;
            boss.dead_until = None;
        }
    }

    /// Start this boss's own reset timer after it dies.
    pub fn reset_boss_timer(&mut self, boss_id: &str) {
        let reset_secs = self
            .story
            .bosses
            .iter()
            .find(|boss| boss.id == boss_id)
            .map(|boss| boss.reset_secs);
        let Some(reset_secs) = reset_secs else {
            return;
        };
        if let Some(boss) = self.bosses.iter_mut().find(|boss| boss.id == boss_id) {
            boss.spawned = false;
            boss.dead_until = Some(Instant::now() + Duration::from_secs(reset_secs));
        }
    }

    /// Player level from saved quest XP.
    pub fn level_of(&self, key: &str) -> u32 {
        self.save
            .players
            .get(key)
            .map(|state| state.level(&self.story))
            .unwrap_or(1)
    }
}

fn controller_usage() -> Content {
    Content::Plain("Usage: /story <status|track <quest_id>|abandon <quest_id>>".to_string())
}

pub fn handle_story_command(
    server: &mut Server,
    client: specs::Entity,
    target: specs::Entity,
    args: Vec<String>,
    _action: &common::cmd::ServerChatCommand,
) -> Result<(), Content> {
    let uuid = {
        let ecs = server.state.ecs();
        ecs.read_storage::<Player>()
            .get(target)
            .map(Player::uuid)
    };
    let Some(uuid) = uuid else {
        return Err(Content::Plain(
            "Only players can use the overworld story.".to_string(),
        ));
    };
    let key = uuid.to_string();
    let action = args
        .first()
        .map(|arg| arg.to_ascii_lowercase())
        .unwrap_or_else(|| "status".to_string());
    let quest_id = args.get(1).cloned();

    let reply = {
        let ecs = server.state.ecs_mut();
        let mut runtime = ecs.write_resource::<QuestRuntime>();
        match action.as_str() {
            "status" => {
                let state = runtime
                    .save
                    .players
                    .get(&key)
                    .cloned()
                    .unwrap_or_default();
                let level = state.level(&runtime.story);
                let next = runtime
                    .story
                    .next_level_xp(level)
                    .map(|xp| format!(" / {xp}"))
                    .unwrap_or_default();
                let daily = runtime
                    .story
                    .daily_set(state.daily_day)
                    .iter()
                    .map(|quest| quest.name.clone())
                    .collect::<Vec<_>>()
                    .join(", ");
                let mut lines = vec![format!(
                    "Overworld story: level {level} (XP {}{next}).",
                    state.xp
                )];
                lines.push(format!("Daily quests (day {}): {daily}.", state.daily_day));
                if state.active.is_empty() {
                    lines.push(
                        "No active quests. Walk near a town giver to accept the next one."
                            .to_string(),
                    );
                }
                for quest in &runtime.story.quests {
                    if let Some(active) = state.active.get(&quest.id) {
                        let step = quest
                            .step_text(active.step)
                            .unwrap_or("Turn in the quest.");
                        let tracked = if state.tracked.as_deref() == Some(quest.id.as_str()) {
                            " [tracked]"
                        } else {
                            ""
                        };
                        lines.push(format!(
                            "- {} ({}): {}{}",
                            quest.name,
                            runtime.story.chapter_name(quest.chapter),
                            step,
                            tracked
                        ));
                    }
                }
                lines.push(format!(
                    "Done: {}. Failed: {}.",
                    state.completed.len(),
                    state.failed.len()
                ));
                lines.join("\n")
            },
            "track" => {
                let Some(id) = quest_id else {
                    return Err(controller_usage());
                };
                let Some(quest) = runtime.story.quest(&id) else {
                    return Err(Content::Plain(format!("Unknown quest id '{id}'.")));
                };
                let name = quest.name.clone();
                let QuestRuntime { story, save, dirty, .. } = &mut *runtime;
                let state = save.players.entry(key.clone()).or_default();
                if state.set_tracked(story, Some(&id)) {
                    *dirty = true;
                    runtime.save_if_dirty();
                    format!("Tracking quest: {name}.")
                } else {
                    return Err(Content::Plain(format!(
                        "Quest '{name}' is not active. Accept it near its giver first."
                    )));
                }
            },
            "abandon" => {
                let Some(id) = quest_id else {
                    return Err(controller_usage());
                };
                let Some(quest) = runtime.story.quest(&id) else {
                    return Err(Content::Plain(format!("Unknown quest id '{id}'.")));
                };
                let name = quest.name.clone();
                let state = runtime.save.players.entry(key.clone()).or_default();
                if state.fail(&id) {
                    runtime.dirty = true;
                    runtime.save_if_dirty();
                    format!("Quest failed: {name}.")
                } else {
                    return Err(Content::Plain(format!(
                        "Quest '{name}' is not active."
                    )));
                }
            },
            _ => return Err(controller_usage()),
        }
    };

    server.notify_client(
        client,
        ServerGeneral::server_msg(ChatType::CommandInfo, Content::Plain(reply)),
    );
    Ok(())
}

/// Keep the shared player state type visible for callers of this module.
pub type PlayerQuestState = QuestPlayerState;
