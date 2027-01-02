//! One plain text log file per run, with rotation.
//!
//! The run log holds the build version, the device and GPU line, each startup
//! step that started and finished, and any error. It is plain text so a user
//! can read it in any editor. The last [`MAX_RUN_LOGS`] run logs are kept.
//!
//! The log must never slow down startup: it writes into a small buffer, scans
//! only file names (never reads old logs) and ignores every I/O error.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Number of run logs kept on disk, including the current run.
pub const MAX_RUN_LOGS: usize = 10;
/// Maximum size of one run log file. Lines over the limit are dropped.
pub const MAX_LOG_BYTES: u64 = 1024 * 1024;
const FLUSH_BUFFER_BYTES: usize = 4096;

/// Fixed facts about this run, written at the top of the log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunMeta {
    pub product: String,
    pub version: String,
    pub device: String,
    pub gpu: String,
}

impl RunMeta {
    /// Build the run facts from the build and the OS. The GPU name comes from
    /// `AMALGAM_GPU` when set, else it is `unknown`.
    pub fn detect(version: impl Into<String>) -> Self {
        let gpu = std::env::var("AMALGAM_GPU")
            .ok()
            .map(|gpu| gpu.trim().to_string())
            .filter(|gpu| !gpu.is_empty())
            .unwrap_or_else(|| "unknown".to_string());
        Self {
            product: crate::brand::PRODUCT_NAME.to_string(),
            version: version.into(),
            device: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
            gpu,
        }
    }
}

/// Writer for the current run log.
pub struct RunLog {
    path: Option<PathBuf>,
    buffer: String,
    bytes_written: u64,
    lines: u64,
    dropped: u64,
}

impl RunLog {
    /// A log that writes nothing. Used when the log folder cannot be used.
    pub fn disabled() -> Self {
        Self {
            path: None,
            buffer: String::new(),
            bytes_written: 0,
            lines: 0,
            dropped: 0,
        }
    }

    /// Start a new run log in `dir`. Old logs are pruned first so at most
    /// [`MAX_RUN_LOGS`] files stay. Any error turns the log into a disabled
    /// log instead of failing startup.
    pub fn start(dir: &Path, meta: &RunMeta) -> Self {
        if fs::create_dir_all(dir).is_err() {
            return Self::disabled();
        }
        let _ = prune_run_logs(dir, MAX_RUN_LOGS.saturating_sub(1));
        let millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let path = next_run_path(dir, millis);
        let mut log = Self {
            path: Some(path),
            buffer: String::new(),
            bytes_written: 0,
            lines: 0,
            dropped: 0,
        };
        log.line(format!("{} run log", meta.product));
        log.line(format!("version: {}", meta.version));
        log.line(format!("device: {}", meta.device));
        log.line(format!("gpu: {}", meta.gpu));
        log.line(format!("started unix ms: {millis}"));
        log.flush();
        log
    }

    pub fn path(&self) -> Option<&Path> { self.path.as_deref() }
    pub fn is_enabled(&self) -> bool { self.path.is_some() }
    pub fn lines(&self) -> u64 { self.lines }
    pub fn dropped(&self) -> u64 { self.dropped }

    /// Add one line. A missing newline is added. When the file size cap is
    /// reached the line is dropped and counted.
    pub fn line(&mut self, text: impl AsRef<str>) {
        if self.path.is_none() {
            return;
        }
        if self.bytes_written.saturating_add(self.buffer.len() as u64) >= MAX_LOG_BYTES {
            self.dropped = self.dropped.saturating_add(1);
            return;
        }
        self.buffer.push_str(text.as_ref());
        if !self.buffer.ends_with('\n') {
            self.buffer.push('\n');
        }
        self.lines = self.lines.saturating_add(1);
        if self.buffer.len() >= FLUSH_BUFFER_BYTES {
            self.flush();
        }
    }

    pub fn step_started(&mut self, name: &str) {
        self.line(format!("step started: {name}"));
    }

    pub fn step_finished(&mut self, name: &str, ms: f64) {
        self.line(format!("step finished: {name} ({ms:.1} ms)"));
    }

    pub fn error(&mut self, message: &str) {
        self.line(format!("error: {message}"));
    }

    /// Write the buffered text to disk. Errors are ignored on purpose: a bad
    /// log folder must never stop the game.
    pub fn flush(&mut self) {
        if self.path.is_none() || self.buffer.is_empty() {
            return;
        }
        let Some(path) = self.path.clone() else {
            return;
        };
        let result = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .and_then(|mut file| {
                file.write_all(self.buffer.as_bytes())?;
                file.flush()
            });
        match result {
            Ok(()) => {
                self.bytes_written = self.bytes_written.saturating_add(self.buffer.len() as u64);
                self.buffer.clear();
            }
            Err(_) => {
                self.dropped = self.dropped.saturating_add(1);
                self.buffer.clear();
            }
        }
    }
}

