# Amalgam engine: platform audit and work list

Engine 0.1.6, branch `engine-night`.
This is the working list for PC, Android, iOS, Linux and other platforms. It lists every place the engine still touches the OS directly and says what is behind an interface and what is not. It also records device budgets, the graphics backend plan, and the build scripts.

**What this round did:** put the three worst direct OS touches behind one interface (clock, thread count, app data folders), each with a small backend module per OS; added the graphics backend plan per OS with a clear error when no backend is usable; added device budgets to the run log; wrote build scripts; wired the start-up preload and thread sizing into voxygen `main.rs`. No game content or gameplay changed.

**What has not run:** no window launch, no Android or iOS device, no Mac. Only the engine modules compile and pass tests on the Windows PC. Voxygen `main.rs` is wired but cannot be type-checked while the voxygen library has 35 errors in other chats' files (see section 5).

---

## 1. OS touch audit (file by file)

Status values:
- **Interface**: behind one engine interface or trait; platform detail in a backend module.
- **Direct**: the file calls the OS library directly.
- **Partial**: some calls go through an interface, some are direct.

### 1.1 Clock

| File | What it touches | Status |
|---|---|---|
| `common/src/engine/platform/mod.rs` + `desktop.rs`, `android.rs`, `ios.rs` | `now_ms` for log stamps behind `PlatformBackend` | **Interface** (new in 0.1.6) |
| `common/src/engine/startup.rs` | `std::time::Instant` for stage timing | Direct (generic std timer; same on all OS) |
| `common/src/engine/run_log.rs` | `SystemTime` for file names, clock from meta | Direct |
| `common/src/engine/frame_governor.rs`, `frame_stats.rs`, `stutter.rs` | frame times only, no clock calls | Interface (times passed in) |
| `common/src/clock.rs` | tick clock for game loop | Direct |

Work next: move startup, run log and clock to the `PlatformBackend` clock or a `Clock` interface.

### 1.2 Threads and cores

| File | What it touches | Status |
|---|---|---|
| `common/src/engine/platform/mod.rs` + backends | `available_parallelism` and `worker_threads` sizing behind `PlatformBackend` | **Interface** (new in 0.1.6) |
| `common/src/engine/startup_load.rs` | scoped threads via `std::thread::scope` | Direct (std threads; portable) |
| `common/src/engine/parallel.rs` | rayon thread pool for chunk meshing | Direct |
| `voxygen/src/main.rs` | tokio runtime threads; now sized with `platform::worker_threads(cores, 2, 8)` | **Partial** (sizing behind interface, runtime direct) |
| `server/src/*` | tokio and thread pools | Direct |
| `client/src/lib.rs`, `common/state` | rayon/slow job pool use | Direct |

Work next: run rayon pool sizing from the same budget and cap mobile thread counts.

### 1.3 Files and folders

| File | What it touches | Status |
|---|---|---|
| `common/src/engine/platform/mod.rs` + backends | `data_dir`, `cache_dir` for saves, config and caches | **Interface** (new in 0.1.6) |
| `common/src/engine/save_io.rs`, `save_version.rs` | `std::fs` on save and backup files | Direct |
| `common/src/engine/run_log.rs` | `std::fs` for run logs, rotation and prune | Direct |
| `common/src/engine/crash.rs` | `std::fs` for crash logs | Direct |
| `common/assets/src/fs.rs`, `walk.rs`, `plugin_cache.rs` | asset file reads and caches | Direct |
| `common/src/engine/startup_load.rs` | asset, locale, texture and sound file reads | Direct (std fs) |
| `voxygen/src/main.rs` | userdata, config, log folders; now also platform backend and device budget lines | **Partial** |
| `client/src/lib.rs` | lazy chunk cache in memory only | Interface |
| `server/src/terrain_persistence.rs` | manifest through `save_io::write_save_rotating` | **Interface** |

Work next: default the config and log folders to `PlatformBackend::data_dir` where the OS sandbox requires it (Android, iOS).

### 1.4 Window and input

| File | What it touches | Status |
|---|---|---|
| `voxygen/src/window.rs` | winit window, event loop, wgpu surface | Direct |
| `voxygen/src/main.rs` | window creation, CLI, panic hook | Direct |
| `voxygen/src/game_input.rs`, `key_state.rs` | keyboard, mouse, gamepad (gilrs) | Direct |
| `common/src/engine/input_devices.rs` | pad recognition (Xbox, PlayStation, generic), hot plug in and out, touch/controller switch rule | **Interface** (0.1.7, first half; platform event source not connected yet) |
| `voxygen/src/hud/*` | touch? none yet; mouse only | Direct |
| `common/src/engine/input.rs` | input mapping structs, no OS calls | Interface |

