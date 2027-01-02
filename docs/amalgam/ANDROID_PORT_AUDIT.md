# Amalgam Android port audit

**Date:** 2027-01-02
**Branch audited:** `android-port` at `5580aa4` (includes the s5 start-up hang fix `2ac01e9` and the s4 HUD/quality work)
**Device target:** Motorola Moto 5G, Android 13, arm64, 4 GB RAM (about 3.6 GB visible), Adreno 600-series GPU, 720x1600 screen
**Release audited:** `amalgam-android-v0.1.1-s3` and `-s4` (APK 547,535,278 bytes, 522 MiB, arm64-v8a only)
**Mode:** read-only static audit plus measurements on the worktree. No device or emulator run. No game code changed.
**Out of scope:** other branches (buildings, living world, portals, engine-night) and the s5 hang fix itself (already on this branch).

**Context seen on the phone:** white screen with logo for 2 minutes, then black screen for 8+ minutes, no crash. The s5 commit adds the early loading screen, step timing, watchdog and faster texture atlas build. This audit looks at everything that will still break after the hang is solved.

**Severity scale:** Critical = blocks phone play or loses data; High = breaks a core feature or will bite most users soon; Medium = noticeable cost/risk on low-end phones; Low = polish or future risk.

**Snapshot measurements (tree, 2027-01-02):**

| Item | Value |
|---|---|
| `assets/` on disk | 627 MB, 35,424 files |
| `assets/voxygen/audio` | 269 MB (`soundtrack` alone 249 MB, 1,054 `.ogg`) |
| `assets/voxygen/texture` | 139 MB (17,698 files: 18,048 PNG in all of `assets`, 670 JPG) |
| `assets/world` | 59 MB |
| `assets/voxygen/voxel` | 46 MB (5,943 `.vox`) |
| `assets/voxygen/font` | 37 MB (GoNotoCurrent 15 MB, WenQuanYi 12 MB, NotoSansTC 6.8 MB) |
| `assets/voxygen/i18n` | 36 MB (every language shipped) |
| `assets.zip` in APK | 471.7 MB, stored (not compressed) |
| `libamalgam.so` (release, stripped) | 75.1 MB |
| Textures shipped | PNG/JPG only. No KTX2, ASTC or ETC2 anywhere. |

---

## 1. Rendering

### R1 — High — OpenGL ES attempts have no timeout and run on the main thread
- **Where:** `voxygen/src/render/renderer/mod.rs:303-327` (GL loop, direct `catch_unwind` on the caller thread) vs `:330-354` (Vulkan loop uses `try_with_timeout` with 20 s).
- **Why it breaks on a phone:** if the GLES driver hangs (shader compile or pipeline create on a bad Adreno/GLES driver), the main thread blocks forever. The Vulkan fallback never runs, and the window never draws. This matches an 8-minute black screen with no crash. The timeout guard covers only Vulkan.
- **Smallest good fix:** run each GL attempt through `try_with_timeout` too (15–20 s each), or run all backend attempts in the worker and keep the early loading screen alive on the main thread. Log which attempt times out.

### R2 — High — Any wgpu error at runtime panics the process
- **Where:** `voxygen/src/render/renderer/mod.rs:592-598` (`device.on_uncaptured_error` calls `panic!` with "handling all wgpu errors as fatal").
- **Why it breaks on a phone:** on a 4 GB phone, `OutOfMemory`, device-lost from backgrounding, or a driver validation error after a rotation will panic the app. Startup panics are caught (`run.rs:88-100`), but a runtime panic in a worker thread or after menu start aborts play and leaves the crash screen.
- **Smallest good fix:** in the handler, write to `startup.log` and set an atomic "device error" flag instead of `panic!`. `start_recording_frame` already returns `Result<Option<Drawer>, _>`, so return the error and let `run.rs` skip frames (it already does at `run.rs:744-758`). Handle `SurfaceError::OutOfMemory` by dropping quality tier / render targets instead of killing the app.

### R3 — High — Surface format takes `formats[0]` blindly
- **Where:** `voxygen/src/render/renderer/mod.rs:614` (`let format = surface_capabilities.formats[0];`).
- **Why it breaks on a phone:** GLES and Vulkan drivers list formats in different orders (`Rgba8Unorm`, `Bgra8Unorm`, sRGB and non-sRGB). Choosing the first one can give a non-sRGB swapchain (washed-out or too-dark output) or a format the UI shader does not expect. The game's gamma/crosshair/UI colours then differ per phone.
- **Smallest good fix:** prefer `Bgra8UnormSrgb` / `Rgba8UnormSrgb` from `surface_capabilities.formats`, fall back to `formats[0]`, and log the pick (the log line already exists at `:617-624`).

### R4 — High — Intermediate render target prefers `Rgba16Float` even on phones
- **Where:** `voxygen/src/render/renderer/mod.rs:645-674` (`supported_internal_formats = [Rgba16Float, format]`).
- **Why it breaks on a phone:** `Rgba16Float` is 8 bytes per pixel against 4 for 8-bit. At 720p with full-size render targets that is about 14.7 MB per target instead of 7.4 MB, doubled memory bandwidth for every pass, and some Adreno 600 parts blend 16F more slowly. On a low-end phone this is a direct FPS and RAM cost for little visible gain at Low quality.
- **Smallest good fix:** choose 8-bit `format` (sRGB) for the Low quality tier and on GLES; allow `Rgba16Float` only on High tier when `AaMode` requires it and the adapter advertises filterable + blendable.

### R5 — High — `MemoryHints::Performance` asks wgpu to hoard memory
- **Where:** `voxygen/src/render/renderer/mod.rs:584`.
- **Why it breaks on a phone:** `Performance` keeps extra staging/transient allocations to reduce CPU overhead. On a 4 GB phone with Android already using ~2 GB, this increases the chance of an LMK kill or `OutOfMemory`. `MemoryUsage` (or `MemoryUsage` on Android) trades a little CPU for lower peak memory.
- **Smallest good fix:** use `wgpu::MemoryHints::MemoryUsage` on `cfg!(target_os = "android")`.

### R6 — Medium — `desired_maximum_frame_latency: 2` on a touch game
- **Where:** `voxygen/src/render/renderer/mod.rs:628`.
- **Why it breaks on a phone:** two frames of latency is about 67 ms at 30 fps. Combined with vsync `Fifo` (default `PresentMode`, `voxygen/src/render/mod.rs:290-296`) and touch drag-to-look, aiming feels floaty and finger-to-crosshair lag is obvious.
- **Smallest good fix:** set `desired_maximum_frame_latency: 1` on Android (or make it a Low/Mobile option); keep vsync `Fifo`.

