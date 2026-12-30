# Amalgam Rebrand Completion Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Finish the Amalgam: The Shattered Realms rebrand from the completed identity pass to a releasable, verifiable fork with no restricted branding assets or upstream service defaults.

**Architecture:** Keep the brand overlay architecture: a shared `common::brand` module drives visible names, asset generation is reproducible, packaging metadata uses `com.amalgam.shatteredrealms`, and compatibility identifiers stay Veloren-compatible. Replace restricted assets and upstream endpoints behind release checks instead of hiding them.

**Tech Stack:** Rust 2024 workspace (pinned nightly), Fluent localization, Python 3.11+ with Pillow and fontTools, ImageMagick 7, GitHub Actions, Windows resource files, AppStream/desktop packaging, shell/PowerShell launchers.

**Spec:** [docs/superpowers/specs/2026-12-29-amalgam-rebrand-design.md](../specs/2026-12-29-amalgam-rebrand-design.md)

## Global Constraints

- Formal title everywhere: `Amalgam: The Shattered Realms`; short name: `Amalgam`; tagline: `The Shattered Realms`.
- Desktop identity: `com.amalgam.shatteredrealms`; window class: `amalgam`; window title matches the formal title.
- Never mass-rename `veloren-*` crates, `veloren-voxygen`, `veloren-server-cli`, `VELOREN_*` environment variables, userdata folders, plugin WIT namespaces, or network protocol values.
- Keep `LICENSE`, `assets/credits.ron`, and upstream changelog entries intact; mark modifications in `CHANGELOG.md`.
- English copy is the source of truth for localization. `Veloren` may remain only in attribution, non-endorsement, license text, or a labeled working upstream link.
- Do not place the ivory wordmark directly on a white background. Brand backgrounds use `#07111D`, `#0C1A28`, or `#0F2638`.
- Every task ends with `python scripts/check-amalgam-brand.py` passing in development mode.
- `python scripts/check-amalgam-brand.py --release` must pass before any public build; it is expected to fail until Tasks 4-7 are complete.
- No release is cut while the public name gate in `docs/amalgam/ROADMAP.md` is unresolved.
- Use the owned domain, repository URL, auth host, and support destinations recorded in `docs/amalgam/OPERATIONS.md`; every `<...>` token below refers to those recorded values and is resolved before the task's verification step.

---

### Task 1: Build proof and brand CI

**Files:**
- Create: `.github/workflows/amalgam-ci.yml`
- Modify: `rust-toolchain` only if the pinned nightly cannot be installed and the workspace has been updated deliberately
- Test: `common/src/brand.rs` unit tests, `scripts/check-amalgam-brand.py`

**Interfaces:**
- Consumes: existing workspace packages `veloren-common`, `veloren-voxygen`, `veloren-server-cli`; pinned toolchain from `rust-toolchain`.
- Produces: a green build/check pipeline that every later task relies on.

- [ ] **Step 1: Install and confirm the pinned toolchain**

Run from the repository root in PowerShell:

```powershell
rustup toolchain install nightly-2026-06-13 --component rustfmt --component clippy
rustup override set nightly-2026-06-13
cargo --version
rustc --version
```

Expected: `cargo` and `rustc` report a nightly dated `2026-06-13`. If the toolchain cannot be downloaded, stop and record the exact error in `docs/amalgam/ROADMAP.md`; do not silently switch release builds to 1.95.0.

- [ ] **Step 2: Run the first failing/passing baseline checks**

```powershell
cargo fmt --all -- --check
cargo check -p veloren-common --tests
cargo test -p veloren-common brand
cargo check -p veloren-voxygen --no-default-features --features default-publish
cargo check -p veloren-server-cli --no-default-features --features default-publish
python scripts/check-amalgam-brand.py
```

Expected: brand tests pass; formatting and compile failures are fixed in this task before adding CI. Typical first fixes are formatting of changed Rust files and missing imports for `common::brand` in files that previously did not reference `common`.

- [ ] **Step 3: Add the Linux build dependencies to the runner image**

On the self-hosted Linux runner, install the workspace's graphics/audio/build dependencies before registering it. On Ubuntu 24.04:

```bash
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libasound2-dev libudev-dev \
  libwayland-dev libxkbcommon-dev libx11-dev libxi-dev libxcursor-dev \
  libxrandr-dev libxinerama-dev libssl-dev mold python3 python3-pip
python3 -m pip install --break-system-packages "Pillow>=11,<12"
rustup toolchain install nightly-2026-06-13 --component rustfmt --component clippy
```

Expected: the runner can run the cargo commands from Step 2 without network access during the job.

- [ ] **Step 4: Create the CI workflow**

Create `.github/workflows/amalgam-ci.yml`:

