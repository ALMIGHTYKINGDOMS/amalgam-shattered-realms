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

**Build (s5):**
- `cargo ndk -t arm64-v8a -P 26 check -p amalgam-android`: passed (5 warnings: pre-existing ones plus unused imports; no errors).
- `cargo ndk -t arm64-v8a -P 26 build -p amalgam-android --profile android-release`: passed; `libamalgam.so` copied to `app/src/main/jniLibs/arm64-v8a/` (75,178,856 bytes) before the Gradle build.
- Gradle `assembleRelease`: BUILD SUCCESSFUL.
- APK: 547,613,946 bytes (522 MiB), sha256 `de6d1d6dec880896dadbb2c7b71a1854835abe32b6bd9db411d3aab33528b907`; `zipalign -c -P 16 4` exit 0; `apksigner verify` OK; `aapt2`: versionCode 5, versionName 0.1.1, minSdk 26, targetSdk 36, `native-code: arm64-v8a`.
- Desktop unit tests: `cargo test -p veloren-voxygen --lib hud_layout` 5 passed; `quality` 4 passed (after the picker fix above).

**The log file to send if it still hangs:** `files/userdata/amalgam/startup.log` (app-private: `Android/data/com.amalgam.shatteredrealms/files/userdata/amalgam/startup.log`, or from the crash/startup info). It keeps the last 200 lines and ends with the step that was running.

**Not verified:** nothing here ran on a phone or emulator. The early loading font, the spinner, the atlas speed-up and the real cause on the Moto 5G still need the phone test.

### 9.9 Round 4: phone memory report and memory cuts

**Hard target:** total resident memory 2 GB or less on the old 4 GB phone class. High end phones keep the full settings.

**Memory report in the run log** (`voxygen/src/memory_report.rs`, `run.rs`):
- One line: `MEMORY REPORT [stage]: rss=X MiB (N bytes) | largest: ... | shadow_freed_total=X MiB in N chunks`.
- Logged at the menu (`Title`), at world load (first `Session` frame) and after 10 minutes in a world. On Android the line also goes to `startup.log`; on desktop it goes to the normal info log.
- Resident memory (RSS) comes from `/proc/self/statm` on Android/Linux and from `GetProcessMemoryInfo` working set on Windows (new `windows-sys 0.59` dependency, Windows only).
- Named allocators, sorted by size (top 4 printed): terrain chunks, terrain shadow chunks, language banks, sound cache, decoded UI images, UI texture cache.

**Measured numbers (release build, headless desktop, base pack assets only, 945 base sound files, no optional packs):**

| Stage | Resident memory | Largest allocators |
|---|---|---|
| Test process baseline | 20.9 MiB | none loaded |
| Menu proxy (English + localization list) | 52.9 MiB (55,476,224 bytes) | language banks 2.1 MiB |
| World-load proxy (all 945 base sound files loaded through the bounded cache) | 74.5 MiB (78,073,856 bytes) | sound cache 16.7 MiB, language banks 2.1 MiB |
| 10 minutes in a world | needs the phone | needs the phone |

The headless proxy has no window, renderer, terrain meshes, GPU textures or world state. The real menu/world/10-minute numbers must come from the phone.

**Cuts, before and after:**

| Cut | Before | After | Saved |
|---|---|---|---|
| Unselected language banks | 56.0 MiB (36 installed languages kept in the global asset cache; 2x raw `.ftl` bytes estimate) | 2.1 MiB (chosen language only, 1 loaded; freed when dropped) | 53.9 MiB |
| Sound cache (decoded SFX) | 351.0 MiB (945 base files decoded, unbounded) | 16.7 MiB kept (47 sounds in the 24 MiB LRU cap, 898 evictions) | 334.3 MiB |
| Terrain shadow chunks far behind the player | Removed chunks kept as sun-shadow casters for the whole session (no distance cap) | Kept only within 8 chunks of the player focus (max 289 chunk positions, 17x17); the rest are freed with meshes and atlas refs; per-chunk bytes tracked | Real freed bytes are in the run-log report; needs the phone |
| UI texture cache | `cache_map` and unique GPU textures unbounded | Max 48 unique GPU textures and 2048 total entries, least recently used evicted and freed; decoded UI image bytes tracked | Unique textures are counted by bytes; 48 512x512 RGBA textures = 48 MiB max |

