//! Side quests and postgame content for Hearthwake Reach.
//!
//! Every one of the twelve story chapters has two side quests from named
//! Hearthwake villagers (24 total). After chapter 12, the Steward offers four
//! repeatable Hearthwake Vigil trials against the realm's delve bosses.

use crate::{
    hearthwake_story::{CHAPTERS, CHAPTER_COUNT, StoryPlace, StoryReward, StoryStage},
    villagers::{HEARTHWAKE_NAMED_NPCS, VillagerJob},
};

const COINS: &str = "common.items.utility.coins";
const BAR: &str = "common.items.realm.bars.hearthwake_emberbark_iron_bar";
const RUNE: &str = "common.items.realm_portals.rune_stone";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SideQuestTask {
    /// Speak with the named giver.
    Talk,
    /// Slay a named realm boss, then report back to the giver.
    SlayBoss(&'static str),
    /// Bring realm materials to the giver.
    Deliver {
        item: &'static str,
        amount: u32,
    },
}

impl SideQuestTask {
    pub fn required_item(self) -> Option<(&'static str, u32)> {
        match self {
            Self::Deliver { item, amount } => Some((item, amount)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SideQuestDef {
    pub id: &'static str,
    pub chapter: u8,
    pub title: &'static str,
    pub giver_name: &'static str,
    pub giver_job: VillagerJob,
    pub giver_place: StoryPlace,
    pub objective: &'static str,
    pub task: SideQuestTask,
    pub reward: StoryReward,
    pub waiting_line: &'static str,
    pub completion_line: &'static str,
}

macro_rules! side_quest {
    ($id:expr, $chapter:expr, $title:expr, $name:expr, $job:expr, $place:expr,
     $obj:expr, $task:expr, $coins:expr, $item:expr, $amount:expr, $wait:expr, $done:expr) => {
        SideQuestDef {
            id: $id,
            chapter: $chapter,
            title: $title,
            giver_name: $name,
            giver_job: $job,
            giver_place: $place,
            objective: $obj,
            task: $task,
            reward: StoryReward {
                coins: $coins,
                items: &[($item, $amount)],
            },
            waiting_line: $wait,
            completion_line: $done,
        }
    };
}

const V: StoryPlace = StoryPlace::Village;
const T: StoryPlace = StoryPlace::Town;
const C: StoryPlace = StoryPlace::Capital;

pub const SIDE_QUESTS: [SideQuestDef; 24] = [
    side_quest!("village_seed_pouch", 1, "A Seed Pouch for Tomas", "Tomas Barley", VillagerJob::Farmer, V,
        "Bring Tomas Barley an emberbark iron bar for a new plough share.", SideQuestTask::Deliver { item: BAR, amount: 1 }, 12, COINS, 12,
        "The fields are hungry, and my plough is dull.", "That bar will turn a fine furrow. Take this coin for your trouble."),
    side_quest!("edda_spare_wicks", 1, "Spare Wicks for Edda", "Edda Hearthstone", VillagerJob::Hearthkeeper, V,
        "Speak with Edda Hearthstone about the village hearths.", SideQuestTask::Talk, 10, RUNE, 1,
        "The hearths are burning low. Ask me what I need.", "Bless you. Keep this rune stone; the old hearths remember you."),
    side_quest!("haldor_bellows", 2, "Haldor's Cold Bellows", "Haldor Ironbell", VillagerJob::Blacksmith, V,
        "Bring Haldor Ironbell a rune stone to re-seat his forge bellows.", SideQuestTask::Deliver { item: RUNE, amount: 1 }, 14, BAR, 1,
        "My bellows leak air. A rune stone would bind the seam.", "Good weight. The forge sings again, and here is a bar for you."),
    side_quest!("brina_road_tolls", 2, "Brina's Road Tolls", "Brina Emberly", VillagerJob::Merchant, V,
        "Ask Brina Emberly about trade on the ember road.", SideQuestTask::Talk, 12, COINS, 12,
        "The road to the capital is long. Let us talk trade.", "A fair bargain. Take this and tell the capital I sent you."),
    side_quest!("orla_oven_ash", 3, "Orla's Oven Ash", "Orla Kettle", VillagerJob::Baker, V,
        "Slay the Ashborn Warden in Ashborn Crypt and tell Orla Kettle.", SideQuestTask::SlayBoss("delve_ashborn_warden"), 18, COINS, 18,
        "The crypt ash keeps spoiling my loaves. Clear the crypt warden for me.", "The loaves rise again! Take this warm coin."),
    side_quest!("pell_last_call", 3, "Pell's Last Call", "Pell Thatch", VillagerJob::Innkeeper, V,
        "Speak with Pell Thatch at the village inn.", SideQuestTask::Talk, 12, RUNE, 1,
        "The benches are empty tonight. Let me pour you a word.", "A guest who listens is worth a full taproom. Take this."),
    side_quest!("greta_salt_run", 4, "Greta's Salt Run", "Greta Salt", VillagerJob::Butcher, V,
        "Deliver a rune stone to Greta Salt for her ice chest.", SideQuestTask::Deliver { item: RUNE, amount: 1 }, 14, COINS, 14,
        "No ice, no keeping meat. A rune stone would chill my chest.", "Cold as a mountain stream. Here is your pay."),
    side_quest!("noll_tide_net", 4, "Noll's Lost Net", "Noll Tide", VillagerJob::Fisherman, V,
        "Slay the Tideglass Abyss Walker in Hearthwake Abyss and report to Noll Tide.", SideQuestTask::SlayBoss("delve_tideglass_abyss_walker"), 22, COINS, 22,
        "Something in the abyss keeps cutting my nets.", "The water is quiet again. That is a fine catch for both of us."),
    side_quest!("borin_deep_vein", 5, "Borin's Deep Vein", "Borin Deep", VillagerJob::Miner, V,
        "Bring Borin Deep an emberbark iron bar to test his new pick.", SideQuestTask::Deliver { item: BAR, amount: 1 }, 15, COINS, 15,
        "My pick needs a hard test bar.", "That is the stuff. My pick will bite stone now."),
    side_quest!("hesk_old_growth", 5, "Hesk's Old Growth", "Hesk Ash", VillagerJob::Woodcutter, V,
        "Slay the Oldgrowth Keeper in Hearthstone Cellar and tell Hesk Ash.", SideQuestTask::SlayBoss("delve_oldgrowth_keeper"), 20, COINS, 20,
        "The old growth is rotten at the heart. Clear its keeper.", "Now the axes can work safely. Take this."),
    side_quest!("rolf_watch_roster", 6, "Rolf's Watch Roster", "Rolf Watch", VillagerJob::Guard, V,
        "Speak with Rolf Watch about the village watch.", SideQuestTask::Talk, 13, COINS, 13,
        "The night watch is short-handed. Let us talk watch.", "Good. I will add your name to the watch roster."),
    side_quest!("maren_hearth_prayer", 6, "Maren's Hearth Prayer", "Maren Wick", VillagerJob::Priest, V,
        "Ask Maren Wick for a blessing over the village hearths.", SideQuestTask::Talk, 10, RUNE, 1,
        "The hearths want a prayer. Ask me for the words.", "May the flame keep you. Carry this rune stone."),
    side_quest!("cael_ridge_map", 7, "Cael's Ridge Map", "Cael Ridge", VillagerJob::Merchant, T,
        "Slay the Granary Boglight in Granary Bog and tell Cael Ridge.", SideQuestTask::SlayBoss("delve_granary_boglight"), 24, COINS, 24,
        "The boglight has swallowed my best wagon route.", "The route is open again. Here is your fee."),
    side_quest!("mira_lantern_ale", 7, "Mira's Lantern Ale", "Mira Lantern", VillagerJob::Innkeeper, T,
        "Bring Mira Lantern an emberbark iron bar for her new lantern frames.", SideQuestTask::Deliver { item: BAR, amount: 1 }, 16, COINS, 16,
        "The inn needs new lantern frames.", "Now the whole street glows. Take this for the delivery."),
    side_quest!("rurik_smoke_bellows", 8, "Rurik's Smoke Bellows", "Rurik Smoke", VillagerJob::Blacksmith, T,
        "Speak with Rurik Smoke about the town forge.", SideQuestTask::Talk, 14, COINS, 14,
        "The town forge is hot but the work is slow. Ask me what I need.", "I will put this coin to good use, and you to good counsel."),
    side_quest!("sela_quiet_shrine", 8, "Sela's Quiet Shrine", "Sela Warmwell", VillagerJob::Priest, T,
        "Ask Sela Warmwell about the quiet shrine.", SideQuestTask::Talk, 12, COINS, 12,
        "The shrine has been quiet since the Warden woke.", "Quiet is not gone. Take this and keep heart."),
    side_quest!("torval_oakhand_road", 9, "Torval's Road Patrol", "Torval Oakhand", VillagerJob::Guard, T,
        "Slay the Mill Revenant at Fell Mill and tell Torval Oakhand.", SideQuestTask::SlayBoss("delve_mill_revenant"), 22, COINS, 22,
        "The mill road is not safe while the Revenant walks.", "The road is safe for carts again. Good work."),
    side_quest!("yara_fields_harvest", 9, "Yara's Late Harvest", "Yara Fields", VillagerJob::Farmer, T,
        "Bring Yara Fields an emberbark iron bar for a new sickle.", SideQuestTask::Deliver { item: BAR, amount: 1 }, 16, COINS, 16,
        "The late harvest needs a sharper sickle.", "The harvest is saved. Take this for your help."),
    side_quest!("tibor_oven_brace", 10, "Tibor's Oven Brace", "Tibor Oven", VillagerJob::Baker, T,
        "Slay the Deep Keep Gatekeeper in Deep Keep and tell Tibor Oven.", SideQuestTask::SlayBoss("delve_deep_keep_gatekeeper"), 24, COINS, 24,
        "My flour carts cannot pass Deep Keep while its gatekeeper stands.", "The flour is moving again. Have some coin for your walk."),
    side_quest!("hilde_cleaver_edge", 10, "Hilde's Cleaver Edge", "Hilde Cut", VillagerJob::Butcher, T,
        "Deliver a rune stone to Hilde Cut for a keen edge.", SideQuestTask::Deliver { item: RUNE, amount: 1 }, 15, COINS, 15,
        "My cleaver has gone dull as a spoon.", "Now it sings through the block. Take this."),
    side_quest!("dagna_cinder_forge", 11, "Dagna's Forge Trial", "Dagna Cinder", VillagerJob::Blacksmith, C,
        "Slay the First Flame Sentinel in First Flame Vault and tell Dagna Cinder.", SideQuestTask::SlayBoss("delve_first_flame_sentinel"), 26, COINS, 26,
        "The First Flame Sentinel still guards the old forge.", "The old forge is ours again. Take this, and command my hammer."),
    side_quest!("wilda_emberly_books", 11, "Wilda's Ember Ledger", "Wilda Emberly", VillagerJob::Merchant, C,
        "Speak with Wilda Emberly about the capital market.", SideQuestTask::Talk, 16, COINS, 16,
        "The capital market is waking again. Let us settle the ledger.", "All accounts balance. Take this as your share."),
    side_quest!("galra_lantern_gate", 12, "Galra's Gate Lanterns", "Galra Lantern", VillagerJob::Innkeeper, C,
        "Slay the Hollow Warden in Hollow Warden Hall and tell Galra Lantern.", SideQuestTask::SlayBoss("delve_hollow_warden"), 26, COINS, 26,
        "The hall lanterns went dark when the Hollow Warden moved in.", "Light at last! The whole capital will toast your name."),
    side_quest!("ilse_hearthstone_heart", 12, "Ilsa's Hearthstone Heart", "Ilsa Hearthstone", VillagerJob::Hearthkeeper, C,
        "Ask Ilsa Hearthstone what the capital hearth needs now.", SideQuestTask::Talk, 20, RUNE, 2,
        "The capital hearth has a last request before the tale closes.", "Then the hearth is whole. Take these runes for the road ahead."),
];

pub fn side_quests_for_chapter(chapter: u8) -> Vec<&'static SideQuestDef> {
    SIDE_QUESTS
        .iter()
        .filter(|quest| quest.chapter == chapter)
        .collect()
}

pub fn side_quest(id: &str) -> Option<&'static SideQuestDef> {
    SIDE_QUESTS.iter().find(|quest| quest.id == id)
}

/// The side quest offered by a named giver at a Hearthwake place.
pub fn side_quest_for_giver(job: VillagerJob, place_id: &str) -> Option<&'static SideQuestDef> {
    SIDE_QUESTS.iter().find(|quest| {
        quest.giver_job == job && quest.giver_place.matches_place_id(place_id)
    })
}

/// True when the main story has reached the chapter that unlocks this quest.
pub fn side_quest_unlocked(quest: &SideQuestDef, chapter_reached: u8) -> bool {
    quest.chapter <= chapter_reached && quest.chapter <= CHAPTER_COUNT
}

/// First incomplete side quest this giver can offer at the current chapter.
pub fn available_side_quest(
    job: VillagerJob,
    place_id: &str,
    chapter_reached: u8,
    completed: &[String],
) -> Option<&'static SideQuestDef> {
    let quest = side_quest_for_giver(job, place_id)?;
    (side_quest_unlocked(quest, chapter_reached) && !completed.iter().any(|id| id == quest.id))
        .then_some(quest)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PostgameTrialDef {
    pub id: &'static str,
    pub title: &'static str,
    pub giver_name: &'static str,
    pub giver_job: VillagerJob,
    pub giver_place: StoryPlace,
    pub boss_id: &'static str,
    pub objective: &'static str,
    pub reward: StoryReward,
    pub repeatable: bool,
}

macro_rules! trial {
    ($id:expr, $title:expr, $name:expr, $job:expr, $place:expr, $boss:expr, $obj:expr, $coins:expr, $item:expr, $amount:expr) => {
        PostgameTrialDef {
            id: $id,
            title: $title,
            giver_name: $name,
            giver_job: $job,
            giver_place: $place,
            boss_id: $boss,
            objective: $obj,
            reward: StoryReward {
                coins: $coins,
                items: &[($item, $amount)],
            },
            repeatable: true,
        }
    };
}

/// Four repeatable postgame trials unlocked after chapter 12.
pub const POSTGAME_TRIALS: [PostgameTrialDef; 4] = [
    trial!("vigil_ashborn_crypt", "Vigil: Ashborn Crypt", "Steward of Hearthwake", VillagerJob::Ruler, C, "delve_ashborn_warden",
        "Keep the Ashborn Crypt clear for the Steward.", 30, COINS, 30),
    trial!("vigil_granary_bog", "Vigil: Granary Bog", "Lorne Cinder", VillagerJob::Guard, C, "delve_granary_boglight",
        "Clear the Granary Boglight again for the capital watch.", 32, COINS, 32),
    trial!("vigil_deep_keep", "Vigil: Deep Keep", "Jorun Wick", VillagerJob::Priest, C, "delve_deep_keep_gatekeeper",
        "Break the Deep Keep Gatekeeper once more.", 34, COINS, 34),
    trial!("vigil_tideglass_abyss", "Vigil: Tideglass Abyss", "Merek Net", VillagerJob::Fisherman, C, "delve_tideglass_abyss_walker",
        "Clear Hearthwake Abyss for the capital fishers.", 36, RUNE, 2),
];

pub fn postgame_unlocked(stage: StoryStage) -> bool {
    stage == StoryStage::Completed
}

pub fn postgame_trials() -> &'static [PostgameTrialDef] {
    &POSTGAME_TRIALS
}

pub fn postgame_briefing() -> &'static str {
    "Postgame: The Hearthwake Vigil is open. The Steward and the capital villagers offer four repeatable trials against the delve bosses. Keep the realm safe and earn coins and rune stones."
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_chapter_has_two_side_quests_from_named_villagers() {
        assert_eq!(SIDE_QUESTS.len(), 24);
        let mut ids = HashSet::new();
        let mut givers = HashSet::new();
        for chapter in 1..=CHAPTER_COUNT {
            let quests = side_quests_for_chapter(chapter);
            assert_eq!(quests.len(), 2, "chapter {chapter} needs two side quests");
            assert!(CHAPTERS.iter().any(|c| c.number == chapter));
        }
        for quest in SIDE_QUESTS {
            assert!(ids.insert(quest.id), "duplicate side quest {}", quest.id);
            assert!((1..=CHAPTER_COUNT).contains(&quest.chapter));
            assert!(!quest.title.is_empty());
            assert!(!quest.objective.is_empty());
            assert!(!quest.waiting_line.is_empty());
            assert!(!quest.completion_line.is_empty());
            assert!(quest.reward.coins > 0);
            assert!(!quest.giver_name.is_empty());
            let npc = HEARTHWAKE_NAMED_NPCS.iter().find(|npc| {
                npc.name == quest.giver_name
                    && npc.job == quest.giver_job
                    && quest.giver_place.matches_place_id(&format!("hearthwake_reach-{}", npc.place))
            });
            assert!(npc.is_some(), "giver {} ({:?}) is not a named villager", quest.giver_name, quest.giver_job);
            assert!(givers.insert((quest.giver_name, quest.giver_job, quest.giver_place as u8)));
            match quest.task {
                SideQuestTask::SlayBoss(boss) => {
                    assert!(crate::bosses::hearthwake_delve_boss(boss).is_some(), "unknown boss {boss}");
                }
                SideQuestTask::Deliver { item, amount } => {
                    assert!(!item.is_empty());
                    assert!(amount > 0);
                }
                SideQuestTask::Talk => {}
            }
        }
        assert_eq!(chapter_reached_for(StoryStage::Chapter1), 1);
        assert_eq!(chapter_reached_for(StoryStage::Completed), 12);
        let first = side_quest_for_giver(VillagerJob::Farmer, "hearthwake_reach-village").unwrap();
        assert_eq!(first.id, "village_seed_pouch");
        assert!(available_side_quest(VillagerJob::Farmer, "hearthwake_reach-village", 1, &[]).is_some());
        assert!(available_side_quest(VillagerJob::Farmer, "hearthwake_reach-village", 1, &[first.id.to_string()]).is_none());
        assert!(available_side_quest(VillagerJob::Farmer, "hearthwake_reach-village", 0, &[]).is_none());
    }

    fn chapter_reached_for(stage: StoryStage) -> u8 {
        match stage {
            StoryStage::NotStarted => 0,
            StoryStage::Completed => CHAPTER_COUNT,
            _ => stage.chapter().map(|c| c.number).unwrap_or(0),
        }
    }

    #[test]
    fn postgame_trials_unlock_after_chapter_twelve() {
        assert!(!POSTGAME_TRIALS.is_empty());
        assert!(!postgame_unlocked(StoryStage::Chapter12));
        assert!(postgame_unlocked(StoryStage::Completed));
        assert!(postgame_briefing().contains("Vigil"));
        let mut ids = HashSet::new();
        for trial in POSTGAME_TRIALS {
            assert!(ids.insert(trial.id));
            assert!(trial.repeatable);
            assert!(trial.reward.coins > 0);
            assert!(crate::bosses::hearthwake_delve_boss(trial.boss_id).is_some(), "unknown trial boss {}", trial.boss_id);
            assert!(trial.giver_place == StoryPlace::Capital);
            let npc = HEARTHWAKE_NAMED_NPCS.iter().find(|npc| {
                npc.name == trial.giver_name
                    && npc.job == trial.giver_job
                    && trial.giver_place.matches_place_id(&format!("hearthwake_reach-{}", npc.place))
            });
            assert!(npc.is_some(), "trial giver {} is not in the capital", trial.giver_name);
        }
    }
}
