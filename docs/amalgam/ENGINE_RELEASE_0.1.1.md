# Amalgam Engine 0.1.1 release notes

Engine version: 0.1.1

This release is engine round 3: content checks, the world generation hotspot,
a tick guard that works in release builds, save safety and migration tests,
lazy asset caching, and engine performance counters for world generation.

## Huge updates

- New shared content check module `common/src/engine/content_check.rs`; the test and a new `content_check` example tool run the same checks and print one report.
- Content check tool (`cargo run --release -p veloren-common --example content_check`) that prints counts, allowlisted gaps and errors, and exits with code 1 on a failure.
- Content checks now also catch empty item, recipe, loot table and entity files, invalid PNG headers in content textures, and loot table specs with an empty id or a `..` path part.
- World generation hotspot fixed: the natural resource pass no longer scans every site for every map chunk. A spatial grid finds the exact nearest site in a fraction of the time, with the same tie-break and the same seed output. The new stage counters show that civilisation creation (`civ_create`) is the largest remaining part (8.34 s of 13.28 s in the first measured run).
- Site search now checks the cheap proximity rules before the costly terrain suitability test, so rejected candidate spots cost less.
- World generation stage counters in `common/src/engine/perf.rs` (`civ_create`, `civ_sites`, `civ_place`, `civ_resources`) show where the civ time goes.
- Tick panic guard now works in release builds: the dev and release profiles use `panic = "unwind"`, so `catch_unwind` can stop a bad tick instead of ending the server process.
- Panic guard policy: a guard can stop the loop after too many panics in a row, and it records the last panic tick and message for logs.
- Save safety: a terrain manifest that fails to read or parse now falls back to `world.ron.bak` with a warning and the backup is written back as the main file; a missing or unreadable save file reads the backup, and the backup can be restored with one call.
- Save version migration tests: full version 1 to 4 chain, write-back with backup, and refusal of a newer save without touching the file.
- New lazy asset cache (`common/src/engine/lazy_assets.rs`) with a byte budget, least-recently-used eviction, load-on-first-use and hit, miss and eviction stats.
- Perf report gains nonzero-only mode and per-counter line formatting for logs and timing tests.

## Small improvements

