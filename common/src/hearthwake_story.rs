//! The Hearthwake Reach story: a twelve-chapter quest chain.
//!
//! The chain starts in Hearthwake Village and follows the Ember Shard arc
//! through the town and capital to Ashen Ridge. Every chapter names a giver
//! NPC, a clear objective, a reward and the next step. Progress is a small
//! serializable state machine shared by the server and the headless tests.

use crate::villagers::VillagerJob;
use serde::{Deserialize, Serialize};

pub const HEARTHWAKE_CHAPTER: &str = "Hearthwake Reach";
pub const EMBER_SHARD_QUEST: &str = "The Ember Shard";
pub const CAPITAL_RULER_TITLE: &str = "Steward of Hearthwake";
pub const REALM_BOSS: &str = "Ashen Warden";
pub const CHAPTER_COUNT: u8 = 12;

/// Settlement where a chapter giver stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StoryPlace {
    Village,
    Town,
    Capital,
}

impl StoryPlace {
    pub fn id(self) -> &'static str {
        match self {
            Self::Village => "village",
            Self::Town => "town",
            Self::Capital => "capital",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Village => "Hearthwake Village",
            Self::Town => "Hearthwake Town",
            Self::Capital => "Hearthwake Capital",
        }
    }

    /// Match a villager place id such as `hearthwake_reach-village`.
    pub fn matches_place_id(self, place_id: &str) -> bool {
        place_id.ends_with(&format!("-{}", self.id()))
    }
}

/// Why a chapter can be completed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoryTask {
    /// Speak with the chapter giver.
    Talk,
    /// Slay a named realm boss and return through the chapter event.
    SlayBoss(&'static str),
    /// Slay a named realm boss, take its unique drop, and bring it to the giver.
    SlayBossWithItem {
        boss_id: &'static str,
        item: &'static str,
    },
}

/// What the giver hands over on chapter completion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoryReward {
    pub coins: u64,
    pub items: &'static [(&'static str, u32)],
}

impl StoryReward {
    pub fn is_empty(&self) -> bool { self.coins == 0 && self.items.is_empty() }
}

/// One chapter of the twelve-chapter Hearthwake story.
#[derive(Clone, Copy, Debug)]
pub struct ChapterDef {
    pub number: u8,
    pub id: &'static str,
    pub title: &'static str,
    pub giver_job: VillagerJob,
    pub giver_place: StoryPlace,
    pub giver_name: &'static str,
    pub objective: &'static str,
    pub task: StoryTask,
    pub reward: StoryReward,
    pub next_step: &'static str,
    /// What the giver says when the chapter objective is met.
    pub completion_line: &'static str,
    /// What the giver says while the objective is still open.
    pub waiting_line: &'static str,
}

macro_rules! reward {
    ($coins:expr, $items:expr) => {
        StoryReward {
            coins: $coins,
            items: $items,
        }
    };
}

const COINS: &str = "common.items.utility.coins";
const BAR: &str = "common.items.realm.bars.hearthwake_emberbark_iron_bar";
const RUNE: &str = "common.items.realm_portals.rune_stone";

