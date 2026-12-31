# Amalgam: The Shattered Realms - platform port plan: PC, Android, iOS, and more

**Date:** 2026-12-30
**Baseline:** HEAD `f8e018e` plus this pass
**Companions:** [GAME_AUDIT_AND_PLAN.md](GAME_AUDIT_AND_PLAN.md) (build and release gates), [RPG_REMAKE_BLUEPRINT.md](RPG_REMAKE_BLUEPRINT.md) (what the game still needs), [TECH_ROADMAP.md](TECH_ROADMAP.md) (section 5.10 covers launcher, packaging, and platform), [ROADMAP.md](ROADMAP.md) (launch gates), [EXPANSION_LIBRARY.md](EXPANSION_LIBRARY.md) (reach and accessibility items), [OPERATIONS.md](OPERATIONS.md) (ownership).

This document answers one question: **how do we make Amalgam playable on PC, Android phones (APK), iPhones and iPads (iOS), and other platforms?** It audits the code as it is today, lists every blocker with evidence, and gives the work in dependency order with gates and size estimates.

**Short answer:** the PC half is close. The source builds and links on Windows. Release packaging and a clean-machine test are the remaining steps. Android, iOS, web, and consoles need a real port of a desktop-first engine. None of that port exists in the repository today, and it cannot be produced and checked on a Windows machine with no Android NDK and no Apple tools. Section 5 is honest about what this pass did and did not do.

---

## 0. Status in one page

| Target | Runs today? | What is missing | Planning effort | Status |
|---|---|---|---|---|
| **Windows PC** | Yes, from source. Debug binaries build and link; this pass built the release client, server, and account service and packed a portable zip that passed smoke tests (section 5) | Signed installer (the NSIS script exists; NSIS is not installed on this machine), clean-machine install, GUI launch, and join test, a grouped download | 2-4 pd (Windows share of Phase 0) | **Nearly ready** |
| **Linux PC / Steam Deck** | Source only. Nix packaging files exist; the Linux build is not tested here | Linux CI build proof, tarball or AppImage, handheld preset (720p target, FPS cap, controller-only flow) | 4-8 pd | **Needs packaging and proof** |
| **macOS** | Source only. Not built or tested here | Mac hardware or runner, `.app` bundle, code signing and notarization, Apple Developer account ($99/year) | 3-6 pd + account | **Needs Mac and packaging** |
| **Android (APK/AAB)** | No | Full mobile port: app lifecycle, precompiled shaders, touch controls, mobile UI, asset packaging, audio, build chain; no NDK on this machine | 30-60 pd for a playable alpha | **Needs port** |
| **iOS (iPhone/iPad)** | No | The same shared mobile port, plus Mac with Xcode, Apple account, App Store review rules; no JIT or dynamic code allowed | 15-30 pd after the shared mobile work | **Needs port and Mac** |
| **Web browser (WebGPU/wasm)** | No | Separate port: Rust to wasm, winit web, wgpu WebGPU, replace native-only crates, stream 427 MB of assets | 40-80 pd | **Separate track, later** |
| **Consoles** | No | Platform holder approval, dev kits, NDA, port studio, age ratings | Not estimated | **After 1.0 and Gate 4.5** |
| **Cloud streaming (phone stopgap)** | No | A hosted PC instance plus a touch gamepad client; monthly server cost | Business decision | **Optional shortcut for phones before a native port** |

`pd` = core person-days: one day of work for one person. Ranges cover design, code, and testing; they exclude store fees, hardware, and long device testing. They are planning ranges, not promises.

**This machine (measured 2026-12-30):**

