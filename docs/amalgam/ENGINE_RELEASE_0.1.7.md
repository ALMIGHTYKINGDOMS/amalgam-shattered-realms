# Amalgam engine 0.1.7 release notes

Engine 0.1.7 unblocks the voxygen build, finishes the start-up loader and renderer backend wiring, adds the phone memory budget test and run log cap line, and adds the input device layer for pads (first half). Engine only: no new content, no gameplay change.

## Huge updates

- Every one of the 35 voxygen compile errors is fixed, so `cargo check --release -p veloren-voxygen` passes and the `main.rs` binary is type-checked for the first time since 0.1.3. Errors were in hud, figure, particle, simple and related files owned by other chats; those files are now owned on this branch.
- Missing `inventory_tabs` module reference and the `BagEvent::HubAction` / `BagEvent::QuickAction` arms that used it are removed from `hud/mod.rs`; the file did not exist in this branch.
- `hud/mod.rs`: removed arms for features not present on this branch (`crafting::Event::ResearchEra`, `GameInput::Mods`, `SwitchChannel`, `EmoteWheel`, `PushToTalk`, `QuickStack`, `QuickSort`, `Graphics::ChangeLookMode`) and the `overhead::Info.talking` field that `overhead.rs` does not have.
- `scene/figure/mod.rs`: removed the `CharacterState::Emote` arm because `CharacterState` on this branch has no `Emote` variant and there is no `EmoteAnimation`.
- `scene/figure/cache.rs`: figure key initializers now fill `overworld_art`; the overworld segment override block that returned a different greedy mesh type is removed, so the cache compiles with this branch's greedy mesher.
- `scene/figure/load.rs`: `FigureKey` patterns now include `overworld_art: _`.
- `scene/particle.rs`: the two `Particle` initializers fill `crack_pos: None`, and `handle_outcome` handles `Outcome::PortalHum` so the match is exhaustive.
- `scene/simple.rs`: calls to `get_or_create_model_with_outfit`, `get_model_with_outfit` and `get_model` pass the extra `overworld_art` argument (`None`).
- `hud/skillbar.rs`: `specs::WorldExt` is imported for `read_storage` / `read_resource`, and the horse stamina lookup no longer copies `Stats` (it maps the fields directly).
- `hud/crafting.rs`: the pseudo recipe fills `era: EraId::Stone`. `hud/fishing_smithing.rs`: rectangle height is `f64`. `survival.rs` and `fishing_smithing.rs`: widget id structs are public so the public `Widget` impls do not leak private types.
- Start-up registry load: new `startup_load::parse_ron_files_parallel` reads registry files once on several threads and parses each as RON; `load_registry_for_startup` loads registry files this way plus only the chosen language locale files. Voxygen `main.rs` calls this as the `asset registry (parallel loader)` start-up step and logs files, parsed count and locale stage to the run log. The old warm-up call is gone from `main.rs`.
- Headless start-up after stage now uses the same parser (`measure_after_parsed`), logs `registry parsed: N of M RON files` and the concurrent wall time, and reports the new stage times and total.
- Renderer backend wiring: `voxygen/src/render/renderer/mod.rs` now builds wgpu backends from `common::engine::render_backend::current_plan()` (Vulkan on Windows/Linux, Metal on macOS/iOS, Vulkan then OpenGL ES on Android) instead of the fixed `PRIMARY | SECONDARY`. If no backend in the plan is compiled in, it logs the clear "no usable graphics backend" message and returns `RenderError::CouldNotFindAdapter`. `WGPU_BACKEND` still overrides for manual tests.
- Memory budgets: new test `phone_memory_budgets_hold` checks the 512 MiB cap for the 4 GB phone class at 720p, that the cap holds for the engine estimate (chunk cache + mesh queue + atlas), that the PC, high phone and low phone estimates stay in order inside their caps, and that the phone total memory target is 2048 MiB or less.
- New device budget run log line: `device class <name>: frame target <ms> ms, hard budget <ms> ms, memory cap <MiB> MiB (phone total target <= 2048 MiB), worker threads <n> (<cores> cores)`.
- New input device layer `common/src/engine/input_devices.rs`: `GamepadKind` with Xbox, PlayStation and generic pads recognized from vendor id or name; `InputDevices` handles hot plug in and out and returns `PadChange::Added` / `Removed`; `resolve_mode` is the touch/controller switch rule. Remap page not built in this half.

## Small improvements

