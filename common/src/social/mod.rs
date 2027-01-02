//! Social system core: friends, party, chat, pings, party quests and the
//! client/server snapshot.
//!
//! All logic here is plain data and pure functions. The server validates and
//! applies every request; the client only sends requests and renders the
//! snapshot it receives.

pub mod chat;
pub mod friends;
pub mod party;
pub mod pings;
pub mod quests;

pub use chat::*;
pub use friends::*;
pub use party::*;
pub use pings::*;
pub use quests::*;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// World label used for the overworld on this branch (no realm work).
pub const OVERWORLD_WORLD: &str = "Overworld";

/// Client to server social requests. Every field is validated on the server.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum SocialClientMsg {
    /// Ask for a fresh snapshot (sent when the social page opens and on join).
    Refresh,
    SendFriendRequest { name: String },
    AcceptFriend { uuid: Uuid },
    DeclineFriend { uuid: Uuid },
    RemoveFriend { uuid: Uuid },
    Block { uuid: Uuid },
    Unblock { uuid: Uuid },
    Ignore { uuid: Uuid },
    Unignore { uuid: Uuid },
    Report { uuid: Uuid, reason: String },
    PartyInvite { uuid: Uuid },
    AcceptPartyInvite,
    DeclinePartyInvite,
    LeaveParty,
    KickPartyMember { uuid: Uuid },
    PromotePartyLeader { uuid: Uuid },
    JoinPartyCode { code: String },
    /// Move to the world of an online friend and stand near them.
    JoinFriend { uuid: Uuid },
    /// Mark the spot the player looks at, or ask for help / call the party.
    Ping { kind: PingKind, aim: Option<PingAim> },
}

/// Server to client social messages.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum SocialServerMsg {
    /// Full state of the receiver's social page.
    Snapshot(SocialSnapshot),
    /// Small notice (info, blocked message notice, error).
    Notice(SocialNotice),
    /// A ping shared with the receiver.
    Ping(Ping),
}

/// Kind of notice shown in chat and on the social page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoticeKind {
    Info,
    Blocked,
    Error,
}

/// One short notice for the player.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SocialNotice {
    pub kind: NoticeKind,
    pub text: String,
}

impl SocialNotice {
    pub fn info(text: impl Into<String>) -> Self {
        Self {
            kind: NoticeKind::Info,
            text: text.into(),
        }
    }

    pub fn blocked(text: impl Into<String>) -> Self {
        Self {
            kind: NoticeKind::Blocked,
            text: text.into(),
        }
    }

    pub fn error(text: impl Into<String>) -> Self {
        Self {
            kind: NoticeKind::Error,
            text: text.into(),
        }
    }
}

/// Friend presence shown in the friends list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FriendStatus {
    Offline,
    /// Connected to the server but not in a character/world yet.
    Online { server: String },
    /// Playing in a world.
    InGame { server: String, world: String },
}

impl FriendStatus {
    pub fn is_online(&self) -> bool {
        !matches!(self, Self::Offline)
    }

    pub fn is_in_game(&self) -> bool {
        matches!(self, Self::InGame { .. })
    }

    /// One-line status including the server or world when online.
    pub fn label(&self) -> String {
        match self {
            Self::Offline => "Offline".to_string(),
            Self::Online { server } => format!("Online - {server}"),
            Self::InGame { server, world } => format!("In game - {world} ({server})"),
        }
    }
}

/// One friend row in the snapshot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FriendView {
    pub uuid: Uuid,
    pub name: String,
    pub status: FriendStatus,
}

/// One party member row with health for the party panel.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartyMemberView {
    pub uuid: Uuid,
    pub name: String,
    pub is_leader: bool,
    /// Health in 0.0..=1.0.
    pub health_percent: f32,
}

/// Party state shown on the social page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartyView {
    pub id: PartyId,
    pub code: String,
    pub leader: Uuid,
    pub world: String,
    pub members: Vec<PartyMemberView>,
}

impl PartyView {
    pub fn member(&self, uuid: Uuid) -> Option<&PartyMemberView> {
        self.members.iter().find(|m| m.uuid == uuid)
    }

    pub fn len(&self) -> usize {
        self.members.len()
    }

    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }
}

/// Pending party invite shown to the invited player.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartyInviteView {
    pub from: PlayerRef,
    pub world: String,
}

/// Shared party quest progress shown on the social page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartyQuestView {
    pub quest_id: String,
    pub title: String,
    pub progress: u32,
    pub goal: u32,
    pub completed: bool,
    pub completed_by: Option<String>,
}

/// Complete social state of one player.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SocialSnapshot {
    pub self_uuid: Uuid,
    pub self_name: String,
    pub server: String,
    pub world: String,
    pub friends: Vec<FriendView>,
    pub incoming_requests: Vec<PlayerRef>,
    pub outgoing_requests: Vec<PlayerRef>,
    pub blocked: Vec<PlayerRef>,
    pub ignored: Vec<PlayerRef>,
    pub party: Option<PartyView>,
    pub party_invite: Option<PartyInviteView>,
    /// Shared party quest progress while in a party.
    pub party_quest: Option<PartyQuestView>,
    /// Other players in game right now (for friend invites from the page).
    pub online_players: Vec<PlayerRef>,
}

