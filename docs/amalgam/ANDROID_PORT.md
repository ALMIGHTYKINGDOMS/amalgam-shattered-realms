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
| 3. Entry point and window | Android app glue (`android-activity` / NativeActivity), surface, lifecycle (pause/resume), first frame of the existing client | APK builds with Gradle; Rust entry, lifecycle, paths, asset archive and Vulkan/GLES fallback are in. Not run on a phone yet |
| 4. Touch controls | On-screen stick and look, tap to mine/use, jump, inventory/menu buttons; map to existing `GameInput` so no keyboard is needed | Stick, look drag, attack/jump/use, hotbar and menu buttons, tap for UI; not run on a phone yet |
| 5. Assets | Load the 427 MB game assets from the APK or an extracted folder on first run; keep APK size in mind | First-run extraction from `assets.zip` inside the APK done; release APK 515 MB, no download-on-first-run yet |
| 6. Audio and phone settings | Check `cpal`/`kira` on Android; safe defaults for memory, resolution and threads | Mute on focus loss/occlusion/suspend and restore on resume coded; audio untested on a phone |
| 7. APK and download | Debug APK, then release APK, published on a simple Cloudflare Pages page like Ultron (pages.dev and GitHub Releases work on the phone) | Signed release APK builds locally (stripped library); no download page yet |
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

## 5. Stage 3: entry point, lifecycle, paths, assets and graphics fallback

All changes are in the `android-port` worktree. Desktop startup was moved without changing its behavior; the desktop checks below pass.

### 5.1 App entry and window lifecycle

- New `voxygen/src/app.rs`: holds the startup code that was in `voxygen/src/main.rs`. `run_desktop()` parses CLI args, handles `ListWgpuBackends`/`ListWgpuDevices`, creates the winit `EventLoop` and calls `prepare_and_run`. On Android `android_entry(app)` builds the `EventLoop` with `EventLoopBuilderExtAndroid::with_android_app(app)` and calls the same `prepare_and_run`.
- `voxygen/src/main.rs` is now a thin wrapper that calls `veloren_voxygen::app::run_desktop()` (plus the allocator setup).
- `voxygen/src/run.rs` now uses `winit::application::ApplicationHandler` instead of the deprecated closure loop:
  - `resumed` sets `ControlFlow::Poll` and creates `Window`, renderer, `GlobalState` and the main menu state.
  - `suspended` (Android) saves settings and profile and drops the play states, `GlobalState`, window and wgpu surface before the callback returns, as winit requires.
  - The next `resumed` creates them again from disk (the client returns to the main menu after a pause; keeping the world alive across pause is later work).
  - `window_event` and `device_event` forward UI/egui/input events and focus volume changes. `about_to_wait` keeps the old `polled_twice` workaround and runs the old tick/render/clock/maintain logic.
  - `exiting` saves settings and profile.
- `voxygen/src/window.rs`: `Window::new` takes `&ActiveEventLoop` and uses `event_loop.create_window(...)`; the fullscreen toggle is Android-gated off.
- `voxygen/src/ui/event.rs`: added `Event::try_from_window_event` so `WindowEvent` can go straight to conrod.

### 5.2 Paths on Android

- `common/base/src/userdata_dir.rs`: added `set_userdata_dir(PathBuf)` with a `OnceLock` override, checked after the environment variables and before the desktop path search; re-exported from `common_base`.
- `common/assets/src/lib.rs`: added `set_assets_path(PathBuf)`; `ASSETS_PATH` returns this folder when it exists.
- `voxygen/src/settings/mod.rs`: screenshot default no longer panics when there is no home/picture dir. Android uses `<userdata>/screenshots`; desktop keeps the Pictures folder, then the executable folder, then `<userdata>/screenshots`.

### 5.3 Rust glue and assets from the APK

- New workspace member `voxygen/android/glue` (package `amalgam-android`, library name `amalgam`, `cdylib`). It exports `#[unsafe(no_mangle)] extern "Rust" fn android_main(app: AndroidApp)`.
- Startup order in `android_main`: create `files/` in the app-private data dir, append progress to `files/amalgam-boot.log` (also printed to logcat as `[amalgam] ...`), set userdata to `files/userdata`, open `assets.zip` from the APK `AssetManager`, extract it to `files/assets` on first run (or when the archive length changed), set the assets path, then call `veloren_voxygen::app::android_entry(app)` inside `catch_unwind`.
- The zip extractor is small and self-contained (`flate2` deflate/stored only, no new zip crate); it reads the central directory through `Asset::read/seek`, rejects absolute/`..` paths, and writes a `.assets_extracted` marker with the archive length.
- `voxygen/android/`: Gradle project with `settings.gradle`, `build.gradle` (AGP 9.1.1), `gradle.properties`, and `app/` with `AndroidManifest.xml` (package `com.amalgam.shatteredrealms`, `minSdk 26`, `targetSdk`/`compileSdk 36`, `android.app.NativeActivity`, `lib_name=amalgam`, sensor landscape, no Java code), launcher icon from `brand/icon/amalgam-icon-256.png`, and `app/build.gradle`:
  - `packAssets` (`Zip` task) packs `assets/` minus `test/**` into `build/generated/assets/assets.zip`; `preBuild` and asset merge/package tasks depend on it.
  - `noCompress += ['zip']` keeps `assets.zip` stored in the APK so `AssetManager` can read it as a file.
  - `jniLibs` comes from `app/src/main/jniLibs/arm64-v8a/libamalgam.so` (gitignored, built by `cargo ndk`).
- `voxygen/android/.gitignore` ignores `build/`, `.gradle/`, `jniLibs/`, generated assets and `local.properties`.

### 5.4 Graphics: Vulkan first, GLES fallback

- `voxygen/src/render/renderer/mod.rs`:
  - Default backends on Android are `VULKAN | GL` (unless `WGPU_BACKEND` is set).
  - Adapter choice on Android (when `WGPU_ADAPTER`/`WGPU_BACKEND` are unset) tries a surface-supported Vulkan adapter first, then a surface-supported GL adapter, then wgpu's default `request_adapter`.
  - Requested device features are intersected with `adapter.features()`, so missing depth-clip-control, clamp-to-border, push-constants or polygon-line do not fail device creation. `max_push_constant_size` is 0 when push constants are absent.
  - Added `Renderer::supports_clamp_to_border()`.
- `voxygen/src/render/pipelines/{debug,rain_occlusion,shadow}.rs`: `unclipped_depth` is true only when `DEPTH_CLIP_CONTROL` is available.
- `voxygen/src/render/pipelines/lod_terrain.rs`: weather sampler falls back from `ClampToBorder` to `ClampToEdge` when clamp-to-border is unavailable.
- GLES has not been run on a device; this is the fallback code path.

### 5.5 Commands (fresh shell, from workspace root)

```bash
# Tool paths used
export PATH="/c/Users/David/.cargo/bin:/c/Users/David/.rustup/toolchains/nightly-2026-06-13-x86_64-pc-windows-msvc/bin:$PATH"
export TEMP='C:/Users/David/Downloads/veloren-master/.android-tmp'
export TMP="$TEMP"
mkdir -p .android-tmp
export ANDROID_HOME='/c/Users/David/AppData/Local/Android/Sdk'
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/29.0.14206865"
export JAVA_HOME='/c/Program Files/Android/Android Studio/jbr'
GRADLE='/c/Users/David/.gradle/wrapper/dists/gradle-9.8.0-bin/3m7h6ceboy5k31n8kzwzuxssm/gradle-9.8.0/bin/gradle.bat'

# 1. Android cross-check
cd .android-wt
CARGO_TARGET_DIR='/c/Users/David/Downloads/veloren-master/.android-target' \
  cargo ndk -t arm64-v8a -P 26 check -p amalgam-android

# 2. Build the native library into jniLibs (API 26 for AAudio)
CARGO_TARGET_DIR='/c/Users/David/Downloads/veloren-master/.android-target' \
  cargo ndk -t arm64-v8a -P 26 -o voxygen/android/app/src/main/jniLibs \
  build -p amalgam-android

# 3. Build the APK
cd voxygen/android
"$GRADLE" --no-daemon assembleDebug

# 4. Inspect the APK
cd app/build/outputs/apk/debug
/c/Users/David/AppData/Local/Android/Sdk/build-tools/36.0.0/aapt2.exe dump badging app-debug.apk
unzip -l app-debug.apk | grep -E 'lib/arm64-v8a|assets/assets.zip'
unzip -v app-debug.apk | grep -E 'libamalgam|assets.zip'
sha256sum app-debug.apk

# 5. Desktop checks (worktree target dir; SHADERC_LIB_DIR points at shaderc_combined.lib)
export SHADERC_LIB_DIR='C:\Users\David\.local\shaderc'
cd <worktree>
cargo check -p veloren-voxygen --bin amalgam --no-default-features --features singleplayer,simd
CARGO_TARGET_DIR='C:/Users/David/Downloads/veloren-master/.desktop-release-target' \
  cargo check --release -p veloren-voxygen --bin amalgam
```

Gradle is not on `PATH`; the cached Gradle 9.8.0 distribution above is used with the Android Studio JBR (Java 25). The `-P 26` flag is needed: cargo-ndk defaults to API 21, where the linker cannot find `-laaudio` used by `cpal` 0.18.

### 5.6 Results (2027-01-01)

- `cargo ndk -t arm64-v8a check -p amalgam-android` -> **exit 0**.
- `cargo ndk ... build -p amalgam-android` -> **exit 0**, `libamalgam.so` 181,505,768 bytes, ELF64 AArch64, exports `ANativeActivity_onCreate` and `android_main`.
- `gradle --no-daemon assembleDebug` -> **BUILD SUCCESSFUL**, APK: `voxygen/android/app/build/outputs/apk/debug/app-debug.apk`.
  - Size 624 MB (654,xxx,xxx bytes on disk), sha256 `2a520eb037a5241f3eb4ce93d9f3fa314976b8e02a4fcbf6d7c7ddc06fe7aa7a`.
  - `aapt2 dump badging`: package `com.amalgam.shatteredrealms`, versionName `0.1.0-stage3`, minSdk 26, targetSdk 36, launchable activity `android.app.NativeActivity`, icon present.
  - `unzip -l`: `lib/arm64-v8a/libamalgam.so` (181,505,768 bytes, stored) and `assets/assets.zip` (471,692,349 bytes, stored) are inside the APK.
- Desktop dev check (`--no-default-features --features singleplayer,simd`) -> **exit 0**.
- Desktop release check (`cargo check --release -p veloren-voxygen --bin amalgam`, default features) -> **exit 0** in 7m 44s. No errors from other chats' files.
- First `gradle packAssets` run took 2m 57s; `assets.zip` is 471,692,349 bytes. Later Gradle runs with unchanged assets skip it.
- **Not done:** no emulator or phone run. Nobody has seen the app start, render, switch to GLES, extract the assets on a device, or play audio on Android.

### 5.7 Known limits after stage 3

- **Touch controls** are not implemented. Menus may take taps through the existing UI layers, but there is no stick, look, attack, jump, hotbar or soft keyboard.
- **Audio interruptions** (calls, focus loss, output device change) are not handled beyond muting on focus loss.
- **Server address and auth** still default to `localhost`; Android 9+ also blocks cleartext HTTP by default.
- **Pause/resume** saves and recreates the whole game state, so a singleplayer world is lost from memory on suspend (it returns to the main menu). Local saves still work.
- **APK size** is 624 MB because the asset zip is 450 MB and the debug `.so` is 174 MB unstored. Stripping the `.so`, release builds and splitting assets would shrink it; Google Play limits do not matter for sideloading, but adb install may be slow and some phones/low storage may refuse.
- **First run extraction** writes about 450 MB into the app's private `files/assets` folder; the marker avoids repeating it. Extraction speed and storage space are untested on a phone.
- **Graphics**: only Vulkan/GLES adapter selection and feature fallback are coded; none of it has run on a phone.

---

## 6. Stage 4: touch controls, audio, size and pause saving

All changes are Android-gated except the desktop-visible refactor in `run.rs` (the desktop checks pass).

