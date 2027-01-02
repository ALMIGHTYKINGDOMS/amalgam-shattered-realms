# Amalgam Engine 0.1.2 release notes

Engine version: 0.1.2

Engine round 4: faster civilization site search, the lazy chunk cache wired
into the client loader, memory and budget counters on the debug screen, a
shorter tick catch-up path, clean shutdown save flush, and more save safety
tests.

## Huge updates

- `birth_civ` is faster: town suitability checks are cached per chunk, and A* route search now uses a direct-indexed walkability cache instead of re-reading 9 chunks per step, with the same result as before.
- The civ stage counters and fixed-seed timing are measured before and after: on seed 130626853 total worldgen went from 11.62 s to 10.16 s, `civ_create` from 7.29 s to 5.48 s, and average `civ_establish` per site from 136.8 ms to 89.3 ms.
- The lazy terrain chunk cache is now called from the client chunk loader (`client/src/lib.rs`) with a 32 MiB byte budget, so a chunk the player walks back to is reused instead of requested from the server again.
- The lazy chunk cache has a stat line (`chunks=... used=...KB budget=...MB hits=... misses=... evictions=...`) logged in the client, and can be turned off with `AMALGAM_LAZY_CHUNK_CACHE=off` or at runtime so tests that need every chunk request keep the normal path.
- New `common/src/engine/memory.rs` reads the process working set without a new dependency (Windows kernel32, Linux `/proc/self/statm`) and prints `Memory: ... now, ... peak`.
- The F3 debug screen now shows process memory next to ping, next to the engine frame time lines (average, p99 and worst frame).
- New `common/src/engine/budget.rs` gives rate-limited log lines when a frame or asset budget is exceeded, wired into the voxygen frame budget (33.4 ms limit) and the client chunk request budget.
- Shorter tick catch-up: new `common/src/engine/tick_pacing.rs` and the `Clock` now cap one game step at 3x the target step and drop lost time after a 0.25 s stall, so a slow frame does not turn into a long run of fast ticks.
- Clean shutdown flushes saves: `Server::flush_saves` maintains the last tick, forces the terrain edit journal to disk and logs the result. `server-cli` and the singleplayer server loop call it when they stop.
- Save safety tests prove no save is replaced by broken data: truncated save file, truncated save with a good backup, corrupt save with a backup, corrupt manifest restored from backup, corrupt manifest with no backup refuses to start a new world, newer manifest refused.
- Voxygen specs `join` tuple arity at `voxygen/src/scene/figure/mod.rs:649` fixed by moving `pickup_items` into the nested tuple of the same `join` call. No other voxygen file was changed: the other errors belong to other chats' files.
- Release notes for 0.1.2 are checked by the release notes test with the 0.1.0 and 0.1.1 notes.

## Small improvements

