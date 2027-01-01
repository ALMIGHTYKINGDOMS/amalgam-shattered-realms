//! Content check tool. Run from the repository root with:
//! `cargo run --release -p veloren-common --example content_check`
//!
//! Prints the counts, allowlisted known gaps and errors, then exits with code 1
//! when any check fails.

use veloren_common::engine::content_check;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let root = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".."));
    let report = content_check::run(&root);
    println!("{report}");
    for known in &report.known_missing {
        println!("  KNOWN missing item reference (allowlisted): {known}");
    }
    for warning in &report.warnings {
        println!("  WARN {warning}");
    }
    for error in &report.errors {
        println!("  FAIL {error}");
    }
    if report.ok() {
        println!("content check passed");
        ExitCode::SUCCESS
    } else {
        println!("content check failed with {} errors", report.errors.len());
        ExitCode::FAILURE
    }
}
