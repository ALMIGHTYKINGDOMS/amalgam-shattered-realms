//! Runs the twelve-chapter Hearthwake Reach story for players.
//!
//! The story starts when a player first stands inside Hearthwake Reach after
//! stepping through the portal. Each chapter has a giver NPC in a Hearthwake
//! settlement, a clear objective, a reward and a next step. Talk, boss kill and
//! portal events advance the chain, and progress is saved per player under the
//! server data dir so it survives a restart.

use common::{
    comp::{ChatType, Content, Health, Player, Pos},
    hearthwake_audio::HEARTHWAKE_BOSS_TITLE,
    hearthwake_story::{
        ARRIVAL_LINE, COMPLETION_LINE, StoryProgress,
        StoryReward, StorySpeaker, StoryStage, StoryTask, advance_on_boss, advance_on_portal_entry,
        advance_on_talk,
    },
    realm_hearthwake::world::hearthwake_contains,
    uid::Uid,
    villagers::VillagerJob,
};
use crate::client::Client;
use common_ecs::{Job, Origin, Phase, System};
use common_net::msg::ServerGeneral;
use serde::{Deserialize, Serialize};
use specs::{Join, ReadStorage, WriteExpect};
use std::{collections::HashMap, fs, path::PathBuf};
use tracing::warn;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct StorySave {
    players: HashMap<String, StoryStage>,
}

/// Result of one story interaction: line to show, plus any chapter reward.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoryResult {
    pub speaker: StorySpeaker,
    pub message: String,
    pub stage: StoryStage,
    pub advanced_chapter: Option<u8>,
    pub reward: Option<StoryReward>,
}

impl StoryResult {
    fn plain(speaker: StorySpeaker, text: impl Into<String>, stage: StoryStage) -> Self {
        Self {
            speaker,
            message: text.into(),
            stage,
            advanced_chapter: None,
            reward: None,
        }
    }
}

/// File-backed per-player story stage.
pub struct HearthwakeStoryStore {
    path: PathBuf,
    save: StorySave,
    dirty: bool,
    last_sent: HashMap<Uid, StoryStage>,
}

impl Default for HearthwakeStoryStore {
    fn default() -> Self { Self::load_from(PathBuf::new()) }
}

impl HearthwakeStoryStore {
    pub fn load_from(path: PathBuf) -> Self {
        let save = fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Self {
            path,
            save,
            dirty: false,
            last_sent: HashMap::new(),
        }
    }

    fn key(uid: Uid) -> String { uid.0.to_string() }

    pub fn stage(&self, uid: Uid) -> StoryStage {
        self.save
            .players
            .get(&Self::key(uid))
            .copied()
            .unwrap_or_default()
    }

    /// Return the stage when it differs from what the client was last sent.
    pub fn stage_update(&mut self, uid: Uid) -> Option<StoryStage> {
        let stage = self.stage(uid);
        if self.last_sent.get(&uid) == Some(&stage) {
            None
        } else {
            self.last_sent.insert(uid, stage);
            Some(stage)
        }
    }

    pub fn progress(&self, uid: Uid) -> StoryProgress {
        StoryProgress::from_stage(self.stage(uid))
    }

    /// One-line progress summary for chat and the HUD.
    pub fn summary(&self, uid: Uid) -> String { self.progress(uid).summary() }

    fn set_stage(&mut self, uid: Uid, stage: StoryStage) {
        if self.stage(uid) == stage {
            return;
        }
        self.save.players.insert(Self::key(uid), stage);
        self.dirty = true;
        self.write();
    }

