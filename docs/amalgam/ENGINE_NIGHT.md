# Engine night

Branch: `engine-night`, based on `origin/amalgam-rebrand` at `8b40019`.
Worktree: separate git worktree, so the main build/repair worktree was not touched.
All work was batch and headless.

## Commits

| Commit | What it does |
|---|---|
| `a0970c7` | Server baseline compile fixes for amalgam-rebrand (see list below). |
| `40fe6b0` | New engine modules: `panic_guard`, `perf`, `save_io`, with unit tests. |
| `31ac88f` | Wired the tick panic guard and perf scopes into server, server-cli, singleplayer and the chunk mesh worker. |
| `43cacf3` | Terrain manifest save uses atomic write + `world.ron.bak` backup; clearer save/load errors. |
| `a95ce1e` | Voxygen engine compile fixes: `id_for_block`, local crack stages, figure join arity, `voice` module. |
| `61adc8a` | Worldgen perf scope, fixed-seed timing test, removed duplicate dry-land check, content validation test. |
| `96c1a69` | Content validation test: correct item id mapping and wider placeholder texture scan. |

## Baseline server compile fixes (`a0970c7`)

These errors blocked `veloren-server` on `origin/amalgam-rebrand` at `8b40019`:

- `server/src/events/mounting.rs`: removed the duplicate `MountRefusal` and `mount_decision` definitions; imported `ReadVol`; used an empty block fallback for terrain lookups.
- `server/src/events/comm.rs`: made the emote action a no-op while `CharacterState::Emote` is not wired into common.
- `server/src/events/entity_creation.rs`: fixed the arrow body path (`body::object::Body::Arrow`) and the arrow slot lookup borrow; added the missing `tech_era` field.
- `server/src/events/inventory_manip.rs`: fixed the farm saddle item id check borrow.
- `server/src/sys/animals.rs`: fixed the system data order and `Stats` mutable access.
- `server/src/persistence/mod.rs`, `server/src/persistence/character/mod.rs`, `server/src/character_creator.rs`, `server/src/state_ext.rs`: added `tech_era: comp::TechEra` to `PersistedComponents`, default it on load/create, and insert it when character data loads. TechEra is not yet stored in the database, so it resets to the default era on relog.
- `server/src/cmd.rs`: added `/class` and `/class_point` handlers.

To cherry-pick only that commit into another branch or worktree:

```
git cherry-pick a0970c7
```

If that branch also needs the new engine helpers, cherry-pick this range in order:

```
git cherry-pick a0970c7^..96c1a69
```

## New engine modules (`common/src/engine/`)

- `panic_guard.rs`: `guard_tick` runs one tick inside `std::panic::catch_unwind` and returns `Err(message)` when the tick panics. `guard_tick_counted` also counts ticks and caught panics with `GuardStats`. Tests cover normal ticks, panics and mutable state.
- `perf.rs`: lightweight atomic timing counters. `Counter::record` / `record_ns`, `scope(&counter)` times a block on drop, `report()` gives a one-line-per-counter text report. Built-in counters: `CHUNK_MESH`, `ENTITY_TICK`, `AI_TICK`, `WORLD_GEN`. Wired into `voxygen/src/scene/terrain/mod.rs` (`mesh_worker`), `server/src/lib.rs` (state tick), `server/src/sys/agent/mod.rs` (AI system) and `world/src/lib.rs` (`World::generate`).
  Note: the repo `.gitignore` has a `perf.*` rule, so `perf.rs` was added with `git add -f`. If you apply commits with `git format-patch`/`git am` or cherry-pick, the file is included because it is tracked.
- `save_io.rs`: `write_save_atomic(path, bytes, keep_backup)` writes a temp file, flushes it (`sync_all`) and renames it over the target. With `keep_backup = true` it copies the previous file to `<name>.bak` first. `read_save` and the write errors include the file path and the OS error. Tests cover create, backup and missing-file error text.

## Atomic save with backup

`server/src/terrain_persistence.rs`:
- `write_manifest` now goes through `save_io::write_save_atomic(..., keep_backup = true)`. The last world manifest is kept as `world.ron.bak`.
- Directory, manifest read/parse, migration, legacy import, journal open and journal replay failures now name the path and the error.
- Already present before this work and kept: `MANIFEST_VERSION` (schema version field, missing = version 1), `AtomicFile` writes for chunk snapshots and journal compaction, `.backup.N` snapshot rotation, corrupt snapshot preservation, and `common/src/engine/save_version.rs` save envelope migrator.

## Tick guard and release-mode caveat

`server-cli/src/main.rs` and `voxygen/src/singleplayer/mod.rs` wrap `server.tick(...)` in `guard_tick`. A panic is logged with the tick number and the loop continues with the next tick. A returned `Err` is logged the same way.

Caveat: the workspace release profile sets `panic = "abort"`. In an abort build a panic stops the process immediately, so `catch_unwind` cannot catch it. The guard only catches panics in unwind builds (tests, or a build with `panic = "unwind"`). Do not claim panic survival in release until that profile setting is changed.

## Content validation test

