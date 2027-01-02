//! Data-driven overworld story and quest system.
//!
//! All quests, chapters, givers and rewards come from
//! `assets/common/quests/overworld.ron`. Code in this module only interprets
//! that data: it checks steps, grants rewards and builds the client view.

use crate::{
    assets::{AssetExt, Ron},
    comp::{
        Inventory, Item,
        inventory::item::{AbilityMap, MaterialStatManifest},
    },
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};
use vek::Vec3;

pub const STORY_ASSET: &str = "common.quests.overworld";
pub const COIN_ITEM: &str = "common.items.utility.coins";

/// The whole overworld story: chapters, town givers, quests and the final boss.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OverworldStory {
    pub chapters: Vec<ChapterDef>,
    pub givers: Vec<GiverDef>,
    pub quests: Vec<QuestDef>,
    pub boss: BossDef,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChapterDef {
    pub number: u32,
    pub name: String,
    pub summary: String,
    pub first_quest: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct GiverDef {
    pub id: String,
    pub name: String,
    pub entity_config: String,
    /// Offset in meters from the first town spawn point (x, y).
    pub offset: [f32; 2],
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct BossDef {
    pub id: String,
    pub name: String,
    pub entity_config: String,
    pub loot_table: String,
    pub reset_secs: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct QuestDef {
    pub id: String,
    pub name: String,
    pub summary: String,
    /// Chapter number (1..=12). Side quests use 0.
    pub chapter: u32,
    pub giver: String,
    #[serde(default)]
    pub outline: bool,
    #[serde(default)]
    pub requires: Vec<String>,
    pub steps: Vec<QuestStep>,
    pub rewards: QuestRewards,
    pub show: QuestShow,
    #[serde(default)]
    pub repeatable: bool,
    #[serde(default)]
    pub cooldown_secs: u64,
}

impl QuestDef {
    pub fn is_side(&self) -> bool { self.chapter == 0 }

    pub fn step(&self, index: usize) -> Option<&QuestStep> { self.steps.get(index) }

    pub fn step_text(&self, index: usize) -> Option<&str> {
        self.step(index).map(|step| step.text.as_str())
    }

    pub fn is_final_step(&self, index: usize) -> bool { index + 1 >= self.steps.len() }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct QuestStep {
    /// Plain words for the journal, HUD tracker and chat.
    pub text: String,
    pub action: StepAction,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum StepAction {
    Talk {
        giver: String,
    },
    Fetch {
        item: String,
        count: u32,
    },
    Kill {
        target: String,
        count: u32,
    },
    Reach {
        place: String,
        radius: f32,
    },
    Build {
        place: String,
        radius: f32,
        count: u32,
    },
    Deliver {
        giver: String,
        item: String,
        count: u32,
    },
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct QuestRewards {
    #[serde(default)]
    pub coins: u32,
    #[serde(default)]
    pub items: Vec<RewardItem>,
    #[serde(default)]
    pub xp: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RewardItem {
    pub item: String,
    pub name: String,
    pub count: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct QuestShow {
    pub journal: bool,
    pub map_marker: bool,
    pub hud_tracker: bool,
}

impl OverworldStory {
    pub fn quest(&self, id: &str) -> Option<&QuestDef> {
        self.quests.iter().find(|quest| quest.id == id)
    }

    pub fn giver(&self, id: &str) -> Option<&GiverDef> {
        self.givers.iter().find(|giver| giver.id == id)
    }

    pub fn chapter(&self, number: u32) -> Option<&ChapterDef> {
        self.chapters.iter().find(|chapter| chapter.number == number)
    }

    pub fn chapter_name(&self, number: u32) -> String {
        if number == 0 {
            "Side quest".to_owned()
        } else {
            self.chapter(number)
                .map(|chapter| chapter.name.clone())
                .unwrap_or_else(|| format!("Chapter {number}"))
        }
    }

    pub fn giver_name(&self, giver_id: &str) -> String {
        self.giver(giver_id)
            .map(|giver| giver.name.clone())
            .unwrap_or_else(|| giver_id.to_owned())
    }

    /// Main story quests of a chapter, in data order.
    pub fn chapter_quests(&self, number: u32) -> Vec<&QuestDef> {
        self.quests
            .iter()
            .filter(|quest| quest.chapter == number && !quest.outline)
            .collect()
    }

    pub fn side_quests(&self) -> Vec<&QuestDef> {
        self.quests
            .iter()
            .filter(|quest| quest.is_side() && !quest.outline)
            .collect()
    }

    pub fn chapter_1_quests(&self) -> Vec<&QuestDef> { self.chapter_quests(1) }
}

/// Load the story from the game assets.
pub fn load_story() -> OverworldStory {
    Ron::<OverworldStory>::load_expect(STORY_ASSET)
        .read()
        .0
        .clone()
}

/// Process-wide copy of the story asset.
pub fn story() -> &'static OverworldStory {
    static STORY: OnceLock<OverworldStory> = OnceLock::new();
    STORY.get_or_init(load_story)
}

/// Resolve a named overworld place to a world position.
pub fn place_position(
    place: &str,
    first_town: Vec3<f32>,
    boss_lair: Vec3<f32>,
) -> Option<Vec3<f32>> {
    match place {
        "first_town" => Some(first_town),
        "boss_lair" => Some(boss_lair),
        _ => None,
    }
}

/// Distance and compass direction from the player to the tracked target.
pub fn step_distance_direction(player: Vec3<f32>, target: Vec3<f32>) -> (f32, &'static str) {
    let from = player.xy();
    let to = target.xy();
    (
        from.distance(to),
        crate::overworld_guide::compass_direction(from, to),
    )
}

/// What the game observed for the current quest step.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StepObservation {
    /// Giver id the player is standing next to, if any.
    pub near_giver: Option<String>,
    /// How many of the step item the player has.
    pub item_count: u32,
    /// How many kills/builds have counted for this step.
    pub progress: u32,
    /// True when the player is inside the reach radius.
    pub target_reached: bool,
}

/// Pure step check, used by the server and by tests.
pub fn step_is_complete(step: &QuestStep, obs: &StepObservation) -> bool {
    match &step.action {
        StepAction::Talk { giver } => obs.near_giver.as_deref() == Some(giver.as_str()),
        StepAction::Fetch { count, .. } => obs.item_count >= *count,
        StepAction::Deliver { giver, count, .. } => {
            obs.near_giver.as_deref() == Some(giver.as_str()) && obs.item_count >= *count
        },
        StepAction::Kill { count, .. } => obs.progress >= *count,
        StepAction::Reach { .. } => obs.target_reached,
        StepAction::Build { count, .. } => obs.progress >= *count,
    }
}

/// Number of kills/builds a step needs. Other steps count as one.
pub fn step_count(step: &QuestStep) -> u32 {
    match &step.action {
        StepAction::Kill { count, .. } | StepAction::Build { count, .. } => *count,
        StepAction::Fetch { count, .. } | StepAction::Deliver { count, .. } => *count,
        StepAction::Talk { .. } | StepAction::Reach { .. } => 1,
    }
}

/// Does a kill count for this step target?
/// `target` values: `wild`, `boss`, a boss id, or a victim name.
pub fn kill_matches(
    target: &str,
    victim_name: &str,
    victim_wild_or_enemy: bool,
    victim_is_boss: bool,
) -> bool {
    match target {
        "wild" => victim_wild_or_enemy && !victim_is_boss,
        "boss" => victim_is_boss,
        other => {
            other.eq_ignore_ascii_case(victim_name)
                || (victim_is_boss && other.eq_ignore_ascii_case("boss"))
        }
    }
}

/// Summary of granted rewards.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RewardSummary {
    pub coins: u32,
    pub items: Vec<(String, u32)>,
    pub xp: u32,
}

impl RewardSummary {
    pub fn line(&self) -> String {
        let mut parts = Vec::new();
        if self.coins > 0 {
            parts.push(format!("{} coins", self.coins));
        }
        for (name, count) in &self.items {
            parts.push(format!("{count} {name}"));
        }
        if self.xp > 0 {
            parts.push(format!("{} XP", self.xp));
        }
        if parts.is_empty() {
            "no reward".to_owned()
        } else {
            parts.join(", ")
        }
    }
}

/// Give coins and items to an inventory. XP is returned so the caller can add
/// it to the player's skill set.
pub fn grant_rewards(
    inventory: &mut Inventory,
    rewards: &QuestRewards,
    ability_map: &AbilityMap,
    msm: &MaterialStatManifest,
) -> Result<RewardSummary, String> {
    let _ = (ability_map, msm);
    let mut summary = RewardSummary {
        coins: rewards.coins,
        items: Vec::new(),
        xp: rewards.xp,
    };
    if rewards.coins > 0 {
        let mut coins = Item::new_from_asset(COIN_ITEM)
            .map_err(|_| "The coin item is missing.".to_owned())?;
        coins
            .set_amount(rewards.coins)
            .map_err(|_| "Could not make the coin reward.".to_owned())?;
        inventory
            .push(coins)
            .map_err(|_| "Your inventory is full.".to_owned())?;
    }
    for reward in &rewards.items {
        let mut item = Item::new_from_asset(&reward.item)
            .map_err(|_| format!("Reward item '{}' is missing.", reward.item))?;
        item.set_amount(reward.count.max(1))
            .map_err(|_| format!("Could not make reward item '{}'.", reward.name))?;
        inventory
            .push(item)
            .map_err(|_| "Your inventory is full.".to_owned())?;
        summary.items.push((reward.name.clone(), reward.count.max(1)));
    }
    Ok(summary)
}

/// Take a stackable item count from an inventory. Returns the removed count.
pub fn consume_items(
    inventory: &mut Inventory,
    item_id: &str,
    count: u32,
    ability_map: &AbilityMap,
    msm: &MaterialStatManifest,
) -> Result<u32, String> {
    let have = count_items(inventory, item_id);
    if have < count {
        return Err(format!("You need {count} of that item."));
    }
    let mut left = count;
    let slots = inventory
        .slots_with_id()
        .filter_map(|(slot, slot_item)| {
            slot_item.as_ref().and_then(|item| {
                (item.item_definition_id().itemdef_id() == Some(item_id))
                    .then_some((slot, item.amount()))
            })
        })
        .collect::<Vec<_>>();
    for (slot, slot_count) in slots {
        if left == 0 {
            break;
        }
        let take = slot_count.min(left);
        if let Some(nonzero) = std::num::NonZeroU32::new(take) {
            inventory.take_amount(slot, nonzero, ability_map, msm);
            left -= take;
        }
    }
    Ok(count - left)
}

/// Count all items with the given definition id in an inventory.
pub fn count_items(inventory: &Inventory, item_id: &str) -> u32 {
    inventory
        .slots_with_id()
        .filter_map(|(_, slot)| slot.as_ref())
        .filter(|item| item.item_definition_id().itemdef_id() == Some(item_id))
        .map(|item| item.amount())
        .sum()
}

/// Player progress saved on the server.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct QuestPlayerState {
    pub active: BTreeMap<String, ActiveQuest>,
    /// Quest id -> completion time in epoch milliseconds.
    pub completed: BTreeMap<String, u64>,
    pub failed: BTreeSet<String>,
    pub tracked: Option<String>,
    /// Quest id -> epoch milliseconds when a repeatable quest can start again.
    pub cooldowns: BTreeMap<String, u64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActiveQuest {
    pub step: usize,
    pub progress: u32,
}

impl QuestPlayerState {
    pub fn is_completed(&self, id: &str) -> bool { self.completed.contains_key(id) }

    pub fn is_active(&self, id: &str) -> bool { self.active.contains_key(id) }

    /// Quests that can start now: prerequisites done, not active, and either
    /// never done, repeatable off cooldown, or failed earlier.
    pub fn available_quests<'a>(
        &self,
        story: &'a OverworldStory,
        now_ms: u64,
    ) -> Vec<&'a QuestDef> {
        story
            .quests
            .iter()
            .filter(|quest| {
                !quest.outline
                    && !self.active.contains_key(&quest.id)
                    && quest
                        .requires
                        .iter()
                        .all(|required| self.completed.contains_key(required))
                    && match self.completed.get(&quest.id) {
                        None => true,
                        Some(_) if !quest.repeatable => false,
                        Some(_) => self
                            .cooldowns
                            .get(&quest.id)
                            .is_none_or(|ready_at| *ready_at <= now_ms),
                    }
            })
            .collect()
    }

    pub fn accept<'a>(
        &mut self,
        story: &'a OverworldStory,
        quest_id: &str,
        now_ms: u64,
    ) -> Option<&'a QuestDef> {
        let quest = self
            .available_quests(story, now_ms)
            .into_iter()
            .find(|quest| quest.id == quest_id)?;
        self.failed.remove(quest_id);
        self.cooldowns.remove(quest_id);
        self.active
            .insert(quest_id.to_owned(), ActiveQuest::default());
        if self.tracked.is_none() {
            self.tracked = Some(quest_id.to_owned());
        }
        Some(quest)
    }

    pub fn finish(&mut self, story: &OverworldStory, quest_id: &str, now_ms: u64) -> bool {
        let Some(quest) = story.quest(quest_id) else {
            return false;
        };
        self.active.remove(quest_id);
        self.failed.remove(quest_id);
        self.completed.insert(quest_id.to_owned(), now_ms);
        if quest.repeatable && quest.cooldown_secs > 0 {
            self.cooldowns
                .insert(quest_id.to_owned(), now_ms.saturating_add(quest.cooldown_secs * 1000));
        } else {
            self.cooldowns.remove(quest_id);
        }
        if self.tracked.as_deref() == Some(quest_id) {
            self.tracked = self.active.keys().next().cloned();
        }
        true
    }

    pub fn fail(&mut self, quest_id: &str) -> bool {
        if self.active.remove(quest_id).is_none() {
            return false;
        }
        self.failed.insert(quest_id.to_owned());
        if self.tracked.as_deref() == Some(quest_id) {
            self.tracked = self.active.keys().next().cloned();
        }
        true
    }

    pub fn set_tracked(&mut self, story: &OverworldStory, quest_id: Option<&str>) -> bool {
        match quest_id {
            Some(id) if self.active.contains_key(id) && story.quest(id).is_some() => {
                self.tracked = Some(id.to_owned());
                true
            },
            None => {
                self.tracked = None;
                true
            },
            _ => false,
        }
    }
}

/// All players' quest progress, saved as JSON in the world data folder.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct QuestSave {
    #[serde(default)]
    pub players: BTreeMap<String, QuestPlayerState>,
}

