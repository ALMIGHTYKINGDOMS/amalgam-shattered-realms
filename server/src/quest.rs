//! Server-side quest state: per-player quest books, persistence and giver
//! tracking. Quest content and rules live in `common::quest`.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use atomicwrites::{AtomicFile, OverwriteBehavior};
use common::{
    quest::{
        QuestAction, QuestBook, QuestDatabase, QuestError, QuestEvent, QuestView, RewardGrant,
        database,
    },
    uid::Uid,
    uuid::Uuid,
};
use serde::{Deserialize, Serialize};
use tracing::{info, warn};

const QUEST_STATE_FILE: &str = "state.ron";
const QUEST_SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PersistedQuests {
    schema_version: u32,
    #[serde(default)]
    books: BTreeMap<Uuid, QuestBook>,
}

impl Default for PersistedQuests {
    fn default() -> Self {
        Self {
            schema_version: QUEST_SCHEMA_VERSION,
            books: BTreeMap::new(),
        }
    }
}

/// Server-side quest manager stored as an ECS resource.
pub struct QuestManager {
    path: PathBuf,
    books: BTreeMap<Uuid, QuestBook>,
    /// Live giver NPC entity Uid -> quest giver id.
    giver_entities: HashMap<Uid, String>,
}

impl QuestManager {
    /// Load persisted quest progress from `<data_dir>/quests/state.ron`.
    pub fn new(data_dir: &Path) -> Self {
        let directory = data_dir.join("quests");
        if let Err(error) = fs::create_dir_all(&directory) {
            warn!(
                "Could not create quest data directory {}: {error}",
                directory.display()
            );
        }
        let path = directory.join(QUEST_STATE_FILE);
        let mut manager = Self {
            path: path.clone(),
            books: BTreeMap::new(),
            giver_entities: HashMap::new(),
        };
        if path.exists() {
            match fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|text| ron::from_str::<PersistedQuests>(&text).map_err(|e| e.to_string()))
            {
                Ok(state) => {
                    manager.books = state.books;
                    info!(
                        "Loaded quest progress for {} player(s) from {}",
                        manager.books.len(),
                        path.display()
                    );
                }
                Err(error) => {
                    let backup = directory.join("state.ron.corrupt");
                    warn!(
                        "Could not parse quest state {}: {error}; preserving as {}",
                        path.display(),
                        backup.display()
                    );
                    let _ = fs::rename(&path, &backup);
                }
            }
        }
        manager
    }

    pub fn path(&self) -> &Path { &self.path }

    fn save(&self) -> io::Result<()> {
        let state = PersistedQuests {
            schema_version: QUEST_SCHEMA_VERSION,
            books: self.books.clone(),
        };
        let encoded = ron::ser::to_string_pretty(&state, ron::ser::PrettyConfig::default())
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        AtomicFile::new(&self.path, OverwriteBehavior::AllowOverwrite)
            .write(|file| file.write_all(encoded.as_bytes()))
            .map_err(|error| match error {
                atomicwrites::Error::Internal(error) | atomicwrites::Error::User(error) => error,
            })
    }

    fn save_best_effort(&self) {
        if let Err(error) = self.save() {
            warn!("Could not save quest state: {error}");
        }
    }

    pub fn book(&self, player: Uuid) -> Option<&QuestBook> { self.books.get(&player) }

    pub fn book_mut(&mut self, player: Uuid) -> &mut QuestBook {
        self.books.entry(player).or_default()
    }

    pub fn view_for(&self, player: Uuid) -> QuestView {
        let db: &'static QuestDatabase = database();
        let empty = QuestBook::new();
        let book = self.books.get(&player).unwrap_or(&empty);
        let mut view = QuestView::from_book(db, book);
        view.tracker_target = tracker_target(db, &view);
        view
    }

    pub fn accept(
        &mut self,
        player: Uuid,
        giver: &str,
        quest_id: &str,
    ) -> Result<(), QuestError> {
        let db = database();
        self.book_mut(player)
            .accept_from(db, giver, quest_id)?;
        self.save_best_effort();
        Ok(())
    }

    /// Turn in a quest. The caller applies the returned reward grant once.
    pub fn turn_in(
        &mut self,
        player: Uuid,
        giver: &str,
        quest_id: &str,
    ) -> Result<RewardGrant, QuestError> {
        let db = database();
        let quest = db
            .quest(quest_id)
            .ok_or_else(|| QuestError::UnknownQuest(quest_id.to_string()))?;
        if quest.giver != giver {
            return Err(QuestError::GiverMismatch(quest_id.to_string()));
        }
        let book = self.book_mut(player);
        let grant = book.turn_in(db, quest_id)?;
        self.save_best_effort();
        Ok(grant)
    }

    pub fn track(&mut self, player: Uuid, quest_id: Option<&str>) -> bool {
        let db = database();
        let ok = self.book_mut(player).track(db, quest_id);
        if ok {
            self.save_best_effort();
        }
        ok
    }

    pub fn acknowledge_reward(&mut self, player: Uuid) {
        self.book_mut(player).acknowledge_reward();
        self.save_best_effort();
    }

    pub fn apply_action(
        &mut self,
        player: Uuid,
        action: &QuestAction,
    ) -> Result<Option<RewardGrant>, String> {
        match action {
            QuestAction::Request => Ok(None),
            QuestAction::Accept { quest_id, giver } => {
                self.accept(player, giver, quest_id)
                    .map(|()| None)
                    .map_err(|e| e.to_string())
            }
            QuestAction::TurnIn { quest_id, giver } => self
                .turn_in(player, giver, quest_id)
                .map(Some)
                .map_err(|e| e.to_string()),
            QuestAction::Track { quest_id } => {
                if self.track(player, quest_id.as_deref()) {
                    Ok(None)
                } else {
                    Err("unknown quest to track".to_string())
                }
            }
            QuestAction::AcknowledgeReward => {
                self.acknowledge_reward(player);
                Ok(None)
            }
        }
    }

    /// Advance active quests with one game event and save when progress changed.
    pub fn record_event(
        &mut self,
        player: Uuid,
        event: &QuestEvent,
    ) -> Vec<common::quest::ObjectiveUpdate> {
        let db = database();
        let updates = self.book_mut(player).record_event(db, event);
        if !updates.is_empty() {
            self.save_best_effort();
        }
        updates
    }

    pub fn register_giver_entity(&mut self, uid: Uid, giver_id: String) {
        self.giver_entities.insert(uid, giver_id);
    }

    pub fn giver_for_entity(&self, uid: Uid) -> Option<&str> {
        self.giver_entities.get(&uid).map(String::as_str)
    }

    pub fn live_giver_ids(&self) -> HashSet<String> {
        self.giver_entities.values().cloned().collect()
    }

    /// Drop giver links for entities that no longer exist.
    pub fn retain_live_givers(&mut self, live_uids: &HashSet<Uid>) {
        self.giver_entities.retain(|uid, _| live_uids.contains(uid));
    }
}