- **Has:** Windows with MSVC, pinned Rust `nightly-2026-06-13`, Ninja, a native `shaderc` library, Java 25 (Temurin), and an Android SDK with platforms 34, 35, 36, 37.0, build-tools 34.0.0 and 36.0.0, platform-tools (`adb`), cmdline-tools, emulator, and accepted licenses. 58 GB disk free.
- **Lacks:** the Android NDK (`Sdk/ndk` is empty), Rust Android targets, `cargo-ndk` or `cargo-apk`, `gradle` on `PATH`, any Apple hardware or Xcode, a connected test phone, and wasm tooling (`wasm-bindgen`, `wasm-pack`, `trunk`).
- **Built this pass:** the Windows release client (77 MB), server (47 MB), and account service (2.4 MB), packed into a portable zip and smoke-tested from an extracted copy (section 5).

---

## 1. Measured platform audit

What the engine actually does today, layer by layer.

| Layer | What the code does now | Evidence | Ready for phones or web? |
|---|---|---|---|
| Window and event loop | `winit` 0.30.12. `EventLoop::new()` in the window setup; the game runs through `event_loop.run(closure)` (the old closure API, marked deprecated). Window attributes apply the Wayland app name to **every** target that is not Windows or macOS. No Android `AndroidApp`, resume, or back-button glue. | `voxygen/src/window.rs` (`Window::new`), `voxygen/src/run.rs` | **No.** Android needs the winit `ApplicationHandler` path and lifecycle events; iOS needs safe-area and rotation handling; the Wayland attribute line must be gated. |
| Renderer | `wgpu` 27 with the `spirv` and `glsl` features. Shaders are GLSL compiled to SPIR-V **at runtime** by the native C++ `shaderc` library. Windows links `shaderc` through `SHADERC_LIB_DIR` or builds it from source with `--features shaderc-from-source`. | `voxygen/Cargo.toml`, `voxygen/src/render/renderer/compiler.rs` | **No.** `shaderc` is hard to ship on Android, iOS, and wasm. Shaders must be precompiled at build time into SPIR-V (or translated to WGSL) and the runtime compiler made optional. Then test Vulkan (Android), Metal (iOS), GLES (low-end Android), and WebGPU (web). |
| Audio | `kira` 0.12 with `cpal`, `symphonia`, `ogg`, and `vorbis`. | `voxygen/Cargo.toml`, `voxygen/src/audio/mod.rs` | **Unproven.** Needs Android and iOS audio backend tests, suspend and resume handling, interruption handling, and a web audio path. |
| Gamepad | `gilrs` 0.11 created at window start, with a clean "unsupported on this platform" fallback. | `voxygen/src/window.rs` | **Not a touch substitute.** Gamepads work on desktop and some Android phones; iPhones need native controller work or touch. |
| Touch input | `WindowEvent::Touch` is converted to UI touch input in `ui/event.rs` (conrod conversion) and `ui/ice/winit.rs` (iced), and `ui/mod.rs` forwards touch to the UI, so some widgets may respond to taps (not device-tested). Gameplay has no touch path: movement, camera, attack, block, roll, jump, interact, hotbar, and chat read keyboard, mouse, or gamepad input (`GameInput`). | `voxygen/src/ui/event.rs`, `voxygen/src/ui/mod.rs`, `voxygen/src/ui/ice/winit.rs`, `voxygen/src/game_input.rs` | **No.** Menus and widgets may react to taps, but a player cannot move or fight on a phone. A virtual stick, action buttons, drag-to-look, tap-to-interact, and a touch-friendly HUD layout are new work. |
| UI scaling and layout | A `ui_scale` setting exists (default relative to a 1920x1080 window), plus per-window settings. | `voxygen/src/settings/interface.rs` | **Partial.** No safe-area or notch handling, no small-screen HUD presets, no minimum touch-target pass, and no mobile keyboard (IME) flow for login and chat. |
| Platform feature flags | Default features: `singleplayer`, `native-dialog`, `plugins`, `discord`, `simd`, plus `hot-reloading` and `egui-ui`. The credential store has a real backend only on Linux. | `voxygen/Cargo.toml`, `voxygen/credentialstore/src/lib.rs` | **No.** `discord-sdk` and `native-dialog` are desktop-only. `plugins` (wasmtime) and `hot-reloading` (dynamic libraries) conflict with iOS store rules. Mobile needs its own default feature profile. |
| Singleplayer | The `singleplayer` feature embeds the full game server inside the client. The desktop client sizes its tokio thread pool from the CPU core count. | `voxygen/Cargo.toml`, `voxygen/src/main.rs` | **Needs tuning.** A phone can run a small local world, but RAM, heat, and battery need limits, thread caps, and pause-on-suspend. |
| Files, saves, and assets | User data comes from `common_base::userdata_dir()` (falls back to `<exe dir>/userdata`; installed builds should compile with `AMALGAM_USERDATA_STRATEGY=system`; legacy `VELOREN_*` names still work). Assets are searched in `VELOREN_ASSETS`, the executable folder, the repository root, then Linux system paths. | `common/base/src/userdata_dir.rs`, `common/assets/src/lib.rs` | **No.** Android and iOS need app-sandbox paths, and assets must come from the app package or a downloaded asset pack. |
| Content size | `assets/` is 427 MB: `voxygen` 362 MB, `world` 59 MB, `common` 6.2 MB, `server` 80 KB, `credits.ron` 40 KB, `test` 28 KB. Everything is read from files at startup. | `du -sh assets/*` | **No.** Too large to ship raw inside an APK. Needs a size pass (texture and audio compression, drop test data), packaging, and a faster startup path. |
| Build and release | Pinned nightly; release profile uses fat LTO (`lto = true`). CI runs brand, website, auth service, and translation-syntax tests only. No client build job on any operating system. The Windows installer script needs NSIS (not installed here). | `.github/workflows/amalgam-checks.yml`, `Cargo.toml`, `scripts/build-windows-installer.ps1` | **No.** Needs a release build matrix (Windows, Linux, macOS) and mobile toolchains (NDK, Gradle, Xcode, wasm). |

