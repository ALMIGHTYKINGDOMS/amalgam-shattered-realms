use common::player_comm::{CommChannel, MuteList};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Where push-to-talk voice is sent: the party or online friends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VoiceTarget {
    Party,
    Friends,
}

impl Default for VoiceTarget {
    fn default() -> Self { Self::Party }
}

impl VoiceTarget {
    pub fn next(self) -> Self {
        match self {
            Self::Party => Self::Friends,
            Self::Friends => Self::Party,
        }
    }

    /// The voice channel used for push-to-talk and voice frames.
    pub fn channel(self) -> CommChannel {
        match self {
            Self::Party => CommChannel::Party,
            Self::Friends => CommChannel::Friends,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Party => "Party",
            Self::Friends => "Friends",
        }
    }
}

/// Voice chat settings saved in `settings.ron`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct VoiceSettings {
    /// Master switch that turns voice chat fully off when false.
    pub voice_enabled: bool,
    /// Master voice on/off for playback and capture.
    pub master_enabled: bool,
    /// Master voice output volume (0.0..=1.0).
    pub master_volume: f32,
    /// Players whose voice and chat are muted, by player name.
    pub muted: MuteList,
    /// Push-to-talk target: party or friends.
    pub target: VoiceTarget,
    /// Mute every other player's voice while keeping the mic usable.
    pub mute_all: bool,
    /// Per-player output volume multipliers (0.0..=1.0), keyed by lower-case name.
    pub player_volume: BTreeMap<String, f32>,
}

impl Default for VoiceSettings {
    fn default() -> Self {
        Self {
            voice_enabled: true,
            master_enabled: true,
            master_volume: 0.8,
            muted: MuteList::default(),
            target: VoiceTarget::default(),
            mute_all: false,
            player_volume: BTreeMap::new(),
        }
    }
}

fn normalize_name(name: &str) -> String { name.trim().to_lowercase() }

impl VoiceSettings {
    /// True only when voice is fully enabled, master voice is on, mute all is
    /// off and master volume > 0.
    pub fn voice_active(&self) -> bool {
        self.voice_enabled && self.master_enabled && !self.mute_all && self.master_volume > 0.0
    }

    /// Effective playback gain for a voice packet's distance gain.
    pub fn output_gain(&self, distance_gain: f32) -> f32 {
        if self.voice_active() {
            (distance_gain * self.master_volume).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Volume multiplier for one player (1.0 when never changed).
    pub fn player_volume(&self, name: &str) -> f32 {
        self.player_volume
            .get(&normalize_name(name))
            .copied()
            .unwrap_or(1.0)
            .clamp(0.0, 1.0)
    }

    /// Set one player's volume, clamped to 0.0..=1.0.
    pub fn set_player_volume(&mut self, name: &str, volume: f32) {
        let key = normalize_name(name);
        if key.is_empty() {
            return;
        }
        let volume = if volume.is_finite() {
            volume.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self.player_volume.insert(key, volume);
    }

    /// Step a player's volume up or down and return the new value.
    pub fn adjust_player_volume(&mut self, name: &str, delta: f32) -> f32 {
        let current = self.player_volume(name);
        let next = if delta.is_finite() {
            (current + delta).clamp(0.0, 1.0)
        } else {
            current
        };
        self.set_player_volume(name, next);
        next
    }

    /// True when the player's voice is muted through the mute list.
    pub fn is_player_muted(&self, name: &str) -> bool { self.muted.is_muted(name) }

    /// Toggle mute for one player. Returns true when the player is now muted.
    pub fn toggle_player_muted(&mut self, name: &str) -> bool {
        if self.muted.is_muted(name) {
            self.muted.remove(name);
            false
        } else {
            self.muted.add(name);
            true
        }
    }

    /// Master mute-all toggle. Returns the new value.
    pub fn toggle_mute_all(&mut self) -> bool {
        self.mute_all = !self.mute_all;
        self.mute_all
    }

    /// Gain for one incoming voice packet, with master switch, mute all,
    /// per-player mute and per-player volume applied.
    pub fn effective_gain(&self, name: &str, distance_gain: f32) -> f32 {
        if !self.voice_active() || self.muted.is_muted(name) {
            return 0.0;
        }
        let gain = distance_gain * self.master_volume * self.player_volume(name);
        if gain.is_finite() {
            gain.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn master_switch_and_mute_all_turn_voice_off() {
        let mut v = VoiceSettings::default();
        assert!(v.voice_active());
        assert_eq!(v.effective_gain("Alice", 1.0), 0.8);
        v.voice_enabled = false;
        assert!(!v.voice_active());
        assert_eq!(v.effective_gain("Alice", 1.0), 0.0);
        v.voice_enabled = true;
        assert!(v.toggle_mute_all());
        assert!(!v.voice_active());
        assert_eq!(v.effective_gain("Alice", 1.0), 0.0);
        assert!(!v.toggle_mute_all());
        assert!(v.voice_active());
    }

    #[test]
    fn per_player_mute_and_volume_control_gain() {
        let mut v = VoiceSettings::default();
        assert!(v.toggle_player_muted("Bob"));
        assert!(v.is_player_muted("bob"));
        assert_eq!(v.effective_gain("Bob", 1.0), 0.0);
        assert!(!v.toggle_player_muted("BOB"));
        assert_eq!(v.effective_gain("Bob", 1.0), 0.8);

        assert_eq!(v.player_volume("Alice"), 1.0);
        assert_eq!(v.adjust_player_volume("Alice", -0.25), 0.75);
        assert_eq!(v.player_volume("alice"), 0.75);
        assert!((v.effective_gain("Alice", 1.0) - 0.6).abs() < 1e-5);
        assert_eq!(v.adjust_player_volume("Alice", -5.0), 0.0);
        assert_eq!(v.effective_gain("Alice", 1.0), 0.0);
        assert_eq!(v.adjust_player_volume("Alice", 5.0), 1.0);
        assert_eq!(v.adjust_player_volume("Alice", f32::NAN), 1.0);
        v.set_player_volume("Alice", f32::INFINITY);
        assert_eq!(v.player_volume("Alice"), 1.0);
    }

    #[test]
    fn voice_target_picks_party_or_friends_channel() {
        assert_eq!(VoiceTarget::default(), VoiceTarget::Party);
        assert_eq!(VoiceTarget::Party.channel(), CommChannel::Party);
        assert_eq!(VoiceTarget::Friends.channel(), CommChannel::Friends);
        assert_eq!(VoiceTarget::Party.next(), VoiceTarget::Friends);
        assert_eq!(VoiceTarget::Friends.next(), VoiceTarget::Party);
        assert_ne!(VoiceTarget::Party.label(), VoiceTarget::Friends.label());
    }
}
