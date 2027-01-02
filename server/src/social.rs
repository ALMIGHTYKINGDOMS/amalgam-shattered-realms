//! Server side social state: friend profiles, parties, party quests, chat
//! rate limit, reports and the save file.
//!
//! Everything here is validated here on the server. Clients only send
//! requests; the server decides what changes and sends snapshots back.

use common::social::*;
use hashbrown::{HashMap, HashSet};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use common::uuid::Uuid;

/// What is saved to `social.json` in the server data directory.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SocialSave {
    /// One profile per account that used the social system.
    pub profiles: HashMap<Uuid, SocialProfile>,
    /// Parties, pending invites and the party id counter.
    pub parties: PartyRegistry,
    /// Party quest progress.
    pub quests: PartyQuestBoard,
    /// Last known account name of every player seen on this server.
    pub known_names: HashMap<Uuid, String>,
}

/// A player currently connected to the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerPresence {
    pub uuid: Uuid,
    pub name: String,
    /// True when the player has a character in the world.
    pub in_game: bool,
}

/// Pending notices for one player, sent on the next social system run.
pub struct SocialManager {
    path: PathBuf,
    report_path: PathBuf,
    server_name: String,
    save: SocialSave,
    limiter: ChatRateLimiter,
    dirty: HashSet<Uuid>,
    online: HashMap<Uuid, PlayerPresence>,
    notices: HashMap<Uuid, Vec<SocialNotice>>,
    started: Instant,
}

fn short_uuid(uuid: Uuid) -> String {
    uuid.to_string().chars().take(8).collect()
}

