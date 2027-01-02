//! Phone speed timings (s11): start-up to the first frame, world load time
//! and chunk streaming. The values feed the Phone settings page and the log.
//!
//! The tracker is plain logic driven with timestamps so it is tested on the
//! desktop; the game calls `speed::tick` once per frame.

use std::{
    sync::{Mutex, OnceLock},
    time::Instant,
};

fn ms(secs: f32) -> u32 {
    (secs.max(0.0) * 1000.0).round() as u32
}

#[derive(Clone, Debug, Default)]
pub struct SpeedTracker {
    startup_ms: Option<u32>,
    world_start: Option<f32>,
    world_load_ms: Option<u32>,
    streaming_start: Option<f32>,
    streaming_ms: Option<u32>,
    streaming: bool,
    pending_chunks: u32,
    in_session: bool,
}

impl SpeedTracker {
    pub fn new() -> Self { Self::default() }

    /// Call once per frame. `now` is seconds since the app started.
    pub fn step(&mut self, now: f32, state: Option<&str>, frame_drawn: bool, pending_chunks: u32) {
        if frame_drawn && self.startup_ms.is_none() {
            self.startup_ms = Some(ms(now));
        }
        let session = state == Some("Session");
        if session && !self.in_session {
            self.in_session = true;
            self.world_start = Some(now);
            self.world_load_ms = None;
            self.streaming_start = None;
            self.streaming_ms = None;
            self.streaming = false;
            self.pending_chunks = pending_chunks;
        } else if !session {
            self.in_session = false;
        }
        if session && frame_drawn {
            if self.world_load_ms.is_none() {
                if let Some(start) = self.world_start {
                    self.world_load_ms = Some(ms(now - start));
                }
            }
            if self.world_load_ms.is_some() && self.streaming_start.is_none() {
                self.streaming_start = Some(now);
            }
            self.pending_chunks = pending_chunks;
            if pending_chunks > 0 {
                self.streaming = true;
            } else if self.streaming {
                self.streaming = false;
                if self.streaming_ms.is_none() {
                    if let Some(start) = self.streaming_start {
                        self.streaming_ms = Some(ms(now - start));
                    }
                }
            }
        }
    }