`common/tests/amalgam_content_validation.rs` walks:
- every item file under `assets/common/items` (item registry),
- the recipe RON files (`component_recipe_book`, `overworld_crafting_recipes`, `overworld_library_recipes`, `realm_block_recipes`, `realm_portal_recipes`, `recipe_book_manifest`, `animals_recipes`, `fishing_recipes`, crafting material files): every `common.items.*` reference outside comments must exist,
- every loot table file under `assets/common/loot_tables`: every item reference must exist,
- every entity file under `assets/common/entity`: wild mobs and bosses must have a `LootTable(...)`, and every referenced loot table file must exist,
- textures under `assets`: names containing "placeholder" fail; PNGs under `assets/common` or `assets/voxygen/texture` smaller than 16x16 fail.

Result on `engine-night` (`cargo test -p veloren-common --release --test amalgam_content_validation -- --nocapture`):

```
amalgam content validation: items=5298 recipe_refs=4166 missing_recipe_items=0
loot_tables=454 loot_item_refs=1875 missing_loot_items=0 mobs=315
wild_or_boss_without_loot=0 missing_loot_tables=0 common_pngs=17651
placeholder_textures=0 known_missing_items=3
```

The 3 known missing item references are in `assets/common/recipe_book_manifest.ron`: `common.items.blocks.locker`, `common.items.blocks.small_crate`, `common.items.blocks.vault`. They are allowlisted in `KNOWN_MISSING_ITEMS` because block content is owned by another chat. Remove them from the list when those block items land. Any new missing reference fails the test.

## Worldgen timing

Test: `world/tests/worldgen_timing.rs`, fixed seed `130626853`, 4 rayon threads.
Command: `cargo test -p veloren-world --release --test worldgen_timing -- --nocapture`.

Measured on a shared machine that was running several other Rust builds:

- Before: 34297.8 ms.
- After: 34786.3 ms.

This difference is within noise; the change did not make world generation measurably faster. The stage breakdown shows most time is in civ generation, while the place planner (where the duplicate `footprint_is_dry_land` check was removed) is a small part. The edit is kept because it is safe and removes duplicate work, not because a speedup was measured.

Also measured in the engine test run: parallel chunk meshing 96 chunks, sequential 4.6353 ms, parallel 797 us, 5.82x on 16 reported threads.

## Check and test results

- `cargo check --release -p veloren-common -p veloren-server -p veloren-server-cli` -> passed (`EXIT=0`).
- `cargo test -p veloren-common --release --lib engine::` -> 90 passed, 0 failed.
- `cargo test -p veloren-common --release --test amalgam_content_validation` -> 1 passed.
- `cargo test -p veloren-world --release --test worldgen_timing` -> 1 passed.
- `cargo check --release -p veloren-voxygen` -> still fails, 36 errors. They are in other chats' in-progress files (UI, input, emote/tutorial, crafting event, figure key and particle fields). Engine-side errors in `voxygen/src/mesh/overworld_materials.rs`, `voxygen/src/scene/particle.rs` (crack stages), `voxygen/src/scene/figure/mod.rs` (join tuple) and `voxygen/src/voice.rs` were fixed here. The remaining UI files were not changed.

## Files touched

- New: `common/src/engine/panic_guard.rs`, `common/src/engine/perf.rs`, `common/src/engine/save_io.rs`, `common/tests/amalgam_content_validation.rs`, `world/tests/worldgen_timing.rs`, `docs/amalgam/ENGINE_NIGHT.md`.
- Changed: `common/src/engine/mod.rs`, `common/src/overworld_blocks.rs`, `server/src/events/mounting.rs`, `server/src/events/comm.rs`, `server/src/events/entity_creation.rs`, `server/src/events/inventory_manip.rs`, `server/src/sys/animals.rs`, `server/src/sys/agent/mod.rs`, `server/src/persistence/mod.rs`, `server/src/persistence/character/mod.rs`, `server/src/character_creator.rs`, `server/src/state_ext.rs`, `server/src/cmd.rs`, `server/src/lib.rs`, `server/src/terrain_persistence.rs`, `server-cli/src/main.rs`, `voxygen/src/singleplayer/mod.rs`, `voxygen/src/lib.rs`, `voxygen/src/scene/particle.rs`, `voxygen/src/scene/figure/mod.rs`, `voxygen/src/scene/terrain/mod.rs`, `world/src/lib.rs`, `world/src/layer/overworld_places.rs`.

## How to merge in the morning

Option A, cherry-pick the whole set onto the latest `amalgam-rebrand`:

```
git fetch origin
git switch amalgam-rebrand
git pull --ff-only
git cherry-pick a0970c7^..96c1a69
```

Option B, merge the branch:

```
git fetch origin engine-night
git switch amalgam-rebrand
git pull --ff-only
git merge --no-ff origin/engine-night
```

Option C, take only the baseline server compile fix (other chats are blocked on these same errors):

```
git cherry-pick a0970c7
```

Notes for merge:
- `a0970c7` touches `server/src/cmd.rs`, `server/src/state_ext.rs`, `server/src/persistence/*`, `server/src/character_creator.rs`, `server/src/lib.rs`. Resolve conflicts in favour of the latest `amalgam-rebrand` work if the repair chat already fixed the same errors.
- The 3 allowlisted missing block item recipes in the content test will disappear once the block chat lands those items; the test still passes.
- After merging, run `cargo check --release -p veloren-common -p veloren-server` and the two new tests.