Notes on the cuts:
- Language banks now load with `load_owned` instead of the global asset cache, so a language that is not chosen can be dropped and a switch does not keep the old language.
- Streaming music is not kept in the sound cache. Sound bytes are tracked as decoded PCM plus a small overhead.
- Terrain shadow chunks are pruned in `Terrain::maintain`; the test checks the 8-chunk range and the byte accounting.
- The UI atlas allocator (`SimpleAtlasAllocator`) cannot free a single atlas slot, so evicting an atlas entry drops the map entry; unique textures are removed and freed. Atlas placements still count toward the 2048 entry cap.
- Also fixed: the duplicate FTL key `hud-realm-mob-frostmere_yeti-name` in 43 locale `boss.ftl` files (second copy removed), so the client i18n tests pass.

**4 GB phone ceiling:** `PHONE_4GB_WORLD_LOAD_CEILING_BYTES = 1024 * 1024 * 1024` (1 GiB, 1,073,741,824 bytes), set in `voxygen/src/memory_report.rs`.
- The test `memory_report::tests::world_load_base_pack_memory_under_phone_ceiling` fails if RSS after the base-pack world-load proxy (English, localization scan and all 945 base sound files) goes above 1 GiB. Measured: 74.5 MiB, about 13.7x below the ceiling.
- 1 GiB leaves room for the renderer, terrain and GPU textures on the phone while staying under the 2 GB total target. The headless test is a proxy; confirm the real world-load RSS on the phone.

**Checks run (Round 4):**
- `cargo test --release -p veloren-common-assets --lib`: 18 passed.
- `cargo test --release -p veloren-client-i18n --lib`: 5 passed.
- `python -m unittest scripts/android/test_asset_packs_manifest.py`: passed.
- `cargo test --release -p veloren-voxygen --lib asset_packs::tests`: 11 passed.
- `cargo test --release -p veloren-voxygen --lib memory_report::tests`: 5 passed.
- `cargo test --release -p veloren-voxygen --lib audio::soundcache::tests`: 3 passed.
- `cargo test --release -p veloren-voxygen --lib scene::terrain::memory_tests`: 1 passed.
- `cargo test --release -p veloren-voxygen --lib ui::graphic::cache_cap_tests`: 1 passed.
- `cargo ndk -t arm64-v8a -P 26 check -p amalgam-android`: passed (6 warnings in veloren-voxygen, no errors).

**Still needs the phone:**
- Build/install an APK with the Round 4 code (not published in this round), start to the menu, load a singleplayer world and stay 10 minutes, then read the three `MEMORY REPORT` lines (logcat or `files/userdata/amalgam/startup.log`).
- Send the RSS numbers and the named largest allocators at each stage. Check that world load and 10 minutes stay at or under 2 GB total and under the 1 GiB world-load ceiling.
- The real terrain shadow freed bytes, UI texture cache entries/bytes and base-pack start on the 4 GB phone can only come from the phone.

### 9.10 Round 5: sound on demand, music streaming, ETC2 textures, mesh accounting, start-up profile and combined test APK

All Round 5 work is on branch `android-hardening` only. `android-port` was not merged, rebased or pushed.

**1. Sound on demand (decode on first play, drop at world unload)**
- The trigger manifest only lists sound ids. Base sound files are indexed at load and decoded when a sound is first played, then kept in the existing 24 MiB LRU cache. A second play is a cache hit (no decode).
- Leaving a world (`Session` -> any other state, suspend or exit) calls `soundcache::unload_world_cache()` and drops the decoded table. `RunMemoryTracker::tick` also calls it on the state change.
- Measured (base pack, 945 `.ogg` files):

