//! Party quest progress: every party member in the party's world shares one
//! progress count, and the same kill is never counted twice.
//!
//! The overworld has no single-player quest engine on this branch yet, so the
//! board runs one shared party hunt quest. Any future content quest can call
//! the same `record_kill` entry point with its own quest id and goal.

use crate::social::party::{Party, PartyId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

/// Id of the shared party hunt quest.
pub const PARTY_HUNT_QUEST_ID: &str = "party_hunt";
/// Kills needed to finish the party hunt quest.
pub const PARTY_HUNT_GOAL: u32 = 10;

/// Display name of a quest id.
pub fn quest_title(quest_id: &str) -> &str {
    match quest_id {
        PARTY_HUNT_QUEST_ID => "Party Hunt",
        other => other,
    }
}

/// Shared progress of one party quest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartyQuestState {
    pub party_id: PartyId,
    pub quest_id: String,
    pub goal: u32,
    pub progress: u32,
    /// Kill ids that were already counted, so the same kill cannot count twice.
    pub credited_kills: BTreeSet<Uuid>,
    pub completed_by: Option<String>,
    pub completed: bool,
}

impl PartyQuestState {
    pub fn percent(&self) -> u32 {
        if self.goal == 0 {
            return 100;
        }
        (self.progress.min(self.goal) * 100 / self.goal)
    }
}

/// Something the server should tell the party about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PartyQuestUpdate {
    /// Progress went up for the shared quest.
    Progress {
        party_id: PartyId,
        quest_id: String,
        progress: u32,
        goal: u32,
        member: String,
    },
    /// The quest is finished; every party member in the world sees a notice.
    Completed {
        party_id: PartyId,
        quest_id: String,
        goal: u32,
        completed_by: String,
    },
}

impl PartyQuestUpdate {
    /// Small notice text shown in chat when a party member finishes a quest.
    pub fn notice(&self) -> String {
        match self {
            Self::Completed {
                quest_id,
                goal,
                completed_by,
                ..
            } => format!(
                "{} finished {} ({}/{})",
                completed_by,
                quest_title(quest_id),
                goal,
                goal
            ),
            Self::Progress {
                quest_id,
                progress,
                goal,
                ..
            } => format!(
                "Party quest {}: {}/{}",
                quest_title(quest_id),
                progress,
                goal
            ),
        }
    }
}

/// All party quest progress, saved with the world save file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PartyQuestBoard {
    quests: BTreeMap<String, PartyQuestState>,
}

fn key(party_id: PartyId, quest_id: &str) -> String {
    format!("{party_id}:{quest_id}")
}

impl PartyQuestBoard {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ensure_quest(&mut self, party_id: PartyId, quest_id: &str, goal: u32) {
        let goal = goal.max(1);
        let state = self.quests.entry(key(party_id, quest_id)).or_insert_with(|| PartyQuestState {
            party_id,
            quest_id: quest_id.to_string(),
            goal,
            progress: 0,
            credited_kills: BTreeSet::new(),
            completed_by: None,
            completed: false,
        });
        if !state.completed && state.goal != goal {
            state.goal = goal;
        }
    }

    pub fn progress(&self, party_id: PartyId, quest_id: &str) -> Option<&PartyQuestState> {
        self.quests.get(&key(party_id, quest_id))
    }

    /// Progress a party member in `member_world` sees. Members outside the
    /// party or outside the party's world see nothing.
    pub fn progress_for_member(
        &self,
        party: &Party,
        member: Uuid,
        member_world: &str,
        quest_id: &str,
    ) -> Option<&PartyQuestState> {
        if !party.is_member(member) || party.world != member_world {
            return None;
        }
        self.progress(party.id, quest_id)
    }