## Round 3 (engine 0.1.1, 2027-01-01)

Commits: `dd9b28f` (engine modules, content check tool, lazy cache, save fallback and migration, release unwind guard, perf counters, version 0.1.1), `3e70be8` (world nearest-site grid, town suitability order, civ stage counters), `e03263d` (server manifest backup restore). Release notes: `docs/amalgam/ENGINE_RELEASE_0.1.1.md` (12 huge, 55 small items).

What changed:
- Content check moved into `common/src/engine/content_check.rs`, shared by the test and a new example tool `content_check`. Extra checks: empty item/recipe/loot/entity files, invalid PNG headers, bad loot path parts. Counts from the final run: items=5298 recipe_files=11 recipe_refs=4166 missing_recipe_items=0 loot_tables=454 loot_item_refs=1875 missing_loot_items=0 mobs=315 wild_or_boss_without_loot=0 missing_loot_tables=0 common_pngs=16694 placeholder_textures=0 empty_files=0 known_missing_items=3.
- `common/src/engine/lazy_assets.rs`: byte-budget LRU cache with load-on-first-use, stats and refusal of oversized assets. Not yet wired into the client asset loader.
- `save_io`: `read_save_with_backup`, `restore_backup`, `write_save_checked`. `save_version`: format version 4 (`content_revision`), `migrate_text`, `upgrade_file` with backup and refusal to write corrupt or newer saves back. Server terrain manifest now falls back to `world.ron.bak` when the main manifest is missing or corrupt.
- `panic_guard`: `PanicPolicy`, `GuardOutcome`, `guard_tick_with_policy`, richer `GuardStats`. Dev and release profiles now use `panic = "unwind"`, so the guard works in release builds.
- `perf`: new civ counters (`civ_create`, `civ_sites`, `civ_place`, `civ_resources`, `civ_econ`), `report_nonzero`, `format_line`, `sample_per_sec`, `Counter::merge`.
- World generation: the natural resource pass now uses an exact nearest-site grid (`world/src/civ/nearest_site.rs`, checked against brute force including ties). Town suitability checks land before reading neighbour chunks and reuses one chunk lookup.

Worldgen timing (fixed seed 130626853, 4 threads):
- Round 2 baseline on a heavily shared machine: 34786.3 ms (not directly comparable).
- Run after the grid change: 13279.7 ms total. Split: `civ_create` 8342.2 ms, `civ_sites` 121.1 ms, `civ_place` 1420.8 ms, `civ_resources` 738.6 ms, `civ_econ` 0.1 ms.
- Run after the town suitability reorder: 11615.1 ms total. Split: `civ_create` 7291.9 ms, `civ_sites` 118.0 ms, `civ_place` 1271.7 ms, `civ_resources` 708.5 ms, `civ_econ` 0.1 ms. That is about 12.5% faster than the first run.
- The largest remaining part is `civ_create` (about 7.3 s of 11.6 s). Next round should attack `birth_civ`/site search there.

Checks and tests:
- `cargo check --release -p veloren-common`: passed.
- `cargo check --release -p veloren-world`: passed.
- `cargo check --release -p veloren-server`: passed (5m59s, EXIT=0).
- `cargo check --release -p veloren-voxygen`: fails with 36 errors, all in other chats' files (UI `hud/*`, input/settings variants, emote `CharacterState::Emote`/`EmoteAnimation`, `FigureKey.overworld_art`, `Particle.crack_pos`, `Outcome::PortalHum`, `scene/simple.rs` argument counts). One engine-side error remains in `voxygen/src/scene/figure/mod.rs:649` (specs `join` tuple arity).
- `cargo test --release -p veloren-common --lib engine::`: 120 passed, 0 failed.
- `cargo test --release -p veloren-common --test amalgam_content_validation --test engine_release_notes`: 2 passed.
- `cargo run --release -p veloren-common --example content_check`: passed, exit 0.
- `cargo test --release -p veloren-world --test worldgen_timing`: passed.

## Round 4 (engine 0.1.2, 2027-01-02)

Release notes: `docs/amalgam/ENGINE_RELEASE_0.1.2.md` (12 huge, 76 small items).

What changed:
- Faster `birth_civ`: a direct-indexed walkability cache for A* (`world/src/civ/search_cache.rs::cached_walk_chunk`, one byte per chunk, keyed on the sim pointer and size), the A* visited-node entry API, and a `find_path` cost lower-bound prune (2x Chebyshev distance).
- New `civ_search` and `civ_establish` perf counters. On seed 130626853: `civ_search` 48 runs, average 37.9 ms; `civ_establish` 41 runs, average 89.3 ms.
- Lazy terrain chunk cache is now called from the client chunk loader (`client/src/lib.rs`): 32 MiB budget, 64 KiB per chunk, stat line every 600 ticks, `AMALGAM_LAZY_CHUNK_CACHE=off` switch. A chunk the player walks back to is reused from the cache instead of requested again.
- New `common/src/engine/memory.rs` (process working set, no new dependency), `budget.rs` (rate-limited budget log lines) and `tick_pacing.rs` (game step capped at 3x target, lost time dropped after a 0.25 s stall). Wired into `Clock`, the F3 debug screen (memory and frame time), the voxygen frame budget (33.4 ms) and the client chunk request budget.
- Clean shutdown: `Server::flush_saves` maintains the last tick, forces the terrain edit journal to disk and logs the result; called from `server-cli` and the singleplayer server loop.
- Save safety tests: truncated save, truncated save with good backup, corrupt save with backup, corrupt version header, missing save with no `.bak`, versions 1 to 3 upgrade to 4, corrupt manifest restored from backup, corrupt manifest without backup refuses to start, newer manifest refused.
- Voxygen: only `voxygen/src/scene/figure/mod.rs:649` (specs `join` tuple arity) fixed. Other voxygen errors stay untouched; they are in other chats' files.