| | Before (Round 4) | After (Round 5) |
|---|---|---|
| Sounds decoded at world load | 945 files (all base sounds; 351.0 MiB decoded total) | 0 files; cache 0 sounds / 0 bytes |
| World-load proxy RSS (headless) | 74.5 MiB | 54.8 MiB |
| First play | decoded earlier at load | 1 sound decoded on first play (91.5 KiB for `stepgrass_1`); second play cache hit |
| Cache cap | 24 MiB LRU (47 sounds, 16.7 MiB kept, 898 evictions when all 945 played) | 24 MiB LRU, same cap kept |
| World unload | table stayed in memory | 0 sounds / 0 bytes left after unload |

Saving: no sound decode at world load (up to 351 MiB of decoded PCM avoided; 19.7 MiB lower world-load proxy RSS in the headless test). The phone must confirm the real RSS drop.

**2. Music streaming**
- Music and ambience use `StreamingSoundData::from_file` on the resolved pack file (override pack dirs, `VELOREN_ASSETS_OVERRIDE`, then `ASSETS_PATH`); the old in-memory `StreamedOggSound` was removed. No decoded track is held in memory; file bytes in RAM are tracked as 0.
- Measured headless (mock audio backend, `veloren_title_tune.ogg`): file 0.46 MiB, full static decode 14.47 MiB, stream peak RSS delta 0.28-1.47 MiB across runs (1.9-10.2% of the full decoded track), file bytes in RAM 0. Before: the whole track was decoded into memory (14.47 MiB for this track).

**3. Phone texture compression and quality setting**
- New pure-Rust ETC2 RGBA8 encoder/decoder in `voxygen/src/render/texture_compress.rs`: 16 bytes per 4x4 block = 1 byte per pixel (one quarter of RGBA8), 8-byte EAC alpha block + 8-byte ETC color block (individual and differential modes).
- Phone (`target_os = "android"`) with the `TEXTURE_COMPRESSION_ETC2` device feature (now requested in the renderer) uploads ETC2 RGBA8 at the scaled size. PC and any GPU without ETC2 keep the lossless RGBA8 path unchanged.
- Texture quality setting `Full` / `Half` / `Low` (`GraphicsSettings::texture_quality`): divisor 1 / 2 / 4, dimensions rounded up to a multiple of 4. Low is the default on a 4 GB phone: the quality preset maps Low -> texture Low, Medium -> Half, High -> Full. The touch settings window has Full / Half / Low buttons (applies on restart).
- Encoder roundtrip test (64x64 with cutout alpha): 16 KiB RGBA8 -> 4096 bytes ETC2 (4.00x smaller), mean absolute error RGB (2.6, 2.6, 1.9), alpha 0.1, max error RGB 8 / alpha 1.
- Memory for the library terrain atlas (2304x1728) plus the 3 card atlases:

| Setting | Bytes in GPU memory | Saved vs lossless RGBA8 |
|---|---|---|
| Lossless RGBA8 (PC / no ETC2) | 48.56 MiB | 0% |
| Phone ETC2 Full (1/4) | 12.14 MiB | 75.0% |
| Phone ETC2 Half (1/16) | 3.04 MiB | 93.8% |
| Phone ETC2 Low (1/64) | 0.76 MiB | 98.4% |

The run-log `MEMORY REPORT` has a `gpu textures (... quality ..., X MiB saved vs RGBA8)` entry with the real uploaded bytes; the full-game saving needs the phone.

