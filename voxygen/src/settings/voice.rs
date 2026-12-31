use common::player_comm::MuteList;
use serde::{Deserialize, Serialize};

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
}

impl Default for VoiceSettings {
    fn default() -> Self {
        Self {
            voice_enabled: true,
            master_enabled: true,
            master_volume: 0.8,
            muted: MuteList::default(),
        }
    }
}

impl VoiceSettings {
    /// True only when voice is fully enabled, master voice is on and volume > 0.
    pub fn voice_active(&self) -> bool {
        self.voice_enabled && self.master_enabled && self.master_volume > 0.0
    }

    /// Effective playback gain for a voice packet's distance gain.
    pub fn output_gain(&self, distance_gain: f32) -> f32 {
        if self.voice_active() {
            (distance_gain * self.master_volume).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}