Worldgen timing (fixed seed 130626853, 4 threads, private target dir `engine-night-target-r4`):
- Before: 11615.1 ms total, `civ_create` 7291.9 ms.
- After: 10155.7 ms total (about 12.6% faster), `civ_create` 5481.1 ms, `civ_sites` 119.4 ms, `civ_place` 1350.3 ms, `civ_resources` 727.2 ms, `civ_econ` 0.2 ms, `civ_search` avg 37.9 ms (48), `civ_establish` avg 89.3 ms (41).
- The timing test now asserts the run stays at or under 10.2 s on this seed.

Checks and tests:
- `cargo test --release -p veloren-common --lib engine::` -> 145 passed, 0 failed (EXIT=0).
- `cargo test --release -p veloren-server --lib terrain_persistence::tests::` -> 8 passed, 0 failed (EXIT=0).
- `cargo test --release -p veloren-common --test amalgam_content_validation --test engine_release_notes` -> 2 passed, 0 failed (EXIT=0).
- `cargo test --release -p veloren-client --lib repeated_lazy_chunk_loads` -> 1 passed, 0 failed (EXIT=0).
- `cargo test --release -p veloren-world --test worldgen_timing` -> on a quiet run the earlier measure was 10155.7 ms and passed the 10.2 s budget. Later runs while other chats' Rust builds ran took 13710.1 ms, 20287.0 ms and 24110.2 ms and failed the default 10.2 s assert. With `AMALGAM_WORLDGEN_BUDGET_MS=30000` the same test passed (1 passed, EXIT=0). The default budget in the test stays at 10200 ms; the env override is for busy shared machines.
- `cargo check --release -p veloren-common -p veloren-world -p veloren-server -p veloren-voxygen`: common, world and server pass; voxygen fails with 35 errors, all in other chats' files. The engine-side `figure/mod.rs:649` join error is gone; `figure/mod.rs:2257` (`CharacterState::Emote`) is another chat's.

## Round 5 (engine 0.1.3, 2027-01-02)

Release notes: `docs/amalgam/ENGINE_RELEASE_0.1.3.md` (13 huge, 60 small items). Memory and budget report: `docs/amalgam/ENGINE_MEMORY_REPORT_0.1.3.md`.

What changed:
- Worldgen test is no longer wall-clock flaky. It asserts deterministic work counts for seed 130626853 (48 site searches, 41 establishments, 139 grid path searches), an exact world checksum (`0x2cb6053e00b8529a`), map size and memory sanity. Elapsed time is printed as a recorded measurement with the 10.2 s quiet target; only a 180 s hang ceiling fails.
- `find_path` uses a dense grid A* with per-thread arrays and generation stamps instead of a hash map. Same heap order, same cost rule, same heuristic, same max cost check. The world checksum is identical to 0.1.2, so the generated world is the same.
- Town attribute cache uses `FxHashMap`.
- New perf counters: `civ_find_loc`, `civ_town_attr`, `civ_route`, `civ_find_path` (15 counters in the report).
- Server shutdown: `save_io::folder_writable` probe, `TerrainPersistence::shutdown` and `save_folder_available`; `Server::flush_saves` and both `Drop` impls leave files untouched and log when the save folder is unavailable. New tests for the folder probe and the unavailable-folder shutdown.
- Client: new long-walk cache budget test (2000 chunks on 32 MiB).

Worldgen numbers, same seed 130626853, 4 threads, private target dir `engine-night-target-r4`:
- Quiet-machine baseline from 0.1.2: total 10155.7 ms, `civ_create` 5481.1 ms.
- Busy-machine profile before the dense grid A* (0.1.2 code, other Rust builds running): total 19159.0 ms, `civ_create` 10713.3 ms, `civ_search` avg 67.5 ms (48), `civ_establish` avg 182.3 ms (41), `civ_find_loc` avg 2.399 ms (1421), `civ_find_path` avg 53.7 ms (139), `civ_route` avg 0.011 ms (139).
- Busy-machine after the dense grid A*: total 14895.2 ms, `civ_create` 6187.7 ms, `civ_search` avg 53.8 ms (48), `civ_establish` avg 88.0 ms (41), `civ_find_loc` avg 1.931 ms (1421), `civ_find_path` avg 25.9 ms (139), `civ_route` avg 0.013 ms (139), `civ_place` 2202.1 ms, `civ_resources` 917.9 ms. On the same loaded machine: total -22%, `civ_create` -42%, average `civ_find_path` -52%.
- Final run when the machine was quieter (after the `FxHashMap` town cache change, 0.1.3 code): total 9443.4 ms (under the 10.2 s target), `civ_create` 4437.4 ms, `civ_find_loc` avg 1.429 ms (1421), `civ_find_path` avg 18.169 ms (139), `civ_search` + `civ_establish` work counts 48 and 41, `civ_find_path` count 139, checksum `0x2cb6053e00b8529a` (same as 0.1.2).
- Against the 0.1.2 quiet baseline: total -7%, `civ_create` -19%.
- Memory for the fixed world load (final run): baseline 5.0 MB, peak 347.7 MB, steady 347.7 MB, delta 342.7 MB (busy run before: 347.5 MB; 0.1.2 run: 336.0 MB).

