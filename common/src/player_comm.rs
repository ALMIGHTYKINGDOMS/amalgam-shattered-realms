//! Player proximity voice, channels, mute list and emote definitions.
//!
//! The logic here is shared between the server (routing) and the client
//! (settings, HUD and playback gain). All functions are pure so they can be
//! tested without opening any audio device.

use serde::{Deserialize, Serialize};

/// Voice and text channels available to players.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CommChannel {
    /// Nearby players only.
    Proximity,
    /// Members of the player's current party/group.
    Party,
    /// Members of the player's kingdom.
    Kingdom,
    /// Friends of the player (online friends, regardless of distance).
    Friends,
}

impl CommChannel {
    pub const ALL: [Self; 4] = [
        Self::Proximity,
        Self::Party,
        Self::Kingdom,
        Self::Friends,
    ];

    /// Cycle to the next channel (used by the channel switch key).
    pub fn next(self) -> Self {
        match self {
            Self::Proximity => Self::Party,
            Self::Party => Self::Kingdom,
            Self::Kingdom => Self::Friends,
            Self::Friends => Self::Proximity,
        }
    }

    pub fn name_key(self) -> &'static str {
        match self {
            Self::Proximity => "hud-comm-channel-proximity",
            Self::Party => "hud-comm-channel-party",
            Self::Kingdom => "hud-comm-channel-kingdom",
            Self::Friends => "hud-comm-channel-friends",
        }
    }

    /// The corresponding text chat channel.
    pub fn social_channel(self) -> crate::social::SocialChannel {
        match self {
            Self::Proximity => crate::social::SocialChannel::Local,
            Self::Party => crate::social::SocialChannel::Party,
            Self::Friends => crate::social::SocialChannel::Friends,
            // Kingdom text is not an overworld social channel; use World.
            Self::Kingdom => crate::social::SocialChannel::World,
        }
    }
}

impl Default for CommChannel {
    fn default() -> Self { Self::Proximity }
}

/// Voice is at full volume inside this distance (in blocks).
pub const VOICE_FULL_RANGE: f32 = 4.0;
/// Voice is silent at and beyond this distance (in blocks).
pub const VOICE_MAX_RANGE: f32 = 40.0;

/// Distance falloff for proximity voice.
///
/// Returns a gain in `0.0..=1.0`. Full gain within [`VOICE_FULL_RANGE`], then
/// linear falloff to zero at [`VOICE_MAX_RANGE`], and exactly zero beyond.
pub fn voice_falloff(distance: f32) -> f32 {
    if !distance.is_finite() || distance >= VOICE_MAX_RANGE {
        return 0.0;
    }
    if distance <= VOICE_FULL_RANGE {
        return 1.0;
    }
    let span = VOICE_MAX_RANGE - VOICE_FULL_RANGE;
    (1.0 - (distance - VOICE_FULL_RANGE) / span).clamp(0.0, 1.0)
}

/// Routing context for a listener relative to the speaker.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VoiceContext {
    pub in_party: bool,
    pub in_kingdom: bool,
    pub in_friends: bool,
}

/// Decide whether a voice packet from a speaker on `channel` reaches a
/// listener, and at what gain. Proximity uses distance falloff, while party
/// and kingdom channels have no distance falloff.
pub fn route_voice(channel: CommChannel, context: VoiceContext, distance: f32) -> Option<f32> {
    match channel {
        CommChannel::Proximity => {
            let gain = voice_falloff(distance);
            (gain > 0.0).then_some(gain)
        },
        CommChannel::Party => context.in_party.then_some(1.0),
        CommChannel::Kingdom => context.in_kingdom.then_some(1.0),
        CommChannel::Friends => context.in_friends.then_some(1.0),
    }
}

/// Case-insensitive player name mute list, saved in client settings.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MuteList {
    names: Vec<String>,
}

impl MuteList {
    pub fn names(&self) -> &[String] { &self.names }

    /// Add a player name. Returns true if it was not already muted.
    pub fn add(&mut self, name: &str) -> bool {
        let normalized = normalize_name(name);
        if normalized.is_empty() || self.names.iter().any(|n| n == &normalized) {
            return false;
        }
        self.names.push(normalized);
        true
    }

    /// Remove a player name. Returns true if it was muted.
    pub fn remove(&mut self, name: &str) -> bool {
        let normalized = normalize_name(name);
        let before = self.names.len();
        self.names.retain(|n| n != &normalized);
        before != self.names.len()
    }

