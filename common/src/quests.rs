//! Data-driven overworld story and quest system.
//!
//! All quests, chapters, givers, bosses, levels and rewards come from
//! `assets/common/quests/overworld.ron`. Code in this module only interprets
//! that data: it checks steps, grants rewards, gates chapters by level and
//! progress, runs the daily pool and builds the client view.

use crate::{
    assets::{AssetExt, Ron},
    comp::{
        Inventory, Item,
        inventory::item::{AbilityMap, MaterialStatManifest},
    },
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::OnceLock,
};
use vek::Vec3;

pub const STORY_ASSET: &str = "common.quests.overworld";
pub const COIN_ITEM: &str = "common.items.utility.coins";
/// Quests in a daily set.
pub const DAILY_COUNT: usize = 3;

/// The whole overworld story: chapters, levels, town givers, bosses, the daily
/// pool and all quests.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OverworldStory {
    pub chapters: Vec<ChapterDef>,
    pub levels: Vec<LevelDef>,
    pub givers: Vec<GiverDef>,
    pub bosses: Vec<BossDef>,
    pub daily_pool: Vec<String>,
    pub quests: Vec<QuestDef>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChapterDef {
    pub number: u32,
    pub name: String,
    pub summary: String,
    pub first_quest: String,
}

/// One step of the level ladder: `xp` is the total quest XP needed to reach
/// `level`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct LevelDef {
    pub level: u32,
    pub xp: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct GiverDef {
    pub id: String,
    pub name: String,
    pub entity_config: String,
    /// Offset in meters from the first town spawn point (x, y).
    pub offset: [f32; 2],
}

/// A chapter boss: own entity file, own model reference, own drop table, own
/// reset timer and its own real overworld place.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct BossDef {
    pub id: String,
    pub name: String,
    /// Chapter whose final quest defeats this boss.
    pub chapter: u32,
    /// Place id used by Reach, Build and the journal marker.
    pub place: String,
    /// Story name for the place, e.g. "Old Road Camp".
    pub place_name: String,
    /// Rank of the real overworld dungeon site, counted from the first town
    /// (1 = nearest dungeon to the first town, 2 = second nearest, ...).
    pub site_rank: usize,
    /// Model reference written in the entity file, e.g. "gigas_fire".
    pub model: String,
    pub entity_config: String,
    pub loot_table: String,
    pub reset_secs: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct QuestDef {
    pub id: String,
    pub name: String,
    pub summary: String,
    /// Chapter number (1..=12). Side and daily quests use 0.
    pub chapter: u32,
    pub giver: String,
    #[serde(default)]
    pub outline: bool,
    /// True for a quest in the daily pool.
    #[serde(default)]
    pub daily: bool,
    /// Minimum player level needed to accept this quest (0 = no level gate).
    #[serde(default)]
    pub level_req: u32,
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
    /// Stand near a giver and talk to them.
    Talk {
        giver: String,
    },
    /// Have the item in the inventory (it is not used up).
    Fetch {
        item: String,
        count: u32,
    },
    /// Defeat a target: `wild`, `boss`, a boss id or a victim name.
    Kill {
        target: String,
        count: u32,
    },
    /// Walk into the radius of a named place.
    Reach {
        place: String,
        radius: f32,
    },
    /// Place blocks near a named place.
    Build {
        place: String,
        radius: f32,
        count: u32,
    },
    /// Bring the items to a giver. The items are taken when the step ends.
    Deliver {
        giver: String,
        item: String,
        count: u32,
    },
    /// Win fights with a set weapon: the killing blow must come from the
    /// weapon with this item id.
    WieldKill {
        weapon: String,
        target: String,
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

    /// Every quest of a chapter, including outline entries.
    pub fn chapter_all_quests(&self, number: u32) -> Vec<&QuestDef> {
        self.quests
            .iter()
            .filter(|quest| quest.chapter == number)
            .collect()
    }

    /// Side quests that are not daily quests.
    pub fn side_quests(&self) -> Vec<&QuestDef> {
        self.quests
            .iter()
            .filter(|quest| quest.is_side() && !quest.outline && !quest.daily)
            .collect()
    }

    /// All quests in the daily pool.
    pub fn daily_quests(&self) -> Vec<&QuestDef> {
        self.quests
            .iter()
            .filter(|quest| quest.is_side() && quest.daily && !quest.outline)
            .collect()
    }

    /// Daily pool quests in pool order (ids that have no quest def are
    /// skipped).
    pub fn daily_pool_quests(&self) -> Vec<&QuestDef> {
        self.daily_pool
            .iter()
            .filter_map(|id| self.quest(id).filter(|quest| quest.daily))
            .collect()
    }

    /// The three daily quests for an in-game day. The pool is walked in runs
    /// of three: day 0 takes pool entries 0..3, day 1 takes 3..6, and after
    /// the last run the choice starts again from the top.
    pub fn daily_set(&self, day: u64) -> Vec<&QuestDef> {
        let pool = self.daily_pool_quests();
        if pool.is_empty() {
            return Vec::new();
        }
        let per_day = DAILY_COUNT.min(pool.len());
        let runs = (pool.len() / per_day).max(1);
        let run = (day % runs as u64) as usize;
        let start = run * per_day;
        pool.into_iter().skip(start).take(per_day).collect()
    }

    /// The boss of a chapter, if the chapter has one.
    pub fn boss_for_chapter(&self, chapter: u32) -> Option<&BossDef> {
        self.bosses.iter().find(|boss| boss.chapter == chapter)
    }

    /// Boss that owns a story place id.
    pub fn boss_for_place(&self, place: &str) -> Option<&BossDef> {
        if place == "first_town" {
            return None;
        }
        self.bosses.iter().find(|boss| boss.place == place)
    }

    pub fn chapter_1_quests(&self) -> Vec<&QuestDef> { self.chapter_quests(1) }

    /// Highest level whose XP threshold is met. Always at least 1.
    pub fn level_for_xp(&self, xp: u64) -> u32 {
        self.levels
            .iter()
            .take_while(|step| step.xp <= xp)
            .map(|step| step.level)
            .max()
            .unwrap_or(1)
    }

    /// Total XP needed for the next level, or `None` at the top of the ladder.
    pub fn next_level_xp(&self, level: u32) -> Option<u64> {
        self.levels
            .iter()
            .filter(|step| step.level > level)
            .map(|step| step.xp)
            .min()
    }

    pub fn max_level(&self) -> u32 {
        self.levels.iter().map(|step| step.level).max().unwrap_or(1)
    }

    pub fn xp_for_level(&self, level: u32) -> Option<u64> {
        self.levels
            .iter()
            .find(|step| step.level == level)
            .map(|step| step.xp)
    }

    /// Total quest XP of the real (non-outline) quests of a chapter.
    pub fn chapter_xp(&self, chapter: u32) -> u32 {
        self.chapter_quests(chapter)
            .iter()
            .map(|quest| quest.rewards.xp)
            .sum()
    }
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

/// Resolve a named overworld place to a world position. `first_town` is the
/// spawn point; every other place is the real site resolved for a boss.
pub fn place_position(
    place: &str,
    first_town: Vec3<f32>,
    places: &HashMap<String, Vec3<f32>>,
) -> Option<Vec3<f32>> {
    if place == "first_town" {
        Some(first_town)
    } else {
        places.get(place).copied()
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
        }
        StepAction::Kill { count, .. } => obs.progress >= *count,
        StepAction::Reach { .. } => obs.target_reached,
        StepAction::Build { count, .. } => obs.progress >= *count,
        // The server counts only kills that match the weapon and target.
        StepAction::WieldKill { count, .. } => obs.progress >= *count,
    }
}

/// Number of kills/builds a step needs. Other steps count as one.
pub fn step_count(step: &QuestStep) -> u32 {
    match &step.action {
        StepAction::Kill { count, .. }
        | StepAction::Build { count, .. }
        | StepAction::WieldKill { count, .. } => *count,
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
            let normalize = |text: &str| {
                text.chars()
                    .filter(|c| c.is_ascii_alphanumeric())
                    .map(|c| c.to_ascii_lowercase())
                    .collect::<String>()
            };
            let target_n = normalize(other);
            let victim_n = normalize(victim_name);
            other.eq_ignore_ascii_case(victim_name)
                || (victim_is_boss && other.eq_ignore_ascii_case("boss"))
                || (!target_n.is_empty() && victim_n.contains(&target_n))
        }
    }
}