**4. Mesh and vertex memory**
- `memory_report.rs` now tracks every `Model` and `DynamicModel` GPU vertex buffer by vertex stride (`gpu mesh buffers (N models, M freed total): X MiB` in the report) with a `Drop` counter. Accounting test: 2 allocations 6 KiB, free 4 KiB -> 1 model, 2048 bytes left, 1 freed, 4096 bytes freed.
- Cuts: when a terrain chunk leaves the live set its fluid mesh is freed at once and removed from the shadow chunk's tracked bytes (shadow casting only needs the opaque model). When a live chunk is inserted at a position that still has a shadow chunk, the old shadow chunk (and its mesh) is dropped, so there is no per-chunk duplicate mesh. Shadow chunks are already pruned beyond the 8-chunk fence (max 289 positions); now their freed meshes are counted. Trees and plant cards already use one shared `Model` rebuilt on change, and all voxel sprite blocks share one `SpriteVerts` vertex buffer; no new per-block-type buffer was needed.
- Before/after: before there was no GPU mesh accounting, shadow chunks kept the fluid mesh and a re-inserted chunk could leave a duplicate shadow mesh; after the fluid and duplicate shadow meshes are freed and counted. Real GPU vertex bytes must be read from the phone report.

**5. Start-up profile (phone path, headless)**
- New `voxygen/src/startup_profile.rs` times registry (class paths, races, cosmetics), textures (terrain atlas with the Low phone preset), sounds (trigger manifest; no sound decode), fonts (English language + UI fonts), shaders (all shader sources), world (spots manifest + tree/plant atlases) and prints `STARTUP PROFILE (phone path, headless): ... | total=... | slowest=...`.
- First run: `registry=21.2ms textures=3679.6ms sounds=4.8ms fonts=73.8ms shaders=45.8ms world=10.1ms | total=3835.3ms | slowest=textures (3679.6ms)`.
- Fix (easy part): the terrain atlas build (slowest stage, 96% of total) now decodes PNG tiles with up to twice the steady-state thread cap during that start-up step only (4 threads for the Low 2-thread cap, limited by real cores); the short-lived pool is dropped after the atlas is built. The steady-state preset cap is unchanged.
- After fix: 3 back-to-back runs on a quiet host gave `registry=10.9-12.8ms textures=2579.3-2645.8ms sounds=2.1-2.5ms fonts=48.1-54.4ms shaders=5.3-7.3ms world=3.8-5.2ms | total=2654.8-2724.8ms`; example line: `registry=12.8ms textures=2637.4ms sounds=2.3ms fonts=48.1ms shaders=5.3ms world=5.2ms | total=2711.2ms`. Runs while other cargo builds were running gave 5023-5106 ms for textures (total 5285 ms), so host load changes the numbers a lot. Textures are still the slowest stage (about 28-30% faster than the first run when the host was quiet); real phone step times are in `startup.log` (`STEP done: ... in N ms`).

**6. Combined test APK script**
- New `scripts/android/build_test_apk.py <branch>`: creates a throwaway detached `git worktree`, merges `android-hardening` then `android-port`, prints every conflicted file and exits 2 on a conflict, patches `versionCode 100` and `versionName '0.1.1-phone-test'` only in that worktree, checks 7 phone test hooks (memory report, run memory tracker, Android startup log, device report, startup profile, sound unload, ETC2 format), builds with `cargo ndk -t arm64-v8a -P 26 ... build --profile android-release -p amalgam-android` and Gradle `assembleRelease -PpackTag=amalgam-android-v0.1.1-phone-test`, copies the APK to `amalgam-phone-test.apk` in the repo root, prints its sha256 and removes the throwaway worktree. It never merges into or pushes any branch. `--dry-run` does the git work, patch and hook checks and prints the build commands without building. Set `GRADLE` if Gradle is not on `PATH` or no wrapper is present.
- Tests (`scripts/android/test_build_test_apk.py`): 4 passed on temporary git repos: clean dry run (merges, version patch, hooks, printed commands, branches unchanged, worktree removed), conflict dry run (prints `MERGE CONFLICT` and `shared.txt`, exit 2, branches unchanged), missing branch, missing phone test hook.

