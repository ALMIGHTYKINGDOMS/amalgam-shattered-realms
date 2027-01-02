//! Data-driven quest and story system.
//!
//! Quest content lives in RON data files under `assets/common/quests/`. This
//! module owns the shared data model, the pure progress and reward rules, and
//! the serializable per-player quest book used by the server for persistence
//! and by the client for the quest log and tracker.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

use serde::{Deserialize, Serialize};

/// Built-in quest data packs, loaded from `assets/common/quests/`.
const WORLD_PACK: &str = include_str!("../../assets/common/quests/world.ron");
const OVERWORLD_MAIN_PACK: &str =
    include_str!("../../assets/common/quests/overworld_main.ron");
const SIDE_QUESTS_PACK: &str = include_str!("../../assets/common/quests/side_quests.ron");
const HEARTHWAKE_MAIN_PACK: &str =
    include_str!("../../assets/common/quests/hearthwake_main.ron");

pub const OVERWORLD_REALM: &str = "overworld";
pub const HEARTHWAKE_REALM: &str = "hearthwake_reach";

/// A giver of quests. Givers are placed in settlements by the server.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestGiverDef {
    pub id: String,
    pub name: String,
    /// Role of the settlement the giver stands in: `village`, `town`, `city`,
    /// `capital`, or `start`. Settlement index is 0-based per kind.
    pub settlement: String,
    #[serde(default)]
    pub index: u32,
    /// Offset from the settlement centre in blocks.
    #[serde(default)]
    pub offset: [i32; 2],
    #[serde(default)]
    pub realm: String,
    #[serde(default)]
    pub title: String,
}

/// A named reach target. `settlement` resolves the anchor from generated
/// overworld places; `offset` is added to that anchor. When `anchor` is a
/// `boss:<id>` or `portal:<id>` row, the fixed arena/portal position is used.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestPlaceDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub anchor: String,
    #[serde(default)]
    pub settlement: String,
    #[serde(default)]
    pub index: u32,
    #[serde(default)]
    pub offset: [i32; 2],
    #[serde(default = "default_reach_radius")]
    pub radius: i32,
}

fn default_reach_radius() -> i32 { 12 }

/// One objective of a quest. Every variant is a distinct objective type.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ObjectiveDef {
    Talk { npc: String },
    Reach { place: String },
    Kill {
        target: String,
        count: u32,
    },
    Gather {
        item: String,
        count: u32,
    },
    Craft {
        item: String,
        count: u32,
    },
    Deliver {
        item: String,
        count: u32,
        npc: String,
    },
    Tame {
        animal: String,
        count: u32,
    },
    Breed {
        animal: String,
        count: u32,
    },
    Build {
        structure: String,
        count: u32,
    },
    DungeonFloor {
        floor: String,
        count: u32,
    },
    Boss {
        boss: String,
        count: u32,
    },
}

impl ObjectiveDef {
    pub fn count(&self) -> u32 {
        match self {
            ObjectiveDef::Talk { .. } | ObjectiveDef::Reach { .. } => 1,
            ObjectiveDef::Kill { count, .. }
            | ObjectiveDef::Gather { count, .. }
            | ObjectiveDef::Craft { count, .. }
            | ObjectiveDef::Deliver { count, .. }
            | ObjectiveDef::Tame { count, .. }
            | ObjectiveDef::Breed { count, .. }
            | ObjectiveDef::Build { count, .. }
            | ObjectiveDef::DungeonFloor { count, .. }
            | ObjectiveDef::Boss { count, .. } => (*count).max(1),
        }
    }

    /// Human-readable objective line shown in the quest log and HUD.
    pub fn describe(&self) -> String {
        match self {
            ObjectiveDef::Talk { npc } => format!("Talk to {npc}"),
            ObjectiveDef::Reach { place } => format!("Reach {place}"),
            ObjectiveDef::Kill { target, count } => format!("Defeat {count} {target}"),
            ObjectiveDef::Gather { item, count } => format!("Gather {count} {item}"),
            ObjectiveDef::Craft { item, count } => format!("Craft {count} {item}"),
            ObjectiveDef::Deliver { item, count, npc } => {
                format!("Deliver {count} {item} to {npc}")
            }
            ObjectiveDef::Tame { animal, count } => format!("Tame {count} {animal}"),
            ObjectiveDef::Breed { animal, count } => format!("Breed {count} {animal}"),
            ObjectiveDef::Build { structure, count } => {
                format!("Build {count} {structure}")
            }
            ObjectiveDef::DungeonFloor { floor, count } => {
                format!("Complete dungeon floor {floor} x{count}")
            }
            ObjectiveDef::Boss { boss, count } => format!("Defeat {boss} x{count}"),
        }
    }