### R7 — Medium — Render scale shrinks the postprocess upscale, not the render targets
- **Where:** `voxygen/src/render/renderer/mod.rs:1147-1167` (`create_rt_views` gets full `dims`, and `render_scale` is passed only as `UpscaleMode.factor` at `voxygen/src/quality.rs:145-150`).
- **Why it breaks on a phone:** Low quality sets 55% scale (`quality.rs:92-96`), so the documented memory estimate drops, but `tgt_color`, `tgt_depth`, `tgt_mat` and the swapchain are still created at full physical resolution (720x1600). Real RT memory is roughly 3x the budget formula in `quality.rs:179-197`. The GPU still clears, stores and reads full-size targets.
- **Smallest good fix:** for Low on Android, create the 3D render targets at `dims * scale` and keep only the UI/swapchain at native size, or remove the misleading `render_scale` from the budget formula until it is real. Short term: cap render targets to 1280x720 maximum on Low.

### R8 — Medium — Textures are PNG/JPG and decoded at runtime, no GPU-compressed formats
- **Where:** `common/assets/src/lib.rs:228-234` (`Image::EXTENSIONS = ["png", "jpg"]`, `image::load_from_memory`); `voxygen/src/texture_pack.rs:308-401` (atlas built from 512px PNG sources at every start); assets on disk: 139 MB texture directory, 18,048 PNG, 670 JPG, zero KTX/ASTC/ETC2.
- **Why it breaks on a phone:** every start decodes hundreds of 512x512 PNGs on the CPU (albedo + normal + roughness for every overworld layer), resamples them with `FilterType::Triangle`, pads and copies them on all cores (`texture_pack.rs:361-372`), then uploads uncompressed RGBA to the GPU. This is CPU time, battery, thermal load, transient RAM (one 512px RGBA is 1 MB; 3 maps x layers in parallel) and 4–8x GPU texture memory versus ASTC. The tree/plant atlases do the same work again.
- **Smallest good fix:** move atlas building out of app start. Pre-generate the overworld/tree block atlases at pack time as KTX2 (ASTC 6x6 with ETC2 fallback for GLES without ASTC) and load them as compressed textures. Keep PNG only for UI/decal images. This also removes the 55 MB overworld source from the APK.

### R9 — Medium — Ingame pipelines compile on-device at startup, single-threaded on GLES
- **Where:** `voxygen/src/render/renderer/pipeline_creation.rs:976-991` (`num_threads(if is_opengl { 1 } else { 0 })`), `:1030-1047` (background spawn after 3 s sleep), `voxygen/src/render/renderer/compiler.rs` (`WgpuCompiler` / naga GLSL front end on Android).
- **Why it breaks on a phone:** naga translates all GLSL shaders on the device, then the driver compiles every pipeline variant. On GLES, pipeline creation is serialized on the GL context lock and shares it with frame drawing, so the menu stutters or freezes when the background batch starts. On Vulkan, `num_threads(0)` spawns as many rayon threads as cores, heating the big cores.
- **Smallest good fix:** precompile shaders to WGSL/SPIR-V at build time (Platform Port Plan P1); save a `wgpu::PipelineCache` after the first successful run and reuse it; cap the pipeline rayon pool to `min(4, cores / 2)` on Android.

### R10 — Low — Early loading screen never handles rotation/resize
- **Where:** `voxygen/src/early_loading.rs:120-131` (`resize` exists but is not called anywhere; `early` is created with a clone of `surface_config` at `renderer/mod.rs:685-698`).
- **Why it breaks on a phone:** rotating the phone (180° landscape flip) during the first 10 s of startup leaves the early screen drawing to the old size until the real renderer takes over.
- **Smallest good fix:** check `window.inner_size()` each `early_draw` and call `e.resize(w, h)`.

### R11 — Low — Startup `.expect` on surface creation and create_window
- **Where:** `voxygen/src/render/renderer/mod.rs:423-426` (`create_surface(window).expect("Failed to create a surface")`), `voxygen/src/window.rs:301` (`create_window(attributes).unwrap()`).
- **Why it breaks on a phone:** on Android these panics are caught (`run.rs:88-100`), but they kill the whole startup instead of falling back cleanly, and the message is a generic panic.
- **Smallest good fix:** use `?` in the renderer (`RenderError::CustomError`) and return `Err(Error::...)` from `Window::new`; `run.rs` already has an error path for Android.

Swapchain recreation on rotate and pause is otherwise in place: `configChanges` includes `orientation|screenSize` (`AndroidManifest.xml:19`), `Resized` triggers `system_insets()` and `renderer.on_resize` (`window.rs:801-806`), and `suspended` drops the window and surface (`run.rs:429-474`). No change needed there except R10.

---

## 2. Memory and process lifetime

### M1 — Critical — First-run asset extraction blocks before any window or UI exists
- **Where:** `voxygen/android/glue/src/lib.rs:350` (`ensure_assets` called synchronously in `android_main`), `:298-332` (`ensure_assets`), `:188-295` (`extract_zip`); window is only created later inside `veloren_voxygen::app::android_entry(app)` at `:368`.
- **Why it breaks on a phone:** on first install the app writes 471.7 MB (35,424 files) from the APK zip to app-private storage before winit or wgpu starts. Android shows the system splash (white background with the app icon) for the whole time, which is exactly the 2-minute white screen seen on the Moto 5G. There is no progress, no cancel, and no free-space check. If the app is backgrounded or killed mid-extraction, the marker is never written, so the next start deletes the partial folder and starts over. It also deletes the old assets before writing the new ones (`:323-325`), so an interrupted update destroys a working install.
- **Smallest good fix:** start the event loop and early loading screen first; run extraction on a worker thread, show bytes/percent on the early screen, and only block entering the menu until done. Before starting, check free space (`statvfs` >= 1.2 GB). Extract into `assets.new`, then rename to `assets` atomically; keep the old folder until the new one is complete. Key the marker by version + archive size, not size alone (see S3).