**Phone memory test steps (do this on the phone)**
1. Build the combined APK with the script when `android-port` is ready to merge (from the repo root): `python scripts/android/build_test_apk.py android-hardening --out amalgam-phone-test.apk`. If it prints a merge conflict, send the `CONFLICT <file>` lines back. Do not push anything from the script; it does not push.
2. Install the APK on the phone: `adb install -r amalgam-phone-test.apk`, or copy the APK to the phone and tap it (allow install from this source). The test APK has versionCode 100 and versionName `0.1.1-phone-test`, so it installs over versionCode 5.
3. Start the game and wait for the main menu. Stay there until the menu `MEMORY REPORT` line appears in the log.
4. Load a singleplayer world and stay in it (idle is fine) for 10 minutes so the world-load and 10-minute lines are written.
5. Read the three lines: `adb logcat -d | grep "MEMORY REPORT"`, or send the file `files/userdata/amalgam/startup.log` (app-private: `Android/data/com.amalgam.shatteredrealms/files/userdata/amalgam/startup.log`). The three lines start with `MEMORY REPORT [menu]:`, `MEMORY REPORT [world load]:` and `MEMORY REPORT [10 minutes in world]:`. Each line shows `rss=X MiB (N bytes)`, the top 6 named allocators (`largest: ...`) and `shadow_freed_total=...`. On the phone, the `gpu textures` entry also shows `quality Full/Half/Low` and `X MiB saved vs RGBA8`; the `gpu mesh buffers` entry shows model count and bytes; `sound cache` should show 0 sounds at world load.
6. Pass numbers: all three lines must have `rss` at or below **2048 MiB** (2 GB total target), and the `world load` line must be at or below **1024 MiB** (1 GiB, `PHONE_4GB_WORLD_LOAD_CEILING_BYTES = 1,073,741,824 bytes`). With room to spare means `world load` well under 1024 MiB and the 10-minute line under 2048 MiB; the 10-minute line is the long-run check (chunks, sounds and textures after play). Send all three lines back even if they pass.
7. Also check the start-up steps in `startup.log` (`STEP done: ... in N ms`, total and slowest) to confirm the headless start-up profile on the phone.

**Checks run (Round 5):**
- `cargo test --release -p veloren-common-assets --lib`: 18 passed.
- `cargo test --release -p veloren-client-i18n --lib`: 5 passed.
- `python scripts/android/test_build_test_apk.py`: 4 passed.
- `python -m unittest scripts/android/test_asset_packs_manifest.py`: passed.
- `cargo test --release -p veloren-voxygen --lib` groups: `asset_packs::tests` 11, `memory_report::tests` 7, `audio::soundcache::tests` 6, `render::texture_compress::tests` 3, `quality::tests` 5, `scene::terrain::memory_tests` 1, `ui::graphic::cache_cap_tests` 1, `startup_profile::tests` 1, all passed.
- `cargo ndk -t arm64-v8a -P 26 check -p amalgam-android`: passed (6 warnings in veloren-voxygen, no errors).

**Tested headless, not on the phone:** sound decode-on-first-play timing/cache/unload, music stream peak with a mock audio backend, ETC2 encoder roundtrip and setting/format selection, texture memory per setting, GPU mesh accounting and free logic, start-up profile timings, the combined APK script dry run and conflict cases.

**Still needs the phone:** the real menu/world-load/10-minute RSS numbers, real ETC2 texture upload and visual check (artifacts/quality at Full/Half/Low; GPU driver accepts `Etc2Rgba8UnormSrgb`), real GPU mesh/texture byte counts, real start-up step times, the first-play sound click/load latency and music streaming stability, and an actual release APK build of the combined script (not run here; no APK built or published in this round).

### 9.11 Round 6: headless soak, smaller phone base pack, deferred atlases

