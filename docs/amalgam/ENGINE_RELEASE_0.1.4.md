# Amalgam Engine 0.1.4 release notes

Engine version: 0.1.4

Engine round 6: a run log with rotation and startup breakdown, a frame budget
governor tested with a scripted camera walk, low/medium/high memory settings
chosen from total RAM, rotating saves that keep the last 5, and save recovery
from a truncated file.

## Huge updates

- New `common/src/engine/run_log.rs`: one plain text log file per run with the product, build version, device line, GPU line and start time. Each line is buffered and flushed in blocks; a missing or read-only folder turns the log into a no-op and never stops startup.
- The run log rotates: at most 10 files (`run-<millis>-<seq>.log`) are kept. Pruning scans file names only and deletes the oldest after the buffer is set up; a file size cap of 1 MiB drops extra lines instead of growing forever.
- New `common/src/engine/startup.rs`: `StartupBreakdown` times each startup step (`begin`, `end`, `record_ms`), prints a per-step report with a total, and writes every step into the run log as `step finished: <name> (<ms> ms)` plus `startup total: ... ms`.
- Voxygen main is wired to the run log and startup timer: steps `startup log and config`, `settings`, `tokio runtime`, `audio`, `profile`, `i18n`, `window` and `sprite render context` are timed, then written with the chosen memory setting into the run log before the event loop starts.
- New `common/src/engine/frame_governor.rs`: caps mesh jobs (4 down to 1) and chunk uploads (8 down to 2) per frame, stops starting work when the frame budget would pass, and drops detail steps in a fixed order (`distant shadows`, `extra particles`, `far foliage`) when a frame runs long. Dropped steps come back last-dropped first after 120 calm frames.
- The frame governor is wired into the voxygen main loop (`GlobalState::maintain`): every real frame time is fed to the governor and each level change is logged to tracing and the run log. The frame budget default is 33.4 ms.
- New scripted camera walk test (headless, deterministic 1100 frames): calm frames, a walk into a busy town (frames 200 to 320 add many mesh jobs and uploads) and a render hitch (frames 500 to 510). Before the governor: p99 49.5 ms, max 49.5 ms, 132 of 1100 frames over the 33.4 ms budget. After: p99 33.1 ms, max 34.0 ms, 1 frame over budget (the first hitch frame), all queued work still finished, detail level went up once and came back after calm frames.
- New `common/src/engine/memory_profile.rs`: low, medium and high settings chosen from total RAM (under 6 GiB low, under 12 GiB medium, otherwise high) with an `AMALGAM_MEMORY_SETTING` override. They set the chunk cache (8/16/32 MiB), the mesh queue (32/64/128) and the texture atlas size (512/1024/2048 pixels).
- New `memory::total_ram_bytes` (Windows `GlobalMemoryStatusEx`, Linux `/proc/meminfo`). The client chunk cache now takes its budget from the detected memory setting.
- The long-walk cache test runs at all three settings: 2000 chunks of 64 KiB never pass the budget (8, 16 and 32 MiB), entries stop at 128, 256 and 512, and evictions are higher on the lower settings.
- Rotating saves in `save_io`: `write_save_rotating` keeps the last 5 saves (main, `.bak`, `.bak.1` to `.bak.4`), shifts older backups up and returns a log line `save backup written: ... (keeping last 5 saves)` every time a backup is written. The server terrain manifest now uses rotating saves and logs that line.
- Save recovery: `read_save_validated` reads the main file then the backups from newest to oldest and returns the first file that passes a check. `SaveMigrator::recover_file` repairs a corrupt or missing main file from the newest good backup, migrates it if needed, never overwrites a good backup with broken data and returns the recovery log line.
- New tests prove rotating saves keep exactly 5 backups, a deliberately truncated save recovers from the previous one (good backup untouched, second recover does nothing), and a save with no good backup is left exactly as it was.
- Engine version is 0.1.4 and the release notes test now checks 0.1.0 to 0.1.4 notes.

## Small improvements