### 6.1 Touch controls (`voxygen/src/touch.rs`, Android only)

- Left thumb area (lower-left 40%) is an analog movement stick mapped to `AnalogGameInput::MovementX/Y` (so existing movement code is unchanged). A deadzone of 0.15 and clamped radius are applied.
- Right side drag rotates the camera through the existing `Event::CursorPan` path, scaled by `pan_sensitivity`.
- Five on-screen buttons on the right: Attack (`GameInput::Primary`, hold), Jump (`Jump`), Use (`Interact`, hold), Hotbar (`Slot1`..`Slot10` cycle per tap) and Menu (`Escape` for the escape menu).
- Touches outside the control regions in game (for example the HUD hotbar strip at the bottom centre) and all touches in menus are turned into synthetic left mouse move/press/release through the same UI conversion used by desktop, so menus and HUD widgets work by tap. Raw touch events also continue to the UI layers.
- `Window::grab_cursor` and `offset_cursor` skip desktop cursor calls on Android; `cursor_grabbed` still marks when the player is in game.
- The overlay is drawn by `TouchOverlay` in the existing HUD UI pass (`SessionState::render`) as translucent squares (joystick base/knob and colour-coded buttons); pressed buttons get a higher alpha. There are no text labels or circular shapes yet.

### 6.2 Sound on the phone

- Existing focus handling now uses one helper `set_audio_active` (active master volume or `inactive_master_volume_perc * master`).
- Android `Occluded(true/false)` also mutes and restores through the same helper.
- On `suspended` the master volume is set to 0 before audio is dropped; on resume the `AudioFrontend` is recreated at normal volume.

### 6.3 Pause saving and reload

- `PlayState::android_suspend` is called for the active state before Android releases the surface. `SessionState` logs out (`ClientGeneral::Terminate`), stops audio, and when a singleplayer server is running waits 1.2 s so the embedded server can persist the character/world before it is dropped.
- `App::suspended` records that a singleplayer session was running. On the next `resumed`, after the main menu is created, `SingleplayerState::init()` + `run()` starts the saved world again, which auto-logs in to the character screen. The player may still need to tap their character (automatic character select is not added).
- Multiplayer sessions still return to the main menu after suspend.

### 6.4 Size

- Added Cargo profile `android-release` (inherits release, `lto = false`, `strip = "symbols"`).
- Release Gradle build uses `signingConfigs.debug` so `assembleRelease` produces an installable APK (not for Play Store).
- `assets.zip` stays stored (not re-compressed inside the APK): the zip is already deflated (582,282,748 bytes of files -> 471,692,349 byte zip) and the Rust glue needs seek/read random access through `AssetManager`; re-compressing saves very little and risks seek behavior.
- **Result:** release `libamalgam.so` 66,880,192 bytes (was 181,505,768 debug), release APK 539,315,238 bytes (515 MiB, was 624 MB debug).
- **Download on first run (not built):** an APK without `assets.zip` would be about 65 MB (library ~64 MB + dex/resources ~2 MB); the phone would then download `assets.zip` (471,692,349 bytes, about 450 MiB) on first start. That is better for sharing/installing, but needs a real HTTPS host and a download/progress/retry UI, so it is left as a later option.

### 6.5 Commands and results (2027-01-01, fresh shell from workspace root)

```bash
export PATH="/c/Users/David/.cargo/bin:/c/Users/David/.rustup/toolchains/nightly-2026-06-13-x86_64-pc-windows-msvc/bin:$PATH"
export TEMP='C:/Users/David/Downloads/veloren-master/.android-tmp'
export TMP="$TEMP"
mkdir -p .android-tmp
export ANDROID_HOME='/c/Users/David/AppData/Local/Android/Sdk'
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/29.0.14206865"
export JAVA_HOME='/c/Program Files/Android/Android Studio/jbr'
GRADLE='/c/Users/David/.gradle/wrapper/dists/gradle-9.8.0-bin/3m7h6ceboy5k31n8kzwzuxssm/gradle-9.8.0/bin/gradle.bat'

cd .android-wt
# Android check
CARGO_TARGET_DIR='/c/Users/David/Downloads/veloren-master/.android-target' \
  cargo ndk -t arm64-v8a -P 26 check -p amalgam-android
# Release native library (stripped, no LTO)
CARGO_TARGET_DIR='/c/Users/David/Downloads/veloren-master/.android-target' \
  cargo ndk -t arm64-v8a -P 26 -o voxygen/android/app/src/main/jniLibs \
  build --profile android-release -p amalgam-android
# Release APK
cd voxygen/android
"$GRADLE" --no-daemon assembleRelease
cd app/build/outputs/apk/release
sha256sum app-release.apk
"$ANDROID_HOME/build-tools/36.0.0/aapt2.exe" dump badging app-release.apk
unzip -l app-release.apk | grep -E 'lib/arm64-v8a|assets/assets.zip'
unzip -v app-release.apk | grep -E 'libamalgam|assets.zip'
"$ANDROID_HOME/build-tools/36.0.0/apksigner.bat" verify --verbose app-release.apk

# Desktop checks
cd <worktree>
export SHADERC_LIB_DIR='C:\Users\David\.local\shaderc'
cargo check -p veloren-voxygen --bin amalgam --no-default-features --features singleplayer,simd
CARGO_TARGET_DIR='C:/Users/David/Downloads/veloren-master/.desktop-release-target' \
  cargo check --release -p veloren-voxygen --bin amalgam
```

Results:
- Android `cargo ndk ... check`: exit 0.
- Android release build (`--profile android-release`): exit 0 in 13m 26s; `libamalgam.so` 66,880,192 bytes, AArch64.
- `gradle --no-daemon assembleRelease`: BUILD SUCCESSFUL (47 tasks, 1m 52s).
  - APK: `voxygen/android/app/build/outputs/apk/release/app-release.apk`
  - Size: 539,315,238 bytes (515 MiB), sha256 `3739120add5f30222118d69a78356b09929e1d4f8a9aac84ac91bb592116839c`
  - `aapt2 dump badging`: `com.amalgam.shatteredrealms`, versionName `0.1.0-stage3`, minSdk 26, targetSdk 36, launchable activity `android.app.NativeActivity`.
  - `unzip -l` / `unzip -v`: `lib/arm64-v8a/libamalgam.so` 66,880,192 bytes (Stored), `assets/assets.zip` 471,692,349 bytes (Stored).
  - `apksigner verify`: Verifies, APK Signature Scheme v2 true (debug key).
- Desktop dev check: exit 0.
- Desktop release check (`cargo check --release`, default features): exit 0 in 2m 08s.
- **Still not run on any phone or emulator.** Touch layout, tap mapping, audio mute/restore, pause save/reload, Vulkan/GLES and extraction remain untested on a device.

### 6.6 Still missing after stage 4

- **Phone test** of the release APK (see below).
- **Server address and login** are still `localhost`; left unchanged this round. They need real HTTPS endpoints later. Android 9+ also blocks plain HTTP by default.
- **Automatic character select** after resume; currently the saved world reloads and the character screen appears.
- **Touch UI polish**: buttons are unlabeled colour squares; no on-screen text, no zoom buttons, no chat/IME keyboard, no settings for button size/opacity.
- **Audio focus**: muting on focus loss/occlusion/suspend is coded, but Android audio focus requests (AAudio/cpal interruption callbacks) are not implemented; audio itself is untested on Android.
- **Download on first run** and a download page are not built.
- **APK size**: 515 MiB is large; installing over adb may be slow and low-storage phones may refuse. Download-on-first-run would cut the installed APK to about 65 MB plus a ~450 MiB first-run download.

---

## 8. Round 5: release 0.1.1 and download page

### 8.1 Version

- Android Gradle: `versionCode 2`, `versionName '0.1.1'`.
- `common::brand::ENGINE_VERSION` is `0.1.1`. On Android only, `DISPLAY_VERSION` now equals `ENGINE_VERSION`, so the title screen and the boot log show `0.1.1` (desktop keeps the git hash/date string).

### 8.2 Phone fixes

- **Touch labels** (`voxygen/src/touch.rs`): each top-level button now draws a small white 5x7 pixel-font label: `ATK`, `JMP`, `USE`, `SLOT`, `MENU`. The old hotbar tick marks are gone.
- **Automatic character select after resume**: fixed the resume flow. `MainMenuState::enter` used to clear the resumed singleplayer server before login. A `GlobalState::android_resume_pending` flag now keeps it alive; once the character selection state opens, `android_auto_character` picks the saved profile character (or the first character) and requests it automatically. If no character exists, the normal character screen remains.
- **Small-screen scaling**: Android default `interface.ui_scale` is now `RelativeToWindow(1280x720)` instead of `RelativeToWindow(1920x1080)`, so text and menu widgets are about 1.5x larger on a 1080p phone screen. Desktop default is unchanged. This is a default only for new settings; an existing saved `settings.ron` keeps its value.
- Desktop dev check (`cargo check -p veloren-voxygen --bin amalgam --no-default-features --features singleplayer,simd`) passes after the changes.

### 8.3 Release APK and build

- Android release native build: `cargo ndk -t arm64-v8a -P 26 -o voxygen/android/app/src/main/jniLibs build --profile android-release -p amalgam-android` -> exit 0 in 9m 54s. `libamalgam.so` 66,872,624 bytes, stripped.
- Gradle: `gradle --no-daemon assembleRelease` -> BUILD SUCCESSFUL.
- APK: `voxygen/android/app/build/outputs/apk/release/app-release.apk`
  - size **539,307,654 bytes (515 MiB)**
  - sha256 `2d9f8b3dbe14704cdba2ef55b92d385e0723754ad6fd1cf09ff52f89a03b9cc0`
  - `aapt2 dump badging`: package `com.amalgam.shatteredrealms`, versionCode 2, versionName `0.1.1`, minSdk 26, targetSdk 36, activity `android.app.NativeActivity`.
  - `unzip -v`: `lib/arm64-v8a/libamalgam.so` 66,872,624 bytes (Stored); `assets/assets.zip` 471,692,349 bytes (Stored).
  - Signed with the debug key (APK Signature Scheme v2).

### 8.4 GitHub release

- Repository: `ALMIGHTYKINGDOMS/amalgam-shattered-realms`
- Release and tag: `amalgam-android-v0.1.1-s1`
- Page: `https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms/releases/tag/amalgam-android-v0.1.1-s1`
- Asset URL: `https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms/releases/download/amalgam-android-v0.1.1-s1/app-release.apk`
- Release notes: first phone build; touch controls; singleplayer only; 515 MiB; needs a good download.
- Asset: `app-release.apk` 539,307,654 bytes. Download URL checked with curl: HTTP 200, size 539,307,654 bytes.

### 8.5 Cloudflare Pages download page

- Project: `amalgam-shattered-realms` (account `eb8d5d08b1a788d8ac8b8a4254b016ce`), production deployment `f75bbbfa-ba14-49dd-847d-fe998b060a1e`.
- Live link: `https://amalgam-shattered-realms.pages.dev/`
- Source file: `docs/amalgam/android-site/index.html`
- Content: title, credit only CommanderDavid, one phone download button to the GitHub release asset, size, version, sha256 and the phone test steps.
- Checked with curl: HTTP 200, 3117 bytes, contains the download button, credit and sha256.

### 8.6 Still open

- **No phone test yet.** Touch labels, resume/auto-character-select, scaling, audio and graphics are still unverified on a device.
- Server login and online play remain on `localhost` and are not usable on the phone.
- APK is still 515 MiB (no download-on-first-run).
- No on-screen text input / IME keyboard or touch button size settings.
- No Android audio focus requests.

---

## 9. Round 6: touch controls for thumbs (release s2, 2027-01-02)

### 9.1 Code changes (Android only)

- **Hotbar and bag by touch** (`voxygen/src/touch.rs`, `voxygen/src/ui/widgets/slot.rs`, `voxygen/src/window.rs`):
  - New `SLOT` button toggles a 10-cell slot picker (2 rows of 5). A tap sends `GameInput::Slot1..Slot10`. The in-game hotbar slots also accept taps to select, move and swap.
  - New `BAG` button opens the inventory as a touch grid overlay drawn with the pixel font. Tap an item to pick it up, tap a cell to move or swap, hold still on a stack for about 0.55 s and lift to split it (sends a synthetic right click; `SlotManager` returns to Idle after the split so the lift does not also swap). A clear `CLOSE` button closes the grid.