    pub fn target_label(&self) -> String {
        match self {
            ObjectiveDef::Talk { npc } => npc.clone(),
            ObjectiveDef::Reach { place } => place.clone(),
            ObjectiveDef::Kill { target, .. } => target.clone(),
            ObjectiveDef::Gather { item, .. } | ObjectiveDef::Craft { item, .. } => item.clone(),
            ObjectiveDef::Deliver { npc, .. } => npc.clone(),
            ObjectiveDef::Tame { animal, .. } | ObjectiveDef::Breed { animal, .. } => animal.clone(),
            ObjectiveDef::Build { structure, .. } => structure.clone(),
            ObjectiveDef::DungeonFloor { floor, .. } => floor.clone(),
            ObjectiveDef::Boss { boss, .. } => boss.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemReward {
    pub item: String,
    #[serde(default = "default_count")]
    pub count: u32,
}

fn default_count() -> u32 { 1 }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReputationReward {
    pub id: String,
    pub amount: u32,
}

/// Rewards for completing a quest.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rewards {
    #[serde(default)]
    pub items: Vec<ItemReward>,
    #[serde(default)]
    pub coins: u32,
    #[serde(default)]
    pub experience: u32,
    #[serde(default)]
    pub recipes: Vec<String>,
    #[serde(default)]
    pub gear: Vec<ItemReward>,
    #[serde(default)]
    pub kingdom_favour: Vec<ReputationReward>,
    #[serde(default)]
    pub realm_reputation: Vec<ReputationReward>,
}

impl Rewards {
    /// True when the reward block gives the player at least one thing.
    pub fn is_non_empty(&self) -> bool {
        self.coins > 0
            || self.experience > 0
            || !self.items.is_empty()
            || !self.recipes.is_empty()
            || !self.gear.is_empty()
            || !self.kingdom_favour.is_empty()
            || !self.realm_reputation.is_empty()
    }
}

/// Reputation needed to accept a quest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReputationRequirement {
    /// `realm` or `kingdom`.
    pub scope: String,
    pub id: String,
    pub min: u32,
}

/// One quest definition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestDef {
    pub id: String,
    pub name: String,
    /// Chapter id, e.g. `ow_ch01`.
    pub chapter: String,
    /// Chapter display name, used by the quest log chapter list.
    #[serde(default)]
    pub chapter_name: String,
    pub giver: String,
    /// Short story text told by the giver.
    pub story: String,
    /// Dialogue lines spoken by the giver when the quest is offered.
    #[serde(default)]
    pub dialogue: Vec<String>,
    pub objectives: Vec<ObjectiveDef>,
    pub rewards: Rewards,
    /// Quests unlocked when this quest is turned in.
    #[serde(default)]
    pub next: Vec<String>,
    /// Quests that must be completed before this one can be accepted.
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub requires_reputation: Option<ReputationRequirement>,
    /// `overworld` or `hearthwake_reach`.
    #[serde(default = "default_realm")]
    pub realm: String,
    #[serde(default)]
    pub side: bool,
    /// Extra reward note, e.g. a realm shard or portal lesson.
    #[serde(default)]
    pub reward_note: String,
}

fn default_realm() -> String { OVERWORLD_REALM.to_string() }

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct QuestPack {
    #[serde(default)]
    quests: Vec<QuestDef>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct WorldPack {
    #[serde(default)]
    givers: Vec<QuestGiverDef>,
    #[serde(default)]
    places: Vec<QuestPlaceDef>,
}

/// A complete loaded quest database.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QuestDatabase {
    quests: Vec<QuestDef>,
    by_id: BTreeMap<String, usize>,
    givers: Vec<QuestGiverDef>,
    giver_by_id: BTreeMap<String, usize>,
    places: Vec<QuestPlaceDef>,
    place_by_id: BTreeMap<String, usize>,
}

impl QuestDatabase {
    pub fn from_ron_parts(
        world: &str,
        overworld_main: &str,
        side_quests: &str,
        hearthwake_main: &str,
    ) -> Result<Self, String> {
        let world: WorldPack = ron::from_str(world).map_err(|e| format!("world pack: {e}"))?;
        let mut db = Self {
            quests: Vec::new(),
            by_id: BTreeMap::new(),
            givers: world.givers,
            giver_by_id: BTreeMap::new(),
            places: world.places,
            place_by_id: BTreeMap::new(),
        };
        for (i, giver) in db.givers.iter().enumerate() {
            if db.giver_by_id.insert(giver.id.clone(), i).is_some() {
                return Err(format!("duplicate quest giver id {}", giver.id));
            }
        }
        for (i, place) in db.places.iter().enumerate() {
            if db.place_by_id.insert(place.id.clone(), i).is_some() {
                return Err(format!("duplicate quest place id {}", place.id));
            }
        }
        for (name, text) in [
            ("overworld_main", overworld_main),
            ("side_quests", side_quests),
            ("hearthwake_main", hearthwake_main),
        ] {
            let pack: QuestPack =
                ron::from_str(text).map_err(|e| format!("{name} pack: {e}"))?;
            for quest in pack.quests {
                let index = db.quests.len();
                if db.by_id.insert(quest.id.clone(), index).is_some() {
                    return Err(format!("duplicate quest id {}", quest.id));
                }
                db.quests.push(quest);
            }
        }
        db.validate()?;
        Ok(db)
    }