/// Resolve fixed world coordinates for the tracked objective when the target is
/// a boss arena, portal frame or a place anchored to one.
fn tracker_target(db: &QuestDatabase, view: &QuestView) -> Option<[i32; 2]> {
    use common::{
        bosses::{BOSSES, REALM_PORTALS},
        quest::ObjectiveDef,
    };
    let tracker = view.tracked.as_ref()?;
    if tracker.completed {
        return None;
    }
    let quest = db.quest(&tracker.quest_id)?;
    let objective = quest.objectives.get(tracker.objective_index)?;
    match objective {
        ObjectiveDef::Boss { boss, .. } => {
            for part in boss.split('|') {
                if let Some(def) = BOSSES.iter().find(|def| def.id == part.trim()) {
                    return Some(def.arena_pos);
                }
            }
            None
        }
        ObjectiveDef::Reach { place } => {
            let def = db.place(place)?;
            if let Some(rest) = def.anchor.strip_prefix("boss:") {
                let boss = BOSSES.iter().find(|boss| boss.id == rest)?;
                return Some([
                    boss.arena_pos[0] + def.offset[0],
                    boss.arena_pos[1] + def.offset[1],
                ]);
            }
            if let Some(rest) = def.anchor.strip_prefix("portal:") {
                let portal = REALM_PORTALS.iter().find(|portal| portal.id == rest)?;
                return Some([
                    portal.frame_pos[0] + def.offset[0],
                    portal.frame_pos[1] + def.offset[1],
                ]);
            }
            if def.settlement == "hearthwake" || def.settlement == "hearthwake_camp" {
                let portal = REALM_PORTALS
                    .iter()
                    .find(|portal| portal.id == "ashen_gate")
                    .or_else(|| REALM_PORTALS.first())?;
                return Some([
                    portal.target_pos[0] + def.offset[0],
                    portal.target_pos[1] + def.offset[1],
                ]);
            }
            None
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::quest::{QuestEvent, OVERWORLD_REALM};

    #[test]
    fn manager_persists_progress_across_reload() {
        let dir = std::env::temp_dir().join(format!("amalgam-quest-test-{}", Uuid::new_v4()));
        let player = Uuid::new_v4();
        {
            let mut manager = QuestManager::new(&dir);
            manager.accept(player, "elder_maren", "ow_c1_1").unwrap();
            manager.record_event(
                player,
                &QuestEvent::Gather {
                    item: "common.items.log.wood".to_string(),
                    amount: 3,
                },
            );
        }
        let reloaded = QuestManager::new(&dir);
        let book = reloaded.book(player).expect("quest book saved");
        assert!(book.active.contains_key("ow_c1_1"));
        assert_eq!(book.active["ow_c1_1"].progress[0], 3);
        assert_eq!(
            book.tracker(database()).unwrap().objective_text.to_lowercase().contains("reach"),
            true
        );
        let _ = OVERWORLD_REALM;
        let _ = fs::remove_dir_all(&dir);
    }
}