---

## 2. Blocker register: the real work

These are the reasons the game does not run on a phone today, in dependency order.

| ID | Blocker | Why it blocks | Fix | Size |
|---|---|---|---|---|
| **P1** | **Runtime shader compiler** | `shaderc` is a native C++ library invoked at runtime to compile GLSL to SPIR-V. It has no practical Android, iOS, or wasm build in this project, and the Windows build already needs a hand-built native library. | Compile every shader to SPIR-V (or WGSL) at build time and load the binary output at runtime. Keep `shaderc-from-source` only for shader development. Then verify the output on wgpu's Vulkan, Metal, GLES, and WebGPU backends. | L-XL |
| **P2** | **Window, lifecycle, and winit migration** | The client uses the deprecated winit 0.30 closure loop (`event_loop.run`), assumes a desktop window (the Wayland attribute is applied to all non-Windows/macOS targets), and has no Android `AndroidApp`, resume, suspend, or back-button handling. | Move to winit 0.30 `ApplicationHandler`; enable winit's `android-native-activity` (or `android-game-activity`) feature and add the Android entry point and lifecycle events; gate window attributes per target; add iOS rotation and safe-area handling; pause the game when the app leaves the screen. | L |
| **P3** | **Touch gameplay and mobile UI** | Touch events reach the UI event layer (`ui/event.rs`, `ui/mod.rs`) but no gameplay path exists. Movement, camera, attack, block, roll, jump, interact, hotbar, and chat have no touch controls, and mobile widget behavior is untested. | Virtual stick and action buttons, drag-to-look, tap-to-interact, touch hotbar, larger HUD targets, small-screen layout, on-screen keyboard (IME) for login and chat, and an option to hide or move controls. | XL |
| **P4** | **Per-platform feature profiles** | Default features pull desktop-only crates (`discord-sdk`, `native-dialog`) and crates that fight mobile stores: `plugins` (wasmtime JIT) and `hot-reloading` (dynamic libraries) are restricted on iOS. The credential store is implemented only on Linux. | Define target feature sets (for example `desktop` and `mobile`), replace or disable Discord, dialogs, hot-reloading, and plugins on iOS, and add mobile credential storage (or a safe fallback). | M |
| **P5** | **Asset packaging and size** | Assets are 427 MB on disk and found by path search. Android keeps app files in packages; iOS uses bundles. Raw assets would make a very large APK and slow first launch. | Build an asset manifest; ship a small base install and deliver the rest with Play Asset Delivery or download-on-demand (Google Play keeps the base module under a 200 MB compressed limit, and the assets are 427 MB); drop `assets/test`; compress textures and audio; measure install size and cold start on a phone. | L |
| **P6** | **Saves, logs, and sandbox paths** | User data uses `directories-next` and falls back to `<exe>/userdata`. On phones the app must write only inside its own sandbox. | Add a platform data-directory layer (app-private data dir on Android, Application Support on iOS), keep `AMALGAM_USERDATA` overrides (legacy `VELOREN_USERDATA` still works), and add save export and import. | M |
| **P7** | **Singleplayer embedded server on a phone** | The client starts a full game server and sizes its tokio pool from CPU cores. Phones have little RAM, heat limits, and strict background rules. | Cap threads and world size on mobile, pause on suspend, tune memory, and test 30-minute sessions on a mid-range phone. Mobile can also default to the official server for the full world. | L |
| **P8** | **Audio lifecycle** | `kira` plus `cpal` is untested on Android and iOS here; phones interrupt audio for calls, notifications, and app switching. | Verify the `cpal` Android and iOS backends, handle interruptions and resume, and test on real devices. | M |
| **P9** | **Performance, heat, and battery** | The renderer targets desktop GPUs; a phone GPU is far weaker and throttles. The graphics settings already have quality presets with upscale factors, but no mobile-tuned defaults. | Add low-end and mobile presets, resolution scaling, frame-rate cap, shader warm-up, and a memory budget; test on at least two reference phones (one low-end). | L |
| **P10** | **Build chain and CI** | No Android NDK, Rust Android targets, `cargo-ndk`, Gradle wrapper, Xcode project, or wasm toolchain exists here. CI builds no client binaries on any OS. | Install NDK r28 or newer (needed for 16 KB page-size alignment that Google Play requires) and Rust targets; add a Gradle Android project and native build script; add desktop release jobs for Windows, Linux, and macOS; add a macOS runner for iOS; add a wasm build for web. | L |
| **P11** | **Stores, legal, and accounts** | Store releases need accounts, fees, privacy forms, signing, and clean licenses. The asset audit now has no uncredited or noncommercial entries (3 noncommercial models replaced or removed, 72 soundtrack files credited, 8 CC0 placeholders; 2026-12-30); the public title clearance gate is open. See [MONETIZATION_PLAN.md](MONETIZATION_PLAN.md). | Clear asset licenses, record title clearance, add the GPL-3.0 source offer and privacy page to store listings, add in-app account deletion (Apple requires it when accounts can be created in the app; the web portal alone is not enough), pay store fees ($25 once for Google Play, $99/year for Apple), and add store signing and release tracks (internal, closed, open, production). **iOS legal gate:** GPL-3.0 distribution through the Apple App Store is widely treated as incompatible with Apple's terms (the VLC removal precedent); get legal advice before spending on iOS, and consider EU alternative marketplaces or sideloading where allowed. | M + fees |
| **P12** | **Hosted accounts and servers for mobile players** | Defaults point at `http://localhost:8081` and `localhost:14004`; these only work on a developer machine. Phones need HTTPS auth, a real server address, and reconnect after sleep or network change. | Host the account service and official server with HTTPS (already planned in [IMPROVEMENTS.md](IMPROVEMENTS.md) and [SELF_HOSTING.md](SELF_HOSTING.md)); allow cleartext `localhost` only in development builds (Android blocks cleartext HTTP by default since Android 9, and iOS App Transport Security blocks it too); add reconnect handling; add the in-client server directory. | M |
| **P13** | **Device testing** | No Android phone or emulator image, no iPhone or iPad, and no Mac exist for testing in this workspace. | Buy or borrow one mid-range Android phone and one low-end Android phone; use a Mac or cloud Mac for iOS; run a device test matrix for launch, resume, touch, audio, and 30-minute stability. | Hardware |