```yaml
name: Amalgam CI

on:
  push:
    branches: [main]
  pull_request:

permissions:
  contents: read

jobs:
  brand:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-python@v5
        with:
          python-version: "3.12"
      - run: python -m pip install "Pillow>=11,<12"
      - run: python scripts/check-amalgam-brand.py

  rust:
    runs-on: [self-hosted, linux, x64, amalgam-build]
    steps:
      - uses: actions/checkout@v4
      - run: rustup toolchain install nightly-2026-06-13 --component rustfmt --component clippy
      - run: cargo fmt --all -- --check
      - run: cargo test -p veloren-common brand
      - run: cargo check -p veloren-common --tests
      - run: cargo check -p veloren-voxygen --no-default-features --features default-publish
      - run: cargo check -p veloren-server-cli --no-default-features --features default-publish
```

Expected: both jobs pass on a pull request. The Rust job uses an Amalgam-owned self-hosted runner; the upstream `veloren/veloren` GitLab runner tag is not reused.

- [ ] **Step 5: Smoke-run the rebranded client and server**

```powershell
cargo run --bin veloren-voxygen -- --version
cargo run --bin veloren-server-cli -- --version
cargo run --bin veloren-voxygen
```

Verify in the running client: window/taskbar title is `Amalgam: The Shattered Realms`; the main menu shows the compact Amalgam lockup below the existing version stage; the bottom/version label reads `Amalgam 0.18.0`; no Veloren logo is visible. Open the client help once to confirm the command name is `amalgam`.

Expected: both version commands succeed; the main menu renders without asset errors. Record the screenshot in the task PR description.

- [ ] **Step 6: Commit**

```powershell
git add .github/workflows/amalgam-ci.yml common/src/brand.rs common/src/lib.rs voxygen server-cli server docs/amalgam docs/superpowers scripts brand assets/voxygen README.md CONTRIBUTING.md CHANGELOG.md LICENSE
git commit -m "chore: prove rebrand build and add brand CI"
```

---

### Task 2: Localization sweep for every shipped locale

**Files:**
- Modify: `assets/voxygen/i18n/*/main.ftl`
- Modify: `assets/voxygen/i18n/*/item/armor/armor.ftl`
- Modify: `assets/voxygen/i18n/*/char_selection.ftl`
- Test: `scripts/check-amalgam-brand.py`, Fluent/i18n check command

**Interfaces:**
- Consumes: English source strings in `assets/voxygen/i18n/en/main.ftl`, glossary in `docs/amalgam/BRAND.md`.
- Produces: every locale's first-run notice names Amalgam and preserves the account-service disclosure.

- [ ] **Step 1: Generate the stale-brand report**

```powershell
python -c "from pathlib import Path; [print(f'{p}:{i}:{l}') for p in sorted(Path('assets/voxygen/i18n').rglob('*.ftl')) for i,l in enumerate(p.read_text(encoding='utf-8').splitlines(),1) if 'veloren' in l.lower()]"
```

Expected: a list containing `main.ftl` brand mentions, armor flavor lines, character-selection lines, and technical keys such as `veloren-core-pseudo_abilities-*`.

- [ ] **Step 2: Classify every hit**

Keep unchanged:

- i18n keys beginning `veloren-core-...` or other untranslated identifiers;
- URLs such as `https://veloren.net/account/` and `https://veloren.net`;
- an explicit lineage sentence saying Amalgam is based on Veloren;
- an explicit account-service sentence saying online play uses Veloren's account services.

Translate or rewrite:

- welcome lines, loading tips, armor flavor text, character-selection references, and any sentence that treats Veloren as the name of the game being played.

- [ ] **Step 3: Update locale files using the English source**

English source blocks to mirror in each locale:

```text
Welcome to the pre-alpha build of Amalgam: The Shattered Realms!

Amalgam is a community rebrand built on the open-source Veloren project.
```

```text
Amalgam currently uses Veloren's account and authentication services for online play.

You need a Veloren account to play on servers with authentication enabled. You can create one at:
https://veloren.net/account/
```

Replace each locale's welcome and loading-tip brand references with the locale's natural rendering of "Amalgam" (untranslated) and "The Shattered Realms" (keep English unless the glossary approves a translation). Do not change Fluent keys, selectors, variables, or URLs. Replace `of Veloren` armor flavor references with the locale's word for "the Shattered Realms" or "Amalgam", not an inflected form of Veloren.

- [ ] **Step 4: Verify with the project's i18n checker**

The checker binary lives in `client/i18n`; build/run it if the pinned toolchain is available:

```powershell
cargo run -p veloren-client-i18n --bin i18n_check
```

If the package or binary name differs in the workspace at execution time, use the equivalent binary in `client/i18n/src/bin/i18n_check.rs` and record the exact command in the PR. Expected: no missing keys, broken variables, or syntax errors introduced by the sweep.

- [ ] **Step 5: Rerun the stale-brand report**

