//! Round 6 overworld voice: maps the 40 Round 5 villager and guard lines to
//! real gameplay events, with town cooldowns and distance falloff.
//!
//! The scheduler is pure so the server and tests use the same rules.

pub use crate::overworld_round5::VoiceLineDef;
use crate::overworld_round5::{project_file, voice_lines};
use std::{
    collections::HashMap,
    sync::OnceLock,
};

/// Voice line speaker side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum VoiceRole {
    Villager,
    Guard,
}

impl VoiceRole {
    pub fn from_speaker(speaker: &str) -> Option<Self> {
        match speaker {
            "Villager" => Some(Self::Villager),
            "Guard" => Some(Self::Guard),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Villager => "Villager",
            Self::Guard => "Guard",
        }
    }
}

/// Real events that play a villager or guard line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum VoiceEvent {
    Greeting,
    Trade,
    Festival,
    CrimeSeen,
    Arrest,
    Warning,
    RareIdle,
}

impl VoiceEvent {
    pub const ALL: [Self; 7] = [
        Self::Greeting,
        Self::Trade,
        Self::Festival,
        Self::CrimeSeen,
        Self::Arrest,
        Self::Warning,
        Self::RareIdle,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Greeting => "greeting",
            Self::Trade => "trade",
            Self::Festival => "festival",
            Self::CrimeSeen => "crime_seen",
            Self::Arrest => "arrest",
            Self::Warning => "warning",
            Self::RareIdle => "rare_idle",
        }
    }

    /// Minimum seconds between two lines for this event in the same town.
    pub fn cooldown_secs(self) -> f32 {
        match self {
            Self::Greeting => 10.0,
            Self::Trade => 8.0,
            Self::Festival => 5.0,
            Self::CrimeSeen => 6.0,
            Self::Arrest => 8.0,
            Self::Warning => 8.0,
            Self::RareIdle => 60.0,
        }
    }
}

/// Minimum seconds between any two lines in the same town.
pub const TOWN_MIN_GAP_SECS: f32 = 3.0;
/// Minimum seconds between two lines from the same speaker.
pub const SPEAKER_COOLDOWN_SECS: f32 = 24.0;
/// Full volume within this distance (blocks).
pub const VOICE_FULL_DISTANCE: f32 = 4.0;
/// Lines cannot be heard beyond this distance (blocks).
pub const VOICE_MAX_DISTANCE: f32 = 56.0;
/// Chance (out of 100) that a rare idle check fires.
pub const RARE_IDLE_PERCENT: u64 = 4;

pub struct TriggerRule {
    pub event: VoiceEvent,
    pub roles: &'static [VoiceRole],
    pub line_ids: &'static [&'static str],
    pub cooldown_secs: f32,
    pub rule: &'static str,
}

impl TriggerRule {
    /// Rule text for a line triggered by a villager and/or guard.
    fn role_text(&self) -> &'static str {
        if self.roles.len() == 2 {
            "Villager and guard speaker"
        } else if self.roles.first() == Some(&VoiceRole::Guard) {
            "Guard speaker"
        } else {
            "Villager speaker"
        }
    }
}

const BOTH: &[VoiceRole] = &[VoiceRole::Villager, VoiceRole::Guard];
const VILLAGER: &[VoiceRole] = &[VoiceRole::Villager];
const GUARD: &[VoiceRole] = &[VoiceRole::Guard];

const GREETING_LINES: &[&str] = &[
    "villager_baker_01",
    "villager_farmer_02",
    "villager_blacksmith_03",
    "villager_fisherman_04",
    "villager_innkeeper_05",
    "villager_merchant_06",
    "villager_carpenter_07",
    "villager_herbalist_08",
    "villager_mason_10",
    "villager_shepherd_12",
    "villager_storekeeper_13",
    "villager_healer_14",
    "villager_stablehand_15",
    "villager_priest_16",
    "villager_teacher_17",
    "guard_gate_22",
    "guard_gate_23",
    "guard_night_25",
    "guard_rain_29",
    "guard_market_32",
    "guard_patrol_38",
];

const TRADE_LINES: &[&str] = &[
    "villager_baker_01",
    "villager_farmer_02",
    "villager_blacksmith_03",
    "villager_fisherman_04",
    "villager_innkeeper_05",
    "villager_merchant_06",
    "villager_carpenter_07",
    "villager_weaver_11",
    "villager_storekeeper_13",
    "villager_stablehand_15",
    "villager_baker_18",
];