/// True when the held weapon (active mainhand item id) is the required weapon.
pub fn weapon_matches(required: &str, weapon: Option<&str>) -> bool {
    weapon.is_some_and(|weapon| weapon.eq_ignore_ascii_case(required))
}

/// Does a kill count for a WieldKill step? The killing blow must come from the
/// required weapon and the victim must match the target.
#[allow(clippy::too_many_arguments)]
pub fn wield_kill_matches(
    required_weapon: &str,
    weapon: Option<&str>,
    target: &str,
    victim_name: &str,
    victim_wild_or_enemy: bool,
    victim_is_boss: bool,
) -> bool {
    weapon_matches(required_weapon, weapon)
        && kill_matches(target, victim_name, victim_wild_or_enemy, victim_is_boss)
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
    _ability_map: &AbilityMap,
    _msm: &MaterialStatManifest,
) -> Result<RewardSummary, String> {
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
    /// Total quest XP earned by this player.
    #[serde(default)]
    pub xp: u64,
    /// In-game day of the current daily set.
    #[serde(default)]
    pub daily_day: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActiveQuest {
    pub step: usize,
    pub progress: u32,
}

impl QuestPlayerState {
    pub fn is_completed(&self, id: &str) -> bool { self.completed.contains_key(id) }

    pub fn is_active(&self, id: &str) -> bool { self.active.contains_key(id) }

    /// Player level from the quest XP ladder.
    pub fn level(&self, story: &OverworldStory) -> u32 { story.level_for_xp(self.xp) }

    /// True when every real quest of a chapter is done.
    pub fn chapter_done(&self, story: &OverworldStory, chapter: u32) -> bool {
        let quests = story.chapter_quests(chapter);
        !quests.is_empty() && quests.iter().all(|quest| self.completed.contains_key(&quest.id))
    }

    /// A chapter starts only when the chapter before it is finished. Chapter 1
    /// is always open.
    pub fn chapter_unlocked(&self, story: &OverworldStory, chapter: u32) -> bool {
        chapter <= 1 || self.chapter_done(story, chapter - 1)
    }

    /// Plain-words reason why a chapter is locked, if it is locked.
    pub fn chapter_locked_reason(
        &self,
        story: &OverworldStory,
        chapter: u32,
    ) -> Option<String> {
        if chapter <= 1 {
            return None;
        }
        let all = story.chapter_all_quests(chapter);
        if all.is_empty() {
            return Some("Not ready yet.".to_owned());
        }
        if all.iter().all(|quest| quest.outline) {
            return Some("Outline only: this chapter is not playable yet.".to_owned());
        }
        if !self.chapter_done(story, chapter - 1) {
            let prev = chapter - 1;
            return Some(format!(
                "Finish Chapter {prev}: {} first.",
                story.chapter_name(prev)
            ));
        }
        None
    }

    /// Chapter status for the journal list.
    pub fn chapter_state(&self, story: &OverworldStory, chapter: u32) -> ChapterState {
        let real = story.chapter_quests(chapter);
        if real.is_empty() || !self.chapter_unlocked(story, chapter) {
            return ChapterState::Locked;
        }
        let done = real
            .iter()
            .filter(|quest| self.completed.contains_key(&quest.id))
            .count();
        if done >= real.len() {
            ChapterState::Done
        } else if done > 0 || real.iter().any(|quest| self.active.contains_key(&quest.id)) {
            ChapterState::InProgress
        } else {
            ChapterState::Open
        }
    }

    /// Start a new in-game day. Daily quests are cleared (active, completed,
    /// failed and cooldowns) so the next daily set can start. Returns true when
    /// the day really changed.
    pub fn begin_day(&mut self, story: &OverworldStory, day: u64) -> bool {
        if self.daily_day == day {
            return false;
        }
        self.daily_day = day;
        let daily_ids = story
            .daily_quests()
            .iter()
            .map(|quest| quest.id.clone())
            .collect::<BTreeSet<_>>();
        self.completed
            .retain(|id, _| !daily_ids.contains(id));
        self.failed.retain(|id| !daily_ids.contains(id));
        self.cooldowns.retain(|id, _| !daily_ids.contains(id));
        let active_daily = self
            .active
            .keys()
            .filter(|id| daily_ids.contains(*id))
            .cloned()
            .collect::<Vec<_>>();
        for id in active_daily {
            self.active.remove(&id);
        }
        if self
            .tracked
            .as_deref()
            .is_some_and(|id| daily_ids.contains(id))
        {
            self.tracked = self.active.keys().next().cloned();
        }
        true
    }

    /// Quests that can start now: chapter gate, level gate, prerequisites done,
    /// daily set for today, not active, and either never done, repeatable off
    /// cooldown, or failed earlier.
    pub fn available_quests<'a>(
        &self,
        story: &'a OverworldStory,
        now_ms: u64,
    ) -> Vec<&'a QuestDef> {
        let daily_ids = story
            .daily_set(self.daily_day)
            .into_iter()
            .map(|quest| quest.id.as_str())
            .collect::<BTreeSet<_>>();
        let level = self.level(story);
        story
            .quests
            .iter()
            .filter(|quest| {
                !quest.outline
                    && !self.active.contains_key(&quest.id)
                    && (quest.chapter <= 1 || self.chapter_unlocked(story, quest.chapter))
                    && level >= quest.level_req
                    && (!quest.daily || daily_ids.contains(quest.id.as_str()))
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

    /// Finish a quest, bank its XP and start the repeatable cooldown if any.
    pub fn finish(&mut self, story: &OverworldStory, quest_id: &str, now_ms: u64) -> bool {
        let Some(quest) = story.quest(quest_id) else {
            return false;
        };
        self.active.remove(quest_id);
        self.failed.remove(quest_id);
        self.completed.insert(quest_id.to_owned(), now_ms);
        self.xp = self.xp.saturating_add(quest.rewards.xp as u64);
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

/// Which chapter the player is in, or why it is locked.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ChapterState {
    Locked,
    Open,
    InProgress,
    Done,
}

/// One quest line inside a chapter detail view.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChapterQuestEntry {
    pub id: String,
    pub name: String,
    pub done: bool,
    pub active: bool,
    pub outline: bool,
    pub level_req: u32,
}

/// One chapter row in the journal chapter list.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChapterProgress {
    pub number: u32,
    pub name: String,
    pub summary: String,
    pub state: ChapterState,
    /// Plain-words reason when the chapter is locked.
    pub reason: String,
    pub done: u32,
    pub total: u32,
    pub quests: Vec<ChapterQuestEntry>,
}

/// Build the 12-chapter progress list for the journal.
pub fn chapter_progress_list(
    story: &OverworldStory,
    state: &QuestPlayerState,
) -> Vec<ChapterProgress> {
    story
        .chapters
        .iter()
        .map(|chapter| {
            let all = story.chapter_all_quests(chapter.number);
            let real = story.chapter_quests(chapter.number);
            let done = real
                .iter()
                .filter(|quest| state.completed.contains_key(&quest.id))
                .count() as u32;
            let chapter_state = state.chapter_state(story, chapter.number);
            let reason = if chapter_state == ChapterState::Locked {
                state
                    .chapter_locked_reason(story, chapter.number)
                    .unwrap_or_default()
            } else {
                String::new()
            };
            ChapterProgress {
                number: chapter.number,
                name: chapter.name.clone(),
                summary: chapter.summary.clone(),
                state: chapter_state,
                reason,
                done,
                total: all.len() as u32,
                quests: all
                    .iter()
                    .map(|quest| ChapterQuestEntry {
                        id: quest.id.clone(),
                        name: quest.name.clone(),
                        done: state.completed.contains_key(&quest.id),
                        active: state.active.contains_key(&quest.id),
                        outline: quest.outline,
                        level_req: quest.level_req,
                    })
                    .collect(),
            }
        })
        .collect()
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
    #[serde(default)]
    pub daily: bool,
    #[serde(default)]
    pub level_req: u32,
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
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct OverworldQuestLog {
    pub tracked: Option<String>,
    pub active: Vec<QuestView>,
    pub completed: Vec<QuestListEntry>,
    pub failed: Vec<QuestListEntry>,
    #[serde(default)]
    pub level: u32,
    #[serde(default)]
    pub xp: u64,
    #[serde(default)]
    pub next_level_xp: Option<u64>,
    #[serde(default)]
    pub daily_day: u64,
    #[serde(default)]
    pub chapters: Vec<ChapterProgress>,
}

impl Default for OverworldQuestLog {
    fn default() -> Self {
        Self {
            tracked: None,
            active: Vec::new(),
            completed: Vec::new(),
            failed: Vec::new(),
            level: 1,
            xp: 0,
            next_level_xp: None,
            daily_day: 0,
            chapters: Vec::new(),
        }
    }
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
    use crate::lottery::LootSpec;

    fn story_from_file() -> OverworldStory {
        ron::from_str(include_str!("../../assets/common/quests/overworld.ron"))
            .expect("overworld story data must parse")
    }

    fn asset_file(asset_path: &str) -> String {
        let relative = format!(
            "{}/../assets/{}.ron",
            env!("CARGO_MANIFEST_DIR"),
            asset_path.replace('.', "/")
        );
        std::fs::read_to_string(&relative)
            .unwrap_or_else(|err| panic!("cannot read {relative}: {err}"))
    }

    fn collect_loot_items(spec: &LootSpec<String>, out: &mut Vec<String>) {
        match spec {
            LootSpec::Item(id) => out.push(id.clone()),
            LootSpec::MultiDrop(inner, _, _) => collect_loot_items(inner, out),
            LootSpec::All(inner) => {
                for item in inner {
                    collect_loot_items(item, out);
                }
            },
            LootSpec::Lottery(inner) => {
                for (_, item) in inner {
                    collect_loot_items(item, out);
                }
            },
            other => panic!("unexpected loot entry in boss drop table: {other:?}"),
        }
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
        assert_eq!(story.levels.first().map(|l| l.level), Some(1));
        assert_eq!(story.levels.first().map(|l| l.xp), Some(0));
        assert!(story.max_level() >= 5);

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
                    StepAction::WieldKill { weapon, count, .. } => {
                        assert!(weapon.starts_with("common.items."));
                        assert!(*count > 0);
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

        // Daily pool: 12 distinct quests, all real daily quests.
        assert_eq!(story.daily_pool.len(), 12);
        assert_eq!(
            story.daily_pool.iter().collect::<BTreeSet<_>>().len(),
            12,
            "daily pool ids must be unique"
        );
        assert_eq!(story.daily_quests().len(), 12);
        for id in &story.daily_pool {
            let quest = story.quest(id).unwrap_or_else(|| panic!("daily quest {id} missing"));
            assert!(quest.daily, "{id} must be flagged daily");
            assert!(quest.is_side());
            assert!(story.giver(&quest.giver).is_some());
            assert!(!quest.steps.is_empty());
        }

        // Bosses: one per chapter 1..=6, all with real content.
        for chapter in 1..=6u32 {
            let boss = story
                .boss_for_chapter(chapter)
                .unwrap_or_else(|| panic!("chapter {chapter} has no boss"));
            assert!(!boss.entity_config.is_empty());
            assert!(!boss.loot_table.is_empty());
            assert!(!boss.model.is_empty());
            assert!(!boss.place.is_empty());
            assert!(!boss.place_name.is_empty());
            assert!(boss.site_rank >= 1);
            assert!(boss.reset_secs > 0);
            assert!(story.giver(&boss.id).is_none());
        }

        // All seven step kinds exist in the data.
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
                StepAction::WieldKill { .. } => "wield_kill",
            })
            .collect::<BTreeSet<_>>();
        for kind in ["talk", "fetch", "kill", "reach", "build", "deliver", "wield_kill"] {
            assert!(actions.contains(kind), "missing step kind {kind}");
        }
    }

    #[test]
    fn chapters_two_to_six_are_real_and_chained() {
        let story = story_from_file();
        for chapter in 2..=6u32 {
            let quests = story.chapter_quests(chapter);
            assert!(
                (6..=8).contains(&quests.len()),
                "chapter {chapter} needs 6 to 8 quests, has {}",
                quests.len()
            );
            for quest in &quests {
                assert!(!quest.outline, "{} must not be an outline", quest.id);
                assert!(story.giver(&quest.giver).is_some(), "giver missing for {}", quest.id);
                assert!(!quest.steps.is_empty());
                assert!(quest.rewards.xp > 0, "{} must give XP", quest.id);
                assert!(quest.rewards.coins > 0 || !quest.rewards.items.is_empty());
                let _ = quest.level_req; // validated by the reachability test
            }
            assert!(quests[0].requires.is_empty(), "chapter {chapter} first quest needs no prerequisite");
            for pair in quests.windows(2) {
                assert!(
                    pair[1].requires.contains(&pair[0].id),
                    "{} must require {}",
                    pair[1].id,
                    pair[0].id
                );
            }
            // The chapter boss is defeated by a quest in its own chapter.
            let boss = story.boss_for_chapter(chapter).expect("chapter boss");
            assert!(
                quests.iter().any(|quest| quest.steps.iter().any(|step| matches!(
                    &step.action,
                    StepAction::Kill { target, .. } if target == &boss.id
                ))),
                "chapter {chapter} has no quest that kills {}",
                boss.id
            );
            assert!(
                story
                    .chapter( chapter )
                    .is_some_and(|ch| story.quest(&ch.first_quest).is_some_and(|q| q.chapter == chapter)),
            );
            assert_eq!(story.chapter(chapter).map(|c| c.first_quest.clone()), Some(quests[0].id.clone()));
        }
        // Real chapters 1..=6 must not carry outline flags.
        for chapter in 1..=6u32 {
            assert!(story.chapter_all_quests(chapter).iter().all(|q| !q.outline));
        }
        for chapter in 7..=12u32 {
            let all = story.chapter_all_quests(chapter);
            assert!(!all.is_empty());
            assert!(all.iter().all(|q| q.outline));
        }
    }

    #[test]
    fn bosses_have_own_entity_model_loot_and_timer() {
        let story = story_from_file();
        let mut entity_configs = BTreeSet::new();
        let mut loot_tables = BTreeSet::new();
        let mut places = BTreeSet::new();
        let mut models = BTreeSet::new();
        let mut timers = BTreeSet::new();
        let mut bosses = story.bosses.clone();
        bosses.sort_by_key(|boss| boss.chapter);
        assert_eq!(bosses.len(), 6, "chapters 1 to 6 each need a boss");
        for boss in &bosses {
            assert!(entity_configs.insert(boss.entity_config.clone()), "duplicate entity config for {}", boss.id);
            assert!(loot_tables.insert(boss.loot_table.clone()), "duplicate loot table for {}", boss.id);
            assert!(places.insert(boss.place.clone()), "duplicate place for {}", boss.id);
            assert!(timers.insert(boss.reset_secs), "duplicate reset timer for {}", boss.id);
            // Own entity file with own model reference and own drop table.
            let entity = asset_file(&boss.entity_config);
            assert!(
                entity.contains(&format!("RandomWith(\"{}\")", boss.model)),
                "{} entity file must reference model {}",
                boss.id,
                boss.model
            );
            assert!(
                entity.contains(&format!("LootTable(\"{}\")", boss.loot_table)),
                "{} entity file must use its own drop table",
                boss.id
            );
            assert!(entity.contains("Alignment(Enemy)"));
            let _ = models.insert(boss.model.clone());
            // Own drop table parses and every item is a real item asset.
            let loot_text = asset_file(&boss.loot_table);
            let table: Vec<(f32, LootSpec<String>)> = ron::from_str(&loot_text)
                .unwrap_or_else(|err| panic!("{} loot table must parse: {err}", boss.id));
            assert!(!table.is_empty());
            let mut item_ids = Vec::new();
            for (chance, spec) in &table {
                assert!(*chance > 0.0);
                collect_loot_items(spec, &mut item_ids);
            }
            assert!(!item_ids.is_empty(), "{} drop table has no items", boss.id);
            for item_id in &item_ids {
                assert!(
                    Item::new_from_asset(item_id).is_ok(),
                    "{} drop table item {item_id} is not a real item",
                    boss.id
                );
            }
            assert!(boss.reset_secs > 0);
        }
        assert!(models.len() >= 5, "bosses should use different models");
    }

    #[test]
    fn chapter_gate_blocks_until_previous_chapter_is_done() {
        let story = story_from_file();
        let mut state = QuestPlayerState::default();
        // Fresh player: chapter 1 is open, every later chapter is locked.
        assert!(state.chapter_unlocked(&story, 1));
        for chapter in 2..=12u32 {
            assert!(!state.chapter_unlocked(&story, chapter), "chapter {chapter} must start locked");
            let reason = state.chapter_locked_reason(&story, chapter).expect("locked reason");
            assert!(!reason.is_empty());
        }
        assert_eq!(
            state.chapter_locked_reason(&story, 2).as_deref(),
            Some("Finish Chapter 1: Embers of the First Town first.")
        );
        assert_eq!(state.chapter_state(&story, 2), ChapterState::Locked);
        assert!(
            state
                .available_quests(&story, 0)
                .iter()
                .all(|quest| quest.chapter <= 1),
            "no chapter 2+ quest may be available at the start"
        );
        // Finish chapter 1 in order; chapter 2 opens, chapter 3 stays locked.
        for quest in story.chapter_1_quests() {
            assert!(
                state.accept(&story, &quest.id, 0).is_some(),
                "chapter 1 quest {} must be acceptable in order",
                quest.id
            );
            assert!(state.finish(&story, &quest.id, 0));
        }
        assert!(state.chapter_done(&story, 1));
        assert_eq!(state.chapter_state(&story, 1), ChapterState::Done);
        assert!(state.chapter_unlocked(&story, 2));
        assert_eq!(state.chapter_locked_reason(&story, 2), None);
        assert_eq!(state.chapter_state(&story, 2), ChapterState::Open);
        assert!(!state.chapter_unlocked(&story, 3));
        assert_eq!(
            state.chapter_locked_reason(&story, 3).as_deref(),
            Some("Finish Chapter 2: The Old Road West first.")
        );
        assert!(
            state
                .available_quests(&story, 0)
                .iter()
                .any(|quest| quest.id == "ch2_road_supplies"),
            "chapter 2 must start after chapter 1"
        );
        assert!(
            state
                .available_quests(&story, 0)
                .iter()
                .all(|quest| quest.chapter <= 2),
            "chapter 3+ must stay locked"
        );
        // Chapter 7..12 are outlines with a plain-words reason.
        let outline_reason = state.chapter_locked_reason(&story, 7).expect("outline locked");
        assert!(outline_reason.contains("not playable yet"));
        // The journal list has 12 chapter rows with progress.
        let chapters = chapter_progress_list(&story, &state);
        assert_eq!(chapters.len(), 12);
        assert_eq!(chapters[0].state, ChapterState::Done);
        assert_eq!(chapters[0].done, 8);
        assert_eq!(chapters[1].state, ChapterState::Open);
        assert_eq!(chapters[2].state, ChapterState::Locked);
        assert!(!chapters[2].reason.is_empty());
    }

    #[test]
    fn xp_and_level_up_ladder() {
        let story = story_from_file();
        assert_eq!(story.level_for_xp(0), 1);
        assert_eq!(story.level_for_xp(99), 1);
        assert_eq!(story.level_for_xp(100), 2);
        assert_eq!(story.level_for_xp(249), 2);
        assert_eq!(story.level_for_xp(250), 3);
        assert_eq!(story.level_for_xp(2700), 10);
        assert_eq!(story.level_for_xp(999_999), 10);
        assert_eq!(story.next_level_xp(1), Some(100));
        assert_eq!(story.next_level_xp(10), None);

        // Chapter 1 gives 300 XP: the player reaches level 3.
        let mut state = QuestPlayerState::default();
        assert_eq!(state.level(&story), 1);
        for quest in story.chapter_1_quests() {
            assert!(state.accept(&story, &quest.id, 0).is_some());
            assert!(state.finish(&story, &quest.id, 0));
        }
        assert_eq!(state.xp, 300);
        assert_eq!(state.level(&story), 3);

        // XP per chapter: chapter 1 to 6 totals.
        assert_eq!(story.chapter_xp(1), 300);
        assert_eq!(story.chapter_xp(2), 410);
        assert_eq!(story.chapter_xp(3), 485);
        assert_eq!(story.chapter_xp(4), 475);
        assert_eq!(story.chapter_xp(5), 580);
        assert_eq!(story.chapter_xp(6), 570);
        let total: u32 = (1..=6).map(|chapter| story.chapter_xp(chapter)).sum();
        assert_eq!(total, 2820);
        assert_eq!(story.max_level(), 10);
        assert_eq!(story.level_for_xp(total as u64), 10);
    }

    #[test]
    fn level_gates_are_reachable_and_lock_early_quests() {
        let story = story_from_file();
        // A few chapter quests have a level gate.
        let gated = story
            .quests
            .iter()
            .filter(|quest| !quest.outline && quest.level_req > 0)
            .count();
        assert!(gated >= 5, "a few quests must be level gated, found {gated}");
        // Walk all chapter quests in order with a fresh state and check the
        // level gate is always met before the quest becomes available.
        let mut state = QuestPlayerState::default();
        let mut sections = Vec::new();
        for chapter in 1..=6u32 {
            sections.extend(story.chapter_quests(chapter));
        }
        for quest in sections {
            let available = state.available_quests(&story, 0);
            assert!(
                available.iter().any(|candidate| candidate.id == quest.id),
                "{} must be available at level {} (xp {})",
                quest.id,
                state.level(&story),
                state.xp
            );
            assert!(state.accept(&story, &quest.id, 0).is_some());
            assert!(state.finish(&story, &quest.id, 0));
        }
        assert_eq!(state.xp, 2820);
        assert_eq!(state.level(&story), 10);
        // A level-gated quest is hidden while the player is too low level.
        let mut low = QuestPlayerState::default();
        let mut ch1 = story.chapter_1_quests();
        for quest in &ch1[..3] {
            assert!(low.accept(&story, &quest.id, 0).is_some());
            assert!(low.finish(&story, &quest.id, 0));
        }
        // Force the chapter gate open by marking chapter 1 done but keep XP low.
        for quest in &ch1[3..] {
            low.completed.insert(quest.id.clone(), 0);
        }
        low.xp = 0;
        assert!(
            low.available_quests(&story, 0)
                .iter()
                .all(|quest| quest.level_req == 0),
            "level-gated quests must stay locked at level 1"
        );
        // The one level-gated shop item is cooked meat at level 3.
        let shop_gated = crate::trader::SHOP.iter().filter(|item| item.level_req > 0).count();
        assert_eq!(shop_gated, 1, "exactly one shop item is level gated");
        let gated_item = crate::trader::SHOP.iter().find(|item| item.level_req > 0).unwrap();
        assert_eq!(gated_item.level_req, 3);
        assert_eq!(gated_item.item, "common.items.food.meat.beast_small_cooked");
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
                place: "old_road_camp".into(),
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

        let wield = QuestStep {
            text: "Wield".into(),
            action: StepAction::WieldKill {
                weapon: "common.items.weapons.sword_1h.starter".into(),
                target: "wild".into(),
                count: 2,
            },
        };
        assert!(!step_is_complete(
            &wield,
            &StepObservation {
                progress: 1,
                ..Default::default()
            }
        ));
        assert!(step_is_complete(
            &wield,
            &StepObservation {
                progress: 2,
                ..Default::default()
            }
        ));
    }

    #[test]
    fn wield_kill_checks_weapon_and_target() {
        let sword = "common.items.weapons.sword_1h.starter";
        let axe = "common.items.weapons.axe.starter_axe";
        assert!(weapon_matches(sword, Some(sword)));
        assert!(!weapon_matches(sword, Some(axe)));
        assert!(!weapon_matches(sword, None));
        assert!(wield_kill_matches(sword, Some(sword), "wild", "Wolf", true, false));
        assert!(!wield_kill_matches(sword, Some(axe), "wild", "Wolf", true, false));
        assert!(!wield_kill_matches(sword, Some(sword), "wild", "The Road Reaver", false, true));
        assert!(wield_kill_matches(sword, Some(sword), "boss", "The Road Reaver", false, true));

        // Every WieldKill step in the data uses the starter sword, which an
        // earlier quest gives as a reward.
        let story = story_from_file();
        let mut sword_reward_quest = None;
        for quest in &story.quests {
            if quest
                .rewards
                .items
                .iter()
                .any(|reward| reward.item == sword)
            {
                sword_reward_quest = Some(quest.id.clone());
            }
        }
        assert!(sword_reward_quest.is_some(), "the starter sword must come from a quest reward");
        let mut wield_steps = 0;
        for quest in &story.quests {
            for step in &quest.steps {
                if let StepAction::WieldKill { weapon, count, .. } = &step.action {
                    wield_steps += 1;
                    assert_eq!(weapon, sword);
                    assert!(*count > 0);
                }
            }
        }
        assert!(wield_steps >= 2, "the new WieldKill step must be used by chapter quests");
    }

    #[test]
    fn kill_targets_and_places_resolve() {
        let story = story_from_file();
        assert!(kill_matches("wild", "Wolf", true, false));
        assert!(kill_matches("wolf", "Wolf", true, false));
        assert!(kill_matches("boss", "The Hollow Warden", false, true));
        assert!(!kill_matches("wild", "The Hollow Warden", true, true));
        assert!(kill_matches("road_reaver", "The Road Reaver", false, true));
        let town = Vec3::new(1.0, 2.0, 3.0);
        let lair = Vec3::new(100.0, 200.0, 300.0);
        let mut places = HashMap::new();
        let boss = story.boss_for_chapter(2).expect("chapter 2 boss");
        places.insert(boss.place.clone(), lair);
        assert_eq!(place_position("first_town", town, &places), Some(town));
        assert_eq!(place_position(&boss.place, town, &places), Some(lair));
        assert_eq!(place_position("nowhere", town, &places), None);
        // Every Reach / Build place in the data resolves to a boss place.
        for quest in &story.quests {
            for step in &quest.steps {
                let place = match &step.action {
                    StepAction::Reach { place, .. } | StepAction::Build { place, .. } => {
                        Some(place.as_str())
                    },
                    _ => None,
                };
                if let Some(place) = place
                    && place != "first_town"
                {
                    assert!(
                        story.boss_for_place(place).is_some(),
                        "place {place} in {} has no boss-defined place",
                        quest.id
                    );
                }
            }
        }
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
        assert_eq!(state.xp, 20, "finishing a quest adds its XP");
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

    #[test]
    fn daily_pool_has_three_per_day_and_resets_each_day() {
        let story = story_from_file();
        let pool_ids = story
            .daily_pool
            .iter()
            .cloned()
            .collect::<BTreeSet<_>>();
        assert_eq!(pool_ids.len(), 12);
        let mut seen = BTreeSet::new();
        for day in 0..4u64 {
            let set = story.daily_set(day);
            assert_eq!(set.len(), 3, "day {day} must have three daily quests");
            for quest in &set {
                assert!(pool_ids.contains(&quest.id));
                assert!(seen.insert(quest.id.clone()), "{} repeats before the pool is used up", quest.id);
            }
        }
        assert_eq!(seen, pool_ids, "four days must cover the full pool of 12");
        let day0 = story.daily_set(0).iter().map(|q| q.id.clone()).collect::<Vec<_>>();
        let day4 = story.daily_set(4).iter().map(|q| q.id.clone()).collect::<Vec<_>>();
        assert_eq!(day0, day4, "the daily set starts again after four days");

        // Fresh player on day 0: only today's three daily quests are offered.
        let mut state = QuestPlayerState::default();
        let available = state.available_quests(&story, 0);
        let daily_available = available
            .iter()
            .filter(|quest| quest.daily)
            .map(|quest| quest.id.clone())
            .collect::<BTreeSet<_>>();
        assert_eq!(daily_available, day0.iter().cloned().collect::<BTreeSet<_>>());
        // Finish one daily quest: it stays done for the rest of the day.
        let first = day0[0].clone();
        assert!(state.accept(&story, &first, 0).is_some());
        assert!(state.finish(&story, &first, 0));
        assert!(state.accept(&story, &first, 0).is_none(), "daily quest must not repeat on the same day");
        assert!(!state.begin_day(&story, 0), "same day is not a reset");
        // A new in-game day clears the daily progress and offers the day 1 set.
        assert!(state.begin_day(&story, 1));
        assert!(!state.is_completed(&first), "daily completion resets on the new day");
        let day1 = story.daily_set(1).iter().map(|q| q.id.clone()).collect::<Vec<_>>();
        let available_next = state.available_quests(&story, 0);
        let daily_next = available_next
            .iter()
            .filter(|quest| quest.daily)
            .map(|quest| quest.id.clone())
            .collect::<BTreeSet<_>>();
        assert_eq!(daily_next, day1.iter().cloned().collect::<BTreeSet<_>>());
        assert!(state.accept(&story, &first, 0).is_none(), "yesterday's daily is gone");
        // An active daily quest is dropped when the day rolls over.
        let active_daily = day1[0].clone();
        assert!(state.accept(&story, &active_daily, 0).is_some());
        assert!(state.begin_day(&story, 2));
        assert!(!state.is_active(&active_daily), "active daily quest is cleared on reset");
        assert_eq!(state.daily_day, 2);
    }

    #[test]
    fn trader_buys_and_sells_every_quest_item() {
        let story = story_from_file();
        // Walk story chapters in data order first, then side, then dailies.
        // Every item a quest asks for (Fetch, Deliver, WieldKill) is sold by
        // the trader, or given as a reward by an earlier quest.
        let mut rewarded_before: BTreeSet<String> = BTreeSet::new();
        let mut ordered: Vec<&QuestDef> = Vec::new();
        for chapter in 1..=6u32 {
            ordered.extend(story.chapter_quests(chapter));
        }
        ordered.extend(story.side_quests());
        ordered.extend(story.daily_quests());
        for quest in ordered {
            for step in &quest.steps {
                let item = match &step.action {
                    StepAction::Fetch { item, .. } | StepAction::Deliver { item, .. } => {
                        Some(item.as_str())
                    },
                    StepAction::WieldKill { weapon, .. } => Some(weapon.as_str()),
                    _ => None,
                };
                if let Some(item) = item {
                    let sold = crate::trader::shop_item_by_item(item).is_some();
                    let rewarded = rewarded_before.contains(item);
                    assert!(
                        sold || rewarded,
                        "{} asks for {item}, but the trader does not sell it and no earlier quest rewards it",
                        quest.id
                    );
                }
            }
            for reward in &quest.rewards.items {
                assert!(
                    Item::new_from_asset(&reward.item).is_ok(),
                    "{} rewards missing item {}",
                    quest.id,
                    reward.item
                );
                rewarded_before.insert(reward.item.clone());
            }
        }
        // The trader also buys every item a quest asks for so drops can be sold.
        for item in [
            "common.items.log.hardwood",
            "common.items.crafting_ing.twigs",
            "common.items.crafting_ing.stones",
            "common.items.food.apple",
            "common.items.food.meat.fish_cooked",
            "common.items.food.meat.beast_small_cooked",
            "common.items.crafting_ing.cotton_boll",
            "common.items.crafting_ing.leather.leather_strips",
            "common.items.mineral.ore.iron",
            "common.items.mineral.ingot.iron",
            "common.items.consumable.potion_minor",
        ] {
            assert!(crate::trader::junk_price(item).is_some(), "trader must buy {item}");
            let shop = crate::trader::shop_item_by_item(item)
                .unwrap_or_else(|| panic!("trader must sell {item}"));
            let sell = crate::trader::junk_price(item).unwrap();
            assert!(
                shop.price > sell,
                "trader buy price for {item} must be above the sell price"
            );
        }
    }

    /// Simulate chapter 1 with only quest drops and the trader. The player
    /// starts with a 12-coin float from selling a few gathered twigs and
    /// stones to the trader, buys what a fetch or delivery needs, and sells
    /// nothing that a later step still needs. The whole chain must finish
    /// without a dead end.
    #[test]
    fn chapter_one_is_completable_with_quest_drops_and_trader() {
        let story = story_from_file();
        let starter_float: i64 = 12;
        let mut coins: i64 = starter_float;
        let mut items: BTreeMap<String, i64> = BTreeMap::new();
        let mut spent: i64 = 0;
        for quest in story.chapter_1_quests() {
            for step in &quest.steps {
                let (item, count) = match &step.action {
                    StepAction::Deliver { item, count, .. } => (item, *count),
                    StepAction::Fetch { item, count, .. } => (item, *count),
                    _ => continue,
                };
                let have = *items.get(item).unwrap_or(&0);
                if have < count as i64 {
                    let missing = count as i64 - have;
                    let shop = crate::trader::shop_item_by_item(item).unwrap_or_else(|| {
                        panic!("{} needs {item}, which the trader does not sell", quest.id)
                    });
                    let cost = shop.price as i64 * missing;
                    assert!(
                        coins >= cost,
                        "{}: not enough coins ({coins}) to buy {missing} x {item} for {cost}",
                        quest.id
                    );
                    coins -= cost;
                    spent += cost;
                    *items.entry(item.clone()).or_default() += missing;
                }
                if matches!(step.action, StepAction::Deliver { .. }) {
                    *items.entry(item.clone()).or_default() -= count as i64;
                }
            }
            coins += quest.rewards.coins as i64;
            for reward in &quest.rewards.items {
                *items.entry(reward.item.clone()).or_default() += reward.count as i64;
            }
        }
        // What the player has after chapter 1 with the trader purchases above:
        // 270 quest coins + 12 starter coins - 21 spent (3 logs, 2 apples,
        // 3 stones that the quest asks to deliver).
        let total_coins: i64 = story.chapter_1_quests().iter().map(|q| q.rewards.coins as i64).sum();
        assert_eq!(total_coins, 270);
        assert_eq!(spent, 21);
        assert_eq!(coins, 261);
        assert_eq!(*items.get("common.items.food.meat.fish_cooked").unwrap_or(&0), 6);
        assert_eq!(*items.get("common.items.tool.pickaxe_stone").unwrap_or(&0), 1);
        assert_eq!(*items.get("common.items.crafting_ing.leather.leather_strips").unwrap_or(&0), 2);
        assert_eq!(*items.get("common.items.food.meat.beast_small_cooked").unwrap_or(&0), 1);
        assert_eq!(*items.get("common.items.food.apple").unwrap_or(&0), 4);
    }
}