    pub fn is_muted(&self, name: &str) -> bool {
        let normalized = normalize_name(name);
        !normalized.is_empty() && self.names.iter().any(|n| n == &normalized)
    }

    pub fn clear(&mut self) { self.names.clear(); }
}

fn normalize_name(name: &str) -> String { name.trim().to_lowercase() }

/// Combined listener check for voice: master voice off, voice fully off and
/// the mute list all suppress voice before channel routing is considered.
pub fn hear_voice(
    voice_enabled: bool,
    master_enabled: bool,
    muted: &MuteList,
    speaker_name: &str,
    channel: CommChannel,
    context: VoiceContext,
    distance: f32,
) -> Option<f32> {
    if !voice_enabled || !master_enabled || muted.is_muted(speaker_name) {
        return None;
    }
    route_voice(channel, context, distance)
}

/// A communication request from a player entity.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum CommAction {
    /// Text chat on a channel.
    Chat { channel: CommChannel, text: String },
    /// Push-to-talk state change on a channel.
    VoiceState { channel: CommChannel, talking: bool },
    /// One packet of mono PCM voice samples.
    VoiceFrame { channel: CommChannel, samples: Vec<i16> },
    /// Play a short emote animation.
    Emote(Emote),
}

/// The twelve emotes on the emote wheel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Emote {
    Wave,
    Bow,
    Cheer,
    Laugh,
    Shrug,
    Salute,
    Point,
    Dance,
    Clap,
    Flex,
    Beckon,
    Facepalm,
}

impl Emote {
    pub const ALL: [Self; 12] = [
        Self::Wave,
        Self::Bow,
        Self::Cheer,
        Self::Laugh,
        Self::Shrug,
        Self::Salute,
        Self::Point,
        Self::Dance,
        Self::Clap,
        Self::Flex,
        Self::Beckon,
        Self::Facepalm,
    ];

    pub fn from_index(index: usize) -> Self { Self::ALL[index % Self::ALL.len()] }