- **On-screen keyboard** (`voxygen/src/touch.rs`, `voxygen/src/window.rs`, menus): a `TXT` button toggles an on-screen A-Z, 0-9, Shift, Backspace, Enter and Close keyboard. It writes text and keys into the focused text field for chat and for world/character name fields. The overlay is drawn in the main menu and character selection states as well as in game, and the text field stays above the keyboard area. This is a game-drawn keyboard, not the Android system IME (winit native-activity has no text commit path).
- **Touch settings** (`voxygen/src/settings/interface.rs`, `voxygen/src/session/settings_change.rs`, `voxygen/src/hud/settings_window/touch.rs` and `mod.rs`):
  - New `InterfaceSettings` fields `touch_button_size` (default 1.0, clamp 0.6..1.8), `touch_stick_size` (default 1.0, clamp 0.6..1.8), `touch_left_handed` (default false) and `touch_look_sensitivity` (default 1.0, clamp 0.2..3.0). They are saved in `settings.ron`.
  - New Android-only Settings tab `Touch` with sliders for button size, stick size and look sensitivity and a left-handed toggle. Changes apply live: `Window::fetch_events` syncs the values to `TouchInput::set_config` on each call.
- **Resume splash**: a short dark overlay with `LOADING WORLD` / `PLEASE WAIT` is shown when the client resumes a singleplayer world and cleared when the session starts.
- Desktop build path is unchanged (all new behavior is behind `#[cfg(target_os = "android")]` or defaulted settings).

### 9.2 Checks and release APK

- Android check: `cargo ndk -t arm64-v8a -P 26 check -p amalgam-android` -> exit 0.
- Desktop check: `cargo check -p veloren-voxygen --bin amalgam --no-default-features --features singleplayer,simd` -> exit 0 (pre-existing warnings only).
- Android release native build: `cargo ndk -t arm64-v8a -P 26 -o voxygen/android/app/src/main/jniLibs build --profile android-release -p amalgam-android` -> exit 0 in 3m 48s. `libamalgam.so` 66,865,224 bytes, stripped.
- Gradle: `gradle --no-daemon assembleRelease` -> BUILD SUCCESSFUL.
- APK: `voxygen/android/app/build/outputs/apk/release/app-release.apk`
  - size **539,300,254 bytes (514 MiB)**
  - sha256 `b2ddee9f96ff2d4242e5deca8717df77bbb66945abc2514b1e5aca3b48d0369d`
  - `aapt2 dump badging`: package `com.amalgam.shatteredrealms`, versionCode 2, versionName `0.1.1`, minSdk 26, targetSdk 36, activity `android.app.NativeActivity`.
  - `unzip -v`: `lib/arm64-v8a/libamalgam.so` 66,865,224 bytes (Stored); `assets/assets.zip` 471,692,349 bytes (Stored).
  - `apksigner verify`: verifies with APK Signature Scheme v2 (debug key).

### 9.3 GitHub release (new tag s2)

- Release and tag: `amalgam-android-v0.1.1-s2` (title `Amalgam Android 0.1.1 (touch controls)`).
- Asset URL: `https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms/releases/download/amalgam-android-v0.1.1-s2/app-release.apk`
- Asset: `app-release.apk` 539,300,254 bytes. Download URL checked with curl: HTTP 200, size 539,300,254 bytes.
- The old `amalgam-android-v0.1.1-s1` release and its APK are left in place.
- The APK was moved with a temporary upload + workflow (temp.sh was down, so filebin.net was used; the temporary workflow was removed after the upload).

### 9.4 Download page

- Deployed to Cloudflare Pages project `amalgam-shattered-realms`, deployment `0fdc3a6b-75dd-42db-b7ee-f0dee8e51681`, live at `https://amalgam-shattered-realms.pages.dev/`.
- `index.html` now links to the s2 APK, shows `514 MiB` and sha256 `b2ddee9f96ff2d4242e5deca8717df77bbb66945abc2514b1e5aca3b48d0369d`, and lists the new touch steps.
- All 12 site files (index, plans, panel, css, scripts, hero images) return HTTP 200 with matching content; the live `index.html` md5 matches the source file. Other site files were left as they were.

### 9.5 Still open

- **No phone test.** All touch controls, the bag grid, the on-screen keyboard, touch settings and the resume splash are unverified on a device.
- Online play and login still need real HTTPS server/auth addresses.
- The APK is still 514 MiB (no download-on-first-run).
- The keyboard is a game-drawn overlay, not the Android system keyboard; no native IME text commit.
- Button opacity, zoom buttons and Android audio focus requests are still not done.

### 9.6 s3: startup crash fix and crash capture

**Target phone:** Motorola Moto 5G, Android 13, arm64-only, 4–6 GB RAM, Snapdragon 480-class chip, Adreno 600-series GPU.

**Audit of the s2 APK launch path (no phone):**
- Native lib: only `lib/arm64-v8a/libamalgam.so`, `lib_name=amalgam`, 16 KB ELF LOAD alignment (`0x4000`), zipalign `-P 16` OK, `extractNativeLibs=false`; NEEDED libs only system ones (`libdl, libandroid, libaaudio, liblog, libm, libc`).
- Assets: extracted from the APK asset manager into `files/assets`; userdata forced to `files/userdata` with `common_base::set_userdata_dir`; no PC paths.
- Manifest: `hasCode=false`, `exported=true` (launcher only), `singleTask`, `sensorLandscape`, GLES 3.0 and Vulkan 1.1 declared as *not required*.
- **Main crash suspects found in code:**
  1. `[profile.android-release]` inherited `panic = "abort"`. Startup panics (shader/device/surface errors) killed the process instantly with no fallback and no trace.
  2. Android tried Vulkan first on Adreno, and `Renderer::new` called `.expect("Failed to create a surface")` and `device.on_uncaptured_error` panicked on any wgpu error, so GL was never tried.
  3. `required_limits` used `wgpu::Limits::default()` instead of limits clamped to the adapter; some GLES drivers reject that at device creation.
  4. No persistent startup log and no crash screen; nothing survived the kill.

**Changes:**
- `Cargo.toml`: `[profile.android-release] panic = "unwind"` so startup panics are caught.
- `voxygen/src/android.rs` (new): app-private log paths (`files/userdata/amalgam/`), `startup_log` (append + `sync_data` at once), `write_panic_file`, and `share_text` (Android `ACTION_SEND` text intent through `createChooser` + `startActivity` via JNI).
- `voxygen/android/glue/src/lib.rs`: `prepare_logs` at `android_main` start logs the device line at the top of each new `startup.log` (manufacturer, model, Android release, SDK, ABI, RAM MB, CPU cores, `ro.hardware.vulkan`, `ro.hardware.egl`, board) and rotates the old log to `startup-last.log`. A run marker detects an unclean stop (`run.marker`; `suspended.ok` marks a normal background/OS kill, clean exit removes the marker); the old log plus `crash-panic.txt` become `crash-pending.txt`.
- `voxygen/src/panic_handler.rs`: Android panic hook writes the panic message, location and backtrace straight to `crash-panic.txt` and the startup log, independent of the logger.
- `voxygen/src/run.rs`: startup stages logged (`prepare_and_run`, settings loaded, window+gpu created, menu reached); `create_running` wrapped in `catch_unwind`; window/graphics failure writes the reason and returns `None` instead of panicking; pending crash shown on the touch screen; `suspended` writes `suspended.ok`; `exiting` removes the run marker.
- `voxygen/src/render/renderer/mod.rs`: Android tries **OpenGL ES with settings → Vulkan with settings → GLES lowest settings → Vulkan lowest settings**, each in `catch_unwind`; every attempt logged. Lowest mode: FX upscale, flat clouds, low reflections/fluids, Lambertian lighting, no shadows/bloom/glow, 0.5 upscale. `required_limits` now starts from the adapter's own limits (`using_resolution`). `WGPU_BACKEND` still forces one backend.
- `voxygen/src/touch.rs`, `window.rs`: full-screen dark "LAST RUN CRASHED / TAP TO SEND THE LOG / THEN PLAY NORMALLY" screen; any tap opens the Android share sheet with the log text, removes `crash-pending.txt` and closes the screen.
- `AndroidManifest.xml`: added `android:hardwareAccelerated="true"`, `android:usesCleartextTraffic="true"`, and `density|fontScale|layoutDirection|locale` to `configChanges`. `extractNativeLibs` stays the AGP default `false` (AGP rejects setting it explicitly to true; keeping it false also keeps the 16 KB page alignment). `exported` stays on the single launcher activity only. targetSdk 36: file paths stay in the app-private files dir (no shared storage, no FileProvider paths), the share intent is a plain `text/plain` `ACTION_SEND` chooser; no `registerReceiver` flags needed.
- `voxygen/android/app/build.gradle`: `versionCode 3` (versionName 0.1.1).

**Release and site:**
- Release: `amalgam-android-v0.1.1-s3` (title `Amalgam Android 0.1.1 (startup crash fix)`), asset `app-release.apk` 547,411,902 bytes, target `android-port`.
- Asset URL: `https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms/releases/download/amalgam-android-v0.1.1-s3/app-release.apk` (HTTP 200 with range request). The s1 and s2 releases are left in place.
- Uploaded through a temporary filebin upload + Actions workflow, removed afterwards.
- Site: `download.html`, `index.html` and `config.js` now point at s3 (`522 MiB`, sha256 `a2314144...c098`). Direct-upload deployment `c3517e38-18f3-4928-b5d1-b51f6fde014a` on project `amalgam-shattered-realms`; all 16 site files return HTTP 200 with matching content (`.html` paths 308 to pretty URLs, as before); live `/download` shows the s3 link, size and sha256. The other site work files (`panel.html` edits and such) were taken as they were in the tree.

**Checks run:**
- `cargo ndk -t arm64-v8a -P 26 check -p amalgam-android`: passed (3 pre-existing warnings).
- `cargo ndk ... build --profile android-release -p amalgam-android`: passed; `libamalgam.so` 74,976,816 bytes, ELF LOAD align `0x4000`.
- Gradle `assembleRelease`: passed after removing the explicit `extractNativeLibs` attribute (AGP error).
- APK: 547,411,902 bytes (522 MiB), sha256 `a231414416efff9f014ac6d83cc870866d5e605809eb274502a4710c3653c098`; `zipalign -c -P 16` OK; `apksigner verify` OK (debug certificate, same as s2); `aapt2 dump badging`: `versionCode=3`, `versionName=0.1.1`, `minSdk 26`, `targetSdkVersion 36`, `native-code: 'arm64-v8a'`; merged manifest has `hardwareAccelerated=true`, `usesCleartextTraffic=true`, `extractNativeLibs=false`, `hasCode=false`, launcher `exported=true`.

**Covered now:**
- Panics during startup (shader compile, surface/device creation, `.expect`/`unwrap` in create_running) are caught; graphics falls back GL → Vulkan → lowest settings on both; adapter limit mismatch avoided.
- Any unclean kill leaves a startup log with the device line at the top; next launch shows the crash screen and a tap opens the Android share sheet.
- Normal background kills and clean exits do not trigger the crash screen.

**Still needs the phone:**
- Nothing here was run on a device or emulator. Confirm s3 opens to the menu on the Moto 5G; if it still closes, open it again and tap the "LAST RUN CRASHED" screen to share the log (or pull `files/userdata/amalgam/startup.log` and `startup-last.log`).
- Whether GLES or Vulkan wins, real frame rate, and the touch/sound/resume behaviour from s2.

### 9.7 s4: phone HUD, quality tiers, start-up checks

HUD round restored from the stash (`hud round wip (paused for s2 crash fix)`), finished and combined with the s3 crash/graphics code (renderer, panic hook and glue are unchanged from s3; `android.rs` only gained the safe-area inset helpers).

