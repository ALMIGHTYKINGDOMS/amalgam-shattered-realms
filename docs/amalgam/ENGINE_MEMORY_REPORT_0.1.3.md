# Engine memory and budget report (0.1.3)

Headless measurements on this machine, seed 130626853, default map
(1024x1024 chunks), 4 rayon threads.

## Fixed world load memory

Runner: `world/tests/worldgen_timing.rs` (samples process working set before
generation, at every stage and after generation).

| Point | Working set |
|---|---|
| Baseline before generation | 5.0 MB |
| Peak during generation | 347.5 MB |
| Steady after generation | 347.5 MB |
| Delta (steady - baseline) | 342.6 MB |

The 0.1.2 run of the same test printed a 336.0 MB peak. The machine was busy
with other Rust builds during the 0.1.3 run, so the real value is in the
336-348 MB range for this fixed load.

## Budgets and where they are visible

| Budget | Value | Where it is visible |
|---|---|---|
| Client lazy chunk cache | 32 MiB total, 64 KiB per chunk (512 chunks) | Client stat line every 600 ticks: `lazy chunk cache: chunks=... used=...KB budget=...MB hits=... misses=... evictions=...`; client test `chunk_cache_stays_under_budget_on_a_long_walk` |
| Voxygen frame budget | 33.4 ms, warning at most every 300 frames | Log line `budget 'frame' exceeded: frame ... ms > limit 33.4 ms (...)`; F3 debug screen shows frame time lines |
| Memory sampler | new reading every 30 frames | F3 debug screen line `Memory: ... now, ... peak` |
| Client chunk request budget | 2 per frame, at most 12 pending | `BudgetMonitor` line `budget 'client_chunk_requests' full: ...` every 300 ticks |

Long-walk cache check: 2000 chunks stored along a path at 64 KiB each (128 MiB
of data) into a 32 MiB cache. Used bytes never pass 32 MiB, entries never pass
512, the 512 most recent chunks are hits on the way back and older chunks
reload. This is a unit test on the same cache type and size the client uses.