    /// Load the built-in data packs shipped with the game.
    pub fn load_builtin() -> Result<Self, String> {
        Self::from_ron_parts(
            WORLD_PACK,
            OVERWORLD_MAIN_PACK,
            SIDE_QUESTS_PACK,
            HEARTHWAKE_MAIN_PACK,
        )
    }

    /// Validate ids, links, givers and objective counts.
    pub fn validate(&self) -> Result<(), String> {
        for quest in &self.quests {
            if quest.id.trim().is_empty() || quest.name.trim().is_empty() {
                return Err("quest id and name must not be empty".to_string());
            }
            if quest.chapter.trim().is_empty() {
                return Err(format!("quest {} has no chapter", quest.id));
            }
            if quest.story.trim().is_empty() || quest.dialogue.is_empty() {
                return Err(format!("quest {} has no story dialogue", quest.id));
            }
            if quest.objectives.is_empty() {
                return Err(format!("quest {} has no objectives", quest.id));
            }
            if !quest.rewards.is_non_empty() {
                return Err(format!("quest {} has no rewards", quest.id));
            }
            if !self.giver_by_id.contains_key(&quest.giver) {
                return Err(format!(
                    "quest {} uses unknown giver {}",
                    quest.id, quest.giver
                ));
            }
            for next in &quest.next {
                if !self.by_id.contains_key(next) {
                    return Err(format!("quest {} links to unknown next quest {next}", quest.id));
                }
            }
            for req in &quest.requires {
                if !self.by_id.contains_key(req) {
                    return Err(format!(
                        "quest {} requires unknown quest {req}",
                        quest.id
                    ));
                }
            }
            for objective in &quest.objectives {
                if objective.count() == 0 {
                    return Err(format!("quest {} has a zero-count objective", quest.id));
                }
                if let ObjectiveDef::Reach { place } = objective
                    && !self.place_by_id.contains_key(place)
                {
                    return Err(format!(
                        "quest {} reaches unknown place {place}",
                        quest.id
                    ));
                }
                if let ObjectiveDef::Talk { npc } = objective
                    && !self.giver_by_id.contains_key(npc)
                {
                    return Err(format!("quest {} talks to unknown giver {npc}", quest.id));
                }
                if let ObjectiveDef::Deliver { npc, .. } = objective
                    && !self.giver_by_id.contains_key(npc)
                {
                    return Err(format!("quest {} delivers to unknown giver {npc}", quest.id));
                }
            }
        }
        Ok(())
    }

    pub fn quests(&self) -> &[QuestDef] { &self.quests }

    pub fn quest(&self, id: &str) -> Option<&QuestDef> {
        self.by_id.get(id).and_then(|i| self.quests.get(*i))
    }

    pub fn givers(&self) -> &[QuestGiverDef] { &self.givers }

    pub fn giver(&self, id: &str) -> Option<&QuestGiverDef> {
        self.giver_by_id.get(id).and_then(|i| self.givers.get(*i))
    }

    pub fn places(&self) -> &[QuestPlaceDef] { &self.places }

    pub fn place(&self, id: &str) -> Option<&QuestPlaceDef> {
        self.place_by_id.get(id).and_then(|i| self.places.get(*i))
    }

    pub fn quests_for_chapter(&self, chapter: &str) -> Vec<&QuestDef> {
        self.quests
            .iter()
            .filter(|quest| quest.chapter == chapter)
            .collect()
    }

    pub fn side_quests(&self) -> Vec<&QuestDef> {
        self.quests.iter().filter(|quest| quest.side).collect()
    }

    pub fn main_quests(&self) -> Vec<&QuestDef> {
        self.quests
            .iter()
            .filter(|quest| !quest.side && quest.realm == OVERWORLD_REALM)
            .collect()
    }

    pub fn hearthwake_quests(&self) -> Vec<&QuestDef> {
        self.quests
            .iter()
            .filter(|quest| quest.realm == HEARTHWAKE_REALM)
            .collect()
    }
}