    /// Count one kill for the party quest. A kill id is only counted once per
    /// party quest, so a kill reported by several events or members cannot
    /// double count. Returns `None` when the kill is ignored.
    pub fn record_kill(
        &mut self,
        party: &Party,
        killer: Uuid,
        killer_world: &str,
        kill_id: Uuid,
        killer_name: &str,
        quest_id: &str,
        goal: u32,
    ) -> Option<PartyQuestUpdate> {
        if !party.is_member(killer) {
            return None;
        }
        if party.world != killer_world {
            return None;
        }
        if kill_id.is_nil() {
            return None;
        }
        self.ensure_quest(party.id, quest_id, goal);
        let state = self.quests.get_mut(&key(party.id, quest_id))?;
        if state.completed {
            return None;
        }
        if !state.credited_kills.insert(kill_id) {
            return None;
        }
        state.progress = state.progress.saturating_add(1).min(state.goal);
        if state.progress >= state.goal {
            state.completed = true;
            state.completed_by = Some(killer_name.to_string());
            Some(PartyQuestUpdate::Completed {
                party_id: party.id,
                quest_id: quest_id.to_string(),
                goal: state.goal,
                completed_by: killer_name.to_string(),
            })
        } else {
            Some(PartyQuestUpdate::Progress {
                party_id: party.id,
                quest_id: quest_id.to_string(),
                progress: state.progress,
                goal: state.goal,
                member: killer_name.to_string(),
            })
        }
    }