Expected: remaining `Veloren`/`veloren` hits are only technical keys, URLs, and deliberate lineage/account disclosures.

- [ ] **Step 6: Commit**

```powershell
git add assets/voxygen/i18n
git commit -m "feat(i18n): rebrand first-run copy across locales"
```

---

### Task 3: Amalgam launchers, executable metadata, and installers

**Files:**
- Create: `packaging/launchers/amalgam`, `packaging/launchers/amalgam.cmd`
- Create: `packaging/launchers/amalgam-server`, `packaging/launchers/amalgam-server.cmd`
- Modify: `voxygen/build.rs`
- Modify: `assets/voxygen/com.amalgam.shatteredrealms.desktop` (`Exec=amalgam` after wrapper installation)
- Create: `packaging/macos/Info.plist`
- Test: manual launch on Windows/Linux/macOS

**Interfaces:**
- Consumes: compatibility binaries `veloren-voxygen` / `veloren-server-cli` built by Cargo.
- Produces: Amalgam-named entry points that forward arguments to the compatibility binaries; Windows file properties show Amalgam metadata.

- [ ] **Step 1: Add wrapper launchers**

Create `packaging/launchers/amalgam` (POSIX):

```sh
#!/bin/sh
# Compatibility wrapper: the engine binary keeps its upstream name for launchers,
# save paths, and external tools.
exec "$(dirname "$0")/veloren-voxygen" "$@"
```

Create `packaging/launchers/amalgam-server`:

```sh
#!/bin/sh
exec "$(dirname "$0")/veloren-server-cli" "$@"
```

Create `packaging/launchers/amalgam.cmd`:

```bat
@echo off
setlocal
"%~dp0veloren-voxygen.exe" %*
exit /b %ERRORLEVEL%
```

Create `packaging/launchers/amalgam-server.cmd`:

```bat
@echo off
setlocal
"%~dp0veloren-server-cli.exe" %*
exit /b %ERRORLEVEL%
```

Expected: on each platform, wrapper name and extension match the platform (`amalgam` on Linux/macOS, `amalgam.cmd` on Windows) and arguments pass through unchanged.

- [ ] **Step 2: Add Windows version metadata**

Replace `voxygen/build.rs` with:

```rust
#[cfg(windows)]
fn main() {
    let mut res = winres::WindowsResource::new();
    res.set_icon("../assets/voxygen/logo.ico");
    res.set("ProductName", "Amalgam: The Shattered Realms");
    res.set("FileDescription", "Amalgam: The Shattered Realms");
    res.set("CompanyName", "Amalgam contributors");
    res.set("LegalCopyright", "GPL-3.0-or-later; includes Veloren contributors");
    res.set("OriginalFilename", "veloren-voxygen.exe");
    res.set("InternalName", "veloren-voxygen");
    res.compile().expect("failed to build executable resources.");
}

#[cfg(not(windows))]
fn main() {}
```

Expected: after rebuilding, right-click `veloren-voxygen.exe` -> Properties -> Details shows `Product name: Amalgam: The Shattered Realms` and `File description: Amalgam: The Shattered Realms`.

- [ ] **Step 3: Point the Linux desktop entry at the wrapper**

Change the desktop entry to `Exec=amalgam` once packaging installs `packaging/launchers/amalgam` into the same `bin/` directory as the binary. Keep `StartupWMClass=amalgam` and `Icon=com.amalgam.shatteredrealms`.

Expected: desktop launch works on a Linux test VM; the entry appears as `Amalgam: The Shattered Realms`.

- [ ] **Step 4: Add macOS bundle metadata**

Create `packaging/macos/Info.plist`:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Amalgam</string>
  <key>CFBundleDisplayName</key><string>Amalgam: The Shattered Realms</string>
  <key>CFBundleIdentifier</key><string>com.amalgam.shatteredrealms</string>
  <key>CFBundleExecutable</key><string>veloren-voxygen</string>
  <key>CFBundleIconFile</key><string>amalgam.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.18.0</string>
  <key>CFBundleVersion</key><string>0.18.0</string>
  <key>LSMinimumSystemVersion</key><string>10.15</string>
