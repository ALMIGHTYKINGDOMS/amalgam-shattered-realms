//! Friends, requests, blocked and ignored players.
//!
//! `SocialProfile` is the per-player saved record. The server owns the
//! authoritative copy and saves it in the world save file; the client shows a
//! read-only snapshot from the server.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A player reference (account id plus display name).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerRef {
    pub uuid: Uuid,
    pub name: String,
}

impl PlayerRef {
    pub fn new(uuid: Uuid, name: impl Into<String>) -> Self {
        Self {
            uuid,
            name: name.into(),
        }
    }
}

/// Why a friend action was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FriendError {
    /// A player cannot befriend, block or report themselves.
    SelfAction,
    AlreadyFriends,
    RequestPending,
    NoRequest,
    TargetBlocked,
    BlockedByTarget,
    NotFound,
    InvalidName,
}

impl FriendError {
    /// Short plain-English reason shown to the player.
    pub fn message(self) -> &'static str {
        match self {
            Self::SelfAction => "You cannot do that to yourself.",
            Self::AlreadyFriends => "You are already friends.",
            Self::RequestPending => "A friend request is already pending.",
            Self::NoRequest => "There is no friend request from that player.",
            Self::TargetBlocked => "Unblock that player first.",
            Self::BlockedByTarget => "That player has blocked you.",
            Self::NotFound => "Player not found.",
            Self::InvalidName => "That is not a valid player name.",
        }
    }
}

/// Result of blocking a player, used by the server to update both sides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BlockResult {
    pub newly_blocked: bool,
    pub removed_friend: bool,
    pub removed_requests: bool,
}

/// What a player's saved social profile holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SocialProfile {
    /// Accepted friends, sorted by lower-case name.
    friends: Vec<PlayerRef>,
    /// Requests sent by other players and not answered yet.
    incoming: Vec<PlayerRef>,
    /// Requests this player sent and that are not answered yet.
    outgoing: Vec<PlayerRef>,
    /// Blocked players (no chat, no requests, no invites).
    blocked: Vec<PlayerRef>,
    /// Ignored players (their chat is hidden, other actions still work).
    ignored: Vec<PlayerRef>,
}

fn sort_players(list: &mut [PlayerRef]) {
    list.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.uuid.cmp(&b.uuid))
    });
}

fn contains_uuid(list: &[PlayerRef], uuid: Uuid) -> bool {
    list.iter().any(|p| p.uuid == uuid)
}

fn remove_uuid(list: &mut Vec<PlayerRef>, uuid: Uuid) -> bool {
    let before = list.len();
    list.retain(|p| p.uuid != uuid);
    before != list.len()
}

impl SocialProfile {
    pub fn friends(&self) -> &[PlayerRef] {
        &self.friends
    }

    pub fn incoming_requests(&self) -> &[PlayerRef] {
        &self.incoming
    }

    pub fn outgoing_requests(&self) -> &[PlayerRef] {
        &self.outgoing
    }

    pub fn blocked(&self) -> &[PlayerRef] {
        &self.blocked
    }

    pub fn ignored(&self) -> &[PlayerRef] {
        &self.ignored
    }

    pub fn is_friend(&self, uuid: Uuid) -> bool {
        contains_uuid(&self.friends, uuid)
    }

    pub fn is_blocked(&self, uuid: Uuid) -> bool {
        contains_uuid(&self.blocked, uuid)
    }

    pub fn is_ignored(&self, uuid: Uuid) -> bool {
        contains_uuid(&self.ignored, uuid)
    }

    pub fn has_incoming_request(&self, uuid: Uuid) -> bool {
        contains_uuid(&self.incoming, uuid)
    }

    pub fn has_outgoing_request(&self, uuid: Uuid) -> bool {
        contains_uuid(&self.outgoing, uuid)
    }

    /// Send a friend request from `me` to `target`.
    pub fn send_request(&mut self, me: Uuid, target: PlayerRef) -> Result<(), FriendError> {
        if target.uuid == me {
            return Err(FriendError::SelfAction);
        }
        if target.name.trim().is_empty() {
            return Err(FriendError::InvalidName);
        }
        if self.is_blocked(target.uuid) {
            return Err(FriendError::TargetBlocked);
        }
        if self.is_friend(target.uuid) {
            return Err(FriendError::AlreadyFriends);
        }
        if self.has_outgoing_request(target.uuid) {
            return Err(FriendError::RequestPending);
        }
        if self.has_incoming_request(target.uuid) {
            // Both sides asked; the server accepts the existing request instead.
            return Err(FriendError::RequestPending);
        }
        self.outgoing.push(target);
        sort_players(&mut self.outgoing);
        Ok(())
    }

    /// Record an incoming request from `from`. Returns false when there is a
    /// reason to ignore it (blocked, friend, already pending).
    pub fn receive_request(&mut self, from: PlayerRef) -> bool {
        if from.uuid == Uuid::nil()
            || from.name.trim().is_empty()
            || self.is_blocked(from.uuid)
            || self.is_friend(from.uuid)
            || self.has_incoming_request(from.uuid)
        {
            return false;
        }
        if self.has_outgoing_request(from.uuid) {
            // The other side already sent us a request; keep the single
            // outgoing record, the server decides which side accepts.
            return false;
        }
        self.incoming.push(from);
        sort_players(&mut self.incoming);
        true
    }