    pub fn name_key(self) -> &'static str {
        match self {
            Self::Wave => "hud-comm-emote-wave",
            Self::Bow => "hud-comm-emote-bow",
            Self::Cheer => "hud-comm-emote-cheer",
            Self::Laugh => "hud-comm-emote-laugh",
            Self::Shrug => "hud-comm-emote-shrug",
            Self::Salute => "hud-comm-emote-salute",
            Self::Point => "hud-comm-emote-point",
            Self::Dance => "hud-comm-emote-dance",
            Self::Clap => "hud-comm-emote-clap",
            Self::Flex => "hud-comm-emote-flex",
            Self::Beckon => "hud-comm-emote-beckon",
            Self::Facepalm => "hud-comm-emote-facepalm",
        }
    }

    /// Short animation length on the character figure, in seconds.
    pub fn duration_secs(self) -> f32 {
        match self {
            Self::Wave | Self::Salute | Self::Point | Self::Beckon => 1.6,
            Self::Bow | Self::Shrug => 1.4,
            Self::Cheer | Self::Laugh | Self::Dance | Self::Clap | Self::Flex | Self::Facepalm => {
                2.0
            }
        }
    }

    /// Text line shown in chat and as a speech bubble for this emote.
    pub fn text_line(self, name: &str) -> String {
        let action = match self {
            Self::Wave => "waves hello",
            Self::Bow => "bows",
            Self::Cheer => "cheers",
            Self::Laugh => "laughs",
            Self::Shrug => "shrugs",
            Self::Salute => "salutes",
            Self::Point => "points ahead",
            Self::Dance => "dances",
            Self::Clap => "claps",
            Self::Flex => "flexes",
            Self::Beckon => "beckons",
            Self::Facepalm => "slaps their forehead",
        };
        let punct = if matches!(self, Self::Cheer) { "!" } else { "." };
        format!("{name} {action}{punct}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_falloff_is_full_near_and_silent_past_range() {
        assert_eq!(voice_falloff(0.0), 1.0);
        assert_eq!(voice_falloff(VOICE_FULL_RANGE), 1.0);
        let mid = (VOICE_FULL_RANGE + VOICE_MAX_RANGE) / 2.0;
        assert!((voice_falloff(mid) - 0.5).abs() < 1e-5);
        let near = voice_falloff(VOICE_FULL_RANGE + 1.0);
        let far = voice_falloff(VOICE_FULL_RANGE + 10.0);
        assert!(near > far && far > 0.0);
        assert_eq!(voice_falloff(VOICE_MAX_RANGE), 0.0);
        assert_eq!(voice_falloff(VOICE_MAX_RANGE + 100.0), 0.0);
        assert_eq!(voice_falloff(f32::NAN), 0.0);
        assert_eq!(voice_falloff(f32::INFINITY), 0.0);
    }

    #[test]
    fn channel_routing_uses_distance_only_for_proximity() {
        let party = VoiceContext {
            in_party: true,
            in_kingdom: false,
            in_friends: false,
        };
        let kingdom = VoiceContext {
            in_party: false,
            in_kingdom: true,
            in_friends: false,
        };
        let friend = VoiceContext {
            in_party: false,
            in_kingdom: false,
            in_friends: true,
        };
        let stranger = VoiceContext::default();

        assert_eq!(route_voice(CommChannel::Friends, friend, 1000.0), Some(1.0));
        assert_eq!(route_voice(CommChannel::Friends, party, 0.0), None);
        assert_eq!(route_voice(CommChannel::Friends, stranger, 0.0), None);

        assert_eq!(route_voice(CommChannel::Proximity, stranger, 0.0), Some(1.0));
        assert!(route_voice(CommChannel::Proximity, party, 20.0).is_some());
        assert_eq!(route_voice(CommChannel::Proximity, party, VOICE_MAX_RANGE), None);

        assert_eq!(route_voice(CommChannel::Party, party, 1000.0), Some(1.0));
        assert_eq!(route_voice(CommChannel::Party, kingdom, 0.0), None);
        assert_eq!(route_voice(CommChannel::Kingdom, kingdom, 1000.0), Some(1.0));
        assert_eq!(route_voice(CommChannel::Kingdom, party, 0.0), None);
        assert_eq!(route_voice(CommChannel::Party, stranger, 0.0), None);
        assert_eq!(route_voice(CommChannel::Kingdom, stranger, 0.0), None);
    }

    #[test]
    fn mute_list_is_case_insensitive_and_deduplicates() {
        let mut muted = MuteList::default();
        assert!(muted.add("  Alice "));
        assert!(!muted.add("alice"));
        assert!(muted.is_muted("ALICE"));
        assert!(muted.is_muted(" alice "));
        assert!(!muted.is_muted("bob"));
        assert!(!muted.add(""));
        assert!(muted.add("Bob"));
        assert_eq!(muted.names().len(), 2);
        assert!(muted.remove("ALICE"));
        assert!(!muted.is_muted("alice"));
        assert!(!muted.remove("alice"));
        assert!(muted.is_muted("bob"));
    }

    #[test]
    fn muted_or_master_off_blocks_voice_on_all_channels() {
        let mut muted = MuteList::default();
        muted.add("alice");
        let party = VoiceContext {
            in_party: true,
            in_kingdom: true,
            in_friends: true,
        };
        assert_eq!(
            hear_voice(true, true, &muted, "alice", CommChannel::Party, party, 0.0),
            None
        );
        assert_eq!(
            hear_voice(false, true, &muted, "bob", CommChannel::Party, party, 0.0),
            None
        );
        assert_eq!(
            hear_voice(true, false, &muted, "bob", CommChannel::Party, party, 0.0),
            None
        );
        assert_eq!(
            hear_voice(true, true, &muted, "bob", CommChannel::Party, party, 0.0),
            Some(1.0)
        );
    }

    #[test]
    fn channel_and_emote_tables_are_complete() {
        assert_eq!(CommChannel::Proximity.next(), CommChannel::Party);
        assert_eq!(CommChannel::Party.next(), CommChannel::Kingdom);
        assert_eq!(CommChannel::Kingdom.next(), CommChannel::Friends);
        assert_eq!(CommChannel::Friends.next(), CommChannel::Proximity);
        assert_eq!(Emote::ALL.len(), 12);
        assert_eq!(Emote::from_index(12), Emote::Wave);
        assert!(Emote::ALL.iter().all(|e| e.duration_secs() > 0.0));
        let mut lines: Vec<_> = Emote::ALL.iter().map(|e| e.text_line("Ann")).collect();
        lines.sort();
        lines.dedup();
        assert_eq!(lines.len(), 12);
        assert!(Emote::ALL.iter().all(|e| e.text_line("Ann").contains("Ann")));
        assert_eq!(CommChannel::Friends.social_channel(), crate::social::SocialChannel::Friends);
    }
}