</dict>
</plist>
```

Generate `amalgam.icns` from `brand/icon/amalgam-icon-1024.png` with `iconutil` on macOS before packaging. Expected: the `.app` opens with the Amalgam name and icon in Finder and Activity Monitor.

- [ ] **Step 5: Verify wrappers and metadata**

Run:

```powershell
packaging\launchers\amalgam.cmd --version
packaging\launchers\amalgam-server.cmd --version
python scripts/check-amalgam-brand.py
```

Expected: CLI version output uses the Amalgam command name and `0.18.0`; the brand checker passes. On Linux/macOS run `packaging/launchers/amalgam --version` after `chmod +x packaging/launchers/amalgam*`.

- [ ] **Step 6: Commit**

```powershell
git add packaging voxygen/build.rs assets/voxygen/com.amalgam.shatteredrealms.desktop
git commit -m "feat(packaging): add Amalgam launchers and executable metadata"
```

---

### Task 4: Replace restricted music and close the asset audit

**Files:**
- Replace: the seven OGG files listed in `docs/amalgam/PROVENANCE.md` section 4.1
- Modify: `assets/credits.ron`
- Modify: `docs/amalgam/PROVENANCE.md` section 4
- Create: `docs/amalgam/ASSET_AUDIT.csv`
- Test: `python scripts/check-amalgam-brand.py --release`

**Interfaces:**
- Consumes: soundtrack manifests in `assets/voxygen/audio/soundtrack.ron` and calendar soundtrack manifests; they reference asset paths, so replacement files must stay at the same paths.
- Produces: no restricted "Veloren-only" music entries remain; the release checker no longer reports them.

- [ ] **Step 1: Create the audit CSV**

Create `docs/amalgam/ASSET_AUDIT.csv` with the header and seed rows:

```csv
path,kind,author,source,license,rebrand_status,action
assets/voxygen/audio/soundtrack/town/life_of_a_background_mob.ogg,music,GeekyGami,assets/credits.ron,CC-BY-NC-SA-4.0-plus-veloren-only,blocked,replace
assets/voxygen/audio/soundtrack/overworld/moonlit_canopy.ogg,music,GeekyGami,assets/credits.ron,CC-BY-NC-SA-4.0-plus-veloren-only,blocked,replace
assets/voxygen/audio/soundtrack/dungeon/a_hearts_ice-cold_protection.ogg,music,GeekyGami,assets/credits.ron,CC-BY-NC-SA-4.0-plus-veloren-only,blocked,replace
assets/voxygen/audio/soundtrack/overworld/stargazing.ogg,music,GeekyGami,assets/credits.ron,CC-BY-NC-SA-4.0-plus-veloren-only,blocked,replace
assets/voxygen/audio/soundtrack/cave/cavernous_hollow.ogg,music,GeekyGami,assets/credits.ron,CC-BY-NC-SA-4.0-plus-veloren-only,blocked,replace
assets/voxygen/audio/soundtrack/dungeon/still_hearts_coffin.ogg,music,GeekyGami,assets/credits.ron,CC-BY-NC-SA-4.0-plus-veloren-only,blocked,replace
assets/voxygen/audio/soundtrack/overworld/ballerine_macabre.ogg,music,GeekyGami,assets/credits.ron,CC-BY-NC-SA-4.0-plus-veloren-only,blocked,replace
```

Then audit every entry in `assets/credits.ron` and every uncredited file under `assets/voxygen/audio`, `assets/voxygen/texture`, `assets/voxygen/voxel`, `assets/voxygen/font`, and `brand/`. Use one row per asset or group with identical provenance and license. Do not mark a row `cleared` without a recorded license and source.

- [ ] **Step 2: Produce seven replacement tracks**

Each replacement must:

- be an OGG Vorbis file at the same path as the blocked track;
- be stereo, 44.1 kHz or 48 kHz, with clean loudness and no clipping;
- have a duration within roughly 10% of the original so playlist behavior stays stable;
- carry a documented original/commissioned license that permits use in Amalgam;
- be authored or contracted with written terms; generated placeholder tracks are acceptable only for alpha if their license is CC0-1.0 or CC-BY-4.0 and recorded.

Measure original and replacement durations:

```bash
for f in assets/voxygen/audio/soundtrack/town/life_of_a_background_mob.ogg \
         assets/voxygen/audio/soundtrack/overworld/moonlit_canopy.ogg \
         assets/voxygen/audio/soundtrack/dungeon/a_hearts_ice-cold_protection.ogg \
         assets/voxygen/audio/soundtrack/overworld/stargazing.ogg \
         assets/voxygen/audio/soundtrack/cave/cavernous_hollow.ogg \
         assets/voxygen/audio/soundtrack/dungeon/still_hearts_coffin.ogg \
         assets/voxygen/audio/soundtrack/overworld/ballerine_macabre.ogg; do
  ffprobe -v error -show_entries format=duration -of csv=p=0 "$f"
