//! Server side overworld voice: plays the 40 Round 5 villager and guard lines
//! on real events, through the shared town scheduler and with distance falloff
//! from the nearest player.

use crate::{Server, client::Client};
use common::{
    comp::Pos,
    event::{Emitter, EventBus},
    outcome::Outcome,
    overworld_round6_voice::{
        self as voice, VoiceEvent, VoiceLineDef, VoiceRole, VoiceScheduler, VOICE_MAX_DISTANCE,
    },
    resources::Time,
};
use specs::{Join, WorldExt};
use std::sync::{Mutex, OnceLock};
use vek::Vec3;

#[derive(Clone, Debug)]
pub struct VoiceCue {
    pub event: VoiceEvent,
    pub town_id: String,
    pub speaker_key: String,
    pub role: VoiceRole,
    pub line_id: String,
    pub file: String,
    pub pos: Vec3<f32>,
    pub volume: f32,
}

impl VoiceCue {
    pub fn outcome(&self) -> Outcome {
        Outcome::OverworldSfx {
            pos: self.pos,
            file: self.file.clone(),
            volume: self.volume,
        }
    }
}

fn global_scheduler() -> &'static Mutex<VoiceScheduler> {
    static CELL: OnceLock<Mutex<VoiceScheduler>> = OnceLock::new();
    CELL.get_or_init(|| Mutex::new(VoiceScheduler::new()))
}

/// Clear the shared cooldowns. Used by tests.
pub fn reset_for_test() {
    global_scheduler()
        .lock()
        .expect("voice scheduler poisoned")
        .clear();
}

/// Stable town bucket from a world position; 64 block cells keep nearby
/// villagers, traders and festivals in one town.
pub fn place_key(pos: Vec3<f32>) -> String {
    format!(
        "cell_{}_{}",
        (pos.x / 64.0).floor() as i32,
        (pos.y / 64.0).floor() as i32
    )
}