    pub fn startup_ms(&self) -> Option<u32> { self.startup_ms }
    pub fn world_load_ms(&self) -> Option<u32> { self.world_load_ms }
    pub fn streaming_ms(&self) -> Option<u32> { self.streaming_ms }
    pub fn is_streaming(&self) -> bool { self.streaming }
    pub fn pending_chunks(&self) -> u32 { self.pending_chunks }
    pub fn snapshot(&self) -> SpeedSnapshot {
        SpeedSnapshot {
            startup_ms: self.startup_ms,
            world_load_ms: self.world_load_ms,
            streaming_ms: self.streaming_ms,
            streaming: self.streaming,
            pending_chunks: self.pending_chunks,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpeedSnapshot {
    pub startup_ms: Option<u32>,
    pub world_load_ms: Option<u32>,
    pub streaming_ms: Option<u32>,
    pub streaming: bool,
    pub pending_chunks: u32,
}

impl SpeedSnapshot {
    fn log_key(&self) -> (Option<u32>, Option<u32>, Option<u32>, bool) {
        (self.startup_ms, self.world_load_ms, self.streaming_ms, self.streaming)
    }
    fn secs(ms: Option<u32>) -> String {
        match ms {
            Some(ms) => format!("{:.1} s", ms as f32 / 1000.0),
            None => "Not yet".to_owned(),
        }
    }
    pub fn startup_line(&self) -> String {
        format!("Start-up: {}", Self::secs(self.startup_ms))
    }
    pub fn world_load_line(&self) -> String {
        format!("World load: {}", Self::secs(self.world_load_ms))
    }
    pub fn streaming_line(&self) -> String {
        if self.streaming {
            format!("Chunks: streaming, {} left", self.pending_chunks)
        } else if let Some(ms) = self.streaming_ms {
            format!("Chunks: streamed in {:.1} s", ms as f32 / 1000.0)
        } else {
            "Chunks: waiting".to_owned()
        }
    }
}

static START: OnceLock<Instant> = OnceLock::new();
static TRACKER: OnceLock<Mutex<SpeedTracker>> = OnceLock::new();
static PENDING_CHUNKS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Mark the start time (the first call wins).
pub fn init_start() {
    let _ = START.get_or_init(Instant::now);
}

/// Chunk jobs still waiting to load or mesh, updated by the terrain.
pub fn set_pending_chunks(n: u32) {
    PENDING_CHUNKS.store(n, std::sync::atomic::Ordering::Relaxed);
}

fn tracker() -> &'static Mutex<SpeedTracker> {
    TRACKER.get_or_init(|| Mutex::new(SpeedTracker::new()))
}

/// Call once per frame with the top play state name and whether a frame drew.
pub fn tick(state: Option<&str>, frame_drawn: bool) {
    init_start();
    let now = START.get().map(|s| s.elapsed().as_secs_f32()).unwrap_or(0.0);
    let pending = PENDING_CHUNKS.load(std::sync::atomic::Ordering::Relaxed);
    let (before, after) = {
        let mut guard = tracker().lock().unwrap_or_else(|e| e.into_inner());
        let before = guard.snapshot();
        guard.step(now, state, frame_drawn, pending);
        (before, guard.snapshot())
    };
    if after.log_key() != before.log_key() {
        log_lines();
    }
}

pub fn snapshot() -> SpeedSnapshot {
    let guard = tracker().lock().unwrap_or_else(|e| e.into_inner());
    guard.snapshot()
}

/// Put the three timing lines into the log.
pub fn log_lines() {
    let s = snapshot();
    tracing::info!(
        "SPEED REPORT: {} | {} | {}",
        s.startup_line(),
        s.world_load_line(),
        s.streaming_line()
    );
}

#[cfg(test)]
mod s11_tests {
    use super::*;

    #[test]
    fn tracker_records_startup_world_load_and_streaming() {
        let mut t = SpeedTracker::new();
        // Menu frames: start-up is the first drawn frame.
        t.step(0.5, Some("Title"), false, 0);
        assert_eq!(t.startup_ms(), None);
        t.step(1.25, Some("Title"), true, 0);
        assert_eq!(t.startup_ms(), Some(1250));
        t.step(2.0, Some("Title"), true, 0);
        assert_eq!(t.startup_ms(), Some(1250));
        // Session starts but no frame drawn yet: world load is not done.
        t.step(2.2, Some("Session"), false, 20);
        assert_eq!(t.world_load_ms(), None);
        // First drawn Session frame ends the world load.
        t.step(5.2, Some("Session"), true, 20);
        assert_eq!(t.world_load_ms(), Some(3000));
        assert!(t.is_streaming());
        assert_eq!(t.pending_chunks(), 20);
        t.step(6.0, Some("Session"), true, 4);
        assert!(t.is_streaming());
        // All chunks arrive: streaming time is recorded once.
        t.step(6.7, Some("Session"), true, 0);
        assert!(!t.is_streaming());
        assert_eq!(t.streaming_ms(), Some(1500));
        t.step(8.0, Some("Session"), true, 0);
        assert_eq!(t.streaming_ms(), Some(1500));
        // Leaving the world and entering a new one resets world load.
        t.step(9.0, Some("Title"), true, 0);
        t.step(10.0, Some("Session"), true, 0);
        assert_eq!(t.world_load_ms(), Some(0));
        assert_eq!(t.startup_ms(), Some(1250));
        // Lines show real times and states in words.
        let s = SpeedSnapshot {
            startup_ms: Some(1250),
            world_load_ms: Some(3000),
            streaming_ms: Some(1500),
            streaming: false,
            pending_chunks: 0,
        };
        assert_eq!(s.startup_line(), "Start-up: 1.2 s");
        assert_eq!(s.world_load_line(), "World load: 3.0 s");
        assert_eq!(s.streaming_line(), "Chunks: streamed in 1.5 s");
        let busy = SpeedSnapshot { streaming: true, pending_chunks: 7, ..s };
        assert_eq!(busy.streaming_line(), "Chunks: streaming, 7 left");
        assert_eq!(SpeedSnapshot::default().startup_line(), "Start-up: Not yet");
    }
}