done
```

- [ ] **Step 3: Update credits**

For each of the eight matching entries in `assets/credits.ron` (seven unique files; `Cavernous Hollow` is duplicated), update `name`, `authors`, `license`, `license_link`, and `notes`, removing the "Should not be used in other games than Veloren" text. Keep all other entries unchanged.

Expected format for one entry (substitute the real author/license/source):

```ron
(
    name: "Life of a Background Mob (Amalgam arrangement)",
    authors: ["<author or project>"],
    asset_path: "voxygen/audio/soundtrack/town/life_of_a_background_mob.ogg",
    license: "CC0 1.0",
    license_link: "https://creativecommons.org/publicdomain/zero/1.0/",
    notes: "Original replacement created for Amalgam: The Shattered Realms.",
),
```

- [ ] **Step 4: Resolve noncommercial models per the Phase 0 decision**

If Amalgam is monetized, replace the CC-BY-NC-SA models listed in `PROVENANCE.md` section 4.2 with commercially compatible assets, update their references and credits, and record the change in `ASSET_AUDIT.csv`. If Amalgam remains noncommercial, mark those rows `retained-nc` with the attribution/share-alike obligations recorded.

- [ ] **Step 5: Verify the restricted entries are gone**

```powershell
python scripts/check-amalgam-brand.py
python scripts/check-amalgam-brand.py --release
```

Expected: development mode passes; release mode may still list auth, Discord, owned-URL, or support blockers, but it must no longer list restricted soundtrack entries.

- [ ] **Step 6: Commit**

```powershell
git add assets/voxygen/audio assets/credits.ron docs/amalgam/PROVENANCE.md docs/amalgam/ASSET_AUDIT.csv
git commit -m "feat(audio): replace restricted soundtrack and complete asset audit"
```

---

### Task 5: Move player-facing services and links to Amalgam-owned endpoints

**Files:**
- Modify: `common/src/brand.rs`
- Modify: `server/src/settings/mod.rs`
- Modify: `voxygen/src/panic_handler.rs`
- Modify: `voxygen/src/cmd.rs`
- Modify: `voxygen/src/discord.rs`
- Modify: `assets/voxygen/i18n/en/main.ftl` and localized copies
- Modify: `assets/voxygen/com.amalgam.shatteredrealms.metainfo.xml`
- Modify: `README.md`
- Test: `scripts/check-amalgam-brand.py --release`

**Interfaces:**
- Consumes: an Amalgam-owned HTTPS domain, account/auth endpoint, issue tracker, docs site, support page, and Discord application from Phase 0/3.
- Produces: `common::brand` URL/ID constants; every player-facing default points at owned endpoints.

- [ ] **Step 1: Add URL and identity constants**

Add to `common/src/brand.rs` (replace `<...>` with the values recorded in `docs/amalgam/OPERATIONS.md`):

```rust
/// Public Amalgam website.
pub const WEBSITE_URL: &str = "https://<AMALGAM_DOMAIN>";
/// Account portal for the default authentication service.
pub const ACCOUNT_URL: &str = "https://<AMALGAM_DOMAIN>/account";
/// Default authentication service used by Amalgam servers.
pub const AUTH_SERVER_URL: &str = "https://auth.<AMALGAM_DOMAIN>";
/// Issue tracker for rebrand-specific bugs.
pub const ISSUES_URL: &str = "https://<AMALGAM_REPO_URL>/issues";
/// Player documentation and command help.
pub const DOCS_URL: &str = "https://<AMALGAM_DOMAIN>/docs";
/// Support channel described in the first-run notice and crash dialog.
pub const SUPPORT_URL: &str = "https://<AMALGAM_DOMAIN>/support";
```

- [ ] **Step 2: Point the server and crash reports at the new endpoints**

In `server/src/settings/mod.rs`:

```rust
auth_server_address: Some(common::brand::AUTH_SERVER_URL.into()),
```

In `voxygen/src/panic_handler.rs`, replace the upstream issue URL in the bug-report block with `common::brand::ISSUES_URL` and name `common::brand::SUPPORT_URL` as the support destination. Keep the upstream tracker mention only if it remains useful for crashes that reproduce on unmodified upstream builds.

In `voxygen/src/cmd.rs`, change `handle_wiki` to use `common::brand::DOCS_URL`:

```rust
let url = if args.is_empty() {
    common::brand::DOCS_URL.to_string()
} else {
    format!("{}?search={}", common::brand::DOCS_URL, args.join("+"))
};
```

Update the command doc comment to `Opens the Amalgam documentation in a browser`. The docs site must serve search results for the `?search=` parameter used by this command.

- [ ] **Step 3: Point Rich Presence at a dedicated Discord application**

Create a Discord application owned by the Amalgam team, upload the brand assets under the existing keys (`logo`, `bg_main`, `bg_1`..`bg_14`, `character_screen`), and replace the ID in `voxygen/src/discord.rs`:

```rust
const DISCORD_APP_ID: ds::AppId = <NEW_AMALGAM_APP_ID>;
```

Update the comment above it to describe the Amalgam application. Do not keep the upstream test app ID in a release.

- [ ] **Step 4: Update first-run copy, AppStream, and README links**

In `assets/voxygen/i18n/en/main.ftl` and every localized copy from Task 2:

- replace `https://veloren.net/account/` with the owned account URL and change the account-service sentence to describe Amalgam accounts;
- replace the generic "contact the Amalgam maintainers through the support channel or repository where you obtained the build" sentence with the concrete support URL;
- keep one explicit factual sentence that Amalgam is based on Veloren and not endorsed by the Veloren project.

