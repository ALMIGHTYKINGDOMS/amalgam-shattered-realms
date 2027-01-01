//! The Hearthwake Reach story chapter.
//!
//! The chapter is a small deterministic state machine shared by the server
//! and the headless tests. It starts when a player first steps through the
//! realm portal, hands out the Ember Shard quest, sends the player to meet
//! the capital ruler and ends when the Ashen Warden falls.

use serde::{Deserialize, Serialize};

pub const HEARTHWAKE_CHAPTER: &str = "Hearthwake Reach";
pub const EMBER_SHARD_QUEST: &str = "The Ember Shard";
pub const CAPITAL_RULER_TITLE: &str = "Steward of Hearthwake";
pub const REALM_BOSS: &str = "Ashen Warden";

/// Steps of the chapter in the order a player can reach them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StoryStage {
    /// The player has not stepped through a realm portal yet.
    #[default]
    NotStarted,
    /// The player stepped into Hearthwake Reach. The chapter is open.
    Arrived,
    /// A Hearthwake villager gave the Ember Shard quest.
    EmberShardQuest,
    /// The player met the Steward in Hearthwake Capital.
    MetRuler,
    /// The Ashen Warden is dead and the chapter is complete.
    Completed,
}

impl StoryStage {
    pub const CHAIN: [Self; 5] = [
        Self::NotStarted,
        Self::Arrived,
        Self::EmberShardQuest,
        Self::MetRuler,
        Self::Completed,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::NotStarted => "not_started",
            Self::Arrived => "arrived",
            Self::EmberShardQuest => "ember_shard_quest",
            Self::MetRuler => "met_ruler",
            Self::Completed => "completed",
        }
    }

    /// Short quest objective shown in dialogue and logs.
    pub fn objective(self) -> &'static str {
        match self {
            Self::NotStarted => "Step through a realm portal to Hearthwake Reach.",
            Self::Arrived => "Speak to a Hearthwake villager and accept the Ember Shard quest.",
            Self::EmberShardQuest => "Meet the Steward of Hearthwake in Hearthwake Capital.",
            Self::MetRuler => "Slay the Ashen Warden in Ashen Ridge.",
            Self::Completed => "Chapter complete: Hearthwake Reach is free.",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::NotStarted => Self::Arrived,
            Self::Arrived => Self::EmberShardQuest,
            Self::EmberShardQuest => Self::MetRuler,
            Self::MetRuler => Self::Completed,
            Self::Completed => Self::Completed,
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
have gone cold since the Ashen Warden woke.",
};

/// Line shown when the Ashen Warden falls.
pub const COMPLETION_LINE: StoryLine = StoryLine {
    speaker: StorySpeaker::Realm,
    text: "Ashen Warden falls. Embers rise from the First Flame Vault and the fires of \
Hearthwake Reach burn bright again.",
};

/// Starts the chapter when the player first enters Hearthwake Reach.
pub fn advance_on_portal_entry(stage: StoryStage) -> StoryStage {
    if stage == StoryStage::NotStarted {
        StoryStage::Arrived
    } else {
        stage
    }
}

/// Advances the chapter when a Hearthwake villager is talked to.
pub fn advance_on_villager_talk(stage: StoryStage) -> StoryStage {
    match stage {
        StoryStage::Arrived => StoryStage::EmberShardQuest,
        other => other,
    }
}

/// Advances the chapter when the capital ruler is talked to.
pub fn advance_on_ruler_talk(stage: StoryStage) -> StoryStage {
    match stage {
        StoryStage::EmberShardQuest => StoryStage::MetRuler,
        other => other,
    }
}

/// Finishes the chapter when the realm boss is defeated after the briefing.
pub fn advance_on_realm_boss(stage: StoryStage) -> StoryStage {
    match stage {
        StoryStage::MetRuler => StoryStage::Completed,
        other => other,
    }
}