/// The process-wide built-in database.
pub fn database() -> &'static QuestDatabase {
    static DB: OnceLock<QuestDatabase> = OnceLock::new();
    DB.get_or_init(|| QuestDatabase::load_builtin().expect("built-in quest data is invalid"))
}

/// An event that can advance quest objectives.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum QuestEvent {
    Talk { npc: String },
    Reach { place: String },
    Kill { target: String, amount: u32 },
    Gather { item: String, amount: u32 },
    Craft { item: String, amount: u32 },
    Deliver { item: String, amount: u32, npc: String },
    Tame { animal: String, amount: u32 },
    Breed { animal: String, amount: u32 },
    Build { structure: String, amount: u32 },
    DungeonFloor { floor: String, amount: u32 },
    Boss { boss: String, amount: u32 },
}

fn target_matches(pattern: &str, actual: &str) -> bool {
    let pattern = pattern.trim();
    pattern == "any"
        || pattern.eq_ignore_ascii_case(actual.trim())
        || pattern
            .split('|')
            .any(|part| part.trim().eq_ignore_ascii_case(actual.trim()))
}

impl ObjectiveDef {
    fn matched_required(&self, event: &QuestEvent) -> Option<u32> {
        match (self, event) {
            (ObjectiveDef::Talk { npc }, QuestEvent::Talk { npc: done }) => {
                target_matches(npc, done).then_some(1)
            }
            (ObjectiveDef::Reach { place }, QuestEvent::Reach { place: done }) => {
                target_matches(place, done).then_some(1)
            }
            (
                ObjectiveDef::Kill { target, .. },
                QuestEvent::Kill {
                    target: done,
                    amount,
                },
            ) => target_matches(target, done).then_some((*amount).max(1)),
            (
                ObjectiveDef::Gather { item, .. },
                QuestEvent::Gather {
                    item: done,
                    amount,
                },
            ) => target_matches(item, done).then_some((*amount).max(1)),
            (
                ObjectiveDef::Craft { item, .. },
                QuestEvent::Craft {
                    item: done,
                    amount,
                },
            ) => target_matches(item, done).then_some((*amount).max(1)),
            (
                ObjectiveDef::Deliver {
                    item, npc, ..
                },
                QuestEvent::Deliver {
                    item: done_item,
                    amount,
                    npc: done_npc,
                },
            ) => (target_matches(item, done_item) && target_matches(npc, done_npc))
                .then_some((*amount).max(1)),
            (
                ObjectiveDef::Tame { animal, .. },
                QuestEvent::Tame {
                    animal: done,
                    amount,
                },
            ) => target_matches(animal, done).then_some((*amount).max(1)),
            (
                ObjectiveDef::Breed { animal, .. },
                QuestEvent::Breed {
                    animal: done,
                    amount,
                },
            ) => target_matches(animal, done).then_some((*amount).max(1)),
            (
                ObjectiveDef::Build { structure, .. },
                QuestEvent::Build {
                    structure: done,
                    amount,
                },
            ) => target_matches(structure, done).then_some((*amount).max(1)),
            (
                ObjectiveDef::DungeonFloor { floor, .. },
                QuestEvent::DungeonFloor {
                    floor: done,
                    amount,
                },
            ) => target_matches(floor, done).then_some((*amount).max(1)),
            (ObjectiveDef::Boss { boss, .. }, QuestEvent::Boss { boss: done, amount }) => {
                target_matches(boss, done).then_some((*amount).max(1))
            }
            _ => None,
        }
    }
}

/// Progress of one accepted quest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveQuest {
    pub id: String,
    #[serde(default)]
    pub progress: Vec<u32>,
}

impl ActiveQuest {
    fn new(quest: &QuestDef) -> Self {
        Self {
            id: quest.id.clone(),
            progress: vec![0; quest.objectives.len()],
        }
    }

    fn ensure_len(&mut self, quest: &QuestDef) {
        if self.progress.len() < quest.objectives.len() {
            self.progress.resize(quest.objectives.len(), 0);
        }
    }

    pub fn objective_done(&self, quest: &QuestDef, index: usize) -> bool {
        quest
            .objectives
            .get(index)
            .is_some_and(|objective| self.progress.get(index).copied().unwrap_or(0) >= objective.count())
    }

    pub fn is_complete(&self, quest: &QuestDef) -> bool {
        quest
            .objectives
            .iter()
            .enumerate()
            .all(|(index, _)| self.objective_done(quest, index))
    }
}

/// A one-line objective update produced by a quest event.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectiveUpdate {
    pub quest_id: String,
    pub objective_index: usize,
    pub progress: u32,
    pub required: u32,
    pub completed_quest: bool,
}