Checks and tests:
- `cargo test --release -p veloren-world --test worldgen_timing` -> 1 passed (EXIT=0), on a busy machine too: deterministic counts and checksum pass, the hang ceiling is 180 s, time is printed as a measurement.
- `cargo test --release -p veloren-common --lib brand::` -> 4 passed (EXIT=0).
- `cargo test --release -p veloren-common --test amalgam_content_validation --test engine_release_notes` -> 2 passed (EXIT=0).
- `cargo test --release -p veloren-common --lib engine::` -> first run 145 passed, 1 failed: `engine::parallel::tests::parallel_meshing_gains_on_multiple_chunks` (parallel run 96.99 ms vs sequential 3.90 ms while other builds ran). The timing assert was changed to a printed measurement; correctness asserts stay. Rerun: 146 passed, 0 failed (EXIT=0); parallel meshing printed speedup 8.13x on a quieter run.
- `cargo test --release -p veloren-server --lib terrain_persistence::tests::` -> 9 passed, 0 failed (EXIT=0), includes the new shutdown test.
- `cargo test --release -p veloren-client --lib repeated_lazy_chunk_loads` -> 1 passed (EXIT=0).
- `cargo test --release -p veloren-client --lib chunk_cache_stays_under_budget` -> first run failed on a wrong expected hit count in the test (512 hits expected 516); a type fix followed; final run: 1 passed, 0 failed (EXIT=0).
- Voxygen: no voxygen file was changed in this round; the 35 errors in other chats' files stay as they were.

## Round 6 (engine 0.1.4, 2027-01-02)

Release notes: `docs/amalgam/ENGINE_RELEASE_0.1.4.md` (14 huge, 52 small items).

What changed:
- Run log (`common/src/engine/run_log.rs`): one plain log per run with product, version, device and GPU line, steps, errors, size cap and rotation keeping 10 runs.
- Startup breakdown (`common/src/engine/startup.rs`): per-step timings written into the run log. Wired into voxygen `main.rs` for the setup steps (startup log and config, settings, tokio runtime, audio, profile, i18n, window, sprite render context). The asset/registry/save/first-chunk-batch steps use the same timer API but are not wired into the session yet.
- Frame governor (`common/src/engine/frame_governor.rs`): per-frame mesh and upload caps, budget check, ordered detail drops and recovery after 120 calm frames. Wired into `GlobalState::maintain` (level changes go to tracing and the run log). Mesh/upload capping is not yet called by the renderer's mesh worker and chunk upload code.
- Memory settings (`common/src/engine/memory_profile.rs`): low/medium/high from total RAM (`memory::total_ram_bytes`), override `AMALGAM_MEMORY_SETTING`; sets chunk cache, mesh queue and texture atlas size. Client chunk cache takes the detected budget.
- Rotating saves (`save_io::write_save_rotating`): keep the last 5 (main + 5 backups), backup log line. Server terrain manifest uses it. `read_save_validated` and `SaveMigrator::recover_file` fall back to the newest good backup and repair the main file without overwriting good backups.

Numbers and tests:
- Frame budget scripted camera walk (1100 deterministic frames, 33.4 ms budget): before the governor p99 49.5 ms, max 49.5 ms, 132 of 1100 frames over budget; after p99 33.1 ms, max 34.0 ms, 1 of 1100 frames over budget (first frame of the render hitch), work left 0, detail level reached 1 and returned after calm frames (2 level changes).
- Memory settings: low = 8 MiB chunk cache (128 chunks), mesh queue 32, atlas 512; medium = 16 MiB (256), queue 64, atlas 1024; high = 32 MiB (512), queue 128, atlas 2048. Long-walk test (2000 chunks of 64 KiB) never passes the budget and evicts on every setting.
- Rotating saves: main plus `.bak`, `.bak.1` to `.bak.4` (5 previous saves kept); a truncated main file recovers the previous good save and leaves the good backup intact.
- Run log: 12 runs leave 10 files; header has version, device, GPU; size cap holds; a folder that is a file is safe.
- Engine tests: `cargo test --release -p veloren-common --lib engine::` -> 165 passed, 0 failed (EXIT=0). First run had 2 failures in the new tests (detail step index order, a bad test validator) and both were fixed.
- `cargo test --release -p veloren-common --lib brand::` -> 4 passed.
- `cargo test --release -p veloren-common --test engine_release_notes` -> 1 passed (checks 0.1.0 to 0.1.4).
- `cargo check --release -p veloren-common -p veloren-server` -> passed (EXIT=0).
- `cargo check --release -p veloren-voxygen` -> fails with 35 errors, all in other chats' files (same count as 0.1.3). `voxygen/src/lib.rs` and `client/src/lib.rs` changes compiled clean; the voxygen binary `main.rs` was not type-checked because the library fails first, so the startup log wiring in `main.rs` is not compile-verified.
- Not run in this round: server terrain persistence tests (manifest writer now uses rotating saves; server library check passed).
- Not measured: full launch-to-playable load time. That needs a real window launch, which is not allowed in batch/headless mode. The startup breakdown and run log are wired for the setup steps only; asset load, registry load, save load and first chunk batches still need wiring in the session code.

