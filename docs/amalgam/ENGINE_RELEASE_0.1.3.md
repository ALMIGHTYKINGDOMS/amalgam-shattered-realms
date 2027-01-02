# Amalgam Engine 0.1.3 release notes

Engine version: 0.1.3

Engine round 5: a worldgen test that passes on a busy machine, a dense grid
A* for civilization route search, a long-walk cache budget test, graceful
shutdown when the save folder is unavailable, and a memory and budget report.

## Huge updates

- The worldgen timing test no longer fails because other Rust builds run. It now asserts deterministic work counts (48 civ site searches, 41 site establishments, 139 grid path searches), an exact checksum of the generated world, the map size and a memory sanity check.
- The timing is still printed as a recorded measurement: elapsed time, per-stage time and a note whether it is under the 10.2 s quiet-machine target. Only a 180 s hang ceiling fails the test.
- `find_path` in `world/src/civ/mod.rs` now uses a dense grid A* with per-thread arrays and a generation stamp instead of a hash map. It follows the same steps as `common::astar::Astar` (same heap order, same cost update rule, same heuristic, same max cost check), so the path and cost are the same. The world checksum is identical to 0.1.2.
- Worldgen on seed 130626853 on the same busy machine: total 19.16 s to 14.90 s (about 22% faster), `civ_create` 10.71 s to 6.19 s (about 42% faster), average `civ_find_path` 53.7 ms to 25.9 ms (about 52% faster), average `civ_establish` 182.3 ms to 88.0 ms. On a quieter run the same code took 9.44 s total (under the 10.2 s target) with `civ_create` 4.44 s, against the 0.1.2 quiet run of 10.16 s total and 5.48 s `civ_create`.
- Four new perf counters split the civ work: `civ_find_loc` (site location search), `civ_town_attr` (town attribute computation), `civ_route` (route between existing sites) and `civ_find_path` (grid path search). The report has 15 named counters.
- The town attribute cache now uses `FxHashMap` instead of the default hashing map. Cached values are the same.
- The worldgen test samples process memory at each stage and prints baseline, peak and steady working set. On this machine for the fixed world load: baseline 5.0 MB, peak 347.5 MB, steady 347.5 MB, delta 342.6 MB (the 0.1.2 run showed 336.0 MB; the machine was loaded).
- New client test walks a path of 2000 chunks over the 32 MiB chunk cache budget (64 KiB per chunk) and checks that used bytes never go over the budget, old chunks are evicted, the last chunks are hits on the way back and old ones reload.
- New `save_io::folder_writable` checks a save folder with a small probe file and removes it again, so a missing folder, a read-only folder or a full disk is found before any real save file is touched.
- New `TerrainPersistence::shutdown` checks the save folder first. If it is unavailable, it returns `StorageUnavailable`, keeps the world in memory and leaves every save file untouched. `Server::flush_saves`, `Server::drop` and `TerrainPersistence::drop` use the same check.
- New test proves graceful shutdown on an unavailable save folder: shutdown returns an error, the journal and data stay exactly the same, the world stays in memory, and after the folder is back, shutdown saves the chunk and a reopen keeps the edit.
- New memory and budget report `docs/amalgam/ENGINE_MEMORY_REPORT_0.1.3.md` lists the fixed world load numbers and the visible budgets: 32 MiB chunk cache, 64 KiB per chunk, 33.4 ms frame budget, 30-frame memory sampler.
- Engine version is 0.1.3 and the release notes test now checks 0.1.0, 0.1.1, 0.1.2 and 0.1.3 notes.

## Small improvements