    /// Add a friend after a request is accepted, clearing pending requests in
    /// both directions. Works for the accepting and the requesting profile.
    pub fn confirm_friend(&mut self, friend: PlayerRef, me: Uuid) -> Result<PlayerRef, FriendError> {
        if friend.uuid == me {
            return Err(FriendError::SelfAction);
        }
        if friend.name.trim().is_empty() {
            return Err(FriendError::InvalidName);
        }
        if self.is_blocked(friend.uuid) {
            return Err(FriendError::TargetBlocked);
        }
        if !self.is_friend(friend.uuid) {
            self.friends.push(friend.clone());
            sort_players(&mut self.friends);
        }
        remove_uuid(&mut self.incoming, friend.uuid);
        remove_uuid(&mut self.outgoing, friend.uuid);
        Ok(friend)
    }

    /// Accept a pending incoming request. Returns the new friend record.
    pub fn accept_request(&mut self, from: Uuid, me: Uuid) -> Result<PlayerRef, FriendError> {
        if !self.has_incoming_request(from) {
            return Err(FriendError::NoRequest);
        }
        let player = self
            .incoming
            .iter()
            .find(|p| p.uuid == from)
            .cloned()
            .ok_or(FriendError::NoRequest)?;
        self.confirm_friend(player, me)
    }

    /// Decline (or cancel) a pending request. Removes it from incoming and
    /// outgoing lists.
    pub fn decline_request(&mut self, other: Uuid) -> bool {
        let a = remove_uuid(&mut self.incoming, other);
        let b = remove_uuid(&mut self.outgoing, other);
        a || b
    }

    /// Remove an accepted friend.
    pub fn remove_friend(&mut self, uuid: Uuid) -> bool {
        remove_uuid(&mut self.friends, uuid)
    }

    /// Keep cached names fresh when a snapshot is built.
    pub fn refresh_name(&mut self, uuid: Uuid, name: &str) {
        if name.is_empty() {
            return;
        }
        for list in [
            &mut self.friends,
            &mut self.incoming,
            &mut self.outgoing,
            &mut self.blocked,
            &mut self.ignored,
        ] {
            for entry in list.iter_mut() {
                if entry.uuid == uuid && entry.name != name {
                    entry.name = name.to_string();
                }
            }
        }
    }

    /// Block a player: removes friendship and pending requests, then adds the
    /// player to the blocked list.
    pub fn block(&mut self, target: PlayerRef) -> BlockResult {
        let mut result = BlockResult::default();
        result.removed_friend = remove_uuid(&mut self.friends, target.uuid);
        let req = remove_uuid(&mut self.incoming, target.uuid);
        let req2 = remove_uuid(&mut self.outgoing, target.uuid);
        result.removed_requests = req || req2;
        remove_uuid(&mut self.ignored, target.uuid);
        if !contains_uuid(&self.blocked, target.uuid) {
            self.blocked.push(target);
            sort_players(&mut self.blocked);
            result.newly_blocked = true;
        }
        result
    }

    pub fn unblock(&mut self, uuid: Uuid) -> bool {
        remove_uuid(&mut self.blocked, uuid)
    }

    /// Ignore a player: their chat is hidden, but they stay a normal player.
    pub fn ignore(&mut self, target: PlayerRef) -> bool {
        if contains_uuid(&self.ignored, target.uuid) {
            return false;
        }
        self.ignored.push(target);
        sort_players(&mut self.ignored);
        true
    }

    pub fn unignore(&mut self, uuid: Uuid) -> bool {
        remove_uuid(&mut self.ignored, uuid)
    }

    /// Remove every trace of a friendship on this side (used when the other
    /// side removes the friend or blocks this player).
    pub fn sever_friend(&mut self, uuid: Uuid) -> bool {
        let a = remove_uuid(&mut self.friends, uuid);
        let b = remove_uuid(&mut self.incoming, uuid);
        let c = remove_uuid(&mut self.outgoing, uuid);
        a || b || c
    }