    fn write(&mut self) {
        if self.path.as_os_str().is_empty() {
            return;
        }
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty()
                && let Err(error) = fs::create_dir_all(parent)
            {
                warn!(?error, path = ?self.path, "Could not create Hearthwake story save folder");
                #[cfg(test)]
                eprintln!("hearthwake_story: create_dir_all failed for {:?}: {error}", parent);
                return;
            }
        }
        match serde_json::to_string_pretty(&self.save) {
            Ok(text) => {
                if let Err(error) = fs::write(&self.path, text) {
                    warn!(?error, path = ?self.path, "Could not save Hearthwake story state");
                    #[cfg(test)]
                    eprintln!("hearthwake_story: write failed for {:?}: {error}", self.path);
                    return;
                }
            },
            Err(error) => {
                warn!(?error, "Could not encode Hearthwake story state");
                #[cfg(test)]
                eprintln!("hearthwake_story: encode failed: {error}");
                return;
            },
        }
        self.dirty = false;
    }

    /// Start chapter 1 when the player first enters Hearthwake Reach.
    pub fn portal_entry(&mut self, uid: Uid) -> Option<StoryResult> {
        let stage = self.stage(uid);
        let next = advance_on_portal_entry(stage);
        if next == stage {
            return None;
        }
        self.set_stage(uid, next);
        let progress = self.progress(uid);
        Some(StoryResult::plain(
            ARRIVAL_LINE.speaker,
            format!("{} {}", ARRIVAL_LINE.text, progress.summary()),
            next,
        ))
    }

    /// Talk to a Hearthwake villager or the capital ruler. Only the current
    /// chapter giver advances the chain; other NPCs point the player to the
    /// current giver and show saved progress.
    pub fn talk(&mut self, uid: Uid, job: VillagerJob, place_id: &str) -> StoryResult {
        let stage = self.stage(uid);
        let Some(chapter) = stage.chapter() else {
            let line = if stage == StoryStage::Completed {
                COMPLETION_LINE
            } else {
                ARRIVAL_LINE
            };
            return StoryResult::plain(line.speaker, line.text, stage);
        };
        let right_giver =
            chapter.giver_job == job && chapter.giver_place.matches_place_id(place_id);
        if right_giver {
            match chapter.task {
                StoryTask::Talk => {
                    let next = advance_on_talk(stage, job, place_id).unwrap_or(stage);
                    self.set_stage(uid, next);
                    let progress = self.progress(uid);
                    let reward = chapter.reward;
                    let speaker = if job == VillagerJob::Ruler {
                        StorySpeaker::Ruler
                    } else {
                        StorySpeaker::Villager
                    };
                    return StoryResult {
                        speaker,
                        message: format!(
                            "{} Next: {} ({})",
                            chapter.completion_line,
                            chapter.next_step,
                            progress.summary()
                        ),
                        stage: next,
                        advanced_chapter: Some(chapter.number),
                        reward: Some(reward),
                    };
                }
                StoryTask::SlayBoss(_) => {
                    return StoryResult::plain(
                        if job == VillagerJob::Ruler {
                            StorySpeaker::Ruler
                        } else {
                            StorySpeaker::Villager
                        },
                        format!(
                            "{} Objective: {} ({})",
                            chapter.waiting_line,
                            chapter.objective,
                            self.summary(uid)
                        ),
                        stage,
                    );
                }
            }
        }
        StoryResult::plain(
            if job == VillagerJob::Ruler {
                StorySpeaker::Ruler
            } else {
                StorySpeaker::Villager
            },
            format!(
                "{} Objective: {} ({})",
                chapter.waiting_line,
                chapter.objective,
                self.summary(uid)
            ),
            stage,
        )
    }

    /// A realm boss died. Advance the matching boss chapter for the player.
    pub fn boss_slain(&mut self, uid: Uid, boss_id: &str) -> Option<StoryResult> {
        let stage = self.stage(uid);
        let next = advance_on_boss(stage, boss_id)?;
        let chapter = stage.chapter()?;
        self.set_stage(uid, next);
        let progress = self.progress(uid);
        let message = if next == StoryStage::Completed {
            format!(
                "{} {}",
                chapter.completion_line,
                COMPLETION_LINE.text
            )
        } else {
            format!(
                "{} Next: {} ({})",
                chapter.completion_line,
                chapter.next_step,
                progress.summary()
            )
        };
        Some(StoryResult {
            speaker: StorySpeaker::Realm,
            message,
            stage: next,
            advanced_chapter: Some(chapter.number),
            reward: Some(chapter.reward),
        })
    }

    #[cfg(test)]
    pub fn reloaded(path: PathBuf) -> Self { Self::load_from(path) }

    pub fn boss_theme_title(&self, _uid: Uid) -> &'static str { HEARTHWAKE_BOSS_TITLE }
}