/// Client view of the tracked quest step.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct QuestView {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub chapter: u32,
    pub chapter_name: String,
    pub giver_name: String,
    pub step_text: String,
    pub progress: u32,
    pub count: u32,
    pub target_pos: Option<[f32; 3]>,
    pub journal: bool,
    pub hud_tracker: bool,
    pub map_marker: bool,
    pub repeatable: bool,
}

impl QuestView {
    pub fn progress_text(&self) -> String {
        if self.count > 1 {
            format!("{}/{}", self.progress.min(self.count), self.count)
        } else {
            String::new()
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct QuestListEntry {
    pub id: String,
    pub name: String,
    pub chapter: u32,
    pub chapter_name: String,
}

/// Player quest log synced to the client for the journal, map and compass.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OverworldQuestLog {
    pub tracked: Option<String>,
    pub active: Vec<QuestView>,
    pub completed: Vec<QuestListEntry>,
    pub failed: Vec<QuestListEntry>,
}

impl OverworldQuestLog {
    pub fn tracked_view(&self) -> Option<&QuestView> {
        let id = self.tracked.as_deref()?;
        self.active.iter().find(|view| view.id == id)
    }
}

impl specs::Component for OverworldQuestLog {
    type Storage = specs::DerefFlaggedStorage<Self, specs::VecStorage<Self>>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn story_from_file() -> OverworldStory {
        ron::from_str(include_str!("../../assets/common/quests/overworld.ron"))
            .expect("overworld story data must parse")
    }

    #[test]
    fn data_format_has_twelve_chapters_and_real_content() {
        let story = story_from_file();
        assert_eq!(story.chapters.len(), 12);
        for (index, chapter) in story.chapters.iter().enumerate() {
            assert_eq!(chapter.number as usize, index + 1);
            assert!(!chapter.name.trim().is_empty());
            assert!(!chapter.summary.trim().is_empty());
            let first = story
                .quest(&chapter.first_quest)
                .unwrap_or_else(|| panic!("chapter {} first quest missing", chapter.number));
            assert_eq!(first.chapter, chapter.number);
        }

        let chapter_one = story.chapter_1_quests();
        assert!(chapter_one.len() >= 8, "chapter 1 needs at least 8 quests");
        for quest in &chapter_one {
            assert!(story.giver(&quest.giver).is_some(), "giver missing for {}", quest.id);
            assert!(!quest.steps.is_empty(), "quest {} has no steps", quest.id);
            assert!(
                quest.rewards.coins > 0 || !quest.rewards.items.is_empty() || quest.rewards.xp > 0,
                "quest {} has no reward",
                quest.id
            );
            for step in &quest.steps {
                assert!(!step.text.trim().is_empty());
                match &step.action {
                    StepAction::Talk { giver } => {
                        assert!(story.giver(giver).is_some(), "step giver missing in {}", quest.id)
                    },
                    StepAction::Fetch { item, count } => {
                        assert!(item.starts_with("common.items."));
                        assert!(*count > 0);
                    },
                    StepAction::Deliver { giver, item, count } => {
                        assert!(story.giver(giver).is_some(), "step giver missing in {}", quest.id);
                        assert!(item.starts_with("common.items."));
                        assert!(*count > 0);
                    },
                    StepAction::Kill { count, .. } => assert!(*count > 0),
                    StepAction::Reach { radius, .. } => assert!(*radius > 0.0),
                    StepAction::Build { radius, count, .. } => {
                        assert!(*radius > 0.0 && *count > 0)
                    },
                }
            }
        }
        // Chapter 1 is a chain: every quest except the first requires one before it.
        assert!(chapter_one[0].requires.is_empty());
        for pair in chapter_one.windows(2) {
            assert!(pair[1].requires.contains(&pair[0].id));
        }
        assert_eq!(story.side_quests().len(), 5);
        let mut repeatable_sides = 0;
        let mut one_time_sides = 0;
        for side in story.side_quests() {
            assert!(story.giver(&side.giver).is_some());
            assert!(!side.steps.is_empty());
            assert!(side.rewards.coins > 0 || !side.rewards.items.is_empty());
            if side.repeatable {
                repeatable_sides += 1;
            } else {
                one_time_sides += 1;
            }
        }
        assert!(repeatable_sides >= 1 && one_time_sides >= 1);
        assert!(story.giver(&story.boss.id).is_none());
        assert!(!story.boss.entity_config.is_empty());
        assert!(!story.boss.loot_table.is_empty());
        assert!(story.boss.reset_secs > 0);

        // All six step kinds exist in the data.
        let actions = story
            .quests
            .iter()
            .flat_map(|quest| quest.steps.iter())
            .map(|step| match step.action {
                StepAction::Talk { .. } => "talk",
                StepAction::Fetch { .. } => "fetch",
                StepAction::Kill { .. } => "kill",
                StepAction::Reach { .. } => "reach",
                StepAction::Build { .. } => "build",
                StepAction::Deliver { .. } => "deliver",
            })
            .collect::<BTreeSet<_>>();
        for kind in ["talk", "fetch", "kill", "reach", "build", "deliver"] {
            assert!(actions.contains(kind), "missing step kind {kind}");
        }
    }

    #[test]
    fn step_checking_covers_every_kind() {
        let talk = QuestStep {
            text: "Talk".into(),
            action: StepAction::Talk { giver: "mara".into() },
        };
        assert!(step_is_complete(
            &talk,
            &StepObservation {
                near_giver: Some("mara".into()),
                ..Default::default()
            }
        ));
        assert!(!step_is_complete(
            &talk,
            &StepObservation {
                near_giver: Some("bram".into()),
                ..Default::default()
            }
        ));

        let fetch = QuestStep {
            text: "Fetch".into(),
            action: StepAction::Fetch {
                item: "common.items.log.hardwood".into(),
                count: 3,
            },
        };
        assert!(!step_is_complete(
            &fetch,
            &StepObservation {
                item_count: 2,
                ..Default::default()
            }
        ));
        assert!(step_is_complete(
            &fetch,
            &StepObservation {
                item_count: 3,
                ..Default::default()
            }
        ));

        let deliver = QuestStep {
            text: "Deliver".into(),
            action: StepAction::Deliver {
                giver: "bram".into(),
                item: "common.items.crafting_ing.stones".into(),
                count: 2,
            },
        };
        assert!(!step_is_complete(
            &deliver,
            &StepObservation {
                near_giver: Some("bram".into()),
                item_count: 1,
                ..Default::default()
            }
        ));
        assert!(step_is_complete(
            &deliver,
            &StepObservation {
                near_giver: Some("bram".into()),
                item_count: 2,
                ..Default::default()
            }
        ));

        let kill = QuestStep {
            text: "Kill".into(),
            action: StepAction::Kill {
                target: "wild".into(),
                count: 2,
            },
        };
        assert!(!step_is_complete(
            &kill,
            &StepObservation {
                progress: 1,
                ..Default::default()
            }
        ));
        assert!(step_is_complete(
            &kill,
            &StepObservation {
                progress: 2,
                ..Default::default()
            }
        ));

        let reach = QuestStep {
            text: "Reach".into(),
            action: StepAction::Reach {
                place: "boss_lair".into(),
                radius: 80.0,
            },
        };
        assert!(!step_is_complete(&reach, &StepObservation::default()));
        assert!(step_is_complete(
            &reach,
            &StepObservation {
                target_reached: true,
                ..Default::default()
            }
        ));

        let build = QuestStep {
            text: "Build".into(),
            action: StepAction::Build {
                place: "first_town".into(),
                radius: 120.0,
                count: 1,
            },
        };
        assert!(step_is_complete(
            &build,
            &StepObservation {
                progress: 1,
                ..Default::default()
            }
        ));
    }

    #[test]
    fn kill_targets_and_places_resolve() {
        assert!(kill_matches("wild", "Wolf", true, false));
        assert!(kill_matches("wolf", "Wolf", true, false));
        assert!(kill_matches("boss", "The Hollow Warden", false, true));
        assert!(!kill_matches("wild", "The Hollow Warden", true, true));
        let town = Vec3::new(1.0, 2.0, 3.0);
        let lair = Vec3::new(100.0, 200.0, 300.0);
        assert_eq!(place_position("first_town", town, lair), Some(town));
        assert_eq!(place_position("boss_lair", town, lair), Some(lair));
        assert_eq!(place_position("nowhere", town, lair), None);
        let (dist, dir) = step_distance_direction(Vec3::zero(), Vec3::new(0.0, 10.0, 0.0));
        assert!((dist - 10.0).abs() < 0.01);
        assert_eq!(dir, "north");
    }

    #[test]
    fn reward_giving_adds_coins_and_items() {
        let msm = MaterialStatManifest::load().read();
        let ability_map = AbilityMap::load().read();
        let mut inventory = Inventory::with_empty();
        let rewards = QuestRewards {
            coins: 15,
            items: vec![RewardItem {
                item: "common.items.food.meat.fish_cooked".into(),
                name: "cooked fish".into(),
                count: 2,
            }],
            xp: 20,
        };
        let summary = grant_rewards(&mut inventory, &rewards, &ability_map, &msm)
            .expect("reward should fit in an empty inventory");
        assert_eq!(summary.coins, 15);
        assert_eq!(summary.xp, 20);
        assert_eq!(count_items(&inventory, COIN_ITEM), 15);
        assert_eq!(
            count_items(&inventory, "common.items.food.meat.fish_cooked"),
            2
        );
        assert_eq!(summary.line(), "15 coins, 2 cooked fish, 20 XP");
    }

    #[test]
    fn quest_progress_tracks_accept_advance_finish_and_fail() {
        let story = story_from_file();
        let mut state = QuestPlayerState::default();
        let quest = state.accept(&story, "ch1_embers_wake", 0).expect("accept first");
        assert_eq!(quest.id, "ch1_embers_wake");
        assert_eq!(state.tracked.as_deref(), Some("ch1_embers_wake"));
        assert!(state.accept(&story, "ch1_smiths_hands", 0).is_none());
        assert!(state.finish(&story, "ch1_embers_wake", 1_000));
        assert!(state.is_completed("ch1_embers_wake"));
        assert!(state.accept(&story, "ch1_smiths_hands", 2_000).is_some());

        // A one-time side quest cannot be accepted again after it is done.
        assert!(state.accept(&story, "side_watch_the_road", 2_000).is_some());
        assert!(state.fail("side_watch_the_road"));
        assert!(state.failed.contains("side_watch_the_road"));
        assert!(state.accept(&story, "side_watch_the_road", 3_000).is_some());
        assert!(state.finish(&story, "side_watch_the_road", 4_000));
        assert!(state.accept(&story, "side_watch_the_road", 5_000).is_none());

        // A repeatable side quest comes back after its cooldown.
        assert!(state.accept(&story, "side_twigs_for_fire", 10_000).is_some());
        assert!(state.finish(&story, "side_twigs_for_fire", 11_000));
        assert!(state.accept(&story, "side_twigs_for_fire", 12_000).is_none());
        assert!(
            state
                .accept(&story, "side_twigs_for_fire", 11_000 + 300_000)
                .is_some()
        );
    }
}