    /// Drop requests older than the players currently known when a target goes
    /// offline for good? Kept for callers that want to clear requests to a
    /// deleted account.
    pub fn forget_player(&mut self, uuid: Uuid) {
        self.sever_friend(uuid);
        remove_uuid(&mut self.blocked, uuid);
        remove_uuid(&mut self.ignored, uuid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(n: u8) -> PlayerRef {
        PlayerRef::new(Uuid::from_u128(n as u128), format!("Player{n}"))
    }

    #[test]
    fn friend_request_accept_creates_mutual_friends() {
        let me = Uuid::from_u128(1);
        let alice = player(2);
        let mut mine = SocialProfile::default();
        let mut theirs = SocialProfile::default();

        mine.send_request(me, alice.clone()).unwrap();
        assert!(mine.has_outgoing_request(alice.uuid));
        assert!(theirs.receive_request(PlayerRef::new(me, "Me")));

        let from = theirs.accept_request(me, alice.uuid).unwrap();
        assert_eq!(from.name, "Me");
        theirs.confirm_friend(PlayerRef::new(me, "Me"), alice.uuid).unwrap();
        let friend = mine.confirm_friend(alice.clone(), me).unwrap();
        assert_eq!(friend, alice);

        assert!(mine.is_friend(alice.uuid));
        assert!(theirs.is_friend(me));
        assert!(mine.outgoing_requests().is_empty());
        assert!(theirs.incoming_requests().is_empty());
    }

    #[test]
    fn friend_request_can_be_declined() {
        let me = Uuid::from_u128(1);
        let bob = player(3);
        let mut mine = SocialProfile::default();
        let mut theirs = SocialProfile::default();

        mine.send_request(me, bob.clone()).unwrap();
        theirs.receive_request(PlayerRef::new(me, "Me"));
        assert!(theirs.decline_request(me));
        assert!(theirs.incoming_requests().is_empty() && !theirs.is_friend(me));
        assert!(mine.decline_request(bob.uuid));
        assert!(mine.outgoing_requests().is_empty());
        assert!(!mine.decline_request(bob.uuid));
    }

    #[test]
    fn duplicate_and_self_requests_are_refused() {
        let me = Uuid::from_u128(1);
        let carol = player(4);
        let mut profile = SocialProfile::default();
        assert_eq!(
            profile.send_request(me, PlayerRef::new(me, "Me")),
            Err(FriendError::SelfAction)
        );
        profile.send_request(me, carol.clone()).unwrap();
        assert_eq!(
            profile.send_request(me, carol.clone()),
            Err(FriendError::RequestPending)
        );
        assert_eq!(profile.accept_request(carol.uuid, me), Err(FriendError::NoRequest));
        profile.confirm_friend(carol.clone(), me).unwrap();
        assert_eq!(
            profile.send_request(me, carol),
            Err(FriendError::AlreadyFriends)
        );
    }

    #[test]
    fn remove_friend_works_both_ways_in_model() {
        let me = Uuid::from_u128(1);
        let dave = player(5);
        let mut mine = SocialProfile::default();
        let mut theirs = SocialProfile::default();
        mine.confirm_friend(dave.clone(), me).unwrap();
        theirs.confirm_friend(PlayerRef::new(me, "Me"), dave.uuid).unwrap();
        assert!(mine.remove_friend(dave.uuid));
        assert!(!mine.remove_friend(dave.uuid));
        assert!(theirs.sever_friend(me));
        assert!(!mine.is_friend(dave.uuid));
        assert!(!theirs.is_friend(me));
    }

    #[test]
    fn blocking_removes_friendship_and_requests() {
        let me = Uuid::from_u128(1);
        let erin = player(6);
        let mut profile = SocialProfile::default();
        profile.confirm_friend(erin.clone(), me).unwrap();
        profile.receive_request(player(7));
        let result = profile.block(erin.clone());
        assert!(result.newly_blocked && result.removed_friend);
        assert!(!profile.is_friend(erin.uuid));
        assert!(profile.is_blocked(erin.uuid));
        assert!(!profile.receive_request(erin.clone()));
        assert_eq!(
            profile.send_request(me, erin.clone()),
            Err(FriendError::TargetBlocked)
        );
        assert!(profile.unblock(erin.uuid));
        assert!(!profile.is_blocked(erin.uuid));
    }

    #[test]
    fn ignore_hides_without_blocking_other_actions() {
        let me = Uuid::from_u128(1);
        let finn = player(8);
        let mut profile = SocialProfile::default();
        assert!(profile.ignore(finn.clone()));
        assert!(!profile.ignore(finn.clone()));
        assert!(profile.is_ignored(finn.uuid));
        assert!(!profile.is_blocked(finn.uuid));
        profile.send_request(me, finn.clone()).unwrap();
        assert!(profile.unignore(finn.uuid));
        assert!(!profile.is_ignored(finn.uuid));
        assert!(!profile.unignore(finn.uuid));
    }

    #[test]
    fn friends_are_sorted_and_survive_save_reload() {
        let me = Uuid::from_u128(1);
        let mut profile = SocialProfile::default();
        profile.confirm_friend(player(10), me).unwrap();
        profile.confirm_friend(player(9), me).unwrap();
        profile.block(player(11));
        profile.ignore(player(12));
        profile.receive_request(player(13));
        profile.send_request(me, player(14)).unwrap();

        let names: Vec<_> = profile.friends().iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["Player10", "Player9"]);

        let json = serde_json::to_string(&profile).unwrap();
        let loaded: SocialProfile = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded, profile);
        assert!(loaded.is_friend(Uuid::from_u128(10)));
        assert!(loaded.is_blocked(Uuid::from_u128(11)));
        assert!(loaded.is_ignored(Uuid::from_u128(12)));
        assert_eq!(loaded.incoming_requests().len(), 1);
        assert_eq!(loaded.outgoing_requests().len(), 1);
    }
}
