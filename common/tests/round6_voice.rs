//! Round 6 voice checks: all 40 lines mapped, real files, cooldowns and
//! distance falloff.

use std::collections::HashSet;
use veloren_common::{
    overworld_round5::voice_lines,
    overworld_round6_voice::{
        VoiceEvent, VoiceRole, VOICE_FULL_DISTANCE, VOICE_MAX_DISTANCE, VoiceScheduler,
        lines_for, sound_asset_path, sound_file_path, trigger_list, trigger_rules, voice_volume,
    },
};

#[test]
fn all_40_voice_lines_have_triggers_and_sound_files() {
    let lines = voice_lines();
    assert_eq!(lines.len(), 40);
    let rows = trigger_list();
    let mut seen = HashSet::new();
    for row in &rows {
        assert!(!row.event.is_empty());
        assert!(row.cooldown_secs > 0.0);
        assert!(!row.rule.is_empty());
        seen.insert(row.line_id);
    }
    for line in lines {
        assert!(seen.contains(line.id.as_str()), "line {} not in trigger list", line.id);
        assert!(sound_file_path(line).is_file(), "missing OGG for {}", line.id);
        assert!(
            sound_asset_path(line).starts_with("voxygen.audio.sfx.utterance.overworld_round5."),
            "bad asset path for {}",
            line.id
        );
    }
    let events: HashSet<&str> = trigger_rules().iter().map(|rule| rule.event.as_str()).collect();
    for expected in ["greeting", "trade", "festival", "crime_seen", "arrest", "warning", "rare_idle"] {
        assert!(events.contains(expected), "missing trigger event {expected}");
    }
    // Both speakers have lines on their expected events.
    assert!(lines_for(VoiceEvent::Greeting, VoiceRole::Villager).len() >= 10);
    assert!(lines_for(VoiceEvent::Greeting, VoiceRole::Guard).len() >= 4);
    assert!(lines_for(VoiceEvent::Trade, VoiceRole::Villager).len() >= 8);
    assert!(lines_for(VoiceEvent::Festival, VoiceRole::Villager).len() >= 8);
    assert!(lines_for(VoiceEvent::CrimeSeen, VoiceRole::Guard).len() >= 5);
    assert!(lines_for(VoiceEvent::Arrest, VoiceRole::Guard).len() >= 5);
    assert!(lines_for(VoiceEvent::Warning, VoiceRole::Guard).len() >= 10);
    assert!(lines_for(VoiceEvent::RareIdle, VoiceRole::Villager).len() >= 4);
}

#[test]
fn falloff_curve_is_monotonic_and_has_cutoff() {
    assert_eq!(voice_volume(0.0), 1.0);
    assert_eq!(voice_volume(VOICE_FULL_DISTANCE), 1.0);
    let mut prev = 1.0;
    for step in 0..=60 {
        let dist = step as f32;
        let vol = voice_volume(dist);
        assert!(vol <= prev + f32::EPSILON, "volume rose at {dist} blocks");
        assert!((0.0..=1.0).contains(&vol));
        prev = vol;
        if dist >= VOICE_MAX_DISTANCE {
            assert_eq!(vol, 0.0);
        }
    }
    assert!(voice_volume(20.0) > voice_volume(40.0));
}

#[test]
fn rapid_triggers_in_one_town_emit_one_line() {
    let mut scheduler = VoiceScheduler::new();
    let mut played = 0;
    for i in 0..6 {
        if scheduler
            .try_trigger(
                VoiceEvent::Greeting,
                VoiceRole::Villager,
                "village_one",
                &format!("speaker_{i}"),
                100.0,
                i as u64,
            )
            .is_some()
        {
            played += 1;
        }
    }
    assert_eq!(played, 1, "town must not talk over itself");
    // A different town can talk at the same time.
    assert!(
        scheduler
            .try_trigger(VoiceEvent::Greeting, VoiceRole::Guard, "village_two", "guard_1", 100.0, 9)
            .is_some()
    );
    // The first town can speak again after its cooldowns.
    assert!(
        scheduler
            .try_trigger(VoiceEvent::Trade, VoiceRole::Villager, "village_one", "speaker_x", 150.0, 10)
            .is_some()
    );
}