fn unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl SocialManager {
    /// Load the social save file. A missing or broken file starts fresh.
    pub fn load_from(
        path: impl Into<PathBuf>,
        report_path: impl Into<PathBuf>,
        server_name: impl Into<String>,
    ) -> Self {
        let path = path.into();
        let save = match fs::read(&path) {
            Ok(bytes) => match serde_json::from_slice::<SocialSave>(&bytes) {
                Ok(save) => save,
                Err(err) => {
                    tracing::warn!(
                        ?err,
                        path = %path.display(),
                        "Could not parse social save file, starting with empty social state"
                    );
                    SocialSave::default()
                }
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => SocialSave::default(),
            Err(err) => {
                tracing::warn!(
                    ?err,
                    path = %path.display(),
                    "Could not read social save file"
                );
                SocialSave::default()
            }
        };
        Self {
            path,
            report_path: report_path.into(),
            server_name: server_name.into(),
            save,
            limiter: ChatRateLimiter::social_default(),
            dirty: HashSet::new(),
            online: HashMap::new(),
            notices: HashMap::new(),
            started: Instant::now(),
        }
    }

    /// Elapsed time since this manager started, used for the chat limiter.
    pub fn now(&self) -> Duration { self.started.elapsed() }

    /// Write the save file atomically (temp file then rename).
    pub fn persist(&self) {
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = fs::create_dir_all(parent);
        }
        let bytes = match serde_json::to_vec_pretty(&self.save) {
            Ok(bytes) => bytes,
            Err(err) => {
                tracing::warn!(?err, "Could not encode social save file");
                return;
            }
        };
        let tmp = self.path.with_extension("json.tmp");
        if let Err(err) = fs::write(&tmp, &bytes).and_then(|_| fs::rename(&tmp, &self.path)) {
            tracing::warn!(?err, path = %self.path.display(), "Could not write social save file");
        }
    }

    pub fn profile(&self, uuid: Uuid) -> Option<&SocialProfile> {
        self.save.profiles.get(&uuid)
    }

    fn profile_mut(&mut self, uuid: Uuid, name: &str) -> &mut SocialProfile {
        if !name.is_empty() {
            self.save.known_names.insert(uuid, name.to_string());
        }
        self.save.profiles.entry(uuid).or_default()
    }

    pub fn mark_dirty(&mut self, uuid: Uuid) { self.dirty.insert(uuid); }

    pub fn mark_all_online_dirty(&mut self) {
        for uuid in self.online.keys() {
            self.dirty.insert(*uuid);
        }
    }

    pub fn take_dirty(&mut self) -> Vec<Uuid> { self.dirty.drain().collect() }

    pub fn push_notice(&mut self, uuid: Uuid, notice: SocialNotice) {
        self.notices.entry(uuid).or_default().push(notice);
    }

    pub fn push_notice_to_party(&mut self, party: &Party, notice: &SocialNotice) {
        for member in &party.members {
            self.push_notice(member.uuid, notice.clone());
        }
    }

    pub fn take_notices(&mut self, uuid: Uuid) -> Vec<SocialNotice> {
        self.notices.remove(&uuid).unwrap_or_default()
    }

    pub fn is_online(&self, uuid: Uuid) -> bool { self.online.contains_key(&uuid) }

    /// Update the set of online players. Returns true when presence changed.
    pub fn sync_presence(&mut self, presences: &[PlayerPresence]) -> bool {
        let mut changed = false;
        for p in presences {
            if self.save.known_names.get(&p.uuid) != Some(&p.name) {
                self.save.known_names.insert(p.uuid, p.name.clone());
                for profile in self.save.profiles.values_mut() {
                    profile.refresh_name(p.uuid, &p.name);
                }
                changed = true;
            }
        }
        let next: HashMap<Uuid, PlayerPresence> =
            presences.iter().map(|p| (p.uuid, p.clone())).collect();
        let presence_changed = self.online.len() != next.len()
            || self
                .online
                .iter()
                .any(|(uuid, p)| next.get(uuid) != Some(p));
        if presence_changed {
            for uuid in self.online.keys() {
                self.dirty.insert(*uuid);
            }
            for uuid in next.keys() {
                self.dirty.insert(*uuid);
            }
            self.online = next;
            changed = true;
        }
        if changed {
            self.persist();
        }
        changed
    }

    pub fn friend_status(&self, friend: &PlayerRef) -> FriendStatus {
        match self.online.get(&friend.uuid) {
            Some(p) if p.in_game => FriendStatus::InGame {
                server: self.server_name.clone(),
                world: OVERWORLD_WORLD.to_string(),
            },
            Some(_) => FriendStatus::Online {
                server: self.server_name.clone(),
            },
            None => FriendStatus::Offline,
        }
    }

    /// Look up a player reference by uuid from online players, saved names or
    /// any profile list.
    pub fn resolve(&self, uuid: Uuid) -> Option<PlayerRef> {
        if let Some(p) = self.online.get(&uuid) {
            return Some(PlayerRef::new(uuid, p.name.clone()));
        }
        if let Some(name) = self.save.known_names.get(&uuid) {
            return Some(PlayerRef::new(uuid, name.clone()));
        }
        for profile in self.save.profiles.values() {
            for list in [
                profile.friends(),
                profile.incoming_requests(),
                profile.outgoing_requests(),
                profile.blocked(),
                profile.ignored(),
            ] {
                if let Some(p) = list.iter().find(|p| p.uuid == uuid) {
                    return Some(p.clone());
                }
            }
        }
        None
    }

    /// Find a player by name, online players first, then saved names.
    pub fn find_by_name(&self, raw: &str) -> Result<PlayerRef, FriendError> {
        let name = raw.trim();
        if name.is_empty() {
            return Err(FriendError::InvalidName);
        }
        let mut online_matches: Vec<&PlayerPresence> = self
            .online
            .values()
            .filter(|p| p.name.eq_ignore_ascii_case(name))
            .collect();
        online_matches.sort_by(|a, b| a.uuid.cmp(&b.uuid));
        if let Some(p) = online_matches.first() {
            return Ok(PlayerRef::new(p.uuid, p.name.clone()));
        }
        let mut known_matches: Vec<(&Uuid, &String)> = self
            .save
            .known_names
            .iter()
            .filter(|(_, n)| n.eq_ignore_ascii_case(name))
            .collect();
        known_matches.sort_by(|a, b| a.0.cmp(b.0));
        if let Some((uuid, n)) = known_matches.first() {
            return Ok(PlayerRef::new(**uuid, (*n).clone()));
        }
        Err(FriendError::NotFound)
    }

    /// True when both profiles list each other as friends.
    pub fn are_friends(&self, a: Uuid, b: Uuid) -> bool {
        a != b
            && self.save.profiles.get(&a).is_some_and(|p| p.is_friend(b))
            && self.save.profiles.get(&b).is_some_and(|p| p.is_friend(a))
    }

    /// True when both players are in the same party.
    pub fn same_party(&self, a: Uuid, b: Uuid) -> bool {
        a == b || self.save.parties.party_of(a).is_some_and(|p| p.is_member(b))
    }

    pub fn party_of(&self, uuid: Uuid) -> Option<&Party> { self.save.parties.party_of(uuid) }

    pub fn party_quest_progress(&self, party_id: PartyId) -> Option<&PartyQuestState> {
        self.save.quests.progress(party_id, PARTY_HUNT_QUEST_ID)
    }

    /// True when `recipient` should see chat from `sender` (neither blocked
    /// nor ignored the other).
    pub fn chat_visible_between(&self, recipient: Uuid, sender: Uuid) -> bool {
        if recipient == sender {
            return true;
        }
        let hidden = |a: Uuid, b: Uuid| {
            self.save
                .profiles
                .get(&a)
                .is_some_and(|p| p.is_blocked(b) || p.is_ignored(b))
        };
        !hidden(recipient, sender) && !hidden(sender, recipient)
    }

    /// Online mutual friends of `me` that can see chat from `me`.
    pub fn online_mutual_friends(&self, me: Uuid) -> Vec<Uuid> {
        let Some(mine) = self.save.profiles.get(&me) else {
            return Vec::new();
        };
        mine.friends()
            .iter()
            .filter(|f| {
                f.uuid != me
                    && self.online.get(&f.uuid).is_some_and(|p| p.in_game)
                    && self
                        .save
                        .profiles
                        .get(&f.uuid)
                        .is_some_and(|p| p.is_friend(me))
                    && self.chat_visible_between(f.uuid, me)
            })
            .map(|f| f.uuid)
            .collect()
    }

    /// Online party members of `me` including `me`.
    pub fn party_member_uuids(&self, me: Uuid) -> Vec<Uuid> {
        let mut members = vec![me];
        if let Some(party) = self.save.parties.party_of(me) {
            for m in &party.members {
                if m.uuid != me && self.online.contains_key(&m.uuid) {
                    members.push(m.uuid);
                }
            }
        }
        members
    }

    /// Recipients of a ping: the player and their party members.
    pub fn ping_recipients(&self, me: Uuid) -> Vec<Uuid> { self.party_member_uuids(me) }

    /// Check (and record) one chat message against the per-player rate limit.
    pub fn check_chat_rate(&mut self, me: Uuid) -> Result<(), ChatReject> {
        self.limiter.check(me, self.now())
    }

    /// Build the full social page state for one player.
    pub fn build_snapshot(
        &mut self,
        me: Uuid,
        me_name: &str,
        health: impl Fn(Uuid) -> Option<f32>,
    ) -> SocialSnapshot {
        let profile = self.profile_mut(me, me_name).clone();
        let mut snap = SocialSnapshot::new(
            me,
            me_name,
            self.server_name.clone(),
            OVERWORLD_WORLD,
        );
        for friend in profile.friends() {
            let name = self
                .online
                .get(&friend.uuid)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| friend.name.clone());
            snap.friends.push(FriendView {
                uuid: friend.uuid,
                name,
                status: self.friend_status(friend),
            });
        }
        snap.incoming_requests = profile.incoming_requests().to_vec();
        snap.outgoing_requests = profile.outgoing_requests().to_vec();
        snap.blocked = profile.blocked().to_vec();
        snap.ignored = profile.ignored().to_vec();

        if let Some(party) = self.save.parties.party_of(me).cloned() {
            let members = party
                .members
                .iter()
                .map(|m| PartyMemberView {
                    uuid: m.uuid,
                    name: self
                        .online
                        .get(&m.uuid)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| m.name.clone()),
                    is_leader: party.is_leader(m.uuid),
                    health_percent: health(m.uuid).unwrap_or(if m.uuid == me { 1.0 } else { 0.0 }),
                })
                .collect();
            snap.party = Some(PartyView {
                id: party.id,
                code: party.code.clone(),
                leader: party.leader,
                world: party.world.clone(),
                members,
            });
            self.save
                .quests
                .ensure_quest(party.id, PARTY_HUNT_QUEST_ID, PARTY_HUNT_GOAL);
            if let Some(q) = self.save.quests.progress(party.id, PARTY_HUNT_QUEST_ID) {
                snap.party_quest = Some(PartyQuestView {
                    quest_id: q.quest_id.clone(),
                    title: quest_title(&q.quest_id).to_string(),
                    progress: q.progress,
                    goal: q.goal,
                    completed: q.completed,
                    completed_by: q.completed_by.clone(),
                });
            }
        }
        if let Some(invite) = self.save.parties.pending_invite(me) {
            snap.party_invite = Some(PartyInviteView {
                from: invite.from.clone(),
                world: invite.world.clone(),
            });
        }
        snap.online_players = self
            .online
            .values()
            .filter(|p| {
                p.uuid != me
                    && p.in_game
                    && !profile.is_blocked(p.uuid)
                    && !profile.is_ignored(p.uuid)
            })
            .map(|p| PlayerRef::new(p.uuid, p.name.clone()))
            .collect();
        snap.online_players.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.uuid.cmp(&b.uuid))
        });
        snap
    }

    // ------------------------------------------------------------------
    // Friends, block, ignore, report
    // ------------------------------------------------------------------

    pub fn send_friend_request(
        &mut self,
        me: Uuid,
        me_name: &str,
        target_name: &str,
    ) -> Result<(), String> {
        let target_name = target_name.trim();
        let valid = !target_name.is_empty()
            && target_name.chars().count() <= 32
            && target_name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        if !valid {
            return Err(FriendError::InvalidName.message().to_string());
        }
        let target = self
            .find_by_name(target_name)
            .map_err(|e| e.message().to_string())?;
        if target.uuid == me {
            return Err(FriendError::SelfAction.message().to_string());
        }
        let my_profile = self.save.profiles.get(&me).cloned().unwrap_or_default();
        let their_profile = self
            .save
            .profiles
            .get(&target.uuid)
            .cloned()
            .unwrap_or_default();
        if their_profile.is_blocked(me) {
            return Err(FriendError::BlockedByTarget.message().to_string());
        }
        if my_profile.is_blocked(target.uuid) {
            return Err(FriendError::TargetBlocked.message().to_string());
        }
        if my_profile.is_friend(target.uuid) && their_profile.is_friend(me) {
            return Err(FriendError::AlreadyFriends.message().to_string());
        }
        if my_profile.has_incoming_request(target.uuid) {
            // They asked us already: accept instead of creating a duplicate.
            self.accept_friend(me, me_name, target.uuid)?;
            return Ok(());
        }
        if my_profile.is_friend(target.uuid) || their_profile.is_friend(me) {
            // Heal a one-sided friendship so both profiles match again.
            let me_ref = PlayerRef::new(me, me_name);
            let _ = self
                .profile_mut(me, me_name)
                .confirm_friend(target.clone(), me);
            let _ = self
                .profile_mut(target.uuid, &target.name)
                .confirm_friend(me_ref, target.uuid);
            self.mark_all_online_dirty();
            self.persist();
            return Err(FriendError::AlreadyFriends.message().to_string());
        }
        self.profile_mut(me, me_name)
            .send_request(me, target.clone())
            .map_err(|e| e.message().to_string())?;
        self.profile_mut(target.uuid, &target.name)
            .receive_request(PlayerRef::new(me, me_name));
        self.push_notice(
            target.uuid,
            SocialNotice::info(format!("{me_name} sent you a friend request.")),
        );
        self.mark_dirty(me);
        self.mark_dirty(target.uuid);
        self.persist();
        Ok(())
    }

    pub fn accept_friend(
        &mut self,
        me: Uuid,
        me_name: &str,
        from_uuid: Uuid,
    ) -> Result<PlayerRef, String> {
        if from_uuid == me {
            return Err(FriendError::SelfAction.message().to_string());
        }
        let from = self
            .resolve(from_uuid)
            .ok_or_else(|| FriendError::NoRequest.message().to_string())?;
        let friend = self
            .save
            .profiles
            .get_mut(&me)
            .ok_or_else(|| FriendError::NoRequest.message().to_string())?
            .accept_request(from_uuid, me)
            .map_err(|e| e.message().to_string())?;
        self.profile_mut(from.uuid, &from.name)
            .confirm_friend(PlayerRef::new(me, me_name), from.uuid)
            .map_err(|e| e.message().to_string())?;
        self.push_notice(
            from.uuid,
            SocialNotice::info(format!("{me_name} accepted your friend request.")),
        );
        self.mark_all_online_dirty();
        self.persist();
        Ok(friend)
    }

    pub fn decline_friend(&mut self, me: Uuid, me_name: &str, other: Uuid) -> Result<(), String> {
        let mut removed = self
            .profile_mut(me, me_name)
            .decline_request(other);
        if let Some(theirs) = self.save.profiles.get_mut(&other) {
            removed |= theirs.decline_request(me);
        }
        if !removed {
            return Err(FriendError::NoRequest.message().to_string());
        }
        self.mark_dirty(me);
        self.mark_dirty(other);
        self.persist();
        Ok(())
    }

    pub fn remove_friend(&mut self, me: Uuid, me_name: &str, other: Uuid) {
        self.profile_mut(me, me_name).remove_friend(other);
        if let Some(theirs) = self.save.profiles.get_mut(&other) {
            theirs.sever_friend(me);
        }
        self.mark_dirty(me);
        self.mark_dirty(other);
        self.persist();
    }

    pub fn block(&mut self, me: Uuid, me_name: &str, other_uuid: Uuid) -> Result<(), String> {
        if other_uuid == me {
            return Err(FriendError::SelfAction.message().to_string());
        }
        let other = self
            .resolve(other_uuid)
            .unwrap_or_else(|| PlayerRef::new(other_uuid, short_uuid(other_uuid)));
        // Blocking a party member takes you out of that party.
        if let Some(party) = self.save.parties.party_of(me).cloned()
            && party.is_member(other_uuid)
        {
            if party.is_leader(me) {
                let _ = self.save.parties.kick(me, other_uuid);
                self.push_notice(
                    other_uuid,
                    SocialNotice::info("You were removed from the party."),
                );
            } else {
                let _ = self.save.parties.leave(me);
            }
        }
        self.profile_mut(me, me_name).block(other.clone());
        if let Some(theirs) = self.save.profiles.get_mut(&other.uuid) {
            theirs.sever_friend(me);
            theirs.unignore(me);
        }
        self.mark_all_online_dirty();
        self.persist();
        Ok(())
    }

    pub fn unblock(&mut self, me: Uuid, me_name: &str, other: Uuid) {
        self.profile_mut(me, me_name).unblock(other);
        self.mark_dirty(me);
        self.persist();
    }

    pub fn ignore(&mut self, me: Uuid, me_name: &str, other_uuid: Uuid) {
        let other = self
            .resolve(other_uuid)
            .unwrap_or_else(|| PlayerRef::new(other_uuid, short_uuid(other_uuid)));
        self.profile_mut(me, me_name).ignore(other);
        self.mark_dirty(me);
        self.persist();
    }

    pub fn unignore(&mut self, me: Uuid, me_name: &str, other: Uuid) {
        self.profile_mut(me, me_name).unignore(other);
        self.mark_dirty(me);
        self.persist();
    }

    /// Append a player report to the local report log.
    pub fn report(
        &mut self,
        me: Uuid,
        me_name: &str,
        target_uuid: Uuid,
        reason: &str,
    ) -> Result<(), String> {
        if target_uuid == me {
            return Err(FriendError::SelfAction.message().to_string());
        }
        let target = self
            .resolve(target_uuid)
            .unwrap_or_else(|| PlayerRef::new(target_uuid, short_uuid(target_uuid)));
        let clean_reason = match filter_chat_text(reason) {
            Ok(text) => text,
            Err(_) => "(no reason given)".to_string(),
        };
        let clean_reason: String = clean_reason.chars().take(MAX_REPORT_CHARS).collect();
        let clean_reason = clean_reason.replace(['\n', '\r'], " ");
        let line = format!(
            "unix={} reporter={} ({}) target={} ({}) reason={}\n",
            unix_secs(),
            me_name.replace(['\n', '\r'], " "),
            me,
            target.name.replace(['\n', '\r'], " "),
            target.uuid,
            clean_reason
        );
        if let Some(parent) = self.report_path.parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = fs::create_dir_all(parent);
        }
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.report_path)
            .map_err(|_| "Could not open the report log.".to_string())?;
        file.write_all(line.as_bytes())
            .map_err(|_| "Could not write to the report log.".to_string())?;
        Ok(())
    }

    // ------------------------------------------------------------------
    // Party
    // ------------------------------------------------------------------

    fn cleanup_old_party(&mut self, old_party: Option<PartyId>) {
        if let Some(id) = old_party
            && self.save.parties.party(id).is_none()
        {
            self.save.quests.remove_party(id);
        }
    }

    pub fn party_invite(
        &mut self,
        me: Uuid,
        me_name: &str,
        target_uuid: Uuid,
        world: &str,
    ) -> Result<(), String> {
        if target_uuid == me {
            return Err(PartyError::SelfInvite.message().to_string());
        }
        let target = self
            .resolve(target_uuid)
            .ok_or_else(|| FriendError::NotFound.message().to_string())?;
        let my_profile = self.save.profiles.get(&me).cloned().unwrap_or_default();
        let their_profile = self
            .save
            .profiles
            .get(&target.uuid)
            .cloned()
            .unwrap_or_default();
        if my_profile.is_blocked(target.uuid) || their_profile.is_blocked(me) {
            return Err("You cannot invite that player.".to_string());
        }
        if !(my_profile.is_friend(target.uuid) && their_profile.is_friend(me)) {
            return Err("You can only invite friends to your party.".to_string());
        }
        self.save
            .parties
            .invite(PlayerRef::new(me, me_name), target.uuid, world)
            .map_err(|e| e.message().to_string())?;
        self.profile_mut(me, me_name);
        self.push_notice(
            target.uuid,
            SocialNotice::info(format!(
                "{me_name} invited you to a party. Open the social page to accept."
            )),
        );
        self.mark_all_online_dirty();
        self.persist();
        Ok(())
    }

    pub fn accept_party_invite(
        &mut self,
        me: Uuid,
        me_name: &str,
        world: &str,
    ) -> Result<Party, String> {
        let old_party = self.save.parties.party_of_id(me);
        let party = self
            .save
            .parties
            .accept_invite(PlayerRef::new(me, me_name), world)
            .map_err(|e| e.message().to_string())?;
        if old_party != Some(party.id) {
            self.cleanup_old_party(old_party);
        }
        if let Some(leader) = party.leader_name()
            && party.leader != me
        {
            self.push_notice(
                party.leader,
                SocialNotice::info(format!("{me_name} joined your party.")),
            );
        }
        let _ = world;
        self.mark_all_online_dirty();
        self.persist();
        Ok(party)
    }

    pub fn decline_party_invite(&mut self, me: Uuid) -> Result<(), String> {
        if self.save.parties.decline_invite(me) {
            self.mark_dirty(me);
            self.persist();
            Ok(())
        } else {
            Err(PartyError::NoInvite.message().to_string())
        }
    }

    pub fn leave_party(&mut self, me: Uuid) -> Result<(), String> {
        let Some(result) = self.save.parties.leave(me) else {
            return Err("You are not in a party.".to_string());
        };
        if let PartyLeave::Disbanded { party_id, .. } = &result {
            self.save.quests.remove_party(*party_id);
        }
        self.mark_all_online_dirty();
        self.persist();
        Ok(())
    }

    pub fn kick_party_member(&mut self, me: Uuid, target: Uuid) -> Result<(), String> {
        let (_, kicked) = self
            .save
            .parties
            .kick(me, target)
            .map_err(|e| e.message().to_string())?;
        self.push_notice(
            kicked.uuid,
            SocialNotice::info("You were removed from the party."),
        );
        self.mark_all_online_dirty();
        self.persist();
        Ok(())
    }

    pub fn promote_party_leader(&mut self, me: Uuid, target: Uuid) -> Result<(), String> {
        self.save
            .parties
            .promote(me, target)
            .map_err(|e| e.message().to_string())?;
        self.push_notice(
            target,
            SocialNotice::info("You are now the party leader."),
        );
        self.mark_all_online_dirty();
        self.persist();
        Ok(())
    }

    pub fn join_party_code(
        &mut self,
        me: Uuid,
        me_name: &str,
        code: &str,
        world: &str,
    ) -> Result<Party, String> {
        let old_party = self.save.parties.party_of_id(me);
        let party = self
            .save
            .parties
            .join_by_code(code, PlayerRef::new(me, me_name), world)
            .map_err(|e| e.message().to_string())?;
        if old_party != Some(party.id) {
            self.cleanup_old_party(old_party);
        }
        let notice = SocialNotice::info(format!("{me_name} joined the party."));
        for member in &party.members {
            if member.uuid != me {
                self.push_notice(member.uuid, notice.clone());
            }
        }
        self.mark_all_online_dirty();
        self.persist();
        Ok(party)
    }

    /// Validate "join friend": the target must be a mutual friend in game.
    pub fn join_friend_target(&self, me: Uuid, target_uuid: Uuid) -> Result<PlayerRef, String> {
        if target_uuid == me {
            return Err("You cannot join yourself.".to_string());
        }
        let target = self
            .resolve(target_uuid)
            .ok_or_else(|| "That friend is not online.".to_string())?;
        if !self.are_friends(me, target_uuid) && !self.save.profiles.get(&me).is_some_and(|p| p.is_friend(target_uuid)) {
            return Err("You can only join friends.".to_string());
        }
        if !self.chat_visible_between(me, target_uuid) {
            return Err("You cannot join that player.".to_string());
        }
        if !self.online.get(&target_uuid).is_some_and(|p| p.in_game) {
            return Err(format!("{} is not in game right now.", target.name));
        }
        Ok(target)
    }

    /// Count one monster kill for the killer's party quest. Returns the
    /// update so the caller or this manager can send notices.
    pub fn record_party_kill(
        &mut self,
        killer: Uuid,
        kill_id: Uuid,
        killer_name: &str,
    ) -> Option<PartyQuestUpdate> {
        let party = self.save.parties.party_of(killer).cloned()?;
        let update = self.save.quests.record_kill(
            &party,
            killer,
            OVERWORLD_WORLD,
            kill_id,
            killer_name,
            PARTY_HUNT_QUEST_ID,
            PARTY_HUNT_GOAL,
        )?;
        if matches!(update, PartyQuestUpdate::Completed { .. }) {
            let notice = SocialNotice::info(update.notice());
            self.push_notice_to_party(&party, &notice);
        }
        self.mark_all_online_dirty();
        self.persist();
        Some(update)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempFiles {
        save: PathBuf,
        report: PathBuf,
    }

    impl TempFiles {
        fn new() -> Self {
            let base = std::env::temp_dir().join(format!(
                "amalgam-social-test-{}",
                Uuid::new_v4()
            ));
            fs::create_dir_all(&base).unwrap();
            Self {
                save: base.join("social.json"),
                report: base.join("social_reports.log"),
            }
        }
    }

    impl Drop for TempFiles {
        fn drop(&mut self) {
            if let Some(dir) = self.save.parent() {
                let _ = fs::remove_dir_all(dir);
            }
        }
    }

    fn manager(files: &TempFiles) -> SocialManager {
        SocialManager::load_from(&files.save, &files.report, "Amalgam Test")
    }

    fn presence(n: u128, name: &str) -> PlayerPresence {
        PlayerPresence {
            uuid: Uuid::from_u128(n),
            name: name.to_string(),
            in_game: true,
        }
    }

    fn make_friends(m: &mut SocialManager, a: PlayerPresence, b: PlayerPresence) {
        m.sync_presence(&[a.clone(), b.clone()]);
        m.send_friend_request(a.uuid, &a.name, &b.name).unwrap();
        m.accept_friend(b.uuid, &b.name, a.uuid).unwrap();
    }

    #[test]
    fn friend_request_accept_decline_and_save_reload() {
        let files = TempFiles::new();
        let mut m = manager(&files);
        let alice = presence(1, "Alice");
        let bob = presence(2, "Bob");
        let carol = presence(3, "Carol");
        m.sync_presence(&[alice.clone(), bob.clone(), carol.clone()]);

        m.send_friend_request(alice.uuid, "Alice", "bob").unwrap();
        assert!(m.profile(alice.uuid).unwrap().has_outgoing_request(bob.uuid));
        assert!(m.profile(bob.uuid).unwrap().has_incoming_request(alice.uuid));
        let notices = m.take_notices(bob.uuid);
        assert!(notices.iter().any(|n| n.text.contains("Alice")));

        m.accept_friend(bob.uuid, "Bob", alice.uuid).unwrap();
        assert!(m.are_friends(alice.uuid, bob.uuid));
        assert!(m.profile(alice.uuid).unwrap().outgoing_requests().is_empty());
        assert!(m.take_notices(alice.uuid).iter().any(|n| n.text.contains("accepted")));

        // Duplicate request is refused.
        assert!(m.send_friend_request(alice.uuid, "Alice", "Bob").is_err());

        // Decline works from both directions.
        m.send_friend_request(alice.uuid, "Alice", "Carol").unwrap();
        m.decline_friend(carol.uuid, "Carol", alice.uuid).unwrap();
        assert!(!m.profile(carol.uuid).unwrap().is_friend(alice.uuid));
        assert!(m.profile(alice.uuid).unwrap().outgoing_requests().is_empty());

        // Save and reload with a fresh manager.
        drop(m);
        let mut reloaded = manager(&files);
        assert!(reloaded.are_friends(alice.uuid, bob.uuid));
        reloaded.sync_presence(&[alice.clone(), bob.clone(), carol.clone()]);
        reloaded.remove_friend(alice.uuid, "Alice", bob.uuid);
        assert!(!reloaded.are_friends(alice.uuid, bob.uuid));
        assert!(reloaded.profile(bob.uuid).unwrap().friends().is_empty());
    }

    #[test]
    fn offline_names_requests_self_and_unknown_players() {
        let files = TempFiles::new();
        let mut m = manager(&files);
        let alice = presence(1, "Alice");
        let bob = presence(2, "Bob");
        m.sync_presence(&[alice.clone(), bob.clone()]);
        // Bob has logged off; his name is still known from the save.
        m.sync_presence(&[alice.clone()]);
        m.send_friend_request(alice.uuid, "Alice", "BOB").unwrap();
        assert!(m.profile(bob.uuid).unwrap().has_incoming_request(alice.uuid));
        assert!(matches!(m.find_by_name("bob"), Ok(p) if p.uuid == bob.uuid));
        assert_eq!(m.find_by_name("Nobody"), Err(FriendError::NotFound));
        assert!(m.send_friend_request(alice.uuid, "Alice", "Alice").is_err());
        assert!(m.send_friend_request(alice.uuid, "Alice", "bad name!").is_err());
    }

    #[test]
    fn block_and_ignore_hide_chat_and_save() {
        let files = TempFiles::new();
        let mut m = manager(&files);
        let alice = presence(1, "Alice");
        let bob = presence(2, "Bob");
        make_friends(&mut m, alice.clone(), bob.clone());
        assert!(m.chat_visible_between(alice.uuid, bob.uuid));

        m.ignore(alice.uuid, "Alice", bob.uuid);
        assert!(!m.chat_visible_between(alice.uuid, bob.uuid));
        assert!(!m.chat_visible_between(bob.uuid, alice.uuid));
        assert!(m.are_friends(alice.uuid, bob.uuid));
        m.unignore(alice.uuid, "Alice", bob.uuid);
        assert!(m.chat_visible_between(alice.uuid, bob.uuid));

        m.block(alice.uuid, "Alice", bob.uuid).unwrap();
        assert!(!m.chat_visible_between(alice.uuid, bob.uuid));
        assert!(!m.chat_visible_between(bob.uuid, alice.uuid));
        assert!(!m.are_friends(alice.uuid, bob.uuid));
        assert!(m.profile(alice.uuid).unwrap().is_blocked(bob.uuid));
        assert!(!m.profile(bob.uuid).unwrap().is_friend(alice.uuid));
        // A blocked player cannot send a friend request.
        assert!(m.send_friend_request(bob.uuid, "Bob", "Alice").is_err());
        assert!(m.party_invite(bob.uuid, "Bob", alice.uuid, OVERWORLD_WORLD).is_err());
        assert!(m.block(alice.uuid, "Alice", alice.uuid).is_err());

        drop(m);
        let mut reloaded = manager(&files);
        assert!(reloaded.profile(alice.uuid).unwrap().is_blocked(bob.uuid));
        assert!(!reloaded.chat_visible_between(alice.uuid, bob.uuid));
        reloaded.unblock(alice.uuid, "Alice", bob.uuid);
        assert!(reloaded.chat_visible_between(alice.uuid, bob.uuid));
    }

    #[test]
    fn party_invite_accept_kick_leader_and_code_limits() {
        let files = TempFiles::new();
        let mut m = manager(&files);
        let alice = presence(1, "Alice");
        let bob = presence(2, "Bob");
        let carol = presence(3, "Carol");
        m.sync_presence(&[alice.clone(), bob.clone(), carol.clone()]);
        make_friends(&mut m, alice.clone(), bob.clone());

        // Only friends can be invited.
        assert!(m.party_invite(alice.uuid, "Alice", carol.uuid, OVERWORLD_WORLD).is_err());
        m.party_invite(alice.uuid, "Alice", bob.uuid, OVERWORLD_WORLD).unwrap();
        let party = m.accept_party_invite(bob.uuid, "Bob", OVERWORLD_WORLD).unwrap();
        assert_eq!(party.len(), 2);
        assert_eq!(party.leader, alice.uuid);
        let code = party.code.clone();

        // Members cannot kick or promote; the leader can.
        assert!(m.kick_party_member(bob.uuid, alice.uuid).is_err());
        assert!(m.promote_party_leader(bob.uuid, alice.uuid).is_err());
        m.join_party_code(carol.uuid, "Carol", &code, OVERWORLD_WORLD).unwrap();
        assert_eq!(m.party_of(alice.uuid).unwrap().len(), 3);
        m.promote_party_leader(alice.uuid, bob.uuid).unwrap();
        assert_eq!(m.party_of(alice.uuid).unwrap().leader, bob.uuid);
        m.kick_party_member(bob.uuid, carol.uuid).unwrap();
        assert!(m.party_of(carol.uuid).is_none());
        assert!(m.take_notices(carol.uuid).iter().any(|n| n.text.contains("removed")));
        assert!(m.join_party_code(carol.uuid, "Carol", "BADCODE1", OVERWORLD_WORLD).is_err());

        // Fill the party to 8 players, then the 9th is refused.
        let mut all = vec![alice.clone(), bob.clone(), carol.clone()];
        for n in 10..=15u128 {
            all.push(presence(n, &format!("Player{n}")));
        }
        m.sync_presence(&all);
        for n in 10..=15u128 {
            let name = format!("Player{n}");
            m.join_party_code(Uuid::from_u128(n), &name, &code, OVERWORLD_WORLD).unwrap();
        }
        assert_eq!(m.party_of(alice.uuid).unwrap().len(), MAX_PARTY_SIZE);
        let extra = presence(16, "Player16");
        all.push(extra.clone());
        m.sync_presence(&all);
        let err = m
            .join_party_code(extra.uuid, "Player16", &code, OVERWORLD_WORLD)
            .unwrap_err();
        assert!(err.contains("full"));

        // Leave and disband: the last member leaving removes the party.
        for n in 10..=15u128 {
            let _ = m.leave_party(Uuid::from_u128(n));
        }
        m.leave_party(alice.uuid).unwrap();
        assert_eq!(m.party_of(bob.uuid).unwrap().len(), 1);
        m.leave_party(bob.uuid).unwrap();
        assert!(m.party_of(bob.uuid).is_none());

        // Reload keeps a party and its invite code.
        m.party_invite(alice.uuid, "Alice", bob.uuid, OVERWORLD_WORLD).unwrap();
        let saved = m.accept_party_invite(bob.uuid, "Bob", OVERWORLD_WORLD).unwrap();
        drop(m);
        let reloaded = manager(&files);
        let party = reloaded.party_of(alice.uuid).unwrap();
        assert_eq!(party.members.len(), 2);
        assert_eq!(party.code, saved.code);
    }

    #[test]
    fn snapshot_shows_status_health_invite_code_and_quest() {
        let files = TempFiles::new();
        let mut m = manager(&files);
        let alice = presence(1, "Alice");
        let bob = presence(2, "Bob");
        let carol = presence(3, "Carol");
        make_friends(&mut m, alice.clone(), bob.clone());
        m.sync_presence(&[alice.clone(), bob.clone(), carol.clone()]);
        m.party_invite(alice.uuid, "Alice", bob.uuid, OVERWORLD_WORLD).unwrap();
        m.accept_party_invite(bob.uuid, "Bob", OVERWORLD_WORLD).unwrap();

        let snap = m.build_snapshot(alice.uuid, "Alice", |uuid| {
            (uuid == bob.uuid).then_some(0.25)
        });
        assert_eq!(snap.self_name, "Alice");
        assert_eq!(snap.world, OVERWORLD_WORLD);
        let friend = snap.friend(bob.uuid).unwrap();
        assert!(friend.status.is_in_game());
        match &friend.status {
            FriendStatus::InGame { server, world } => {
                assert_eq!(server, "Amalgam Test");
                assert_eq!(world, OVERWORLD_WORLD);
            }
            other => panic!("unexpected status {other:?}"),
        }
        let party = snap.party.as_ref().unwrap();
        assert_eq!(party.code.len(), PARTY_CODE_LEN);
        assert_eq!(snap.invite_code(), Some(party.code.as_str()));
        assert_eq!(snap.party_member(alice.uuid).unwrap().health_percent, 1.0);
        assert_eq!(snap.party_member(bob.uuid).unwrap().health_percent, 0.25);
        assert!(!snap.party_member(bob.uuid).unwrap().is_leader);
        let quest = snap.party_quest.as_ref().unwrap();
        assert_eq!(quest.progress, 0);
        assert_eq!(quest.goal, PARTY_HUNT_GOAL);
        assert!(snap.online_players.iter().any(|p| p.name == "Carol"));
        assert!(!snap.online_players.iter().any(|p| p.uuid == alice.uuid));
    }

    #[test]
    fn party_quest_counts_no_double_and_notices_once() {
        let files = TempFiles::new();
        let mut m = manager(&files);
        let alice = presence(1, "Alice");
        let bob = presence(2, "Bob");
        make_friends(&mut m, alice.clone(), bob.clone());
        m.party_invite(alice.uuid, "Alice", bob.uuid, OVERWORLD_WORLD).unwrap();
        m.accept_party_invite(bob.uuid, "Bob", OVERWORLD_WORLD).unwrap();
        let _ = m.take_notices(alice.uuid);
        let _ = m.take_notices(bob.uuid);

        let first_kill = Uuid::from_u128(5000);
        assert!(m.record_party_kill(alice.uuid, first_kill, "Alice").is_some());
        assert!(m.record_party_kill(bob.uuid, first_kill, "Bob").is_none());
        // Progress notices are not pushed; only completion is.
        assert!(m.take_notices(alice.uuid).is_empty());
        assert_eq!(
            m.party_quest_progress(m.party_of(alice.uuid).unwrap().id)
                .unwrap()
                .progress,
            1
        );

        for i in 1..PARTY_HUNT_GOAL {
            let update = m
                .record_party_kill(
                    if i % 2 == 1 { bob.uuid } else { alice.uuid },
                    Uuid::from_u128(5000 + i as u128),
                    if i % 2 == 1 { "Bob" } else { "Alice" },
                )
                .unwrap();
            if i + 1 < PARTY_HUNT_GOAL {
                assert!(matches!(update, PartyQuestUpdate::Progress { .. }));
            } else {
                assert!(matches!(update, PartyQuestUpdate::Completed { .. }));
            }
        }
        for p in [alice.uuid, bob.uuid] {
            let notices = m.take_notices(p);
            assert_eq!(notices.len(), 1);
            assert!(notices[0].text.contains("finished"));
            assert!(notices[0].text.contains("10/10"));
            // Only one notice even if kills keep coming.
            assert!(m.record_party_kill(p, Uuid::from_u128(9000 + p.as_u128()), "X").is_none());
            assert!(m.take_notices(p).is_empty());
        }
        let snap = m.build_snapshot(bob.uuid, "Bob", |_| Some(1.0));
        assert!(snap.party_quest.as_ref().unwrap().completed);
    }

    #[test]
    fn chat_rate_limit_blocks_fifth_message_and_is_per_player() {
        let files = TempFiles::new();
        let mut m = manager(&files);
        let alice = Uuid::from_u128(1);
        let bob = Uuid::from_u128(2);
        for _ in 0..CHAT_RATE_LIMIT {
            assert_eq!(m.check_chat_rate(alice), Ok(()));
        }
        assert_eq!(m.check_chat_rate(alice), Err(ChatReject::RateLimited));
        assert_eq!(m.check_chat_rate(bob), Ok(()));
    }

    #[test]
    fn report_is_appended_to_the_local_log() {
        let files = TempFiles::new();
        let mut m = manager(&files);
        let alice = presence(1, "Alice");
        let bob = presence(2, "Bob");
        m.sync_presence(&[alice.clone(), bob.clone()]);
        m.report(alice.uuid, "Alice", bob.uuid, "spamming\nsecond line")
            .unwrap();
        m.report(alice.uuid, "Alice", bob.uuid, "").unwrap();
        assert!(m.report(alice.uuid, "Alice", alice.uuid, "x").is_err());
        let log = fs::read_to_string(&files.report).unwrap();
        let lines: Vec<&str> = log.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("reporter=Alice"));
        assert!(lines[0].contains("target=Bob"));
        assert!(lines[0].contains("spamming second line"));
        assert!(lines[1].contains("(no reason given)"));
    }

    #[test]
    fn join_friend_requires_friend_in_game() {
        let files = TempFiles::new();
        let mut m = manager(&files);
        let alice = presence(1, "Alice");
        let bob = presence(2, "Bob");
        let carol = presence(3, "Carol");
        make_friends(&mut m, alice.clone(), bob.clone());
        m.sync_presence(&[alice.clone(), bob.clone(), carol.clone()]);
        assert_eq!(m.join_friend_target(alice.uuid, bob.uuid).unwrap().name, "Bob");
        // Not a friend.
        assert!(m.join_friend_target(alice.uuid, carol.uuid).is_err());
        // Friend offline.
        m.sync_presence(&[alice.clone(), carol.clone()]);
        assert!(m.join_friend_target(alice.uuid, bob.uuid).is_err());
    }
}