Work next: touch input and Android/iOS app lifecycle are not present. This is the largest port blocker and is not in this round.

### 1.5 Audio

| File | What it touches | Status |
|---|---|---|
| `voxygen/src/audio/mod.rs`, `channel.rs`, `ambience.rs`, `music.rs`, `sfx/` | cpal/rodio device and streams | Direct |
| `common/src/engine/audio.rs` | gain and pan math only | Interface |

Work next: audio device open and suspend/resume on mobile focus changes.

### 1.6 Network

| File | What it touches | Status |
|---|---|---|
| `common/src/engine/net.rs` | message limits and framing math only | Interface |
| `client/src/lib.rs`, `server/src/*` | tokio TCP over the network crate | Direct |
| `common/src/engine/net.rs` timeouts | timers | Interface |

Work next: none urgent for PC/Linux; mobile needs lifecycle-aware reconnect.

### 1.7 Graphics API

| File | What it touches | Status |
|---|---|---|
| `common/src/engine/render_backend.rs` | backend plan per OS and clear no-backend error | **Interface** (new in 0.1.6) |
| `voxygen/src/render/renderer/mod.rs` | wgpu instance and adapter request; backend bits now built from `render_backend::current_plan()` (0.1.7), `WGPU_BACKEND` still overrides | **Interface** for backend choice (0.1.7) |
| `voxygen/src/render/renderer/*` | wgpu pipelines, buffers, shaders (WGSL) | Direct |
| `voxygen/src/main.rs` | `ListWgpuBackends` CLI using wgpu `Backends::default()` | Direct |
| `voxygen/src/scene/terrain/mod.rs` | mesh queue uses engine `FrameGovernor` caps | **Interface** (mesh work) |

0.1.7: done. The renderer builds its wgpu backends from the engine plan and logs the clear "no usable graphics backend" message before returning `RenderError::CouldNotFindAdapter` when the plan has nothing compiled in.

### 1.8 Memory and CPU budgets

| File | What it touches | Status |
|---|---|---|
| `common/src/engine/memory.rs` | total RAM: Windows `GlobalMemoryStatusEx` (unsafe FFI), Linux `/proc/meminfo`, fallback none | **Direct** (per-OS code in one module) |
| `common/src/engine/memory_profile.rs` | memory setting from RAM and cache budgets | Interface |
| `common/src/engine/platform/mod.rs` | device class and budgets per class, thread sizing from cores | **Interface** (new in 0.1.6) |
| `common/src/engine/frame_governor.rs` | frame budget and detail levels | Interface |

Work next: add Android/iOS RAM query to the platform backend (currently falls back to `None`, which picks the low phone class on mobile).

---

## 2. Three OS touches moved behind one interface (0.1.6)

`common/src/engine/platform/mod.rs` defines `PlatformBackend`:

- `now_ms()` - clock for log stamps.
- `cores()` - logical cores for thread sizing.
- `data_dir(app)` and `cache_dir(app)` - writable folders.

Backends: `desktop.rs` (Windows, Linux, macOS through environment variables and std), `android.rs` (Android sandbox paths or `ANDROID_DATA_DIR` / `ANDROID_CACHE_DIR`), `ios.rs` (`IOS_HOME` or `Library/...` under home). All three compile on the Windows build PC and are tested headless. `current()` picks the backend for the OS this binary was built for.

Android and iOS backends use environment variables and default paths; the Java/JNI and Objective-C/Swift bridges that fill these variables are not written yet. This is stated so the doc does not claim a native mobile backend that does not exist.

## 3. Graphics backends (0.1.6)

`common/src/engine/render_backend.rs`:

| OS | Plan (tried in order) | Compiled in on that OS |
|---|---|---|
| Windows | Vulkan | Vulkan |
| Linux | Vulkan | Vulkan |
| macOS | Metal | Metal |
| iOS | Metal | Metal |
| Android | Vulkan, then OpenGL ES | Vulkan, OpenGL ES |
| Other OS | Vulkan, then OpenGL ES | Vulkan, OpenGL ES |

- `select(plan, available)` returns the first usable API, or `RenderBackendError` with the message: `no usable graphics backend: this device has none of <names>; update the graphics driver or use a device that supports one of these`.
- Compile-checked on this PC: the module and its logic tests (Windows target). Not compiled: wgpu Metal backend for macOS/iOS, Vulkan/GLES for Android (no Mac, no Android NDK or Rust Android targets on this PC). The voxygen renderer still uses wgpu `PRIMARY | SECONDARY`; wiring `render_backend::select` into it is the next step.