In `assets/voxygen/com.amalgam.shatteredrealms.metainfo.xml`, add owned URLs using the values in `OPERATIONS.md`:

```xml
<url type="homepage">https://<AMALGAM_DOMAIN></url>
<url type="bugtracker">https://<AMALGAM_REPO_URL>/issues</url>
<url type="faq">https://<AMALGAM_DOMAIN>/support</url>
<url type="help">https://<AMALGAM_DOMAIN>/docs</url>
<url type="vcs-browser">https://<AMALGAM_REPO_URL></url>
<url type="contact">https://<AMALGAM_DOMAIN>/support</url>
```

In `README.md`, replace the "not live yet" status with the actual launch status, point downloads/support/account links at owned URLs, and keep the Veloren lineage section.

- [ ] **Step 5: Verify**

```powershell
python -c "from pathlib import Path; roots=['common/src/brand.rs','server/src/settings/mod.rs','voxygen/src/panic_handler.rs','voxygen/src/cmd.rs','voxygen/src/discord.rs','assets/voxygen/i18n/en/main.ftl','assets/voxygen/com.amalgam.shatteredrealms.metainfo.xml','README.md']; [print(p) for p in roots if 'veloren.net' in Path(p).read_text(encoding='utf-8').lower() or '1006661232465563698' in Path(p).read_text(encoding='utf-8')]"
python scripts/check-amalgam-brand.py
python scripts/check-amalgam-brand.py --release
```

Expected: the first command prints nothing (or only deliberate lineage lines that the checker allows); the checker passes both modes once Tasks 4-7 are complete, and dev mode passes immediately. Test account creation, login, server join, `/wiki`, and crash-dialog links end to end on staging before merging.

- [ ] **Step 6: Commit**

```powershell
git add common/src/brand.rs server/src/settings/mod.rs voxygen/src/panic_handler.rs voxygen/src/cmd.rs voxygen/src/discord.rs assets/voxygen/i18n assets/voxygen/com.amalgam.shatteredrealms.metainfo.xml README.md
git commit -m "feat: move player-facing services and links to Amalgam endpoints"
```

---

### Task 6: Release packaging and verification pipeline

**Files:**
- Create: `scripts/package-amalgam.py`
- Create: `.github/workflows/amalgam-release.yml`
- Create: `docs/amalgam/RELEASE_CHECKLIST.md`
- Test: unpack archive on a clean machine and launch

**Interfaces:**
- Consumes: built `veloren-voxygen` / `veloren-server-cli` binaries, assets, `LICENSE`, `README.md`, launcher wrappers, and `docs/amalgam/PROVENANCE.md`.
- Produces: named archives with checksums, tested on Windows, Linux, and macOS.

- [ ] **Step 1: Create the packaging script**

Create `scripts/package-amalgam.py`:

```python
#!/usr/bin/env python3
"""Stage and archive an Amalgam release from built compatibility binaries."""

from __future__ import annotations

import argparse
import hashlib
import shutil
import tarfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BINARIES = ("veloren-voxygen", "veloren-server-cli")
LAUNCHERS = ("amalgam", "amalgam.cmd", "amalgam-server", "amalgam-server.cmd")


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--profile", default="release")
    args = parser.parse_args()

    exe = ".exe" if "windows" in args.target else ""
    source_dir = ROOT / "target" / args.target / args.profile
    stage_name = f"amalgam-{args.version}-{args.target}"
    stage = ROOT / "dist" / stage_name
    if stage.exists():
        shutil.rmtree(stage)
    stage.mkdir(parents=True)

    for binary in BINARIES:
        src = source_dir / f"{binary}{exe}"
        if not src.is_file():
            raise SystemExit(f"missing built binary: {src}")
        shutil.copy2(src, stage / src.name)

    for launcher in LAUNCHERS:
        if exe and not launcher.endswith(".cmd"):
            continue
        if not exe and launcher.endswith(".cmd"):
            continue
        shutil.copy2(ROOT / "packaging" / "launchers" / launcher, stage / launcher)

    shutil.copytree(ROOT / "assets", stage / "assets")
    shutil.copytree(ROOT / "brand", stage / "brand")
    for name in ("LICENSE", "README.md"):
        shutil.copy2(ROOT / name, stage / name)
    (stage / "docs" / "amalgam").mkdir(parents=True)
    for name in ("PROVENANCE.md", "ROADMAP.md", "BRAND.md"):
        shutil.copy2(ROOT / "docs" / "amalgam" / name, stage / "docs" / "amalgam" / name)

    archive = ROOT / "dist" / f"{stage_name}.zip"
    with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        for file in sorted(stage.rglob("*")):
            if file.is_file():
                zf.write(file, Path(stage_name) / file.relative_to(stage))

    (ROOT / "dist" / "SHA256SUMS").write_text(
        f"{sha256(archive)}  {archive.name}\n", encoding="utf-8"
    )
    print(f"wrote {archive} ({archive.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
```

