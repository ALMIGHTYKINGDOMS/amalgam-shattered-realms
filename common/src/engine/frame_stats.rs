//! Frame time overlay, debug screen and the frame budget helper.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Keeps the last N frame times and reports averages and slow frames.
#[derive(Clone, Debug)]
pub struct FrameTimeStats {
    window: VecDeque<f32>,
    capacity: usize,
    frames: u64,
    total_ms: f64,
}

impl FrameTimeStats {
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.max(1);
        Self {
            window: VecDeque::with_capacity(capacity),
            capacity,
            frames: 0,
            total_ms: 0.0,
        }
    }

    pub fn record(&mut self, frame_time: Duration) {
        let ms = frame_time.as_secs_f32() * 1000.0;
        self.record_ms(ms);
    }

    pub fn record_ms(&mut self, ms: f32) {
        if !ms.is_finite() || ms < 0.0 {
            return;
        }
        if self.window.len() == self.capacity {
            self.window.pop_front();
        }
        self.window.push_back(ms);
        self.frames += 1;
        self.total_ms += f64::from(ms);
    }

    pub fn frames(&self) -> u64 { self.frames }
    pub fn sample_count(&self) -> usize { self.window.len() }

    /// Average frame time over the sliding window, in milliseconds.
    pub fn average_ms(&self) -> f32 {
        if self.window.is_empty() {
            return 0.0;
        }
        self.window.iter().sum::<f32>() / self.window.len() as f32
    }

    pub fn average_fps(&self) -> f32 {
        let avg = self.average_ms();
        if avg <= f32::EPSILON { 0.0 } else { 1000.0 / avg }
    }

    /// Worst frame in the window.
    pub fn max_ms(&self) -> f32 {
        self.window.iter().copied().fold(0.0, f32::max)
    }

    /// The 99th percentile frame time (the slow outlier frames).
    pub fn p99_ms(&self) -> f32 {
        if self.window.is_empty() {
            return 0.0;
        }
        let mut sorted: Vec<f32> = self.window.iter().copied().collect();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let idx = ((sorted.len() as f32 * 0.99).ceil() as usize).saturating_sub(1);
        sorted[idx.min(sorted.len() - 1)]
    }

    /// Average over every frame since start, in milliseconds.
    pub fn lifetime_average_ms(&self) -> f32 {
        if self.frames == 0 {
            0.0
        } else {
            (self.total_ms / self.frames as f64) as f32
        }
    }

    pub fn clear(&mut self) {
        self.window.clear();
        self.frames = 0;
        self.total_ms = 0.0;
    }

    /// Short text for the frame time overlay.
    pub fn overlay_text(&self) -> String {
        format!(
            "{:.1} ms  {:.0} fps  worst {:.1} ms",
            self.average_ms(),
            self.average_fps(),
            self.max_ms()
        )
    }

    /// Lines for the debug screen.
    pub fn debug_lines(&self) -> Vec<String> {
        vec![
            format!("Frame: {:.2} ms", self.average_ms()),
            format!("FPS: {:.1}", self.average_fps()),
            format!("99% worst frame: {:.2} ms", self.p99_ms()),
            format!("Slowest frame: {:.2} ms", self.max_ms()),
            format!("Frames: {}", self.frames),
        ]
    }
}

/// Time one frame with a closure and record it.
pub fn time_frame<F: FnOnce()>(stats: &mut FrameTimeStats, f: F) {
    let start = Instant::now();
    f();
    stats.record(start.elapsed());
}

/// Result of a headless benchmark run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BenchmarkResult {
    pub frames: u32,
    pub average_ms: f32,
    pub p99_ms: f32,
    pub limit_ms: f32,
}

impl BenchmarkResult {
    pub fn passed(&self) -> bool { self.average_ms <= self.limit_ms }
}

/// Record the frame times from a list and check them against a limit.
pub fn evaluate_benchmark(samples_ms: &[f32], limit_ms: f32) -> BenchmarkResult {
    let mut stats = FrameTimeStats::new(samples_ms.len().max(1));
    for &ms in samples_ms {
        stats.record_ms(ms);
    }
    BenchmarkResult {
        frames: samples_ms.len() as u32,
        average_ms: stats.average_ms(),
        p99_ms: stats.p99_ms(),
        limit_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_and_debug_lines_report_frame_stats() {
        let mut stats = FrameTimeStats::new(4);
        for _ in 0..4 {
            stats.record(Duration::from_millis(20));
        }
        assert!((stats.average_ms() - 20.0).abs() < 1e-4);
        assert!((stats.average_fps() - 50.0).abs() < 0.1);
        assert!((stats.max_ms() - 20.0).abs() < 1e-4);
        let overlay = stats.overlay_text();
        assert!(overlay.contains("20.0 ms"));
        assert!(overlay.contains("50 fps"));
        let lines = stats.debug_lines();
        assert_eq!(lines.len(), 5);
        assert!(lines[0].contains("20.00 ms"));
    }

    #[test]
    fn window_slides_and_p99_finds_slow_frames() {
        let mut stats = FrameTimeStats::new(100);
        for _ in 0..98 {
            stats.record_ms(10.0);
        }
        stats.record_ms(40.0);
        stats.record_ms(50.0);
        assert!((stats.average_ms() - (10.0 * 98.0 + 90.0) / 100.0).abs() < 1e-3);
        assert!((stats.p99_ms() - 40.0).abs() < 1e-3);
        assert!((stats.max_ms() - 50.0).abs() < 1e-3);
        // Recording 100 more 10 ms frames pushes the spike out of the window.
        for _ in 0..100 {
            stats.record_ms(10.0);
        }
        assert!((stats.max_ms() - 10.0).abs() < 1e-3);
        assert_eq!(stats.sample_count(), 100);
        assert_eq!(stats.frames(), 200);
    }

    #[test]
    fn bad_samples_are_ignored() {
        let mut stats = FrameTimeStats::new(8);
        stats.record_ms(f32::NAN);
        stats.record_ms(-5.0);
        stats.record_ms(f32::INFINITY);
        assert_eq!(stats.sample_count(), 0);
        assert_eq!(stats.average_ms(), 0.0);
    }

    #[test]
    fn time_frame_records_a_sample() {
        let mut stats = FrameTimeStats::new(8);
        time_frame(&mut stats, || {
            std::thread::sleep(Duration::from_millis(2));
        });
        assert_eq!(stats.frames(), 1);
        assert!(stats.average_ms() >= 1.0);
    }

    #[test]
    fn benchmark_evaluation_checks_the_limit() {
        let good = evaluate_benchmark(&[10.0, 12.0, 11.0], 16.6);
        assert!(good.passed());
        assert_eq!(good.frames, 3);
        let bad = evaluate_benchmark(&[20.0, 25.0], 16.6);
        assert!(!bad.passed());
    }
}