- Town attributes cache returns the exact same value as the uncached check.
- Cache key is the chunk coordinate, so all site kinds share the result.
- A `None` town attribute result is cached too and is not recomputed.
- Cache clears itself at 262144 entries so memory stays bounded.
- Cache is thread local so separate world generations do not share data.
- Cache keeps hit, miss and clear counters.
- Cache exposes a hit rate helper for logs and tests.
- Cache exposes a clear helper for tests.
- `birth_civ` reuses cached town attributes when it scores candidate locations.
- `is_suitable_loc` uses the cache and still checks land before reading neighbours.
- Memory bytes are formatted as B, KB, MB or GB.
- Memory line text ends with `(working set)`.
- Memory line shows `n/a` when the system cannot report memory.
- `MemorySampler` takes a new reading every 30 frames in the client.
- `MemorySampler::refresh` forces a reading right away.
- `MemorySampler` keeps the session peak value.
- `MemorySampler` counts how many readings it took.
- A sampler interval of zero is clamped to one.
- Windows memory test checks that the working set is positive.
- `BudgetMonitor` ignores NaN and negative frame times.
- A time limit of zero turns the frame check off.
- The warning interval is clamped to at least one frame.
- Overruns hidden by rate limiting are counted as suppressed.
- The next log line reports how many earlier overruns were not logged.
- `record_skipped(0)` does nothing.
- Skipped work lines report both the total and the recent count.
- `summary` gives limit, overruns, worst frame and skipped count in one line.
- Worst overrun time is kept for the whole session.
- `tick_pacing::max_game_dt` gives the catch-up cap for a target step.
- Catch-up cap never exceeds the hard 0.2 s limit.
- Bad target step or multiplier values fall back to sane defaults.
- Large backlog nudge is capped so one stall does not snowball.
- A negative backlog pulls the next step down gently.
- Stalls are detected at a 0.25 s threshold, and NaN is not a stall.
- `Clock` drops the lost time after a stall instead of replaying it.
- `Clock` computes the game step through the tested `next_game_dt` helper.
- Client lazy cache budget is 32 MiB.
- One cached terrain chunk is charged 64 KiB against the budget.
- A cache hit inserts the chunk into the client state without a server request.
- A chunk received from the server is stored in the cache before it is inserted.
- The client logs the cache stat line at most once every 600 ticks.
- The stat line lists entries, KB used, MB budget, hits, misses and evictions.
- The cache env switch ignores case and trims spaces.
- Turning the cache off at runtime clears it.
- `lazy_chunk_cache_enabled` getter reports the current state.
- Skipped client chunk requests are counted in a budget monitor that logs every 300 ticks.
- Voxygen logs a frame budget warning at most every 300 frames.
- Debug ping line includes the memory text.
- `Server::flush_saves` logs success or the error with details.
- Dropping the server joins the character update thread and writes queued updates.
- Singleplayer server thread calls `flush_saves` after its loop ends.
- `server-cli` calls `flush_saves` before returning.
- Truncated save test proves the file is unchanged.
- Truncated save with a good backup is repaired from the backup after the broken main file is removed.
- Broken save test proves the backup file is never overwritten by broken data.
- Corrupt manifest test proves the backup copy restores the same world id.
- Corrupt manifest without backup test expects the server to refuse to start a different world.
- Newer manifest version test expects the server to refuse it.
- A* visited-node update uses one hash lookup (entry API) instead of a get followed by a get and insert.
- `find_path` skips A* when the allowed cost is below 2x Chebyshev distance, because no path can cost that little.
- Walkability cache is one byte per chunk and resets when the world sim pointer or size changes.
- Walkability flags depend only on river and terrain data, which do not change while sites are placed.
- `loc_suitable_for_walking` uses the same cached check as route search.
- New `civ_search` and `civ_establish` perf counters split site search from route building.
- Figure join outer tuple now has 16 entries instead of 17.
- Engine release notes test now checks 0.1.0, 0.1.1 and 0.1.2 notes.
- Save version header is checked: a version that is not a whole number of at least 1 (text, negative, zero, null, fraction, list) is refused as corrupt, not read as version 1.
- New test covers the corrupt version header in `load_json`, `migrate_text` and `upgrade_file`, and proves the file is left untouched with no backup.
- New test proves a missing save with no `.bak` returns an error and creates no file.
- New test proves save versions 1, 2 and 3 upgrade files to version 4 and the old text stays in `.bak`.
- Worldgen fixed-seed timing test now fails when the run takes more than 10.2 s on seed 130626853; `AMALGAM_WORLDGEN_BUDGET_MS` can raise the budget on a busy shared machine.
- Client chunk loader uses small `lazy_chunk_cache_key`, `lazy_chunk_cache_take` and `lazy_chunk_cache_put` helpers, so the cache path is one shared code path.
- New client test proves repeated loads of one chunk hit the cache: one load, one miss, four hits.
- Corrupt manifest test without backup removes the `.bak` file first, so the test actually checks the refusal path.

## Check results

The exact command results for the 0.1.2 round are in the round report and in
`docs/amalgam/ENGINE_NIGHT.md`.
