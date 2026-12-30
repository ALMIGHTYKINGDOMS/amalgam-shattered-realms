# Provenance, licensing, and release blockers

Last reviewed: 2026-12-30.

This document records where Amalgam: The Shattered Realms came from, what this
rebrand changed, what licenses apply, and what must be resolved before any
public Amalgam build ships.

## 1. Upstream lineage

- **Upstream project:** Veloren, <https://gitlab.com/veloren/veloren> and
  <https://veloren.net>.
- **Imported snapshot:** Veloren workspace version `0.18.0`, edition 2024,
  Rust toolchain `nightly-2026-06-13`, downloaded as a source archive with no
  upstream Git metadata.
- **Local baseline:** commit `ac1bebe` (`chore: import Veloren 0.18.0 source
  snapshot as baseline`) contains the untouched files used as the starting
  point. All rebrand originals are recoverable from that commit.
- **Relationship:** Amalgam is an independent community rebrand. It is not
  affiliated with, sponsored by, or endorsed by the Veloren project.
- **Upstream assets and code:** remain the property of their respective
  authors and contributors under the licenses recorded in `LICENSE`,
  `assets/credits.ron`, and per-asset license files.

## 2. What this rebrand added and replaced

### Added

- `brand/` artwork family: mark, compact lockup, horizontal lockup, rounded
  app icon, multi-size ICO, banner, and generator script.
- `common/src/brand.rs` constants.
- `assets/voxygen/com.amalgam.shatteredrealms.desktop` and
  `assets/voxygen/com.amalgam.shatteredrealms.metainfo.xml`.
- `scripts/check-amalgam-brand.py`.
- Brand, provenance, roadmap, design-spec, and implementation-plan documents.

### Replaced

- `assets/voxygen/element/v_logo.png` now contains the Amalgam compact lockup
  instead of the Veloren wordmark.
- `assets/voxygen/logo.ico` now contains the Amalgam icon family instead of
  the Veloren `V` icon.
- `assets/voxygen/com.amalgam.shatteredrealms.png` replaces the old
  `assets/voxygen/net.veloren.veloren.png` runtime icon.

### Removed from active paths

- `assets/voxygen/net.veloren.veloren.desktop`
- `assets/voxygen/net.veloren.veloren.metainfo.xml`
- `assets/voxygen/net.veloren.veloren.png`
- `assets/voxygen/element/v_logo.vox`
- Upstream Veloren banners and screenshots in `README.md` and AppStream
  metadata.

All removed originals remain available in baseline commit `ac1bebe`. Removing
brand artwork from active paths does not remove upstream copyright, license,
or credit obligations.

### Preserved

- `LICENSE` (GPL-3.0-or-later text) unchanged.
- `assets/credits.ron` structure and credits unchanged.
- Upstream `CHANGELOG.md` entries preserved below the new identity-pass section.
- Internal crate names, binary names, environment variables, userdata paths,
  plugin WIT namespaces, network protocol values, and auth defaults.

Later gameplay additions (Seamcraft, 2026-12-30) added optional fields to the
item and crafting messages. Protocol constants and message types are otherwise
unchanged, but upstream 0.18.0 peers are no longer wire-compatible; use an
Amalgam client and server together.

## 3. License inventory

| Work | License / status | Obligation or note |
|---|---|---|
| Veloren-derived Rust code | GPL-3.0-or-later | Keep copyright and license notices; distribute corresponding source; mark modifications. This fork's rebrand changes are documented in `CHANGELOG.md` and this file. |
| New Amalgam brand artwork in `brand/` | Distributed with this repository under GPL-3.0-or-later | Generated for this fork by `brand/tools/generate_brand_assets.py`; no upstream logo pixels or outlines reused. Fonts used for outlines are OFL and already distributed with the game. |
| Brand documentation | Project documentation, distributed with the repository | May quote upstream names and links for attribution. |
| Fonts in `assets/voxygen/font/` | OFL, CC-BY 4.0, and other licenses listed in `assets/credits.ron` and sibling license files | Preserve license files when redistributing fonts. |
| Other game art, sound, music, models | Per-asset licenses in `assets/credits.ron` and asset directories | Must be checked individually before release; attribution and share-alike duties vary. |
| Upstream Veloren name and logo | Upstream project identity | Do not use the Veloren logo or `V` icon in Amalgam branding. Use `Veloren` only for factual attribution and labeled upstream links. |

