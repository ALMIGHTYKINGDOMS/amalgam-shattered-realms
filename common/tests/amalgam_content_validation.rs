//! Whole-registry content validation for Amalgam: The Shattered Realms.
//!
//! The checks live in `common::engine::content_check` so the same code runs in
//! this test and in the `content_check` example tool. See the module docs for
//! the list of checks. Known content gaps owned by other chats are allowlisted
//! there and reported as `known`; any new missing reference fails this test.

use veloren_common::engine::content_check;
use std::path::PathBuf;

fn repo_root() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..") }

#[test]
fn amalgam_content_registries_are_complete() {
    let report = content_check::run(&repo_root());
    println!("{report}");
    for known in &report.known_missing {
        println!("  KNOWN missing item reference (allowlisted): {known}");
    }
    for error in report.errors.iter().take(40) {
        println!("  FAIL {error}");
    }
    assert!(
        report.ok(),
        "content validation failed with {} errors (see output above)",
        report.errors.len()
    );
    assert!(report.counts.items > 1000, "item registry looks too small");
    assert!(report.counts.loot_tables > 100, "loot registry looks too small");
    assert!(report.counts.mobs > 100, "mob registry looks too small");
}