/// Reward data actually granted by a turn-in. The server applies this once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct RewardGrant {
    pub quest_id: String,
    pub quest_name: String,
    pub items: Vec<ItemReward>,
    pub coins: u32,
    pub experience: u32,
    pub recipes: Vec<String>,
    pub gear: Vec<ItemReward>,
    pub kingdom_favour: Vec<ReputationReward>,
    pub realm_reputation: Vec<ReputationReward>,
    pub reward_note: String,
    pub unlocked: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuestError {
    UnknownQuest(String),
    AlreadyActive(String),
    AlreadyCompleted(String),
    NotActive(String),
    RequirementsNotMet(String),
    GiverMismatch(String),
    ObjectivesNotMet(String),
}

impl std::fmt::Display for QuestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            QuestError::UnknownQuest(id) => write!(f, "unknown quest: {id}"),
            QuestError::AlreadyActive(id) => write!(f, "quest already active: {id}"),
            QuestError::AlreadyCompleted(id) => write!(f, "quest already completed: {id}"),
            QuestError::NotActive(id) => write!(f, "quest is not active: {id}"),
            QuestError::RequirementsNotMet(id) => {
                write!(f, "quest requirements are not met: {id}")
            }
            QuestError::GiverMismatch(id) => write!(f, "wrong quest giver for: {id}"),
            QuestError::ObjectivesNotMet(id) => write!(f, "objectives are not met: {id}"),
        }
    }
}

/// Persistent per-player quest progress.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestBook {
    #[serde(default)]
    pub active: BTreeMap<String, ActiveQuest>,
    #[serde(default)]
    pub completed: BTreeSet<String>,
    /// Guard set: a quest in this set can never give rewards again.
    #[serde(default)]
    pub reward_claimed: BTreeSet<String>,
    #[serde(default)]
    pub tracked: Option<String>,
    #[serde(default)]
    pub realm_reputation: BTreeMap<String, u32>,
    #[serde(default)]
    pub kingdom_reputation: BTreeMap<String, u32>,
    /// Recipe ids unlocked by quest rewards.
    #[serde(default)]
    pub unlocked_recipes: BTreeSet<String>,
    /// Last reward pop-up waiting for the player to dismiss it.
    #[serde(default)]
    pub last_reward: Option<RewardGrant>,
}

impl QuestBook {
    pub fn new() -> Self { Self::default() }

    pub fn realm_rep(&self, realm: &str) -> u32 {
        self.realm_reputation.get(realm).copied().unwrap_or(0)
    }

    pub fn kingdom_rep(&self, kingdom: &str) -> u32 {
        self.kingdom_reputation.get(kingdom).copied().unwrap_or(0)
    }

    /// Better prices from reputation: up to 25 percent off at high standing.
    pub fn price_discount_percent(&self, realm: &str, kingdom: Option<&str>) -> u32 {
        let realm_rep = self.realm_rep(realm);
        let kingdom_rep = kingdom.map_or(0, |id| self.kingdom_rep(id));
        let best = realm_rep.max(kingdom_rep);
        (best / 4).min(25)
    }

    pub fn reputation_requirement_met(&self, req: &ReputationRequirement) -> bool {
        match req.scope.as_str() {
            "kingdom" => self.kingdom_rep(&req.id) >= req.min,
            _ => self.realm_rep(&req.id) >= req.min,
        }
    }

    pub fn requirements_met(&self, _db: &QuestDatabase, quest: &QuestDef) -> bool {
        quest
            .requires
            .iter()
            .all(|required| self.completed.contains(required))
            && quest
                .requires_reputation
                .as_ref()
                .is_none_or(|req| self.reputation_requirement_met(req))
    }

    pub fn is_available(&self, db: &QuestDatabase, id: &str) -> bool {
        let Some(quest) = db.quest(id) else {
            return false;
        };
        !self.active.contains_key(id)
            && !self.completed.contains(id)
            && self.requirements_met(db, quest)
    }