Expected: running the script with a built target creates `dist/amalgam-<version>-<target>.zip`, its unpacked folder, and `dist/SHA256SUMS`.

- [ ] **Step 2: Add a release workflow**

Create `.github/workflows/amalgam-release.yml`:

```yaml
name: Amalgam Release

on:
  workflow_dispatch:
    inputs:
      version:
        description: "Release version (for example 0.18.0-amalgam.1)"
        required: true
      target:
        description: "Rust target triple"
        required: true
        default: "x86_64-unknown-linux-gnu"

permissions:
  contents: read

jobs:
  package:
    runs-on: [self-hosted, linux, x64, amalgam-build]
    steps:
      - uses: actions/checkout@v4
      - run: python scripts/check-amalgam-brand.py
      - run: python scripts/check-amalgam-brand.py --release
      - run: cargo build --locked --release --no-default-features --features default-publish -p veloren-voxygen -p veloren-server-cli --target ${{ inputs.target }}
      - run: python scripts/package-amalgam.py --target ${{ inputs.target }} --version ${{ inputs.version }}
      - uses: actions/upload-artifact@v4
        with:
          name: amalgam-${{ inputs.version }}-${{ inputs.target }}
          path: |
            dist/amalgam-${{ inputs.version }}-${{ inputs.target }}.zip
            dist/SHA256SUMS
```

Expected: manual dispatch fails before packaging if any release gate is red; once green, the artifact contains both binaries, the matching wrapper, assets, licenses, credits, and brand docs.

- [ ] **Step 3: Write the release checklist**

Create `docs/amalgam/RELEASE_CHECKLIST.md` with this exact checklist:

```markdown
# Amalgam release checklist

- [ ] Development and release brand checks pass.
- [ ] `cargo fmt --all -- --check`, tests, and platform builds pass.
- [ ] Every new or replaced asset is recorded in `ASSET_AUDIT.csv` and `assets/credits.ron`.
- [ ] No restricted "Veloren-only" asset remains in the archive.
- [ ] Source tarball for the exact tag is available under GPL-3.0-or-later.
- [ ] Public name gate is recorded in `NAME_CLEARANCE.md`.
- [ ] Fresh install on Windows, Linux, and macOS shows the Amalgam title, icon, menu lockup, and version labels.
- [ ] Online login, server join, `/wiki`, crash reporting, and update checks work against Amalgam endpoints.
- [ ] SHA256SUMS matches the uploaded archive.
- [ ] Rollback archive and previous release link are recorded in `OPERATIONS.md`.
- [ ] Support rota and moderation coverage are confirmed for 72 hours after launch.
```

- [ ] **Step 4: Test the archive on a clean machine**

On a clean machine (no Cargo, no upstream Veloren install, no pre-existing userdata), unzip the archive, run the launcher, create a local world, start a server, and join it. Verify the window title, main menu lockup, icon, version text, and first-run notice.

Expected: the game launches, the splash/menu shows Amalgam branding, and the notice discloses Veloren lineage and account-service status. Record the OS, archive checksum, and result in the PR.

- [ ] **Step 5: Commit**

```powershell
git add scripts/package-amalgam.py .github/workflows/amalgam-release.yml docs/amalgam/RELEASE_CHECKLIST.md
git commit -m "feat(release): add Amalgam packaging and release gate pipeline"
```

---

### Task 7: Store, press, and in-game asset refresh

**Files:**
- Create: `docs/amalgam/press/` (store copy, fact sheet, screenshot captions)
- Create: `docs/amalgam/press/screenshots/` (new captures)
- Create: `docs/amalgam/press/media/` (gameplay clip)
- Modify: `README.md`
- Modify: `assets/voxygen/com.amalgam.shatteredrealms.metainfo.xml` (add owned screenshot URLs after upload)
- Test: brand checker and manual review

**Interfaces:**
- Consumes: a rebranded, packaged build with all previous tasks complete; `brand/banner/amalgam-banner.png`; owned domain/CDN.
- Produces: store-ready copy, screenshots, trailer, fact sheet, and updated README/AppStream.

- [ ] **Step 1: Capture new screenshots**

Capture at 1920x1080 PNG (no UI scaling artifacts) from the rebranded build:

1. main menu showing the compact Amalgam lockup and version;
2. character selection/create screen in the new UI pass;
3. one wide exploration shot from the starting realm;
4. one combat shot with the new HUD accents;
5. one multiplayer group shot on the Amalgam server.

Expected: no Veloren logo, URL watermark, debug overlay, or placeholder text is visible. Store them under `docs/amalgam/press/screenshots/` and record capture build/version.