impl SocialSnapshot {
    pub fn new(self_uuid: Uuid, self_name: impl Into<String>, server: impl Into<String>, world: impl Into<String>) -> Self {
        Self {
            self_uuid,
            self_name: self_name.into(),
            server: server.into(),
            world: world.into(),
            friends: Vec::new(),
            incoming_requests: Vec::new(),
            outgoing_requests: Vec::new(),
            blocked: Vec::new(),
            ignored: Vec::new(),
            party: None,
            party_invite: None,
            party_quest: None,
            online_players: Vec::new(),
        }
    }

    pub fn friend(&self, uuid: Uuid) -> Option<&FriendView> {
        self.friends.iter().find(|f| f.uuid == uuid)
    }

    pub fn is_friend(&self, uuid: Uuid) -> bool {
        self.friends.iter().any(|f| f.uuid == uuid)
    }

    pub fn party_member(&self, uuid: Uuid) -> Option<&PartyMemberView> {
        self.party.as_ref().and_then(|p| p.member(uuid))
    }

    pub fn invite_code(&self) -> Option<&str> {
        self.party.as_ref().map(|p| p.code.as_str())
    }

    pub fn friend_count(&self) -> usize {
        self.friends.len()
    }

    /// Friends currently in game, sorted with in-game friends first.
    pub fn online_friends(&self) -> Vec<&FriendView> {
        let mut online: Vec<_> = self.friends.iter().filter(|f| f.status.is_online()).collect();
        online.sort_by(|a, b| {
            b.status
                .is_in_game()
                .cmp(&a.status.is_in_game())
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        online
    }

    /// Refresh the health numbers of party members in a snapshot.
    pub fn update_party_health(&mut self, health: impl Fn(Uuid) -> Option<f32>) {
        if let Some(party) = &mut self.party {
            for member in party.members.iter_mut() {
                if let Some(hp) = health(member.uuid) {
                    member.health_percent = hp.clamp(0.0, 1.0);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn friend_status_labels_show_server_or_world() {
        let offline = FriendStatus::Offline;
        assert!(!offline.is_online() && !offline.is_in_game());
        assert_eq!(offline.label(), "Offline");

        let online = FriendStatus::Online { server: "Amalgam EU".into() };
        assert!(online.is_online() && !online.is_in_game());
        assert!(online.label().contains("Amalgam EU"));

        let in_game = FriendStatus::InGame {
            server: "Amalgam EU".into(),
            world: "Overworld".into(),
        };
        assert!(in_game.is_online() && in_game.is_in_game());
        let label = in_game.label();
        assert!(label.contains("Overworld") && label.contains("Amalgam EU"));
    }

    #[test]
    fn snapshot_helpers_sort_online_friends_and_update_party_health() {
        let me = Uuid::from_u128(1);
        let mut snap = SocialSnapshot::new(me, "Me", "Amalgam", OVERWORLD_WORLD);
        snap.friends.push(FriendView {
            uuid: Uuid::from_u128(2),
            name: "Zed".into(),
            status: FriendStatus::Offline,
        });
        snap.friends.push(FriendView {
            uuid: Uuid::from_u128(3),
            name: "Amy".into(),
            status: FriendStatus::Online { server: "Amalgam".into() },
        });
        snap.friends.push(FriendView {
            uuid: Uuid::from_u128(4),
            name: "Bob".into(),
            status: FriendStatus::InGame {
                server: "Amalgam".into(),
                world: "Overworld".into(),
            },
        });
        let online: Vec<_> = snap.online_friends().iter().map(|f| f.name.as_str()).collect();
        assert_eq!(online, vec!["Bob", "Amy"]);
        assert!(snap.is_friend(Uuid::from_u128(4)));
        assert!(!snap.is_friend(Uuid::from_u128(9)));

        snap.party = Some(PartyView {
            id: 1,
            code: invite_code(1),
            leader: me,
            world: OVERWORLD_WORLD.into(),
            members: vec![
                PartyMemberView {
                    uuid: me,
                    name: "Me".into(),
                    is_leader: true,
                    health_percent: 1.0,
                },
                PartyMemberView {
                    uuid: Uuid::from_u128(4),
                    name: "Bob".into(),
                    is_leader: false,
                    health_percent: 0.0,
                },
            ],
        });
        snap.update_party_health(|uuid| (uuid == Uuid::from_u128(4)).then_some(0.5));
        assert_eq!(snap.party_member(me).unwrap().health_percent, 1.0);
        assert_eq!(snap.party_member(Uuid::from_u128(4)).unwrap().health_percent, 0.5);
        assert!(snap.invite_code().is_some());
    }

    #[test]
    fn social_messages_round_trip() {
        let msg = SocialClientMsg::SendFriendRequest { name: "Alice".into() };
        let json = serde_json::to_string(&msg).unwrap();
        assert_eq!(serde_json::from_str::<SocialClientMsg>(&json).unwrap(), msg);
        let server = SocialServerMsg::Notice(SocialNotice::blocked(
            ChatReject::RateLimited.notice(),
        ));
        let json = serde_json::to_string(&server).unwrap();
        assert_eq!(serde_json::from_str::<SocialServerMsg>(&json).unwrap(), server);
    }
}