## 4. Device budgets (in code and in the run log)

| Device class | Frame target | Hard frame budget | Memory budget | Worker threads |
|---|---:|---:|---:|---|
| PC (`pc`) | 16.6 ms | 33.4 ms | 2048 MiB | cores - 1, clamp 1..12 (8 cores: 7) |
| High phone (`high_phone`) | 33.4 ms | 33.4 ms | 1024 MiB | cores - 1, clamp 1..6 (8 cores: 6) |
| 4 GB phone at 720p (`low_phone_4gb_720p`) | 33.4 ms | 33.4 ms | 512 MiB (cap; phone total target <= 2048 MiB) | cores - 1, clamp 1..4 (8 cores: 4) |

- Class: PC on desktop; on Android/iOS 6 GiB RAM or more is high phone, else low phone. `AMALGAM_DEVICE_CLASS` overrides (`pc`, `high_phone`, `low_phone_4gb_720p`).
- Worker threads always come from `available_parallelism` through `worker_threads(cores, reserve, cap)`; there is no fixed thread number. Tests check 1, 2, 4, 8 and 16 cores.
- The run log gets `platform backend: <name>`, the `device class ...` budget line and the `graphics backend plan: ...` line in voxygen `main.rs` and in the headless start-up test. Memory budgets (chunk cache, mesh queue, atlas) stay in `memory_profile.rs`.

## 5. Build scripts (0.1.6)

Scripts live in `scripts/platform/`. All are syntax-checked with `bash -n` on the Windows PC.

| Script | What it does | State |
|---|---|---|
| `build_windows.sh` | Release build on Windows MSVC host | Written and syntax-checked; build command is the normal `cargo build --release` |
| `build_linux.sh` | Native Linux build, or cross from Windows with `cargo-zigbuild` (zig) or `cross` (Docker) | Written and syntax-checked. Not run: this PC has no Linux cross tool; script stops with a clear message |
| `build_android.sh` | Android NDK flow with `cargo-ndk` and targets `aarch64-linux-android`, `armv7-linux-androideabi` | Written and syntax-checked. Not run: no NDK and no Android Rust targets on this PC |
| `build_macos.sh` | macOS build on a Mac host (or osxcross) | Written and syntax-checked. Not run: needs a Mac with Xcode |
| `build_ios.sh` | iOS device and simulator builds from a Mac | Written and syntax-checked. Not run. **The first real iOS build needs a Mac, Xcode, an Xcode app project, and an Apple Developer account for signing.** No iOS app project exists in this repo |

## 6. Voxygen start-up wiring (0.1.6)

`voxygen/src/main.rs` now:

- Creates the run log, then writes platform backend, device budget and graphics backend plan lines.
- Sizes the tokio worker threads from `platform::worker_threads(cores, 2, 8)` instead of `cores / 4`.
- Calls `startup_load::preload_for_startup(chosen_language, device_budget.worker_threads)` before i18n load, which reads the registry files on several threads and only the locale files for the chosen language, then logs their stage summaries in the run log.

Open gap: the voxygen asset registry itself still loads through `common::assets` as before. The preload warms the files through the new loaders; it does not replace the asset registry loader yet. The i18n crate still parses the chosen language files itself.

Type-check state: `cargo check --release -p veloren-voxygen` stops in the voxygen library with 35 errors in files owned by other chats (hud, figure, particle, simple and others). Because the library fails first, the `main.rs` binary is not type-checked. `rustfmt --check` can only confirm that the file parses.

Launch-to-menu stage times with a window: **not measured.** This project works batch/headless only and does not open a window on the PC. Headless stage times for registry, locale, texture, sound, save and first chunk batches are in `docs/amalgam/ENGINE_NIGHT.md` round 8.

## 7. Honest summary: measured, compiled, never run

- **Measured (headless CPU):** engine unit tests, including platform backends and render backend selection; headless start-up stage timings; run log lines with platform, budget and backend plan.
- **Compiled (Windows target, common crate):** `platform` module with all three backends, `render_backend`, `startup_load` preload helper, governor and stutter code. Server library check passes.
- **Written, syntax-checked only:** build scripts for Linux, Android, macOS and iOS; `voxygen/src/main.rs` changes (voxygen library blocked by other chats' errors).
- **Never run on a real device:** Android, iOS, macOS, Linux, Metal backend, OpenGL ES backend, Android/iOS platform backends, any window launch, any real gamepad.