---

## 3. What each platform needs

### 3.1 Windows PC (near ready)

- Release binaries of the client and server (built in this pass; see section 5).
- A portable zip for players who do not want an installer, plus the NSIS installer script that already exists (`installer/Amalgam-Setup.nsi`, `scripts/build-windows-installer.ps1`). NSIS must be installed on the build machine or in CI.
- A Windows signing certificate to remove SmartScreen warnings. Costs money per year; optional for alpha.
- A fresh-machine test: extract, run `amalgam.cmd`, start singleplayer, join a local server, play 30 minutes, check logs.

### 3.2 Linux PC and Steam Deck

- A Linux CI build (the engine already has Nix packaging files and a desktop entry; `nix/README.md`).
- A tarball or AppImage, the server binary, and the desktop file with icons.
- A handheld preset: 720p target, 40-60 FPS cap, controller-only navigation through menus, readable UI at 7 inches, suspend/resume expectations. Much of this work overlaps with Android (touch is not needed on Deck).

### 3.3 macOS

- A macOS build machine or GitHub macOS runner (this cannot be done on Windows).
- A signed `.app` bundle with the icon and `Info.plist`, hardened runtime, and notarization. Apple Developer Program membership is $99/year.
- Verification of Metal rendering and window behavior. The current code already has macOS-specific handling in the event loop and window setup.