const FESTIVAL_LINES: &[&str] = &[
    "villager_baker_01",
    "villager_farmer_02",
    "villager_innkeeper_05",
    "villager_merchant_06",
    "villager_cook_09",
    "villager_weaver_11",
    "villager_stablehand_15",
    "villager_priest_16",
    "villager_teacher_17",
    "villager_baker_18",
    "guard_market_32",
    "guard_patrol_38",
];

const CRIME_SEEN_LINES: &[&str] = &[
    "guard_gate_24",
    "guard_night_27",
    "guard_market_33",
    "guard_market_34",
    "guard_patrol_35",
    "guard_patrol_36",
    "guard_patrol_37",
];

const ARREST_LINES: &[&str] = &[
    "guard_gate_21",
    "guard_gate_22",
    "guard_gate_23",
    "guard_night_28",
    "guard_market_34",
    "guard_patrol_36",
];

const WARNING_LINES: &[&str] = &[
    "villager_herbalist_08",
    "villager_shepherd_12",
    "villager_farmer_19",
    "villager_fisherman_20",
    "guard_gate_21",
    "guard_gate_23",
    "guard_gate_24",
    "guard_night_26",
    "guard_night_27",
    "guard_night_28",
    "guard_rain_29",
    "guard_rain_30",
    "guard_rain_31",
    "guard_market_33",
    "guard_patrol_35",
    "guard_patrol_37",
    "guard_patrol_38",
    "guard_hunt_39",
    "guard_hunt_40",
];

const RARE_IDLE_LINES: &[&str] = &[
    "villager_baker_01",
    "villager_farmer_02",
    "villager_carpenter_07",
    "villager_herbalist_08",
    "villager_cook_09",
    "villager_mason_10",
    "villager_weaver_11",
    "villager_healer_14",
    "villager_teacher_17",
    "guard_night_25",
    "guard_night_26",
    "guard_rain_29",
    "guard_patrol_35",
    "guard_hunt_39",
];

pub fn trigger_rules() -> &'static [TriggerRule] {
    static CELL: OnceLock<Vec<TriggerRule>> = OnceLock::new();
    CELL.get_or_init(|| {
        vec![
            TriggerRule {
                event: VoiceEvent::Greeting,
                roles: BOTH,
                line_ids: GREETING_LINES,
                cooldown_secs: VoiceEvent::Greeting.cooldown_secs(),
                rule: "Player comes within 12 blocks of a live villager or guard. One line per town per cooldown, and the speaker has not spoken recently.",
            },
            TriggerRule {
                event: VoiceEvent::Trade,
                roles: VILLAGER,
                line_ids: TRADE_LINES,
                cooldown_secs: VoiceEvent::Trade.cooldown_secs(),
                rule: "A trade with a villager completes successfully (TradeResult::Completed).",
            },
            TriggerRule {
                event: VoiceEvent::Festival,
                roles: VILLAGER,
                line_ids: FESTIVAL_LINES,
                cooldown_secs: VoiceEvent::Festival.cooldown_secs(),
                rule: "A kingdom holds a festival successfully (KingdomAction::HoldFestival).",
            },
            TriggerRule {
                event: VoiceEvent::CrimeSeen,
                roles: GUARD,
                line_ids: CRIME_SEEN_LINES,
                cooldown_secs: VoiceEvent::CrimeSeen.cooldown_secs(),
                rule: "A live villager or guard loses health (for example from a player attack); the nearest guard reports the crime seen.",
            },
            TriggerRule {
                event: VoiceEvent::Arrest,
                roles: GUARD,
                line_ids: ARREST_LINES,
                cooldown_secs: VoiceEvent::Arrest.cooldown_secs(),
                rule: "A guard has engaged a hostile target and that target is dead or gone (subdued/arrested).",
            },
            TriggerRule {
                event: VoiceEvent::Warning,
                roles: BOTH,
                line_ids: WARNING_LINES,
                cooldown_secs: VoiceEvent::Warning.cooldown_secs(),
                rule: "A guard has a hostile target in range, or a live villager is badly hurt (below 40% health).",
            },
            TriggerRule {
                event: VoiceEvent::RareIdle,
                roles: BOTH,
                line_ids: RARE_IDLE_LINES,
                cooldown_secs: VoiceEvent::RareIdle.cooldown_secs(),
                rule: "Rare idle chatter: 4% chance on a villager or guard tick, then a 60 second town cooldown.",
            },
        ]
    })
}

