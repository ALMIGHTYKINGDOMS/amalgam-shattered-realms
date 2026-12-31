//! Checks the engine 0.1.0 release notes: it must list at least 10 huge
//! updates and at least 50 small improvements, and it must name the version.

use std::fs;
use std::path::PathBuf;

fn notes_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../docs/amalgam/ENGINE_RELEASE_NOTES_0.1.0.md")
}

fn count_items_in_section(text: &str, heading: &str) -> usize {
    let mut inside = false;
    let mut count = 0;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("## ") {
            inside = rest.trim().eq_ignore_ascii_case(heading);
            continue;
        }
        if inside && trimmed.starts_with("- ") {
            count += 1;
        }
    }
    count
}

#[test]
fn release_notes_have_enough_huge_and_small_items() {
    let text = fs::read_to_string(notes_path()).expect("read engine release notes");
    let huge = count_items_in_section(&text, "Huge updates");
    let small = count_items_in_section(&text, "Small improvements");
    println!("release notes counts: {huge} huge updates, {small} small improvements");
    assert!(huge >= 10, "need at least 10 huge updates, found {huge}");
    assert!(small >= 50, "need at least 50 small improvements, found {small}");
    assert!(text.contains("0.1.0"), "notes must name engine version 0.1.0");
    // No empty bullets.
    let empty = text.lines().filter(|l| l.trim() == "-").count();
    assert_eq!(empty, 0, "found empty bullet lines");
}