**What is in this build:**
- **Safe-area HUD layout** (`hud_layout.rs`): every control sits inside the window insets from the Android activity (notch, cutout, gesture bar, Android 11+ `WindowInsets.getInsets` with an older-API fallback), is at least 48 dp, and is tested against 16:9 to 21:9 and 4:3 screens in both orientations, default and largest sliders. Button grid is now three columns: ATK, JMP, USE, SLOT, BAG, MENU, TXT, SNEAK, DROP; stick and look area as before; ten-slot hotbar picker; on-screen keyboard.
- **Phone HUD drawn in the safe area while in the world**: health, stamina and XP bars top-left; compass strip top-centre; minimap panel top-right with N, player dot and heading; crosshair at centre with a short highlight frame for 260 ms after an ATK or USE tap. The minimap is a panel with a heading marker, not a terrain map. The game's own HUD (hotbar items, bag, pause menu, settings) still draws underneath from the conrod UI, which is already scaled relative to 1080p on Android.
- **Touch controls**: left stick, right look area, ATK (hold to break/mine), USE (use/interact; tap to place), JMP, SNEAK, DROP (drops the active main-hand item), SLOT picker, BAG, MENU (Escape), TXT (on-screen keyboard, opens chat).
- **Quality tiers** (`quality.rs`): Low / Medium / High picked on first start from RAM, cores and the GPU renderer string (`/sys/class/kgsl/kgsl-3d0/gpu_model` for Adreno, then `ro.hardware.vulkan`, `ro.hardware.egl`, `ro.board.platform`). Low: view distance 6, no shadows, flat clouds, low water/reflections, Lambertian light, no bloom, render scale 55%, 30 fps cap, lower LOD distances. Medium: view 9, low clouds, medium water, shadows 0.5, 60 fps, 75%. High: view 12, medium clouds, high reflections, shadows 0.75, low bloom, 60 fps, 100%. Settings → Phone lets the player switch tier, set view distance, shadows, frame cap, render scale and battery saver, plus HUD scale, hide HUD and the readout toggle. The readout shows tier and FPS in the HUD corner.
- **Default tier for the Moto 5G (4–6 GB RAM, Snapdragon 480, Adreno 600-series)**: **Low**. The GPU is a 600-series Adreno and RAM is at most 6 GB, so `pick_quality` picks Low; the 4 GB model also falls under the 4 GB rule.
- **Start-up readiness**: after the graphics device is created, `run.rs` checks settings, graphics, assets (extracted asset folder present and non-empty) and the save folder (write probe in app-private userdata). Each result is written to `startup.log` as `startup check <NAME>: ok/FAILED`; the loading screen lists SETTINGS, GRAPHICS, ASSETS, SAVE FOLDER with OK / FAILED and shows "STARTUP FAILED: <name> - NOT ENTERING WORLD" when one fails; singleplayer resume is refused while a check fails. The crash screen from s3 is kept.
- **Save and resume**: unchanged from s2/s3: suspend saves settings, profile and the singleplayer world and sets `suspended.ok`; clean exit removes `run.marker`. Background kills do not show the crash screen.
- `versionCode 4` (versionName 0.1.1).

**Release and site:**
- Release: `amalgam-android-v0.1.1-s4` (title `Amalgam Android 0.1.1 (phone HUD and quality tiers)`), asset `app-release.apk` 547,535,278 bytes, target `android-port`. URL `https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms/releases/download/amalgam-android-v0.1.1-s4/app-release.apk` (HTTP 206 for a range request). Uploaded through a temporary filebin upload + Actions workflow, removed afterwards.
- Site: direct-upload deployment `81ef6218-8dc8-40ba-859c-d96b477d3047` on project `amalgam-shattered-realms`; live `/download` shows build s4, 522 MiB (547,535,278 bytes) and sha256 `26fbd2f3...4ecf`; all 16 site files match the source.

**Checks run:**
- `cargo ndk -t arm64-v8a -P 26 check -p amalgam-android`: passed (4 warnings, 3 pre-existing plus one unused import in `about.rs`).
- `cargo ndk ... build --profile android-release -p amalgam-android`: passed.
- Gradle `assembleRelease`: passed.
- APK: 547,535,278 bytes (522 MiB), sha256 `26fbd2f33b925820eeed78f2c8d125217997a2e23b52f8594b121550e0154ecf`; `zipalign -c -P 16 4` exit 0; `apksigner verify` OK; `aapt2`: versionCode 4, versionName 0.1.1, minSdk 26, targetSdk 36, `native-code: arm64-v8a`.
- Desktop unit tests for `hud_layout` and `quality` were not run in this round (no desktop build); the layout/fit code was only compiled for Android.

**Still needs the phone:**
- Nothing here was run on a device or emulator. Check that the HUD, the new SNEAK and DROP buttons and the minimap/compass panel line up on the 720x1600 Moto screen with the notch, in landscape and portrait.
- Check which tier was picked (Settings → About shows the device report with GPU and RAM), whether Low holds a playable frame rate, and that the readout toggle works.
- Check the loading screen checks show OK on a normal start.
- Touch/attack/place behaviour, hold-to-break, drop, pause/resume and sound all still need a real test.

### 9.8 s5: start-up hang fix, live loading screen, heartbeat and watchdog

David's s3 report: the APK did not crash; it showed the white Android logo splash for about 2 minutes, then a black screen for 8+ minutes. So start-up was hanging, not panicking.

**Likely cause found in the start-up path:**
- `Renderer::new_inner` called `texture_pack::build_terrain_atlas()` on the main thread before the first frame. That path:
  - ran `OverworldTexturePack::validate()`, which called `assets::Image::load(id)` for all 268 layers x 3 maps = 804 images, decoding every PNG (512x512 or 32px) and keeping them in the global asset cache;
  - then `build_overworld_atlas_images()` loaded the same 804 images again, resized each with CatmullRom and copied 18M+ pixels with `put_pixel` in a single-threaded loop.
  On a Snapdragon 480 CPU this is minutes of silent work while the window stays black (the OS splash is gone once the window is created, and no frame has been presented yet). The 2 minute white logo phase matches the first-run asset extraction in the glue crate (`assets.zip`, 522 MB), which was already logged but had no progress.
- Secondary suspects hardened blind: interface shader pipeline compile (now logged in sub-steps), background "ingame" pipeline compile on GLES (blocked the GL lock right after startup; now delayed 3 s so the first frames win), Vulkan attempt (now has a 20 s limit and GLES is tried first), surface format/present mode (now logged).

**What changed:**
- **Fast atlas** (`texture_pack.rs`): `validate()` no longer decodes images (only checks ids and structure); `build_overworld_atlas_images()` decodes each map once with `Image::load_owned` (not cached), uses `rayon` over all layers in parallel, resizes with the much faster `Triangle` filter, builds padded tiles into buffers and row-copies them into the three atlases. Same atlas content (normal/roughness alpha kept as before). No 800 MB image cache.
- **Early loading screen** (`early_loading.rs`, Android only): a tiny wgpu render pipeline with one inline WGSL shader and a built-in 3x5 pixel font, using only rectangles. It is created right after the surface is configured, before shaders, layouts, pipelines or textures. It draws a dark navy screen with "AMALGAM", 8 rotating spinner dots, the current step text, "TIME: N S", the progress bar (or a moving block when the total is unknown), and after 30 s "STILL WORKING - PLEASE WAIT". It never panics and never waits on the GPU (`PollType::Poll` only); on surface errors it reconfigures once and gives up on that frame, so the last presented frame stays on screen. Early frames are drawn at: STARTING GRAPHICS (8%), SHADERS LOADED (12%), COMPILING UI SHADER PIPELINES (16%), UI SHADERS READY (30%), then a loop every 40 ms while the atlas builds on a worker thread, then BLOCK TEXTURES READY (55%), TEXTURES UPLOADED - PREPARING FRAME (72%), STARTING GAME (92%).
- **Atlas on a worker thread**: on Android `build_terrain_atlas()` runs on the `atlas-build` thread; the main thread keeps drawing the early screen until the result arrives. So the spinner, timer and step text stay live during the slow step, and the watchdog can name it.
- **Live app loading screen**: the touch splash is now shown on every Android start from the first frame (not only resume) and stays until the main menu has presented 2 frames. It lists the four start-up checks as before, plus the current step and elapsed seconds (`STEP - STILL WORKING N S` after 30 s, in orange) and a progress bar driven by `loading_progress()`. Progress goes 8-16 during renderer start, 30 after UI pipelines, 55 after the atlas, 72 after texture upload, 92 before Renderer returns, 94 after window creation, 100 when the menu exists.
- **Timed start-up steps** (`startup.log`): every step writes `STEP begin: <name>` before and `STEP done: <name> in N ms` after, and feeds the heartbeat/watchdog. Steps now timed: glue asset setup (with per-second extraction progress and total ms), voxygen prepare, tokio runtime build, load settings, detect device, start audio, load profile, load language, create window and renderer, and inside graphics: create surface, list gpu adapters (count), choose adapter (name and backend), create gpu device, choose surface format (formats, present modes, alpha modes, chosen format), configure swap chain, early loading screen ready, load shader sources, create pipeline layouts, translate shader modules, link ui/blit pipelines, compile interface shader pipelines, upload noise texture, block texture atlas build, background ingame pipeline compile start/finish, prepare sprite context, create main menu, first frame presented. Frame errors are logged and skipped instead of panicking.
- **Heartbeat and watchdog** (`android.rs`): a `startup-heartbeat` thread starts with the first log line and every second writes `heartbeat: <step> elapsed N s`. When a step runs 30 s or more it writes `WATCHDOG: step '<name>' has run N s and is still working` (again every 30 s) and the loading screen shows the orange "STILL WORKING" line. All log writes go through one mutex; the file is trimmed to the last 200 lines once it passes 220. Each line is flushed to disk (`sync_data`) so the last line survives a kill.
- **Vulkan time limit**: OpenGL ES is tried first (settings mode, then lowest mode). Only if both fail is Vulkan tried, each attempt on a worker thread with a 20 s receive timeout; on timeout it logs `vulkan attempt timed out after 20 s, falling back` and moves on. `WGPU_BACKEND` still forces one backend.
- **GL pipeline storm delay**: the background compile of the world/shadow pipelines now sleeps 3 s before starting on Android, so the menu/loading frames get the GL context first; its start and duration (ms) are logged.
- **Quality picker fix** (found by the desktop tests): the old-GPU list matched broad `mali-g5`/`mali-g3` prefixes (so Mali-G57 was forced to Low) and 8 GB + 8 cores alone gave High on mid-range GPUs. Now specific old parts force Low (Adreno 5xx/6xx, Mali-4xx/Txxx/3xx/G31/G51, PowerVR, SGX) and High needs 8 GB + 8 cores + a recent flagship-class GPU (Adreno 7xx/8xx/9xx, Xclipse, Immortalis, Mali-G7xx/G620); others get Medium. The Moto 5G default is still Low (Adreno 6xx).
- `versionCode 5` (versionName 0.1.1). HUD and tier work from s4 kept.

**Release and site:**
- Release: `amalgam-android-v0.1.1-s5` (title `Amalgam Android 0.1.1 (startup fix, live loading screen)`), asset `app-release.apk` 547,613,946 bytes, target `android-port`. URL `https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms/releases/download/amalgam-android-v0.1.1-s5/app-release.apk` (HTTP 206 for a range request). Uploaded through filebin (`amalgam-s5b-2027`) and a temporary Actions workflow, removed afterwards.
- Site: direct-upload deployment `42b5de6a-113d-4bc9-aead-fa7e0cdaff48` on project `amalgam-shattered-realms`; live `/download` shows build s5, 522 MiB (547,613,946 bytes) and sha256 `de6d1d...b907`; all 16 site files match the source.