- `RunMeta::detect` reads the GPU name from `AMALGAM_GPU` and uses `unknown` when it is not set.
- `RunMeta::detect` builds the device line from OS and CPU architecture.
- Run log file names are zero padded time plus a sequence number so sorting by name is sorting by age.
- `run_log_files` only accepts names starting with `run-` and ending with `.log`.
- `prune_run_logs` removes only the oldest files and returns how many were removed.
- `RunLog::disabled` gives a working no-op log when the folder cannot be created.
- `RunLog::line` adds a missing newline.
- `RunLog::line` counts dropped lines after the size cap.
- `RunLog::flush` clears the buffer on error and counts a dropped block instead of panicking.
- `Drop for RunLog` flushes the buffer.
- `RunLog` header includes the start time in Unix milliseconds.
- `RunLog` has helpers `step_started`, `step_finished` and `error`.
- `StartupBreakdown::end` closes the most recent step with that name, so the same name can be timed in a loop.
- `StartupBreakdown` allows nested steps whose names differ.
- `StartupBreakdown::record_ms` ignores negative, NaN and infinite times.
- `StartupBreakdown::total_ms` is the sum of step times; `elapsed_ms` is wall time since the timer started.
- `StartupBreakdown::report_lines` prints one line per step plus a total line.
- `StartupBreakdown::write_to` writes steps and the total into a `RunLog`.
- Run log tests: content (version, device, GPU, steps, error), rotation keeps 10, a folder that is a file is safe, unrelated files are ignored, size cap holds and leaves no temp files.
- Startup tests: step order, nested steps, bad times ignored, report lines, writing into a run log.
- `MemorySetting` labels are trimmed and case-insensitive (`low`, `medium`/`med`, `high`).
- Unknown `AMALGAM_MEMORY_SETTING` values fall back to the RAM choice.
- A machine that does not report RAM uses the high setting to keep old behaviour.
- `MemoryBudgets::max_cached_chunks` is cache bytes divided by 64 KiB.
- `MemoryBudgets::summary` is a one-line description written into the run log at startup.
- `walk_cache_check` asserts the budget after every inserted chunk, not only at the end.
- `FrameGovernor::new` replaces a zero, negative or NaN budget with 33.4 ms.
- Mesh cap at levels 0 to 3 is 4, 3, 2, 1; upload cap is 8, 6, 4, 2.
- `can_spend` rejects negative, NaN and infinite estimates.
- `begin_frame` resets per-frame counters and applies the current caps.
- `end_frame` ignores bad frame times.
- Overruns are counted for the whole session.
- The governor never drops more detail steps than there are.
- Recovery needs 120 calm frames that stay under the budget, so it does not flip every frame.
- `active_detail_steps` returns the steps still on, in normal order.
- `FrameGovernor::summary` gives one line with budget, level, active steps and overruns.
- Governor tests cover the budget fallback, work caps, budget stop, drop order, recovery order and determinism of the walk test.
- The camera walk test checks that all work generated in the walk is done in both runs, so capping delays work and does not drop it.
- `rotated_backup_path(path, 0)` is the old `.bak` path, so existing saves keep working.
- `rotate_backups` drops the oldest slot before shifting the rest up.
- `rotate_backups` only renames files that exist.
- `write_save_rotating` returns no backup and no log line on the very first save.
- `write_save_rotating` returns the backup path and log line when a previous save exists.
- `backup_log_line` names both paths and the number of kept saves.
- `read_save_validated` returns the slot number used (0 is the main file).
- `read_save_validated` reports a clear error when every file is missing or invalid.
- `recover_file` returns `Current` when the main file is valid and current and writes nothing.
- `recover_file` returns `Migrated` when the main file is old, and writes it with a backup.
- `recover_file` returns `RecoveredFromBackup` with the slot, source path and log line when it repairs from a backup.
- `recover_file` checks that the save is UTF-8 JSON, not empty and has a valid version header.
- Server terrain manifest writes now rotate backups and log the backup line.
- Server manifest read still uses the newest valid file first through the existing backup fallback.

## Check results

The exact command results for the 0.1.4 round are in the round report and in
`docs/amalgam/ENGINE_NIGHT.md`.