    /// Quests this giver can offer right now.
    pub fn available_from<'a>(
        &self,
        db: &'a QuestDatabase,
        giver: &str,
    ) -> Vec<&'a QuestDef> {
        db.quests()
            .iter()
            .filter(|quest| quest.giver == giver && self.is_available(db, &quest.id))
            .collect()
    }

    pub fn accept(&mut self, db: &QuestDatabase, id: &str) -> Result<(), QuestError> {
        let quest = db
            .quest(id)
            .ok_or_else(|| QuestError::UnknownQuest(id.to_string()))?;
        if self.completed.contains(id) || self.reward_claimed.contains(id) {
            return Err(QuestError::AlreadyCompleted(id.to_string()));
        }
        if self.active.contains_key(id) {
            return Err(QuestError::AlreadyActive(id.to_string()));
        }
        if !self.requirements_met(db, quest) {
            return Err(QuestError::RequirementsNotMet(id.to_string()));
        }
        self.active.insert(id.to_string(), ActiveQuest::new(quest));
        if self.tracked.is_none() {
            self.tracked = Some(id.to_string());
        }
        Ok(())
    }

    /// Accept a quest only when the giver is the one offering it.
    pub fn accept_from(
        &mut self,
        db: &QuestDatabase,
        giver: &str,
        id: &str,
    ) -> Result<(), QuestError> {
        let quest = db
            .quest(id)
            .ok_or_else(|| QuestError::UnknownQuest(id.to_string()))?;
        if quest.giver != giver {
            return Err(QuestError::GiverMismatch(id.to_string()));
        }
        self.accept(db, id)
    }

    pub fn track(&mut self, db: &QuestDatabase, id: Option<&str>) -> bool {
        match id {
            None => {
                self.tracked = None;
                true
            }
            Some(id)
                if self.active.contains_key(id) || self.completed.contains(id) =>
            {
                self.tracked = Some(id.to_string());
                true
            }
            Some(id) if db.quest(id).is_some() => {
                self.tracked = Some(id.to_string());
                true
            }
            _ => false,
        }
    }

    /// Advance every active quest objective that matches `event`.
    pub fn record_event(
        &mut self,
        db: &QuestDatabase,
        event: &QuestEvent,
    ) -> Vec<ObjectiveUpdate> {
        let mut updates = Vec::new();
        let active_ids: Vec<String> = self.active.keys().cloned().collect();
        for id in active_ids {
            let Some(quest) = db.quest(&id) else {
                continue;
            };
            let Some(active) = self.active.get_mut(&id) else {
                continue;
            };
            active.ensure_len(quest);
            for (index, objective) in quest.objectives.iter().enumerate() {
                let Some(amount) = objective.matched_required(event) else {
                    continue;
                };
                let required = objective.count();
                let old = active.progress[index];
                let new = old.saturating_add(amount).min(required);
                active.progress[index] = new;
                if new != old {
                    let completed_quest = active.is_complete(quest);
                    updates.push(ObjectiveUpdate {
                        quest_id: id.clone(),
                        objective_index: index,
                        progress: new,
                        required,
                        completed_quest,
                    });
                }
            }
        }
        updates
    }

    /// Check that a quest is active and every objective is met.
    pub fn ready_to_turn_in(&self, db: &QuestDatabase, id: &str) -> bool {
        let Some(quest) = db.quest(id) else {
            return false;
        };
        let Some(active) = self.active.get(id) else {
            return false;
        };
        !self.reward_claimed.contains(id) && active.is_complete(quest)
    }

    /// Turn in a quest once. Returns the reward grant; a second turn-in fails.
    pub fn turn_in(
        &mut self,
        db: &QuestDatabase,
        id: &str,
    ) -> Result<RewardGrant, QuestError> {
        let quest = db
            .quest(id)
            .ok_or_else(|| QuestError::UnknownQuest(id.to_string()))?;
        if self.reward_claimed.contains(id) || self.completed.contains(id) {
            return Err(QuestError::AlreadyCompleted(id.to_string()));
        }
        let Some(active) = self.active.get(id) else {
            return Err(QuestError::NotActive(id.to_string()));
        };
        if !active.is_complete(quest) {
            return Err(QuestError::ObjectivesNotMet(id.to_string()));
        }
        self.active.remove(id);
        self.completed.insert(id.to_string());
        self.reward_claimed.insert(id.to_string());
        let unlocked: Vec<String> = quest
            .next
            .iter()
            .filter(|next| !self.completed.contains(*next) && !self.active.contains_key(*next))
            .cloned()
            .collect();
        for favour in &quest.rewards.kingdom_favour {
            *self
                .kingdom_reputation
                .entry(favour.id.clone())
                .or_insert(0) += favour.amount;
        }
        for rep in &quest.rewards.realm_reputation {
            *self
                .realm_reputation
                .entry(rep.id.clone())
                .or_insert(0) += rep.amount;
        }
        for recipe in &quest.rewards.recipes {
            self.unlocked_recipes.insert(recipe.clone());
        }
        if self.tracked.as_deref() == Some(id) {
            self.tracked = unlock_first_ready_or_active(db, self, &unlocked);
        }
        let grant = RewardGrant {
            quest_id: quest.id.clone(),
            quest_name: quest.name.clone(),
            items: quest.rewards.items.clone(),
            coins: quest.rewards.coins,
            experience: quest.rewards.experience,
            recipes: quest.rewards.recipes.clone(),
            gear: quest.rewards.gear.clone(),
            kingdom_favour: quest.rewards.kingdom_favour.clone(),
            realm_reputation: quest.rewards.realm_reputation.clone(),
            reward_note: quest.reward_note.clone(),
            unlocked,
        };
        self.last_reward = Some(grant.clone());
        Ok(grant)
    }

    pub fn acknowledge_reward(&mut self) { self.last_reward = None; }

    /// Summary of the current objective of the tracked quest.
    pub fn tracker(&self, db: &QuestDatabase) -> Option<TrackerInfo> {
        let id = self.tracked.as_ref()?;
        let quest = db.quest(id)?;
        let active = self.active.get(id);
        let all_done = active.is_none_or(|a| a.is_complete(quest));
        let objective_index = quest
            .objectives
            .iter()
            .enumerate()
            .position(|(index, objective)| {
                active
                    .map(|a| a.progress.get(index).copied().unwrap_or(0))
                    .unwrap_or(0)
                    < objective.count()
            });
        let (objective_index, objective_text, progress, required) = match objective_index {
            Some(index) => {
                let objective = &quest.objectives[index];
                (
                    index,
                    objective.describe(),
                    active
                        .and_then(|a| a.progress.get(index).copied())
                        .unwrap_or(0),
                    objective.count(),
                )
            }
            None => (
                0,
                if self.completed.contains(id) {
                    "Completed".to_string()
                } else if all_done {
                    "Return to the quest giver".to_string()
                } else {
                    quest
                        .objectives
                        .first()
                        .map(ObjectiveDef::describe)
                        .unwrap_or_default()
                },
                1,
                1,
            ),
        };
        Some(TrackerInfo {
            quest_id: quest.id.clone(),
            quest_name: quest.name.clone(),
            chapter: quest.chapter.clone(),
            chapter_name: quest.chapter_name.clone(),
            objective_index,
            objective_text,
            target: quest
                .objectives
                .get(objective_index)
                .map(ObjectiveDef::target_label)
                .unwrap_or_else(|| quest.giver.clone()),
            progress,
            required,
            ready_to_turn_in: all_done && !self.completed.contains(id),
            completed: self.completed.contains(id),
        })
    }

    /// Chapter list for the quest log: every chapter with at least one quest,
    /// in data order.
    pub fn chapters(&self, db: &QuestDatabase) -> Vec<ChapterView> {
        let mut chapters: Vec<ChapterView> = Vec::new();
        for quest in db.quests() {
            let chapter = if let Some(existing) = chapters
                .iter_mut()
                .find(|chapter| chapter.id == quest.chapter)
            {
                existing
            } else {
                chapters.push(ChapterView {
                    id: quest.chapter.clone(),
                    name: if quest.chapter_name.is_empty() {
                        quest.chapter.clone()
                    } else {
                        quest.chapter_name.clone()
                    },
                    realm: quest.realm.clone(),
                    side: quest.side,
                    quests: Vec::new(),
                    completed: 0,
                });
                chapters.last_mut().expect("just pushed")
            };
            if self.completed.contains(&quest.id) {
                chapter.completed += 1;
            }
            chapter.quests.push(quest.id.clone());
        }
        chapters
    }

    pub fn save_to_string(&self) -> Result<String, String> {
        ron::to_string(self).map_err(|e| e.to_string())
    }

    pub fn load_from_str(text: &str) -> Result<Self, String> {
        ron::from_str(text).map_err(|e| e.to_string())
    }
}