**A. Headless 10-minute soak (`voxygen/src/soak.rs`, feature `singleplayer`)**
- New test `soak::tests::headless_ten_minute_soak` starts a real singleplayer server on a temporary save (base pack or installed optional packs), ticks the server and a simulated client terrain stream for 10 simulated minutes, plays sounds through the on-demand cache and prints the normal `MEMORY REPORT` line for every minute.
- Soak crash fixed: `comp::TechEra`, `comp::ClassPath`, `comp::Race`, `comp::Outfit` and `comp::CharacterCreation` were missing from the shared ECS registration in `common/state/src/state.rs`. Server systems (`tech_era::Sys`, `boss::Sys`, `class_path::Sys`, `persistence::Sys`) write or read them, so shred panicked on the first dispatch (`fetch_mut` in `shred/src/world/mod.rs:469`). All five are registered now.
- Server system order: `terrain::Sys` is added before `boss::Sys` (its dependency), and `server/src/sys/mod.rs` has a test that builds the full dispatcher list.
- Status: the panic cause is fixed in code; the soak test still needs a release build run on a machine with the voxygen test target (not run in this worktree; disk was full).

**B. Phone base pack (`scripts/android/asset_packs.py`, `asset_packs.json`)**
- The 8,352 overworld library terrain PNGs (18.91 MB) are replaced in the phone base pack by 9 precompiled ETC2 terrain atlas files (20.86 MB) in `voxygen/texture/overworld_library/precompiled/`.
- Only the base UI fonts stay in the base pack; other fonts and licenses move to `extra_languages`.
- Base pack uses deflate level 9: 126.81 MB raw / 24,420 files (was 167.42 MB / 32,789 files before ETC2 and font rules; the optional `high_resolution_textures` pack shrinks as its library PNGs are no longer needed).
- `scripts/android/test_round6_pack.py` checks the pack (ETC2 entries, font split, size limits).

**C. Start-up and memory work**
- Plant card atlas is built on the first world use (`voxygen/src/scene/plants.rs`), not at start-up; tree card atlases and terrain texture decode use the same deferred path and the improved thread cap in `texture_pack.rs`.
- Hot sounds are decoded once at world start so the first play is a cache hit (`voxygen/src/audio/sfx/mod.rs`, `soundcache.rs`).
- `memory_report.rs` exposes `allocator_snapshot()` so the soak can print per-minute growth per allocator; GPU texture compression uses the ETC2 path from Round 5; renderer changes add the ETC2 device feature request and texture upload path.

**Checks run (Round 6):**
- `python -m unittest scripts/android/test_round6_pack.py`: 6 passed.
- `python scripts/android/test_build_test_apk.py`: 4 passed.
- `python -m unittest scripts/android/test_asset_packs_manifest.py`: 4 passed.
- `cargo` checks and the headless soak were not run in this worktree (no build target and low disk). Run `cargo test --release -p veloren-voxygen --features singleplayer --lib soak::tests::headless_ten_minute_soak -- --ignored --nocapture` when a build machine is free.

**Still needs a build/run:** headless soak pass with base pack and with optional packs, real phone RSS numbers from the Round 6 APK, and `cargo ndk -t arm64-v8a -P 26 check -p amalgam-android` again after the Round 6 voxygen changes.

---

## 7. What is next

1. Install `app-release.apk` (s5) on the phone. It should show a moving loading screen with the step name and timer instead of a black screen. If it still hangs, send `files/userdata/amalgam/startup.log` (last 200 lines: the last line names the step where it stopped).
2. Fix what the phone test finds.
3. Optional: download-on-first-run to cut APK size.
4. Real HTTPS server/auth addresses and login on the phone.
5. Build an APK with the Round 4/5 memory report and cuts (use `python scripts/android/build_test_apk.py android-hardening` when `android-port` is ready), then read the menu, world-load and 10-minute `MEMORY REPORT` lines on the phone and check them against the Round 5 pass numbers (9.10).
6. Run the Round 5 phone memory test in section 9.10 and send the three `MEMORY REPORT` lines plus the `startup.log` step times.

**Needs from David:** install the release APK on the phone and send back the boot log and newest game log, plus what works or fails with touch, sound and pause/resume. No answer is needed to continue other work.
