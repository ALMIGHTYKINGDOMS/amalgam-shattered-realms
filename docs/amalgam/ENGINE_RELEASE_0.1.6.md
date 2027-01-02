# Amalgam engine 0.1.6 release notes

Engine 0.1.6 is platform work: one interface for the clock, thread count and app data folders with a backend module per OS; a graphics backend plan per OS with a clear error when no backend is usable; device class budgets in code and in the run log; cross-platform build scripts; start-up preload and thread sizing wired into voxygen `main.rs`. Engine only: no new content, no gameplay change.

## Huge updates

- New platform interface `common/src/engine/platform/mod.rs`: trait `PlatformBackend` with `now_ms`, `cores`, `data_dir` and `cache_dir`. The rest of the engine can talk to this trait instead of calling the OS directly.
- Small backend module per OS: `platform/desktop.rs` (Windows, Linux, macOS), `platform/android.rs` (Android sandbox paths and env overrides), `platform/ios.rs` (app container home and Library folders). All three compile and are tested on the Windows PC.
- `platform::current()` picks the backend for the OS the binary is built for. `platform::backend_for(name)` allows tests to use every backend on any host.
- New device classes and budgets: PC, high phone, and 4 GB phone at 720p, each with a frame time target, hard frame budget, memory budget and worker thread count.
- Worker threads are sized from the device core count through `platform::worker_threads(cores, reserve, cap)`. There is no fixed thread number: 8 cores gives 7 workers on PC, 6 on a high phone, 4 on a low phone.
- New graphics backend plan `common/src/engine/render_backend.rs`: Vulkan on Windows and Linux, Metal on macOS and iOS, Vulkan then OpenGL ES on Android, Vulkan then OpenGL ES on other OSes.
- `render_backend::select` returns the first usable API or `RenderBackendError` with the clear message "no usable graphics backend: this device has none of ...; update the graphics driver or use a device that supports one of these".
- `render_backend::compiled_in` records which APIs are compiled into a build for each OS, so the plan in the docs and the code stay in step.
- New audit document `docs/amalgam/ENGINE_PLATFORMS.md`: every direct OS touch listed file by file (clock, threads, files, window and input, audio, network, graphics, memory) with status Interface, Partial or Direct, as the work list for the next rounds.
- Voxygen `main.rs` now calls the new platform interface for cores and device budget, logs platform backend, device budget and graphics backend plan lines to the run log, sizes the tokio worker threads from the core count via `platform::worker_threads`, and calls `startup_load::preload_for_startup` for the parallel registry file load and the chosen-language locale files.
- New `startup_load::startup_asset_root` and `preload_for_startup`: read the registry files on several threads and only the chosen language locale files, return both stage loads for the run log, and return `None` when the assets folder is missing so start-up still works as before.
- Headless start-up run log now also records `platform backend`, the device class budget line with frame and memory budgets and worker thread count, and the graphics backend plan for the build OS.
- Build scripts in `scripts/platform/`: `build_windows.sh`, `build_linux.sh` (native or cross with cargo-zigbuild or cross), `build_android.sh` (NDK flow with cargo-ndk, arm64 and armv7), `build_macos.sh`, `build_ios.sh`. All syntax-checked with `bash -n`; none claims a build that was not done.
- iOS build script and platform doc state plainly that the first real iOS build needs a Mac with Xcode, an app project and an Apple account for signing, and that no iOS app project exists yet.

## Small improvements

