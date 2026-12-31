![Amalgam: The Shattered Realms — a world forged from what broke](brand/banner/amalgam-banner.png)

# Amalgam: The Shattered Realms

**A world forged from what broke.**

Amalgam is a community rebrand of [Veloren](https://veloren.net), the open-source multiplayer voxel RPG written in Rust. This repository contains the first identity pass: the new name, mark and icon suite, in-game title and labels, desktop metadata, and English player-facing copy, running on the Amalgam engine, based on the Veloren 0.18.0 source snapshot.

> **Status: pre-alpha with our own services in the repository.** The game runs on the Amalgam engine, based on Veloren 0.18.0. Amalgam has its own account service (`services/amalgam-auth`), website source (`website/`), operator files (`ops/`), and default server and account addresses (`common/src/brand.rs`). Worlds, plugins, and existing settings keep Veloren-compatible formats and identifiers. The source is public on GitHub ([ALMIGHTYKINGDOMS/amalgam-shattered-realms](https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms)) and the static website is live on Cloudflare at <https://amalgam-shattered-realms.amalgam-essentials.workers.dev/>. The account service and game server are not hosted yet; public builds, an update feed, and a launcher are not live.

## What changed in this pass

- **Brand system** in [`brand/`](brand/README.md): crystal-shard emblem and voxel key art (`brand/source/`), compact and horizontal lockups, app icon, multi-size Windows icon, README banner, main-menu backdrop, installer art, and reproducible generators, plus the in-game UI widget theme generator.
- **Canonical identity** in [`common/src/brand.rs`](common/src/brand.rs): one source of truth for the full title, short name, tagline, desktop app ID, window class, and window title.
- **In-game identity**: window title, Wayland app ID/class, main-menu logotype and version label, character-selection and HUD version labels, crash dialog, engine name, and Discord presence note.
- **Desktop and packaging** reissued as `com.amalgam.shatteredrealms`: desktop entry, AppStream metadata, Nix package metadata, Windows executable icon, and Linux icon.
- **English player-facing copy**: welcome notice, multiplayer account note, loading tips, and the Wanderer's Hat flavor line.
- **CLI and server defaults**: client help, server CLI/TUI names and descriptions, default server name, default server description/MOTD.
- **Documentation**: this README, contributing guide, plugin README, localization README, and changelog now lead with Amalgam and disclose upstream lineage.
- **Own account service** in [`services/amalgam-auth`](services/amalgam-auth): register, game token sign-in and validation, name lookups, and a browser account portal (sign up, sign in, change password, sign out game sessions, delete account). It speaks the login protocol the game client already uses and has unit and end-to-end tests.
- **Own defaults** in [`common/src/brand.rs`](common/src/brand.rs): the client and server now use `http://localhost:8081` for accounts and `localhost:14004` as the default server. Each address can be replaced at build time with `AMALGAM_AUTH_SERVER_URL` and `AMALGAM_SERVER_ADDRESS`.
- **Website source** in [`website/`](website/README.md): static home, play, self-host, news, privacy, and generated credits pages, plus the server registry (`servers.json`). No JavaScript and no external requests.
- **Operator files** in [`ops/`](ops/README.md): world backup script, reverse proxy example, account service and game server guides, and systemd unit examples.

## What is intentionally still Veloren

A rebrand should change what players see without breaking what already works. These remain upstream for now:

- Crate names (`veloren-*`) and existing `VELOREN_*` environment variables as legacy aliases.
- Save compatibility. The system userdata folder is now `amalgam`; old `veloren` saves and settings are copied over on first run, and the old `userdata/voxygen` config folder is copied to `userdata/amalgam`.
- Query protocol and plugin WIT namespace. The multiplayer protocol keeps upstream message types, so an Amalgam client and server talk to each other, but it has Amalgam-only additions (an optional item seam field and the `SeamFuse` craft event); upstream 0.18.0 peers are not wire-compatible.
- Upstream wiki/book links and community channels where a working Amalgam replacement does not exist yet.
- The Veloren name where it is factual attribution or a labeled upstream link.
- Copyright notices, the GPL license text, asset credits, and historical changelog entries.

Each retained name is deliberate. The rules and replacement path are in [`docs/amalgam/BRAND.md`](docs/amalgam/BRAND.md) and [`docs/amalgam/ROADMAP.md`](docs/amalgam/ROADMAP.md).

## Start here

| Document | What it answers |
|---|---|
| [Brand assets](brand/README.md) | Which logo/icon/banner file to use and how to rebuild the set |
| [Brand guidelines](docs/amalgam/BRAND.md) | Name rules, visual identity, voice, palette, and asset usage |
| [Provenance and release blockers](docs/amalgam/PROVENANCE.md) | What came from Veloren, what licenses apply, and what must be replaced before release |
| [Whole-game audit and execution plan](docs/amalgam/GAME_AUDIT_AND_PLAN.md) | What the repository contains today, which release gates are open, and the order to close them |
| [RPG remake blueprint](docs/amalgam/RPG_REMAKE_BLUEPRINT.md) | Whole-game audit against the "upgraded RPG fantasy remake of Minecraft" target, the full add/upgrade list, and the wave order |
| [Platform port plan](docs/amalgam/PLATFORM_PORT_PLAN.md) | How to make the game playable on PC, Android (APK), iOS, web, handhelds, and consoles: measured audit, blockers, phases, and costs |
| [Monetization plan](docs/amalgam/MONETIZATION_PLAN.md) | How the game can earn money: recommended model, prices, blockers, first 90 days, owner decisions, draft store copy, and fact sheet |
| [Game vision and expanded phase plan](docs/amalgam/GAME_VISION.md) | The four-act, eleven-phase plan to make Amalgam exceptional: upgrades, signature systems, metrics, team, and live ops |
| [Expansion Atlas](docs/amalgam/EXPANSION_ATLAS.md) | Nine realms across launch and post-launch waves: new verbs, hazards, creatures, resources, factions, dungeons, and events |
| [Crowns & Charters](docs/amalgam/KINGDOMS_AND_STRUCTURES.md) | NPC kingdoms, player-founded kingdoms, physical structures, living simulation, diplomacy, and opt-in conflict |
| [Technology Roadmap](docs/amalgam/TECH_ROADMAP.md) | Sixteen technical tracks: rendering, simulation, AI, networking, backend, tools, modding, QA, accessibility, and security |
| [Expansion Library](docs/amalgam/EXPANSION_LIBRARY.md) | Prioritized extra modes, weapon families, systems, quality-of-life, accessibility, creator tools, and dream backlog |
| [Rebrand and launch roadmap](docs/amalgam/ROADMAP.md) | Release gates, rebrand tasks, what remains, how long it takes, and the honest risks |
| [Improvement list](docs/amalgam/IMPROVEMENTS.md) | Audit summary and prioritized list for own servers, website, and the rest of the game |
| [Self-hosting guide](docs/amalgam/SELF_HOSTING.md) | How to run the account service, game server, website, and backups locally and in public |
| [Operations files](ops/README.md) | Local stack commands, account service options, deployment steps, security rules, and backup drills |
| [Design spec](docs/superpowers/specs/2026-12-29-amalgam-rebrand-design.md) | Scope, architecture, and acceptance criteria for this rebrand |
| [Implementation plan](docs/superpowers/plans/2026-12-29-amalgam-rebrand.md) | Task-by-task plan with files, commands, tests, and exit gates |

## Check the brand

```powershell
python scripts/check-amalgam-brand.py
python scripts/check-amalgam-brand.py --release
```

The default check validates asset dimensions, required files, constants, English UI copy, and desktop metadata. The `--release` check enforces public-release gates: no restricted soundtrack entries, no upstream Discord application ID, no upstream default auth endpoint or upstream client server/auth defaults, Amalgam-owned AppStream URLs, and a concrete support destination. As of 2026-12-31, all 404 release assertions pass (393 in development mode): the upstream Discord application ID is gone (Rich Presence stays off until an Amalgam app exists), AppStream lists owned URLs, the first-run notice points to the GitHub issue tracker, and the new player-visible name check passes. GitHub Actions runs the development check, the website check, a non-blocking release-gate report, and the Rust tests on each push (`.github/workflows/amalgam-checks.yml`).

Rebuild the brand, menu, and UI-theme art (requires Python 3.11+, Pillow, fontTools, and numpy; ImageMagick is optional for previews):

```powershell
python brand/tools/generate_brand_assets.py
python brand/tools/generate_menu_art.py
python brand/tools/generate_ui_theme.py
python scripts/build_asset_audit.py
python scripts/build_website.py
```

Rebuild the CC0 placeholder soundtrack (requires Python 3.11+, numpy, soundfile, and `ffmpeg` with libvorbis on `PATH`):

```powershell
python scripts/generate_placeholder_music.py
```

Build and check the website (regenerates credits, the server registry table, and asset copies):

```powershell
python scripts/build_website.py
python scripts/build_website.py --check
```

## Run the local stack

Start the account service, the game server, and the client from three terminals in the repository root:

```powershell
cargo run --release --bin amalgam-auth
cargo run --release --bin amalgam-server
cargo run --release --bin amalgam
```

The account portal runs at `http://localhost:8081/account/`; create an account there and use it in the client. The server listens on `localhost:14004`. The full guide, including public deployment and backups, is in [`docs/amalgam/SELF_HOSTING.md`](docs/amalgam/SELF_HOSTING.md) and [`ops/README.md`](ops/README.md). Test the account service with `cargo test -p amalgam-auth`.

### Portable Windows build

`scripts/package_windows_portable.py` packs the release executables, launchers, and assets into `dist/Amalgam-The-Shattered-Realms-<version>-windows-x64-portable.zip` (plus a `.sha256` file). Build the binaries first:

```powershell
cargo +nightly-2026-06-13 build --release --bin amalgam --bin amalgam-server --bin amalgam-auth
python scripts/package_windows_portable.py
```

Extract the zip anywhere and run `amalgam.cmd` (singleplayer), or `amalgam-auth.cmd` and `amalgam-server.cmd` for local multiplayer; `PLAY.txt` inside the zip lists the steps. `dist/` is git-ignored, so the zip stays local. The build, smoke tests, and the path to Android, iOS, web, and other platforms are in the [platform port plan](docs/amalgam/PLATFORM_PORT_PLAN.md).

## Build from source

The snapshot pins `nightly-2026-06-13` in [`rust-toolchain`](rust-toolchain). Install that toolchain, then run the client or server using the existing compatibility binary names:

```powershell
rustup toolchain install nightly-2026-06-13
cargo run --bin amalgam
cargo server
```

### Native shaderc library

By default the client links a native `shaderc` library instead of compiling shaderc from source. Building shaderc from source needs `ninja` and a working MSVC C++ toolchain, and it is slow; it is now opt-in through the `shaderc-from-source` Cargo feature.

- **Windows (MSVC):** build or install `shaderc_combined.lib`, then set the user environment variable `SHADERC_LIB_DIR` to the folder that holds it (for example `C:\Users\<name>\.local\shaderc`). Open a new terminal after setting it.
- **Linux / macOS:** install the `shaderc` development package from your package manager or distro, or set `SHADERC_LIB_DIR` the same way.
- **Force a source build instead:** `cargo build --bin amalgam --features shaderc-from-source`. This needs `ninja` on `PATH`. On the current Windows editing machine the source build still failed inside CMake with MSVC error D8050 even with Ninja and toolset 14.44, so use the native library there.

On 2026-12-30 `cargo check --workspace --bins` passed (including the new `amalgam-auth` crate), and `amalgam.exe` / `amalgam-server.exe` built and linked on Windows with the pinned nightly, Ninja 1.13.2, Visual Studio 2022/18 MSVC, and a locally built `shaderc_combined.lib` (shaderc-sys 0.10.1). `cargo test --locked -p amalgam-auth` passes 13 unit and 6 end-to-end tests (4 HTTP service tests and 2 tests that drive the real game-client `authc` library against the service); the brand check passes 393 assertions in development mode, the release check passes 404 in release mode, and the website check passes 550 assertions. The source is pushed to GitHub (`ALMIGHTYKINGDOMS/amalgam-shattered-realms`, branch `main`), and a Cloudflare Worker (`ops/cloudflare/amalgam-site-worker.js`) serves the website at `https://amalgam-shattered-realms.amalgam-essentials.workers.dev/`. The brand now uses a painted crystal emblem and voxel key art (`brand/source/`), and the in-game widgets, HUD bars, and menu panels use the matching ink, amber, and teal theme. On 2026-12-30 the release binaries also linked (release profile with fat LTO, 55m 39s): `amalgam.exe` 77 MB, `amalgam-server.exe` 47 MB, and `amalgam-auth.exe` 2.4 MB after the binary rename. On 2026-12-30 the release client was started from the repository and opened its 1920x1080 title window (`Amalgam: The Shattered Realms`) with the new crystal menu art, wordmark, `Pre-Alpha` label, the Amalgam account notice, and the Servers/Languages/Credits/Quit buttons (a pre-existing Windows firewall prompt for `amalgam-server` covered the centre of the screen). A client-window login and join test, visual QA of the other menus and sizes, code signing, and hosting the account service and game server are still open. Before distributing a build, run the full CI matrix and the launch gates in the roadmap.

## License, credits, and lineage

- Amalgam is derived from Veloren and is distributed under **GPL-3.0-or-later** for code. The upstream [`LICENSE`](LICENSE) is preserved.
- Game artwork, music, sound effects, and fonts have their own licenses; see [`assets/credits.ron`](assets/credits.ron) and [`docs/amalgam/PROVENANCE.md`](docs/amalgam/PROVENANCE.md).
- Amalgam is an independent community rebrand. It is not affiliated with, sponsored by, or endorsed by the Veloren project.
- The seven upstream soundtrack tracks (eight credit entries) that restricted use to Veloren or parody were replaced on 2026-12-30 with CC0 procedural placeholders from `scripts/generate_placeholder_music.py`. Those placeholders are alpha stand-ins for the Phase 8 score.
- On 2026-12-30 the other 72 active soundtrack files received credits entries in `assets/credits.ron` (title, artist, and artist link from `assets/voxygen/audio/soundtrack.ron`; license GPL-3.0-or-later, the repository default for files with no separate license). `Veloren Title Tune` had no artist or source, so it was replaced with a new original CC0 title placeholder from `scripts/generate_placeholder_music.py`. `docs/amalgam/ASSET_AUDIT.csv` now has 668 rows, all documented; see [`docs/amalgam/PROVENANCE.md`](docs/amalgam/PROVENANCE.md).
- Public naming and storefront clearance is tracked as a launch gate in the roadmap.
