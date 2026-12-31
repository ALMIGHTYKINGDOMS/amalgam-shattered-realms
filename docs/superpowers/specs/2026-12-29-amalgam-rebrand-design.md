# Amalgam: The Shattered Realms - rebrand design

**Date:** 2026-12-29  
**Status:** first pass implemented; public-release gates remain open  
**Baseline:** Veloren 0.18.0 source snapshot, local Git baseline `ac1bebe`  
**Related:** [brand guidelines](../../amalgam/BRAND.md), [provenance](../../amalgam/PROVENANCE.md), [roadmap](../../amalgam/ROADMAP.md), [implementation plan](../plans/2026-12-29-amalgam-rebrand.md)

## 1. Context

The repository is a complete Veloren workspace with a desktop client
(`voxygen`), server and server CLI, shared game crates, procedural world
generation, networking, real-time simulation, plugins, packaging metadata, and
thousands of credited assets. It carried no Git metadata, so the untouched
snapshot was first committed as baseline `ac1bebe`.

The goal is to rebrand the project as **Amalgam: The Shattered Realms** and
establish a realistic path to a complete public rebrand. The change must be
visible to players, auditable, reversible, and safe for existing multiplayer
and save compatibility.

## 2. Goals

1. Replace player-facing identity with Amalgam: window title, main-menu
   logotype, version labels, crash dialog, CLI help, server defaults, icons,
   desktop metadata, and English first-run copy.
2. Establish a distinctive, repeatable visual identity: shard-hex mark, dark
   palette, teal/amber split, molten seam, serif wordmark.
3. Keep compatibility-critical identifiers stable: Rust crates, protocol
   values, plugin namespace, legacy env aliases, and save formats. Player-facing
   binaries and userdata folders are Amalgam names with migration support.
4. Preserve upstream copyright, license, credits, and historical changelog.
5. Make the rebrand auditable with a brand checker, a provenance register, and
   release gates.
6. Produce a concrete roadmap and a candid assessment, including name, asset,
   build, and product risks.

## 3. Non-goals for this pass

- Renaming Rust crates, plugin WIT namespaces, or network protocol identifiers.
- Breaking old environment variables or saves: `VELOREN_*` and old folders stay
  accepted as aliases or are copied on first run.
- Running or replacing Veloren account services and official servers.
- Replacing the full soundtrack, UI art, world content, or gameplay systems.
- Rewriting every translated locale. English is updated; localization sweep is
  in the roadmap.
- Declaring the game launch-ready. Public release gates are intentionally open.

## 4. Approaches considered

| Approach | Benefits | Costs and risks | Decision |
|---|---|---|---|
| A. Deep rename | No upstream identifiers visible to developers | Breaks scripts, saves, plugins, packaging, docs, and every upstream merge; very high effort for low player value | Rejected |
| B. Brand overlay plus compatibility aliases | Player-visible identity changes immediately; existing multiplayer and worlds keep working; small, reviewable diff; easy upstream sync | Some developer-facing names remain Veloren; must document and enforce boundaries | **Chosen** |
| C. External launcher/website skin only | Very low code risk | In-game window, logo, icon, crash dialog, and server defaults still say Veloren; fails the rebrand goal | Rejected |

Within approach B, future changes can migrate selected compatibility surfaces
(such as a launcher command or app metadata) one at a time without coupling
them to the visual redesign.

## 5. Architecture

```text
common/src/brand.rs  (single source of truth)
        |
        +--> voxygen: window.rs, menu/main, char_selection, hud, cli.rs,
        |             panic_handler.rs, discord.rs note
        +--> server-cli: cli.rs names, descriptions, author lineage
        +--> server: settings defaults (server_name, description/MOTD)
        +--> packaging/documentation conventions

brand/tools/generate_brand_assets.py
        |
        +--> brand/logo/*.svg + *.png
        +--> brand/icon/*.svg + *.png + *.ico
        +--> brand/banner/amalgam-banner.png
        +--> runtime copies: assets/voxygen/element/v_logo.png,
                              assets/voxygen/logo.ico,
                              assets/voxygen/com.amalgam.shatteredrealms.png

assets/voxygen/com.amalgam.shatteredrealms.desktop
assets/voxygen/com.amalgam.shatteredrealms.metainfo.xml
assets/voxygen/i18n/en/main.ftl (+ armor flavor line)
voxygen/Cargo.toml (Nix metadata)

scripts/check-amalgam-brand.py
        |
        +--> development assertions (asset specs, constants, copy, metadata)
        +--> --release gates (restricted assets, upstream services, owned URLs)
```

### 5.1 Brand constants

`common/src/brand.rs` defines:

