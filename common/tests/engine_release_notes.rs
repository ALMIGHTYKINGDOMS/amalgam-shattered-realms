//! Checks the engine release notes: each version file must list at least 10
//! huge updates and at least 50 small improvements, and it must name its
//! version.

use std::fs;
use std::path::PathBuf;

const VERSIONS: &[&str] = &["0.1.0", "0.1.1", "0.1.2", "0.1.3", "0.1.4", "0.1.5", "0.1.6", "0.1.7"];

fn notes_path(version: &str) -> PathBuf {
    let name = if version == "0.1.0" {
        format!("ENGINE_RELEASE_NOTES_{version}.md")
    } else {
        format!("ENGINE_RELEASE_{version}.md")
    };
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../docs/amalgam")
        .join(name)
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
    for version in VERSIONS {
        let path = notes_path(version);
        let text = fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read engine release notes {}: {e}", path.display()));
        let huge = count_items_in_section(&text, "Huge updates");
        let small = count_items_in_section(&text, "Small improvements");
        println!("engine {version} release notes: {huge} huge updates, {small} small improvements");
        assert!(huge >= 10, "{version}: need at least 10 huge updates, found {huge}");
        assert!(
            small >= 50,
            "{version}: need at least 50 small improvements, found {small}"
        );
        assert!(text.contains(version), "notes must name engine version {version}");
        // No empty bullets.
        let empty = text.lines().filter(|l| l.trim() == "-").count();
        assert_eq!(empty, 0, "{version}: found empty bullet lines");
        // No placeholder line left in the notes.
        assert!(
            !text.to_lowercase().contains("fill in the exact numbers"),
            "{version}: release notes still have a fill-in placeholder"
        );
    }
}
