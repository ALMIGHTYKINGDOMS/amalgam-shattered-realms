# Amalgam: The Shattered Realms - Android port

**Started:** 2027-01-01
**Branch:** `android-port` (worktree off `voxygen-fix` at `a10bb14`)
**Goal:** run the existing Amalgam client on an Android phone as an APK, with no new game content.

This document records the stage plan, the survey of what blocks an Android build, the tool setup on the build machine, and the state of work after each round. It builds on [PLATFORM_PORT_PLAN.md](PLATFORM_PORT_PLAN.md), which has the wider PC/Android/iOS/web plan and effort estimates.

---

## 1. Stages

| Stage | Goal | Status |
|---|---|---|
| 1. Survey | Find what blocks an Android build; write this document | Done (this round) |
| 2. Cross-compile | Workspace compiles for `aarch64-linux-android` with the NDK; note each crate changed | Done for the Android feature set (this round); not linked into an APK yet |
| 3. Entry point and window | Android app glue (`android-activity` / NativeActivity), surface, lifecycle (pause/resume), first frame of the existing client | Not started |
| 4. Touch controls | On-screen stick and look, tap to mine/use, jump, inventory/menu buttons; map to existing `GameInput` so no keyboard is needed | Not started |
| 5. Assets | Load the 427 MB game assets from the APK or an extracted folder on first run; keep APK size in mind | Not started |
| 6. Audio and phone settings | Check `cpal`/`kira` on Android; safe defaults for memory, resolution and threads | Not started |
| 7. APK and download | Debug APK, then release APK, published on a simple Cloudflare Pages page like Ultron (pages.dev and GitHub Releases work on the phone) | Not started |
| 8. Report | Stage reached, APK path/size/sha256, branch and commits, what is untested on a phone | Not started |

---

## 2. Survey: what blocks an Android build today

Measured on the code at `a10bb14` (same tree as `voxygen-fix`). Each item has evidence in the tree.

### 2.1 Window and event loop (winit 0.30)

- `voxygen/src/window.rs`: `Window::new` calls `EventLoop::new()` and `event_loop.create_window(attributes)`, then stores `Arc<winit::window::Window>`. `voxygen/src/run.rs` runs the old closure loop `event_loop.run(|event, event_loop| ...)`, marked deprecated.
- Android needs winit's `ApplicationHandler` path, an `AndroidApp` handle, and lifecycle callbacks (`Resumed`, `Suspended`, `Destroyed`). The current loop has no place for these.
- The `winit` dependency did not enable `android-native-activity` (winit 0.30 fails to compile for Android without one of `android-native-activity` / `android-game-activity`).
- The Wayland window attribute was applied to every target except Windows and macOS (`#[cfg(not(any(target_os = "windows", target_os = "macos")))]`), so it also ran on Android. Now gated to Linux.
- Window size, fullscreen, cursor grab, cursor position and clipboard are desktop concepts. On Android the surface size comes from the activity and can change on rotation. Fullscreen toggle and cursor lock must be disabled or ignored on Android.

### 2.2 Graphics backend (wgpu 27)

- `voxygen/src/render/renderer/mod.rs` picks the backend from `WGPU_BACKEND` (or `PRIMARY | SECONDARY`). On Android that gives wgpu's Vulkan backend, and GLES is available through wgpu's GL backend on ES 3.0+ devices. Both need device testing.
- `Renderer::new` requests `DEPTH_CLIP_CONTROL`, `ADDRESS_MODE_CLAMP_TO_BORDER` and `PUSH_CONSTANTS`. Those are normal on Vulkan, but `PUSH_CONSTANTS` and `ADDRESS_MODE_CLAMP_TO_BORDER` are not available on the GLES backend. A GLES fallback needs a feature downgrade path or those pipelines gated.
- Surface creation takes `Arc<winit::window::Window>`. On Android the window only exists while the activity is resumed; the renderer/surface must be dropped on suspend and recreated on resume. Today `Renderer` owns a `wgpu::Surface<'static>` for the life of the process.
- Shaders are GLSL compiled to SPIR-V at runtime by `shaderc` (native C++ library). See 2.3.
- Preset graphics settings exist (`GraphicsSettings::into_minimal`, `into_low`) and can be used for phone defaults in stage 6. `max_fps` defaults to 60, `terrain_view_distance` 12, upscale factor is per preset.