pub const CHAPTERS: [ChapterDef; 12] = [
    ChapterDef {
        number: 1,
        id: "cold_hearth",
        title: "A Cold Hearth",
        giver_job: VillagerJob::Hearthkeeper,
        giver_place: StoryPlace::Village,
        giver_name: "the Hearthkeeper",
        objective: "Speak with the Hearthkeeper in Hearthwake Village.",
        task: StoryTask::Talk,
        reward: reward!(20, &[(COINS, 20)]),
        next_step: "Take the ember road to Hearthwake Capital and report to the Steward.",
        completion_line: "You came through the gate! The hearths went cold when the Ashen Warden woke. Take this coin and go to the Steward in Hearthwake Capital. The Ember Shard is the key to all of it.",
        waiting_line: "Hearthwake Village is the first hearth of the realm. The Hearthkeeper has work for you.",
    },
    ChapterDef {
        number: 2,
        id: "stewards_summons",
        title: "The Steward's Summons",
        giver_job: VillagerJob::Ruler,
        giver_place: StoryPlace::Capital,
        giver_name: "the Steward of Hearthwake",
        objective: "Report to the Steward in Hearthwake Capital.",
        task: StoryTask::Talk,
        reward: reward!(30, &[(COINS, 30)]),
        next_step: "Find the town merchant in Hearthwake Town and ask for the rune map.",
        completion_line: "So the village hearth sent you. Good. The Ember Shard was broken into rune-bound pieces, and our merchant in Hearthwake Town holds the map to them. Take this and go south.",
        waiting_line: "I am the Steward of Hearthwake. The first hearth called for you; answer it.",
    },
    ChapterDef {
        number: 3,
        id: "rune_map",
        title: "The Rune Map",
        giver_job: VillagerJob::Merchant,
        giver_place: StoryPlace::Town,
        giver_name: "the town merchant",
        objective: "Buy the rune map from the merchant in Hearthwake Town.",
        task: StoryTask::Talk,
        reward: reward!(15, &[(RUNE, 2)]),
        next_step: "Take the rune map and rune stones to the blacksmith in Hearthwake Village.",
        completion_line: "The Steward sent word. Here is the rune map: the portal frame is cut from emberbark iron and set with a rune stone. I can spare two rune stones. Take them to the village blacksmith.",
        waiting_line: "The Steward says you are buying a map? Ask me about the rune map.",
    },
    ChapterDef {
        number: 4,
        id: "frame_of_emberbark",
        title: "Frame of Emberbark",
        giver_job: VillagerJob::Blacksmith,
        giver_place: StoryPlace::Village,
        giver_name: "the village blacksmith",
        objective: "Ask the blacksmith in Hearthwake Village how to forge the portal frame.",
        task: StoryTask::Talk,
        reward: reward!(0, &[(BAR, 2)]),
        next_step: "Forge Hearthwake frame blocks, place a complete door frame, then see the village priest.",
        completion_line: "The map is good. Smelt emberbark iron into frame blocks at a forge, then place them in a door shape. Here are two bars to start you. Do not light the frame without the priest's blessing.",
        waiting_line: "Bring me word from the town merchant. I will show you the emberbark frame.",
    },
    ChapterDef {
        number: 5,
        id: "rite_of_the_frame",
        title: "Rite of the Frame",
        giver_job: VillagerJob::Priest,
        giver_place: StoryPlace::Village,
        giver_name: "the village priest",
        objective: "Receive the priest's blessing for a player-built Hearthwake portal frame.",
        task: StoryTask::Talk,
        reward: reward!(35, &[(RUNE, 2)]),
        next_step: "Take the blessed rune stones to the Steward in Hearthwake Capital.",
        completion_line: "Build the frame from emberbark blocks and set a rune stone at its heart. A ritual of ember and rune opens the way to Hearthwake Reach. Take these rune stones; the fire will know your hand.",
        waiting_line: "The frame must be blessed before it can answer the Ember Shard. Bring me a quiet heart.",
    },
    ChapterDef {
        number: 6,
        id: "ember_shard_lead",
        title: "The Ember Shard Lead",
        giver_job: VillagerJob::Ruler,
        giver_place: StoryPlace::Capital,
        giver_name: "the Steward of Hearthwake",
        objective: "Receive the Steward's charge to recover the Ember Shard.",
        task: StoryTask::Talk,
        reward: reward!(40, &[(BAR, 1)]),
        next_step: "Hunt the Kiln-Wraith in the Hearthwake wilds south of the capital.",
        completion_line: "The frame is ready and the priest has blessed it. The Ember Shard's first ember was swallowed by the Kiln-Wraith in the wilds. Slay it, then bring the ember back to me.",
        waiting_line: "The Steward is waiting for word from the village.",
    },
    ChapterDef {
        number: 7,
        id: "kiln_wraith",
        title: "Smoke in the Wilds",
        giver_job: VillagerJob::Guard,
        giver_place: StoryPlace::Town,
        giver_name: "the town guard captain",
        objective: "Slay the Kiln-Wraith in Hearthwake wilds and report to the town guard.",
        task: StoryTask::SlayBoss("kiln_wraith"),
        reward: reward!(50, &[(BAR, 2)]),
        next_step: "Bring the recovered ember to the innkeeper in Hearthwake Town.",
        completion_line: "The smoke over the wilds has cleared. The Kiln-Wraith is dead, and the first ember of the Shard is back in Hearthwake hands. Take these bars and rest at the inn.",
        waiting_line: "The Kiln-Wraith still burns in the wilds. Slay it before you report back.",
    },
    ChapterDef {
        number: 8,
        id: "hearthside_clue",
        title: "Heathside Clue",
        giver_job: VillagerJob::Innkeeper,
        giver_place: StoryPlace::Town,
        giver_name: "the town innkeeper",
        objective: "Ask the innkeeper in Hearthwake Town about the Ember Shard.",
        task: StoryTask::Talk,
        reward: reward!(60, &[]),
        next_step: "Take the innkeeper's clue to the village blacksmith.",
        completion_line: "Travellers spoke of a forge below the ridge where the second ember was hammered into a heart. The village blacksmith knows that forge. Here are sixty coins for the road.",
        waiting_line: "Sit by the fire. The innkeeper has a story about the Ember Shard.",
    },
    ChapterDef {
        number: 9,
        id: "tempering_the_ember",
        title: "Tempering the Ember",
        giver_job: VillagerJob::Blacksmith,
        giver_place: StoryPlace::Village,
        giver_name: "the village blacksmith",
        objective: "Ask the village blacksmith to temper the recovered ember.",
        task: StoryTask::Talk,
        reward: reward!(0, &[(BAR, 2), (RUNE, 2)]),
        next_step: "Take the tempered ember to the priest in Hearthwake Capital.",
        completion_line: "The Forge-Heart Warden keeps that old forge beneath the ridge. I tempered your ember with emberbark; it will hold against the forge-fire. Take these bars and rune stones and see the capital priest.",
        waiting_line: "Bring me the ember from the Kiln-Wraith and the innkeeper's clue.",
    },
    ChapterDef {
        number: 10,
        id: "forge_heart",
        title: "The Forge-Heart",
        giver_job: VillagerJob::Priest,
        giver_place: StoryPlace::Capital,
        giver_name: "the capital priest",
        objective: "Slay the Forge-Heart Warden in the Forge-Heart Lair and return to the capital priest.",
        task: StoryTask::SlayBoss("forge_heart_warden"),
        reward: reward!(75, &[(BAR, 3)]),
        next_step: "Carry the tempered Ember Shard to the Steward in Hearthwake Capital.",
        completion_line: "The forge-fire is quenched and the Forge-Heart Warden has fallen. The tempered Ember Shard now burns clean in your hand. Take it to the Steward; Ashen Ridge waits.",
        waiting_line: "The Forge-Heart Warden still guards the lair. Quench its fire before you return.",
    },
    ChapterDef {
        number: 11,
        id: "defender_of_hearth",
        title: "Defender of Hearth",
        giver_job: VillagerJob::Guard,
        giver_place: StoryPlace::Capital,
        giver_name: "the capital gate captain",
        objective: "Hear the gate captain's warning and prepare to defend Hearthwake from realm invaders.",
        task: StoryTask::Talk,
        reward: reward!(90, &[(RUNE, 3)]),
        next_step: "Take the final charge to the Steward and climb Ashen Ridge.",
        completion_line: "Kingdoms are marching on open realm portals. If invaders come through, stand with Hearthwake and drive them back; the realm pays coin for every site you defend. For now, the Steward has your final charge.",
        waiting_line: "The gate captain has a warning about realm invaders.",
    },
    ChapterDef {
        number: 12,
        id: "ashen_warden",
        title: "The Ashen Warden",
        giver_job: VillagerJob::Ruler,
        giver_place: StoryPlace::Capital,
        giver_name: "the Steward of Hearthwake",
        objective: "Slay the Ashen Warden on Ashen Ridge and carry its heart to the Steward in Hearthwake Capital.",
        task: StoryTask::SlayBossWithItem {
            boss_id: "ashen_warden",
            item: "common.items.boss_drops.ashen_warden_heart",
        },
        reward: reward!(200, &[(BAR, 4)]),
        next_step: "Return to Hearthwake Capital, show the Ashen Warden's Heart to the Steward and claim the title Warden-slayer.",
        completion_line: "You carry the Ashen Warden's Heart! Embers rise from the First Flame Vault and the fires of Hearthwake Reach burn bright again. You are Warden-slayer, and every hearth in the realm is open to you.",
        waiting_line: "The Ashen Warden waits in the First Flame Vault on Ashen Ridge. End it and bring its heart to me.",
    },
];

