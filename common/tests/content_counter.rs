//! Runs the shipped content counter and checks its table, totals and report.

use std::{
    fs,
    path::PathBuf,
    process::Command,
};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn run_counter(args: &[&str]) -> String {
    let output = Command::new("python")
        .arg("scripts/content_counter.py")
        .args(args)
        .current_dir(repo_root())
        .output()
        .expect("run scripts/content_counter.py");
    assert!(
        output.status.success(),
        "content counter failed: {}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("counter output is utf-8")
}

#[test]
fn content_counter_counts_every_type_by_world_and_matches_report() {
    let json = run_counter(&["--json"]);
    let value: serde_json::Value = serde_json::from_str(&json).expect("counter JSON");
    let overworld = value["overworld"].as_u64().expect("overworld subtotal") as usize;
    let total = value["total"].as_u64().expect("whole game total") as usize;
    assert!(overworld > 0, "overworld subtotal must be positive");
    assert!(total > overworld, "whole game total must exceed the overworld subtotal");

    let types = value["types"].as_object().expect("type table");
    for required in [
        "block faces",
        "items",
        "tools",
        "weapons",
        "armor",
        "food",
        "dishes",
        "seeds",
        "ores",
        "bars",
        "crops",
        "growth stages",
        "trees",
        "plant stages",
        "fish",
        "mobs",
        "bosses",
        "pets",
        "villager models",
        "animation clips",
        "recipes",
        "blueprints",
        "furniture",
        "structures",
        "sounds",
        "ambience",
        "music cues",
        "voice lines",
        "books",
        "quests",
        "ship parts",
    ] {
        let row = types
            .get(required)
            .unwrap_or_else(|| panic!("content counter is missing type {required}"));
        let mut row_total = 0u64;
        for world in ["overworld", "realm", "ocean", "sky", "other"] {
            row_total += row[world].as_u64().expect("world count");
        }
        assert!(row_total > 0, "type {required} has no shipped entries");
    }
    let block_faces = types["block faces"]["overworld"].as_u64().unwrap() as usize;
    assert!(block_faces >= 1033 * 6, "overworld block faces must count six cube directions for every block");
    assert_eq!(block_faces % 6, 0, "overworld block faces must be a multiple of 6 directions");
    assert!((12_000..=20_000).contains(&overworld), "overworld subtotal {overworld} outside 12,000-20,000");

    let check = run_counter(&["--check"]);
    assert!(
        check.contains("content count is current"),
        "content counter --check failed: {check}"
    );

    let doc = fs::read_to_string(repo_root().join("docs/amalgam/CONTENT_COUNT.md"))
        .expect("CONTENT_COUNT.md");
    assert!(doc.contains("| Type | Overworld | Realm | Ocean | Sky Caves | Other | Total |"));
    assert!(doc.contains(&format!("**Overworld subtotal: {overworld}**")));
    assert!(doc.contains(&format!("**Whole game total: {total}**")));
    assert!(doc.contains("whole game total is the running number"));
    for line in [
        "| block faces |",
        "| items |",
        "| mobs |",
        "| bosses |",
        "| recipes |",
        "| ship parts |",
    ] {
        assert!(doc.contains(line), "CONTENT_COUNT.md missing {line}");
    }
}