### M2 — High — APK is 522 MiB stored, and install plus extraction needs over 1.1 GB
- **Where:** `voxygen/android/app/build.gradle:28-33` (`noCompress += ['zip']`), assets.zip 471.7 MB stored, `libamalgam.so` 75.1 MB stored; `AndroidManifest.xml:7-13`.
- **Why it breaks on a phone:** the download is 522 MiB, the APK on disk is 522 MiB, and first run adds 471.7 MB extracted (plus the old folder during an update). On a 4 GB phone with a full data partition, install or extraction can fail with `INSTALL_FAILED_INSUFFICIENT_STORAGE` or a mid-write ENOSPC. Updates re-download the whole 522 MiB every time.
- **Smallest good fix:** trim first (drop unused soundtrack from the base pack, ship only English plus a few languages, drop the unused `pbr` fallback and `world` maps if not needed: easily 350+ MB of the 472 MB), then split optional packs (music, other languages) as download-on-first-run or Play Asset Delivery. Keep core APK under ~100 MB.

### M3 — High — Singleplayer keeps the full server and client world in one process on 4 GB
- **Where:** `voxygen/src/singleplayer/mod.rs:38-50` (embedded `server-server-thread`), `:130-175` (`Server::new`), `server/src/lib.rs:432-435` (`rayon_threads = num_cpus::get()`); `voxygen/src/quality.rs` Low tier is the only memory limiter.
- **Why it breaks on a phone:** the phone runs client renderer, client world chunks, embedded server world plus generation jobs and SQLite persistence in one process. Android needs its own share. There is no RSS measurement or cap, no `onTrimMemory` reaction, and the server's rayon pool is sized to all cores. A 4 GB phone can be killed by the low-memory killer during world generation or chunk streaming.
- **Smallest good fix:** log RSS from `/proc/self/statm` in the device report and startup log; on <=4 GB devices use a smaller default world/view distance and cap server rayon to `min(4, cores/2)`; handle trim-memory by dropping caches or lowering view distance. Longer term: share terrain storage between server and client or run a lighter local world profile.

### M4 — High — Suspend save is a fixed 1.2 s sleep; restore only covers singleplayer
- **Where:** `voxygen/src/session/mod.rs:659-676` (`android_suspend`: logout, then loop sleeping 1200 ms), `voxygen/src/run.rs:429-474` (`suspended`), `:360-398` (resume singleplayer), `:902-907` (`suspended.ok` written before the drop; clean exit removes `run.marker` at `:827-831`).
- **Why it breaks on a phone:** the server persists the character/world asynchronously after logout; a blind 1.2 s wait can be too short on a slow phone or under thermal throttling, cutting off the save when the state and server thread are dropped. Multiplayer sessions return to the main menu on resume. A process kill while paused (after `suspended.ok` is written) shows no crash screen and loses the session.
- **Smallest good fix:** have the server send a "saved" ack channel on logout and wait for it with a timeout (e.g. 5 s) instead of sleeping; log the wait time. Save the active menu state and restore it on resume. For multiplayer, keep or reconnect the session where possible.

### M5 — Medium — Cold-start work still includes big deferred asset work
- **Where:** `voxygen/src/texture_pack.rs:503-511` (overworld atlas build on a worker thread during `SpriteRenderContext` init), `voxygen/src/scene/terrain/mod.rs:484-501` (`SpriteSpec` manifest and `.vox` models), `voxygen/src/menu/main/mod.rs:587` (language reload).
- **Why it breaks on a phone:** even after s5, every launch reads the 55 MB overworld PNG pack, decodes and resamples it, uploads three atlases, parses 5,943 `.vox` files as needed, and loads fonts (up to 37 MB for CJK). That is time, RAM and heat on every launch, not just first run.
- **Smallest good fix:** ship prebuilt atlases (R8); load only the selected language's font files; lazy-load `.vox` models by species/biome instead of at menu start.

### M6 — Low — Unclean-stop detection can mark OS kills during startup as crashes
- **Where:** `voxygen/android/glue/src/lib.rs:78-117` (`prepare_logs`: `run.marker` set at startup; `suspended.ok` only written in `App::suspended` at `run.rs:434-437`).
- **Why it breaks on a phone:** if the OS kills the app while it is still loading (before any suspend callback), the next launch shows "LAST RUN CRASHED" even when it was a low-memory kill. Not harmful, but noisy for players.
- **Smallest good fix:** write a `loading`/`menu`/`in_game` phase marker; only treat kills during `loading`/`in_game` without a suspend marker as crashes, or say "last run ended early" with a share button.

---

## 3. Touch and app lifecycle

### L1 — High — No Android back button handling and no predictive-back opt-in
- **Where:** `AndroidManifest.xml:14-19` (no `android:enableOnBackInvokedCallback`), no code in `voxygen/src/window.rs`, `voxygen/src/run.rs` or `voxygen/android/glue/src/lib.rs` maps Android Back to `GameInput::Escape` or a quit confirm (only the on-screen `MENU` button sends Escape at `voxygen/src/touch.rs:667-670`).
- **Why it breaks on a phone:** on Android 13+ Back is a standard gesture. With targetSdk 36, Android 15/16 predictive back can finish the activity instead of sending Escape, so a swipe-back closes the game without the pause menu or a clean save path. Players will hit this by accident.
- **Smallest good fix:** enable `android:enableOnBackInvokedCallback="true"` and wire Back to Escape / open the pause menu (or ask "quit?") from the activity; if the current state is the main menu, move the task to background instead of exiting. Use android-activity's back handling or a tiny JNI `OnBackInvokedCallback`.

### L2 — High — No Android audio focus or interruption handling
- **Where:** `voxygen/src/run.rs:520-527` (only winit `Focused` / `Occluded` mute), `voxygen/src/run.rs:578-588` (`set_audio_active`), `voxygen/src/audio/mod.rs:376-479` (`AudioFrontend::new` via `cpal`/kira); no `AudioManager`/AAudio focus calls anywhere.
- **Why it breaks on a phone:** calls, navigation prompts, voice assistant and other apps' audio do not necessarily deliver winit focus/occlusion events. The game can keep music playing over a call or stop audio and never resume. `AudioFrontend::new` on failure silently drops to no-audio with only a log line (and the log mentions PulseAudio on unix at `audio/mod.rs:417-421`).
- **Smallest good fix:** request audio focus with JNI (`AudioManager.requestAudioFocus` with `AUDIOFOCUS_GAIN` and an `AudioFocusRequest` on API 26+), pause/resume on loss/gain/duck; or rely on AAudio focus callbacks if cpal exposes them. Log the cpal device name, sample rate and buffer size at startup.