**Build (s5):**
- `cargo ndk -t arm64-v8a -P 26 check -p amalgam-android`: passed (5 warnings: pre-existing ones plus unused imports; no errors).
- `cargo ndk -t arm64-v8a -P 26 build -p amalgam-android --profile android-release`: passed; `libamalgam.so` copied to `app/src/main/jniLibs/arm64-v8a/` (75,178,856 bytes) before the Gradle build.
- Gradle `assembleRelease`: BUILD SUCCESSFUL.
- APK: 547,613,946 bytes (522 MiB), sha256 `de6d1d6dec880896dadbb2c7b71a1854835abe32b6bd9db411d3aab33528b907`; `zipalign -c -P 16 4` exit 0; `apksigner verify` OK; `aapt2`: versionCode 5, versionName 0.1.1, minSdk 26, targetSdk 36, `native-code: arm64-v8a`.
- Desktop unit tests: `cargo test -p veloren-voxygen --lib hud_layout` 5 passed; `quality` 4 passed (after the picker fix above).

**The log file to send if it still hangs:** `files/userdata/amalgam/startup.log` (app-private: `Android/data/com.amalgam.shatteredrealms/files/userdata/amalgam/startup.log`, or from the crash/startup info). It keeps the last 200 lines and ends with the step that was running.

**Not verified:** nothing here ran on a phone or emulator. The early loading font, the spinner, the atlas speed-up and the real cause on the Moto 5G still need the phone test.

---

### 9.9 s6: touch inventory, on-screen keyboard, phone settings and pause

**What changed:**
- **Touch inventory** (`touch_inventory.rs`, `hud/bag.rs`, `hud/mod.rs`, `touch.rs`):
  - New pure module `touch_inventory.rs` with the phone grid maths and a pick / split / swap / drop / use state machine. On Android the bag grid now uses 5 columns of 70 px (spacing 5 px) instead of 6 columns of 57.8 px, so each slot is wider than 64 px (thumb-sized). Compact mode stays 9 columns of 40 px. The scroll threshold on Android is lower (10 slots instead of 54) so the taller rows scroll. Desktop keeps the old grid.
  - Bag `DROP` quick button now drops the **selected** stack (`slot_manager.dropped_selected()`), and only falls back to dropping the first bag item when nothing is selected.
  - Long press in a UI sends a right click: drag a stack onto another slot and hold it still for 550 ms, then let go, to split it (`SplitDragged`/`SplitDropped`); hold on one slot without moving for 600 ms, then let go, to use the item / open its action.
  - Tap selects a stack, tap another slot moves it (empty) or swaps it (other item), tap the same slot puts it back; tap empty space drops the selected stack (`SlotManager` path that already existed).
- **On-screen keyboard and text entry** (`touch.rs`, `window.rs`): the built-in keyboard opens from the TXT button in menus and in game, sends characters, Backspace and Enter to conrod and iced `TextInput` fields (chat, character name, world name, login and server fields), and the Close key closes it. New: the system Back key now closes the open keyboard first and does not open or close a menu on that press. (winit 0.30 on Android does not deliver system IME text events, so the in-game keyboard is the text path; no manifest or glue change.)
- **Phone settings** (`hud/esc_menu.rs`, `hud/settings_window/touch.rs`): the pause menu Settings button on Android now opens the Phone tab directly (it has tier, render scale, view distance, shadows, frame cap, battery saver, HUD scale, hide HUD, readout, button/stick/look sizes, left-handed). All changes apply at once through `settings_change.rs`. Added a **Reset phone options** button that sets the phone interface sizes, HUD scale, readout and hide HUD back to defaults and applies the Low preset with battery saver off (quality picker runs again on next start).
- **Small-screen fit** (`settings/interface.rs`): the Android UI scale reference is now 1280x900 instead of 1280x720. Landscape 1600x720 gives scale 0.8, so the 1052x886 settings window is 842x709 and fits; portrait 720x1600 gives 0.56 (592x498). Iced menus (character creation, world list, login, servers, credits) already use `Scrollable`; the settings window and Phone tab scroll with `Scrollbar`.
- **Pause button** (`hud_layout.rs`): the top-right HUD button is labelled `PAUSE` and still sends Escape, opening the pause menu; tapping it again (or Resume) returns to play. It stays visible when the HUD is hidden.
- Tests: new `touch_inventory::` tests (14) cover thumb-sized grid fit and hit test, pick, cancel, swap, merge, split (even and odd stacks), split rejected onto another item, drop of stack/half, use, and settings window fit in both orientation. `hud_layout` 5 pass, `quality` 4 pass.
- `versionCode 6` (versionName 0.1.1).

**Release and site:**
- Release: `amalgam-android-v0.1.1-s6` (title `Amalgam Android 0.1.1 (touch inventory, on-screen keyboard, phone settings)`), asset `app-release.apk` 547,642,438 bytes, target `android-port` (HTTP 206 for a range request). URL `https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms/releases/download/amalgam-android-v0.1.1-s6/app-release.apk`.
- Site: production direct-upload deployment `3bca58c4-a101-41b2-862e-33afb1ff64c4` on project `amalgam-shattered-realms`; live `/download` shows build s6, 522 MiB (547,642,438 bytes) and sha256 `706f92a2...3aee`; all 16 site files match the source. `site.css` was uploaded again with a new content hash (an added comment) after the old hash returned HTTP 500. Release uploaded through filebin (`amalgam-s6-2027-01-02`) and a temporary Actions workflow, removed afterwards.

**Build (s6):**
- `cargo ndk -t arm64-v8a -P 26 check -p amalgam-android`: passed (no errors).
- `cargo ndk -t arm64-v8a -P 26 build -p amalgam-android --profile android-release`: passed in 6m 34s; `libamalgam.so` (75,207,352 bytes) copied to `app/src/main/jniLibs/arm64-v8a/`.
- Gradle `assembleRelease`: BUILD SUCCESSFUL.
- APK: 547,642,438 bytes, sha256 `706f92a2d6357a3378e0ef57433f633cdf90ba815c46cfbfe4a84da547ad3aee`; `zipalign -c -P 16 4` exit 0; `apksigner verify` OK; `aapt2`: versionCode 6, versionName 0.1.1, native-code arm64-v8a.
- Desktop tests: `touch_inventory` 14 passed, `hud_layout` 5 passed, `quality` 4 passed.

**Not verified on a phone:** all touch behaviour (split long press, hold-for-use, DROP selected, bigger slots), keyboard text in chat and name fields, Back key closing the keyboard, Phone settings reset, and the landscape settings window fit. These need the phone test.

---

### 9.10 s7: world select by touch, rotation, login fit, readable loading, heat throttle

**What changed:**
- **World select and creation by touch** (`singleplayer_world.rs`, `menu/main/ui/world_selector.rs`, `menu/main/ui/mod.rs`): added `WorldMode` (Survival only for now, saved as field `mode` in `meta.ron` version 3; version 1 and 2 worlds load with Survival). The world options panel now has a Mode line and a Survival button row, and the whole right panel scrolls so the name field, seed, mode, options and Play / Generate and Play are reachable on a phone. World name and seed use the in-game keyboard (TXT). Test: `world_mode_defaults_for_old_meta_files`.
- **Rotation and portrait** (`window.rs`): the Android manifest already locks the screen to `sensorLandscape` (glue crate, not touched), so portrait play is off. A 180 degree rotation sends a resize: the window reads new safe-area insets, logs `window resized WxH (rotation or screen change), state kept` to `startup.log`, keeps the running game state, resizes the renderer and sends resize events to both UIs. The 1280x900 UI scale still fits menus in 720x1600 portrait (test in `touch_inventory::settings_window_fits_phone_screen_both_orientations`).
- **Login and servers** (`menu/main/ui/login.rs`, `servers.rs`): the central login area now scrolls and sits near the top, so the on-screen keyboard at the bottom does not cover the server field. Added a big 56 px **Sign in** button that enters the typed server. The error box scrolls its text and fits a phone screen; its Okay button is 44 px. Server list rows are 64 px high and the page padding is 24 px, all inside the existing scroll list.
- **Phone loading screens** (`early_loading.rs`, `touch.rs`): the early loading title is about 13 font dots (65 px high at 720p), the step text about 8.6 dots (43 px), the spinner is bigger and the progress bar is 23 px high. The touch splash title uses 0.024 of the short screen side per dot, the four startup checks 0.62 of that (about 6.9 dots), the step line 0.62, the progress bar 20 px, and positions were moved to fit 1600x720 without overlap.
- **Battery and heat** (`quality.rs`, `run.rs`): battery saver already caps the frame rate at 30 fps (`effective_fps`) and lowers render scale to 0.6 and view distance to 6; new test `battery_saver_lowers_render_scale` checks the scale drop. Added `ThermalGuard`: smoothed frame time above 55 ms (under about 18 fps) for 20 s in a row drops quality one step (High to Medium, Medium to Low) with a 60 s cooldown, ignoring load hitches above 0.5 s. On Android the main loop applies the new preset to the renderer and writes `thermal throttle: slow frames for 20 s, quality lowered X -> Y (battery saver ...)` to `startup.log`. Tests: `thermal_guard_lowers_quality_after_long_slow_frames`, `thermal_guard_ignores_short_hitches_and_fast_frames`.
- **Phone test list**: new `docs/amalgam/ANDROID_PHONE_TESTS.md` with exact repeatable steps for load, world select/create, rotation, login/servers, keyboard, inventory, settings/pause/battery/heat and menu fit.
- `versionCode 7` (versionName 0.1.1). No manifest, Java activity, Gradle signing or glue crate edits.

**Release and site:**
- Release: `amalgam-android-v0.1.1-s7` (title `Amalgam Android 0.1.1 (world select by touch, rotation, login fit, readable loading, heat throttle)`), asset `app-release.apk` 547,662,262 bytes, target `android-port`. URL `https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms/releases/download/amalgam-android-v0.1.1-s7/app-release.apk`.
- Site: production direct-upload deployment `cca210e2-d76c-434b-a3ef-6f117f54c28a` on project `amalgam-shattered-realms`; live `/download` shows build s7, 522 MiB (547,662,262 bytes) and sha256 `25001f9e...0ffd`; all 16 site files match the source. Release uploaded through filebin (`amalgam-s7-2027-01-02`) and a temporary Actions workflow, removed afterwards.

**Build (s7):**
- `cargo ndk -t arm64-v8a -P 26 check -p amalgam-android`: passed, no errors.
- `cargo ndk -t arm64-v8a -P 26 build -p amalgam-android --profile android-release`: passed in 12m 58s; `libamalgam.so` 75,227,176 bytes copied to `app/src/main/jniLibs/arm64-v8a/`.
- Gradle `assembleRelease`: BUILD SUCCESSFUL in 2m.
- APK: 547,662,262 bytes, sha256 `25001f9e17b466e862b4ac258972687f5dd3adfe1ef7a6573ba24acda8b40ffd`; `zipalign -c -P 16 4` exit 0; `apksigner verify` OK; `aapt2`: versionCode 7, versionName 0.1.1, native-code arm64-v8a.
- Desktop tests: `touch_inventory` 14 passed, `hud_layout` 5 passed, `quality` 7 passed, `singleplayer_world` 1 passed.

**Not verified on a phone:** world mode picker and scroll, Sign in button and login fit with keyboard open, server list fit, bigger loading text, rotation flip keeping the world, thermal throttle log, and battery saver look. Use `docs/amalgam/ANDROID_PHONE_TESTS.md`.

---

### 9.11 s8: phone pages match PC pages (touch settings, keybinds, hub tabs, backgrounds, portrait)