    /// Drop all quest state of a disbanded party.
    pub fn remove_party(&mut self, party_id: PartyId) {
        self.quests.retain(|_, state| state.party_id != party_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::social::friends::PlayerRef;
    use crate::social::party::PartyRegistry;

    fn make_party(members: &[u8]) -> (Party, Vec<Uuid>) {
        let mut reg = PartyRegistry::new();
        let leader = PlayerRef::new(Uuid::from_u128(members[0] as u128), format!("P{}", members[0]));
        reg.create(leader, "Overworld");
        for &n in &members[1..] {
            let code = reg.party_of(Uuid::from_u128(members[0] as u128)).unwrap().code.clone();
            reg.join_by_code(
                &code,
                PlayerRef::new(Uuid::from_u128(n as u128), format!("P{n}")),
                "Overworld",
            )
            .unwrap();
        }
        let party = reg.party_of(Uuid::from_u128(members[0] as u128)).unwrap().clone();
        let uuids = members.iter().map(|&n| Uuid::from_u128(n as u128)).collect();
        (party, uuids)
    }

    #[test]
    fn party_members_in_same_world_share_progress() {
        let (party, uuids) = make_party(&[1, 2, 3]);
        let mut board = PartyQuestBoard::new();
        for i in 1..=3u128 {
            let killer = uuids[(i as usize - 1) % uuids.len()];
            let update = board
                .record_kill(
                    &party,
                    killer,
                    "Overworld",
                    Uuid::from_u128(100 + i),
                    &format!("P{}", (i as usize - 1) % uuids.len() + 1),
                    PARTY_HUNT_QUEST_ID,
                    PARTY_HUNT_GOAL,
                )
                .unwrap();
            assert!(matches!(update, PartyQuestUpdate::Progress { .. }));
            // Every member in the world sees the same shared progress.
            for &member in &uuids {
                let state = board
                    .progress_for_member(&party, member, "Overworld", PARTY_HUNT_QUEST_ID)
                    .unwrap();
                assert_eq!(state.progress, i as u32);
                assert_eq!(state.goal, PARTY_HUNT_GOAL);
                assert_eq!(state.percent(), i as u32 * 10);
            }
        }
        // A member outside the world (or outside the party) sees no progress.
        assert!(board
            .progress_for_member(&party, uuids[0], "OtherWorld", PARTY_HUNT_QUEST_ID)
            .is_none());
        assert!(board
            .progress_for_member(&party, Uuid::from_u128(999), "Overworld", PARTY_HUNT_QUEST_ID)
            .is_none());
    }

    #[test]
    fn the_same_kill_is_never_counted_twice() {
        let (party, uuids) = make_party(&[1, 2]);
        let mut board = PartyQuestBoard::new();
        let kill = Uuid::from_u128(0xDEAD_BEEF);
        assert!(board
            .record_kill(&party, uuids[0], "Overworld", kill, "P1", PARTY_HUNT_QUEST_ID, PARTY_HUNT_GOAL)
            .is_some());
        // Same kill again from the same member or a party mate: ignored.
        assert!(board
            .record_kill(&party, uuids[0], "Overworld", kill, "P1", PARTY_HUNT_QUEST_ID, PARTY_HUNT_GOAL)
            .is_none());
        assert!(board
            .record_kill(&party, uuids[1], "Overworld", kill, "P2", PARTY_HUNT_QUEST_ID, PARTY_HUNT_GOAL)
            .is_none());
        let state = board.progress(party.id, PARTY_HUNT_QUEST_ID).unwrap();
        assert_eq!(state.progress, 1);
        assert_eq!(state.credited_kills.len(), 1);
        // Nil kill ids are rejected.
        assert!(board
            .record_kill(&party, uuids[0], "Overworld", Uuid::nil(), "P1", PARTY_HUNT_QUEST_ID, PARTY_HUNT_GOAL)
            .is_none());
        assert_eq!(board.progress(party.id, PARTY_HUNT_QUEST_ID).unwrap().progress, 1);
    }

    #[test]
    fn kills_outside_the_party_or_world_are_ignored() {
        let (party, uuids) = make_party(&[1, 2]);
        let mut board = PartyQuestBoard::new();
        let stranger = Uuid::from_u128(77);
        assert!(board
            .record_kill(&party, stranger, "Overworld", Uuid::from_u128(1), "X", PARTY_HUNT_QUEST_ID, PARTY_HUNT_GOAL)
            .is_none());
        assert!(board
            .record_kill(&party, uuids[0], "OtherWorld", Uuid::from_u128(2), "P1", PARTY_HUNT_QUEST_ID, PARTY_HUNT_GOAL)
            .is_none());
        assert!(board.progress(party.id, PARTY_HUNT_QUEST_ID).is_none());
    }

    #[test]
    fn finishing_the_quest_sends_one_notice_and_stops_counting() {
        let (party, uuids) = make_party(&[1, 2]);
        let mut board = PartyQuestBoard::new();
        let mut update = None;
        for i in 0..PARTY_HUNT_GOAL {
            update = board.record_kill(
                &party,
                if i % 2 == 0 { uuids[0] } else { uuids[1] },
                "Overworld",
                Uuid::from_u128(1000 + i as u128),
                if i % 2 == 0 { "P1" } else { "P2" },
                PARTY_HUNT_QUEST_ID,
                PARTY_HUNT_GOAL,
            );
            if i + 1 < PARTY_HUNT_GOAL {
                assert!(matches!(update, Some(PartyQuestUpdate::Progress { .. })));
            }
        }
        let finished = update.unwrap();
        assert!(matches!(finished, PartyQuestUpdate::Completed { .. }));
        let notice = finished.notice();
        assert!(notice.contains("Party Hunt"));
        assert!(notice.contains("10/10"));
        assert!(notice.contains("finished"));
        let state = board.progress(party.id, PARTY_HUNT_QUEST_ID).unwrap();
        assert!(state.completed);
        assert_eq!(state.progress, PARTY_HUNT_GOAL);
        assert!(state.completed_by.is_some());

        // Extra kills after completion are ignored.
        assert!(board
            .record_kill(&party, uuids[0], "Overworld", Uuid::from_u128(5000), "P1", PARTY_HUNT_QUEST_ID, PARTY_HUNT_GOAL)
            .is_none());
    }

    #[test]
    fn board_saves_reloads_and_disbands_per_party() {
        let (party, uuids) = make_party(&[1, 2]);
        let mut board = PartyQuestBoard::new();
        board.record_kill(&party, uuids[0], "Overworld", Uuid::from_u128(1), "P1", PARTY_HUNT_QUEST_ID, 4);
        let json = serde_json::to_string(&board).unwrap();
        let mut loaded: PartyQuestBoard = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.progress(party.id, PARTY_HUNT_QUEST_ID).unwrap().progress, 1);
        // A duplicate kill from before the save is still not counted.
        assert!(loaded
            .record_kill(&party, uuids[1], "Overworld", Uuid::from_u128(1), "P2", PARTY_HUNT_QUEST_ID, 4)
            .is_none());
        loaded.remove_party(party.id);
        assert!(loaded.progress(party.id, PARTY_HUNT_QUEST_ID).is_none());
    }
}
