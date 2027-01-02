//! Startup step timer and breakdown report.
//!
//! Each startup step (settings, audio, profile, i18n, window, asset load,
//! registry load, save load, first chunk batches) is timed and written to the
//! run log, so a slow start can be read from one file.

use super::run_log::RunLog;
use std::time::Instant;

/// One finished startup step.
#[derive(Clone, Debug, PartialEq)]
pub struct StartupStep {
    pub name: String,
    pub ms: f64,
}

/// Collects the time of each startup step in order.
#[derive(Debug)]
pub struct StartupBreakdown {
    start: Instant,
    active: Vec<(String, Instant)>,
    steps: Vec<StartupStep>,
}

impl Default for StartupBreakdown {
    fn default() -> Self { Self::new() }
}

impl StartupBreakdown {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            active: Vec::new(),
            steps: Vec::new(),
        }
    }

    /// Mark the start of a step. The same step name can be used once at a time;
    /// nested step names are allowed.
    pub fn begin(&mut self, name: impl Into<String>) {
        self.active.push((name.into(), Instant::now()));
    }

    /// Mark the end of the most recent step with this name.
    pub fn end(&mut self, name: &str) {
        if let Some(pos) = self.active.iter().rposition(|(n, _)| n == name) {
            let (name, at) = self.active.remove(pos);
            let ms = at.elapsed().as_secs_f64() * 1000.0;
            self.steps.push(StartupStep { name, ms });
        }
    }

    /// Record a step that was timed elsewhere.
    pub fn record_ms(&mut self, name: impl Into<String>, ms: f64) {
        if ms.is_finite() && ms >= 0.0 {
            self.steps.push(StartupStep {
                name: name.into(),
                ms,
            });
        }
    }

    pub fn steps(&self) -> &[StartupStep] { &self.steps }

    /// Sum of the recorded step times, in milliseconds.
    pub fn total_ms(&self) -> f64 { self.steps.iter().map(|step| step.ms).sum() }

    /// Wall time since the timer was created, in milliseconds.
    pub fn elapsed_ms(&self) -> f64 { self.start.elapsed().as_secs_f64() * 1000.0 }

    /// Lines for the startup report: one line per step and a total line.
    pub fn report_lines(&self) -> Vec<String> {
        let mut lines: Vec<String> = self
            .steps
            .iter()
            .map(|step| format!("startup step {}: {:.1} ms", step.name, step.ms))
            .collect();
        lines.push(format!(
            "startup total: {:.1} ms (wall since timer start {:.1} ms)",
            self.total_ms(),
            self.elapsed_ms()
        ));
        lines
    }

    /// Write every step and the total into the run log.
    pub fn write_to(&self, log: &mut RunLog) {
        for step in &self.steps {
            log.step_finished(&step.name, step.ms);
        }
        log.line(format!(
            "startup total: {:.1} ms (wall since timer start {:.1} ms)",
            self.total_ms(),
            self.elapsed_ms()
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::run_log::RunMeta;
    use std::time::Duration;

    #[test]
    fn records_steps_in_order_with_times() {
        let mut breakdown = StartupBreakdown::new();
        breakdown.begin("settings");
        std::thread::sleep(Duration::from_millis(2));
        breakdown.end("settings");
        breakdown.begin("window");
        breakdown.begin("profile");
        breakdown.end("profile");
        breakdown.end("window");
        breakdown.record_ms("asset load", 123.4);
        breakdown.record_ms("bad", -1.0);
        breakdown.record_ms("bad", f64::NAN);
        let names: Vec<&str> = breakdown.steps().iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["settings", "profile", "window", "asset load"]);
        assert!(breakdown.steps()[0].ms >= 1.0);
        assert!((breakdown.total_ms() - (breakdown.steps()[1].ms + breakdown.steps()[2].ms + 123.4 + breakdown.steps()[0].ms)).abs() < 1e-6);
        let lines = breakdown.report_lines();
        assert!(lines.iter().any(|line| line.contains("startup step asset load: 123.4 ms")));
        assert!(lines.iter().any(|line| line.starts_with("startup total:")));
    }

    #[test]
    fn breakdown_is_written_to_the_run_log() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("amalgam_startup_{nanos}"));
        let mut log = RunLog::start(
            &dir,
            &RunMeta {
                product: "Amalgam".into(),
                version: "Amalgam engine 0.1.4".into(),
                device: "windows x86_64".into(),
                gpu: "unknown".into(),
            },
        );
        let mut breakdown = StartupBreakdown::new();
        breakdown.record_ms("settings", 12.5);
        breakdown.record_ms("window", 250.0);
        breakdown.write_to(&mut log);
        log.flush();
        let text = std::fs::read_to_string(log.path().unwrap()).unwrap();
        assert!(text.contains("step finished: settings (12.5 ms)"), "{text}");
        assert!(text.contains("step finished: window (250.0 ms)"), "{text}");
        assert!(text.contains("startup total:"), "{text}");
        std::fs::remove_dir_all(&dir).ok();
    }
}
