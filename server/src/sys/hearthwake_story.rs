//! Runs the Hearthwake Reach story chapter for players.
//!
//! The chapter starts when a player first stands inside Hearthwake Reach after
//! stepping through the portal. Villager and capital-ruler talks advance the
//! Ember Shard quest, and the Ashen Warden's death finishes the chapter. Stage
//! progress is saved per player under the server data dir.

use common::{
    comp::{ChatType, Content, Health, Player, Pos},
    hearthwake_audio::HEARTHWAKE_BOSS_TITLE,
    hearthwake_story::{
        StoryLine, StoryStage, advance_on_portal_entry, advance_on_realm_boss,
        advance_on_ruler_talk, advance_on_villager_talk, ruler_line, villager_line,
    },
    realm_hearthwake::world::hearthwake_contains,
    uid::Uid,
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

    /// Start the chapter when the player first enters Hearthwake Reach.
    pub fn portal_entry(&mut self, uid: Uid) -> Option<StoryLine> {
        let stage = self.stage(uid);
        let next = advance_on_portal_entry(stage);
        if next == stage {
            return None;
        }
        self.set_stage(uid, next);
        Some(common::hearthwake_story::ARRIVAL_LINE)
    }

    /// Villager or ruler talk. Advances the stage and returns the real line.
    pub fn talk(&mut self, uid: Uid, ruler: bool) -> StoryLine {
        let stage = self.stage(uid);
        if ruler {
            let line = ruler_line(stage);
            self.set_stage(uid, advance_on_ruler_talk(stage));
            line
        } else {
            let line = villager_line(stage);
            self.set_stage(uid, advance_on_villager_talk(stage));
            line
        }
    }

    /// Finish the chapter for a player when the Ashen Warden dies.
    pub fn boss_slain(&mut self, uid: Uid) -> Option<StoryLine> {
        let stage = self.stage(uid);
        let next = advance_on_realm_boss(stage);
        if next == stage {
            return None;
        }
        self.set_stage(uid, next);
        Some(common::hearthwake_story::COMPLETION_LINE)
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
            if let Some(line) = story.portal_entry(*uid) {
                let _ = client.send_fallible(ServerGeneral::server_msg(
                    ChatType::CommandInfo,
                    Content::Plain(line.text.to_owned()),
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::num::NonZeroU64;

    fn test_uid() -> Uid { Uid(NonZeroU64::new(1).expect("nonzero")) }

    #[test]
    fn story_store_walks_chain_and_keeps_stage_per_player() {
        let dir = std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target"))
            .join("amalgam-test-tmp");
        fs::create_dir_all(&dir).expect("create story test folder");
        let path = dir.join(format!(
            "amalgam_hearthwake_story_{}.json",
            std::process::id()
        ));
        let _ = fs::remove_file(&path);
        let mut store = HearthwakeStoryStore::load_from(path.clone());
        let uid = test_uid();
        assert_eq!(store.stage(uid), StoryStage::NotStarted);
        let arrival = store.portal_entry(uid).expect("portal starts chapter");
        assert!(arrival.text.contains("Hearthwake Reach"));
        assert_eq!(store.stage(uid), StoryStage::Arrived);
        assert!(store.portal_entry(uid).is_none());
        let villager = store.talk(uid, false);
        assert!(villager.text.contains("Ember Shard quest"));
        assert_eq!(store.stage(uid), StoryStage::EmberShardQuest);
        let ruler = store.talk(uid, true);
        assert!(ruler.text.contains("Ashen Warden"));
        assert_eq!(store.stage(uid), StoryStage::MetRuler);
        assert!(store.boss_slain(uid).is_some());
        assert_eq!(store.stage(uid), StoryStage::Completed);
        let reloaded = HearthwakeStoryStore::reloaded(path.clone());
        assert_eq!(reloaded.stage(uid), StoryStage::Completed);
        let _ = fs::remove_file(&path);
    }
}