| Constant | Value |
|---|---|
| `PRODUCT_NAME` | `Amalgam: The Shattered Realms` |
| `PRODUCT_SHORT_NAME` | `Amalgam` |
| `TAGLINE` | `The Shattered Realms` |
| `APP_ID` | `com.amalgam.shatteredrealms` |
| `WINDOW_CLASS` | `amalgam` |
| `WINDOW_TITLE` | `Amalgam: The Shattered Realms` |
| `UPSTREAM_NAME` | `Veloren` |

Unit tests assert that `PRODUCT_SHORT_NAME + ": " + TAGLINE` recomposes
`PRODUCT_NAME`, that `WINDOW_TITLE` matches `PRODUCT_NAME`, and that the
desktop identifiers are well formed.

### 5.2 Client integration

- `window.rs` uses `WINDOW_TITLE` for the OS window and `APP_ID` /
  `WINDOW_CLASS` for the Wayland `with_name` call.
- The main menu, character selection, and HUD build version labels from
  `PRODUCT_SHORT_NAME` plus the existing version string.
- The main menu keeps the existing image identifier `v_logo` but the runtime
  asset `assets/voxygen/element/v_logo.png` is now the compact Amalgam lockup
  (900x300, transparent, light wordmark for dark backgrounds). Its container
  width is raised from 230 to 260 UI units so the wordmark remains legible.
- The crash dialog uses the full product name in its body, the short name in
  its title, and points generic reports to the channel that supplied the build.
  Upstream Veloren is named only as the fallback tracker for crashes that
  reproduce on unmodified upstream builds.
- The client CLI and player-facing executable use the name `amalgam` (the
  Rust crate stays `veloren-voxygen`). The server executable uses
  `amalgam-server` (the Rust crate stays `veloren-server-cli`).
- Discord Rich Presence keeps its code path and asset keys; the file comment
  records that a dedicated Amalgam application is a release task rather than
  silently presenting the upstream test application as official.

### 5.3 Server integration

- `server-cli/src/cli.rs` renames the TUI and CLI help to Amalgam and attributes
  upstream Veloren in the author field.
- Default `server_name` becomes `Amalgam Server`.
- Default server description and MOTD become `This is the best Amalgam server`.
- Authentication and server defaults come from `common::brand` (Amalgam-owned
  defaults with build-time overrides).

### 5.4 Asset pipeline

- All brand visuals are generated by `brand/tools/generate_brand_assets.py`.
- Vector wordmarks use the repository's bundled Metamorphous Regular font
  (OFL) and Open Sans Regular font; text is converted to outlines so SVG
  consumers need no fonts.
- ImageMagick with the `rsvg` delegate rasterizes SVGs. Pillow creates resized
  PNGs and the multi-size ICO.
- The icon uses a dark rounded tile, teal and amber gradients, an internal
  seam shadow and glow, and a clipped background so transparency is limited to
  the tile's rounded corners.
- The banner is generated procedurally (gradient, atmospheric glows, crystal
  shards, logo, tracked tagline) and composed at 2x before downsampling to
  1600x600.
- Runtime copies are written by the generator so assets cannot drift from the
  source artwork without a single rebuild.

### 5.5 Packaging and desktop metadata

- App ID and desktop file basename: `com.amalgam.shatteredrealms`.
- Linux desktop entry: formal Amalgam name, Amalgam keywords, new icon name,
  `Exec=amalgam`, `StartupWMClass=amalgam`.
- AppStream metadata: new ID and launchable, CC0 metadata license,
  GPL-3.0-or-later project license, Amalgam developer copy, explicit "not
  endorsed by Veloren" statement, and no upstream screenshots or owned-service
  URLs that do not exist yet.
- Nix package metadata points to the new desktop file and describes the
  Amalgam client built on the Amalgam engine.
- Windows executable icon continues to be embedded from
  `assets/voxygen/logo.ico`, which now contains the Amalgam icon.
- Old `net.veloren.veloren.*` assets and the unused `v_logo.vox` are removed
  from active paths; baseline commit preserves them.

### 5.6 Copy and localization

- English `main-notice` now welcomes players to the pre-alpha build of Amalgam,
  explains the Veloren lineage, preserves GPL and community credit statements,
  directs rebrand-specific reports away from upstream, and discloses that
  online play uses Veloren account services.
- English `main-login_process` labels the account service as Veloren's and
  keeps the working account URL.
- Loading tips `a14` and `a15` describe Amalgam with no upstream game name.
- The Wanderer's Hat flavor line says "the Shattered Realms".
- Other locales are deliberately left for a translation workstream because
  many languages inflect the old name; a mechanical replacement would produce
  broken grammar.

### 5.7 Verification

`scripts/check-amalgam-brand.py` is the automated contract.

Development mode checks:

