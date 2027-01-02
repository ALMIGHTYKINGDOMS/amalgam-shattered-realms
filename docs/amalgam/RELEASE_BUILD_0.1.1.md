# Amalgam 0.1.1 release build

Version: 0.1.1 (engine version in `common/src/brand.rs` and `VERSION.txt`)
Base: `voxygen-fix` at `a10bb14`
Release branch: `release-0.1.1`, pushed to `voxygen-fix`
Build commit: `38ccd4f` (crash fixes, tests, workflow) plus the docs commit that adds this note; exe version string `3375db1e [2027-01-02]` (engine 0.1.1).

## Merges into release-0.1.1

Each branch merged separately, one commit each, both features kept:

| Branch | Commit | Conflicts |
| --- | --- | --- |
| `mythic-beasts` | `c8b988f` | 20 (mob_art union, i18n, recipes, block/rtsim site union) |
| `sky-caves` | `8a15e94` (round 9) | 9 (sfx.ron/sfx mod union, hud/mod.rs, load.rs imports) |
| `hearthwake-wire` | `12a44c7` | 8 (bosses.rs tables, internal.ftl, story imports) |
| `navy-pirates` | `8244142` | 16 (particle.rs, load.rs, sfx.ron 17 Navy blocks) |
| `ocean-deep` | `baf46ab` | 28 (3-way text merges; bosses/kingdoms kept ours) |

## Compile fixes

- Removed a duplicate `id_for_block` in `common/src/overworld_blocks.rs`.
- Removed a duplicate match arm in `rtsim/src/generate/site.rs`.
- Restored `handle_class` and `handle_class_point` in `server/src/cmd.rs`.
- Fixed the navy ship event name and two borrows in `server/src/events/interaction.rs`.
- Repaired the broken `Outcome::NavySfx` and `Outcome::OceanBossSfx` match arms and duplicate enum variants in `voxygen/src/audio/sfx/mod.rs`.
- Restored the shipyard panel fields, drawing and look code in `voxygen/src/hud/mod.rs` and `voxygen/src/session/mod.rs` that the navy merge had deleted.
- `cargo check --release` clean for `veloren-common`, `veloren-world`, `veloren-server`, `veloren-voxygen`.

## Data repairs after the merges

- Rebuilt `assets/voxygen/audio/sfx.ron` (595 entries). Merge damage had left 43 blocks without closing brackets.
- Rebuilt `assets/common/overworld_art/mob_art.ron` (264 mobs, 46 sound families). Adds the 4 new mythic/sky mobs, the 10 Hearthwake delve bosses (their branch had appended them after the end of the file) and restored the 4 navy entries with shallow indentation.
- Added 10 delve boss voice kinds in `voxygen/src/audio/sfx/mod.rs` and their 40 Utterance blocks in `sfx.ron`.
- Added a `run` clip to the 10 delve boss animations and rewrote their textures as valid 512x512 PNGs (the generator had written 16x16 files with chunks in wrong order).
- Fixed `fishing.ftl`: golden carp description and the ice cod entries.
- Updated mob/family counts in `common/tests/overworld_mobs.rs` and `common/tests/overworld_art_resolution.rs` and allowed the `realm_delve_bosses` model folder there.

## Shader crash fix (bind group 4 on Radeon)

- Cause: PBR terrain textures were bound in shader `set = 4` (group 4, bindings 0-5). The user's Radeon reports `max_bind_groups = 8` but shader/pipeline creation with group 4 still failed; the rest of the renderer uses at most groups 0-3.
- Fix: PBR terrain textures moved to group 2, bindings 4-9 in `assets/voxygen/shaders/terrain-frag.glsl`. `TerrainAtlasLayout` replaces the old `pbr_terrain_layout`, the PBR textures are bound in the terrain atlas bind group, and group 4 was removed from the terrain pipeline layout and drawer.
- Guard test: `voxygen/tests/shader_bind_groups.rs` scans all shaders and render sources for `set = N`, `@group(N)`, `set_bind_group(N)` and `bind_group_layouts` lists with more than 4 entries, and checks the PBR bindings are in group 2.
- First real run after the fix: the window opened, the menu rendered on the Radeon and the startup log shows all shaders compiling.

## Crash 1: sprite manifest missing `Seamforge`

