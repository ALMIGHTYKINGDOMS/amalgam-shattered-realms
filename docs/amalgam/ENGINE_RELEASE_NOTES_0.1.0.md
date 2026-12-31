# Amalgam Engine 0.1.0 release notes

Engine version: 0.1.0

This release covers the engine work of round 1 and round 2: graphics, speed,
world joins, hit detection, network, sound, mods and the foundation items.

## Huge updates

- New lighting quality model with soft shadow edges, warm low sun, sky ambient and crevice occlusion (`common/src/engine/lighting.rs`).
- Integrated-graphics preset for a Ryzen 7 5700G with a longer view distance, cheap soft shadows and a lower upscale factor.
- Default terrain view distance raised from 10 to 12 chunks and LOD reach raised to 260.
- Chunk streaming with a prefetch ring so chunks are requested before they can be seen, which removes nearby pop-in.
- Chunk meshing is split across CPU cores with a measured speedup, and a benchmark test guards the gain.
- A per-frame asset load budget now limits chunk requests in the client and mesh jobs in the terrain loader.
- Chunk level of detail with hysteresis and a line-of-sight occlusion culler for terrain columns.
- Smooth world joins: river banks, cave mouths and realm borders blend over a soft band instead of a hard step.
- Melee and projectile hit detection that matches the visible swing and stops fast shots from passing through targets.
- Reconnect after a dropped connection with capped backoff and a stable resume token, plus latency smoothing for lower interpolation delay.
- 3D sound with distance falloff, clarity loss and left/right panning, wired into the client sound channel.
- Mod hooks for eleven engine events plus mod UI elements, with a hook lookup called by the Mods screen.
- Save format version numbers and safe migration: old terrain manifests upgrade in place, and the world blocks and pending inventory changes are kept.
- Settings file validation that falls back to defaults on bad values, wired into the real settings load.
- Crash log files and a clean error screen with the log path, wired into the client panic handler.
- Engine version 0.1.0 shown on the title screen and written to the client and server log.

## Small improvements

- Soft shadow factor with a smooth edge instead of a hard step.
- Wrap lighting term for a softer shadow terminator on skin and foliage.
- Warm sun colour based on sun height for sunrise and sunset.
- Ambient floor so shadowed areas never go pure black.
- Ambient occlusion estimate from neighbour heights.
- Low and high lighting quality presets.
- Lightweight occlusion test using chunk column tops.
- Hysteresis on chunk LOD so border chunks do not flip every frame.
- LOD vertex step per detail level.
- LOD config defaults for full, half, quarter and silhouette bands.
- Far chunks evicted outside the prefetch radius.
- Prefetch look-ahead along player velocity for chunk priority.
- Visible-but-missing chunks always requested before prefetch chunks.
- Streaming config clamps bad values.
- Streaming test that walks fast and fails on any visible pop-in.
- Chunk request budget of two per frame for smooth walking loads.
- Asset load budget with both an asset count and a byte limit.
- Oversized asset still starts on an empty frame.
- Duplicate asset requests are ignored.
- Terrain mesh budget of four jobs and 2 MiB per frame.
- Parallel meshing output checked equal to sequential output.
- Parallel meshing speedup printed by the benchmark.
- River bank height blend with a smooth bank slope.
- Cave mouth weight that fades inside the entrance.
- Realm border weight with bias and width.
- Realm border height blend without a step.
- Smoothstep helper with continuity test.
- Melee cone test that gives targets extra angular width from their body radius.
- Melee capsule test that checks feet, middle and head of a target.
- Projectile swept segment test across the whole tick move.
- Projectile capsule test with head and feet samples.
- Substep helper for fast moving shots.
- Reconnect backoff that grows and caps.
- Reconnect gives up after the configured maximum attempts.
- Reconnect resets attempts after a successful connection.
- Resume token stays the same across retries.
- Latency smoother reacts fast to a better link and slowly to a spike.
- Interpolation delay gets a cap so the game never feels sluggish.
- Spatial distance gain with a smooth cut-off at the hearing limit.
- Stereo pan that centres sounds at the listener's feet.
- Clarity value that drops with distance.
- Height counts toward sound distance.
- Audio modulus for far sounds that keeps the right distance.
- Mod block and mob content tables with load order.
- Mod UI element definition with anchor, offset, size and parent.
- Mod hook point list with snake_case names in `mod.ron`.
- Mod hooks kept per mod so two mods can hook the same event.
- Mod hooks looked up in load order by event.
- Mod UI element with unknown text key is skipped with a plain reason.
- Engine save envelope with version field and migration registry.
- Unversioned old JSON save read as version 1.
- Gold to coins migration step in the engine save migrator.
- Newer save version refused with a clear error and left untouched.
- Failed migration leaves the original save value unchanged.
- Terrain manifest version field defaults to version 1 when missing.
- Terrain manifest migrated in place on load and written back.
- Old terrain save test keeps the placed block and the inventory delta.
- Settings float validation rejects NaN and infinity.
- Settings integer validation falls back to defaults.
- Settings clamp for volumes and opacities.
- Graphics validation for view distance, LOD, FOV, gamma and exposure.
- Interface validation for UI scale and opacity values.
- Audio validation for volumes, channel counts and music spacing.
- Crash log file name is unique when two crashes share a second.
- Crash log write failure still shows the error screen.
- Crash report shows version, reason, location and next steps.
- Key rebinding reports conflicts and resets to defaults.
- Controller stick radial deadzone.
- Controller look and move sensitivity with invert Y option.
- UI scale clamp from 50 to 200 percent.
- UI scale percent setting maps to a scale factor.
- Window-relative UI scale for large screens.
- Localization fallback chain from region to base language to English.
- Empty locale text counts as missing and falls back.
- Missing text key resolves to the key, never an empty string.
- Missing key detector test that fails when a key is dropped.
- Mods panel text keys checked against English text files.
- Frame time stats with sliding window average, worst and 99th percentile.
- Frame time overlay text with ms, fps and worst frame.
- Debug screen lines for frame stats.
- Engine frame stats recorded each frame in the client main loop.
- Debug screen FPS line shows average, p99 and worst frame time.
- Headless frame budget benchmark prints average and p99 and fails over 12 ms.
- Client and server logs print the engine version at start.
- Title screen shows the engine version next to the game version.
- Module list for the engine in `common/src/engine/mod.rs`.
- Engine upgrade notes file with wiring status.
- Hooks fired for the UI build point when the Mods screen reloads.
- Mods screen reload path now goes through one refresh function.