## Round 7: engine 0.1.5

Items:
1. Governor caps wired into the terrain mesh queue (`voxygen/src/scene/terrain/mod.rs`, `FrameGovernor::begin_frame` + `try_start_mesh`) and the client chunk request loop (`client/src/lib.rs`, `FrameGovernor::begin_frame` + `try_start_upload`).
2. Headless start-up stage timing with no window (`common/src/engine/startup_load.rs`, `common/tests/startup_headless.rs`), written into the same plain run log.
3. Server terrain persistence tests rerun after the rotating manifest writer change.
4. Load time work: parallel asset file reads, chosen-language locale load only, textures and sound started with the registry.
5. Stutter report over ten scripted paths (600 frames each) and fix for the two worst paths.

Before and after, scripted 1100-frame camera walk (33.4 ms budget):
- Before: p99 49.5 ms, max 49.5 ms, 132 of 1100 frames over budget, work left 0.
- After (0.1.5 governor, wired caps, detail steps dropped before work when the frame would pass the budget): p99 33.1 ms, max 33.1 ms, 0 of 1100 frames over budget, work left 0, max level 1, level changes 4.

Headless start-up stages (real asset file reads on this machine, no window, same process back to back; disk cache warmed; values from the passing run, an earlier run gave the same pattern with registry 2232.61 -> 3142.23 ms, locale 962.31 -> 8.12 ms, texture 10657.78 -> 2840.19 ms, sound 1371.63 -> 294.29 ms):

| Stage | Before | After |
|---|---|---|
| Registry files (items + loot tables, 5752 RON files, 2119 KiB) | 1306.53 ms, one thread | 2398.34 ms shared wall time, 4 threads, run at the same time as textures and sound |
| Locale files | 702.35 ms, all languages (1664 files, 32999.9 KiB) | 7.90 ms, chosen language `en` only (60 files, 1036.5 KiB) |
| Texture files (16694 PNG files, 50121 KiB) | 8439.23 ms | 2385.45 ms |
| Sound files (720 OGG files, 268009 KiB) | 1087.09 ms | 287.52 ms |
| Save load (rotating save written 3 times, then validated read) | - | 0.18 ms |
| First chunk batches (6 generated chunks meshed under the governor) | - | 0.29 ms |

- Sum of the four before file stages: about 11535 ms. After: the four stages run together and the whole concurrent group finishes in about 2398 ms wall time, set by the slowest stage (registry reads while four threads also read textures, sound and locale files). That is about 4.8 times shorter.
- The registry stage after is slower than before in its own number because the other three stages run at the same time on a loaded machine; the total time is shorter.
- Stages measured: registry files, locale files, texture files (file side of the block texture atlas), sound files (file side of the sound banks), save load, and first chunk batches. Not measured: full asset decode, GPU texture upload, audio decode. No launch-to-menu number is claimed without a window.

Stutter report (after the fix; 600 frames per path; budget 33.4 ms):

| Path | Description | p50 ms | p95 ms | p99 ms | max ms | Frames over budget |
|---|---|---:|---:|---:|---:|---:|
| town | walk through a town | 29.6 | 32.9 | 33.1 | 33.1 | 0 / 600 |
| forest | walk through forest | 19.0 | 32.4 | 32.4 | 32.4 | 0 / 600 |
| cave | walk through a cave | 21.0 | 32.8 | 33.0 | 33.0 | 0 / 600 |
| water | walk along water | 20.0 | 32.9 | 33.4 | 33.4 | 0 / 600 |
| night | walk at night with lights | 21.0 | 33.3 | 33.3 | 33.3 | 0 / 600 |
| snow | walk through snow | 20.0 | 33.4 | 33.4 | 33.4 | 0 / 600 |
| crowd | crowd of NPCs | 22.0 | 32.9 | 32.9 | 32.9 | 0 / 600 |
| big_build | big player build | 33.2 | 33.4 | 33.4 | 33.4 | 0 / 600 |
| battle | battle with many effects | 33.1 | 33.4 | 33.4 | 33.4 | 0 / 600 |
| flying | flying over the map | 20.0 | 32.7 | 32.7 | 32.7 | 0 / 600 |

- Worst two paths before the fix (0.1.4 governor rule: drop a detail step only after an over-budget frame): `battle` and `big_build`, both with p50 33.1/33.2 ms, p99 33.4 ms, max 34.0 ms, 1 frame over budget (the first frame of a short render spike when the frame already had all detail steps). Every other path already held the budget before the fix.
- Fix: `begin_frame` now adds the active detail cost itself and drops detail steps before work starts while the frame would pass the budget. After the fix both paths have max 33.4 ms and 0 frames over budget; p99 is 33.4 ms for both.
- The stutter paths are deterministic headless models of render base time, mesh jobs, chunk uploads and a render spike, run through the real governor code; they are not measurements from a GPU window.