/// Real line spoken by a Hearthwake villager for the current stage.
pub fn villager_line(stage: StoryStage) -> StoryLine {
    let text = match stage {
        StoryStage::NotStarted | StoryStage::Arrived => {
            "You came through the gate! Good. The Hearthwake has been restless since the Ashen \
Warden woke. I will mark the Ember Shard quest for you, friend."
        },
        StoryStage::EmberShardQuest => {
            "The Ember Shard quest is yours now. Take the north-east road to Hearthwake Capital \
and speak with the Steward. The guards there know the way."
        },
        StoryStage::MetRuler => {
            "The Steward has briefed you? Then go north to Ashen Ridge. The First Flame Vault \
beneath it holds the Ashen Warden. Bring your shard and steady hands."
        },
        StoryStage::Completed => {
            "The ash has settled and the bells are ringing! Every hearth in Hearthwake Reach is \
open to you, Warden-slayer."
        },
    };
    StoryLine {
        speaker: StorySpeaker::Villager,
        text,
    }
}

/// Real line spoken by the capital ruler for the current stage.
pub fn ruler_line(stage: StoryStage) -> StoryLine {
    let text = match stage {
        StoryStage::NotStarted | StoryStage::Arrived => {
            "I am the Steward of Hearthwake. You crossed the portal, so hear me: begin with the \
villagers. Their Ember Shard quest is the first step to saving this realm."
        },
        StoryStage::EmberShardQuest => {
            "So the villagers have given you the Ember Shard quest. Good. The Ember Shard is no \
relic for a shelf: carry its light into the First Flame Vault, cut down the Ashen Warden, \
and Hearthwake Reach will be free."
        },
        StoryStage::MetRuler => {
            "The road north leads to Ashen Ridge and the First Flame Vault. The Ashen Warden \
strikes with fire vents; keep moving, and do not let the shard fall from your pack."
        },
        StoryStage::Completed => {
            "Hearthwake Reach remembers its deliverer. Rest now. The gate to Cinderfall can \
wait for dawn."
        },
    };
    StoryLine {
        speaker: StorySpeaker::Ruler,
        text,
    }
}

/// Line for a villager talk, with the stage advanced by the talk.
pub fn villager_talk(stage: StoryStage) -> (StoryLine, StoryStage) {
    (villager_line(stage), advance_on_villager_talk(stage))
}

/// Line for a ruler talk, with the stage advanced by the talk.
pub fn ruler_talk(stage: StoryStage) -> (StoryLine, StoryStage) {
    (ruler_line(stage), advance_on_ruler_talk(stage))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quest_chain_runs_from_portal_to_realm_boss() {
        let mut stage = StoryStage::NotStarted;
        assert_eq!(stage.objective().is_empty(), false);

        // First step through the portal starts the chapter.
        let next = advance_on_portal_entry(stage);
        assert_eq!(next, StoryStage::Arrived);
        assert_eq!(advance_on_portal_entry(next), StoryStage::Arrived);

        // A villager gives the Ember Shard quest.
        let (line, next) = villager_talk(next);
        assert_eq!(next, StoryStage::EmberShardQuest);
        assert!(!line.text.is_empty());
        assert!(line.text.contains("Ember Shard quest"));

        // The capital ruler advances the briefing.
        let (line, mut next) = ruler_talk(next);
        assert_eq!(next, StoryStage::MetRuler);
        assert!(!line.text.is_empty());
        assert!(line.text.contains("Ashen Warden"));

        // Only the realm boss finishes the chapter, and only after the ruler.
        assert_eq!(advance_on_realm_boss(StoryStage::Arrived), StoryStage::Arrived);
        next = advance_on_realm_boss(next);
        stage = next;
        assert_eq!(stage, StoryStage::Completed);

        // Every stage has real dialogue for both villagers and the ruler.
        for stage in StoryStage::CHAIN {
            let villager = villager_line(stage);
            let ruler = ruler_line(stage);
            assert!(!villager.text.is_empty());
            assert!(!ruler.text.is_empty());
            assert_eq!(villager.speaker, StorySpeaker::Villager);
            assert_eq!(ruler.speaker, StorySpeaker::Ruler);
            assert!(!stage.objective().is_empty());
        }
        assert!(ARRIVAL_LINE.text.contains("Hearthwake Reach"));
        assert!(COMPLETION_LINE.text.contains("Ashen Warden"));
    }

    #[test]
    fn story_stage_survives_json_save() {
        for stage in StoryStage::CHAIN {
            let text = serde_json::to_string(&stage).expect("serialize stage");
            let back: StoryStage = serde_json::from_str(&text).expect("deserialize stage");
            assert_eq!(back, stage);
            assert_eq!(back.id(), stage.id());
        }
    }
}
