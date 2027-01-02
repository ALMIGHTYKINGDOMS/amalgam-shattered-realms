//! Startup step log and crash report helpers.
//!
//! The client writes one line per startup stage to
//! `<userdata>/amalgam/logs/startup.log` and flushes it at once. If the client
//! crashes, the last step shows where it stopped. The crash report and the
//! `--selfcheck` report read this file.

use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};

static STARTUP_PATH: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();
static GPU_INFO: OnceLock<Mutex<String>> = OnceLock::new();

fn now() -> String {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!("{}.{:03}", dur.as_secs(), dur.subsec_millis())
}

/// Start a new startup log in `logs_dir`, replacing the log of the last run.
pub fn init(logs_dir: &Path) {
    let _ = fs::create_dir_all(logs_dir);
    let path = logs_dir.join("startup.log");
    let header = format!(
        "startup log for {} {} ({} {})\n",
        common::brand::PRODUCT_NAME,
        *common::util::DISPLAY_VERSION,
        common::brand::engine_version_line(),
        common::brand::ENGINE_VERSION,
    );
    let _ = fs::write(&path, header);
    let cell = STARTUP_PATH.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = cell.lock() {
        *guard = Some(path);
    }
}

fn write_line(line: &str) {
    let Some(cell) = STARTUP_PATH.get() else {
        return;
    };
    let Ok(guard) = cell.lock() else {
        return;
    };
    let Some(path) = guard.as_ref() else {
        return;
    };
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{} {}", now(), line);
        let _ = file.flush();
    }
}

/// Write a startup stage line now and flush it.
pub fn step(name: &str) { write_line(&format!("STEP {name}")); }

/// Write an informational line now and flush it.
pub fn note(text: &str) { write_line(&format!("INFO {text}")); }

/// Remember the selected graphics adapter for the crash report.
pub fn set_gpu(info: String) {
    let cell = GPU_INFO.get_or_init(|| Mutex::new("unknown".to_string()));
    if let Ok(mut guard) = cell.lock() {
        *guard = info;
    }
}

/// Graphics adapter selected at startup, or `unknown`.
pub fn gpu() -> String {
    GPU_INFO
        .get()
        .and_then(|cell| cell.lock().ok().map(|guard| guard.clone()))
        .unwrap_or_else(|| "unknown".to_string())
}

/// Path of the current startup log, if `init` ran.
pub fn path() -> Option<PathBuf> {
    STARTUP_PATH.get().and_then(|cell| {
        cell.lock()
            .ok()
            .and_then(|guard| guard.as_ref().cloned())
    })
}

/// Last `max_lines` lines of a text file, or an empty string if unreadable.
pub fn tail_from(path: &Path, max_lines: usize) -> String {
    let text = fs::read_to_string(path).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].join("\n")
}

/// Last `max_lines` lines of the startup log.
pub fn tail(max_lines: usize) -> String {
    path()
        .map(|p| tail_from(&p, max_lines))
        .unwrap_or_default()
}
