//! Process memory reading for the debug screen and logs.
//!
//! The working set (resident memory) is read from the operating system without
//! a new dependency: on Windows through `K32GetProcessMemoryInfo`, on Linux
//! from `/proc/self/statm`. Other systems report `None`, and the screen shows
//! "n/a" instead of a wrong number.

/// Working set (resident memory) of this process in bytes, if the operating
/// system can report it.
pub fn working_set_bytes() -> Option<u64> {
    imp::working_set_bytes()
}

/// Total physical RAM of this machine in bytes, if the operating system can
/// report it.
pub fn total_ram_bytes() -> Option<u64> { imp::total_ram_bytes() }

/// Short human-readable size, e.g. `512.4 MB`.
pub fn format_bytes(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = 1024 * KIB;
    const GIB: u64 = 1024 * MIB;
    if bytes >= GIB {
        format!("{:.2} GB", bytes as f64 / GIB as f64)
    } else if bytes >= MIB {
        format!("{:.1} MB", bytes as f64 / MIB as f64)
    } else if bytes >= KIB {
        format!("{:.1} KB", bytes as f64 / KIB as f64)
    } else {
        format!("{bytes} B")
    }
}

/// One-line memory text for the debug screen and logs.
pub fn memory_line() -> String {
    match working_set_bytes() {
        Some(bytes) => format!("Memory: {} (working set)", format_bytes(bytes)),
        None => "Memory: n/a on this system".to_string(),
    }
}

/// Samples process memory at most once every `interval` calls so the debug
/// screen stays cheap, and keeps the peak value for the session.
#[derive(Clone, Debug)]
pub struct MemorySampler {
    interval: u32,
    countdown: u32,
    current: Option<u64>,
    peak: u64,
    samples: u64,
}

impl MemorySampler {
    pub fn new(interval: u32) -> Self {
        Self {
            interval: interval.max(1),
            countdown: 0,
            current: None,
            peak: 0,
            samples: 0,
        }
    }

    /// Take a new reading when the interval has passed. Returns true when a
    /// new reading was taken.
    pub fn update(&mut self) -> bool {
        if self.countdown > 0 {
            self.countdown -= 1;
            return false;
        }
        self.countdown = self.interval - 1;
        let reading = working_set_bytes();
        self.current = reading;
        if let Some(bytes) = reading {
            self.peak = self.peak.max(bytes);
        }
        self.samples = self.samples.saturating_add(1);
        true
    }

    /// Force a reading now (for the first frame or a key press).
    pub fn refresh(&mut self) {
        self.countdown = 0;
        self.update();
    }

    pub fn current(&self) -> Option<u64> { self.current }
    pub fn peak(&self) -> u64 { self.peak }
    pub fn samples(&self) -> u64 { self.samples }

    pub fn debug_line(&self) -> String {
        match self.current {
            Some(bytes) => format!(
                "Memory: {} now, {} peak",
                format_bytes(bytes),
                format_bytes(self.peak)
            ),
            None => "Memory: n/a on this system".to_string(),
        }
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod imp {
    use core::ffi::c_void;

    #[repr(C)]
    struct ProcessMemoryCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }

    #[repr(C)]
    struct MemoryStatusEx {
        length: u32,
        memory_load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_page_file: u64,
        avail_page_file: u64,
        total_virtual: u64,
        avail_virtual: u64,
        avail_extended_virtual: u64,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn K32GetProcessMemoryInfo(
            process: *mut c_void,
            counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
        fn GetCurrentProcess() -> *mut c_void;
        fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
    }

    pub fn total_ram_bytes() -> Option<u64> {
        let mut status = MemoryStatusEx {
            length: core::mem::size_of::<MemoryStatusEx>() as u32,
            memory_load: 0,
            total_phys: 0,
            avail_phys: 0,
            total_page_file: 0,
            avail_page_file: 0,
            total_virtual: 0,
            avail_virtual: 0,
            avail_extended_virtual: 0,
        };
        // SAFETY: the struct is valid for writes and `length` is its exact size.
        let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
        if ok == 0 {
            None
        } else {
            Some(status.total_phys)
        }
    }

    pub fn working_set_bytes() -> Option<u64> {
        let mut counters = ProcessMemoryCounters {
            cb: core::mem::size_of::<ProcessMemoryCounters>() as u32,
            page_fault_count: 0,
            peak_working_set_size: 0,
            working_set_size: 0,
            quota_peak_paged_pool_usage: 0,
            quota_paged_pool_usage: 0,
            quota_peak_non_paged_pool_usage: 0,
            quota_non_paged_pool_usage: 0,
            pagefile_usage: 0,
            peak_pagefile_usage: 0,
        };
        // SAFETY: the handle is the current process pseudo handle, the struct
        // is valid for writes and `cb` is its exact size.
        let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb) };
        if ok == 0 {
            None
        } else {
            Some(counters.working_set_size as u64)
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    pub fn working_set_bytes() -> Option<u64> {
        let text = std::fs::read_to_string("/proc/self/statm").ok()?;
        let pages: u64 = text.split_whitespace().nth(1)?.parse().ok()?;
        Some(pages * 4096)
    }

    pub fn total_ram_bytes() -> Option<u64> {
        let text = std::fs::read_to_string("/proc/meminfo").ok()?;
        let line = text.lines().find(|line| line.starts_with("MemTotal:"))?;
        let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
        Some(kib * 1024)
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod imp {
    pub fn working_set_bytes() -> Option<u64> { None }
    pub fn total_ram_bytes() -> Option<u64> { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_bytes_in_readable_units() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(format_bytes(3 * 1024 * 1024 * 1024), "3.00 GB");
    }

    #[test]
    fn sampler_respects_interval_and_keeps_peak() {
        let mut sampler = MemorySampler::new(5);
        assert!(sampler.update());
        assert_eq!(sampler.samples(), 1);
        for _ in 0..4 {
            assert!(!sampler.update());
        }
        assert_eq!(sampler.samples(), 1);
        assert!(sampler.update());
        assert_eq!(sampler.samples(), 2);
        assert!(sampler.peak() >= sampler.current().unwrap_or(0));
    }

    #[test]
    fn zero_interval_is_treated_as_one() {
        let mut sampler = MemorySampler::new(0);
        assert!(sampler.update());
        assert!(sampler.update());
        assert_eq!(sampler.samples(), 2);
    }

    #[test]
    fn debug_line_has_the_word_memory() {
        let mut sampler = MemorySampler::new(1);
        sampler.refresh();
        let line = sampler.debug_line();
        assert!(line.starts_with("Memory:"), "{line}");
        let line = memory_line();
        assert!(line.starts_with("Memory:"), "{line}");
    }

    #[cfg(windows)]
    #[test]
    fn windows_reports_a_positive_working_set() {
        let bytes = working_set_bytes().expect("Windows should report working set");
        assert!(bytes > 1024 * 1024, "working set too small: {bytes}");
    }
}