- `HANG_CEILING_MS` is 180000 ms and only catches a hung run.
- `MEASURE_TARGET_MS` is 10200 ms and is printed, not asserted.
- The test prints "under target" or "over target (machine load?)" next to the measured time.
- The world checksum hashes every chunk altitude bits and path neighbour bits with FNV-1a.
- Checksum value for seed 130626853 is `0x2cb6053e00b8529a`.
- Expected counts for seed 130626853 are 48 searches, 41 establishments and 139 path searches.
- The grid A* index is `x + y * width` for the map chunk size.
- The grid A* start cell records itself as parent, the same as the old A*.
- The grid A* reads the cost and parent of a popped node from the arrays before the target check, the same order as before.
- The grid A* target check runs before the max cost check, the same order as before.
- The grid A* skips the parent node of an edge, the same as before.
- The grid A* updates a visited cell only when the new cost is lower and does not push it again, the same as the old A*.
- The grid A* heuristic is the same square root of squared distance.
- The grid A* heap uses the same reversed cost ordering and the same `le` rule as `PathEntry`.
- The grid A* handles start equal to target as a one-node path with cost zero.
- A generation counter avoids clearing the arrays; a wrap to zero fills the stamps with zero.
- The scratch arrays are resized when the map size changes.
- Scratch arrays are thread local, so parallel world generations do not share data.
- Out-of-map neighbours are skipped; walkable chunks and bridges are always inside the map.
- Exhausted and no-path outcomes still return `None`.
- The grid A* returns the same cost as the old path result on success.
- The grid A* scratch memory for a 1024x1024 map is about 12 MiB per working thread (stamp, parent and cost per chunk).
- `find_path` still skips the search when the allowed cost is below 2x Chebyshev distance.
- `find_path` still records only real searches in `civ_find_path` (the early return is not counted).
- `civ_route` counts every route between existing sites; it was 139 calls, average 0.013 ms.
- `civ_find_loc` counts every site location search; it was 1421 calls, average 1.93 ms.
- `civ_town_attr` counts town attribute computations on a cache miss.
- Town attribute cache counters still count hits, misses and clears.
- `TownAttributesCache::clear` and `hit_rate` are unchanged.
- The memory line reports baseline before generation, peak from stage samples and steady after generation.
- Peak takes the larger of the stage samples and the steady reading.
- The test prints the memory delta as steady minus baseline.
- `format_bytes` is used for all memory lines.
- The long-walk test uses a 32 MiB cache and checks the constant value directly.
- The long-walk test stores 2000 chunks, so old chunks must be evicted.
- The long-walk test checks the entry count is at most 512 (32 MiB / 64 KiB).
- The long-walk test walks back in reverse and counts hits and misses.
- The long-walk test checks the cache stats hits and misses include the earlier load and hit from the first test part.
- `folder_writable` returns false for a missing directory.
- `folder_writable` returns false for a path that is a regular file.
- `folder_writable` writes and syncs the probe file, then removes it.
- `folder_writable` removes the probe file on error too.
- Probe file name includes the process id.
- New `save_io` test checks a real folder is writable and leaves no probe file.
- New `save_io` test checks a missing folder and a regular file are refused.
- `TerrainPersistence::save_folder_available` exposes the folder check.
- `TerrainPersistence::shutdown` flushes the journal and unloads chunks when the folder is available.
- `TerrainPersistence::shutdown` sets `storage_failed` when the folder is unavailable.
- `TerrainPersistence::shutdown` logs the folder path and leaves the files untouched.
- `TerrainPersistence::drop` skips chunk writes when the save folder is unavailable.
- `TerrainPersistence::drop` logs when it skips terrain chunk writes.
- `Server::flush_saves` calls `shutdown` instead of `flush`.
- `Server::flush_saves` logs a clear line for `StorageUnavailable`.
- `Server::drop` checks the save folder before unloading terrain chunks.
- `Server::drop` logs when it leaves terrain files untouched.
- The unavailable-folder test commits an edit, then points the store at a regular file.
- The unavailable-folder test checks the journal bytes are unchanged.
- The unavailable-folder test checks the world record and loaded chunk stay in memory.
- The unavailable-folder test restores the path and proves a reopen keeps the placed block.
- Engine release notes test now checks four versions.
- Parallel meshing test no longer fails on a busy machine: the speedup is printed as a measurement and the test asserts only the chunk count, positive times and equal output.
- The parallel meshing test still checks the parallel output equals the sequential output in `benchmark_meshing`.

## Check results

The exact command results for the 0.1.3 round are in the round report and in
`docs/amalgam/ENGINE_NIGHT.md`.