- `content_check::strip_comments` keeps string literals and escapes while removing line and block comments.
- `content_check::item_refs` returns a sorted set of item ids, so the output order is stable.
- Block comments left open at the end of a file do not panic the comment stripper.
- `content_check::loot_path` rejects empty loot ids and `..` path parts.
- `content_check::run` never panics on a missing directory; it adds an error message with the path.
- `CheckReport::ok` gives a single clean pass or fail answer for tests and tools.
- `CheckReport` display prints all counts on one line with their names.
- Item ids and references are reported with repository-relative paths in errors.
- Content test fails when the item, loot or mob registry looks too small.
- World generation resource pass uses a grid of coarse cells to limit candidates per chunk.
- Nearest-site search checks candidates in site order, so ties pick the same site as before.
- New unit test compares the grid nearest-site lookup with a brute-force scan on random points and exact ties.
- `civ_create`, `civ_sites`, `civ_place`, `civ_resources` and `civ_econ` counters are reset with `perf::reset_all`.
- `perf::report_nonzero` prints only counters that have at least one sample.
- `perf::format_line` gives one stable text format for a counter line.
- `PerfSample::samples_per_sec` gives the sample rate for a non-empty sample.
- `Counter::is_empty` and `Counter::merge` for combining samples from threads.
- New `panic_guard::GuardOutcome` tells `Ran`, `Panicked` and `Stopped` apart.
- `guard_tick_with_policy` resets the consecutive panic count after a good tick.
- The policy stops after a set number of panics in a row instead of looping forever.
- `GuardStats` now records consecutive panics, the last panic tick and the last panic message.
- Guard tests cover a panic followed by a normal tick, a policy stop, and a non-string panic payload.
- Release and dev profiles use unwind so the guard catches panics in release builds.
- `save_io::read_save_with_backup` falls back to the `.bak` file and says that it did.
- `save_io::restore_backup` restores the backup through the atomic write path.
- `save_io::write_save_checked` refuses a save larger than a given limit before writing.
- `save_io::write_save_atomic` removes the temp file when a write or flush fails.
- `save_io::write_save_checked` leaves an existing save untouched when the size limit is hit.
- Backup read tests cover a valid main file, a corrupt main file with a good backup, and a missing backup.
- Save format version 4 adds `content_revision` with a default of zero.
- Version 3 to 4 migration keeps existing fields and only adds the new one.
- `SaveMigrator::migrate_text` returns the migrated save as JSON text ready to write.
- `SaveMigrator::upgrade_file` migrates a save file and writes it back with a backup.
- `upgrade_file` does not write anything when the save is corrupt or too new.
- `upgrade_file` does not create a backup file when the save already has the current version.
- Migration error text names the failed step.
- Tests cover a version 1 to 4 chain, a version 2 to 4 chain and a failed step leaving the original value unchanged.
- `LazyAssetCache::get` updates recency so a warm asset is not evicted first.
- `LazyAssetCache::get_or_load` loads a missing asset once and never on a hit.
- Oversized lazy assets are refused with the asset name, size and budget in the message.
- A failed loader leaves the cache unchanged and counts a miss.
- Replacing a cached key updates the used bytes instead of double counting.
- `LazyAssetCache::contains` checks a key without changing stats or recency.
- `LazyAssetCache::clear` drops entries and resets used bytes but keeps session stats.
- Removing a key frees its bytes for the next asset.
- Cache tests cover exact budget fit, eviction order and the oversized refusal.
- Engine release notes test now checks both 0.1.0 and 0.1.1 notes for the item counts.
- Nearest-site grid visits only the border ring of cells for each search radius.
- Nearest-site search stops once the closest possible outside point cannot beat the best site found.
- Natural resource pass still skips Myrmidon sites and only adds chunks to sites that use the economy simulation.
- Site search keeps its 10000 attempt limit and downhill retry, so failed searches behave the same.
- Town suitability now checks land first, so ocean, lake and river spots are rejected before any neighbour chunk is read.
- Site suitability looks up the centre chunk once and passes it to the town attribute check instead of reading it again.
- World timing test now prints every nonzero engine counter, so the civ breakdown is visible.
- Engine version constant and title line now show 0.1.1.

## Check results (2027-01-01)

- `cargo check --release -p veloren-common`: passed.
- `cargo check --release -p veloren-world`: passed.
- `cargo check --release -p veloren-server`: passed (5m59s, `EXIT=0`).
- `cargo check --release -p veloren-voxygen`: still fails with errors in other chats' feature files (UI, input, emote, crafting event, figure keys, particles). See the round report for the file list.
- `cargo test --release -p veloren-common --lib engine::`: 120 passed, 0 failed.
- `cargo test --release -p veloren-common --test amalgam_content_validation`: 1 passed. Counts: items=5298 recipe_files=11 recipe_refs=4166 missing_recipe_items=0 loot_tables=454 loot_item_refs=1875 missing_loot_items=0 mobs=315 wild_or_boss_without_loot=0 missing_loot_tables=0 common_pngs=16694 placeholder_textures=0 empty_files=0 known_missing_items=3.
- `cargo test --release -p veloren-common --test engine_release_notes`: 1 passed (0.1.0: 16 huge, 89 small; 0.1.1: 12 huge, 55 small).
- `cargo run --release -p veloren-common --example content_check`: passed, exit code 0.
- `cargo test --release -p veloren-world --test worldgen_timing`: passed.
  - First measured run after the grid change: 13279.7 ms total; `civ_create` 8342.2 ms, `civ_sites` 121.1 ms, `civ_place` 1420.8 ms, `civ_resources` 738.6 ms, `civ_econ` 0.1 ms.
  - After the town suitability reorder: 11615.1 ms total; `civ_create` 7291.9 ms, `civ_sites` 118.0 ms, `civ_place` 1271.7 ms, `civ_resources` 708.5 ms, `civ_econ` 0.1 ms.
  - Round 2 baseline on a heavily shared machine was 34786.3 ms; that number is not directly comparable to today's runs.
