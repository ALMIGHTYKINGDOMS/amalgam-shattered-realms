# Provenance, licensing, and release blockers

Last reviewed: 2026-12-29.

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

## 3. License inventory

| Work | License / status | Obligation or note |
|---|---|---|
| Veloren-derived Rust code | GPL-3.0-or-later | Keep copyright and license notices; distribute corresponding source; mark modifications. This fork's rebrand changes are documented in `CHANGELOG.md` and this file. |
| New Amalgam brand artwork in `brand/` | Distributed with this repository under GPL-3.0-or-later | Generated for this fork by `brand/tools/generate_brand_assets.py`; no upstream logo pixels or outlines reused. Fonts used for outlines are OFL and already distributed with the game. |
| Brand documentation | Project documentation, distributed with the repository | May quote upstream names and links for attribution. |
| Fonts in `assets/voxygen/font/` | OFL, CC-BY 4.0, and other licenses listed in `assets/credits.ron` and sibling license files | Preserve license files when redistributing fonts. |
| Other game art, sound, music, models | Per-asset licenses in `assets/credits.ron` and asset directories | Must be checked individually before release; attribution and share-alike duties vary. |
| Upstream Veloren name and logo | Upstream project identity | Do not use the Veloren logo or `V` icon in Amalgam branding. Use `Veloren` only for factual attribution and labeled upstream links. |

`assets/credits.ron` is long and mixes GPL-default entries with CC-BY,
CC-BY-SA, CC-BY-NC-SA, and CC0 entries. This pass did **not** complete an
asset-by-asset audit. The entries below are the blockers already visible from
the file; treat the full audit as a required release task.

## 4. Known hard release blockers

### 4.1 Restricted soundtrack entries

`assets/credits.ron` contains eight music credit entries covering seven unique
tracks by GeekyGami. Each is nominally CC-BY-NC-SA 4.0 but adds:

> Should not be used in other games than Veloren unless it is parody.

Those seven files are still present in the development snapshot:

| Track | File |
|---|---|
| Life of a Background Mob | `assets/voxygen/audio/soundtrack/town/life_of_a_background_mob.ogg` |
| Moonlit Canopy | `assets/voxygen/audio/soundtrack/overworld/moonlit_canopy.ogg` |
| A Heart's IceCold Protection | `assets/voxygen/audio/soundtrack/dungeon/a_hearts_ice-cold_protection.ogg` |
| Stargazing | `assets/voxygen/audio/soundtrack/overworld/stargazing.ogg` |
| Cavernous Hollow | `assets/voxygen/audio/soundtrack/cave/cavernous_hollow.ogg` |
| Still Heart's Coffin | `assets/voxygen/audio/soundtrack/dungeon/still_hearts_coffin.ogg` |
| Ballerine Macabre | `assets/voxygen/audio/soundtrack/overworld/ballerine_macabre.ogg` |

`Cavernous Hollow` appears twice in the credits, which explains eight entries
for seven files.

**Why this blocks a rebrand release:** the added restriction is tied to use in
"other games than Veloren". Shipping them in Amalgam without separate
permission or a clear parody basis conflicts with that restriction. The
noncommercial clause also constrains any monetization.

**Resolution:** replace all seven files with original, commissioned, or
permissively licensed tracks; update `assets/credits.ron` with the new authors,
source, license, and files; rerun the release check. A short-term placeholder
replacement may use CC0 or CC-BY 4.0 tracks with complete attribution.

### 4.2 Noncommercial-only models

The credits identify these CC-BY-NC-SA 4.0 model assets:

- `voxygen/voxel/glider/vroom.vox` ("Vroom" by horblegorble)
- mineral ingot sprites by Supa
- wood log voxel by Supa

NC terms permit noncommercial sharing with attribution and share-alike but
restrict commercial use. If Amalgam remains a free, noncommercial project, these
may be retainable with full attribution and share-alike compliance; if there is
any monetization plan, replace them with commercially compatible assets. Make
that product decision explicitly before release.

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

### 4.4 Build verification is pending

The rebrand changed Rust source files and Cargo metadata but no full Rust build
ran on the editing machine. The snapshot pins `nightly-2026-06-13`, while only
Rust `1.90.0` and `1.95.0` toolchains were installed. This is a verification
gap, not evidence that the code is broken.

**Resolution:** install `nightly-2026-06-13` (or update the workspace toolchain
policy deliberately), run formatting, `cargo check`, and the relevant tests,
then launch the client and verify the window title, menu logo, version labels,
icon, and crash dialog on a clean profile.

### 4.5 Upstream services still in default paths

The following still point at upstream Veloren services and are tracked by the
release checker:

- Default auth server: `https://auth.veloren.net` in
  `server/src/settings/mod.rs` (and the account portal in the English notice).
- Rich Presence Discord app ID `1006661232465563698` and asset keys in
  `voxygen/src/discord.rs`.
- Generic crash-report wording without an Amalgam-owned tracker URL.
- AppStream metadata without Amalgam-owned homepage, bug tracker, help, VCS,
  or contact URLs.

These are deliberately retained so development and online play keep working.
They must be replaced or explicitly approved as launch exceptions before the
release checker passes.

## 5. What the automated check covers

`python scripts/check-amalgam-brand.py` (development mode) validates:

- required brand assets, dimensions, alpha channels, and ICO sizes,
- outlined-text rule for SVG lockups,
- absence of obsolete upstream runtime logo/packaging files,
- central brand constants and their use in window/menu/server code,
- English notice and armor-copy rebranding,
- desktop/AppStream identifiers and absence of upstream screenshots.

`python scripts/check-amalgam-brand.py --release` additionally fails on:

- the restricted soundtrack entries described above,
- the upstream Discord application ID,
- the upstream default auth URL,
- missing Amalgam-owned AppStream URLs,
- the generic first-run support destination.

The release mode is intentionally red at the end of this pass. It does not
replace the full asset audit, build matrix, localization review, trademark
search, or playtest gates.

## 6. Upstream sync policy

- Keep rebrand work in identifiable files (`brand/`, `common/src/brand.rs`,
  `docs/amalgam/`, `scripts/check-amalgam-brand.py`) and in small named hunks
  in upstream files.
- Do not mass-rename crates, binaries, userdata paths, or protocol values.
- When merging upstream Veloren changes, replay the brand hunks rather than
  merging a long-lived mass-rename branch.
- Re-run the brand checker after every upstream merge. New upstream strings or
  assets can reintroduce old branding or new license restrictions.