/// Flat trigger list for reports and checks: one row per (event, line) pair.
#[derive(Clone, Debug)]
pub struct TriggerListEntry {
    pub event: &'static str,
    pub line_id: &'static str,
    pub speaker: &'static str,
    pub role: &'static str,
    pub text: &'static str,
    pub cooldown_secs: f32,
    pub rule: &'static str,
}

pub fn trigger_list() -> Vec<TriggerListEntry> {
    let mut rows = Vec::new();
    for rule in trigger_rules() {
        for &line_id in rule.line_ids {
            let Some(def) = voice_line(line_id) else {
                continue;
            };
            rows.push(TriggerListEntry {
                event: rule.event.as_str(),
                line_id: def.id.as_str(),
                speaker: def.speaker.as_str(),
                role: def.role.as_str(),
                text: def.line.as_str(),
                cooldown_secs: rule.cooldown_secs,
                rule: rule.role_text(),
            });
        }
    }
    rows
}

pub fn voice_line(id: &str) -> Option<&'static VoiceLineDef> {
    voice_lines().iter().find(|line| line.id == id)
}

/// Asset id used by `Outcome::OverworldSfx` for a voice line.
pub fn sound_asset_path(line: &VoiceLineDef) -> String {
    let stem = line
        .file
        .rsplit('/')
        .next()
        .unwrap_or(&line.id)
        .trim_end_matches(".ogg");
    format!("voxygen.audio.sfx.utterance.overworld_round5.{stem}")
}

/// Source OGG file on disk for a voice line.
pub fn sound_file_path(line: &VoiceLineDef) -> std::path::PathBuf {
    project_file(&line.file)
}

/// Lines for an event and speaker role, in trigger-rule order.
pub fn lines_for(event: VoiceEvent, role: VoiceRole) -> Vec<&'static VoiceLineDef> {
    let mut out = Vec::new();
    for rule in trigger_rules().iter().filter(|rule| rule.event == event) {
        for &line_id in rule.line_ids {
            if let Some(def) = voice_line(line_id)
                && VoiceRole::from_speaker(&def.speaker) == Some(role)
                && !out.iter().any(|existing: &&VoiceLineDef| existing.id == def.id)
            {
                out.push(def);
            }
        }
    }
    if out.is_empty() {
        // Fall back to the other side of the same event so warnings and
        // greetings still play if only one kind of speaker is in range.
        for rule in trigger_rules().iter().filter(|rule| rule.event == event) {
            for &line_id in rule.line_ids {
                if let Some(def) = voice_line(line_id)
                    && !out.iter().any(|existing: &&VoiceLineDef| existing.id == def.id)
                {
                    out.push(def);
                }
            }
        }
    }
    out
}

/// Distance falloff for voice lines. Full volume inside 4 blocks, smooth
/// fade to zero at 56 blocks, and zero beyond.
pub fn voice_volume(distance: f32) -> f32 {
    if !distance.is_finite() || distance >= VOICE_MAX_DISTANCE {
        return 0.0;
    }
    if distance <= VOICE_FULL_DISTANCE {
        return 1.0;
    }
    let t = ((distance - VOICE_FULL_DISTANCE) / (VOICE_MAX_DISTANCE - VOICE_FULL_DISTANCE))
        .clamp(0.0, 1.0);
    let s = t * t * (3.0 - 2.0 * t);
    (1.0 - s).clamp(0.0, 1.0)
}

fn mix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Deterministic rare-idle roll; true about `RARE_IDLE_PERCENT` percent of seeds.
pub fn rare_idle_roll(seed: u64) -> bool {
    mix64(seed) % 100 < RARE_IDLE_PERCENT
}

/// Estimated spoken duration of a line in seconds, used to keep lines from
/// overlapping in a town.
pub fn estimated_line_secs(line: &VoiceLineDef) -> f32 {
    let words = line.line.split_whitespace().count() as f32;
    (1.2 + words * 0.32).clamp(TOWN_MIN_GAP_SECS, 4.5)
}

#[derive(Default)]
struct TownVoiceState {
    active_until: f64,
    last_any: f64,
    event_until: HashMap<VoiceEvent, f64>,
    speaker_until: HashMap<String, f64>,
    cursors: HashMap<(VoiceEvent, VoiceRole), usize>,
}

