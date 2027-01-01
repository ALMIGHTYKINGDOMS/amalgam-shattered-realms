//! Catch panics at a server tick boundary.
//!
//! The server loop calls [`guard_tick`] around one tick. A panic inside a system
//! is logged and the loop continues with the next tick instead of ending the
//! whole server process. This catches panics in builds that use unwinding; the
//! dev and release profiles in the workspace `Cargo.toml` set
//! `panic = "unwind"`, so a release build catches panics too.
//!
//! If one tick panics again and again (for example a broken save), looping
//! forever is worse than stopping. [`guard_tick_with_policy`] takes a
//! [`PanicPolicy`] that stops the loop after a set number of panics in a row.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Turn a panic payload into a short message.
pub fn panic_message(payload: Box<dyn Any + Send>) -> String {
    if let Some(message) = payload.downcast_ref::<&'static str>() {
        (*message).to_string()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "panic with a non-string payload".to_string()
    }
}

/// Run a tick body. A panic is caught and returned as `Err(message)`.
pub fn guard_tick<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(f)).map_err(panic_message)
}

/// Counts guarded ticks and caught panics for the debug overlay and logs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuardStats {
    pub ticks: u64,
    pub panics: u64,
    /// Panics since the last tick that finished without a panic.
    pub consecutive_panics: u64,
    /// Tick number (starting at 1) of the last caught panic.
    pub last_panic_tick: Option<u64>,
    /// Message of the last caught panic.
    pub last_panic: Option<String>,
}

impl GuardStats {
    /// True when at least one panic was caught.
    pub fn has_panics(&self) -> bool { self.panics > 0 }
}

/// Guard a tick body and record tick and panic counts.
/// Never stops the loop, however many panics happen.
pub fn guard_tick_counted<T>(stats: &mut GuardStats, f: impl FnOnce() -> T) -> Result<T, String> {
    match guard_tick_with_policy(stats, PanicPolicy::never_stop(), f) {
        GuardOutcome::Ran(value) => Ok(value),
        GuardOutcome::Panicked(message) | GuardOutcome::Stopped(message) => Err(message),
    }
}

/// How many panics in a row stop a guarded loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanicPolicy {
    /// Zero means never stop.
    pub max_consecutive_panics: u64,
}

impl PanicPolicy {
    pub const fn never_stop() -> Self { Self { max_consecutive_panics: 0 } }
    pub const fn stop_after(max_consecutive_panics: u64) -> Self {
        Self {
            max_consecutive_panics,
        }
    }
}

/// Result of one guarded tick under a policy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuardOutcome<T> {
    /// The tick finished normally.
    Ran(T),
    /// The tick panicked and the loop should continue.
    Panicked(String),
    /// The tick panicked and the policy says to stop the loop.
    Stopped(String),
}

/// Guard a tick body, record stats, and stop after too many panics in a row.
/// A tick that completes without a panic resets the consecutive count.
pub fn guard_tick_with_policy<T>(
    stats: &mut GuardStats,
    policy: PanicPolicy,
    f: impl FnOnce() -> T,
) -> GuardOutcome<T> {
    stats.ticks = stats.ticks.saturating_add(1);
    match guard_tick(f) {
        Ok(value) => {
            stats.consecutive_panics = 0;
            GuardOutcome::Ran(value)
        }
        Err(message) => {
            stats.panics = stats.panics.saturating_add(1);
            stats.consecutive_panics = stats.consecutive_panics.saturating_add(1);
            stats.last_panic_tick = Some(stats.ticks);
            stats.last_panic = Some(message.clone());
            if policy.max_consecutive_panics > 0
                && stats.consecutive_panics >= policy.max_consecutive_panics
            {
                GuardOutcome::Stopped(message)
            } else {
                GuardOutcome::Panicked(message)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_tick_returns_value() {
        let mut stats = GuardStats::default();
        let result = guard_tick_counted(&mut stats, || 42);
        assert_eq!(result, Ok(42));
        assert_eq!(stats.ticks, 1);
        assert_eq!(stats.panics, 0);
        assert_eq!(stats.consecutive_panics, 0);
        assert_eq!(stats.last_panic, None);
    }

    #[test]
    fn panicking_tick_is_caught_with_message() {
        let mut stats = GuardStats::default();
        let result = guard_tick_counted(&mut stats, || -> u32 { panic!("bad tick") });
        assert_eq!(result, Err("bad tick".to_string()));
        assert_eq!(stats.ticks, 1);
        assert_eq!(stats.panics, 1);
        assert_eq!(stats.consecutive_panics, 1);
        assert_eq!(stats.last_panic_tick, Some(1));
        assert_eq!(stats.last_panic.as_deref(), Some("bad tick"));
    }

    #[test]
    fn mutable_state_can_be_used_inside_the_guard() {
        let mut value = 0;
        let result = guard_tick(|| {
            value += 5;
            value
        });
        assert_eq!(result, Ok(5));
        assert_eq!(value, 5);
    }

    #[test]
    fn good_tick_resets_consecutive_panics() {
        let mut stats = GuardStats::default();
        let policy = PanicPolicy::stop_after(2);
        assert!(matches!(
            guard_tick_with_policy(&mut stats, policy, || -> u32 { panic!("one") }),
            GuardOutcome::Panicked(_)
        ));
        assert_eq!(
            guard_tick_with_policy(&mut stats, policy, || 7),
            GuardOutcome::Ran(7)
        );
        assert_eq!(stats.consecutive_panics, 0);
        assert!(matches!(
            guard_tick_with_policy(&mut stats, policy, || -> u32 { panic!("two") }),
            GuardOutcome::Panicked(_)
        ));
        assert_eq!(stats.panics, 2);
    }

    #[test]
    fn policy_stops_after_limit_in_a_row() {
        let mut stats = GuardStats::default();
        let policy = PanicPolicy::stop_after(2);
        assert!(matches!(
            guard_tick_with_policy(&mut stats, policy, || -> u32 { panic!("a") }),
            GuardOutcome::Panicked(_)
        ));
        let outcome = guard_tick_with_policy(&mut stats, policy, || -> u32 { panic!("b") });
        assert!(
            matches!(&outcome, GuardOutcome::Stopped(message) if message == "b"),
            "{outcome:?}"
        );
        assert_eq!(stats.ticks, 2);
        assert_eq!(stats.panics, 2);
        assert_eq!(stats.last_panic_tick, Some(2));
    }

    #[test]
    fn non_string_panic_payload_gets_a_message() {
        let result = guard_tick(|| {
            std::panic::panic_any(1234_u32);
        });
        assert_eq!(result.unwrap_err(), "panic with a non-string payload");
    }

    #[test]
    fn stats_report_panics() {
        let mut stats = GuardStats::default();
        assert!(!stats.has_panics());
        let _ = guard_tick_counted(&mut stats, || -> u32 { panic!("x") });
        assert!(stats.has_panics());
    }
}