### L3 — Medium — No keep-screen-on during play
- **Where:** `AndroidManifest.xml` (no permission or activity flag), no JNI window flag calls in `voxygen/src/android.rs` (only insets and share), `voxygen/src/run.rs` has no screen flag handling.
- **Why it breaks on a phone:** during quiet play (reading, inventory, chat), the screen dims and locks. There is no wake lock or `FLAG_KEEP_SCREEN_ON`.
- **Smallest good fix:** set `WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON` on the activity window from `android.rs` when entering a session and clear it in menus; this needs no permission. This also avoids the `WAKE_LOCK` battery drain.

### L4 — Medium — Immersive mode is never enabled
- **Where:** `voxygen/src/android.rs:250-289` (`system_insets` reads insets only), `voxygen/src/window.rs:389,805`; no `setDecorFitsSystemWindows(false)` or `SYSTEM_UI_FLAG_IMMERSIVE_STICKY` call anywhere.
- **Why it breaks on a phone:** the status bar and gesture bar stay visible, shrinking the play area, and edge swipes open the system navigation instead of the game controls. The safe-area layout already respects insets (`hud_layout.rs:170-180`), so hiding the bars is the missing half.
- **Smallest good fix:** call immersive sticky on resume/resize from `android.rs` (API 30+: `WindowInsetsController.hide(systemBars())` + `BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE`), re-read insets after it.

### L5 — Medium — Orientation is locked to landscape and portrait is unsupported
- **Where:** `AndroidManifest.xml:18` (`android:screenOrientation="sensorLandscape"`).
- **Why it breaks on a phone:** portrait is impossible (menu, chat, inventory on a held-vertical phone), and 180° reverse landscape triggers a resize. This is a design choice, but many players expect portrait menus.
- **Smallest good fix:** allow `fullSensor` or `sensor` for menus and keep landscape for gameplay if portrait menus are wanted; otherwise document landscape-only in the store/download page.

### L6 — Medium — The game keyboard cannot type digits, punctuation, underscores or passwords
- **Where:** `voxygen/src/hud_layout.rs:330-381` (`build_keyboard`: only letters A-Z, `SHIFT`, `SPACE`, `DEL`, `OK`, `HIDE`), `voxygen/src/touch.rs:140-220` (glyph table has digits `0-9`, `: - . !`, but `build_keyboard` never emits them), no system IME/JNI `InputConnection` (documented in `docs/amalgam/ANDROID_PORT.md` 9.1).
- **Why it breaks on a phone:** usernames, passwords, server addresses (`host:port`), chat numbers and punctuation cannot be typed. Login to a real server will need a password. There is no clipboard paste either.
- **Smallest good fix:** add a symbol/digit row (or page toggle) to `build_keyboard` with `0-9`, `_`, `-`, `.`, `:`, `@`, `/`; long term, use the system soft keyboard through JNI `InputConnection`/`showSoftInput` and winit text commit (or an Android text input plugin), which also gives autocorrect, paste and accessibility.

### L7 — Medium — Gamepad support on Android is effectively missing
- **Where:** `voxygen/src/window.rs:311-337` (`Gilrs::new()` with fallback to None), `Cargo.lock:3075-3094` (`gilrs-core 0.6.8` has no JNI/android-activity dependency), `voxygen/Cargo.toml:107` (gilrs feature only `serde-serialize`).
- **Why it breaks on a phone:** `gilrs` 0.11 builds on Android only through its desktop/Linux or no-op path here (no Android JNI/InputDevice integration in the dependency list), so a Bluetooth controller will probably not work. Controller mapping code exists (`window.rs:504-780`) but has no Android input source.
- **Smallest good fix:** feed Android gamepad events from `android-activity`/`winit` (motion/key events from `View.dispatchGenericMotionEvent`/`KeyEvent`) into the same `handle_controller_button`/axis code, or add the Android-enabled gilrs backend and verify with a real controller. At least verify what `Gilrs::new()` returns on the Moto and log it.

### L8 — Low — Settings UI scale is only a default; no migration for existing installs
- **Where:** `voxygen/src/settings/interface.rs:105-110` (Android default `RelativeToWindow(1280x720)`), no versioned settings migration for `ui_scale` in `settings/mod.rs:117-129` or `session/settings_change.rs`.
- **Why it breaks on a phone:** a user upgrading from s1–s5 (or copying a `settings.ron`) keeps `1920x1080` reference and gets tiny UI on a 720p phone. New installs are fine.
- **Smallest good fix:** add a one-time Android migration flag (or settings schema version) that updates `ui_scale` if it equals the old default `RelativeToWindow(1920x1080)`.

### L9 — Low — Every touch event rebuilds and re-uploads the whole UI overlay mesh
- **Where:** `voxygen/src/touch.rs:807` (`TouchOverlay::update` builds a new `Mesh`), `:1850-1855` in `voxygen/src/session/mod.rs` (called on every `Event::TouchState`), `touch.rs:519-543` (state changes push `TouchState`).
- **Why it breaks on a phone:** tap/press changes allocate a new mesh and dynamic buffer upload; on a slow phone this adds small frame hitches. Drag look does not send `TouchState`, so it is not every frame.
- **Smallest good fix:** cache the mesh and only rebuild when `TouchVisual` changes (compare a small hash of pressed/keyboard/picker state), and reuse the vertex buffer.

---

## 4. Storage and saves

### S1 — High — No free-space check and destructive extraction before a complete copy
- **Where:** `voxygen/android/glue/src/lib.rs:298-332` (`ensure_assets`), `:323-325` (`remove_dir_all` before extract), `:329` (marker written only after all files); no `statvfs`.
- **Why it breaks on a phone:** a 4 GB phone with a full data partition fails mid-extraction; the partial folder is left and re-extracted next launch. During an update, a failed extraction deletes the working assets first. Saves (`singleplayer_worlds/<world>/saves/db.sqlite` at `voxygen/src/singleplayer/mod.rs:121`) live on the same partition, so a full disk can also break save writes.
- **Smallest good fix:** use `statvfs`/`fs2` free-space check before extraction (at least the archive uncompressed size + 200 MB); extract to `files/assets.new`, fsync the marker, then rename to `files/assets` and delete the old one only after success. Show bytes free/needed on failure.

### S2 — Medium — No backup or save export; uninstall loses everything
- **Where:** `AndroidManifest.xml:8` (`android:allowBackup="false"`); saves are in app-private `files/userdata/singleplayer_worlds/...` (`voxygen/src/singleplayer/singleplayer_world.rs:74-108`), settings in `files/userdata/amalgam/settings.ron`.
- **Why it breaks on a phone:** users cannot copy saves to another phone or recover after reinstall. With signing key changes (see B1) an update forces uninstall and wipes saves.
- **Smallest good fix:** add in-game "Export world" / "Import world" as a zip shared through the same `ACTION_SEND`/`ACTION_OPEN_DOCUMENT` JNI path; optionally enable Android Auto Backup rules for `files/userdata` on API 26–30.

