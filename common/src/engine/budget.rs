//! Budget limits with rate-limited log lines.
//!
//! A slow frame or a full asset budget should be visible in the log without
//! filling the log file. [`BudgetMonitor`] counts overruns and skipped work,
//! and returns a ready-to-log line at most once every `warn_every` frames.

/// Counters and rate limiting for one budget.
#[derive(Clone, Debug)]
pub struct BudgetMonitor {
    name: &'static str,
    limit_ms: f32,
    warn_every: u32,
    frames_since_warn: u32,
    /// Frames over the time limit since start.
    pub overruns: u64,
    /// Work items skipped by a budget since start.
    pub skipped: u64,
    /// Overruns that did not get their own log line because of rate limiting.
    pub suppressed: u64,
    worst_ms: f32,
}

impl BudgetMonitor {
    /// `limit_ms` is the frame time limit in milliseconds (zero or less turns
    /// the frame check off). `warn_every` is the minimum number of frames
    /// between log lines (clamped to at least 1).
    pub fn new(name: &'static str, limit_ms: f32, warn_every: u32) -> Self {
        Self {
            name,
            limit_ms: if limit_ms.is_finite() && limit_ms > 0.0 {
                limit_ms
            } else {
                0.0
            },
            warn_every: warn_every.max(1),
            frames_since_warn: 0,
            overruns: 0,
            skipped: 0,
            suppressed: 0,
            worst_ms: 0.0,
        }
    }

    pub fn name(&self) -> &'static str { self.name }
    pub fn limit_ms(&self) -> f32 { self.limit_ms }
    pub fn worst_ms(&self) -> f32 { self.worst_ms }

    /// Observe one frame time. Returns a log line when the limit is exceeded
    /// and the rate limit allows a line, otherwise `None`.
    pub fn observe_frame(&mut self, frame_ms: f32) -> Option<String> {
        if !frame_ms.is_finite() || frame_ms < 0.0 {
            return None;
        }
        self.frames_since_warn = self.frames_since_warn.saturating_add(1);
        if self.limit_ms <= 0.0 || frame_ms <= self.limit_ms {
            return None;
        }
        self.overruns = self.overruns.saturating_add(1);
        self.worst_ms = self.worst_ms.max(frame_ms);
        // A new overrun can be logged right away when the interval passed;
        // further overruns wait for the interval.
        if self.frames_since_warn >= self.warn_every {
            let suppressed = self.suppressed;
            self.frames_since_warn = 0;
            self.suppressed = 0;
            let extra = if suppressed > 0 {
                format!(", {suppressed} earlier overruns not logged")
            } else {
                String::new()
            };
            Some(format!(
                "budget '{}' exceeded: frame {frame_ms:.1} ms > limit {:.1} ms ({} overruns, worst {:.1} ms{extra})",
                self.name, self.limit_ms, self.overruns, self.worst_ms
            ))
        } else {
            self.suppressed = self.suppressed.saturating_add(1);
            None
        }
    }

    /// Record work items skipped because a budget was full. Returns a log line
    /// when the rate limit allows one.
    pub fn record_skipped(&mut self, count: u64) -> Option<String> {
        if count == 0 {
            return None;
        }
        self.skipped = self.skipped.saturating_add(count);
        self.frames_since_warn = self.frames_since_warn.saturating_add(1);
        if self.frames_since_warn >= self.warn_every {
            let suppressed = self.suppressed;
            self.frames_since_warn = 0;
            self.suppressed = 0;
            Some(format!(
                "budget '{}' full: {} work items skipped so far ({} since last line)",
                self.name,
                self.skipped,
                count.saturating_add(suppressed)
            ))
        } else {
            self.suppressed = self.suppressed.saturating_add(1);
            None
        }
    }

    /// One-line summary for logs at shutdown or on the debug screen.
    pub fn summary(&self) -> String {
        format!(
            "budget '{}': limit {:.1} ms, overruns {}, worst {:.1} ms, skipped {}",
            self.name, self.limit_ms, self.overruns, self.worst_ms, self.skipped
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn under_limit_produces_no_line() {
        let mut monitor = BudgetMonitor::new("frame", 16.0, 10);
        for _ in 0..100 {
            assert!(monitor.observe_frame(10.0).is_none());
        }
        assert_eq!(monitor.overruns, 0);
        assert_eq!(monitor.worst_ms(), 0.0);
    }

    #[test]
    fn first_overrun_logs_after_interval() {
        let mut monitor = BudgetMonitor::new("frame", 16.0, 10);
        for _ in 0..9 {
            assert!(monitor.observe_frame(5.0).is_none());
        }
        let line = monitor.observe_frame(40.0).expect("line after interval");
        assert!(line.contains("budget 'frame' exceeded"), "{line}");
        assert!(line.contains("40.0 ms"), "{line}");
        assert!(line.contains("limit 16.0 ms"), "{line}");
        // Next overrun right away is suppressed.
        assert!(monitor.observe_frame(50.0).is_none());
        assert_eq!(monitor.overruns, 2);
        assert_eq!(monitor.worst_ms(), 50.0);
        assert_eq!(monitor.suppressed, 1);
    }

    #[test]
    fn suppressed_overruns_are_reported_in_the_next_line() {
        let mut monitor = BudgetMonitor::new("frame", 16.0, 2);
        assert!(monitor.observe_frame(20.0).is_none());
        let line = monitor.observe_frame(25.0).expect("interval reached");
        assert!(line.contains("1 earlier overruns not logged"), "{line}");
        assert_eq!(monitor.suppressed, 0);
    }

    #[test]
    fn limit_zero_turns_check_off() {
        let mut monitor = BudgetMonitor::new("off", 0.0, 1);
        for _ in 0..8 {
            assert!(monitor.observe_frame(500.0).is_none());
        }
        assert_eq!(monitor.overruns, 0);
    }

    #[test]
    fn bad_samples_are_ignored() {
        let mut monitor = BudgetMonitor::new("frame", 16.0, 1);
        assert!(monitor.observe_frame(f32::NAN).is_none());
        assert!(monitor.observe_frame(-3.0).is_none());
        assert_eq!(monitor.overruns, 0);
    }

    #[test]
    fn skipped_work_logs_a_line() {
        let mut monitor = BudgetMonitor::new("chunks", 0.0, 3);
        assert!(monitor.record_skipped(1).is_none());
        assert!(monitor.record_skipped(1).is_none());
        let line = monitor.record_skipped(2).expect("interval reached");
        assert!(line.contains("budget 'chunks' full"), "{line}");
        assert!(line.contains("4 work items skipped so far"), "{line}");
        assert!(monitor.record_skipped(0).is_none());
        assert_eq!(monitor.skipped, 4);
    }

    #[test]
    fn summary_lists_counts() {
        let mut monitor = BudgetMonitor::new("frame", 16.0, 1);
        let _ = monitor.observe_frame(30.0);
        let summary = monitor.summary();
        assert!(summary.contains("overruns 1"), "{summary}");
        assert!(summary.contains("worst 30.0 ms"), "{summary}");
    }
}
