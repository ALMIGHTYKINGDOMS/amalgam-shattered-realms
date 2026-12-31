//! Crash log file and a clean error screen text.
//!
//! On a panic or a fatal startup error the game writes a crash log next to
//! its other logs and shows a short, readable screen instead of closing
//! silently.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug)]
pub struct CrashReport {
    pub product: String,
    pub version: String,
    /// Unix time in seconds.
    pub time_unix: u64,
    /// Short one-line reason.
    pub message: String,
    /// Where it happened, if known.
    pub location: String,
    /// Full details (panic info, backtrace, log tail).
    pub details: String,
}

impl CrashReport {
    pub fn new(product: impl Into<String>, version: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            product: product.into(),
            version: version.into(),
            time_unix: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
            message: message.into(),
            location: String::new(),
            details: String::new(),
        }
    }

    pub fn with_location(mut self, location: impl Into<String>) -> Self {
        self.location = location.into();
        self
    }

    pub fn with_details(mut self, details: impl Into<String>) -> Self {
        self.details = details.into();
        self
    }

    /// File name for the crash log, unique per crash.
    pub fn file_name(&self) -> String {
        format!("crash-{}.log", self.time_unix)
    }

    /// Full text written to the crash log file.
    pub fn log_text(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("{} crash log\n", self.product));
        out.push_str(&format!("version: {}\n", self.version));
        out.push_str(&format!("time (unix): {}\n", self.time_unix));
        out.push_str(&format!("reason: {}\n", self.message));
        if !self.location.is_empty() {
            out.push_str(&format!("location: {}\n", self.location));
        }
        out.push_str("\n--- details ---\n");
        out.push_str(&self.details);
        if !self.details.ends_with('\n') {
            out.push('\n');
        }
        out
    }

    /// Text shown on the error screen. Simple and complete sentences, plain
    /// ASCII so it renders with any font.
    pub fn error_screen(&self, log_path: &Path) -> String {
        let mut out = String::new();
        out.push_str(&format!("{} has stopped.\n\n", self.product));
        out.push_str(&format!("What happened: {}\n", self.message));
        if !self.location.is_empty() {
            out.push_str(&format!("Where: {}\n", self.location));
        }
        out.push('\n');
        out.push_str(&format!("Version: {}\n", self.version));
        out.push_str(&format!("A crash log was written to:\n{}\n", log_path.display()));
        out.push_str(
            "\nWhat to do:\n\
             1. Start the game again. Your saves are not changed by this error.\n\
             2. If it happens again, send the crash log file to the developer.\n",
        );
        out
    }
}

/// Write the crash log into `log_dir` and return its path. Creates the folder
/// if needed. Errors are returned so the caller can still show the screen.
pub fn write_crash_log(log_dir: &Path, report: &CrashReport) -> io::Result<PathBuf> {
    fs::create_dir_all(log_dir)?;
    let path = log_dir.join(report.file_name());
    // Avoid overwriting a log from a crash in the same second.
    let path = if path.exists() {
        let mut n = 1u32;
        loop {
            let candidate = log_dir.join(format!("crash-{}-{}.log", report.time_unix, n));
            if !candidate.exists() {
                break candidate;
            }
            n += 1;
        }
    } else {
        path
    };
    fs::write(&path, report.log_text())?;
    Ok(path)
}

/// Convenience: write the log and build the error screen text. If the log
/// cannot be written the screen still returns and says so.
pub fn record_crash(log_dir: &Path, report: &CrashReport) -> (String, Option<PathBuf>) {
    match write_crash_log(log_dir, report) {
        Ok(path) => {
            let screen = report.error_screen(&path);
            (screen, Some(path))
        },
        Err(err) => {
            let fallback = log_dir.join(report.file_name());
            let mut screen = report.error_screen(&fallback);
            screen.push_str(&format!("\nThe crash log could not be written: {err}\n"));
            (screen, None)
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let unique = format!(
            "veloren-crash-{}-{}-{}",
            name,
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        std::env::temp_dir().join(unique)
    }

    #[test]
    fn crash_log_file_contains_the_details() {
        let dir = temp_dir("basic");
        let report = CrashReport::new("Amalgam", "0.18.0", "index out of bounds")
            .with_location("voxygen/src/render/mod.rs:42:10")
            .with_details("backtrace: ...");
        let path = write_crash_log(&dir, &report).expect("write crash log");
        assert!(path.exists());
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("Amalgam"));
        assert!(text.contains("0.18.0"));
        assert!(text.contains("index out of bounds"));
        assert!(text.contains("render/mod.rs"));
        assert!(text.contains("backtrace"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn error_screen_is_readable_and_names_the_log() {
        let report = CrashReport::new("Amalgam", "0.18.0", "the graphics device was lost");
        let path = Path::new("/logs/crash-1.log");
        let screen = report.error_screen(path);
        assert!(screen.contains("Amalgam has stopped."));
        assert!(screen.contains("the graphics device was lost"));
        assert!(screen.contains("crash-1.log"));
        assert!(screen.contains("Start the game again"));
        assert!(screen.is_ascii());
    }

    #[test]
    fn two_crashes_in_the_same_second_do_not_overwrite() {
        let dir = temp_dir("same-second");
        let mut a = CrashReport::new("Amalgam", "1", "first");
        a.time_unix = 100;
        let mut b = CrashReport::new("Amalgam", "1", "second");
        b.time_unix = 100;
        let pa = write_crash_log(&dir, &a).unwrap();
        let pb = write_crash_log(&dir, &b).unwrap();
        assert_ne!(pa, pb);
        assert!(fs::read_to_string(&pa).unwrap().contains("first"));
        assert!(fs::read_to_string(&pb).unwrap().contains("second"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn bad_log_folder_does_not_stop_the_error_screen() {
        let root = temp_dir("bad");
        fs::create_dir_all(&root).expect("create test root");
        let blocker = root.join("blocker");
        fs::write(&blocker, b"x").expect("create blocker file");
        // The log folder sits under a file, so creating it must fail.
        let bad_dir = blocker.join("logs");
        let report = CrashReport::new("Amalgam", "1", "boom");
        let (screen, path) = record_crash(&bad_dir, &report);
        assert!(path.is_none());
        assert!(screen.contains("has stopped"));
        assert!(screen.contains("could not be written"));
        let _ = fs::remove_dir_all(root);
    }
}