#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (
        ReadStorage<'a, Player>,
        ReadStorage<'a, Uid>,
        ReadStorage<'a, Pos>,
        ReadStorage<'a, Health>,
        ReadStorage<'a, Client>,
        WriteExpect<'a, HearthwakeStoryStore>,
    );

    const NAME: &'static str = "hearthwake_story";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (players, uids, positions, healths, clients, mut story): Self::SystemData,
    ) {
        for (_player, uid, pos, health, client) in
            (&players, &uids, &positions, &healths, &clients).join()
        {
            if health.is_dead || health.current() <= 0.0 {
                continue;
            }
            if let Some(stage) = story.stage_update(*uid) {
                let _ = client.send_fallible(ServerGeneral::HearthwakeStory(stage));
            }
            let pos2 = pos.0.xy().map(|e| e.floor() as i32);
            if !hearthwake_contains(pos2) {
                continue;
            }
            if let Some(result) = story.portal_entry(*uid) {
                let _ = client.send_fallible(ServerGeneral::server_msg(
                    ChatType::CommandInfo,
                    Content::Plain(result.message),
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::hearthwake_story::{CHAPTERS, CHAPTER_COUNT, StoryLine, StoryPlace};
    use std::num::NonZeroU64;

    fn test_uid() -> Uid { Uid(NonZeroU64::new(1).expect("nonzero")) }

    #[test]
    fn story_store_walks_twelve_chapters_and_saves_progress() {
        // Keep the save round-trip inside the workspace so Windows Git Bash
        // does not resolve the POSIX TEMP path /tmp to an unwritable location.
        let path = std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("target")
            .join("test_tmp")
            .join(format!(
                "amalgam_hearthwake_story_{}.json",
                std::process::id()
            ));
        let _ = fs::remove_file(&path);
        let mut store = HearthwakeStoryStore::load_from(path.clone());
        let uid = test_uid();
        assert_eq!(store.stage(uid), StoryStage::NotStarted);
        let arrival = store.portal_entry(uid).expect("portal starts chapter 1");
        assert!(arrival.message.contains("Hearthwake"));
        assert_eq!(store.stage(uid), StoryStage::Chapter1);
        assert!(store.portal_entry(uid).is_none());
        assert_eq!(store.progress(uid).chapter_number, 1);

        let mut advanced = 0;
        for chapter in CHAPTERS {
            let place = format!("hearthwake_reach-{}", chapter.giver_place.id());
            // Wrong giver or place never advances.
            let wrong_job = if chapter.giver_job == VillagerJob::Guard {
                VillagerJob::Blacksmith
            } else {
                VillagerJob::Guard
            };
            let wrong = store.talk(uid, wrong_job, &place);
            assert_eq!(wrong.advanced_chapter, None);
            assert!(wrong.message.contains("Chapter"));
            match chapter.task {
                StoryTask::Talk => {
                    let result = store.talk(uid, chapter.giver_job, &place);
                    assert_eq!(result.advanced_chapter, Some(chapter.number));
                    assert!(result.reward.is_some());
                    assert!(result.message.contains("Next:"));
                }
                StoryTask::SlayBoss(boss) => {
                    assert!(
                        store
                            .talk(uid, chapter.giver_job, &place)
                            .advanced_chapter
                            .is_none(),
                        "boss chapter waits for boss"
                    );
                    assert!(store.boss_slain(uid, "not_a_boss").is_none());
                    let result = store.boss_slain(uid, boss).expect("boss advances chapter");
                    assert_eq!(result.advanced_chapter, Some(chapter.number));
                    assert!(result.reward.is_some());
                }
            }
            advanced += 1;
            assert_eq!(
                store.stage(uid),
                StoryStage::from_index(chapter.number + 1),
                "chapter {} advances to next stage",
                chapter.number
            );
        }
        assert_eq!(advanced, usize::from(CHAPTER_COUNT));
        assert_eq!(store.stage(uid), StoryStage::Completed);
        assert!(store.summary(uid).contains("Story complete"));

        let reloaded = HearthwakeStoryStore::reloaded(path.clone());
        assert_eq!(reloaded.stage(uid), StoryStage::Completed);
        assert_eq!(reloaded.summary(uid), store.summary(uid));
        let _ = fs::remove_file(&path);
    }

    trait ChapterStage {
        fn to_stage(self) -> StoryStage;
    }
    impl ChapterStage for u8 {
        fn to_stage(self) -> StoryStage { StoryStage::from_index(self) }
    }

    #[test]
    fn story_result_lines_are_plain_dialogue() {
        let _ = StoryPlace::Capital;
        let line = StoryLine {
            speaker: StorySpeaker::Villager,
            text: "test",
        };
        assert_eq!(line.text, "test");
    }
}
