//! Party registry: invite, accept, leave, kick, leader change, invite codes,
//! world sharing and the 8 player size limit.
//!
//! The registry is plain data. The server keeps one copy as a resource and
//! saves it with the world save file.

use crate::social::friends::PlayerRef;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

/// A party holds at most this many players.
pub const MAX_PARTY_SIZE: usize = 8;
/// Length of the typed invite code.
pub const PARTY_CODE_LEN: usize = 6;
/// Unambiguous characters used in invite codes.
pub const PARTY_CODE_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

pub type PartyId = u64;

/// One member of a party.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartyMember {
    pub uuid: Uuid,
    pub name: String,
}

impl PartyMember {
    pub fn from_player(p: &PlayerRef) -> Self {
        Self {
            uuid: p.uuid,
            name: p.name.clone(),
        }
    }

    pub fn to_player_ref(&self) -> PlayerRef {
        PlayerRef::new(self.uuid, self.name.clone())
    }
}

/// A party with its leader, members and world.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Party {
    pub id: PartyId,
    pub code: String,
    pub leader: Uuid,
    pub members: Vec<PartyMember>,
    pub world: String,
}

impl Party {
    pub fn is_leader(&self, uuid: Uuid) -> bool {
        self.leader == uuid
    }

    pub fn is_member(&self, uuid: Uuid) -> bool {
        self.members.iter().any(|m| m.uuid == uuid)
    }

    pub fn member(&self, uuid: Uuid) -> Option<&PartyMember> {
        self.members.iter().find(|m| m.uuid == uuid)
    }

    pub fn len(&self) -> usize {
        self.members.len()
    }

    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }

    pub fn is_full(&self) -> bool {
        self.members.len() >= MAX_PARTY_SIZE
    }

    pub fn leader_name(&self) -> Option<&str> {
        self.member(self.leader).map(|m| m.name.as_str())
    }

    fn push_member(&mut self, member: PartyMember) -> Result<(), PartyError> {
        if self.is_member(member.uuid) {
            return Err(PartyError::AlreadyMember);
        }
        if self.is_full() {
            return Err(PartyError::Full);
        }
        self.members.push(member);
        Ok(())
    }
}

/// A pending party invitation for one player.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingPartyInvite {
    pub party_id: PartyId,
    pub from: PlayerRef,
    pub world: String,
}

/// Result of leaving a party.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PartyLeave {
    /// The last member left; the party is gone.
    Disbanded {
        party_id: PartyId,
        former_members: Vec<PlayerRef>,
    },
    /// Other members remain.
    Left {
        party: Party,
        /// Set when the old leader left and a new leader was chosen.
        new_leader: Option<Uuid>,
    },
}

/// Why a party action was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartyError {
    Full,
    AlreadyMember,
    NotMember,
    NotLeader,
    NotFound,
    SelfInvite,
    NoInvite,
    InvalidCode,
    WrongWorld,
}

impl PartyError {
    pub fn message(self) -> &'static str {
        match self {
            Self::Full => "The party is full (8 players at most).",
            Self::AlreadyMember => "You are already in that party.",
            Self::NotMember => "That player is not in your party.",
            Self::NotLeader => "Only the party leader can do that.",
            Self::NotFound => "That party no longer exists.",
            Self::SelfInvite => "You cannot invite yourself.",
            Self::NoInvite => "You have no party invite.",
            Self::InvalidCode => "That party code is not valid.",
            Self::WrongWorld => "You are not in the same world as that party.",
        }
    }
}

/// Deterministic 6 character invite code for a party id.
pub fn invite_code(party_id: PartyId) -> String {
    let mut n = party_id
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(0x517C_C1B7_2722_0A95);
    let mut code = String::with_capacity(PARTY_CODE_LEN);
    for _ in 0..PARTY_CODE_LEN {
        let idx = (n & 31) as usize;
        code.push(PARTY_CODE_ALPHABET[idx] as char);
        n = n.rotate_right(7) ^ (n >> 11);
    }
    code
}