impl Drop for RunLog {
    fn drop(&mut self) { self.flush(); }
}

fn next_run_path(dir: &Path, millis: u128) -> PathBuf {
    for seq in 0..10_000u32 {
        let path = dir.join(format!("run-{millis:013}-{seq:04}.log"));
        if !path.exists() {
            return path;
        }
    }
    dir.join(format!("run-{millis:013}-9999.log"))
}

/// Run log files in `dir`, oldest first. Only file names are used.
pub fn run_log_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("run-") && name.ends_with(".log"))
        })
        .collect();
    files.sort();
    files
}

/// Delete the oldest run logs so at most `keep` stay. Returns how many files
/// were removed.
pub fn prune_run_logs(dir: &Path, keep: usize) -> usize {
    let files = run_log_files(dir);
    if files.len() <= keep {
        return 0;
    }
    let remove_count = files.len() - keep;
    let mut removed = 0;
    for file in files.into_iter().take(remove_count) {
        if fs::remove_file(&file).is_ok() {
            removed += 1;
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("amalgam_run_log_{name}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn meta() -> RunMeta {
        RunMeta {
            product: "Amalgam".into(),
            version: "Amalgam engine 0.1.4".into(),
            device: "windows x86_64".into(),
            gpu: "Test GPU".into(),
        }
    }

    #[test]
    fn run_log_writes_header_steps_and_errors() {
        let dir = temp_dir("content");
        let mut log = RunLog::start(&dir, &meta());
        log.step_started("settings");
        log.step_finished("settings", 12.34);
        log.error("something broke");
        let path = log.path().unwrap().to_path_buf();
        log.flush();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("version: Amalgam engine 0.1.4"), "{text}");
        assert!(text.contains("device: windows x86_64"), "{text}");
        assert!(text.contains("gpu: Test GPU"), "{text}");
        assert!(text.contains("step started: settings"), "{text}");
        assert!(text.contains("step finished: settings (12.3 ms)"), "{text}");
        assert!(text.contains("error: something broke"), "{text}");
        assert_eq!(log.lines(), 8);
        assert_eq!(log.dropped(), 0);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn run_log_rotation_keeps_last_ten() {
        let dir = temp_dir("rotate");
        let mut first_path = PathBuf::new();
        for index in 0..12 {
            let mut log = RunLog::start(&dir, &meta());
            if index == 0 {
                first_path = log.path().unwrap().to_path_buf();
            }
            log.line(format!("run number {index}"));
            log.flush();
        }
        let files = run_log_files(&dir);
        assert_eq!(files.len(), MAX_RUN_LOGS);
        assert_eq!(MAX_RUN_LOGS, 10);
        assert!(!first_path.exists(), "oldest log must be removed");
        // The two oldest runs are gone, the newest is kept with its line.
        let newest = files.last().unwrap();
        let text = fs::read_to_string(newest).unwrap();
        assert!(text.contains("run number 11"), "{text}");
        assert!(files.iter().all(|path| path.exists()));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn run_log_never_panics_when_the_folder_is_a_file() {
        let dir = temp_dir("bad");
        let file = dir.join("not_a_folder");
        fs::write(&file, b"x").unwrap();
        let mut log = RunLog::start(&file, &meta());
        assert!(!log.is_enabled());
        log.line("hello");
        log.error("boom");
        log.flush();
        assert_eq!(log.dropped(), 0);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn run_log_ignores_old_audio_files_and_other_names() {
        let dir = temp_dir("filter");
        fs::write(dir.join("run-old.txt"), b"x").unwrap();
        fs::write(dir.join("other.log"), b"x").unwrap();
        for _ in 0..3 {
            let mut log = RunLog::start(&dir, &meta());
            log.line("line");
        }
        assert_eq!(run_log_files(&dir).len(), 3);
        assert!(dir.join("other.log").exists());
        assert!(dir.join("run-old.txt").exists());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn run_log_caps_file_size_without_growing() {
        let dir = temp_dir("cap");
        let mut log = RunLog::start(&dir, &meta());
        let long = "x".repeat(8192);
        for _ in 0..300 {
            log.line(&long);
        }
        log.flush();
        let path = log.path().unwrap().to_path_buf();
        let size = fs::metadata(&path).unwrap().len();
        assert!(size <= MAX_LOG_BYTES + 8192, "log grew too big: {size}");
        assert!(log.dropped() > 0);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1, "no temp files left");
        fs::remove_dir_all(&dir).ok();
    }
}