### S3 — Medium — Asset update marker only compares archive byte length
- **Where:** `voxygen/android/glue/src/lib.rs:306-312` (`archive_key = format!("{archive_len}")`), `:318-321`.
- **Why it breaks on a phone:** a future build whose `assets.zip` happens to have the same length as the old one will not re-extract, so the phone keeps old assets. A fix/update that changes content without changing length will silently use stale files.
- **Smallest good fix:** write `versionCode` + `archive_len` + a hash of the end of the central directory (or build git hash) into the marker and compare all of them. Pass versionCode from Gradle into the Rust build via env.

### S4 — Medium — Logs are unreachable for normal users; only crash screen shares
- **Where:** `voxygen/src/android.rs:208-260` (`share_text`, called only at `voxygen/src/touch.rs:410`), `voxygen/src/panic_handler.rs` and `voxygen/src/app.rs:98-104` write logs to app-private `files/userdata/amalgam/logs` (date-named file, never pruned: `common/frontend/src/...` line 136 "rolling::never"), `hud/settings_window/about.rs` shows only the device report, no share button.
- **Why it breaks on a phone:** on Android 13 app-private files are not visible in a file manager. Players can only share a log after a crash screen. A bug like "no sound" or "touch button missing" cannot be reported with logs, and the daily log grows without bound.
- **Smallest good fix:** add a "Share log" button to Settings → About (or Phone) that shares the newest game log + `startup.log` via `share_text`; limit log file size/keep last 3 days; add a "copy device report" button.

### S5 — Low — Screenshots stay in app-private storage with no share
- **Where:** `voxygen/src/settings/mod.rs:73-77` (Android screenshot dir `<userdata>/screenshots`), `voxygen/src/render/renderer/screenshot.rs` writes there.
- **Why it breaks on a phone:** players cannot find or share screenshots in the gallery.
- **Smallest good fix:** after writing, insert into `MediaStore.Images` via JNI or offer `ACTION_SEND` for the file; or leave as is and document it.

Scoped storage and permissions are otherwise fine: everything is in app-private `files/`, no runtime storage permission is needed, targetSdk 36 does not require `WRITE_EXTERNAL_STORAGE`.

---

## 5. Build and release

### B1 — High — Release APK is signed with the debug key
- **Where:** `voxygen/android/app/build.gradle:40-44` (`buildTypes.release { signingConfig signingConfigs.debug }`).
- **Why it breaks on a phone:** the debug keystore is generated locally per build machine and is publicly known. A rebuild on another machine (or a fresh Windows profile) produces a different key, so `adb install -r` / package installer fails with `INSTALL_FAILED_UPDATE_INCOMPATIBLE` and the player must uninstall (losing saves). Google Play will reject debug-signed releases. Recent s1–s5 builds may already be signed with different debug keys, which would break updates between them.
- **Smallest good fix:** create one release keystore now, store it outside the repo with backups, add `signingConfigs.release` reading paths/passwords from env or `local.properties` (gitignored), and document the key's SHA-256 fingerprint in this doc. Never ship another APK with a different key.

### B2 — High — Only arm64-v8a is built; no x86_64 for the emulator or 32-bit phones
- **Where:** `voxygen/android/app/build.gradle:17-19` (`abiFilters 'arm64-v8a'`), `voxygen/android/app/src/main/jniLibs/arm64-v8a/libamalgam.so`.
- **Why it breaks on a phone/PC:** no Intel/AMD emulator image can run the APK (so automated testing on the build PC is impossible), and 32-bit ARM phones (older low-end devices) cannot install it. Every emulator test would need an arm64 image, which is much slower on x86 PCs.
- **Smallest good fix:** build a debug x86_64 `.so` into the debug variant for emulator testing (`abiFilters 'arm64-v8a', 'x86_64'` in debug only); decide whether armeabi-v7a is worth the install size (minSdk 26 still has 32-bit devices, but the 4 GB target is arm64).

### B3 — Medium — Version name stays `0.1.1` across s1–s5; versionCode is hand-edited
- **Where:** `voxygen/android/app/build.gradle:15-16` (`versionCode 5`, `versionName '0.1.1'`); `common/src/brand.rs:13`.
- **Why it breaks on a phone:** Android Settings shows the same version name for every build, so players cannot tell s3 from s5 or report which build they run. A forgotten versionCode bump blocks updates.
- **Smallest good fix:** derive `versionCode` from the release tag or CI run number and set `versionName` to e.g. `0.1.2` (or `0.1.1-s5`) per release; show the version and build in Settings → About.

### B4 — Medium — No tracked reproducible build pipeline or Gradle wrapper
- **Where:** `voxygen/android/` has no `gradlew`/`gradle/wrapper`; build commands live only in `docs/amalgam/ANDROID_PORT.md` section 5.5; `.github/workflows/android-release-asset.yml` is an untracked helper that downloads an APK from filebin (not a build); no script builds the `.so` + APK together.
- **Why it breaks later:** every release depends on David's local Gradle 9.8.0 cache, JDK path and NDK r29; a fresh machine or another chat cannot reproduce the APK, and the exact tool versions are only in prose.
- **Smallest good fix:** commit a Gradle wrapper, `scripts/build-android.ps1` (env setup, `cargo ndk ... build --profile android-release`, `gradlew assembleRelease`, checksum), and a CI job that builds and uploads the APK as an artifact. Remove the temporary filebin workflow.

### B5 — Medium — targetSdk 36, minSdk 26, cleartext allowed, no Play packaging
- **Where:** `voxygen/android/app/build.gradle:10-16`, `AndroidManifest.xml:13` (`usesCleartextTraffic="true"`), `AndroidManifest.xml:2-29` (no permissions).
- **Why it breaks later:** targetSdk 36 is current, but Android 15+ enforces edge-to-edge for target 35+, so system bars draw over the app and our layout relies on insets (works for HUD, but status/navigation icon contrast and gesture areas need attention; L4). `usesCleartextTraffic="true"` allows all plain HTTP, which is a security risk and Play review issue once online play is live. If distributing on Play: AAB required, 16 KB page alignment (currently verified OK with NDK r29), asset delivery for >200 MB, target API rule (35+ for 2025–2026), and a privacy policy. minSdk 26 is a reasonable floor (AAudio needs 26); it excludes Android 7.x (small share).
- **Smallest good fix:** remove `usesCleartextTraffic` once HTTPS endpoints exist; handle edge-to-edge explicitly (immersive bars L4); decide sideload-only vs Play and add `bundle` build + asset packs if Play.