**What changed:**
- **Phone pages module** (`phone_pages.rs`, 9 tests): page background table with art keys in the PC page art folder (`voxygen.background.bg_1..bg_7`), uniform cover fit (`fit_rect`, no stretch), dim level 0.55, and dark fallback when the art key is missing (`resolve_art` returns `None`). Five settings tabs (Game, Graphics, Audio, Controls, Phone) with 68 px rows and words for every value: render distance, frame cap, render scale, battery saver, heat guard, field of view, look sensitivity, volume, music, voice, language, subtitles, startup self-test list. Keybind model for the ten touch controls (move stick, jump, attack, use, block, inventory, map, quests, chat, pause), default preview layout, drag move and resize clamped to the page, per-world save/load in `touch_keybinds_<world>.txt` with default fallback for missing or broken files. Inventory hub tab list starts with Items, Craft, Gear, Recipes and recipe search opens the keyboard. Portrait 720x1600 fit report.
- **Settings window** (`hud/settings_window/mod.rs`, `touch.rs`): on Android the tab strip shows Game, Graphics, Audio, Controls and Phone. The Phone tab adds the heat guard state line and the four start-up self-test results (Pass / FAIL / Waiting), read from the touch overlay checks.
- **Inventory hub** (`inventory_tabs.rs`, `bag.rs`, `hud/mod.rs`): new `Recipes` tab (nine tabs total). Labels on the phone start with **Items**, **Craft**, **Gear**, **Recipes**. Recipes shows the recipe browser hub; opening it on Android opens the in-game keyboard for the search box. Gear/Items tabs and tap/long-press split and visible DROP are unchanged from s6.
- **World key and keyboard hooks** (`window.rs`, `touch.rs`, `menu/main/mod.rs`): touch overlay stores the current singleplayer world name, opens the keyboard on request and exposes the startup check states.
- `versionCode 8` (versionName 0.1.1). No manifest, Java activity, Gradle signing or glue crate edits.

**Release and site:**
- Release: `amalgam-android-v0.1.1-s8` (title `Amalgam Android 0.1.1 (phone settings tabs, Recipes hub tab, page rules, versionCode 8)`), asset `app-release.apk` 547,690,250 bytes, target `android-port`, range request HTTP 206. URL `https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms/releases/download/amalgam-android-v0.1.1-s8/app-release.apk`.
- Site: production direct-upload deployment `7716dfa1-b4f1-40b4-a755-1ac62d502f76` on project `amalgam-shattered-realms`; live `/download` shows build s8, 522 MiB (547,690,250 bytes) and sha256 `4d587639...96d5`; all 16 site files match the source. Release uploaded through filebin (`amalgam-s8-2027-01-02d`, stored as `app-release.zip`) and a temporary Actions workflow, removed afterwards.

**Build (s8):**
- Desktop tests: `hud_layout` 5 passed, `touch_inventory` 14 passed, `quality` 7 passed, `inventory_tabs` 4 passed, `phone_pages` 9 passed (39 total in the run).
- `cargo ndk -t arm64-v8a -P 26 check -p amalgam-android`: passed, no errors.
- `cargo ndk -t arm64-v8a -P 26 build -p amalgam-android --profile android-release`: passed in 5m 34s; `libamalgam.so` 75,255,160 bytes copied to `app/src/main/jniLibs/arm64-v8a/`.
- Gradle `assembleRelease`: BUILD SUCCESSFUL in 43s.
- APK: 547,690,250 bytes, sha256 `4d5876396bebca99ff90db93a812046a0d88c74fd3d685c39b0473f457d296d5`; `zipalign -c -P 16 4` exit 0; `apksigner verify` OK; `aapt2`: versionCode 8, versionName 0.1.1, native-code arm64-v8a.

**Not verified on a phone:** the five settings tabs and row sizes, self-test and heat guard lines, keybind drag/resize/save per world and preview page, recipe keyboard opening, page background rendering, and portrait fit at 720x1600. The touch keybinds page UI hooks and background image drawing in each conrod/iced page need the phone test; `phone_pages` gives the tested layout and persistence model but the drag interaction on the preview is not yet wired to the live touch overlay in all pages. Known portrait risk: the nine-tab inventory strip.

---

---

### 9.12 s9: phone pages finished (keybinds editor, page backgrounds, big settings rows, tab strip)

**What changed:**
- **Touch keybinds page** (`touch.rs`, `window.rs`, `hud/mod.rs`): new full-screen editor drawn by the touch overlay from the tested `phone_pages` layout model. It shows a phone-shaped diagram with the ten controls, a ten-row control list, drag to move, drag the white corner to resize (both stay inside the page), and RESET, SAVE, BACK buttons. SAVE writes `touch_keybinds_<world>.txt` in the userdata amalgam folder. The world name is stored when a singleplayer world starts, the saved layout loads on world start and rebuilds the live HUD button and stick positions and sizes. Setup -> Keybinds on Android opens this page; PC keeps the keyboard list.
- **Page backgrounds** (`hud/img_ids.rs`, `hud/mod.rs`, `menu/main/ui/mod.rs`, `menu/char_selection/ui.rs`): added `bg_1..bg_7` from `assets/voxygen/background` as HUD images. Android main menu uses bg_1, Singleplayer list bg_2, character creation bg_3; HUD draws bg_4 on Settings, bg_5 on Keybinds, bg_6 on inventory and bg_7 on map, fitted without stretching and dimmed at 0.55, with a plain dark fill below. All seven files already existed in the PC art folder; no new art was generated.
- **Settings as big rows** (`hud/phone_settings.rs`, `hud/mod.rs`, `session/settings_change.rs`): Android now renders a new phone settings page instead of the PC settings window. Five big tabs (Game, Graphics, Audio, Controls, Phone), 68 px rows with label and value in words, and left/right buttons (96 x 56) for one-tap changes: render distance, frame cap 30/60, render scale, battery saver, field of view, look sensitivity, volume, music, voice, subtitles, language, HUD scale, hide HUD, readout and left handed. Heat guard starts the row list; self-test rows show Pass / FAIL / Waiting. Added `Audio::SetVoiceEnabled(bool)` to the settings change path. One-finger drags in the touch overlay become scroll events so the list scrolls without the keyboard or a long press.
- **Inventory tab strip** (`hud/bag.rs`): on Android the nine tabs draw in two rows (5 + 4) with the quick action bar and hub panel moved down, so every tab stays inside 720 width.
- **Phone test doc**: `docs/amalgam/ANDROID_PHONE_TESTS.md` updated with one check for each s9 item and the portrait risk note for the inventory strip.
- `versionCode 9` (versionName 0.1.1). No manifest, Java activity, Gradle signing or glue crate edits.

**Release and site:**
- Release: `amalgam-android-v0.1.1-s9` (title `Amalgam Android 0.1.1 (touch keybinds editor, page backgrounds, big settings rows, tab strip)`), asset `app-release.apk` 547,285,510 bytes, target `android-port`, range request HTTP 206. URL `https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms/releases/download/amalgam-android-v0.1.1-s9/app-release.apk`.
- Site: production direct-upload deployment `b66b317c-d5e4-4d23-b336-6c836e982426` on project `amalgam-shattered-realms`; live `/download` shows build s9, 522 MiB (547,285,510 bytes) and sha256 `859b2966...0dac`; all 16 site files match the source. Release uploaded through filebin (`amalgam-s9-2027-01-02`, stored as `app-release.zip`) and a temporary Actions workflow, removed afterwards.

**Build (s9):**
- Desktop tests: `hud_layout` 5 passed, `touch_inventory` 14 passed, `inventory_tabs` 4 passed, `phone_pages` 9 passed (32 total).
- `cargo ndk -t arm64-v8a -P 26 check -p amalgam-android`: passed, no errors.
- `cargo ndk -t arm64-v8a -P 26 build -p amalgam-android --profile android-release`: passed in 9m 54s; `libamalgam.so` 74,850,424 bytes copied to `app/src/main/jniLibs/arm64-v8a/`.
- Gradle `assembleRelease`: BUILD SUCCESSFUL in 1m 6s.
- APK: 547,285,510 bytes, sha256 `859b296647391abc66d6a1ac4808791de858b6ce0d58ec48579afadbb7960dac`; `zipalign -c -P 16 4` exit 0; `apksigner verify` OK; `aapt2`: versionCode 9, versionName 0.1.1, native-code arm64-v8a.

**Not verified on a phone:** all touch behaviour on the keybinds editor (drag, resize, save, reset, live layout), settings row taps and one-finger scrolling, background images and dimming at 720p, two-row inventory tabs, and portrait 720x1600. No screenshots were taken. Note: Block maps to the SNEAK HUD button, and the Map and Quests spots are shown and saved on the editor diagram but have no live HUD button yet.

---

---

### 9.13 s10: Block, Map and Quests buttons, controller, frame cap, HUD scale

**What changed:**
- **Block, Map and Quests HUD buttons** (`hud_layout.rs`, `touch.rs`, `hud/mod.rs`): the touch layout now has 12 buttons. BLOCK is its own button (no longer sneak) and sends the Block input. MAP and QUESTS are live buttons that open the map and the quest diary. All three can be moved and resized in the touch keybinds page, and the saved layout moves the live buttons when the world loads. The keybind editor has 12 controls with BLOCK, MAP and QUEST rows.
- **Phone controller** (`touch.rs`, `window.rs`): `Window::fetch_events` checks the connected gamepads each frame. When a pad is connected the touch overlay hides the stick, buttons, hotbar, slot, keyboard and menus, and draws a small CONTROLLER CONNECTED line at the top. When the last pad disconnects the touch controls come back. Pad bindings cover both sticks, triggers, dpad, face and shoulder buttons (A/B/X/Y, LB/RB, LT/RT, LS/RS, dpad, Start/Back), with the same default actions as keyboard. The keybinds page toggles between TOUCH TAB and CONTROLLER with a tap on the title tab. The Controller tab shows 12 rows (Jump, Attack, Use, Block, Inventory, Map, Quests, Chat, Pause, dead zone, look dead zone, invert look). Tap a row to cycle its pad button; RESET and SAVE apply to the pad settings and write `userdata/amalgam/controller_pad.txt`. The Android window reads that file each frame and applies pad bindings, stick dead zones and inverted look axes to the controller settings. Rumble is NOT wired: only the pad force-feedback query exists, no setter is called.
- **Frame cap 60 / 90 / 120** (`quality.rs`, `run.rs`, `hud/phone_settings.rs`, `hud/mod.rs`): Graphics offers 60, 90 and 120. At first start `run.rs` reads the display refresh rate, stores it in `quality::display_hz`, and `pick_frame_cap` picks Low 60, Medium 90, High 120, clamped down in 30 fps steps to the real display rate (60 Hz screen gets 60, never 120; unknown rate gets 60). The Graphics row steps 30/60/90/120 but never above the stored display rate. Battery saver still drops to 30.
- **HUD scale 80 to 130 percent** (`touch.rs`, `window.rs`, `hud/phone_settings.rs`, `hud/mod.rs`, `phone_pages.rs`): Settings, Phone has one HUD scale row from 80 to 130 percent in 5 percent steps. It scales the whole touch HUD live and is saved per world as `userdata/amalgam/touch_hud_scale_<world>.txt`; the world start loads it. Fixed the s9 Controls tab row: "Button and stick size" now changes the touch button size instead of HUD scale.
- `versionCode 10` (versionName 0.1.1). No manifest, Java activity, Gradle signing or glue crate edits.
- **Phone test doc**: `docs/amalgam/ANDROID_PHONE_TESTS.md` updated with sections 9 to 13 (one check per s10 item plus the Controls tab fix).

**Release and site:**
- Release: `amalgam-android-v0.1.1-s10` (title `Amalgam Android 0.1.1 (Block, Map and Quests buttons, controller, frame cap, HUD scale)`), asset `app-release.apk` 547,241,642 bytes, target `android-port`, range request HTTP 206. URL `https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms/releases/download/amalgam-android-v0.1.1-s10/app-release.apk`.
- Site: production direct-upload deployment 106cc3f6-1668-4749-bbf5-8687fc3fce80 on project `amalgam-shattered-realms`; live `/download` shows build s10, 522 MiB (547,241,642 bytes) and sha256 `994a8c21...2afc`; all 16 site files match the source. Release uploaded through filebin (`amalgam-s10-2027-01-02`, stored as `app-release.zip`) and a temporary Actions workflow, removed afterwards.

**Build (s10):**
- Desktop tests: `hud_layout` 5 passed, `touch_inventory` 14 passed, `inventory_tabs` 4 passed, `phone_pages` 12 passed (35 total), plus `s10_tests` 5 passed.
- `cargo ndk -t arm64-v8a -P 26 check -p amalgam-android`: passed, no errors.
- `cargo ndk -t arm64-v8a -P 26 build -p amalgam-android --profile android-release`: passed in 5m 26s; `libamalgam.so` 74,806,552 bytes copied to `app/src/main/jniLibs/arm64-v8a/`.
- Gradle `assembleRelease`: BUILD SUCCESSFUL in 34s.
- APK: 547,241,642 bytes, sha256 `994a8c21c65f443d529fe27c52cad687fdd9167d350051d03fd6c85554b72afc`; `zipalign -c -P 16 4` exit 0; `apksigner verify` OK; `aapt2`: versionCode 10, versionName 0.1.1, native-code arm64-v8a.