### 3.4 Android (the first mobile target)

Pick Android first. It has the lower entry cost ($25 once), the SDK is already partly on this machine, side-loading an APK is easy for testing, and Android supports Vulkan and GLES plus ordinary file and emulator testing without a Mac.

1. Install the newest NDK r28 or newer with `sdkmanager` (r28+ aligns native code for 16 KB memory pages, which Google Play requires), add Rust targets (`aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`), and install `cargo-ndk` or `xbuild`.
2. Do P1 (precompiled shaders) and P2 (winit `ApplicationHandler` plus Android lifecycle) before the first APK attempt.
3. Create a small Gradle project with a `NativeActivity` wrapper, the Amalgam icon, label, package name (for example `com.amalgam.shatteredrealms`; check Play availability), and the native library built for arm64 and x86_64 first.
4. Do P3 (touch controls), P4 (feature profile), P5 (assets), P6 (paths), P7 (singleplayer limits), and P8 (audio), testing on an emulator and phones.
5. Snapshots: internal APK first, then a signed AAB for a closed track, then open testing, then production. Google Play requires a recent target API level (platforms 35/36 are already installed here) and keeps the base module under a 200 MB compressed limit, so use Play Asset Delivery or download-on-demand for the 427 MB of assets. Development builds may allow cleartext `localhost` with a network security config; real play needs HTTPS.
6. F-Droid or direct APK distribution is possible later; it needs reproducible builds and no proprietary dependencies.

### 3.5 iOS (iPhone and iPad)

Pick iOS after Android shares most of the port work. Everything in P1-P9 applies. On top of it:

- A Mac with Xcode, an Apple Developer Program account ($99/year), signing certificates, provisioning, and App Store Connect.
- A Rust iOS target (`aarch64-apple-ios`) and an Xcode project that embeds the static library and the assets.
- No JIT and no dynamic code loading: disable the `plugins` (wasmtime) and `hot-reloading` features on iOS.
- App Review rules: privacy manifest, data-safety answers, in-app account deletion (Apple requires it when accounts can be created in the app; the web portal is not enough), age rating, and a review build.
- **GPL check:** the code is GPL-3.0-or-later, and distributing GPL software through the Apple App Store is widely treated as incompatible with Apple's terms (the VLC removal precedent). Get legal advice before spending on iOS; alternatives include EU alternative marketplaces or sideloading where the law allows.
- TestFlight for beta testers before public release.

### 3.6 Web browser