### B6 — Medium — No update check or in-app update path
- **Where:** no code anywhere; site page is the only distribution (`docs/amalgam/android-site/`).
- **Why it breaks on a phone:** players never learn a new APK exists, and the only test path is manual download + tap install. With different signing keys (B1), updates fail.
- **Smallest good fix:** add a small "Check for updates" item in Settings → About that fetches the GitHub latest release API (needs INTERNET permission, G1) and opens the APK URL in the browser; fix the signing key first so the package installer accepts updates.

### B7 — Low — `android:hasCode="false"` and no Java/Kotlin classes
- **Where:** `AndroidManifest.xml:10`.
- **Why it breaks later:** JNI calls to activity methods still work, but any future Java/Kotlin helper (back callback, audio focus helper, MediaStore) needs real code and a build path. The current Rust-only design is fine until then.
- **Smallest good fix:** keep Rust-only until a real need arises (L1/L2/L6 can be done with JNI), or add a minimal Java `AmalgamActivity extends NativeActivity` when adding a back callback/bridge.

### B8 — Low — APK carries unused/shippable-but-heavy content
- **Where:** `assets/` 627 MB; measured: 249 MB soundtrack, 36 MB all-language i18n, 37 MB fonts for all scripts, 59 MB `world` maps, 55 MB overworld texture sources, `pbr` fallback pack.
- **Why it breaks on a phone:** download/install time, storage, and every update size. None of it is needed to start the game on a 4 GB phone.
- **Smallest good fix:** split optional language/font packs and music into downloads; drop `assets/test` from the zip (already excluded in `build.gradle:54`) and unused packs; use a compact pack for the base install.

---

## 6. Input, UI scale, performance

### P1 — High — CPU thread counts assume a big desktop CPU
- **Where:** `voxygen/src/app.rs:129-139` (tokio `(cores / 4).max(2)` = 2 workers on 8 cores), `server/src/lib.rs:432-435` (`rayon_threads = num_cpus::get()` = 8 on the Moto), `voxygen/src/render/renderer/pipeline_creation.rs:1089` / `:976-980` (rayon pool `num_threads(0)` = all cores on Vulkan, 1 on GL), `voxygen/src/scene/terrain/mod.rs:1055-1059` (meshing = `cores - 4` = 4 on 8 cores), `voxygen/src/texture_pack.rs:366-371` (atlas build on all cores).
- **Why it breaks on a phone:** an 8-core Snapdragon 480 is 4 little + 4 big, not 8 equal cores. Startup can put 8 (server) + 8 (pipeline compile) + 4 (meshing) + 4 (atlas) + 2 (tokio) worker threads on a phone that throttles quickly. Meshing and pipeline threads on little cores slow everything, heat the phone, and trigger Android thermal throttling within minutes. `num_cpus::get()` also reports the full count while the app is not foreground-aware.
- **Smallest good fix:** add a platform thread budget on Android: `available_parallelism` capped to `min(4, cores/2)` for server rayon, pipeline compile, and atlas build; meshing `min(2, cores/2)`; keep tokio at 2. Read big-core count from `/sys/devices/system/cpu` if available.

### P2 — High — Frame time risk on Adreno 600 at Low tier
- **Where:** `voxygen/src/quality.rs:86-110` (Low: view 6, 30 fps cap, 55% render scale, no shadows, flat clouds, Lambertian), `voxygen/src/quality.rs:141-175` (`rebuild_phone_render_mode`), `renderer/mod.rs:584,628,645` (memory hints, frame latency, Rgba16Float), `renderer/mod.rs:1147-1167` (full-size RTs).
- **Why it breaks on a phone:** Low's choices are sensible on paper, but the render targets are still full resolution and 16F (R4/R7), the hidden HUD/conrod UI is drawn at native 720p, and `create_rt_views` + shadows (if the player bumps to Medium on Low-tier GPU) do not adapt to actual frame time. The 30 fps cap helps thermals, but a frame time spike during chunk meshing/upload still causes stutter. On Medium (75% scale, 60 fps, shadows 0.5) the Moto will throttle.
- **Smallest good fix:** add dynamic resolution scaling: watch `frame_stats` (`voxygen/src/lib.rs:110` records it; `session/mod.rs:2197-2253` already reads p99/worst), and when p99 > 40 ms for a few seconds drop render targets by 10–15% or reduce view distance by 1 until stable. Enforce Low preset on `ram_mb <= 4096 || cores <= 4 || old_gpu` (already done) and make the first-start default 30 fps.

### P3 — Medium — Thermal/battery awareness is absent
- **Where:** only manual `battery_saver` in `voxygen/src/quality.rs:121-137` and `:199-209`; no thermal sensor read, no Android `PowerManager` thermal status listener.
- **Why it breaks on a phone:** after 5–10 minutes of play the phone throttles the GPU/CPU and FPS collapses; the game does not lower quality, so the player sees sudden stutter and blames the port.
- **Smallest good fix:** read `/sys/class/thermal/thermal_zone*/temp` (or `PowerManager.getCurrentThermalStatus` via JNI) and the battery level; when thermal status is moderate/severe, step down render scale and frame cap (like `battery_saver`), restore when cool; show the state in the readout.

### P4 — Medium — First world creation runs the full server worldgen on the phone with no progress UI
- **Where:** `voxygen/src/singleplayer/mod.rs:82-180` (server creation thread), `voxygen/src/singleplayer/singleplayer_world.rs` (`new_world`, `copy_default_world`), `voxygen/src/run.rs:385-398` (resume path).
- **Why it breaks on a phone:** generating a new world with worldgen, map file save and entity/map seeding on a phone CPU can take a long time and looks like another black screen; there is no per-stage progress beyond the generic loading splash.
- **Smallest good fix:** show worldgen stages from `server_stage_rx` (already a channel: `Singleplayer::init_stage_receiver` at `singleplayer/mod.rs:31`) on the touch loading screen, and default new worlds on phones to a small world/seed settings if supported.