- `DeviceClass` enum: `Pc`, `HighPhone`, `LowPhone4Gb720p`.
- `DeviceClass::detect` takes total RAM, mobile flag and optional override name; 6 GiB or more on a phone is high phone, less or unknown is the 4 GB phone class.
- `DeviceClass::detect_default` reads `AMALGAM_DEVICE_CLASS`, total RAM and the target OS.
- Override names accepted: `pc` or `desktop`, `high_phone` or `high`, `low_phone_4gb_720p` or `low`.
- `DeviceClass::name` gives the short class names used in the docs and run log.
- `DeviceBudget` struct holds class, frame target, hard frame budget, memory budget, worker threads and core count.
- `DeviceBudget::summary` writes one line: `device class <name>: frame target <ms> ms, hard budget <ms> ms, memory budget <mib> MiB, worker threads <n> (<cores> cores)`.
- `budget_for` uses 16.6 ms target and 33.4 ms hard budget for PC, 33.4 ms for phones, and 2048 / 1024 / 512 MiB memory budgets for PC / high phone / low phone.
- `worker_threads` keeps one core for the main loop and OS (`cores - 1`) and clamps to a class cap, with at least 1 thread even on a 1-core device.
- Desktop data folder: `AMALGAM_DATA_DIR`, else `APPDATA` on Windows, `~/Library/Application Support` on macOS, `~/.local/share` on Linux, else `.amalgam`.
- Desktop cache folder: `AMALGAM_CACHE_DIR`, else `LOCALAPPDATA` on Windows, `~/Library/Caches` on macOS, `XDG_CACHE_HOME` or `~/.cache` on Linux, else `.amalgam-cache`.
- Android backend defaults to `/data/user/0/com.amalgam.shatteredrealms/files` and `.../cache`, with `ANDROID_DATA_DIR` and `ANDROID_CACHE_DIR` overrides.
- iOS backend uses `IOS_HOME` (or the current folder) with `Library/Application Support/<app>` and `Library/Caches/<app>`.
- Android and iOS backends use only the standard library; JNI and Objective-C bridges to fill the env values are listed as open work in the platform doc.
- `PlatformBackend::now_ms` returns milliseconds since the Unix epoch and 0 if the clock is before the epoch.
- Every backend clamps core count to at least 1 and uses `std::thread::available_parallelism`.
- `platform::is_mobile_target()` reports whether the build target is Android or iOS.
- `render_backend::GraphicsApi` has `Vulkan`, `Metal` and `OpenGlEs`, each with a `name` for errors and logs.
- `default_plan` maps `windows` and `linux` to Vulkan, `macos` and `ios` to Metal, `android` to Vulkan then OpenGL ES, and unknown OS names to Vulkan then OpenGL ES.
- `current_plan` uses `std::env::consts::OS`, so the plan matches the binary's target OS.
- `RenderBackendError` keeps the list of tried APIs and formats them in the message; it implements `std::error::Error`.
- `compiled_in` says Vulkan on Windows, Linux, Android and BSDs; Metal on macOS and iOS; OpenGL ES on Android, Linux, Windows, macOS and iOS.
- Empty plans also return a clear error instead of panicking.
- Platform tests cover all three device classes, budget ordering, thread sizing for 0, 1, 2, 4, 8 and 16 cores, and that PC 4-core and 8-core budgets differ.
- Platform tests use every backend through `backend_for` on any host and check name, clock, cores, data folder, cache folder and that data and cache differ.
- Platform test checks the selected backend name matches the build OS and that `is_mobile_target` matches the target cfg.
- Render backend tests cover the plan for each OS, Android fallback from Vulkan to OpenGL ES, Apple picking Metal, no usable backend error text for Android and macOS, empty plan error, and `compiled_in` matching each plan.
- Headless start-up test asserts the log has `platform backend: `, `device class `, `worker threads `, `memory budget ` and `graphics backend plan: ` lines, and prints them.
- The headless start-up log lines are written before any stage timing, so a complete stage report always carries the platform and budget it ran on.
- Voxygen tokio runtime worker threads use `worker_threads(cores, 2, 8)` with the minimum recommended thread floor kept.
- Voxygen `main.rs` logs the platform lines right after the memory setting line, before settings load.
- Voxygen `main.rs` runs the preload step as a timed startup step `i18n files (parallel preload)` and logs both stage summaries to the run log.
- `preload_for_startup` finds assets through `AMALGAM_ASSETS`, `assets` or `../assets`, checking for `common/items`.
- `preload_for_startup` reads locale files only for the chosen language folder under `voxygen/i18n`.
- `preload_for_startup` returns `None` when the assets folder is absent; it never stops the game.
- `build_windows.sh` warns when the host is not Windows MSVC but runs the normal release build command.
- `build_linux.sh` first tries a native build when the host matches the target, then `cargo-zigbuild`, then `cross`, and stops with install hints for both tools plus needed system libraries (ALSA, udev, X11/Wayland) when none is present.
- `build_linux.sh` installs the Rust target with rustup when it is missing, and `TARGET` can be overridden from the environment.
- `build_android.sh` requires `ANDROID_NDK_HOME` or `ANDROID_NDK_ROOT`, requires `cargo-ndk`, installs both phone Rust targets when missing, and builds arm64-v8a and armeabi-v7a into `target/android`.
- `build_android.sh` says the Gradle packaging project is not in the repo yet.
- `build_macos.sh` target is Apple silicon on an Apple silicon host and Intel on an Intel host; it stops on non-Mac hosts without an osxcross toolchain.
- `build_macos.sh` says the `.app` bundle and codesigning are the next step and not in the repo yet.
- `build_ios.sh` stops with a clear message on non-Mac hosts, requires `xcodebuild`, installs device and simulator Rust targets, and builds both.
- `build_ios.sh` lists the remaining iOS steps: Xcode app project, Info.plist, bundled assets, signing with an Apple Developer team.
- All build scripts change to the repo root from their own folder, so they work from any current folder.
- All build scripts use `set -euo pipefail`, so a failed step stops the script.
- Engine tests include new platform and render backend tests in `common/lib engine::`.
- No game content, map, item, recipe or locale files were changed in this round.
- No voxygen files owned by other chats were changed in this round.
- Version line reports 0.1.6 in brand and in the run log header.
- Platform doc includes the three-class budget table matching `budget_for` values and thread formulas.
- Platform doc lists what is measured, what is only compiled, and what no one has run on a real device.
- Platform doc states that launch-to-menu with a window is not measured because work is batch/headless only.
- Platform doc records the open gap: voxygen asset registry still loads through `common::assets`; the preload warms files through the new loaders only.
- Platform doc records that the renderer still uses wgpu `PRIMARY | SECONDARY` and the next step is calling `render_backend::select` in adapter setup.
- Platform doc records that Android and iOS RAM queries are not in `memory.rs` yet, so mobile picks the low phone class when RAM is unknown.
- Platform doc records touch input and mobile app lifecycle as the largest open port blocker.

## Check results

- Engine tests, headless start-up test, release notes test and cargo checks: see `docs/amalgam/ENGINE_NIGHT.md` round 8.