- required files exist, obsolete upstream runtime assets are absent;
- logo/banner/icon/runtime image dimensions, alpha channels, and ICO sizes;
- SVG lockups contain no live `<text>` elements;
- brand constants and their usage in window/menu/server code;
- no stale English welcome, loading tip, armor line, desktop name, or upstream
  banner asset;
- desktop/metainfo consistency and XML parse;
- required docs and credits exist;
- player-visible strings, localization values, packaging, and website text use
  Amalgam and the Amalgam engine name, with Veloren only in approved lineage,
  license, and asset-credit text;
- executable, installer, launcher, CI artifact, and userdata/config names use
  Amalgam, with migration code for old saves and settings.

Release mode adds gates for restricted soundtrack entries, the upstream Discord
app ID, the upstream auth default, missing owned AppStream URLs, and generic
first-run support wording. Release mode intentionally fails at the end of this
pass.

## 6. Error handling and failure modes

- **Missing runtime image:** assets are checked in and verified by the brand
  checker; the game asset loader remains responsible for runtime errors.
- **Malformed metadata:** the checker catches XML parse failures and returns a
  non-zero exit code before packaging.
- **Image generation failure:** the generator uses `subprocess.run(check=True)`
  and raises on missing ImageMagick or failed conversion; it does not write a
  silent partial success report.
- **Missing wordmark glyph:** fonts are loaded from the repository; a missing
  font or glyph fails generation before assets are overwritten (horizontal
  lockup metrics are computed before file writes).
- **Brand drift:** CI must run development mode on every change and release
  mode before any release candidate.
- **Unavailable toolchain:** this was observed on the editing machine. It is
  recorded as a build-verification blocker, not worked around by switching to an
  unapproved compiler for a release.

## 7. Testing strategy

Automated now:

- `python scripts/check-amalgam-brand.py` (expected: pass in development mode).
- `python scripts/check-amalgam-brand.py --release` (expected: fail, listing
  known blockers until resolved).
- `rustfmt --check` on changed Rust files using an installed toolchain where
  possible.
- `cargo metadata --no-deps` if the workspace manifests parse with an installed
  Cargo.

Required before release:

- `cargo check` and relevant tests under the chosen pinned toolchain.
- Client launch on Windows/Linux/macOS, clean profile: window title, main menu
  logo and version, character-selection/HUD version, icon, crash dialog.
- Server launch: CLI help, default server name/MOTD, login with auth.
- AppStream validation and Linux desktop launch.
- Windows file-properties check after resource metadata is extended.

## 8. Provenance constraints

- Code is GPL-3.0-or-later; upstream `LICENSE` is unchanged and source must
  remain available.
- Assets vary by license. `assets/credits.ron` is preserved; eight music credit
  entries (seven unique tracks) with a "Veloren or parody only" added
  restriction block an Amalgam release until replaced or separately licensed.
- Known CC-BY-NC-SA models constrain monetization; a full asset audit is a
  Phase 0 task.
- Upstream Veloren logos are removed from active branding and must not appear
  in Amalgam marketing.
- Name clearance is open: existing Steam products use both "Amalgam" and
  "Shattered Realms". This is documented, not treated as resolved.

## 9. Acceptance criteria

### This pass

- [x] Git baseline exists and the rebrand is isolated in reviewable changes.
- [x] Canonical visible name and brand constants implemented.
- [x] Window title, Wayland app ID/class, version labels, crash dialog, CLI
      help, server defaults, desktop metadata, and English copy updated.
- [x] New brand assets generated at required dimensions and installed into
      runtime/package paths.
- [x] Obsolete upstream runtime icons/desktop metadata removed from active paths.
- [x] Brand guidelines, provenance register, roadmap, design spec, and
      implementation plan written.
- [x] Development brand check passes.
- [x] Release brand check fails with a clear, actionable blocker list.

### Public rebrand release

- [ ] Build and packaging gate passes on all target platforms.
- [ ] Localization sweep completed and reviewed.
- [ ] Full asset audit complete; restricted music replaced; credits updated.
- [ ] Amalgam-owned auth, server, support, website, and update endpoints live.
- [ ] Public title cleared or replaced.
- [ ] Closed alpha meets onboarding, stability, and differentiation targets.
- [ ] Release checker passes in `--release` mode.

## 10. Rollout

1. Keep this pass on a rebrand branch and merge it behind the green
   development checker.
2. Complete roadmap Phases 0-2 while the identity is fresh; do not start a
   large content rewrite before the build and asset gates are green.
3. Launch a closed alpha with clearly disclosed upstream compatibility and
   account arrangements.
4. Move to open alpha only after the alpha gates in the roadmap pass.
5. Review upstream merges and brand drift on a fixed cadence.