fn seed_for(town_id: &str, speaker_key: &str, now: f64) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in town_id
        .bytes()
        .chain([0u8])
        .chain(speaker_key.bytes())
        .chain((now.to_bits()).to_le_bytes())
    {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Closest player distance to a speaker, or `None` when no player is present.
pub fn nearest_player_distance(pos: Vec3<f32>, players: &[Vec3<f32>]) -> Option<f32> {
    players
        .iter()
        .map(|player| player.distance(pos))
        .filter(|distance| distance.is_finite())
        .min_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
}

/// Pure trigger path used by the server hooks and tests. Returns `None` when
/// no player is in earshot or the town/event/speaker cooldown blocks the line.
pub fn trigger_with_scheduler(
    scheduler: &mut VoiceScheduler,
    event: VoiceEvent,
    role: VoiceRole,
    town_id: &str,
    speaker_key: &str,
    speaker_pos: Vec3<f32>,
    players: &[Vec3<f32>],
    now: f64,
) -> Option<VoiceCue> {
    let distance = nearest_player_distance(speaker_pos, players)?;
    if distance >= VOICE_MAX_DISTANCE {
        return None;
    }
    let volume = voice::voice_volume(distance);
    if volume <= 0.0 {
        return None;
    }
    let seed = seed_for(town_id, speaker_key, now);
    let line = scheduler.try_trigger(event, role, town_id, speaker_key, now, seed)?;
    cue_for(event, town_id, speaker_key, role, speaker_pos, volume, line)
}

fn cue_for(
    event: VoiceEvent,
    town_id: &str,
    speaker_key: &str,
    role: VoiceRole,
    speaker_pos: Vec3<f32>,
    volume: f32,
    line: &VoiceLineDef,
) -> Option<VoiceCue> {
    Some(VoiceCue {
        event,
        town_id: town_id.to_string(),
        speaker_key: speaker_key.to_string(),
        role,
        line_id: line.id.clone(),
        file: voice::sound_asset_path(line),
        pos: speaker_pos,
        volume,
    })
}

/// Trigger a line through the shared server scheduler.
pub fn trigger_voice(
    event: VoiceEvent,
    role: VoiceRole,
    town_id: &str,
    speaker_key: &str,
    speaker_pos: Vec3<f32>,
    players: &[Vec3<f32>],
    now: f64,
) -> Option<VoiceCue> {
    let mut scheduler = global_scheduler().lock().expect("voice scheduler poisoned");
    trigger_with_scheduler(
        &mut scheduler,
        event,
        role,
        town_id,
        speaker_key,
        speaker_pos,
        players,
        now,
    )
}

/// Add a cue to an Outcome emitter.
pub fn emit_cue(emitter: &mut Emitter<'_, Outcome>, cue: &VoiceCue) {
    emitter.emit(cue.outcome());
}

/// Read players and time from the server ECS, trigger a line and queue its
/// outcome for the client audio layer.
pub fn server_trigger(
    server: &mut Server,
    event: VoiceEvent,
    role: VoiceRole,
    town_id: &str,
    speaker_key: &str,
    speaker_pos: Vec3<f32>,
) -> Option<VoiceCue> {
    let ecs = server.state.ecs();
    let now = ecs.read_resource::<Time>().0;
    let players = {
        let positions = ecs.read_storage::<Pos>();
        let clients = ecs.read_storage::<Client>();
        (&positions, &clients)
            .join()
            .map(|(pos, _)| pos.0)
            .collect::<Vec<_>>()
    };
    let cue = trigger_voice(
        event, role, town_id, speaker_key, speaker_pos, &players, now,
    )?;
    ecs.read_resource::<EventBus<Outcome>>()
        .emit_now(cue.outcome());
    Some(cue)
}

/// Server hook for a successful trade with a live villager or guard.
pub fn on_trade(
    server: &mut Server,
    villager_entity: specs::Entity,
    place_id: &str,
    villager_id: &str,
    role: VoiceRole,
) -> Option<VoiceCue> {
    let pos = server.state.ecs().read_storage::<Pos>().get(villager_entity)?.0;
    server_trigger(
        server,
        VoiceEvent::Trade,
        role,
        place_id,
        villager_id,
        pos,
    )
}

/// Server hook for a festival held by a kingdom.
pub fn on_festival(server: &mut Server, pos: Vec3<f32>, speaker_key: &str) -> Option<VoiceCue> {
    let town = place_key(pos);
    server_trigger(
        server,
        VoiceEvent::Festival,
        VoiceRole::Villager,
        &town,
        speaker_key,
        pos,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::overworld_round6_voice::{trigger_list, voice_line, sound_file_path};

    fn players_at(player: Vec3<f32>) -> Vec<Vec3<f32>> { vec![player] }

    #[test]
    fn trigger_list_covers_all_40_lines_with_real_ogg_files() {
        let rows = trigger_list();
        let lines = common::overworld_round5::voice_lines();
        assert_eq!(lines.len(), 40);
        for line in lines {
            assert!(
                rows.iter().any(|row| row.line_id == line.id),
                "line {} has no real event trigger",
                line.id
            );
            let path = sound_file_path(line);
            assert!(path.is_file(), "missing voice OGG {:?}", path);
            assert!(voice::sound_asset_path(line).starts_with("voxygen.audio.sfx.utterance.overworld_round5."));
            assert!(voice_line(&line.id).is_some());
        }
        assert_eq!(rows.iter().map(|r| r.event).collect::<std::collections::HashSet<_>>().len(), 7);
    }

    #[test]
    fn town_cooldown_stops_lines_talking_over_each_other() {
        let mut scheduler = VoiceScheduler::new();
        let speaker_pos = Vec3::new(10.0, 0.0, 0.0);
        let players = players_at(Vec3::zero());
        let first = trigger_with_scheduler(
            &mut scheduler,
            VoiceEvent::Greeting,
            VoiceRole::Villager,
            "town_a",
            "villager_1",
            speaker_pos,
            &players,
            5.0,
        )
        .expect("first greeting should play");
        assert_eq!(first.volume, 1.0);
        assert!(matches!(first.outcome(), Outcome::OverworldSfx { .. }));

        // Same tick, another speaker: must be silent.
        assert!(
            trigger_with_scheduler(
                &mut scheduler,
                VoiceEvent::Warning,
                VoiceRole::Guard,
                "town_a",
                "guard_1",
                speaker_pos,
                &players,
                5.0,
            )
            .is_none()
        );
        // Another town at the same time can speak.
        assert!(
            trigger_with_scheduler(
                &mut scheduler,
                VoiceEvent::Greeting,
                VoiceRole::Villager,
                "town_b",
                "villager_2",
                speaker_pos,
                &players,
                5.0,
            )
            .is_some()
        );
        // After cooldown the first town can speak again.
        assert!(
            trigger_with_scheduler(
                &mut scheduler,
                VoiceEvent::Warning,
                VoiceRole::Guard,
                "town_a",
                "guard_1",
                speaker_pos,
                &players,
                60.0,
            )
            .is_some()
        );
    }

    #[test]
    fn distance_falloff_reduces_volume_and_skips_far_players() {
        let mut scheduler = VoiceScheduler::new();
        let near = trigger_with_scheduler(
            &mut scheduler,
            VoiceEvent::Trade,
            VoiceRole::Villager,
            "town_near",
            "v1",
            Vec3::zero(),
            &players_at(Vec3::new(2.0, 0.0, 0.0)),
            10.0,
        )
        .expect("near trade line");
        assert_eq!(near.volume, 1.0);

        let mid = trigger_with_scheduler(
            &mut scheduler,
            VoiceEvent::Trade,
            VoiceRole::Villager,
            "town_mid",
            "v2",
            Vec3::zero(),
            &players_at(Vec3::new(28.0, 0.0, 0.0)),
            10.0,
        )
        .expect("mid range trade line");
        assert!(mid.volume > 0.0 && mid.volume < 1.0);

        let far = trigger_with_scheduler(
            &mut scheduler,
            VoiceEvent::Trade,
            VoiceRole::Villager,
            "town_far",
            "v3",
            Vec3::zero(),
            &players_at(Vec3::new(90.0, 0.0, 0.0)),
            10.0,
        );
        assert!(far.is_none(), "line out of earshot must not emit");

        // Multiple players: the closest one decides the volume.
        let two = trigger_with_scheduler(
            &mut scheduler,
            VoiceEvent::Trade,
            VoiceRole::Villager,
            "town_two",
            "v4",
            Vec3::zero(),
            &[Vec3::new(80.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0)],
            10.0,
        )
        .expect("closest player hears it");
        assert_eq!(two.volume, 1.0);
    }

    #[test]
    fn outcome_emits_overworld_sfx_and_reaches_bus() {
        let mut scheduler = VoiceScheduler::new();
        let cue = trigger_with_scheduler(
            &mut scheduler,
            VoiceEvent::Arrest,
            VoiceRole::Guard,
            "town_bus",
            "guard_9",
            Vec3::new(1.0, 2.0, 3.0),
            &players_at(Vec3::new(5.0, 2.0, 3.0)),
            1.0,
        )
        .expect("arrest line");
        let bus = EventBus::<Outcome>::default();
        {
            let mut emitter = bus.emitter();
            emit_cue(&mut emitter, &cue);
        }
        let got: Vec<Outcome> = bus.recv_all().collect();
        assert_eq!(got.len(), 1);
        match &got[0] {
            Outcome::OverworldSfx { pos, file, volume } => {
                assert_eq!(*pos, Vec3::new(1.0, 2.0, 3.0));
                assert!(file.starts_with("voxygen.audio.sfx.utterance.overworld_round5."));
                assert_eq!(file, &format!("voxygen.audio.sfx.utterance.overworld_round5.{}", cue.line_id));
                assert!(*volume > 0.0 && *volume <= 1.0);
            },
            other => panic!("unexpected outcome: {other:?}"),
        }
        assert!(common::overworld_round6_voice::sound_file_path(voice_line(&cue.line_id).unwrap()).is_file());
    }

    #[test]
    fn rare_idle_only_fires_on_its_rare_roll() {
        let mut scheduler = VoiceScheduler::new();
        let players = players_at(Vec3::zero());
        let mut fired = 0;
        let mut blocked = 0;
        for step in 0..500u64 {
            let now = 100.0 + step as f64 * 61.0;
            let town = format!("idle_{step}");
            let speaker = format!("speaker_{step}");
            let rolled = common::overworld_round6_voice::rare_idle_roll(seed_for(
                &town, &speaker, now,
            ));
            let result = trigger_with_scheduler(
                &mut scheduler,
                VoiceEvent::RareIdle,
                VoiceRole::Villager,
                &town,
                &speaker,
                Vec3::zero(),
                &players,
                now,
            );
            assert_eq!(result.is_some(), rolled);
            if rolled {
                fired += 1;
            } else {
                blocked += 1;
            }
        }
        assert!(fired > 0, "rare idle should fire sometimes");
        assert!(blocked > 400, "rare idle should usually be blocked by its rare roll");
    }

    #[test]
    fn place_key_groups_nearby_positions() {
        let a = place_key(Vec3::new(10.0, 10.0, 0.0));
        let b = place_key(Vec3::new(20.0, 30.0, 5.0));
        let c = place_key(Vec3::new(200.0, 10.0, 0.0));
        assert_eq!(a, b);
        assert_ne!(a, c);
    }
}