This is a separate project, not a flag on the mobile work.

- Compile Rust to `wasm32-unknown-unknown`; replace or gate native-only crates (`shaderc`, `cpal`/`kira`, `gilrs`, `discord-sdk`, `native-dialog`, `wasmtime`), **and** the embedded singleplayer server (threads in browsers need special headers and shared memory).
- Use wgpu's WebGPU backend or the GLES/WebGL path; precompiled shaders are required here too.
- Solve 427 MB of assets with on-demand download and a loading screen, or a smaller web content set.
- Support Chrome, Edge, Firefox, and Safari where WebGPU is available; keep a desktop requirement for now. Do this after the native mobile port, unless a browser demo becomes a marketing priority.

### 3.7 Handhelds, consoles, and streaming

- **Steam Deck and other Linux handhelds:** covered by the Linux build plus the handheld preset. Highest value per day of work after Windows.
- **Consoles (Switch, PlayStation, Xbox):** closed platforms. They need holder approval, dev kits, NDAs, certification, and usually a port specialist. Do not start before 1.0 and Gate 4.5 ([GAME_VISION.md](GAME_VISION.md) section 10 lists "no console port before Gate 4.5").
- **Cloud streaming:** a hosted PC build streamed to a phone browser or app with a touch gamepad. It gives phone players access without a native port, but adds monthly server cost, latency, and streaming infrastructure. Treat it as a business option, not a substitute for the port.

---

## 4. Phased plan

The order is deliberate. Each phase makes the next one cheaper, and every phase has a testable exit gate.

| Phase | Window | Goal | Work | Exit gate | Effort |
|---|---|---|---|---|---|
| **0. PC release and proof** | Weeks 0-2 | Players can install and play on PC without a compiler | Ship the Windows release binaries and portable zip (built in this pass); build the NSIS installer; add Linux tarball and macOS `.app`; add release builds to CI; do a fresh-machine test; update the download page | A fresh Windows machine extracts or installs, launches the client, starts singleplayer, joins a local server, and plays 30 minutes; Linux and macOS builds come from CI | 8-15 pd |
| **1. Shared port layer (proven on desktop)** | Weeks 2-5 | Remove the desktop-only roots so all ports share one base | P1 precompiled shaders, P2 winit `ApplicationHandler` migration, P4 platform feature profiles, P6 data-directory layer, P9 graphics presets (low and handheld); keep the Windows and Linux desktop builds green | Desktop builds and runs with precompiled shaders; startup and visuals match; a low preset reaches a stable frame rate; feature profiles compile without desktop-only crates | 15-25 pd |
| **2. Android playable alpha** | Weeks 4-12 | The game runs on an Android phone with touch only | Install NDK and Rust targets; Gradle `NativeActivity` project with the Amalgam icon and name; winit Android lifecycle; wgpu Vulkan and GLES; P3 touch controls; UI scale and safe areas; P5 asset packing; P6 sandbox paths; P7 singleplayer limits; P8 audio; internal APK; emulator plus two real phones | A 30-minute touch-only session on a mid-range Android phone at 720p and about 30 FPS: move, fight, mine, build, open menus, save, kill the app, reopen, and resume the save; no crashes; suspend and resume work | 30-60 pd |
| **3. Store betas and iOS alpha** | Weeks 10-20 | Real players on phones and a TestFlight build for iPhone and iPad | Play Console setup and closed testing with a signed AAB; P11 legal and store forms; P12 hosted auth and official server with HTTPS; Mac with Xcode, iOS target, Metal check, TestFlight | Play closed track has testers; TestFlight testers complete the same 30-minute flow; no open release blockers; licenses cleared | 20-35 pd (+ $99/year Apple fee) |
| **4. Web, handhelds, consoles** | After 1.0 | Reach the remaining screens | Steam Deck preset and controller-only flow; timeboxed wasm/WebGPU spike (5-10 pd) before committing to a browser build; console talks only after Gate 4.5; evaluate cloud streaming as a phone stopgap | Each track gets its own business case, owner, and gate | Separate budgets |