`assets/credits.ron` mixes GPL-default entries with CC-BY, CC-BY-SA, and CC0
entries. The asset-by-asset audit is tracked in `docs/amalgam/ASSET_AUDIT.csv`
(668 rows, 668 documented, 0 uncredited, 0 noncommercial on 2026-12-30).

## 4. Known hard release blockers

### 4.1 Restricted soundtrack entries (resolved for alpha on 2026-12-30)

Upstream `assets/credits.ron` had eight music credit entries covering seven
GeekyGami tracks that added this restriction:

> Should not be used in other games than Veloren unless it is parody.

All seven files, plus the uncredited `Veloren Title Tune`, were replaced on
2026-12-30 with original CC0 procedural placeholders, synthesized from scratch
by `scripts/generate_placeholder_music.py` with no third-party samples,
recordings, or melodies:

| Placeholder | Replaced track | File |
|---|---|---|
| Hearthwake Morning | Life of a Background Mob | `assets/voxygen/audio/soundtrack/town/life_of_a_background_mob.ogg` |
| Moonlit Canopy (Amalgam placeholder) | Moonlit Canopy | `assets/voxygen/audio/soundtrack/overworld/moonlit_canopy.ogg` |
| A Heart's Ice-Cold Protection (Amalgam placeholder) | A Heart's IceCold Protection | `assets/voxygen/audio/soundtrack/dungeon/a_hearts_ice-cold_protection.ogg` |
| Stargazing (Amalgam placeholder) | Stargazing | `assets/voxygen/audio/soundtrack/overworld/stargazing.ogg` |
| Cavernous Hollow (Amalgam placeholder) | Cavernous Hollow | `assets/voxygen/audio/soundtrack/cave/cavernous_hollow.ogg` |
| Still Heart's Coffin (Amalgam placeholder) | Still Heart's Coffin | `assets/voxygen/audio/soundtrack/dungeon/still_hearts_coffin.ogg` |
| Ballerine Macabre (Amalgam placeholder) | Ballerine Macabre | `assets/voxygen/audio/soundtrack/overworld/ballerine_macabre.ogg` |
| Shattered Realms (Amalgam title placeholder) | Veloren Title Tune | `assets/voxygen/audio/soundtrack/veloren_title_tune.ogg` |

Each replacement is credited in `assets/credits.ron` as CC0-1.0 with its new
author and file path; the title tune is played by `voxygen/src/audio/mod.rs`. The restricted credit entries were removed. The six
entries referenced by `assets/voxygen/audio/soundtrack.ron` also received the
new title, artist field, and measured length; `Ballerine Macabre` is not
referenced by any active manifest. The release checker no longer reports
restricted music.

The generator renders WAV with soundfile and encodes Ogg Vorbis through
`ffmpeg` (`libvorbis`). Direct Ogg writes from soundfile crashed on the Windows
editor machine and left zero-frame files; the script now rejects zero-frame or
wrong-duration output. Phase 8 replaces these placeholders with the commissioned
score.