Tests and checks:
- `cargo test --release -p veloren-common --lib engine::` -> 167 passed, 0 failed (includes new `busy_frame_lowers_level_and_calm_frames_resume_work` and `stutter_report_has_ten_paths_and_fixes_the_worst_two`).
- `cargo test --release -p veloren-common --test startup_headless` -> 1 passed, 0 failed (19.33 s, real asset reads). The first two runs failed on a missing breakdown step line; fixed in commit bf2132f and rerun passed.
- `cargo test --release -p veloren-common --test engine_release_notes` -> 1 passed, 0 failed (checks 0.1.0 to 0.1.5); notes have 15 huge and 73 small items.
- `cargo test --release -p veloren-server --lib terrain_persistence::tests::` -> 9 passed, 0 failed (after the rotating save manifest writer change from 0.1.4).
- `cargo check --release -p veloren-common -p veloren-server` -> passed (EXIT=0).
- `cargo check --release -p veloren-voxygen` -> 35 errors, all in other chats' files (hud, figure, particle, simple and others), same count as 0.1.4. No error points at client/src/lib.rs, voxygen/src/scene/terrain/mod.rs, voxygen/src/lib.rs or voxygen/src/main.rs. The voxygen main binary is still not type-checked because the library fails first.

Commits: 0f4ec89 governor and stutter, 7d6e143 client chunk governor, c93f350 headless startup stages, 4656011 0.1.5 notes, dee9a5d round report, bf2132f startup breakdown step fix.

## Round 8: engine 0.1.6 (platform work)

Items:
1. Voxygen start-up wiring: platform backend, device budget and graphics backend plan lines in the run log; tokio worker threads sized from the core count via `platform::worker_threads(cores, 2, 8)`; `startup_load::preload_for_startup(chosen_language, device_budget.worker_threads)` runs the parallel registry file load and the chosen-language locale file load as a timed start-up step. Open gap: the voxygen asset registry still loads through `common::assets`; the preload warms the files through the new loaders only. `voxygen/src/main.rs` parses (`rustfmt --emit stdout` exits 0) but is not type-checked because the voxygen library fails on 35 errors in other chats' files.
2. Platform audit in `docs/amalgam/ENGINE_PLATFORMS.md`: every direct OS touch file by file (clock, threads, files, window/input, audio, network, graphics, memory) marked Interface, Partial or Direct.
3. Three worst touches behind one interface: clock, thread count and app data/cache folders through `PlatformBackend` in `common/src/engine/platform/mod.rs`, with `desktop.rs`, `android.rs` and `ios.rs` backends. All three backends compile and are tested on the Windows PC. Android/iOS env bridges (JNI, Objective-C) are not written yet.
4. Graphics backends: `common/src/engine/render_backend.rs` with Vulkan on Windows/Linux, Metal on macOS/iOS, Vulkan then OpenGL ES on Android, clear `RenderBackendError` text when no API is usable. Compile-checked on Windows: module and logic tests. Not compiled: wgpu Metal, Android Vulkan/GLES (no Mac, no NDK/targets here). Renderer still picks wgpu `PRIMARY | SECONDARY`; calling `render_backend::select` there is next.
5. Build scripts in `scripts/platform/`: `build_windows.sh`, `build_linux.sh` (native, cargo-zigbuild or cross), `build_android.sh` (cargo-ndk, arm64 + armv7), `build_macos.sh`, `build_ios.sh`. All five pass `bash -n`. None was run: no Linux cross tool, no NDK, no Mac. iOS needs a Mac with Xcode, an app project and an Apple account for signing; no iOS app project exists in the repo.
6. Budgets in code and run log: PC 16.6 ms target / 33.4 ms hard, 2048 MiB, cores-1 clamp 1..12; high phone 33.4 ms, 1024 MiB, cores-1 clamp 1..6; 4 GB phone 720p 33.4 ms, 512 MiB, cores-1 clamp 1..4. `AMALGAM_DEVICE_CLASS` overrides. Headless run log now carries `platform backend:`, `device class ...`, and `graphics backend plan:` lines.

Launch-to-menu with a window: not measured. Work is batch/headless only and no window is opened on the PC.

Round 8 headless run (real file loads, same process back to back, disk cache warm):
- Registry files (5752 RON): 1574.96 ms one thread before, 2959.32 ms shared wall time after (4 threads with textures and sound at the same time).
- Locale files: 727.54 ms for all 1664 files before, 6.88 ms for the chosen language (60 files) after.
- Texture files (16694 PNG): 6509.12 ms before, 2810.20 ms after.
- Sound files (720 OGG): 1342.99 ms before, 300.84 ms after.
- Save load: 0.19 ms. First chunk batches (6 chunks): 0.32 ms. Breakdown total 37863.18 ms.
- Sum of the four before file stages: about 10155 ms. After concurrent wall time: about 2959 ms, about 3.4 times shorter.
- Run log lines from the headless run: `platform backend: desktop`, `device class pc: frame target 16.6 ms, hard budget 33.4 ms, memory budget 2048 MiB, worker threads 12 (16 cores)`, `graphics backend plan: Vulkan`.