**Reality check for a solo owner:** the phases are sequential. PC release packaging is days. Android alone is weeks to months of port work, and iOS needs a Mac and Apple's annual fee. With one mobile-focused engineer helping, Android alpha is realistic in about 6-10 weeks; alone, plan 10-20 weeks, and do not start the story content in [RPG_REMAKE_BLUEPRINT.md](RPG_REMAKE_BLUEPRINT.md) until the PC release gate is passed.

**What does not change:** PC stays the primary platform and the reference for controls, UI, and performance. Mobile is a port of the same game, not a separate codebase. Keep crate names, protocol, and save formats compatible with desktop so players on different devices can join the same server.

---

## 5. What this pass changed

**Done:**

- Added this plan and linked it from the README document table, the RPG remake blueprint document map, the game audit document map, and the changelog.
- Built the Windows release binaries with the pinned nightly and the native `shaderc` library: `amalgam.exe` (77 MB), `amalgam-server.exe` (47 MB), and `amalgam-auth.exe` (2.4 MB). The client and server link took 55 minutes 39 seconds because the release profile uses fat LTO.
- Added `scripts/package_windows_portable.py` and `packaging/launchers/amalgam-auth.cmd`. The script packs the three executables, the launchers, `assets/` (everything except `assets/test`), `LICENSE`, and `PLAY.txt` into `dist/Amalgam-The-Shattered-Realms-0.18.0-windows-x64-portable.zip` (repacked on 2026-12-30 with the commercial-safe assets, soundtrack credits, Discord change, Seamcraft data/server layer, and Seamcraft crafting tab: 389.7 MB / 408,594,336 bytes, 10,645 files, SHA-256 `f7134fb27e707148379bc0df1a33f7dd5d67b4d9fcaf966c196773426af4186b`). `dist/` is git-ignored, so the zip stays local. The script uses fixed zip timestamps, streams each file, and its `--check` flag extracts the zip to a temp folder and runs the three `--help` checks; `--check` passed on the final zip.
- Extracted the zip to a clean temp folder and tested the extracted copy (the server-listen check ran on the first packaging pass with the same file set; the final zip re-ran the three `--help` checks through `--check`):
  - `amalgam.exe --help` prints the Amalgam title; `list-wgpu-backends` prints opengl, dx12, and vulkan; `list-wgpu-devices` finds the AMD Radeon GPU and the Microsoft Basic Render Driver.
  - `amalgam-server.exe --help` works.
  - `amalgam-auth.exe --help` and `--version` work.
  - The packaged server started non-interactively, created `userdata/` next to the executables (server config, saves database, rtsim data), and listened on port 14004. It was stopped after the check.

**Not done, and why:**

- No APK, no iOS app, no web build, no console build. The engine is desktop-only today: no touch gameplay input, a runtime shader compiler, desktop-only feature defaults, and no mobile paths or asset packaging (section 2). This machine also lacks the Android NDK, Rust Android targets, Gradle, Xcode, Apple hardware, and any phone. Android and iOS are a multi-week port, not a build flag (section 4).
- The platform pass changed no game engine code. Later on 2026-12-30 the release client opened its 1920x1080 title window with the new menu art, wordmark, Pre-Alpha label, and account notice (a pre-existing firewall prompt hid the centre); login and join in the release build are still unverified.
- No public download or GitHub release: the asset license audit has no open entries (0 uncredited, 0 noncommercial; 2026-12-30) and the release check passes (170/0), but the public title is undecided and the build is unsigned. Clear those and the hosted services before distributing the zip.

---

## 6. First fifteen actions

