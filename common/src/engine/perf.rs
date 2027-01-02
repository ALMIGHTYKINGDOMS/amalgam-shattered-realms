//! Lightweight timing counters for chunk meshing, entity ticking, AI and world
//! generation.
//!
//! Counters use relaxed atomics so a scope can be placed on hot paths with
//! little cost. [`report`] and [`report_nonzero`] return readable text for logs
//! and tests.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Counts and total/max time for one named workload.
#[derive(Default)]
pub struct Counter {
    count: AtomicU64,
    total_ns: AtomicU64,
    max_ns: AtomicU64,
}

/// One read-only view of a counter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PerfSample {
    pub count: u64,
    pub total_ns: u64,
    pub max_ns: u64,
}

impl PerfSample {
    pub fn average_ns(&self) -> u64 {
        if self.count == 0 {
            0
        } else {
            self.total_ns / self.count
        }
    }

    pub fn average_ms(&self) -> f64 { self.average_ns() as f64 / 1_000_000.0 }

    pub fn max_ms(&self) -> f64 { self.max_ns as f64 / 1_000_000.0 }

    /// Samples per second over `window`. Zero when the window is empty.
    pub fn samples_per_sec(&self, window: Duration) -> f64 {
        let secs = window.as_secs_f64();
        if secs <= 0.0 {
            0.0
        } else {
            self.count as f64 / secs
        }
    }
}

impl Counter {
    pub const fn new() -> Self {
        Self {
            count: AtomicU64::new(0),
            total_ns: AtomicU64::new(0),
            max_ns: AtomicU64::new(0),
        }
    }

    pub fn record_ns(&self, ns: u64) {
        self.count.fetch_add(1, Ordering::Relaxed);
        self.total_ns.fetch_add(ns, Ordering::Relaxed);
        self.max_ns.fetch_max(ns, Ordering::Relaxed);
    }

    pub fn record(&self, duration: Duration) {
        self.record_ns(duration.as_nanos().min(u128::from(u64::MAX)) as u64);
    }

    pub fn snapshot(&self) -> PerfSample {
        PerfSample {
            count: self.count.load(Ordering::Relaxed),
            total_ns: self.total_ns.load(Ordering::Relaxed),
            max_ns: self.max_ns.load(Ordering::Relaxed),
        }
    }

    pub fn reset(&self) {
        self.count.store(0, Ordering::Relaxed);
        self.total_ns.store(0, Ordering::Relaxed);
        self.max_ns.store(0, Ordering::Relaxed);
    }

    /// True when nothing was recorded since the last reset.
    pub fn is_empty(&self) -> bool { self.snapshot().count == 0 }

    /// Add a finished sample to this counter (for example from a worker thread
    /// that measured its own part of a job).
    pub fn merge(&self, sample: PerfSample) {
        self.count.fetch_add(sample.count, Ordering::Relaxed);
        self.total_ns.fetch_add(sample.total_ns, Ordering::Relaxed);
        self.max_ns.fetch_max(sample.max_ns, Ordering::Relaxed);
    }
}

/// Times one scope while it is alive and records it in the counter on drop.
pub struct Scope<'a> {
    counter: &'a Counter,
    start: Instant,
}

impl Drop for Scope<'_> {
    fn drop(&mut self) { self.counter.record(self.start.elapsed()); }
}

/// Start timing a scope in `counter`.
pub fn scope(counter: &Counter) -> Scope<'_> {
    Scope {
        counter,
        start: Instant::now(),
    }
}

pub static CHUNK_MESH: Counter = Counter::new();
pub static ENTITY_TICK: Counter = Counter::new();
pub static AI_TICK: Counter = Counter::new();
pub static WORLD_GEN: Counter = Counter::new();
pub static CIV_CREATE: Counter = Counter::new();
pub static CIV_SITES: Counter = Counter::new();
pub static CIV_PLACE: Counter = Counter::new();
pub static CIV_RESOURCES: Counter = Counter::new();
pub static CIV_ECON: Counter = Counter::new();
pub static CIV_SEARCH: Counter = Counter::new();
pub static CIV_ESTABLISH: Counter = Counter::new();
pub static CIV_FIND_LOC: Counter = Counter::new();
pub static CIV_TOWN_ATTR: Counter = Counter::new();
pub static CIV_ROUTE: Counter = Counter::new();
pub static CIV_FIND_PATH: Counter = Counter::new();

