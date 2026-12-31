//! Network quality helpers: reconnect after a dropped connection and lower
//! input delay by smoothing latency.

use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReconnectPolicy {
    pub base_delay_ms: u64,
    pub max_delay_ms: u64,
    pub backoff_multiplier: f32,
    pub max_attempts: u32,
}

impl Default for ReconnectPolicy {
    fn default() -> Self {
        Self {
            base_delay_ms: 500,
            max_delay_ms: 15_000,
            backoff_multiplier: 2.0,
            max_attempts: 8,
        }
    }
}

impl ReconnectPolicy {
    /// Delay before attempt `attempt` (1 = first retry). `jitter` is 0..1 and
    /// spreads retries so a whole server does not reconnect at once.
    pub fn delay(&self, attempt: u32, jitter: f32) -> Duration {
        let attempt = attempt.max(1).min(32);
        let exp = (attempt - 1) as i32;
        let base = self.base_delay_ms as f64 * (self.backoff_multiplier.max(1.0) as f64).powi(exp);
        let capped = base.min(self.max_delay_ms as f64).max(0.0);
        let jitter = jitter.clamp(0.0, 1.0) as f64;
        // Spread between 75% and 100% of the delay.
        let ms = capped * (0.75 + 0.25 * (1.0 - jitter));
        Duration::from_millis(ms.round() as u64)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReconnectAction {
    /// Wait; nothing to do yet.
    Idle,
    /// Try to connect now.
    Retry { attempt: u32 },
    /// No more attempts; report the disconnect to the player.
    GiveUp,
}

#[derive(Clone, Debug)]
pub struct ReconnectState {
    policy: ReconnectPolicy,
    attempt: u32,
    next_retry: Option<Duration>,
    now: Duration,
    connected: bool,
}

impl ReconnectState {
    pub fn new(policy: ReconnectPolicy) -> Self {
        Self {
            policy,
            attempt: 0,
            next_retry: None,
            now: Duration::ZERO,
            connected: false,
        }
    }

    pub fn is_connected(&self) -> bool { self.connected }
    pub fn attempts(&self) -> u32 { self.attempt }
    /// The resume token stays the same across retries so the server can put
    /// the player back into the same session.
    pub fn resume_token(&self, session: &str) -> String { format!("resume:{session}") }

    /// The connection was lost. Schedule the first retry.
    pub fn on_disconnected(&mut self) {
        self.connected = false;
        self.attempt = 0;
        self.schedule_next();
    }

    fn schedule_next(&mut self) {
        self.attempt = self.attempt.saturating_add(1);
        if self.attempt > self.policy.max_attempts {
            self.next_retry = None;
            return;
        }
        // Deterministic jitter from attempt number keeps tests repeatable.
        let jitter = ((self.attempt as f32 * 0.618_034) % 1.0).clamp(0.0, 1.0);
        let delay = self.policy.delay(self.attempt, jitter);
        self.next_retry = Some(self.now + delay);
    }

    /// Advance the clock. Returns `Retry` when it is time to connect again.
    pub fn poll(&mut self, now: Duration) -> ReconnectAction {
        self.now = now;
        if self.connected {
            return ReconnectAction::Idle;
        }
        match self.next_retry {
            None if self.attempt > self.policy.max_attempts => ReconnectAction::GiveUp,
            None => ReconnectAction::Idle,
            Some(at) if now >= at => {
                let attempt = self.attempt;
                // The attempted connect failed if we poll again later; schedule
                // the next retry when the caller reports failure.
                self.next_retry = None;
                ReconnectAction::Retry { attempt }
            },
            Some(_) => ReconnectAction::Idle,
        }
    }

    /// The connection attempt failed. Move to the next backoff step.
    pub fn on_attempt_failed(&mut self) {
        if self.connected {
            return;
        }
        if self.attempt > self.policy.max_attempts {
            return;
        }
        // `attempt` already counts the failed try.
        self.attempt = self.attempt.min(self.policy.max_attempts);
        let next = self.attempt + 1;
        if next > self.policy.max_attempts {
            self.attempt = next;
            self.next_retry = None;
            return;
        }
        let saved = self.attempt;
        self.attempt = next;
        let jitter = ((next as f32 * 0.618_034) % 1.0).clamp(0.0, 1.0);
        self.next_retry = Some(self.now + self.policy.delay(next, jitter));
        let _ = saved;
    }

    /// The connection is back. Reset retries.
    pub fn on_connected(&mut self) {
        self.connected = true;
        self.attempt = 0;
        self.next_retry = None;
    }
}

/// Smooth round-trip time so the client can pick a low, steady interpolation
/// delay instead of reacting to every spike.
#[derive(Clone, Debug, Default)]
pub struct LatencySmoother {
    smoothed_ms: f32,
    initialized: bool,
}

impl LatencySmoother {
    pub fn sample(&mut self, rtt_ms: f32) -> f32 {
        let rtt = rtt_ms.clamp(0.0, 5000.0);
        if !self.initialized {
            self.smoothed_ms = rtt;
            self.initialized = true;
        } else {
            // Fast up, slow down: react at once to a better connection, ease
            // back after a spike.
            let alpha = if rtt < self.smoothed_ms { 0.5 } else { 0.1 };
            self.smoothed_ms += (rtt - self.smoothed_ms) * alpha;
        }
        self.smoothed_ms
    }

    pub fn value(&self) -> f32 { self.smoothed_ms }

    /// Interpolation delay for a server tick rate. Enough to hide half a tick
    /// plus one-way latency, capped so the game never feels sluggish.
    pub fn interpolation_delay_ms(&self, tick_rate_hz: f32) -> f32 {
        let tick_ms = 1000.0 / tick_rate_hz.max(1.0);
        (tick_ms * 0.5 + self.smoothed_ms * 0.5).clamp(tick_ms * 0.5, 250.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_grows_and_caps() {
        let p = ReconnectPolicy::default();
        let d1 = p.delay(1, 0.0);
        let d2 = p.delay(2, 0.0);
        let d3 = p.delay(3, 0.0);
        assert!(d2 > d1);
        assert!(d3 > d2);
        let capped = p.delay(30, 0.0);
        assert!(capped <= Duration::from_millis(p.max_delay_ms));
        // Jitter shortens but never exceeds the base delay.
        let jittered = p.delay(3, 1.0);
        assert!(jittered <= d3);
        assert!(jittered >= Duration::from_millis(1_500));
    }

    #[test]
    fn reconnects_after_a_drop_and_resets_when_back() {
        let mut state = ReconnectState::new(ReconnectPolicy::default());
        state.on_connected();
        assert!(state.is_connected());
        state.on_disconnected();
        assert!(!state.is_connected());
        assert_eq!(state.poll(Duration::from_millis(0)), ReconnectAction::Idle);
        let first = state.poll(Duration::from_secs(5));
        assert!(matches!(first, ReconnectAction::Retry { attempt: 1 }));
        state.on_attempt_failed();
        // Second attempt waits longer.
        let early = Duration::from_millis(5_000 + 600);
        assert_eq!(state.poll(early), ReconnectAction::Idle);
        let second = state.poll(Duration::from_secs(20));
        assert!(matches!(second, ReconnectAction::Retry { attempt: 2 }));
        state.on_connected();
        assert_eq!(state.attempts(), 0);
        assert_eq!(state.poll(Duration::from_secs(100)), ReconnectAction::Idle);
    }

    #[test]
    fn gives_up_after_max_attempts() {
        let policy = ReconnectPolicy {
            backoff_multiplier: 1.0,
            base_delay_ms: 10,
            max_delay_ms: 10,
            max_attempts: 2,
        };
        let mut state = ReconnectState::new(policy);
        state.on_disconnected();
        let mut now = Duration::ZERO;
        let mut retries = 0;
        let mut gave_up = false;
        for _ in 0..100 {
            now += Duration::from_millis(50);
            match state.poll(now) {
                ReconnectAction::Retry { .. } => {
                    retries += 1;
                    state.on_attempt_failed();
                },
                ReconnectAction::GiveUp => {
                    gave_up = true;
                    break;
                },
                ReconnectAction::Idle => {},
            }
        }
        assert_eq!(retries, 2);
        assert!(gave_up, "should give up after max attempts");
    }

    #[test]
    fn resume_token_is_stable_across_retries() {
        let mut state = ReconnectState::new(ReconnectPolicy::default());
        let first = state.resume_token("abc");
        state.on_disconnected();
        let _ = state.poll(Duration::from_secs(10));
        assert_eq!(first, state.resume_token("abc"));
    }

    #[test]
    fn latency_smoothing_lowers_delay_on_good_links() {
        let mut s = LatencySmoother::default();
        assert_eq!(s.sample(40.0), 40.0);
        // A spike is eased in, not followed at once.
        let after_spike = s.sample(400.0);
        assert!(after_spike < 100.0);
        // A better link is followed quickly.
        let better = s.sample(20.0);
        assert!(better < after_spike);
        let delay = s.interpolation_delay_ms(60.0);
        // 60 Hz -> 16.7 ms tick, delay stays small on a good link.
        assert!(delay < 60.0, "delay {delay} should stay low");
        // A bad link gets more delay but never above the cap.
        let mut slow = LatencySmoother::default();
        for _ in 0..20 {
            slow.sample(2000.0);
        }
        assert!(slow.interpolation_delay_ms(60.0) <= 250.0);
    }
}