1. Verify the Windows portable package from this pass on a clean folder or machine (extract, run, start singleplayer, join a local server).
2. Build the NSIS installer with `scripts/build-windows-installer.ps1` on a machine that has NSIS; sign it when a certificate exists.
3. Add tag-triggered release jobs to GitHub Actions for Windows, Linux, and macOS (client, server, auth service, packages, checksums).
4. Prove the Linux build in CI and make a tarball; note Steam Deck as the lowest-cost second platform.
5. Start Phase 1 with P1: precompile shaders to SPIR-V at build time and load binaries at runtime; prove it on Windows and Linux.
6. Do P2: migrate the event loop to winit 0.30 `ApplicationHandler`, gate Wayland attributes per target, and add lifecycle hooks.
7. Do P4: split desktop and mobile feature profiles so mobile builds exclude `discord-sdk`, `native-dialog`, `hot-reloading`, and (on iOS) `plugins`.
8. Do P6: add a platform data-directory layer for saves, logs, and screenshots.
9. Install Android NDK r27+, the three Rust Android targets, and `cargo-ndk`; accept SDK licenses (the SDK is already on this machine).
10. Create the Gradle `NativeActivity` Android project with the Amalgam label, package name, and icon; produce a first APK that opens a window.
11. Get the main menu rendered by wgpu on an Android emulator and one real phone (Vulkan first, GLES as fallback).
12. Do P3: add touch controls and a small-screen HUD layout; make every menu usable by finger.
13. Do P5 and P7: pack assets, measure install size and cold start, cap singleplayer threads and world size on phones.
14. Do P8 and test on devices: audio, suspend and resume, rotation, network loss and reconnect.
15. Only after an internal APK passes: Google Play Console closed track, then a Mac with Xcode for iOS TestFlight (Phase 3).

---

## 7. Decisions needed from the owner

1. **First mobile platform:** Android first is strongly recommended (cheaper, easier to test, no Mac required for phase 2). Confirm or choose iOS first if an Apple machine and account already exist.
2. **Budget:** at least one mid-range Android phone and preferably one low-end phone for testing; Google Play $25 once; Apple Developer $99/year; Mac access (a Mac mini or a cloud Mac); optionally a mobile port contractor.
3. **Mobile scope:** full game on phones, or a phone build that leans on official servers and small local worlds? (Full parity is the goal; local world limits are a reasonable first step.)
4. **Timing:** mobile after the 1.0 desktop launch, or in parallel right after the PC release gate? The blueprint's story work should not wait for the port, but the port should not wait for 1.0 either if phones matter.
5. **Legal before stores:** clear the public title before any public store listing or APK download page (asset licenses are documented as of 2026-12-30; money plan: [MONETIZATION_PLAN.md](MONETIZATION_PLAN.md)).
6. **Money model on stores:** recommended in [MONETIZATION_PLAN.md](MONETIZATION_PLAN.md): Supporter Edition now, paid 1.0 later, cosmetic-only extras. Owner picks the model and price.
7. **Touch controls and assists:** default scheme (left stick plus buttons, drag-to-look), and whether optional auto-target or aim assist is allowed in normal play.

---

## 8. Where this fits the other documents

| Question | Read |
|---|---|
| How do we get the game onto PC, Android, iOS, and other platforms? | This document |
| How can the game make money? | [MONETIZATION_PLAN.md](MONETIZATION_PLAN.md) |
| What does the repository contain and which release gates are open? | [GAME_AUDIT_AND_PLAN.md](GAME_AUDIT_AND_PLAN.md) |
| What should the game add or upgrade next? | [RPG_REMAKE_BLUEPRINT.md](RPG_REMAKE_BLUEPRINT.md) |
| Phases, signature systems, and gates | [GAME_VISION.md](GAME_VISION.md) |
| Launcher, packaging, handheld preset, tech tracks | [TECH_ROADMAP.md](TECH_ROADMAP.md) (section 5.10) |
| Services, hosting, website | [IMPROVEMENTS.md](IMPROVEMENTS.md), [SELF_HOSTING.md](SELF_HOSTING.md), [OPERATIONS.md](OPERATIONS.md) |
| Brand, provenance, asset licenses | [BRAND.md](BRAND.md), [PROVENANCE.md](PROVENANCE.md), `ASSET_AUDIT.csv` |