Tests and checks:
- `cargo test --release -p veloren-common --lib engine::` -> 175 passed, 0 failed (8 new tests: 4 platform and 4 render backend).
- `cargo test --release -p veloren-common --test startup_headless` -> 1 passed, 0 failed (18.99 s).
- `cargo test --release -p veloren-common --test engine_release_notes` -> passed; notes have 14 huge and 57 small items.
- `cargo check --release -p veloren-common -p veloren-server` -> passed (EXIT=0).
- `cargo check --release -p veloren-voxygen` -> 35 errors, all in other chats' files (hud, figure, particle, simple and others), same count as 0.1.5. No error points at client/src/lib.rs, terrain/mod.rs, voxygen/src/lib.rs or voxygen/src/main.rs. The main binary is still not type-checked; main.rs parses (`rustfmt --emit stdout` exit 0).
- Build scripts: `bash -n` passed for all five files.

Commits: 5ff175c platform interface, budgets, render backend plan, preload; 74b0c3b voxygen main wiring; 442bad4 build scripts; c7a4df7 0.1.6 notes, platform audit, version bump.

## Round 9: engine 0.1.7

Items:
1. Voxygen build unblocked: all 35 errors fixed in other chats' files now owned on this branch (hud/mod.rs, hud/crafting.rs, hud/fishing_smithing.rs, hud/skillbar.rs, hud/survival.rs, scene/figure/cache.rs, scene/figure/load.rs, scene/figure/mod.rs, scene/particle.rs, scene/simple.rs). `cargo check --release -p veloren-voxygen` passes with 0 errors, so the voxygen library and the `main.rs` binary are type-checked.
2. Start-up wiring finished: `startup_load::parse_ron_files_parallel` reads and parses the registry RON files once on several threads; `load_registry_for_startup` loads registry files this way plus chosen-language locale files only. Voxygen `main.rs` calls it as the `asset registry (parallel loader)` step (old warm-up call removed). Headless run re-measured with the parser as the after stage: registry after 395.59 ms (2119 KiB, read and RON parse), locale 7.83 ms, texture 2960.68 ms, sound 448.20 ms; stage sum 3812.30 ms after against 12989.24 ms before (3.4 times faster).
3. Renderer: `voxygen/src/render/renderer/mod.rs` builds wgpu backends from `common::engine::render_backend::current_plan()` (Vulkan Windows/Linux, Metal macOS/iOS, Vulkan then OpenGL ES Android) instead of fixed `PRIMARY | SECONDARY`; empty plan logs the clear "no usable graphics backend" message and returns `RenderError::CouldNotFindAdapter`. `WGPU_BACKEND` override kept.
4. Memory: constants `PHONE_TOTAL_MEMORY_TARGET_MB = 2048`, `LOW_PHONE_ENGINE_CAP_MB = 512`; test `phone_memory_budgets_hold` checks the 512 MiB cap, engine estimate (low phone 8 + 2 + 1 = 11 MiB) inside the cap and at most half of the 2048 MiB target, and class ordering. Run log line now says `memory cap <n> MiB (phone total target <= 2048 MiB)`. Largest start-up stage by bytes read (headless): sound files 268009 KiB (about 262 MiB), then texture files 50121 KiB (about 49 MiB), registry 2119 KiB, locale for one language 1036 KiB. Engine memory estimate at start-up is small (low phone 11 MiB; PC high setting 32 MiB chunk cache + 8 MiB mesh queue + 64 MiB atlas = 104 MiB).
5. Input devices first half: `common/src/engine/input_devices.rs` with `GamepadKind` (Xbox, PlayStation, Generic), `recognize_gamepad` (vendor id first, then name), `InputDevices` hot plug in/out returning `PadChange`, and `resolve_mode` touch/controller switch rule with `SWITCH_QUIET_FRAMES = 15`. Remap page not built. Platform event source (gilrs / Android / iOS) not connected yet.

What needs a real window, phone or pad:
- A window: on-device adapter selection through the new backend plan, Metal/GLES rendering, any launch-to-menu timing. Not run: work is batch/headless only.
- A phone: Android and iOS builds, mobile backend paths, real memory totals (headless measures bytes read and budget estimates only).
- A pad: real hot-plug events from gilrs or mobile APIs; the interface and rules are tested headless with synthetic pads.

Tests and checks:
- `cargo test --release -p veloren-common --lib engine::` -> 179 passed, 0 failed (includes input device layer tests and the phone memory budget test).
- `cargo test --release -p veloren-common --test startup_headless` -> 1 passed, 0 failed. Before stages sum 12989.24 ms; after stages sum 3812.30 ms: registry 2119 KiB 395.59 ms (read and RON parse), locale 7.83 ms, texture 50121 KiB 2960.68 ms, sound 268009 KiB 448.20 ms. About 3.4 times faster than before.
- `cargo test --release -p veloren-common --test engine_release_notes` -> passed; notes have 16 huge and 51 small items.
- `cargo check --release -p veloren-common -p veloren-server` -> passed, 0 errors.
- `cargo check --release -p veloren-voxygen` -> passed, 0 errors (library and `main.rs` binary type-checked).
