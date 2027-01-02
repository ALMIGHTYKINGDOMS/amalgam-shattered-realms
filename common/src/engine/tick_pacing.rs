//! Tick pacing helpers: a short catch-up path so one slow frame does not turn
//! into a long run of fast-forward ticks.
//!
//! After a stall, the clock wants to catch up with real time. The old code
//! allowed a game step of up to 0.2 s and nudged the game clock toward real
//! time over many ticks, so a single slow frame made every following tick
//! longer until the backlog cleared. The new rules:
//! - the max game step is at most `max_catchup_multiplier` times the target
//!   step (and never above the hard cap),
//! - a stall longer than `stall_reset` drops the lost time instead of replaying
//!   it: the game clock is moved to real time and the next step is normal.

/// Hard upper limit for one game step, in seconds.
pub const HARD_MAX_GAME_DT: f64 = 0.2;
/// A frame longer than this is a stall: lost time is dropped, not replayed.
pub const STALL_RESET: f64 = 0.25;
/// Default multiplier for the catch-up cap.
pub const DEFAULT_CATCHUP_MULTIPLIER: f64 = 3.0;

/// Maximum allowed game step for a target step and multiplier.
pub fn max_game_dt(target_dt: f64, multiplier: f64) -> f64 {
    let target = if target_dt.is_finite() && target_dt > 0.0 {
        target_dt
    } else {
        1.0 / 60.0
    };
    let multiplier = if multiplier.is_finite() && multiplier >= 1.0 {
        multiplier
    } else {
        DEFAULT_CATCHUP_MULTIPLIER
    };
    (target * multiplier).min(HARD_MAX_GAME_DT)
}

/// True when a frame time is a stall and the backlog should be dropped.
pub fn is_stall(frame_dt: f64) -> bool { frame_dt.is_finite() && frame_dt > STALL_RESET }

/// Compute the next game step: the average step plus a small nudge for the
/// remaining backlog, capped by [`max_game_dt`]. A negative backlog (game clock
/// ahead of real time) pulls the step down.
pub fn next_game_dt(
    target_dt: f64,
    average_dt: f64,
    backlog: f64,
    nudge_rate: f64,
    multiplier: f64,
) -> f64 {
    let cap = max_game_dt(target_dt, multiplier);
    let average = if average_dt.is_finite() && average_dt > 0.0 {
        average_dt
    } else {
        target_dt
    };
    let backlog = if backlog.is_finite() { backlog } else { 0.0 };
    let nudge = nudge_rate.clamp(0.0, 1.0) * backlog;
    (average + nudge).clamp(0.0, cap)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cap_is_multiplier_of_target() {
        assert!((max_game_dt(1.0 / 60.0, 3.0) - 0.05).abs() < 1e-9);
        assert!((max_game_dt(0.01, 3.0) - 0.03).abs() < 1e-9);
    }

    #[test]
    fn cap_never_exceeds_hard_limit() {
        assert!((max_game_dt(0.1, 3.0) - HARD_MAX_GAME_DT).abs() < 1e-12);
        assert!((max_game_dt(0.25, 10.0) - HARD_MAX_GAME_DT).abs() < 1e-12);
    }

    #[test]
    fn bad_inputs_fall_back_to_sane_defaults() {
        assert!(max_game_dt(0.0, 3.0) > 0.0);
        assert!(max_game_dt(f64::NAN, f64::NAN) > 0.0);
        let dt = next_game_dt(1.0 / 60.0, f64::NAN, f64::NAN, 0.05, 3.0);
        assert!((dt - 1.0 / 60.0).abs() < 1e-9);
    }

    #[test]
    fn backlog_nudge_is_capped_so_one_stall_does_not_snowball() {
        let target = 1.0 / 60.0;
        // Large backlog after a slow frame.
        let dt = next_game_dt(target, target, 1.0, 0.05, 3.0);
        assert!((dt - 0.05).abs() < 1e-9, "dt was {dt}");
        // Next tick has no bigger step than the cap either.
        let dt2 = next_game_dt(target, dt, 0.95, 0.05, 3.0);
        assert!(dt2 <= 0.05 + 1e-9);
    }

    #[test]
    fn small_backlog_nudges_gently() {
        let target = 0.1;
        let dt = next_game_dt(target, target, 0.1, 0.05, 3.0);
        assert!((dt - 0.105).abs() < 1e-9);
    }

    #[test]
    fn negative_backlog_slows_down() {
        let target = 0.1;
        let dt = next_game_dt(target, target, -0.1, 0.05, 3.0);
        assert!((dt - 0.095).abs() < 1e-9);
    }

    #[test]
    fn stalls_are_detected() {
        assert!(!is_stall(0.016));
        assert!(!is_stall(0.25));
        assert!(is_stall(0.26));
        assert!(is_stall(1.0));
        assert!(!is_stall(f64::NAN));
    }
}