**Not verified on a phone:** any real controller detection, touch hide and return, pad input, remap, dead zones, invert look, the Controller tab taps, the Block/Map/Quests buttons, the frame cap on a real display, HUD scale visuals, and rumble (not wired). No screenshots were taken.

---

### 9.14 s11: rumble, pad polish, phone memory and speed, Low memory, touch layout

**What changed:**
- **Rumble** (`pad.rs`, `window.rs`, `hud/mod.rs`): gilrs 0.11.2 has a real public force feedback API (`gilrs::ff::{EffectBuilder, BaseEffect, BaseEffectType, Replay, Ticks}`, `Effect::play()`, `Gamepad::is_ff_supported()`). `Window::trigger_rumble` builds one strong + weak effect, calls `play()` and ignores every error. The HUD requests a short rumble on a hit I land (Hit: 22k/12k, 70 ms), a block I make (Block: 30k/10k, 90 ms) and damage I take (Damage: 36k/22k, 130 ms). Requests in the same frame merge by priority and an 80 ms gap stops non-stop buzzing. It only runs when the connected pad reports `is_ff_supported()`; with no gilrs instance or no supported pad it is a safe no-op. **Limit:** gilrs-core 0.6.8 has no Android backend (`Gilrs::new()` returns `PlatformError::NotImplemented` on Android), so `Window.gilrs` is `None` on the phone and neither pad input nor rumble can work on Android until an Android input path is added (not in s11). The call site is behind the capability check, so it turns on the day the library supports Android.
- **Pad polish** (`pad.rs`, `phone_pages.rs`, `touch.rs`, `window.rs`): dead zones (stick 0.15, look 0.10 default) apply to both sticks, then a response curve (move expo 1.5, look expo 2.0) and separate move/look sensitivity (0.4..2.0, default 1.0). The Controller tab now has 14 rows in two columns of seven: 9 button remaps, stick dead zone, look dead zone, move sensitivity, look sensitivity, invert look. The left side shows a pad picture (16 buttons) that lights each pressed button from the live pad state and says PAD CONNECTED or NO PAD CONNECTED. `PadSettings` saves and loads the two sensitivities (old s10 files load with 1.0).
- **Phone memory** (`memory_report.rs`, `audio/soundcache.rs`, `client/i18n/src/lib.rs`, `scene/terrain/mod.rs`, `ui/graphic/mod.rs`, `run.rs`, `menu/main/*.rs`): brought the headless memory harness and cuts from `android-hardening` commit 7e6a1e8 into android-port: RSS plus named allocator report at menu, world load and 10 minutes; language banks load with `load_owned` and free their memory when dropped; sound cache is a bounded 24 MiB LRU; terrain shadow chunks capped to 8 chunks from the player; UI texture cache capped to 48 unique textures and 2048 entries; duplicate FTL keys fixed. `LocalizationHandle` is now `Clone` (Arc) instead of `Copy`.
- **Phone speed and Low memory** (`speed.rs`, `quality.rs`, `settings/graphics.rs`, `ui/graphic/mod.rs`, `audio/soundcache.rs`, `hud/phone_settings.rs`, `run.rs`, `settings_change.rs`, `scene/terrain/mod.rs`): `speed::tick` records start-up time (first drawn frame), world load (first drawn Session frame) and chunk streaming (pending terrain mesh jobs set in `Terrain::maintain`); Settings, Phone shows three read-only rows (Start-up time, World load time, Chunk streaming) and the log gets `SPEED REPORT: ... | ... | ...`. New Graphics setting `low_memory` (default off; set on at first start when RAM <= 4096 MB): halves view distance (Medium 9 -> 4, High 12 -> 6, Low 6 -> 3, floor 2) and halves the UI texture cache (24 unique / 1024 entries) and sound cache (12 MiB), applied at startup and when toggled. Unknown RAM (0) leaves it off.
- **Touch layout** (`hud_layout.rs`, `phone_pages.rs`, `touch.rs`): Block, Map and Quests moved out of the far button column into the outer/inner columns (Block outer row 2, Map inner row 2, Quests inner top row) so no control sits inside `is_stick_area` on a 6 inch landscape screen at default size, HUD 130 % or stick size 1.8. `default_keybinds` updated to match; a fresh world now saves `touch_keybinds_<world>.txt` with the defaults on first load (`ensure_default_keybinds`) and later runs keep edits. Still 12 touch controls.
- `versionCode 11` (versionName 0.1.1). No manifest, Java activity, Gradle signing or glue crate edits.
- **Phone test doc**: `docs/amalgam/ANDROID_PHONE_TESTS.md` sections 14 to 18 added (rumble, pad visual, sensitivity, Low memory, default layout, plus the speed rows).

**Measured memory (headless harness, base pack, 945 base sound files, this branch):**

| Stage | Resident memory | Largest allocators |
|---|---|---|
| Test process baseline | 20.9 MiB | none loaded |
| Menu proxy (English + localization list) | 56.2 MiB (58,949,632 bytes) | language banks (1) 2.1 MiB |
| World-load proxy (all 945 base sounds through the cache) | 77.0 MiB (80,723,968 bytes) | sound cache 16.7 MiB (47 sounds, 898 evictions, limit 24 MiB), language banks 2.1 MiB |
| 10 minutes in a world | needs the phone | needs the phone |

The headless proxy has no window, renderer, terrain meshes, GPU textures or world state; real menu/world/10-minute RSS must come from the phone (`MEMORY REPORT` lines in the log). Under the 1 GiB world-load ceiling test (`world_load_base_pack_memory_under_phone_ceiling`).

**Cuts, before and after:**

| Cut | Before | After | Saved |
|---|---|---|---|
| Unselected language banks | 56.0 MiB (36 languages kept by the font scan) | 2.1 MiB (chosen language only, 1 loaded; freed on drop) | 53.9 MiB |
| Sound cache (decoded SFX) | 351.0 MiB (945 files decoded, unbounded) | 16.7 MiB kept (47 sounds, 24 MiB LRU cap; 12 MiB with Low memory) | 334.3 MiB |
| Terrain shadow chunks far away | kept for the whole session (no distance cap) | kept only within 8 chunks of the player (17x17); bytes tracked | real freed bytes in the run log on phone |
| UI texture cache | unbounded unique textures and entries | max 48 unique GPU textures and 2048 entries, LRU evicted and freed (Low memory halves both) | 48 512x512 RGBA textures = 48 MiB max |

**Speed:** the timers did not exist before s11, so no before timings exist on this branch. After: `SpeedTracker` is covered by a synthetic-time test (start-up 1.25 s, world load 3.0 s, streaming 1.5 s case) and the live numbers show in Settings, Phone and the `SPEED REPORT` log line on the phone (start-up to first frame, world load, chunk streaming).

**Build (s11):**
- Desktop tests: `s11_tests` 15 passed (dead zone maths, sensitivity curves, Low memory toggle, layout defaults, speed tracker, rumble scheduler, pad visual), `hud_layout` 7, `touch_inventory` 14, `inventory_tabs` 4, `phone_pages` 16, `s10_tests` 5, `memory_report::tests` 5, `scene::terrain::memory_tests` 1, `ui::graphic::cache_cap_tests` 1, `soundcache` 3, `veloren-client-i18n` 4. All passed.
- `cargo check -p veloren-voxygen --lib --tests`: passed.
- `cargo ndk -t arm64-v8a -P 26 check -p amalgam-android`: passed (exit 0, warnings only).
- `cargo ndk -t arm64-v8a -P 26 build -p amalgam-android --profile android-release`: passed in 4m 38s; `libamalgam.so` 74,894,072 bytes copied to `app/src/main/jniLibs/arm64-v8a/`.
- Gradle `assembleRelease`: BUILD SUCCESSFUL in 2m 15s.
- APK: 547,328,814 bytes (522 MiB), sha256 `d48449a02804c8ed97df29c14e67fde23058d17c02fd1a4a9c8b0547886c48af`; `zipalign -c -P 16 4` exit 0; `apksigner verify` exit 0; `aapt2`: versionCode 11, versionName 0.1.1, native-code arm64-v8a.

**Release and site:**
- Release: `amalgam-android-v0.1.1-s11` (title `Amalgam Android 0.1.1 (Rumble, pad polish, memory and speed, Low memory, touch layout)`), asset `app-release.apk` 547,328,814 bytes, target `android-port`, range request HTTP 206. URL `https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms/releases/download/amalgam-android-v0.1.1-s11/app-release.apk`.
- Site: production direct-upload deployment d5770436-2c92-4c16-9bc4-acdacdfa0036 on project `amalgam-shattered-realms`; live `/download` shows build s11, 522 MiB (547,328,814 bytes) and sha256 `d48449a0...c48af`; all 16 site files match the source. Release uploaded through filebin (`amalgam-s11-2027-01-02`, stored as `app-release.zip`) and a temporary Actions workflow, removed afterwards.

**Not done or not verified on a phone:** Android gamepad input and rumble (no gilrs Android backend; safe no-op), the Controller tab taps and pad picture, the Low memory toggle and view distance, texture/sound cache limits on a device, real start-up/world-load/streaming times, the new default layout visuals, and all memory numbers on real hardware. No screenshots were taken.

---

### 9.15 s12: Android gamepad input bridge, Android rumble, pad visual and settings

**What changed:**
- **Android gamepad input** (`voxygen/android/app/src/main/java/com/amalgam/shatteredrealms/AmalgamActivity.java`, `voxygen/android/glue/src/lib.rs`, `voxygen/android/glue/Cargo.toml`, `voxygen/src/android_pad.rs`, `window.rs`, `pad.rs`, `lib.rs`): the app now uses `AmalgamActivity extends NativeActivity` (manifest `.AmalgamActivity`, Java code on, `classes.dex` in the APK). The Activity registers an `InputManager.InputDeviceListener` (device added, removed and changed), scans pads already connected at start, and forwards joystick key and motion events to Rust over JNI (`nativePadDeviceAdded`, `nativePadDeviceRemoved`, `nativePadKey`, `nativePadAxis`). Rust queues the raw events; the window drains the queue once a frame on the app thread (`Window::fetch_events`). `android_pad.rs` maps Android key codes and axes into the same `PadInput` values the desktop gilrs path produces: A, B, X, Y, LB, RB, LT and RT (key and analog trigger axis with a 0.5 threshold), LS, RS, the four dpad directions (hat axes and key codes combined), Start, Back (Select key and the Android Back key), left stick X/Y, right stick Z/RZ with an RX/RY fallback, and gas/brake as triggers. Y axes are flipped from Android's down-positive values to the pad's up-positive values. On disconnect every held button gets a release event and all four stick axes go to zero. `Window::apply_pad_input` feeds the events through the existing pad layer: the same `ControllerSettings`, `map_controller_input`, game and menu input, remap modes (including the keybind editor), pressed mask and stick dead zone, curve, sensitivity and invert look. On Android `Window` takes the connected state from the bridge, which hides the touch controls while a pad is connected and shows them again on disconnect. The desktop gilrs path is unchanged.
- **Android rumble** (`pad.rs`, `window.rs`, `android.rs`, `AmalgamActivity.java`, `AndroidManifest.xml`): `Window::trigger_rumble` now has an Android branch with the same 80 ms guard (`pad::rumble_ready`) and request merging from s11. `pad::android_amplitude` turns the Hit/Block/Damage strong magnitude into a 1..255 vibrator amplitude. `android_pad::vibrate` calls `AmalgamActivity.padRumble(ms, amplitude)` over JNI: it uses the connected pad's `InputDevice.getVibrator()` when the pad reports a vibrator, else falls back to the phone vibrator with `VibrationEffect.createOneShot`. With no pad it does nothing, exactly like s11. The manifest adds the normal install-time `android.permission.VIBRATE` permission (granted at install, never asked on screen). `Window::fetch_events` now consumes the HUD rumble request (`take_rumble_request`) once per frame, so the s11 Hit/Block/Damage requests actually reach the pad.
- **Pad visual and settings** (`window.rs`, `android_pad.rs`, `phone_pages.rs`): the pressed-button mask from Android events goes to `TouchInput::set_pad_state` every frame, so the Controller tab pad picture lights the buttons held on the phone. Pad settings save and load through the same `PadSettings` / `controller_pad.txt` file (`phone_pages::pad_settings_path`), and the window reloads and applies them every 30 frames as on desktop: remaps, both dead zones, move and look sensitivity and invert look all apply to Android pad input.
- **Safe defaults**: with no pad the Activity sends no connection event, touch controls and touch input are unchanged from s11, and rumble does nothing. No runtime permission is asked. `dispatchKeyEvent` and `dispatchGenericMotionEvent` pass non-pad events to `super` untouched.
- **Phone test doc**: `docs/amalgam/ANDROID_PHONE_TESTS.md` section 0 updated to s12, sections 19 to 22 added (pad connect and touch hiding, sticks and buttons, pad picture/remaps/settings, rumble), and section 14 step 6 marked as fixed in s12.
- `versionCode 12` (versionName 0.1.1). Manifest changes: activity `.AmalgamActivity`, `android:hasCode` removed, `VIBRATE` permission. Gradle: versionCode 12. Glue crate: `jni = "0.21"`.