**Resolved 2026-12-30:** the 72 active soundtrack files that had no entry in
`assets/credits.ron` now have credits entries built from the manifest metadata
(title, artist, and artist link when present; of the 72 tracks, 65 have an
artist link across 18 distinct links and 7 have none). They carry GPL-3.0-or-later,
the repository default for files with no separate license (the baseline README
FAQ says the game is GPL-3.0; the `credits.ron` header says an omitted license
means GPL3; `soundtrack.ron` has no license field). `Veloren Title Tune` had
neither an artist nor a source link and is used as title music by
`voxygen/src/audio/mod.rs`, so it was replaced with a new original CC0
placeholder (`veloren_title_tune.ogg`, 43.0 s, seed 808; listed in the §4.1
table) and credited in `assets/credits.ron`. All 668 rows in
`ASSET_AUDIT.csv` are now documented. Optional due
diligence before a paid release: ask the top artists for written confirmation
of the default license and keep replies on file. Nine unreferenced legacy
combat tracks (`barred_paths`, `clash`, `reversal`) were deleted on 2026-12-30
to remove dead unknown-license audio.

### 4.2 Noncommercial-only models (resolved 2026-12-30)

Three CC-BY-NC-SA 4.0 model assets used to block any paid release: the "Vroom"
debug glider (`voxygen/voxel/glider/vroom.vox`, by horblegorble), a 10-model
mineral ingot set, and a wood log recolour (both by Supa). The credits also
named two paths that did not exist (`assets/voxygen/voxel/sprite/mineral/ingot`
and `assets/voxygen/voxel/sprite/wood/log/wood.vox`), which hid the real files
from path checks.

All three are removed or replaced now (see [MONETIZATION_PLAN.md](MONETIZATION_PLAN.md)):

- The debug glider item uses the documented Sunset glider model; `vroom.vox` is deleted.
- The 10 ingots in `assets/voxygen/voxel/item/mineral/ingot/` are new original
  7x4x2 voxel models (CC0-1.0), generated by `scripts/generate_commercial_safe_assets.py`.
- `assets/voxygen/voxel/sprite/wood/wood.vox` is an oak-brown recolour of the
  documented hardwood log (GPL-3.0-or-later), made by the same script.

`assets/credits.ron` and `docs/amalgam/ASSET_AUDIT.csv` are updated: 3
noncommercial rows are gone and every audit asset path exists. The audit now has
668 rows, all 668 documented: 0 uncredited music files and 0 noncommercial
models (the 72 uncredited soundtrack files were credited in section 4.1 and the
title tune was replaced with a CC0 placeholder on 2026-12-30).
`python scripts/check_commercial_gate.py` exits 0 on all measured checks; the
owners' price, title, store, tax, signing, hosted-service, and window-test
steps in [MONETIZATION_PLAN.md](MONETIZATION_PLAN.md) section 8 remain.

### 4.3 Naming and storefront collisions

Searches on 2026-12-29 found existing commercial uses of both halves of the
title:

- **Amalgam** - an unreleased Steam roguelite movement FPS by Triple Kill
  Interactive, app 4500700: <https://store.steampowered.com/app/4500700/>.
