//! Catch panics at a server tick boundary.
//!
//! The server loop calls [`guard_tick`] around one tick. A panic inside a system
//! is logged and the loop continues with the next tick instead of ending the
//! whole server process. This only catches panics in builds that use unwinding;
//! the release profile currently sets `panic = "abort"`, so a release build
//! still stops on a panic until that profile setting is changed.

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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GuardStats {
    pub ticks: u64,
    pub panics: u64,
}

/// Guard a tick body and record tick and panic counts.
pub fn guard_tick_counted<T>(stats: &mut GuardStats, f: impl FnOnce() -> T) -> Result<T, String> {
    stats.ticks = stats.ticks.saturating_add(1);
    let result = guard_tick(f);
    if result.is_err() {
        stats.panics = stats.panics.saturating_add(1);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_tick_returns_value() {
        let mut stats = GuardStats::default();
        let result = guard_tick_counted(&mut stats, || 42);
        assert_eq!(result, Ok(42));
        assert_eq!(stats, GuardStats { ticks: 1, panics: 0 });
    }

    #[test]
    fn panicking_tick_is_caught_with_message() {
        let mut stats = GuardStats::default();
        let result = guard_tick_counted(&mut stats, || -> u32 { panic!("bad tick") });
        assert_eq!(result, Err("bad tick".to_string()));
        assert_eq!(stats, GuardStats { ticks: 1, panics: 1 });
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
}