### P5 — Low — UI scale reference on 720p phones is fixed at 720p height, not per density
- **Where:** `voxygen/src/settings/interface.rs:105-110`, `voxygen/src/hud_layout.rs` uses window `scale_factor` (density) for touch sizes (`window.rs:420-433`).
- **Why it breaks on a phone:** conrod UI scale is tied to logical window size, so a 720p phone with density 2.0 gets a scale based on 1280x720 reference and may still have small text in dense lists; the touch HUD uses dp and is fine. This is a tuning issue, not a bug.
- **Smallest good fix:** test the 720x1600 screen; expose the existing `ui_scale` slider prominently in the Phone tab or set it per density (e.g. reference height = 720 at density 2, 900 at density 3).

### P6 — Low — Touch controls have no zoom gesture, chat scroll, or menu drag scroll verification
- **Where:** `voxygen/src/touch.rs:513-560` (taps in hotbar/chat area go through `ui_touches`, drags only move the pointer), `touch.rs:560-590` (look drag only), no pinch handling.
- **Why it breaks on a phone:** the map has no pinch zoom, long lists (server list, settings) may not scroll by finger drag, and chat history cannot be swiped.
- **Smallest good fix:** add two-finger pinch to `Event::Zoom` (map/camera) and synthetic wheel events for drag-scroll in menus; test scroll on the server list.

---

## 7. What is still missing for the phone to be a real game

### G1 — High — Multiplayer is impossible today: no INTERNET permission and localhost defaults
- **Where:** `AndroidManifest.xml:2-29` (no `<uses-permission android:name="android.permission.INTERNET" />`), `common/src/brand.rs:36-49` (`AUTH_SERVER_URL = "http://localhost:8081"`, `OFFICIAL_SERVER_ADDRESS = "localhost:14004"`), `AndroidManifest.xml:13` (`usesCleartextTraffic="true"`), credential store fake backend on non-Linux (`voxygen/credentialstore`).
- **Why it breaks on a phone:** without INTERNET permission every socket open fails with EACCES, so login and multiplayer can never work even after the address is changed. The default addresses point at the phone itself. Cleartext HTTP is allowed but Android 9+ blocks it by default unless configured (currently configured on) and it is insecure.
- **Smallest good fix:** add INTERNET permission; set `AMALGAM_AUTH_SERVER_URL` / `AMALGAM_SERVER_ADDRESS` at build time to a real HTTPS host; remove cleartext; add an Android secure credential store (Keystore-backed) or keep the fake store and document that passwords are not saved. Then test login and join on the phone.

### G2 — High — Touch inventory is partial; trading, quests, crafting, storage, map and social panels are mouse/keyboard-first
- **Where:** touch overlay covers hotbar slots, bag grid, on-screen keyboard, settings (`docs/amalgam/ANDROID_PORT.md` 9.6–9.7, `voxygen/src/touch.rs`), but menu panels (crafting, trade, storage, social, map, esc menu) are conrod widgets that expect mouse hover/scroll and keyboard text fields. Synthetic tap works, but scroll, drag, tooltip long-press and text entry in those panels are not verified.
- **Why it breaks on a phone:** the player can walk, fight, mine and open the bag, but can't reliably use crafting/trade/quest dialogs, scroll a long server list, or type a character name with a symbol.
- **Smallest good fix:** test each panel on the phone and add: drag-scroll/wheel injection for conrod scroll containers, long-press tooltips, bigger hit targets (existing UI scale), and complete keyboard symbols (L6).

### G3 — Medium — Audio on Android is untested and has no focus/device-change handling
- **Where:** `voxygen/src/audio/mod.rs:376-479` (cpal device/samplerate selection, fallback to `inner: None`), `voxygen/src/run.rs:613-621` (only Focused/Occluded mute), no audio focus (L2), no route-change handling.
- **Why it breaks on a phone:** audio may fail silently on some devices (cpal/AAudio config), music may not duck for calls, and switching to Bluetooth/headphones mid-game is unhandled. `kira` buffer size default from settings may be high latency on phone.
- **Smallest good fix:** test on the phone with logs enabled; log the cpal default output device/config and any error; add audio focus (L2); handle output device change by recreating `AudioFrontend`; choose 48 kHz and a small buffer (`AudioSettings.buffer_size`) for phone.

### G4 — Medium — No way to send logs or report bugs from inside the app
- **Where:** `voxygen/src/hud/settings_window/about.rs` (device report only), `voxygen/src/android.rs:208-260` (`share_text` only used by crash screen `touch.rs:410`), crash screen covers only unclean exits.
- **Why it breaks on a phone:** players and testers cannot report normal-play bugs (no sound, touch layout, FPS) with logs.
- **Smallest good fix:** add "Share log" and "Share device report" buttons in Settings → About using `share_text` with the newest log + `startup.log`; keep files small and date-stamped.

### G5 — Medium — Touch settings are incomplete and unlocalised
- **Where:** `voxygen/src/hud/settings_window/touch.rs` (labels hardcoded English: "Phone controls and HUD", "Button size", ...) and only button/stick size, look sensitivity, left-handed, HUD scale/hide, readout, quality, render scale, view distance, shadows, frame cap, battery saver; no opacity, deadzone, invert-Y touch, vibration, or button repositioning.
- **Why it breaks on a phone:** players with different hands/thumb sizes, left-handers (basic mirror exists) and motion sensitivity need more than sliders; hardcoded English text breaks the game's i18n rule.
- **Smallest good fix:** move the strings into the i18n assets, add opacity and deadzone sliders (easy, values already in `TouchConfig` path), and add invert-Y for look drag. Repositioning is a later feature.

### G6 — Low — No cloud saves or account persistence on mobile
- **Where:** saves are local only (`voxygen/src/singleplayer/singleplayer_world.rs`), settings local (`settings/mod.rs`), no sync.
- **Why it breaks later:** switching phones loses worlds; online accounts are tied to the local profile/credential store.
- **Smallest good fix:** export/import world zip first (S2); cloud sync later with the auth server.

---

## Top 10 upgrades in priority order