- Cause: `SpriteKind::Seamforge = 0x2A` (new seamforge crafting station) was added to `common/src/terrain/sprite/mod.rs` but had no entry in `assets/voxygen/voxel/sprite_manifest.ron`. Loading `voxygen.voxel.sprite_manifest` failed with `Missing entries in the sprite manifest for these sprites: [Seamforge]` at `voxygen/src/scene/terrain/mod.rs`.
- Checked every `SpriteKind` against the manifest: `Seamforge` was the only missing kind (414 kinds, 413 entries before the fix).
- Fix: added a `Seamforge` entry to `sprite_manifest.ron` using the existing model `voxygen.voxel.sprite.crafting_station.seamforge` (12x12x16 vox, offset (-6.0, -6.0, 0.0)), and copied the updated manifest into `Build_Amalgam_0.1.1/assets/voxygen/voxel/`.
- Tests: `every_sprite_kind_has_a_manifest_entry` in `voxygen/src/scene/terrain/sprite.rs` loads the real manifest through `SpriteSpec` and fails on any missing kind; `voxygen/tests/sprite_manifest.rs` checks the real manifest keys against `SpriteKind::all()`.
- Selfcheck: `voxygen/src/selfcheck.rs` now loads the sprite manifest with the same code as the client (`check_sprite_manifest`) and fails the `sprite manifest` check if any kind is missing or the manifest is invalid.

## Crash 2: missing `EventBus<SetCosmeticEvent>` when a world loads

- Cause: the new character-creation/cosmetic events `SetCosmeticEvent` and `FinishOutfitEvent` had handlers (`server/src/events/cosmetic.rs`) and were emitted by server systems (`server/src/sys/msg/in_game.rs`), but they were missing from the `server_events!` list in `server/src/events/event_types.rs`. `register_event_busses` therefore never inserted `EventBus<SetCosmeticEvent>` or `EventBus<FinishOutfitEvent>`, and the msg system panicked when it fetched the bus during world load (client stuck at "Authenticating...").
- Checked every `event_dispatch::<...>` / `EventBus<...>` use in `server/src` against the list: only `SetCosmeticEvent` and `FinishOutfitEvent` were missing. `PickRaceEvent`, `PickClassEvent`, `AssignClassSkillEvent`, `UnlockClassSkillEvent`, `CastClassSkillEvent`, `ChangeBodyEvent`, `ChangeStanceEvent` and the other new character-creation events were already listed.
- Checked the new character-creation components: `ClassPath`, `Race`, `Outfit`, `CharacterCreation` and `TechEra` are registered in `common/state/src/state.rs` (`setup_ecs_world`), so client and server worlds both have them.
- Fix: added `SetCosmeticEvent` and `FinishOutfitEvent` to the imports and the `server_events!` list in `server/src/events/event_types.rs`, so `register_event_busses` inserts both buses on every server/singleplayer world.
- Test: `singleplayer_server_world_registers_event_busses_and_runs_cosmetic_systems` in `server/src/events/event_types.rs` builds a `State::server` world (the same state a singleplayer world uses), registers all event buses, checks every `server_events!` bus exists and the character-creation component storages exist, then runs the cosmetic event systems with `FinishOutfitEvent` and `SetCosmeticEvent` and checks the outfit is marked prompted.

## Tests

- `veloren-common` targeted reruns: `hearthwake_art` (3 passed), `fishing` (5), `mythic_round7` (6), `overworld_art_resolution` (3), `overworld_mobs` (1), `sky_caves` (21) all pass.
- First full `veloren-common` run before the data repairs: 554 lib tests passed, 1 failed (`engine::parallel::tests::parallel_meshing_gains_on_multiple_chunks`, a timing test that fails under CPU load), plus the failures fixed above.
- `cargo test --release -p veloren-voxygen --test shader_bind_groups`: 2 passed, 0 failed (`terrain_pbr_bindings_are_in_group_2`, `no_shader_or_render_binding_uses_group_4_or_higher`).
- `cargo test --release -p veloren-voxygen --test sprite_manifest`: 1 passed, 0 failed (`every_sprite_kind_has_a_manifest_entry`).
- `cargo test --release -p veloren-server --lib events::event_types::tests::singleplayer_server_world -- --nocapture`: 1 passed, 0 failed (92 filtered out): builds `State::server`, registers all event buses, checks every `server_events!` bus and the character-creation storages, runs the `FinishOutfitEvent` and `SetCosmeticEvent` systems.
- Full `veloren-common`, `veloren-world` and `veloren-voxygen` test reruns: see final build report.

## Client exe (0.1.1)

