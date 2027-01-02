//! Headless start-up stage measurement test. It does real file loads on the
//! project assets (no window) and writes the stage times into one run log.

use std::fs;
use std::path::{Path, PathBuf};
use veloren_common::engine::startup_load::run_headless_startup;

fn assets_root() -> PathBuf {
    let candidates = [Path::new("../assets"), Path::new("assets")];
    for candidate in candidates {
        if candidate.join("common/items").is_dir() {
            return candidate.to_path_buf();
        }
    }
    panic!("assets folder not found from the test working folder");
}

#[test]
fn headless_startup_stages_are_timed_and_written_to_the_run_log() {
    let assets = assets_root();
    let log_dir = std::env::temp_dir().join(format!(
        "amalgam_startup_headless_{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&log_dir);
    fs::create_dir_all(&log_dir).unwrap();

    let (breakdown, log, before, after, save, chunk_ms) =
        run_headless_startup(&assets, &log_dir, "en", 4).unwrap();

    for (name, stage) in [
        ("registry before", before[0]),
        ("registry after", after[0]),
        ("locale before (all languages)", before[1]),
        ("locale after (chosen language)", after[1]),
        ("texture before", before[2]),
        ("texture after", after[2]),
        ("sound before", before[3]),
        ("sound after", after[3]),
    ] {
        println!("{name}: {} files, {:.1} KiB, {:.2} ms", stage.files, stage.bytes as f64 / 1024.0, stage.ms);
    }
    println!("save load: {:.2} ms", save.ms);
    println!("first chunk batches (6 chunks): {:.2} ms", chunk_ms);
    println!("startup breakdown total: {:.2} ms", breakdown.total_ms());
    // Every measured stage is recorded in the breakdown and in the run log.
    let text = fs::read_to_string(log.path().unwrap()).unwrap();
    for line in text.lines().filter(|line| {
        line.starts_with("platform backend:")
            || line.starts_with("device class ")
            || line.starts_with("graphics backend plan:")
    }) {
        println!("{line}");
    }
    for name in [
        "assets and registry (before)",
        "assets and registry (after)",
        "save load",
        "first chunk batches",
    ] {
        assert!(text.contains(&format!("step finished: {name}")), "missing {name} in run log");
    }
    assert!(text.contains("startup mode: headless"));
    assert!(text.contains("locale language: en"));
    // Platform backend, device class budget and thread sizing are in the log.
    assert!(text.contains("platform backend: "));
    assert!(text.contains("device class "));
    assert!(text.contains("worker threads "));
    assert!(text.contains("memory cap "));
    assert!(text.contains("graphics backend plan: "));
    assert!(text.contains("phone total target <= 2048 MiB"));
    assert!(text.contains("registry parsed: "));
    assert!(text.contains("registry files after:"));
    assert!(breakdown.steps().len() >= 4);
    // Real files were loaded.
    assert!(before[0].files > 100, "registry files: {}", before[0].files);
    assert!(before[1].files > after[1].files, "chosen locale must load fewer files");
    assert!(after[1].files > 0);
    assert!(after[3].files > 0, "sound files: {}", after[3].files);
    assert!(save.bytes >= 64 * 1024);
    // Chunk batches do real work.
    assert!(chunk_ms > 0.0);
    // Parallel registry load must not be slower than sequential by a large
    // margin (disk cache makes small runs noisy, so allow slack).
    assert!(after[0].ms <= before[0].ms * 2.0 + 5.0, "before {:?} after {:?}", before[0], after[0]);

    let _ = fs::remove_dir_all(&log_dir);
}