- [ ] **Step 2: Record a 60-second gameplay clip**

Use OBS or platform capture at 1080p60. Show menu -> character -> 30 seconds of gameplay -> one ownable moment. Save the clip as `docs/amalgam/press/media/amalgam-gameplay-60s.mp4`. Expected: clip file is under 100 MB, uses no restricted soundtrack, and includes the Amalgam title card.

- [ ] **Step 3: Write store and press copy**

Create `docs/amalgam/press/FACT_SHEET.md` containing: formal title, developer/publisher names, release state, platforms, price/business model if decided, features (only implemented ones), Veloren lineage, account-service disclosure, press contact, and brand asset links. Create `docs/amalgam/press/STORE_COPY.md` with short and long descriptions plus five screenshot captions.

Use these approved short-description lines as the starting point:

```text
A world forged from what broke. Explore, fight, trade, and build across a
fractured voxel realm in Amalgam, a community rebrand built on the open-source
Veloren project.
```

```text
Amalgam: The Shattered Realms is a multiplayer voxel action-adventure RPG
about finding a place to stand where many broken worlds meet.
```

Do not claim player counts, awards, or features that are not in the build.

- [ ] **Step 4: Update AppStream and README with owned assets**

After uploading screenshots to the owned CDN, add them to the AppStream metadata with the full formal title in captions and `type="default"` on the first. Replace the "not live yet" README status with the real download/support state.

- [ ] **Step 5: Verify**

```powershell
python scripts/check-amalgam-brand.py
python scripts/check-amalgam-brand.py --release
```

Expected: both pass once Tasks 4-6 are complete; all screenshot captions use the formal title; no upstream screenshots or logos appear.

- [ ] **Step 6: Commit**

```powershell
git add docs/amalgam/press assets/voxygen/com.amalgam.shatteredrealms.metainfo.xml README.md
git commit -m "docs(press): add Amalgam store, press, and screenshot kit"
```

---

### Task 8: Closed alpha and launch sign-off

**Files:**
- Create: `docs/amalgam/ALPHA_REPORT.md`
- Create: `docs/amalgam/NAME_CLEARANCE.md` (if not completed in Phase 0)
- Create: `docs/amalgam/OPERATIONS.md` (if not completed in Phase 0)
- Modify: `docs/amalgam/ROADMAP.md` (mark gates complete with evidence)

**Interfaces:**
- Consumes: all previous tasks; owned auth/server/community; packaged build.
- Produces: signed launch gates G0-G6 with evidence and a go/no-go decision.

- [ ] **Step 1: Run a 20-50 person closed alpha**

Recruit from the owned community, capture consent for feedback, and run at least two 45-minute sessions per tester. Collect crash logs, onboarding times, first-session feedback, and an unprompted answer to "What is one thing Amalgam does differently?"

Expected: at least 20 completed sessions, with results recorded in `ALPHA_REPORT.md`. Do not share personal data beyond what the privacy note discloses.

- [ ] **Step 2: Check alpha targets**

Record pass/fail for:

- crash-free sessions >= 98%;
- first objective completion >= 70% within 20 minutes;
- 8 of 10 testers describe one Amalgam difference unprompted;
- account creation succeeds for >= 95% of new testers;
- zero open release-blocker bugs at sign-off.

Expected: every metric has a number, source, and date. Failed metrics reopen the relevant roadmap phase.

- [ ] **Step 3: Complete the gate register**

In `docs/amalgam/ROADMAP.md` section 5, record evidence for G0-G6: asset audit path, name decision, clean build hashes, brand check output, owned service URLs, alpha report, and launch assets. Update `docs/amalgam/PROVENANCE.md` blockers that are resolved.

Expected: every gate has an evidence link or command output recorded in the repo.

- [ ] **Step 4: Final verification**

```powershell
python scripts/check-amalgam-brand.py
python scripts/check-amalgam-brand.py --release
cargo fmt --all -- --check
```

Expected: all three commands exit 0; the release checker prints zero failures.

- [ ] **Step 5: Commit and tag**

```powershell
git add docs/amalgam
git commit -m "docs: record closed alpha results and launch gate sign-off"
git tag -a v0.18.0-amalgam.1 -m "Amalgam: The Shattered Realms 0.18.0-amalgam.1"
```

---

## Coverage check

- Rebrand identity, code, localization, packaging, and docs: covered by the completed first pass plus Tasks 1-3 and 5-7.
- Build verification: Task 1.
- Restricted music and asset audit: Task 4.
- Owned services and links: Task 5.
- Release artifacts and clean-machine verification: Task 6.
- Store/press assets: Task 7.
- Name clearance, operations decisions, alpha metrics, and gate sign-off: Phase 0 and Task 8.
- Upstream sync policy and full product differentiation: `docs/amalgam/ROADMAP.md` Sections 6 and Phase 4.
