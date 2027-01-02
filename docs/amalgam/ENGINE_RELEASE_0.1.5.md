# Amalgam engine 0.1.5 release notes

Engine 0.1.5 finishes the frame governor wiring, adds headless start-up stage measurement with parallel and chosen-language loads, adds a stutter report over ten scripted camera paths, and reruns the rotating save checks on the server. No game content changes.

## Huge updates

- Frame governor is now wired into the mesh queue of `voxygen/src/scene/terrain/mod.rs`. The queue no longer uses the asset size budget: it calls `FrameGovernor::begin_frame` and `try_start_mesh` for each mesh job, so the mesh cap (4 jobs, down to 3, 2, 1 at higher detail levels) and the frame budget apply to real mesh starts.
- Chunk request batches in the client (`client/src/lib.rs`) now use a `FrameGovernor` too. The chunk request loop calls `begin_frame` each tick and `try_start_upload` for each request, so the upload cap (8 requests, down to 6, 4, 2) and the frame budget limit requests while walking.
- The governor now drops a detail step **before** work starts when the base frame time plus the active detail steps would pass the budget. A busy frame no longer needs one over-budget frame to react. New test `busy_frame_lowers_level_and_calm_frames_resume_work` checks that a busy frame lowers the level, starts fewer mesh jobs, and that work and detail come back after 120 calm frames.
- New headless start-up measurement (`common/src/engine/startup_load.rs` plus `common/tests/startup_headless.rs`). It does real file loads on the project assets with no window: registry item and loot files, locale files, texture files, sound files, a rotating save load, and the first chunk batches meshed under the governor. Every stage is timed and written into the same plain run log.
- New parallel asset loader `load_parallel`: reads independent asset files on up to 8 worker threads with one shared atomic index. Safe because each file is read once and no order is needed. `load_sequential` stays as the before case.
- Locale file selection helper: `chosen_locale_files` collects only the chosen language folder and `all_locale_files` collects every language, so the report can show the cost of loading every language against loading one language.
- Concurrent start-up stage loader `measure_after`: starts registry files (parallel), chosen locale files, texture files and sound files at the same time with scoped threads, and reports the shared wall time for the registry stage so it compares with the sequential run.
- New stutter report (`common/src/engine/stutter.rs`): ten scripted camera paths (town, forest, cave, water, night, snow, crowd, big build, battle, flying), 600 frames each, with p50, p95, p99, max frame time, frames over budget and work left per path. `markdown_table` writes the table used in the round report.
- The stutter report found the two worst paths: the big player build and the battle. Both hit a 61000 render spike plus all detail steps, giving a 34.0 ms frame in the 0.1.4 governor. The pre-emptive detail drop fixes both paths: max frame time falls to 32.9 ms or less, and every path stays inside the 33.4 ms budget with zero frames over.
- `FrameGovernor::new_without_pre_empt` keeps the 0.1.4 rule (drop a detail step only after an over-budget frame) so the stutter report can show the before state for the worst paths with the same code.
- New helper `run_governed_frame` runs one frame for the scripted walk and stutter tests: begins the frame, starts mesh jobs and uploads until the cap or budget stops them, ends the frame and returns the frame time.
- `DETAIL_COSTS_MS` is now a public constant (5, 4, 3 ms for distant shadows, extra particles, far foliage) and `FrameGovernor::detail_cost_at_level` / `active_detail_cost_ms` report the active detail cost for the frame. The governor adds that cost itself in `begin_frame`.
- The scripted 1100-frame camera walk now has zero frames over budget after the governor change, with the render hitch (frames 500 to 510) handled by dropping distant shadows before work starts and bringing detail back after 120 calm frames.
- Server terrain persistence tests were rerun after the rotating manifest writer change from 0.1.4 and pass.
- Release notes for 0.1.5 are checked by `engine_release_notes` together with 0.1.0 to 0.1.4.

## Small improvements