- Path: `Build_Amalgam_0.1.1/Amalgam.exe`
- Size: 90,368,512 bytes
- SHA-256: `2e41b0e2745e5018383f43cf28154d4e9ad33fc516ceabe60bc1750e2e5fbf9a`
- Built from `38ccd4f` with the release profile (opt-level 3, fat LTO, panic=abort).
- `--version`: `amalgam 3375db1e [2027-01-02]`
- `./Amalgam.exe --selfcheck`: exit 0, `RESULT: PASS (10 passed, 0 failed)`:
  - logs dir writable; config dir ready; settings loaded (en, audio Automatic)
  - assets dir `Build_Amalgam_0.1.1/assets`
  - shader bind groups: 69 shader files, all sets <= 3
  - sprite manifest: all sprite kinds have entries
  - i18n: 36 locale bundles loaded
  - gpu adapter: AMD Radeon(TM) Graphics (Vulkan, IntegratedGpu) max_bind_groups=8 (plus Dx12, Gl and Basic Render Driver adapters)
  - audio: default output device present
  - world assets: default world map present
  - window skipped, world load not run (selfcheck never opens a window)
- Assets updated in the package: `assets/voxygen/voxel/sprite_manifest.ron` (added `Seamforge`).

## Server exe and headless start

- Path: `Build_Amalgam_0.1.1/Amalgam-Server.exe`
- Size: 41,748,992 bytes
- SHA-256: `731cd245c50694e634e4da533f3afe1b70f20f2712abe435d021c988a4bf297c`
- Built from `38ccd4f` with `cargo build --release -p veloren-server-cli --bin amalgam-server` (includes the `SetCosmeticEvent` / `FinishOutfitEvent` bus fix).
- `--version`: `Amalgam server CLI 165b51c [2027-01-01]`
- Headless start (`--no-auth -n`, temp `AMALGAM_USERDATA`, `VELOREN_ASSETS=Build_Amalgam_0.1.1/assets`): PASS.
  - The default ports 14004/14005/14006 were already in use on this PC by another server process (`qa-bot/target/debug/amalgam-server`, PID 9048), so the first try failed with `ListenFailed(AddrInUse)` on 14004.
  - Retry with free fixed ports in `server/server_config/settings.ron`: game `[::]:14014` and `0.0.0.0:14014`, query `0.0.0.0:14016`, web `127.0.0.1:14015` (`server-cli/settings.ron`).
  - Log lines from the run:
    - `INFO amalgam_server: Starting server...`
    - `INFO veloren_server: Server data dir is: ...\amalgam-server-headless-test\server`
    - `INFO veloren_world::sim: Starting world generation`
    - `INFO veloren_world::civ: all civilisations created initial_civ_count=48`
    - `INFO veloren_world::civ: all sites placed cnt=214`
    - `INFO veloren_server: Server version: 165b51c [2027-01-01]`
    - `INFO veloren_server: Amalgam: The Shattered Realms (engine 0.1.1)`
    - `INFO amalgam_server: Server is ready to accept connections. web_port=14015 gameserver_addresses=Map { iter: IntoIter([Tcp { address: [::]:14014 }, Tcp { address: 0.0.0.0:14014 }]) }`
    - `INFO amalgam_server::web: listening on 127.0.0.1:14015`
    - `INFO veloren_network::channel: Accepting Tcp from remote_addr="127.xxx.0.xxx:58802" cid=0` (after a test TCP connect to 127.0.0.1:14014)
  - `netstat` showed TCP 0.0.0.0:14014, TCP [::]:14014 and TCP 127.0.0.1:14015 LISTENING, and UDP 0.0.0.0:14016 listening, owned by the server PID.
  - World files written: `server/saves/db.sqlite` (147,456 bytes) and `server/terrain/world.ron` plus `server/terrain/286bd31f-.../`.
  - The server was stopped after the check and the temp userdata folder was removed; the existing `qa-bot` server on 14004 was not touched.

## Linux server workflow

- Path: `.github/workflows/linux-server-release.yml`
- Trigger: push a tag that starts with `v` (for example `git push origin v0.1.1`), or run the workflow by hand from GitHub Actions and enter the tag.
- Runner: `ubuntu-24.04`; installs `build-essential pkg-config libssl-dev mold` (the workspace `.cargo/config.toml` uses the `mold` linker for Linux x86_64), installs the toolchain from `rust-toolchain` (`rustup show`), builds `veloren-server-cli --bin amalgam-server` in release mode.
- Packages `amalgam-server-linux-x86_64/` with the binary, `start-server.sh`, `README.txt` (ports, env vars, settings and saves) and the `assets/common`, `assets/world`, `assets/server` and `assets/credits.ron` folders, zips it as `amalgam-server-linux-x86_64-<tag>.zip` and uploads it to the GitHub release for the tag (`softprops/action-gh-release`).
- Not run against any of David's accounts; not executed locally (Linux cross-build is not possible on this PC: no `cc` linker for `x86_64-unknown-linux-gnu` and WSL is not installed).