/// Pure town voice scheduler. A town has one speaker at a time; rapid
/// triggers in the same town return `None` until the cooldowns expire.
#[derive(Default)]
pub struct VoiceScheduler {
    towns: HashMap<String, TownVoiceState>,
}

impl VoiceScheduler {
    pub fn new() -> Self { Self::default() }

    pub fn clear(&mut self) { self.towns.clear(); }

    /// Try to start a line. Returns the chosen line only when the town,
    /// event, speaker and rare-idle gates all allow it.
    pub fn try_trigger(
        &mut self,
        event: VoiceEvent,
        role: VoiceRole,
        town_id: &str,
        speaker_key: &str,
        now: f64,
        seed: u64,
    ) -> Option<&'static VoiceLineDef> {
        if event == VoiceEvent::RareIdle && !rare_idle_roll(seed) {
            return None;
        }
        let state = self.towns.get(town_id);
        if let Some(state) = state {
            if now < state.active_until || now - state.last_any < TOWN_MIN_GAP_SECS as f64 {
                return None;
            }
            if state
                .event_until
                .get(&event)
                .is_some_and(|until| now < *until)
            {
                return None;
            }
            if state
                .speaker_until
                .get(speaker_key)
                .is_some_and(|until| now < *until)
            {
                return None;
            }
        }
        let lines = lines_for(event, role);
        if lines.is_empty() {
            return None;
        }
        let state = self.towns.entry(town_id.to_string()).or_default();
        let cursor = state.cursors.entry((event, role)).or_insert(0);
        let line = lines[*cursor % lines.len()];
        *cursor = cursor.wrapping_add(1);
        let duration = estimated_line_secs(line) as f64;
        state.active_until = now + duration;
        state.last_any = now;
        state
            .event_until
            .insert(event, now + event.cooldown_secs() as f64);
        state
            .speaker_until
            .insert(speaker_key.to_string(), now + SPEAKER_COOLDOWN_SECS as f64);
        Some(line)
    }

    /// True when the town currently has a line playing or cooling down.
    pub fn is_busy(&self, town_id: &str, now: f64) -> bool {
        self.towns
            .get(town_id)
            .is_some_and(|state| now < state.active_until)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_40_lines_are_mapped_to_real_events() {
        let lines = voice_lines();
        assert_eq!(lines.len(), 40, "expected 40 Round 5 voice lines");
        let rows = trigger_list();
        for line in lines {
            assert!(
                rows.iter().any(|row| row.line_id == line.id),
                "voice line {} has no trigger",
                line.id
            );
            let path = sound_file_path(line);
            assert!(path.is_file(), "missing voice OGG for {}: {:?}", line.id, path);
            assert_eq!(
                sound_asset_path(line),
                format!("voxygen.audio.sfx.utterance.overworld_round5.{}", line.id)
            );
        }
        for rule in trigger_rules() {
            assert!(!rule.line_ids.is_empty(), "empty rule {:?}", rule.event);
            for &id in rule.line_ids {
                assert!(voice_line(id).is_some(), "unknown line {} in rule {:?}", id, rule.event);
            }
        }
        for event in VoiceEvent::ALL {
            assert!(
                trigger_rules().iter().any(|rule| rule.event == event),
                "event {:?} has no rule",
                event
            );
            assert!(!lines_for(event, VoiceRole::Villager).is_empty());
        }
    }

    #[test]
    fn volume_falls_off_with_distance_and_is_zero_beyond_range() {
        assert_eq!(voice_volume(0.0), 1.0);
        assert_eq!(voice_volume(VOICE_FULL_DISTANCE), 1.0);
        let near = voice_volume(12.0);
        let mid = voice_volume(28.0);
        let far = voice_volume(48.0);
        assert!(near > mid && mid > far && far > 0.0);
        assert_eq!(voice_volume(VOICE_MAX_DISTANCE), 0.0);
        assert_eq!(voice_volume(VOICE_MAX_DISTANCE + 10.0), 0.0);
        assert_eq!(voice_volume(f32::INFINITY), 0.0);
    }

    #[test]
    fn town_cooldown_prevents_talking_over_each_other() {
        let mut scheduler = VoiceScheduler::new();
        let first = scheduler
            .try_trigger(VoiceEvent::Greeting, VoiceRole::Villager, "town_a", "v1", 10.0, 1)
            .expect("first line should play");
        assert!(sound_file_path(first).is_file());
        // Another speaker in the same town at the same tick is blocked.
        assert!(
            scheduler
                .try_trigger(VoiceEvent::Greeting, VoiceRole::Villager, "town_a", "v2", 10.0, 2)
                .is_none()
        );
        // And during the line it is still blocked.
        assert!(
            scheduler
                .try_trigger(VoiceEvent::Warning, VoiceRole::Guard, "town_a", "g1", 11.0, 3)
                .is_none()
        );
        // After the cooldowns expire the next line can play.
        assert!(
            scheduler
                .try_trigger(VoiceEvent::Warning, VoiceRole::Guard, "town_a", "g1", 40.0, 4)
                .is_some()
        );
    }

    #[test]
    fn separate_towns_are_independent() {
        let mut scheduler = VoiceScheduler::new();
        assert!(
            scheduler
                .try_trigger(VoiceEvent::Trade, VoiceRole::Villager, "town_a", "v1", 5.0, 1)
                .is_some()
        );
        assert!(
            scheduler
                .try_trigger(VoiceEvent::Trade, VoiceRole::Villager, "town_b", "v9", 5.0, 2)
                .is_some()
        );
    }

    #[test]
    fn event_and_speaker_cooldowns_expire() {
        let mut scheduler = VoiceScheduler::new();
        assert!(
            scheduler
                .try_trigger(VoiceEvent::Greeting, VoiceRole::Villager, "t", "v1", 0.0, 1)
                .is_some()
        );
        // Town is free after 10s, but greeting event cooldown is 10s and v1
        // speaker cooldown is 24s.
        assert!(
            scheduler
                .try_trigger(VoiceEvent::Greeting, VoiceRole::Villager, "t", "v1", 10.5, 2)
                .is_none()
        );
        // Another event from another speaker can play once town gap passes.
        assert!(
            scheduler
                .try_trigger(VoiceEvent::Trade, VoiceRole::Villager, "t", "v2", 20.0, 3)
                .is_some()
        );
    }

    #[test]
    fn rare_idle_is_rare_and_gated() {
        let hits = (0..10_000u64).filter(|seed| rare_idle_roll(*seed)).count();
        let pct = hits as f64 / 10_000.0 * 100.0;
        assert!((1.5..=7.0).contains(&pct), "rare idle rate {pct}% out of range");
        let mut scheduler = VoiceScheduler::new();
        let seed = (0..10_000u64).find(|seed| rare_idle_roll(*seed)).unwrap();
        assert!(
            scheduler
                .try_trigger(VoiceEvent::RareIdle, VoiceRole::Villager, "t", "v1", 0.0, seed)
                .is_some()
        );
        // Idle has 60s cooldown in the same town.
        assert!(
            scheduler
                .try_trigger(VoiceEvent::RareIdle, VoiceRole::Villager, "t", "v2", 30.0, seed)
                .is_none()
        );
    }

    #[test]
    fn every_reachable_line_can_be_selected_over_time() {
        // Idle is rare, but every line that can be picked by a normal event
        // should be selected eventually as the cursor rotates.
        let mut scheduler = VoiceScheduler::new();
        let mut seen = std::collections::HashSet::new();
        let mut now = 0.0f64;
        for _ in 0..60 {
            for event in [
                VoiceEvent::Greeting,
                VoiceEvent::Trade,
                VoiceEvent::Festival,
                VoiceEvent::CrimeSeen,
                VoiceEvent::Arrest,
                VoiceEvent::Warning,
            ] {
                for role in [VoiceRole::Villager, VoiceRole::Guard] {
                    for _ in 0..30 {
                        now += 45.0;
                        if let Some(line) = scheduler.try_trigger(
                            event,
                            role,
                            &format!("town_{event:?}_{role:?}"),
                            &format!("speaker_{now}"),
                            now,
                            1,
                        ) {
                            seen.insert(line.id.clone());
                        }
                    }
                }
            }
        }
        let all: std::collections::HashSet<String> =
            voice_lines().iter().map(|line| line.id.clone()).collect();
        let missing: Vec<_> = all.difference(&seen).cloned().collect();
        assert!(missing.is_empty(), "lines never selected: {missing:?}");
    }
}