- `startup_load::StageLoad` gives files, bytes and milliseconds for a stage and formats a one-line summary for the run log.
- `StartupGroups::collect` collects the real asset folders: `assets/common/items`, `assets/common/loot_tables`, `assets/voxygen/i18n`, `assets/voxygen/texture` and `assets/voxygen/audio`.
- `collect_files` walks a folder tree, matches an extension without case, sorts the result, and skips missing folders without an error.
- `measure_before` times the four file stages one thread at a time with every language, which is the before case.
- `measure_after` times the four file stages with parallel registry reads, one language, and textures and sound running with the registry, which is the after case.
- `measure_save_load` writes a rotating save three times in a temporary folder and times `read_save_validated` on it.
- `measure_first_chunk_batches` meshes six generated test chunks one batch at a time under `FrameGovernor`, using the real `mesh_chunk` code.
- `run_headless_startup` returns the breakdown, the open run log, both stage arrays, the save load and the chunk batch time.
- The headless test checks that every stage appears in the run log as `step finished: ...`, that the log says `startup mode: headless` and the language, and that real files were loaded (more than 100 registry files, fewer locale files for one language than for all languages, sound files present, save at least 64 KiB).
- The headless test also checks that the parallel registry load is not much slower than the sequential one, with slack for disk caching noise.
- Run log lines for the file stages use the form `stage <name>: <files> files, <KiB> KiB, <ms> ms`.
- The stutter path model is a small `PathProfile` struct: base render time, burst frames, burst mesh and upload counts, calm mesh rate, mesh and upload costs, and an optional render spike.
- `PathProfile` list is fixed at ten entries and `report` runs all ten with the same governor code.
- `run_path` records every frame time, counts frames over budget, tracks the highest detail level reached and counts work left at the end.
- `percentile` uses the nearest-rank rule on the sorted frame times, so results are deterministic for reports.
- `worst_first` sorts rows by max frame time and then p99, which names the worst two paths in the test.
- `markdown_table` writes the path name, description, p50, p95, p99, max and frames over budget in milliseconds.
- The stutter test checks that all ten rows have 600 frames, no work left, ordered percentiles, p99 within budget and zero frames over budget.
- The stutter test checks that the worst two paths before the fix are `big_build` and `battle`, that both were over budget before, that both are inside budget after, and that the after max is lower than the before max.
- The stutter test checks that every other path already held the budget before the fix.
- The stutter test prints the markdown table and the before lines for the two fixed paths.
- The camera walk test now asserts zero frames over budget, max frame time within budget, p99 within budget, all work done, and that the detail level went up and came back.
- The camera walk test is still deterministic: running it twice gives the same `WalkReport`.
- `new_without_pre_empt` is only a switch on the same governor, so caps, recovery frames and counters behave the same in both modes.
- `begin_frame` accepts a non-finite or negative render time as 0.0, as before.
- `begin_frame` resets the per-frame mesh and upload counters and re-applies the caps for the current level.
- Recovery still needs 120 calm frames (frame time equal to or below budget) for each detail step to come back, last dropped first.
- Caps table: mesh jobs 4, 3, 2, 1 for levels 0 to 3; uploads 8, 6, 4, 2 for levels 0 to 3.
- The client chunk request loop keeps the total pending chunk limit of 12 and the skip-mode fallback, and now records skipped chunks through the existing budget monitor when the governor says no.
- `CHUNK_REQUEST_COST_MS` is 0.5 ms per chunk request in the client loop.
- `MESH_JOB_ESTIMATE_MS` is 2.5 ms per mesh start in the terrain mesh queue.
- The terrain mesh queue keeps the meshing core limit check before the governor check, so it never starts more workers than cores allow.
- The terrain mesh queue keeps the nearest-chunk-first and oldest-started ordering.
- The client chunk governor uses the same `DEFAULT_BUDGET_MS` (33.4 ms) as the frame loop.
- The terrain mesh governor uses the same `DEFAULT_BUDGET_MS` (33.4 ms) as the frame loop.
- Old `AssetLoadBudget` code is unchanged and still used by `engine::asset_budget` tests; only the terrain mesh queue and client chunk requests moved to the governor.
- `assets`, `locale`, `textures` and `sound` stage names are written to the run log before and after lines, so the report can quote exact stage times.
- The headless start-up test uses a temporary run log folder under the system temp folder and removes it when the test ends.
- Temporary rotating save files for the save stage are written inside the temp folder and removed with it.
- Stage times are printed to test output for the report (registry, locale, texture, sound before and after, save load, chunk batches, breakdown total).
- The round report in `ENGINE_NIGHT.md` has a stutter table with all ten paths and the before and after lines for the two fixed paths.
- The round report lists which stages were measured headless and states that no launch-to-menu number is claimed without a window.
- The round report lists the server terrain persistence test counts.
- The release notes test list includes 0.1.5.
- Brand test checks `Amalgam engine 0.1.5` and engine version `0.1.5`.
- No game content, map, item or recipe files were changed in this round.
- No voxygen files owned by other chats were changed in this round.
- Version line in the run log header uses `brand::engine_version_line`, which now reports 0.1.5.
- The headless start-up test can run on any machine with the project assets folder; it finds the folder from the test working folder or `../assets`.
- The stutter and camera walk tests run in `cargo test --release -p veloren-common --lib engine::`, no window and no GPU needed.
- The stutter profiles use varied base render times (7 to 12 ms) so the paths differ in p50 and p95 as well as in spikes.
- The stutter profiles cover the ten requested places and cases: town, forest, cave, water, night, snow, crowd of NPCs, big build, battle and flying.
- `STUTTER_FRAMES` is a public constant set to 600, used by the test assertions and the table caption.
- Table caption states the budget (33.4 ms) and the frames per path (600).
- Before and after stage runs are measured on the same machine, in the same test process, back to back.
- Chunk batch timing includes `TestChunk::generated` and `mesh_chunk` in release mode, using the same mesh code as the parallel meshing benchmark.
- `load_parallel` clamps worker count to 1 to 8 and falls back to sequential for fewer than two files.
- `load_parallel` returns the first read error if a file cannot be read.
- `load_sequential` and `load_parallel` return the exact file count and total bytes read, which the test checks.
- Scoped threads are joined before `measure_after` returns, so all reads are complete when its stage time is reported.
- `measure_after` reports the shared wall time from the start of the concurrent group for the registry stage, so it is comparable with the sequential registry time.
- Locale stage after reads only `.ftl` files under `assets/voxygen/i18n/en` for language `en`.
- Locale stage before reads `.ftl` files under every language folder, including `en`.
- Texture stage reads `.png` files under `assets/voxygen/texture` as the file side of the block texture atlas.
- Sound stage reads `.ogg` files under `assets/voxygen/audio` as the file side of the sound banks.
- The note in the run log says the start-up mode is headless, so a headless run log cannot be mistaken for a windowed launch.
- The headless test writes the run log through the normal `RunLog::start` path, so rotation and the 1 MiB size cap apply as in a real run.
- Startup steps in the headless log use `step started` and `step finished` lines with milliseconds, same as voxygen main.
- Breakdown lines are appended with `StartupBreakdown::write_to` after the stage lines, same as voxygen main.
- Errors from stage loads are returned from `run_headless_startup` and fail the test, they are not ignored.
- Cleanup of the temp run log folder uses `remove_dir_all` and ignores a missing folder.
- The test prints the stage times with two decimals and the chunk batches and save load in milliseconds.
- Engine version in `brand.rs` and the release notes list both move to 0.1.5 in the same commit.

## Check results

- `cargo test --release -p veloren-common --lib engine::`: see round report for counts.
- `cargo test --release -p veloren-common --test startup_headless`: see round report for stage times.
- `cargo test --release -p veloren-common --test engine_release_notes`: checks 0.1.0 to 0.1.5.
- `cargo test --release -p veloren-server --lib terrain_persistence::tests::`: see round report for counts.
- `cargo check --release -p veloren-common -p veloren-server`: see round report.
- `cargo check --release -p veloren-voxygen`: errors remain in other chats' files; see round report.