- **Shattered Realms** - a dark fantasy roguelite ARPG by Spellbound Studios
  with a Steam demo and Early Access planned for Q1 2027: [press release,
  2026-09-29](https://www.gamespress.com/en-GB/Dark-Fantasy-Roguelite-ARPG-Shattered-Realms-Sets-Forth-For-Early-Acce).

The combined title is more specific than either half, but it remains search
crowded and has not been cleared for storefront or trademark use.

**Resolution before public launch:** run trademark searches in the target
markets and classes, check Steam/Epic/itch/Google Play/App Store listings, and
check domain and social handle availability. Decide whether to keep the full
title, qualify it, or replace the public title. Visual identity can proceed
while this gate is open; purchases of domains, merchandise, or paid store
placements should wait for the outcome.

### 4.4 Build verification

Resolved on 2026-12-30: the pinned `nightly-2026-06-13` toolchain is installed
and `cargo check --workspace --bins` passes. Debug `veloren-voxygen.exe` and
`veloren-server-cli.exe` build and print `--help`. The new `amalgam-auth`
service passes `cargo test -p amalgam-auth` (13 unit + 6 end-to-end tests,
including two that drive the real game-client `authc` library against the
service), and `cargo test -p veloren-voxygen-i18n-helpers --test ftl_syntax`
parses the English file and the five translated priority-locale files with the
Fluent parser.
Still open: launching the client window, signing in and joining a server from
the real client, a long play session, and a release build.

### 4.5 Upstream services and remaining release gates

Resolved on 2026-12-30: the default auth server, the client's default server
list, and the client's trusted auth servers now point at Amalgam's own
service and server (`common/src/brand.rs`). The English notice and locale
stopgaps now describe Amalgam accounts. Five priority locales (`de`, `es`,
`fr`, `pt-BR`, `ru`) carry draft translations of the notice, login note, and
loading tip; a native speaker must review them.

On 2026-12-30 the source was published at
`https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms` and the static
website at
`https://amalgam-shattered-realms.amalgam-essentials.workers.dev/`, served by
a Cloudflare Worker (`ops/cloudflare/amalgam-site-worker.js`). The AppStream
metadata now lists owned homepage, VCS, bug tracker, help, and contact URLs,
and the first-run notice sends feedback to
`https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms/issues`.

The brand art was regenerated on 2026-12-30. The two source images
(`brand/source/emblem.jpg`: the teal-and-amber crystal emblem;
`brand/source/key-art.jpg`: the voxel scene of shattered floating islands, a
watchtower, a lantern bearer, and the split crystal) were created for Amalgam
with the Freebuff image generator and are project-owned under
GPL-3.0-or-later; no upstream Veloren logo or art pixels are reused. The
wordmark stays outlined from the bundled OFL fonts. The 33 restyled UI widget
and ornament images are generated by `brand/tools/generate_ui_theme.py`
(project-owned, GPL-3.0-or-later) and replace upstream widget art at the same
sizes. The source images are listed in `docs/amalgam/ASSET_AUDIT.csv` too.

The release checker passes on 2026-12-30 (170 passed, 0 failed). Rich Presence
no longer uses the upstream Veloren app ID (`1006661232465563698` was removed
from `voxygen/src/discord.rs`); it stays off until an Amalgam Discord
application exists. Register a free Amalgam app, upload its art, and set
`AMALGAM_DISCORD_APP_ID` (or the constant) to turn Rich Presence on.

## 5. What the automated check covers

`python scripts/check-amalgam-brand.py` (development mode) validates:

- required brand assets, dimensions, alpha channels, and ICO sizes,
- outlined-text rule for SVG lockups,
- absence of obsolete upstream runtime logo/packaging files,
- central brand constants and their use in window/menu/server code,
- English notice and armor-copy rebranding,
- desktop/AppStream identifiers and absence of upstream screenshots.

`python scripts/check-amalgam-brand.py --release` additionally guards:

- the absence of the upstream Discord application ID (Rich Presence stays off
  until an Amalgam app exists),
- Amalgam-owned AppStream URLs,
- an Amalgam-owned first-run support destination.

It also guards that the server default auth address, the client default server
list, and the client trusted auth servers stay on Amalgam's own constants and
not on upstream `auth.veloren.net` / `server.veloren.net`.

As of 2026-12-30 every gate passes: development mode reports 159 passed and
0 failed; release mode reports 170 passed and 0 failed. The checker does not
replace the build matrix, localization review, trademark search, or playtest
gates.

## 6. Upstream sync policy

- Keep rebrand work in identifiable files (`brand/`, `common/src/brand.rs`,
  `docs/amalgam/`, `scripts/check-amalgam-brand.py`) and in small named hunks
  in upstream files.
- Do not mass-rename crates, binaries, userdata paths, or protocol values.
- When merging upstream Veloren changes, replay the brand hunks rather than
  merging a long-lived mass-rename branch.
- Re-run the brand checker after every upstream merge. New upstream strings or
  assets can reintroduce old branding or new license restrictions.
