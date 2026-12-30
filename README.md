![Amalgam: The Shattered Realms — a world forged from what broke](brand/banner/amalgam-banner.png)

# Amalgam: The Shattered Realms

**A world forged from what broke.**

Amalgam is a community rebrand of [Veloren](https://veloren.net), the open-source multiplayer voxel RPG written in Rust. This repository contains the first identity pass: the new name, mark and icon suite, in-game title and labels, desktop metadata, and English player-facing copy, built on the Veloren 0.18.0 source snapshot.

> **Status: pre-alpha identity fork.** The game is still Veloren 0.18.0 under the hood. Online play and account creation still use Veloren's services, while worlds, plugins, and existing settings keep Veloren-compatible formats and identifiers. Amalgam-operated accounts, update feeds, launcher, official servers, and public builds are not live yet.

## What changed in this pass

- **Brand system** in [`brand/`](brand/README.md): shard-hex mark, compact and horizontal lockups, app icon, multi-size Windows icon, README banner, and a reproducible generator script.
- **Canonical identity** in [`common/src/brand.rs`](common/src/brand.rs): one source of truth for the full title, short name, tagline, desktop app ID, window class, and window title.
- **In-game identity**: window title, Wayland app ID/class, main-menu logotype and version label, character-selection and HUD version labels, crash dialog, and Discord presence note.
- **Desktop and packaging** reissued as `com.amalgam.shatteredrealms`: desktop entry, AppStream metadata, Nix package metadata, Windows executable icon, and Linux icon.
- **English player-facing copy**: welcome notice, multiplayer account note, loading tips, and the Wanderer's Hat flavor line.
- **CLI and server defaults**: client help, server CLI/TUI names and descriptions, default server name, default server description/MOTD.
- **Documentation**: this README, contributing guide, plugin README, localization README, and changelog now lead with Amalgam and disclose upstream lineage.

## What is intentionally still Veloren

A rebrand should change what players see without breaking what already works. These remain upstream for now:

- Crate names (`veloren-*`), binary names (`veloren-voxygen`, `veloren-server-cli`), `.cargo` aliases, and existing `VELOREN_*` environment variables.
- Userdata/config directories and save compatibility.
- Multiplayer protocol, query protocol, plugin WIT namespace, and the default authentication server (`auth.veloren.net`).
- Upstream account portal, wiki/book links, and community channels where a working Amalgam replacement does not exist yet.
- Copyright notices, the GPL license text, asset credits, and historical changelog entries.

Each retained name is deliberate. The rules and replacement path are in [`docs/amalgam/BRAND.md`](docs/amalgam/BRAND.md) and [`docs/amalgam/ROADMAP.md`](docs/amalgam/ROADMAP.md).

## Start here

| Document | What it answers |
|---|---|
| [Brand assets](brand/README.md) | Which logo/icon/banner file to use and how to rebuild the set |
| [Brand guidelines](docs/amalgam/BRAND.md) | Name rules, visual identity, voice, palette, and asset usage |
| [Provenance and release blockers](docs/amalgam/PROVENANCE.md) | What came from Veloren, what licenses apply, and what must be replaced before release |
| [Game vision and expanded phase plan](docs/amalgam/GAME_VISION.md) | The four-act, eleven-phase plan to make Amalgam exceptional: upgrades, signature systems, metrics, team, and live ops |
| [Expansion Atlas](docs/amalgam/EXPANSION_ATLAS.md) | Nine realms across launch and post-launch waves: new verbs, hazards, creatures, resources, factions, dungeons, and events |
| [Crowns & Charters](docs/amalgam/KINGDOMS_AND_STRUCTURES.md) | NPC kingdoms, player-founded kingdoms, physical structures, living simulation, diplomacy, and opt-in conflict |
| [Technology Roadmap](docs/amalgam/TECH_ROADMAP.md) | Sixteen technical tracks: rendering, simulation, AI, networking, backend, tools, modding, QA, accessibility, and security |
| [Expansion Library](docs/amalgam/EXPANSION_LIBRARY.md) | Prioritized extra modes, weapon families, systems, quality-of-life, accessibility, creator tools, and dream backlog |
| [Rebrand and launch roadmap](docs/amalgam/ROADMAP.md) | Release gates, rebrand tasks, what remains, how long it takes, and the honest risks |
| [Design spec](docs/superpowers/specs/2026-12-29-amalgam-rebrand-design.md) | Scope, architecture, and acceptance criteria for this rebrand |
| [Implementation plan](docs/superpowers/plans/2026-12-29-amalgam-rebrand.md) | Task-by-task plan with files, commands, tests, and exit gates |

## Check the brand

```powershell
python scripts/check-amalgam-brand.py
python scripts/check-amalgam-brand.py --release
```

The default check validates asset dimensions, required files, constants, English UI copy, and desktop metadata. The `--release` check enforces public-release gates: no restricted soundtrack entries, no upstream Discord application ID, no upstream default auth endpoint, Amalgam-owned AppStream URLs, and a concrete support destination.

Rebuild the brand assets (requires Pillow, fontTools, and ImageMagick 7 with `magick` on `PATH`):

```powershell
python brand/tools/generate_brand_assets.py
```

## Build from source

The snapshot pins `nightly-2026-06-13` in [`rust-toolchain`](rust-toolchain). Install that toolchain, then run the client or server using the existing compatibility binary names:

```powershell
rustup toolchain install nightly-2026-06-13
cargo run --bin veloren-voxygen
cargo server
```

A full Rust build was not run during this rebrand pass because the pinned nightly was unavailable on the editing machine. Before distributing a build, run the full CI matrix and the launch gates in the roadmap.

## License, credits, and lineage

- Amalgam is derived from Veloren and is distributed under **GPL-3.0-or-later** for code. The upstream [`LICENSE`](LICENSE) is preserved.
- Game artwork, music, sound effects, and fonts have their own licenses; see [`assets/credits.ron`](assets/credits.ron) and [`docs/amalgam/PROVENANCE.md`](docs/amalgam/PROVENANCE.md).
- Amalgam is an independent community rebrand. It is not affiliated with, sponsored by, or endorsed by the Veloren project.
- Several upstream soundtrack entries restrict use to Veloren or parody. They remain in this development snapshot for compatibility but block a public Amalgam release until replaced or separately licensed.
- Public naming and storefront clearance is tracked as a launch gate in the roadmap.