| # | Upgrade | Findings | Size |
|---|---|---|---|
| 1 | **Make first run non-blocking and safe**: show the early loading screen before asset extraction, extract on a worker thread into a staging folder, check free space, use an atomic rename and a version+hash marker | M1, S1, S3 | Medium |
| 2 | **Add INTERNET permission and real HTTPS server/auth addresses** (build-time env), remove cleartext, then log in on the phone | G1, B5 | Small (permission/config) + server work |
| 3 | **Fix release signing and updates**: one permanent release keystore, `signingConfigs.release`, bump versionName/versionCode automatically, add "Check for updates" in About | B1, B3, B6 | Small |
| 4 | **Harden the renderer**: no panic on wgpu errors, timeout for GLES attempts too, prefer sRGB surface format, 8-bit intermediate on Low, `MemoryHints::MemoryUsage` | R1, R2, R3, R4, R5 | Small |
| 5 | **Real render scale**: create render targets at scaled size on Low, cap to 720p, frame-latency 1 | R7, R6 | Medium |
| 6 | **Phone lifecycle**: Android back/predictive-back to pause menu, immersive sticky bars, keep-screen-on in session, audio focus requests | L1, L2, L3, L4 | Medium |
| 7 | **Shrink and split assets**: drop unused 249 MB soundtrack/extra languages from base APK, prebuild ASTC/ETC2 KTX2 block atlases, optional music/language downloads | R8, R9, M2, M5, B8 | Large |
| 8 | **Thread caps and thermal/dynamic resolution**: cap server/pipeline/meshing pools on Android, auto-lower scale/view/fps on slow frames or thermal status | P1, P2, P3 | Medium |
| 9 | **Save durability and support**: wait for server save ack instead of 1.2 s sleep, keep assets on failed update, save/restore menu state, "Share log" button | M4, M5, S2, S4, G4 | Small–Medium |
| 10 | **Touch and input completeness**: digits/symbol row or system IME, gamepad path on Android, drag-scroll in menus, pinch zoom, i18n touch settings | L6, L7, P6, G2, G5 | Medium |

---

## First-run experience plan: 4 GB phone loads in under one minute

**What "loads" means here:** from tapping the icon to the title menu visible, with the world ready to start in under a minute on Wi-Fi. The current flow cannot meet this on first install because 471.7 MB is extracted before anything is drawn (M1).

### Concrete plan

1. **Start the screen first, extract after.**
   - `android_main` creates the winit event loop and early loading screen immediately (move `ensure_assets` after window/device creation, run it on a worker thread, or show the current early screen over a plain window while extracting).
   - Show "FIRST RUN: UNPACKING GAME DATA" with file count, MB done, MB total and elapsed time. Use the existing `early_draw` progress bar and `startup.log`.
   - Check free space before starting: require the extracted size + 150 MB (about 650 MB now, under 250 MB after step 2). If not enough, show "Free 700 MB and tap Retry" instead of failing silently.
   - Extract to `files/assets.new`, write the marker, then `rename` to `files/assets`. Keep the old folder until the new one is complete.
   - If the app is paused during extraction, let the worker finish and only enter the menu when done; on resume, continue showing progress rather than restarting.

2. **Cut the base install size at pack time.**
   - Base pack: UI, fonts for the device language (English + CJK only when that locale is picked), shaders, default voxel set, one starter world template, block atlases. Target 60–120 MB compressed.
   - Move music (249 MB) and extra languages (36 MB) out of the base pack to on-demand downloads or separate asset packs. Do not put the 59 MB `world` folder in the base if the starter world can be generated or shipped smaller.
   - Prebuild the overworld and tree block atlases into KTX2 (ASTC 6x6, ETC2 fallback) at pack time and load compressed textures directly. This removes the runtime PNG decode/resample (`texture_pack.rs:308-401`), the biggest per-launch CPU and RAM spike after the asset zip issue, and removes the 55 MB overworld PNG sources from the phone.

3. **Precompile shaders and cache pipelines.**
   - Build WGSL/SPIR-V at pack time (P1 of the platform plan) instead of naga GLSL translation on the phone. Ship the compiled shader modules inside the base pack.
   - On first successful run, save `wgpu::PipelineCache` to `files/userdata/amalgam/pipeline.cache`; load it on later runs. This cuts the "background ingame pipeline compile" time that currently starts 3 s after the menu (`pipeline_creation.rs:1030-1047`).
   - Compile only the pipelines for the chosen quality tier; keep interface pipelines first (menu in < 10 s on second launch).

4. **Phone-first defaults and budgets.**
   - On `ram_mb <= 4096 || cores <= 4 || old_gpu` (Moto 5G): Low tier, 30 fps cap, view distance 6, no shadows, flat clouds, Lambertian, render targets at 0.55 scale capped to 1280x720 (R7), 8-bit intermediate (R4), `MemoryHints::MemoryUsage` (R5), `frame_latency = 1` (R6).
   - Thread caps: server rayon ≤ 4, pipeline pool ≤ min(4, cores/2), meshing ≤ 2, tokio 2 (P1).
   - First start shows a 3-row quality confirm ("Low recommended for this phone") with a Change button; write `quality_chosen = true`.

5. **Do not block world entry on world generation.**
   - New singleplayer worlds generate on the server thread and report `ServerInitStage` through the existing channel (`singleplayer/mod.rs:31`); show those stages on the phone loading screen.
   - The title menu must not wait for worldgen.

6. **Target timings and how to check them.**
   - Second launch (assets already extracted, shader cache present): icon tap → early screen < 2 s, title menu < 10 s.
   - First launch on Wi-Fi (base pack 60–120 MB download or preinstalled): download/progress screen < 5 s after icon tap; extraction of the base pack < 15 s; menu < 60 s total.
   - First world load: loading screen with stages, playable in < 30 s; log every step with the existing `STEP begin/done` lines (`android.rs:120-160`) and add RSS (`/proc/self/statm`) and thermal status to the device line.
   - If a step exceeds 30 s, the existing watchdog logs it and the screen says "STILL WORKING". Keep that.

### Quick wins that do not wait for the full plan
- Move `ensure_assets` after window creation and show progress (M1) — this alone turns the 2-minute white screen into a visible progress screen.
- Free-space check + staging folder + atomic rename (S1) — small, prevents bricked updates.
- INTERNET permission + HTTPS URLs (G1) — small.
- Release keystore + version bump (B1, B3) — small.
- Surface format / 8-bit intermediate / memory hints / wgpu error panic removal (R2–R5) — small, removes whole classes of phone crashes.

---

## Notes on what was not checked

- Nothing was run on the phone or an emulator. Every finding is from reading the code and measuring files in the worktree.
- The s5 build (`amalgam-android-v0.1.1-s5`) was being worked on in parallel; this audit uses commit `5580aa4` which contains the s5 code and log. Behaviour of s5 on the Moto 5G is still unknown.
- Other chats' tree changes (site files, temporary upload workflow) were left alone and are not part of this audit's branch.