/// All named counters in report order.
pub fn all() -> [(&'static str, &'static Counter); 15] {
    [
        ("chunk_mesh", &CHUNK_MESH),
        ("entity_tick", &ENTITY_TICK),
        ("ai_tick", &AI_TICK),
        ("world_gen", &WORLD_GEN),
        ("civ_create", &CIV_CREATE),
        ("civ_sites", &CIV_SITES),
        ("civ_place", &CIV_PLACE),
        ("civ_resources", &CIV_RESOURCES),
        ("civ_econ", &CIV_ECON),
        ("civ_search", &CIV_SEARCH),
        ("civ_establish", &CIV_ESTABLISH),
        ("civ_find_loc", &CIV_FIND_LOC),
        ("civ_town_attr", &CIV_TOWN_ATTR),
        ("civ_route", &CIV_ROUTE),
        ("civ_find_path", &CIV_FIND_PATH),
    ]
}

/// One stable text line for a counter sample.
pub fn format_line(name: &str, sample: PerfSample) -> String {
    format!(
        "{name}: count={} avg={:.3}ms max={:.3}ms\n",
        sample.count,
        sample.average_ms(),
        sample.max_ms()
    )
}

/// Readable one-line-per-counter report.
pub fn report() -> String {
    let mut out = String::new();
    for (name, counter) in all() {
        out.push_str(&format_line(name, counter.snapshot()));
    }
    out
}

/// Like [`report`] but only counters that have at least one sample.
pub fn report_nonzero() -> String {
    let mut out = String::new();
    for (name, counter) in all() {
        let sample = counter.snapshot();
        if sample.count > 0 {
            out.push_str(&format_line(name, sample));
        }
    }
    out
}

/// Reset every built-in counter.
pub fn reset_all() {
    for (_, counter) in all() {
        counter.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_tracks_count_total_and_max() {
        let counter = Counter::new();
        counter.record_ns(100);
        counter.record_ns(300);
        let sample = counter.snapshot();
        assert_eq!(sample.count, 2);
        assert_eq!(sample.total_ns, 400);
        assert_eq!(sample.max_ns, 300);
        assert_eq!(sample.average_ns(), 200);
        assert!((sample.max_ms() - 0.0003).abs() < 1e-9);
        assert!(!counter.is_empty());
        counter.reset();
        assert_eq!(counter.snapshot(), PerfSample::default());
        assert!(counter.is_empty());
    }

    #[test]
    fn scope_records_on_drop() {
        let counter = Counter::new();
        {
            let _scope = scope(&counter);
            std::hint::black_box(1 + 1);
        }
        assert_eq!(counter.snapshot().count, 1);
    }

    #[test]
    fn report_lists_every_counter() {
        reset_all();
        CHUNK_MESH.record_ns(2_000_000);
        let text = report();
        assert!(text.contains("chunk_mesh: count=1"));
        assert!(text.contains("avg=2.000ms"));
        assert!(text.contains("entity_tick"));
        assert!(text.contains("ai_tick"));
        assert!(text.contains("world_gen"));
        assert!(text.contains("civ_resources"));
        reset_all();
    }

    #[test]
    fn report_nonzero_skips_empty_counters() {
        reset_all();
        CIV_PLACE.record_ns(5_000_000);
        let text = report_nonzero();
        assert!(text.contains("civ_place: count=1 avg=5.000ms"));
        assert!(!text.contains("civ_create"));
        reset_all();
    }

    #[test]
    fn merge_adds_samples_from_threads() {
        let counter = Counter::new();
        counter.record_ns(100);
        counter.merge(PerfSample {
            count: 3,
            total_ns: 900,
            max_ns: 500,
        });
        let sample = counter.snapshot();
        assert_eq!(sample.count, 4);
        assert_eq!(sample.total_ns, 1000);
        assert_eq!(sample.max_ns, 500);
    }

    #[test]
    fn samples_per_sec_and_empty_window() {
        let sample = PerfSample {
            count: 50,
            total_ns: 50,
            max_ns: 1,
        };
        assert_eq!(sample.samples_per_sec(Duration::from_secs(5)), 10.0);
        assert_eq!(sample.samples_per_sec(Duration::ZERO), 0.0);
    }
}