**Build (s12):**
- Desktop tests: `s12_tests` 10 passed (Android key code to pad button for all 16 buttons, dpad hat axes and keys, both sticks with dead zone and curve plus RX/RY fallback, trigger axes and buttons, trigger key plus axis combine, disconnect releases held buttons and zeroes sticks and shows touch controls again, pad settings save and reload on the phone path applied to controller settings, rumble guard and amplitude), `s11_tests` 15, `hud_layout` 7, `touch_inventory` 14, `inventory_tabs` 4, `phone_pages` 16, `s10_tests` 5, `memory_report::tests` 5, `scene::terrain::memory_tests` 1, `ui::graphic::cache_cap_tests` 1, `soundcache` 3, `veloren-client-i18n` 4. All passed.
- `cargo check -p veloren-voxygen --lib --tests`: passed.
- `cargo ndk -t arm64-v8a -P 26 check -p amalgam-android`: passed (exit 0).
- `cargo ndk -t arm64-v8a -P 26 build -p amalgam-android --profile android-release`: passed in 5m 00s; `libamalgam.so` 74,934,408 bytes copied to `app/src/main/jniLibs/arm64-v8a/`; all four JNI symbols are exported (`nativePadAxis`, `nativePadDeviceAdded`, `nativePadDeviceRemoved`, `nativePadKey`).
- Gradle `assembleRelease`: BUILD SUCCESSFUL in 1m 13s.
- APK: 547,369,198 bytes (522 MiB), sha256 `fd6413de4753e6a30d67317f403b6c111ae6ecde446cafb164b026877ab7efb4`; `zipalign -c -P 16 4` exit 0; `apksigner verify` exit 0; aapt2: versionCode 12, versionName 0.1.1, native-code arm64-v8a, launchable activity `com.amalgam.shatteredrealms.AmalgamActivity`, `VIBRATE` permission; `classes.dex` and `lib/arm64-v8a/libamalgam.so` are in the APK.

**Release and site:**
- Release: `amalgam-android-v0.1.1-s12` (title `Amalgam Android 0.1.1 (Android pad input and rumble, pad picture and settings)`), asset `app-release.apk` 547,369,198 bytes, target `android-port`, range request HTTP 206. URL `https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms/releases/download/amalgam-android-v0.1.1-s12/app-release.apk`.
- Site: production direct-upload deployment 2ca808d1-1482-4f73-8e2c-e01f43b736a4 on project `amalgam-shattered-realms`; live `/download` shows build s12, 522 MiB (547,369,198 bytes) and sha256 `fd6413de...7efb4`; all 16 site files match the source and `config.js` says build s12. Release uploaded through filebin (`amalgam-s12-2027-01-02`, stored as `app-release.zip`) and a temporary Actions workflow, removed afterwards.

**Not done or not verified on a phone:** the whole Android bridge on real hardware with a real pad (InputManager add/remove callbacks, key and axis codes per pad model, JNI callbacks while the game runs), touch hide and return, the Controller tab picture lighting from pad events, remap and settings save/reload from the Controller tab, pad vibrator rumble and phone vibrator fallback, the 80 ms guard on the phone, and the no-pad s11 behaviour. No screenshots were taken and no emulator was used.


### 9.16 s13: touch inventory, phone keyboard, touch settings, pad connect picture, merged branches

- **Merge**: `android-port` (`24e2233`, which merges `android-port` `8ca5e01` into `e9bf134`) was merged with `amalgam-rebrand` at `0e50534` (overworld pages) in the clean worktree `.merge-test`. The merge commit is `3651955` on branch `s13-merge`, with follow-up `178f46e` (recipe search lowercases the query; Settings default key is `<` because Mods uses F10). The 9 conflict files and fixes:
  - `hud/bag.rs`, `hud/inventory_tabs.rs`, `hud/settings_window/mod.rs`, `hud/map.rs`: kept `0e50534` (eight exact tabs, recipe browser, five-tab settings page, page art, map page art).
  - `lib.rs`: kept both `overworld_pages` and `overworld_sprites`.
  - `hud/mod.rs`: kept the Android `touch_open_keybinds` branch on `HubAction::OpenKeybinds`; PC uses `SettingsTab::Controls`. Added `Show::recipe_pins`, `Hud::bag_motion` and `Hud::settings_motion`, `BagManager`/`SettingsWindow` motion args, removed the old map `hearthwake_stage` arg, and handled `BagEvent::CraftRecipe` and `BagEvent::TogglePinRecipe`. Module list merged (`recipe_browser`, `motion`, `ui_icons`, `toast`).
  - `hud/esc_menu.rs`: Settings opens `SettingsTab::Game` (old `Touch`/`Interface` variants no longer exist).
  - `menu/main/ui/mod.rs`: kept Android `world_bg` for world select and added `page_bg_quests` for Home on desktop and Android.
  - `run.rs`: kept the `App` handler and `st_begin` timers, and added `IntroState` on top of `MainMenuState`.
  - Removed `QuestLog` from the PC keybinds category match because this tree has no `GameInput::QuestLog`. The overworld-pages quest log panel UI is not wired (known gap).
- **Touch inventory (s13)** (`touch_bag.rs`, `maintain_phone_bag` in `hud/mod.rs`, `touch.rs`): the phone bag fills the screen with eight big tabs (Items, Craft, Gear, Recipes, Skills, Map, Mods, Setup). Drag stacks between slots to move, swap or merge; long press about 0.6 s and release to pick up half; tap a slot to place; select and tap DROP to drop a stack or half; drag on empty space to scroll; tap the search box on Craft and Recipes to open the Android keyboard and filter. Geometry and hit tests cover 720x1600 and 1600x720. **Limit:** on Android the s13 phone bag's Setup tab is a list and does not open settings or keybinds. Touch settings open from the pause menu Settings button; touch keybinds open from Settings, Controls, then Open on Touch keybinds.
- **Phone keyboard (s13)** (`android_keyboard.rs`, `AmalgamActivity.java`, `menu/char_selection/ui.rs`, chat box): the character name field and the chat box open the Android system keyboard, take typing, show the text in the field, and close on Done or Back without shifting the screen. Search boxes in the bag and settings use the same path. Conflict with a keyboard that is open does not send or pause.
- **Touch settings (s13)** (`phone_settings_touch.rs`, `maintain_phone_settings`, `phone_pages.rs`): five tabs (Game, Graphics, Audio, Controls, Phone) work by finger: drag to scroll, tap to toggle or step, drag sliders, search with the phone keyboard. Rows are at least 48 dp at 720x1600 and no row is cut off.
- **Pad picture (s13)** (`android_pad.rs`): connect and disconnect events update the pad name (`PAD: <NAME> - HOLD BTN`, cut to fit, or `NO PAD CONNECTED: PAIR ONE IN BLUETOOTH`), and real button and axis events light the matching button on the pad picture. A connect event lights the pressed button in the new test.
- **Tests (s13, final merged tree)**: desktop `veloren-voxygen` lib suite 205 passed, 0 failed. `s13_tests` 21 passed (touch_bag 10, phone_settings_touch 4, android_keyboard 5, android_pad 2). Existing suites: touch_inventory 14, inventory_tabs 4, phone_pages 16, hud_layout 7, s11_tests 15, s12_tests 10, cache_cap_tests 1, soundcache 3, toast 2. The merged recipe browser, keybinds page, settings control and motion tests also pass.
- **Build (s13)**:
  - Android check `cargo ndk -t arm64-v8a -P 26 check -p amalgam-android`: exit 0.
  - Native release `cargo ndk -t arm64-v8a -P 26 -o voxygen/android/app/src/main/jniLibs build --profile android-release -p amalgam-android`: exit 0 in 3m 41s. `libamalgam.so` 75,852,056 bytes, ELF64 AArch64, stripped, exports `nativeKeyboardText`, `nativeKeyboardDone`, `nativeKeyboardCancel`, `nativePadKey`, `nativePadAxis`, `nativePadDeviceAdded`, `nativePadDeviceRemoved`.
  - Gradle `assembleRelease`: BUILD SUCCESSFUL in 2m 56s (48 tasks). APK `app-release.apk` 547,904,122 bytes (523 MiB), sha256 `46f1bbf62c2c9485fa31fdd97b329b92f469906d5a0e97d298f45fd649e2cc18`.
  - `aapt2 dump badging`: package `com.amalgam.shatteredrealms`, versionCode 13, versionName `0.1.1`, minSdk 26, targetSdk 36, activity `com.amalgam.shatteredrealms.AmalgamActivity`.
  - `zipalign -c -P 16 -v 4 app-release.apk`: Verification successful. `apksigner verify --verbose`: Verifies, APK Signature Scheme v2 true.
- **Release and site (s13)**:
  - Release: `amalgam-android-v0.1.1-s13` (title `Amalgam Android 0.1.1 (Touch inventory, phone keyboard, touch settings, pad picture)`), asset `app-release.apk` 547,904,122 bytes, target `android-port`, range request HTTP 206. URL `https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms/releases/download/amalgam-android-v0.1.1-s13/app-release.apk`.
  - Site: production direct-upload deployment `0aff125e-d940-49cc-b476-ffadf2c7f0f9` on project `amalgam-shattered-realms`; live `/download` shows build s13, 523 MiB (547,904,122 bytes) and sha256 `46f1bbf6...2cc18`; all 16 site files match the source and `config.js` says build s13. Release uploaded through filebin (`amalgam-s13-2027-01-02`, stored as `app-release.zip`) and a temporary Actions workflow, removed afterwards.
- **Branches**: `s13-merge` and `android-port` are pushed to `origin`. `amalgam-rebrand` was not moved this round (another chat owns it and the diverged remote); fast-forward it to the tip of `s13-merge`. `android-port` `8ca5e01` and `0e50534` are both ancestors of the merge commit `3651955`.
- **Not done or needs the phone (s13)**: the s13 items on real hardware (touch bag drag, split, drop and search; name and chat keyboard; touch settings rows at 720x1600 and 1600x720; pad connect event and lit button on a real pad), plus the earlier s6 to s12 phone checks. The phone bag Setup tab does not open settings or keybinds yet. The overworld-pages quest log panel UI is not wired. No phone, emulator or screenshot was used.
---

---

## 7. What is next

1. Install `app-release.apk` (s13) on the phone and follow `docs/amalgam/ANDROID_PHONE_TESTS.md` step by step. Send the newest game log and `startup.log` if something fails.
2. Fix what the phone test finds.
3. Optional: download-on-first-run to cut APK size.
4. Real HTTPS server/auth addresses and login on the phone.

**Needs from David:** install the release APK on the phone and send back the boot log and newest game log, plus what works or fails with touch, sound and pause/resume. No answer is needed to continue other work.