## Not tested

- New client exe in a real game session (menu -> world load -> character creation/outfit -> gameplay) on David's PC: only `--selfcheck` and the automated tests were run headless here.
- Linux server zip/workflow has not run on GitHub Actions yet.
- Standalone server was only started headless with `--no-auth -n` for a short time (no client connected).

## Game modes (game-modes branch)

The `game-modes` branch adds per-world Survival, Creative and Hardcore modes to Amalgam 0.1.1. Design details are in `docs/amalgam/GAME_MODES.md`.

### Huge

- Per-world mode selection: each singleplayer world is created in Survival, Creative or Hardcore, shown on the world list as `[Survival]`, `[Creative]` or `[Hardcore]`, and saved in `meta.ron` V3 plus `world_mode.json` (V1/V2 worlds load as Survival).
- Mode settings panel in world select: Survival and Creative switch from the panel; Hardcore has a warning and confirm screen, locks the mode forever and can only be chosen before world generation.
- Creative: flight (`CanFly`, gravity off, vertical input up to 10 m/s), no damage, full health and energy, instant block break in one hit, no drops, no item consumption on placement, reach 64 blocks and fast edit rate (at least 256 edits/s), claim permission bypass for building.
- Creative palette: search over the real `common.items.*` asset list, press to get a stack of 64 (`/give_item`), time day/night, weather clear/rain/storm, spawn sheep/wolf, clone and delete structure buttons.
- Creative pause menu: Creative Palette button and Switch to Survival button, plus the note that drops and achievements are off while Creative is active (achievement flag reserved; no achievement subsystem exists yet).
- New commands: `/world_mode <survival|creative>`, `/clone_structure <dx> <dy> <dz> [radius]`, `/delete_structure [radius]`, `/survival_goals`.
- Survival hunger and thirst: 100 hunger in 40 minutes and 100 thirst in 30 minutes, sitting stops drain, food restores 35 hunger/10 thirst, drink restores 40 thirst/10 hunger, zero needs deal 1.0 damage/s, sitting heals 0.25/s; needs saved per character in `survival_needs.json`.
- Hardcore: one life, death writes `dead = true` to the world state file, blocks respawn, and the world list shows `[DEAD]` with a description and no Play button; the dead lock survives reload and the world can be viewed but not entered.
- Hardcore difficulty changes: food and healing x0.5, hunger/thirst drain x1.5, night incoming damage x1.25, rest healing x0.5.
- Survival night danger and clear early goals: night incoming damage x1.10, `hud-survival-goals` HUD hint and `/survival_goals` chat command list gather wood, craft tools, eat and drink, build a shelter and set a waypoint.
- World-select Dead state and singleplayer guard: a dead Hardcore world cannot be started even if a start message is sent, and `meta.ron` is upgraded to V3 with backward-compatible loading of V1 and V2.

### Small

- New `common/src/world_mode.rs` module holding `WorldMode`, `WorldModeState`, `ActiveWorldMode`, `SurvivalNeeds` and `CanFly` with shared rule numbers and state-file helpers.
- Shared enums only gained new variants: three new ECS components registered in `common/state` and synced in `common/net`, plus four new chat command variants.
- Hunger/thirst HUD line for Survival and Hardcore (`hud-needs`); hidden in Creative.
- Food and drink items now restore hunger/thirst through the existing consumable use path; no existing recipe, item or tool numbers were rebalanced.
- `server::Settings::singleplayer` reads the world mode from `world_mode.json`; multiplayer uses `GameplaySettings.mode` with a serde default of Survival.
- i18n keys added in `assets/voxygen/i18n/en/common.ftl` for mode names, dead text, Hardcore warning, goals, pause-menu buttons, palette labels and needs line.
- Tests: 4 in `veloren-common::world_mode` and 3 in `veloren-server::world_mode` covering mode keys, Hardcore death persistence and reload lock, Survival not dead, mode switching and needs numbers.
- Design document `docs/amalgam/GAME_MODES.md` with the 0.1.1 content survey, exact mode rules and numbers, UI, saved data, multiplayer interaction and the ranked top 10 remaining play-loop gaps.

### Not tested

- No live client was run: UI layout and feel of the new mode panel, confirmation overlay, palette, pause-menu buttons and needs HUD were not viewed.
- Creative flight controls and multiplayer non-admin Creative command permissions were not played.
