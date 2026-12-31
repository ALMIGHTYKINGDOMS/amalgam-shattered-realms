# Engine upgrades

Date: 2026-12-31. Engine, render, world, audio and net scope only.

Most logic lives in `common/src/engine/` (pure, tested headless). The client
wires in what can be wired without a GPU run: settings validation, the
integrated-graphics preset, the new audio falloff and the crash log file.

## Upgrades

| # | Upgrade | Files | What a player notices |
|---|---|---|---|
| 1 | Lighting and shadows | `common/src/engine/lighting.rs`, `voxygen/src/settings/graphics.rs` | Softer shadow edges, warm low sun, dark crevices and a cheap shadow preset for integrated graphics. |
| 1 | Longer view distance | `voxygen/src/settings/graphics.rs` | Default terrain view distance is 12 chunks (was 10) and LOD range 260. |
| 1 | Smoother chunk loading, no pop-in | `common/src/engine/streaming.rs`, `common/src/engine/asset_budget.rs` | Chunks are requested in a prefetch ring ahead of the camera and loaded under a per-frame budget, so moving fast no longer hitches or shows nearby chunks appearing. |
| 2 | Parallel meshing and lighting | `common/src/engine/parallel.rs` | Chunk meshing and light work split across cores; the benchmark prints the measured speedup. |
| 2 | Integrated-graphics preset | `voxygen/src/settings/graphics.rs` (`into_integrated`) | A preset tuned for a Ryzen 7 5700G: 12-chunk view, cheap soft shadow, BlinnPhong lighting, 0.75 upscale. |
| 3 | Smooth world joins | `common/src/engine/world_blend.rs` | River banks, cave mouths and realm borders blend over a soft band instead of a hard step. |
| 4 | Better hit detection | `common/src/engine/hit.rs` | Melee hits the body edge inside the visible swing arc, and fast arrows or spells no longer pass through a target between ticks. |
| 5 | Lower delay and rejoin | `common/src/engine/net.rs` | Backoff reconnect after a dropped connection with a stable resume token, plus latency smoothing that keeps interpolation delay low. |
| 6 | 3D sound with distance falloff | `common/src/engine/audio.rs`, `voxygen/src/audio/channel.rs` | A mob's sound fades with distance, loses clarity far away, and pans left or right so you can tell where it is. |
| 7 | More mod hooks | `common/src/mods.rs` | Mods can add blocks and mobs (already), UI elements (`content.ui`) and hook events: world load, tick, block place and break, mob spawn, UI build, chat, join and leave, save. |
| F | Chunk LOD and occlusion culling | `common/src/engine/occlusion.rs` | Far chunks draw at lower detail and hidden chunks are skipped; hysteresis stops flicker. |
| F | Asset load budget | `common/src/engine/asset_budget.rs` | Big model or texture batches spread over frames instead of one long stall. |
| F | Save format version and migration | `common/src/engine/save_version.rs` | Old saves load through version steps (1 to 3); a save from a newer build is refused with a clear message and is not changed. |
| F | Settings file validation | `common/src/engine/settings_validate.rs`, `voxygen/src/settings/mod.rs`, `settings/graphics.rs`, `settings/interface.rs` | A bad value in `settings.ron` falls back to the default and is logged; the game still starts. |
| F | Crash log file and clean error screen | `common/src/engine/crash.rs`, `voxygen/src/panic_handler.rs` | A crash writes `logs/crash-<time>.log` and the error dialog names the file and tells the player what to do. |
| F | Key rebinding and controller support | `common/src/engine/input.rs` | Rebinding reports key conflicts, resets to defaults, and controller sticks get a deadzone, sensitivity and invert option. |
| F | UI scale setting | `common/src/engine/ui_scale.rs`, `voxygen/src/settings/interface.rs` | UI scale is clamped to 50 to 200 percent; a bad window-size value resets to the default. |
| F | Localization fallback and missing-key test | `common/src/engine/i18n.rs`, `common/tests/engine_i18n_keys.rs` | A missing text falls back to the base language, then English, never an empty label; a test fails on any needed or translated key that English lacks. |
| F | Frame time overlay and debug screen | `common/src/engine/frame_stats.rs` | Overlay text (ms, fps, worst frame) and five debug lines; the client debug screen (F3) already exists. |
| F | Headless benchmark | `common/tests/engine_frame_budget.rs` | Prints average frame time and fails if it is worse than 12 ms. |

## Wiring status and limits

- The GPU side of lighting, shadows, LOD, occlusion and the frame overlay is
  not drawn into the wgpu renderer here. The math and data are ready in
  `common/src/engine/`; the renderer still uses its own shaders and passes.
- The streamer and asset budget are not yet called by the client chunk loader.
- Save version migration is not yet wired into the server database save path.
- Reconnect is not yet wired into the client join screen.
- Mods can declare hooks and UI elements; the client Mods screen still shows
  only the old counts, and hooks are data for the server/client to call.
- The full workspace check is blocked by other chats' in-progress files
  (`server/src/kingdom.rs`, `server/src/events/kingdom.rs`,
  `common/src/bosses.rs`), which this chat does not own.

## Tests and measurements

Run:

- `cargo test -p veloren-common --lib engine::`
- `cargo test -p veloren-common --lib mods::`
- `cargo test -p veloren-common --test engine_frame_budget --test engine_i18n_keys -- --nocapture`

Results on 2026-12-31:

- `engine::` unit tests: 79 passed, 0 failed.
- `mods::` unit tests: 7 passed, 0 failed (3 of them are new for UI and hooks).
- Integration tests: 7 passed, 0 failed (2 frame benchmark, 5 localization).
- Engine frame benchmark: 60 frames, average 0.19 to 0.30 ms, p99 0.67 to
  6.23 ms against a 12.0 ms limit.
- Parallel chunk meshing gain (64 chunks, 16x16x16 each): 5.35x in a quiet
  run (4.24 ms sequential to 0.79 ms parallel). A second run during other
  chats' parallel Rust builds measured 0.93x because the machine was full;
  the test only checks that the output is identical and the call succeeds.
- `cargo check -p veloren-voxygen --no-default-features` failed with 96
  errors, all in other chats' in-progress files (`voxygen/src/hud/kingdom_panel.rs`
  and survival outcome handling). No error refers to a file changed here.

## Files changed by this chat

- `common/src/engine/` (new: 15 modules)
- `common/src/lib.rs` (`pub mod engine;`, already swept into an earlier commit)
- `common/src/mods.rs` (UI elements and hooks)
- `common/tests/engine_frame_budget.rs`, `common/tests/engine_i18n_keys.rs`
- `voxygen/src/settings/graphics.rs`, `settings/mod.rs`, `settings/interface.rs`
- `voxygen/src/audio/channel.rs`, `voxygen/src/panic_handler.rs`
- `docs/amalgam/ENGINE_UPGRADES.md`