/// Clean a typed invite code. Returns `None` when it cannot be a party code.
pub fn normalize_code(input: &str) -> Option<String> {
    let cleaned: String = input
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if cleaned.len() != PARTY_CODE_LEN {
        return None;
    }
    if cleaned
        .bytes()
        .all(|b| PARTY_CODE_ALPHABET.contains(&b))
    {
        Some(cleaned)
    } else {
        None
    }
}

/// Party state saved with the world save file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PartyRegistry {
    parties: BTreeMap<PartyId, Party>,
    invites: BTreeMap<Uuid, PendingPartyInvite>,
    next_id: PartyId,
}

impl PartyRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn parties(&self) -> impl Iterator<Item = &Party> {
        self.parties.values()
    }

    pub fn party(&self, id: PartyId) -> Option<&Party> {
        self.parties.get(&id)
    }

    pub fn party_of(&self, uuid: Uuid) -> Option<&Party> {
        self.parties.values().find(|p| p.is_member(uuid))
    }

    pub fn party_of_id(&self, uuid: Uuid) -> Option<PartyId> {
        self.party_of(uuid).map(|p| p.id)
    }

    pub fn party_by_code(&self, code: &str) -> Option<&Party> {
        let code = normalize_code(code)?;
        self.parties.values().find(|p| p.code == code)
    }

    pub fn pending_invite(&self, uuid: Uuid) -> Option<&PendingPartyInvite> {
        self.invites.get(&uuid)
    }

    pub fn invite_count(&self) -> usize {
        self.invites.len()
    }

    /// Start a party with `leader` as the first member.
    pub fn create(&mut self, leader: PlayerRef, world: impl Into<String>) -> Party {
        self.next_id = self.next_id.saturating_add(1).max(1);
        let id = self.next_id;
        let party = Party {
            id,
            code: invite_code(id),
            leader: leader.uuid,
            members: vec![PartyMember::from_player(&leader)],
            world: world.into(),
        };
        self.parties.insert(id, party.clone());
        party
    }

    /// Invite `target` to the inviter's party (which is created when the
    /// inviter has no party yet). The inviter's current world is stored.
    pub fn invite(
        &mut self,
        inviter: PlayerRef,
        target: Uuid,
        world: &str,
    ) -> Result<PartyId, PartyError> {
        if inviter.uuid == target {
            return Err(PartyError::SelfInvite);
        }
        let party_id = match self.party_of_id(inviter.uuid) {
            Some(id) => id,
            None => self.create(inviter.clone(), world).id,
        };
        let party = self.parties.get(&party_id).ok_or(PartyError::NotFound)?;
        if party.is_member(target) {
            return Err(PartyError::AlreadyMember);
        }
        if party.is_full() {
            return Err(PartyError::Full);
        }
        self.invites.insert(
            target,
            PendingPartyInvite {
                party_id,
                from: inviter,
                world: party.world.clone(),
            },
        );
        Ok(party_id)
    }

    /// Accept the pending invite. The player must be in the party's world.
    pub fn accept_invite(
        &mut self,
        member: PlayerRef,
        world: &str,
    ) -> Result<Party, PartyError> {
        let invite = self.invites.get(&member.uuid).cloned().ok_or(PartyError::NoInvite)?;
        if invite.world != world {
            return Err(PartyError::WrongWorld);
        }
        let Some(party) = self.parties.get(&invite.party_id) else {
            self.invites.remove(&member.uuid);
            return Err(PartyError::NotFound);
        };
        if party.world != world {
            return Err(PartyError::WrongWorld);
        }
        if party.is_member(member.uuid) {
            self.invites.remove(&member.uuid);
            return Err(PartyError::AlreadyMember);
        }
        if party.is_full() {
            return Err(PartyError::Full);
        }
        // Joining a party leaves the old one first.
        if self.party_of(member.uuid).is_some() {
            self.leave(member.uuid);
        }
        self.invites.remove(&member.uuid);
        let party = self.parties.get_mut(&invite.party_id).ok_or(PartyError::NotFound)?;
        party.push_member(PartyMember::from_player(&member))?;
        Ok(party.clone())
    }

    pub fn decline_invite(&mut self, uuid: Uuid) -> bool {
        self.invites.remove(&uuid).is_some()
    }

    /// Join a party by its typed invite code.
    pub fn join_by_code(
        &mut self,
        code: &str,
        member: PlayerRef,
        world: &str,
    ) -> Result<Party, PartyError> {
        let code = normalize_code(code).ok_or(PartyError::InvalidCode)?;
        let Some(party_id) = self.parties.values().find(|p| p.code == code).map(|p| p.id) else {
            return Err(PartyError::NotFound);
        };
        let party = self.parties.get(&party_id).ok_or(PartyError::NotFound)?;
        if party.is_member(member.uuid) {
            return Err(PartyError::AlreadyMember);
        }
        if party.world != world {
            return Err(PartyError::WrongWorld);
        }
        if party.is_full() {
            return Err(PartyError::Full);
        }
        if self.party_of(member.uuid).is_some() {
            self.leave(member.uuid);
        }
        let party = self.parties.get_mut(&party_id).ok_or(PartyError::NotFound)?;
        party.push_member(PartyMember::from_player(&member))?;
        Ok(party.clone())
    }

    /// Leave the current party. The leader's role passes to the next member;
    /// the party disbands when the last member leaves.
    pub fn leave(&mut self, uuid: Uuid) -> Option<PartyLeave> {
        let party_id = self.party_of_id(uuid)?;
        let party = self.parties.get_mut(&party_id)?;
        let before: Vec<PlayerRef> = party.members.iter().map(PartyMember::to_player_ref).collect();
        party.members.retain(|m| m.uuid != uuid);
        if party.members.is_empty() {
            self.parties.remove(&party_id);
            self.invites.retain(|_, inv| inv.party_id != party_id);
            return Some(PartyLeave::Disbanded {
                party_id,
                former_members: before,
            });
        }
        let mut new_leader = None;
        if party.leader == uuid {
            party.leader = party.members[0].uuid;
            new_leader = Some(party.leader);
        }
        Some(PartyLeave::Left {
            party: party.clone(),
            new_leader,
        })
    }

    /// Remove a member. Only the leader can kick, and not themselves.
    pub fn kick(&mut self, actor: Uuid, target: Uuid) -> Result<(Party, PlayerRef), PartyError> {
        let Some(party) = self.party_of(actor).cloned() else {
            return Err(PartyError::NotFound);
        };
        if !party.is_leader(actor) {
            return Err(PartyError::NotLeader);
        }
        if actor == target {
            return Err(PartyError::SelfInvite);
        }
        let Some(kicked) = party.member(target).cloned() else {
            return Err(PartyError::NotMember);
        };
        self.leave(target);
        let Some(party) = self.party_of(actor).cloned() else {
            return Err(PartyError::NotFound);
        };
        Ok((party, kicked.to_player_ref()))
    }

    /// Make another member the party leader.
    pub fn promote(&mut self, actor: Uuid, target: Uuid) -> Result<Party, PartyError> {
        let Some(party) = self.parties.values_mut().find(|p| p.is_member(actor)) else {
            return Err(PartyError::NotFound);
        };
        if !party.is_leader(actor) {
            return Err(PartyError::NotLeader);
        }
        if !party.is_member(target) {
            return Err(PartyError::NotMember);
        }
        party.leader = target;
        Ok(party.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(n: u8) -> PlayerRef {
        PlayerRef::new(Uuid::from_u128(n as u128), format!("Player{n}"))
    }

    #[test]
    fn invite_accept_creates_party_and_invite_code_works() {
        let mut reg = PartyRegistry::new();
        let leader = player(1);
        let target = player(2);
        let party_id = reg.invite(leader.clone(), target.uuid, "Overworld").unwrap();
        let invite = reg.pending_invite(target.uuid).unwrap().clone();
        assert_eq!(invite.from.uuid, leader.uuid);
        let party = reg.accept_invite(target.clone(), "Overworld").unwrap();
        assert_eq!(party.id, party_id);
        assert_eq!(party.len(), 2);
        assert!(party.is_leader(leader.uuid));
        assert!(reg.pending_invite(target.uuid).is_none());
        assert_eq!(party.code.len(), PARTY_CODE_LEN);

        let code = party.code.clone();
        let joined = reg.join_by_code(&code.to_lowercase(), player(3), "Overworld").unwrap();
        assert_eq!(joined.len(), 3);
        let spaced = format!("{} {}", &code[..3], &code[3..]);
        assert!(reg.join_by_code(&spaced, player(4), "Overworld").is_ok());
        assert_eq!(reg.join_by_code("NOPE", player(5), "Overworld"), Err(PartyError::InvalidCode));
    }

    #[test]
    fn party_size_is_limited_to_eight() {
        let mut reg = PartyRegistry::new();
        let leader = player(1);
        reg.create(leader.clone(), "Overworld");
        for n in 2..=MAX_PARTY_SIZE as u8 {
            let code = reg.party_of(leader.uuid).unwrap().code.clone();
            reg.join_by_code(&code, player(n), "Overworld").unwrap();
        }
        let party = reg.party_of(leader.uuid).unwrap();
        assert_eq!(party.len(), MAX_PARTY_SIZE);
        assert!(party.is_full());
        let code = party.code.clone();
        assert_eq!(
            reg.join_by_code(&code, player(50), "Overworld"),
            Err(PartyError::Full)
        );
        assert_eq!(
            reg.invite(player(2), player(51).uuid, "Overworld"),
            Err(PartyError::Full)
        );
        // An invite created before the party filled is also refused.
        let mut reg2 = PartyRegistry::new();
        reg2.invite(leader.clone(), player(50).uuid, "Overworld").unwrap();
        for n in 2..=MAX_PARTY_SIZE as u8 {
            let code = reg2.party_of(leader.uuid).unwrap().code.clone();
            reg2.join_by_code(&code, player(n), "Overworld").unwrap();
        }
        assert_eq!(
            reg2.accept_invite(player(50), "Overworld"),
            Err(PartyError::Full)
        );
    }

    #[test]
    fn leader_can_kick_and_promote_but_members_cannot() {
        let mut reg = PartyRegistry::new();
        let leader = player(1);
        let member = player(2);
        let other = player(3);
        reg.invite(leader.clone(), member.uuid, "Overworld").unwrap();
        reg.accept_invite(member.clone(), "Overworld").unwrap();
        let code = reg.party_of(leader.uuid).unwrap().code.clone();
        reg.join_by_code(&code, other.clone(), "Overworld").unwrap();

        assert_eq!(reg.kick(member.uuid, other.uuid), Err(PartyError::NotLeader));
        assert_eq!(reg.promote(member.uuid, other.uuid), Err(PartyError::NotLeader));
        let (party, kicked) = reg.kick(leader.uuid, other.uuid).unwrap();
        assert_eq!(kicked.uuid, other.uuid);
        assert_eq!(party.len(), 2);
        assert!(reg.party_of(other.uuid).is_none());

        let party = reg.promote(leader.uuid, member.uuid).unwrap();
        assert!(party.is_leader(member.uuid));
        assert!(!party.is_leader(leader.uuid));
        assert_eq!(
            reg.promote(leader.uuid, leader.uuid),
            Err(PartyError::NotLeader)
        );
        assert_eq!(
            reg.kick(member.uuid, member.uuid),
            Err(PartyError::SelfInvite)
        );
    }

    #[test]
    fn leader_leaving_promotes_next_member_and_last_leave_disbands() {
        let mut reg = PartyRegistry::new();
        let leader = player(1);
        let member = player(2);
        reg.invite(leader.clone(), member.uuid, "Overworld").unwrap();
        reg.accept_invite(member.clone(), "Overworld").unwrap();

        match reg.leave(leader.uuid) {
            Some(PartyLeave::Left { party, new_leader }) => {
                assert_eq!(new_leader, Some(member.uuid));
                assert_eq!(party.leader, member.uuid);
                assert_eq!(party.len(), 1);
            }
            other => panic!("unexpected leave result: {other:?}"),
        }
        match reg.leave(member.uuid) {
            Some(PartyLeave::Disbanded { former_members, .. }) => {
                assert_eq!(former_members.len(), 1);
                assert_eq!(former_members[0].uuid, member.uuid);
            }
            other => panic!("unexpected leave result: {other:?}"),
        }
        assert!(reg.parties().next().is_none());
        assert!(reg.leave(member.uuid).is_none());
    }

    #[test]
    fn invite_requires_same_world_and_can_be_declined() {
        let mut reg = PartyRegistry::new();
        let leader = player(1);
        let target = player(2);
        reg.invite(leader.clone(), target.uuid, "Overworld").unwrap();
        assert_eq!(
            reg.accept_invite(target.clone(), "OtherWorld"),
            Err(PartyError::WrongWorld)
        );
        assert!(reg.decline_invite(target.uuid));
        assert_eq!(
            reg.accept_invite(target, "Overworld"),
            Err(PartyError::NoInvite)
        );
        reg.invite(leader.clone(), target.uuid, "Overworld").unwrap();
        let _ = reg.accept_invite(target, "Overworld");
        assert_eq!(
            reg.invite(leader.clone(), target.uuid, "Overworld"),
            Err(PartyError::AlreadyMember)
        );
        assert_eq!(
            reg.invite(leader.clone(), leader.uuid, "Overworld"),
            Err(PartyError::SelfInvite)
        );
    }

    #[test]
    fn joining_another_party_leaves_the_old_one() {
        let mut reg = PartyRegistry::new();
        let a = player(1);
        let b = player(2);
        let c = player(3);
        reg.invite(a.clone(), b.uuid, "Overworld").unwrap();
        reg.accept_invite(b.clone(), "Overworld").unwrap();
        reg.invite(c.clone(), b.uuid, "Overworld").unwrap();
        let party = reg.accept_invite(b.clone(), "Overworld").unwrap();
        assert_eq!(party.leader, c.uuid);
        assert!(party.is_member(b.uuid));
        assert!(reg.party_of(a.uuid).is_none());
    }

    #[test]
    fn invite_codes_are_distinct_for_small_ids_and_normalize_input() {
        let mut seen = std::collections::BTreeSet::new();
        for id in 1..=200 {
            let code = invite_code(id);
            assert_eq!(code.len(), PARTY_CODE_LEN);
            assert_eq!(normalize_code(&code).as_deref(), Some(code.as_str()));
            assert!(seen.insert(code), "duplicate invite code for id {id}");
        }
        assert_eq!(normalize_code("abc"), None);
        assert_eq!(normalize_code("OOOOOO"), None); // O is not in the alphabet
    }

    #[test]
    fn registry_round_trips_through_save_data() {
        let mut reg = PartyRegistry::new();
        let leader = player(1);
        let member = player(2);
        reg.invite(leader.clone(), member.uuid, "Overworld").unwrap();
        reg.accept_invite(member.clone(), "Overworld").unwrap();
        reg.invite(member.clone(), player(3).uuid, "Overworld").unwrap();
        let before: Vec<_> = reg.parties().cloned().collect();

        let json = serde_json::to_string(&reg).unwrap();
        let mut loaded: PartyRegistry = serde_json::from_str(&json).unwrap();
        let after: Vec<_> = loaded.parties().cloned().collect();
        assert_eq!(before, after);
        assert_eq!(loaded.invite_count(), 1);
        // New parties after reload do not reuse an old id or code.
        let fresh = loaded.create(player(9), "Overworld");
        assert!(fresh.id > after[0].id);
    }
}