fn unlock_first_ready_or_active(
    db: &QuestDatabase,
    book: &QuestBook,
    unlocked: &[String],
) -> Option<String> {
    if let Some(next) = unlocked.iter().find(|id| {
        book.active
            .get(*id)
            .zip(db.quest(id))
            .is_some_and(|(active, quest)| active.is_complete(quest))
    }) {
        return Some(next.clone());
    }
    book.active.keys().next().cloned()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackerInfo {
    pub quest_id: String,
    pub quest_name: String,
    pub chapter: String,
    pub chapter_name: String,
    pub objective_index: usize,
    pub objective_text: String,
    pub target: String,
    pub progress: u32,
    pub required: u32,
    pub ready_to_turn_in: bool,
    pub completed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectiveView {
    pub text: String,
    pub progress: u32,
    pub required: u32,
    pub done: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveQuestView {
    pub id: String,
    pub name: String,
    pub chapter: String,
    pub chapter_name: String,
    pub giver_name: String,
    pub story: String,
    pub dialogue: Vec<String>,
    pub objectives: Vec<ObjectiveView>,
    pub tracked: bool,
    pub ready_to_turn_in: bool,
    pub reward_text: String,
    pub realm: String,
    pub side: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompletedQuestView {
    pub id: String,
    pub name: String,
    pub chapter: String,
    pub chapter_name: String,
    pub realm: String,
    pub side: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChapterView {
    pub id: String,
    pub name: String,
    pub realm: String,
    pub side: bool,
    pub quests: Vec<String>,
    pub completed: u32,
}

/// Everything the quest log, tracker and reward pop-up need.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestView {
    pub active: Vec<ActiveQuestView>,
    pub completed: Vec<CompletedQuestView>,
    pub available: Vec<String>,
    pub chapters: Vec<ChapterView>,
    pub tracked: Option<TrackerInfo>,
    /// Fixed world (x, y) of the tracked objective target when known.
    #[serde(default)]
    pub tracker_target: Option<[i32; 2]>,
    pub realm_reputation: BTreeMap<String, u32>,
    pub kingdom_reputation: BTreeMap<String, u32>,
    pub price_discount_percent: u32,
    pub reward_popup: Option<RewardGrant>,
}

impl QuestView {
    pub fn from_book(db: &QuestDatabase, book: &QuestBook) -> Self {
        let active = book
            .active
            .iter()
            .filter_map(|(id, active)| {
                let quest = db.quest(id)?;
                let objectives = quest
                    .objectives
                    .iter()
                    .enumerate()
                    .map(|(index, objective)| {
                        let progress = active.progress.get(index).copied().unwrap_or(0);
                        ObjectiveView {
                            text: objective.describe(),
                            progress,
                            required: objective.count(),
                            done: progress >= objective.count(),
                        }
                    })
                    .collect();
                Some(ActiveQuestView {
                    id: quest.id.clone(),
                    name: quest.name.clone(),
                    chapter: quest.chapter.clone(),
                    chapter_name: quest.chapter_name.clone(),
                    giver_name: db
                        .giver(&quest.giver)
                        .map(|giver| giver.name.clone())
                        .unwrap_or_else(|| quest.giver.clone()),
                    story: quest.story.clone(),
                    dialogue: quest.dialogue.clone(),
                    objectives,
                    tracked: book.tracked.as_deref() == Some(id.as_str()),
                    ready_to_turn_in: active.is_complete(quest),
                    reward_text: describe_rewards(&quest.rewards),
                    realm: quest.realm.clone(),
                    side: quest.side,
                })
            })
            .collect();
        let completed = book
            .completed
            .iter()
            .filter_map(|id| {
                let quest = db.quest(id)?;
                Some(CompletedQuestView {
                    id: quest.id.clone(),
                    name: quest.name.clone(),
                    chapter: quest.chapter.clone(),
                    chapter_name: quest.chapter_name.clone(),
                    realm: quest.realm.clone(),
                    side: quest.side,
                })
            })
            .collect();
        let mut available = Vec::new();
        for quest in db.quests() {
            if book.is_available(db, &quest.id) {
                available.push(quest.id.clone());
            }
        }
        Self {
            active,
            completed,
            available,
            chapters: book.chapters(db),
            tracked: book.tracker(db),
            tracker_target: None,
            realm_reputation: book.realm_reputation.clone(),
            kingdom_reputation: book.kingdom_reputation.clone(),
            price_discount_percent: book.price_discount_percent(
                OVERWORLD_REALM,
                Some("hearthbinders"),
            ),
            reward_popup: book.last_reward.clone(),
        }
    }
}

pub fn describe_rewards(rewards: &Rewards) -> String {
    let mut parts = Vec::new();
    if rewards.coins > 0 {
        parts.push(format!("{} coins", rewards.coins));
    }
    if rewards.experience > 0 {
        parts.push(format!("{} XP", rewards.experience));
    }
    for item in rewards.items.iter().chain(rewards.gear.iter()) {
        parts.push(format!("{} x{}", item.item, item.count));
    }
    for recipe in &rewards.recipes {
        parts.push(format!("Recipe: {recipe}"));
    }
    for favour in &rewards.kingdom_favour {
        parts.push(format!("+{} favour with {}", favour.amount, favour.id));
    }
    for rep in &rewards.realm_reputation {
        parts.push(format!("+{} {} reputation", rep.amount, rep.id));
    }
    parts.join(", ")
}

/// Client to server quest panel requests.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuestAction {
    Request,
    Accept { quest_id: String, giver: String },
    TurnIn { quest_id: String, giver: String },
    Track { quest_id: Option<String> },
    AcknowledgeReward,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_database_loads_and_validates() {
        let db = database();
        assert!(!db.quests().is_empty());
    }
}