- `recognize_gamepad` maps Microsoft vendor `0x045e` to Xbox and Sony vendor `0x054c` to PlayStation.
- Name fallback recognizes "xbox", "xinput" and "microsoft" as Xbox; "playstation", "dualshock", "dualsense" and "sony" as PlayStation; everything else is generic.
- Vendor id wins over name text when both are present.
- `GamepadKind::name` gives the short names `xbox`, `playstation` and `generic` for logs and UI.
- `PadChange::Added` and `Removed` carry the pad id and recognized kind.
- Plugging the same pad id twice returns `None` and does not duplicate the entry.
- Unplugging an unknown pad id returns `None`.
- Connected pad list stays sorted by pad id.
- Unplugging the last pad clears controller mode and lets the rule fall back to Touch on a phone or KeyboardMouse on desktop.
- `InputDevices::note_input` tracks the last kind of input that arrived.
- `resolve_mode` never picks Controller when no pad is connected, even if pad input is passed.
- On a phone, a touch while a pad is connected switches to Touch; touch stays in control while touch is active.
- After touch is quiet for `SWITCH_QUIET_FRAMES` (15) frames, a connected pad takes over on a phone.
- Any pad input switches back to Controller at once.
- On desktop, keyboard/mouse stays in control until pad input arrives.
- Tests cover Xbox, PlayStation, generic pads, name fallback, hot plug in and out, duplicate plug, unknown unplug, last pad removal, and every touch/controller switch path.
- `PHONE_TOTAL_MEMORY_TARGET_MB` is a public constant set to 2048.
- `LOW_PHONE_ENGINE_CAP_MB` is a public constant set to 512.
- `engine_memory_estimate_mb` adds chunk cache, mesh queue (one 64 KiB mesh estimate per queue slot) and RGBA atlas bytes for the class memory setting.
- Low phone engine estimate is 8 MiB chunk cache + 2 MiB mesh queue + 1 MiB atlas = 11 MiB, well inside the 512 MiB cap.
- The memory test asserts the low phone estimate is at most half of the phone total target, leaving the other half for assets, the game and the OS.
- `DeviceBudget::summary` now says `memory cap` and includes the phone total target, in every class line.
- Headless start-up test checks `platform backend`, `device class`, `worker threads`, `memory cap`, `phone total target <= 2048 MiB`, `registry parsed` and `graphics backend plan` lines.
- `parse_ron_files_parallel` falls back to a single-thread loop for 0 or 1 files.
- `parse_ron_files_parallel` clamps worker count to 1..8 and shares one atomic index.
- `parse_ron_files_parallel` counts files that parse as `ron::Value`; invalid files are counted as not parsed, not fatal.
- `parse_ron_files_parallel` returns the first read error and stops, like `load_parallel`.
- `load_registry_for_startup` returns `None` when the assets folder is missing, so start-up never stops on it.
- `measure_after_parsed` returns the four stage loads, the parsed file count and the wall time of the concurrent group.
- The headless run log gets `registry parsed: N of M RON files` and `after concurrent wall: X ms` lines.
- `measure_before`, `measure_after` and `preload_for_startup` stay for the before case and compatibility.
- Renderer: `WGPU_BACKEND` values `vulkan`, `metal`, `dx12`, `primary`, `opengl`/`gl`, `secondary` and `all` still work exactly as before.
- Renderer: the plan selects only APIs that `compiled_in` says are in the build for the target OS.
- Renderer: if the plan selects an empty wgpu backend set, the clear error is logged and the renderer returns `RenderError::CouldNotFindAdapter`, which `main.rs` turns into the "Failed to select a rendering backend" message.
- Renderer: adapter listing and selection code below the backend choice is unchanged.
- Voxygen `main.rs` logs the registry loader stage summary into the same run log as the other stages.
- Voxygen `main.rs` keeps the parallel loader behind the existing `AMALGAM_ASSETS`, `assets` and `../assets` folder lookup.
- `hud/mod.rs` no longer references the missing `inventory_tabs` module anywhere.
- `voice_speakers` in `hud/mod.rs` stays for voice state; only the nonexistent overhead field was removed.
- `hud/survival.rs` and `hud/fishing_smithing.rs` id structs are now `pub` inside their `widget_ids!` blocks.
- `Stats` horse stamina fix reads `animal_stamina` and `animal_gallop_exhausted` from a borrowed `Stats`.
- `Recipe` pseudo recipe in crafting UI fills `era` with `EraId::Stone`.
- `fishing_smithing.rs` result panel height is computed in `f64` to match conrod rectangle sizes.
- No game content, map, item, recipe or locale files were changed in this round.
- Version line reports 0.1.7 in brand, run log header and release notes test.
- Release notes list adds 0.1.7 and the notes test checks 0.1.0 to 0.1.7.
- `cargo check --release -p veloren-voxygen` passes with 0 errors after the fixes.
- `cargo check --release -p veloren-common -p veloren-server` passes.
- The `main.rs` binary is type-checked as part of the voxygen check.
- What still needs a real pad: the gilrs/Android/iOS event source feeding `InputDevices`; the interface is tested headless.
- What still needs a real window or phone: on-device adapter selection, Metal/GLES rendering, Android and iOS builds.

## Check results

- Engine tests, headless start-up test, release notes test and checks: see `docs/amalgam/ENGINE_NIGHT.md` round 9.