pub fn chapter_def(number: u8) -> Option<&'static ChapterDef> {
    CHAPTERS.get(number.saturating_sub(1) as usize)
}

/// Steps of the story in the order a player reaches them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StoryStage {
    /// The player has not stepped through a realm portal yet.
    #[default]
    NotStarted,
    Chapter1,
    Chapter2,
    Chapter3,
    Chapter4,
    Chapter5,
    Chapter6,
    Chapter7,
    Chapter8,
    Chapter9,
    Chapter10,
    Chapter11,
    Chapter12,
    /// All twelve chapters are complete.
    Completed,
}

impl StoryStage {
    pub const CHAIN: [Self; 14] = [
        Self::NotStarted,
        Self::Chapter1,
        Self::Chapter2,
        Self::Chapter3,
        Self::Chapter4,
        Self::Chapter5,
        Self::Chapter6,
        Self::Chapter7,
        Self::Chapter8,
        Self::Chapter9,
        Self::Chapter10,
        Self::Chapter11,
        Self::Chapter12,
        Self::Completed,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::NotStarted => "not_started",
            Self::Chapter1 => "cold_hearth",
            Self::Chapter2 => "stewards_summons",
            Self::Chapter3 => "rune_map",
            Self::Chapter4 => "frame_of_emberbark",
            Self::Chapter5 => "rite_of_the_frame",
            Self::Chapter6 => "ember_shard_lead",
            Self::Chapter7 => "kiln_wraith",
            Self::Chapter8 => "hearthside_clue",
            Self::Chapter9 => "tempering_the_ember",
            Self::Chapter10 => "forge_heart",
            Self::Chapter11 => "defender_of_hearth",
            Self::Chapter12 => "ashen_warden",
            Self::Completed => "completed",
        }
    }

    /// Chapter number from 0 (not started) through 12, or 13 when complete.
    pub fn index(self) -> u8 {
        match self {
            Self::NotStarted => 0,
            Self::Chapter1 => 1,
            Self::Chapter2 => 2,
            Self::Chapter3 => 3,
            Self::Chapter4 => 4,
            Self::Chapter5 => 5,
            Self::Chapter6 => 6,
            Self::Chapter7 => 7,
            Self::Chapter8 => 8,
            Self::Chapter9 => 9,
            Self::Chapter10 => 10,
            Self::Chapter11 => 11,
            Self::Chapter12 => 12,
            Self::Completed => CHAPTER_COUNT + 1,
        }
    }

    pub fn from_index(index: u8) -> Self {
        match index {
            0 => Self::NotStarted,
            1 => Self::Chapter1,
            2 => Self::Chapter2,
            3 => Self::Chapter3,
            4 => Self::Chapter4,
            5 => Self::Chapter5,
            6 => Self::Chapter6,
            7 => Self::Chapter7,
            8 => Self::Chapter8,
            9 => Self::Chapter9,
            10 => Self::Chapter10,
            11 => Self::Chapter11,
            12 => Self::Chapter12,
            _ => Self::Completed,
        }
    }

    pub fn chapter(self) -> Option<&'static ChapterDef> {
        match self {
            Self::NotStarted | Self::Completed => None,
            other => chapter_def(other.index()),
        }
    }

    /// Short quest objective shown in dialogue and logs.
    pub fn objective(self) -> &'static str {
        match self {
            Self::NotStarted => "Step through a realm portal to Hearthwake Reach.",
            Self::Completed => "Story complete: Hearthwake Reach is free.",
            other => other
                .chapter()
                .map(|chapter| chapter.objective)
                .unwrap_or("Explore Hearthwake Reach."),
        }
    }

    /// Current reward line for the HUD and dialogue.
    pub fn reward(self) -> StoryReward {
        self.chapter()
            .map(|chapter| chapter.reward)
            .unwrap_or(StoryReward {
                coins: 0,
                items: &[],
            })
    }

    /// What the player should do after finishing this chapter.
    pub fn next_step(self) -> &'static str {
        match self {
            Self::NotStarted => "Enter Hearthwake Reach and find Hearthwake Village.",
            Self::Completed => "All twelve chapters are complete. The realm is open to you.",
            other => other
                .chapter()
                .map(|chapter| chapter.next_step)
                .unwrap_or("Explore Hearthwake Reach."),
        }
    }

    pub fn next(self) -> Self {
        let next = self.index().saturating_add(1);
        if next > CHAPTER_COUNT {
            Self::Completed
        } else {
            Self::from_index(next)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorySpeaker {
    Realm,
    Villager,
    Ruler,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoryLine {
    pub speaker: StorySpeaker,
    pub text: &'static str,
}

/// Line shown when the player first steps through the portal into Hearthwake.
pub const ARRIVAL_LINE: StoryLine = StoryLine {
    speaker: StorySpeaker::Realm,
    text: "The air smells of woodsmoke and warm rain. This is Hearthwake Reach, and its hearths \
have gone cold since the Ashen Warden woke. Find Hearthwake Village and speak with the Hearthkeeper.",
};

/// Line shown when the Ashen Warden falls.
pub const COMPLETION_LINE: StoryLine = StoryLine {
    speaker: StorySpeaker::Realm,
    text: "Ashen Warden falls. Embers rise from the First Flame Vault and the fires of \
Hearthwake Reach burn bright again. Return to the Steward of Hearthwake to close the tale.",
};

/// Starts the story when the player first enters Hearthwake Reach. The first
/// chapter opens in Hearthwake Village.
pub fn advance_on_portal_entry(stage: StoryStage) -> StoryStage {
    if stage == StoryStage::NotStarted {
        StoryStage::Chapter1
    } else {
        stage
    }
}

/// Complete the current chapter by talking to its giver. Chapters that need a
/// boss kill return `None` until the boss event arrives.
pub fn advance_on_talk(stage: StoryStage, job: VillagerJob, place_id: &str) -> Option<StoryStage> {
    let chapter = stage.chapter()?;
    if chapter.task != StoryTask::Talk
        || chapter.giver_job != job
        || !chapter.giver_place.matches_place_id(place_id)
    {
        return None;
    }
    Some(stage.next())
}

/// Complete the current chapter when its required boss falls.
pub fn advance_on_boss(stage: StoryStage, boss_id: &str) -> Option<StoryStage> {
    let chapter = stage.chapter()?;
    match chapter.task {
        StoryTask::SlayBoss(required) if required == boss_id => Some(stage.next()),
        _ => None,
    }
}

/// The unique boss drop the current chapter needs before the giver accepts it.
pub fn required_delivery_item(stage: StoryStage) -> Option<&'static str> {
    match stage.chapter()?.task {
        StoryTask::SlayBossWithItem { item, .. } => Some(item),
        _ => None,
    }
}

/// Complete a delivery chapter by talking to its giver while carrying the item.
pub fn advance_on_delivery(
    stage: StoryStage,
    job: VillagerJob,
    place_id: &str,
    has_item: bool,
) -> Option<StoryStage> {
    let chapter = stage.chapter()?;
    if !has_item
        || chapter.giver_job != job
        || !chapter.giver_place.matches_place_id(place_id)
    {
        return None;
    }
    match chapter.task {
        StoryTask::SlayBossWithItem { .. } => Some(stage.next()),
        _ => None,
    }
}

/// Real line spoken by a Hearthwake villager for the current stage. Kept for
/// callers that only have a generic villager.
pub fn villager_line(stage: StoryStage) -> StoryLine {
    if let Some(chapter) = stage.chapter() {
        return StoryLine {
            speaker: StorySpeaker::Villager,
            text: chapter.waiting_line,
        };
    }
    let text = match stage {
        StoryStage::NotStarted => {
            "Step through the Hearthwake portal and find our village. The Hearthkeeper is waiting."
        }
        _ => "The ash has settled and the bells are ringing! Every hearth in Hearthwake Reach is open to you, Warden-slayer.",
    };
    StoryLine {
        speaker: StorySpeaker::Villager,
        text,
    }
}

/// Real line spoken by the capital ruler for the current stage.
pub fn ruler_line(stage: StoryStage) -> StoryLine {
    if let Some(chapter) = stage.chapter() {
        return StoryLine {
            speaker: StorySpeaker::Ruler,
            text: chapter.waiting_line,
        };
    }
    let text = match stage {
        StoryStage::NotStarted => {
            "I am the Steward of Hearthwake. Cross the portal and begin at our first hearth."
        }
        _ => "Hearthwake is free because of you. Speak your name proudly, Warden-slayer.",
    };
    StoryLine {
        speaker: StorySpeaker::Ruler,
        text,
    }
}

/// Public view of a player's saved story progress.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoryProgress {
    pub stage: StoryStage,
    pub chapter_number: u8,
    pub total_chapters: u8,
    pub title: &'static str,
    pub objective: &'static str,
    pub giver: &'static str,
    pub next_step: &'static str,
}

impl StoryProgress {
    pub fn from_stage(stage: StoryStage) -> Self {
        let chapter = stage.chapter();
        Self {
            stage,
            chapter_number: stage.index().min(CHAPTER_COUNT),
            total_chapters: CHAPTER_COUNT,
            title: chapter.map(|c| c.title).unwrap_or(if stage == StoryStage::Completed {
                "Hearthwake Reach Complete"
            } else {
                "Hearthwake Reach"
            }),
            objective: stage.objective(),
            giver: chapter.map(|c| c.giver_name).unwrap_or("the realm"),
            next_step: stage.next_step(),
        }
    }

    pub fn summary(&self) -> String {
        if self.stage == StoryStage::Completed {
            format!("Story complete ({}/{}): {}.", self.total_chapters, self.total_chapters, self.title)
        } else {
            format!(
                "Chapter {} of {}: {}. Objective: {} Next: {}",
                self.chapter_number, self.total_chapters, self.title, self.objective, self.next_step
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twelve_chapters_have_givers_objectives_rewards_and_next_steps() {
        assert_eq!(CHAPTERS.len(), usize::from(CHAPTER_COUNT));
        for (i, chapter) in CHAPTERS.iter().enumerate() {
            assert_eq!(chapter.number as usize, i + 1);
            assert!(!chapter.id.is_empty());
            assert!(!chapter.title.is_empty());
            assert!(!chapter.giver_name.is_empty());
            assert!(!chapter.objective.is_empty());
            assert!(!chapter.next_step.is_empty());
            assert!(!chapter.completion_line.is_empty());
            assert!(!chapter.waiting_line.is_empty());
            assert!(!chapter.reward.is_empty(), "chapter {} reward", chapter.number);
            assert_eq!(
                chapter.giver_place.matches_place_id(&format!("hearthwake_reach-{}", chapter.giver_place.id())),
                true
            );
        }
        // The Ember Shard arc is the spine and the first giver is in the first village.
        assert_eq!(CHAPTERS[0].giver_place, StoryPlace::Village);
        assert!(CHAPTERS.iter().any(|c| c.objective.contains("Ember Shard")));
        assert!(CHAPTERS.last().unwrap().objective.contains("Ashen Warden"));
    }

    #[test]
    fn story_chain_walks_twelve_chapters_for_real_givers() {
        const DELIVERY_ITEM: &str = "common.items.boss_drops.ashen_warden_heart";
        assert_eq!(
            match CHAPTERS[11].task {
                StoryTask::SlayBossWithItem { item, .. } => item,
                _ => "",
            },
            DELIVERY_ITEM
        );
        assert!(CHAPTERS[11].objective.contains("heart"));
        let mut stage = StoryStage::NotStarted;
        stage = advance_on_portal_entry(stage);
        assert_eq!(stage, StoryStage::Chapter1);
        for chapter in CHAPTERS {
            assert_eq!(stage.chapter().map(|c| c.number), Some(chapter.number));
            let place = format!("hearthwake_reach-{}", chapter.giver_place.id());
            // A different job or place does not advance the chapter.
            assert_eq!(advance_on_talk(stage, VillagerJob::Farmer, &place), None);
            assert_eq!(
                advance_on_talk(
                    stage,
                    if chapter.giver_job == VillagerJob::Guard {
                        VillagerJob::Blacksmith
                    } else {
                        VillagerJob::Guard
                    },
                    &place,
                ),
                None
            );
            let next = match chapter.task {
                StoryTask::Talk => advance_on_talk(stage, chapter.giver_job, &place),
                StoryTask::SlayBoss(boss) => {
                    assert_eq!(advance_on_boss(stage, "not_a_boss"), None);
                    advance_on_boss(stage, boss)
                }
                StoryTask::SlayBossWithItem { boss_id, .. } => {
                    assert_eq!(required_delivery_item(stage), Some(DELIVERY_ITEM));
                    assert_eq!(advance_on_boss(stage, boss_id), None);
                    assert_eq!(
                        advance_on_delivery(stage, chapter.giver_job, &place, false),
                        None
                    );
                    advance_on_delivery(stage, chapter.giver_job, &place, true)
                }
            };
            assert_eq!(next, Some(stage.next()), "chapter {}", chapter.number);
            stage = stage.next();
        }
        assert_eq!(stage, StoryStage::Completed);
        assert_eq!(advance_on_portal_entry(StoryStage::Completed), StoryStage::Completed);
        let progress = StoryProgress::from_stage(stage);
        assert_eq!(progress.chapter_number, 12);
        assert!(progress.summary().contains("Story complete"));
        // Dialogue exists at every stage.
        for stage in StoryStage::CHAIN {
            assert!(!villager_line(stage).text.is_empty());
            assert!(!ruler_line(stage).text.is_empty());
            assert!(!stage.objective().is_empty());
            assert!(!stage.next_step().is_empty());
        }
        assert!(ARRIVAL_LINE.text.contains("Hearthwake"));
        assert!(COMPLETION_LINE.text.contains("Ashen Warden"));
    }

    #[test]
    fn story_stage_survives_json_save() {
        for stage in StoryStage::CHAIN {
            let text = serde_json::to_string(&stage).expect("serialize stage");
            let back: StoryStage = serde_json::from_str(&text).expect("deserialize stage");
            assert_eq!(back, stage);
            assert_eq!(back.id(), stage.id());
            assert_eq!(back.index(), stage.index());
        }
    }
}