### 2.3 Runtime shader compiler (shaderc)

- `voxygen/Cargo.toml` had `shaderc = "0.10"` and the default Windows build links a native `shaderc_combined.lib`. There is no practical Android build of that library in this project (it needs CMake/Ninja and the C++ toolchain for the target, and the crate's build-from-source path is fragile).
- `voxygen/src/render/renderer/pipeline_creation.rs` already has two compilers: `ShaderCCompiler` (shaderc, GLSL to SPIR-V) and `WgpuCompiler` (wgpu/naga GLSL front end), selected by the experimental `enable_naga` shader flag.
- Port change this round: `shaderc` is now a non-Android dependency, `ShaderCCompiler` is gated off on Android, and Android always selects `WgpuCompiler`. This is enough for Android to compile; whether every shader translates cleanly through naga on Vulkan and GLES is a stage 3/7 device question. Long term, precompiling shaders at build time (P1 in the platform plan) is still the right fix for startup time and APK size.

### 2.4 Input

- Keyboard, mouse and gamepad are mapped to `GameInput` in `voxygen/src/window.rs` (`handle_window_event`, `handle_device_event`, `map_input`). The UI (conrod and iced layers) receives some `WindowEvent::Touch` via `ui/event.rs` and `ui/ice/winit.rs`, so menus may react to taps, but there is no gameplay touch path.
- Nothing maps touch to movement, camera look, attack, mine, jump, roll, interact, hotbar or chat. This is stage 4 (new input mapping, not new game content).
- `gilrs` 0.11 is created in `Window::new` with a fallback to "no controller" when the platform is unsupported. On Android it either uses the Android gamepad path or falls back; it does not replace touch.
- Soft keyboard (IME) for login/chat is not wired.

### 2.5 Audio

- `voxygen/src/audio/mod.rs` uses `kira` 0.12 with `cpal` 0.18 (`cpal` has an Android backend using AAudio/JNI in 0.18). `AudioFrontend::new` already falls back to no audio if the manager cannot be created, and `AudioOutput::Off` exists.
- Untested on Android. Phone audio focus / interruptions (calls, app switch) are not handled. Verify in stage 6.

### 2.6 Asset loading from the APK

- `common/assets/src/lib.rs` (`ASSETS_PATH`) finds `assets/` by: `VELOREN_ASSETS`, the executable folder, repository root (searching for `.git`), and Linux system paths. On Android there is no `.git`, the executable is inside the APK (not a normal path), and assets are not in the filesystem unless extracted.
- `common/assets/src/fs.rs` wraps the `assets_manager` filesystem source and requires `common/canary.canary` on disk. Reload watching (`configure_hot_reloading`) uses a filesystem watcher; on Android builds we compile without `hot-reloading`.
- `assets/` is 427 MB on disk. It cannot ship raw in an APK. Stage 5 must extract assets from the APK (asset pack / `AssetManager` copy on first run) to app-private storage, or compress/trim them, and point `VELOREN_ASSETS` (or a new platform path) there before the asset cache first loads.
- `common/assets/src/fs.rs` reads the canary file directly from `ASSETS_PATH`; the extracted folder must keep the same layout.

### 2.7 File paths (saves, config, logs, screenshots)

- `common/base/src/userdata_dir.rs`: first `AMALGAM_USERDATA`, then compile-time `AMALGAM_USERDATA_STRATEGY=system` (uses `directories-next`), else `<exe dir>/userdata` or the workspace `userdata`. On Android the executable folder is not writable and `current_exe` is meaningless inside the APK. Android needs the app-private files dir (from the Android app / `ndk-context` or set `AMALGAM_USERDATA` early in the Android entry point).
- `voxygen/src/main.rs`: logs go to `<userdata>/amalgam/logs` (or `AMALGAM_LOGS`); config and settings to `<userdata>/amalgam`. That is compatible with an app-private dir once `userdata_dir()` returns it.
- `voxygen/src/settings/mod.rs` uses `directories_next::UserDirs::new().expect(...)` for the screenshot folder default. This panics if the platform has no home/picture dir. Must fall back to the config dir on Android.
- `voxygen/src/panic_handler.rs` uses `native-dialog` to show a crash box when the `native-dialog` feature is on. The Android build must not enable that feature; crash logs already go to the log folder.
- `directories-next` is still a dependency of `voxygen` and `common-base`; confirm it compiles for Android (it did in `cargo check`) and that its paths are not used on Android.

### 2.8 Threads, memory and singleplayer

- `voxygen/src/main.rs`: tokio worker threads = `(num_cpus::get() / 4).max(MIN_RECOMMENDED_TOKIO_THREADS)`, and the runtime is `multi_thread`.
- `voxygen/src/scene/terrain/mod.rs`: meshing uses `num_cpus::get()` and a background `std::thread::spawn`; `pipeline_creation.rs` builds rayon pools sized to the CPU count (1 thread for GL). Rayon's global pool is also used widely through `common`.
- `pipeline_creation.rs` compiles pipelines in background threads sharing the `wgpu::Device`. That is normal on Vulkan; phone core counts and thermals still need caps (stage 6).
- `singleplayer` embeds the full server (`veloren-server`) in the client. It compiles for Android in this cross-check; running a full local world on a phone needs thread/memory limits and pause on suspend.

### 2.9 Desktop-only crates and features

- Default voxygen features: `singleplayer`, `native-dialog`, `plugins` (wasmtime), `discord` (`discord-sdk`, Windows/macOS native), `simd`, `hot-reloading` (dylib), `egui-ui`. On Android use a reduced feature set: `--no-default-features --features singleplayer,simd` for now. `native-dialog`, `discord`, `hot-reloading` and `plugins` must stay off on Android.
- `mumble-link` (positional audio link, non-macOS) is now gated off on Android in `session/mod.rs` and `voxygen/Cargo.toml`.
- `voxygen-credentialstore` already uses its fake backend on non-Linux targets, so Android gets the non-secure fallback until a real Android store is added.
- `window_clipboard` 0.5 depends on wayland/x11 only on desktop unix and has a non-unix fallback; `iced_native` and conrod are compiled and checked.
- `server-cli` pulls `crossterm`, `ratatui`, `signal-hook`; `services/amalgam-auth` pulls `rusqlite` (bundled C). These are workspace members and are checked in the workspace cross-check.

### 2.10 Network defaults

- `common/src/brand.rs`: default auth server is `http://localhost:8081` and game server `localhost:14004`. On a phone those point at the phone itself. Android 9+ blocks cleartext HTTP by default. A real HTTPS auth server and server address are needed later (stage 6/7), or a dev-only network security config.

---

## 3. Build machine setup (2027-01-01)

What was found and installed (all without admin popups):

- **Rust**: toolchain `nightly-2026-06-13` (pinned by `rust-toolchain`) and stable 1.95 were installed in `~/.rustup/toolchains`, but `~/.cargo/bin` only had `rustup.exe` (no cargo shim) and `~/.cargo/bin` was not on `PATH`. The toolchain `bin` folders and `~/.cargo/bin` are added to `PATH` in the build commands.
- **Rust target**: installed `aarch64-linux-android` for `nightly-2026-06-13` with `rustup target add`.
- **cargo-ndk**: installed `cargo-ndk 4.1.2` with `cargo install cargo-ndk --locked` into `~/.cargo/bin`.
- **Android SDK**: exists at `C:\Users\David\AppData\Local\Android\Sdk` with platforms 34, 35, 36, 37.0, build-tools 34.0.0 and 36.0.0, platform-tools, cmdline-tools, accepted licenses. **No NDK** was installed before.
- **NDK**: installed `ndk;29.0.14206865` (r29) with `sdkmanager` to `Sdk/ndk/29.0.14206865`. r29 is newer than the r28 minimum for 16 KB page alignment.
- **Java**: Temurin JDK 17 and JDK 25 are on `PATH`; used JDK 17 as `JAVA_HOME` for `sdkmanager`.
- **Not installed / not available**: Gradle (can be added later with a wrapper), a connected phone, an emulator image (the SDK has the emulator but no running AVD), Apple tools (not needed for Android).

Reproduce the Android check:

```bash
export ANDROID_HOME="C:/Users/David/AppData/Local/Android/Sdk"
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/29.0.14206865"
export PATH="$HOME/.cargo/bin:$HOME/.rustup/toolchains/nightly-2026-06-13-x86_64-pc-windows-msvc/bin:$PATH"
cd <worktree>
cargo ndk -t arm64-v8a check -p veloren-voxygen --bin amalgam \
  --no-default-features --features singleplayer,simd
```

---

## 4. Changes made (stage 2, this round)

All in the `android-port` worktree only. No desktop behavior changes (the new cfgs are Android-only or desktop-target-only):

- `voxygen/Cargo.toml`:
  - `winit` feature `android-native-activity` enabled (required to compile for Android; harmless on desktop).
  - `shaderc` moved to `[target.'cfg(not(target_os = "android"))'.dependencies]`.
  - `mumble-link` moved to `not(any(macos, android))`.
- `voxygen/src/render/renderer/compiler.rs`: `ShaderCCompiler` and its `shaderc::ShaderKind` conversion gated off on Android.
- `voxygen/src/render/renderer/pipeline_creation.rs`: Android always selects `WgpuCompiler`; desktop keeps the `enable_naga` switch and `ShaderCCompiler` default.
- `voxygen/src/render/error.rs`: `shaderc` error variants and conversions gated off on Android.
- `voxygen/egui/Cargo.toml`: `winit` feature `android-native-activity` also enabled here so the crate checks on its own.
- `voxygen/src/session/mod.rs`: mumble positional-audio link gated off on Android.
- `voxygen/src/window.rs`: Wayland window attribute gated to Linux (was every non-Windows/macOS target).
- `voxygen/build.rs`: Windows resource embedding now checks `CARGO_CFG_TARGET_OS` at run time. Before this, cross-compiling from a Windows host ran `winres` for Android and failed (build scripts are compiled for the host, so `#[cfg(windows)]` was true).
- `docs/amalgam/ANDROID_PORT.md`: this document.

### 4.1 Cross-check results (2027-01-01)

- `cargo ndk -t arm64-v8a check -p veloren-voxygen --bin amalgam --no-default-features --features singleplayer,simd` -> **exit 0** (client lib and `amalgam` binary, with the embedded server for singleplayer).
- `cargo ndk -t arm64-v8a check --workspace --exclude veloren-voxygen --exclude veloren-server` -> **exit 0** (all other workspace members including client, rtsim, world, server agent, server-cli, auth service, `voxygen/egui`, `voxygen/anim`; `veloren-server` is also checked as the server-cli dependency).
- Notes:
  - `ring` C/assembly build failed at first with `clang: error: unable to make temporary file: Permission denied`, because Git Bash sets `TEMP=/tmp` and the NDK's Windows `clang.exe` cannot use that path. Setting `TEMP` and `TMP` to a real Windows folder before the command fixes it; add this to the build script.
  - `cargo check --workspace --no-default-features` fails in `veloren-server` with `ocean_cities` / `fishing_villages` missing from `test_world::World`: this is a pre-existing feature-gating bug when `server/worldgen` is off, not an Android error. Android keeps `singleplayer` (which enables `server/worldgen`).
  - Checking the whole workspace with default desktop features is not the Android profile: `discord`, `native-dialog`, `plugins` (wasmtime) and `hot-reloading` stay off on Android for now. A feature-unification quirk also appears when `veloren-voxygen` is excluded while `server`'s default `plugins` feature is on (`client` is built with `common-state/plugins` but without its own `plugins` feature -> missing 5th argument in `client/src/lib.rs`); including or excluding both consistently avoids it. Add a proper `mobile` feature profile in stage 3.
  - Only `cargo check` was run for Android. No Android binary has been linked, packaged or run, and nothing was tested on a phone.

---

## 5. What is next

1. Finish stage 2: fix the remaining cross-compile errors until the client binary (and as much of the workspace as makes sense) checks for `aarch64-linux-android`; commit and push.
2. Stage 3: create a minimal Android Gradle project (NativeActivity, app id `com.amalgam.shatteredrealms`, Amalgam icon/name) with a small Rust glue crate using `ndk`/`android-activity`, set `AMALGAM_USERDATA` to the app files dir, move the winit loop to `ApplicationHandler`, and get the main menu frame on the phone/emulator.
3. Stage 4: touch controls, stage 5: assets from the APK, stage 6: audio/phone defaults, stage 7: debug APK then release APK and a download page.

**Needs from David:** a phone test path (install APK from browser, send back log/crash folder from `Android/data/.../files` or wherever logs land), and later HTTPS endpoints for auth and game server. No answer is needed to continue stage 2/3.
