# Amalgam release build steps (Windows x64)

This file gives the exact steps to make a new alpha build of *Amalgam: The
Shattered Realms* on the owner's Windows PC. It covers the three release
programs, the portable zip, the NSIS installer, and the checks that must pass
before a build is called ready.

All commands run in the repository root (`veloren-master\veloren-master`) in
PowerShell. `dist/` is git-ignored, so build outputs stay local.

## 1. Prerequisites

- Windows with the MSVC build tools, Ninja 1.13.2 on `PATH`.
- Pinned Rust toolchain `nightly-2026-06-13` (`rustup toolchain install nightly-2026-06-13`).
- Native shaderc library: `C:\Users\David\.local\shaderc\shaderc_combined.lib`,
  with the user environment variable `SHADERC_LIB_DIR=C:\Users\David\.local\shaderc`.
  Open a new terminal after changing it.
- NSIS at `C:\Program Files (x86)\NSIS\makensis.exe` (the installer script).
- Python 3.12+ and Pillow (`pip install pillow`) for the brand, website, and
  asset checks.

## 2. Build the release binaries

```powershell
cargo +nightly-2026-06-13 build --locked --release --bin amalgam --bin amalgam-server --bin amalgam-auth
```

The release profile uses fat LTO, so the client and server link can take about
an hour (42m 33s on 2026-12-31). Outputs in `target\release\`:

| File | Size (2026-12-31 build) |
|---|---|
| `amalgam.exe` | 77,326,848 bytes (77.3 MB; size from the 2026-12-31 build before the binary rename) |
| `amalgam-server.exe` | 47,277,056 bytes (47.3 MB; size from the 2026-12-31 build before the binary rename) |
| `amalgam-auth.exe` | 2,452,480 bytes (2.4 MB) |

## 3. Pack the portable zip

```powershell
python scripts\package_windows_portable.py
python scripts\package_windows_portable.py --check
```

The script writes:

- `dist\Amalgam-The-Shattered-Realms-0.18.0-windows-x64-portable.zip`
  (408,956,151 bytes, 390.0 MiB; 2026-12-31 build SHA-256
  `238f84ecf2d060bce80144b78a674e283ceb7fa4f56d6e080f1b5b9c64801126`)
- `dist\Amalgam-The-Shattered-Realms-0.18.0-windows-x64-portable.zip.sha256`

`--check` extracts the zip to a temp folder, runs `--help` on the three
programs, and deletes the temp folder. It does not open a game window. It
needs Windows and writes `ok` for each program on success.

## 4. Build the Windows installer (NSIS)

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build-windows-installer.ps1
```

The script writes:

- `dist\Amalgam-The-Shattered-Realms-Setup-0.18.0.exe`
  (358,180,595 bytes, 341.6 MiB; 2026-12-31 build SHA-256
  `0ad0e66a35019f0126059d93ead9d19be7e76a78700d67017a77f15942af711f`)
- `dist\SHA256SUMS` (SHA-256 of the setup file)

Installer inputs: `target\release\amalgam.exe`,
`target\release\amalgam-server.exe`, `assets\`, `brand\`,
`docs\amalgam\`, `packaging\launchers\amalgam.cmd`,
`packaging\launchers\amalgam-server.cmd`, `LICENSE`, `README.md`,
`CHANGELOG.md`, and `installer\Amalgam-Setup.nsi`.

The installer installs to `%LOCALAPPDATA%\Programs\Amalgam`, creates a Desktop
shortcut (`Amalgam.lnk`), a Start menu folder (`Amalgam` with Amalgam, Amalgam
Server, and Uninstall entries), an uninstaller (`Uninstall.exe`), Add/Remove
Programs entries under `HKCU`, and uses `assets\voxygen\logo.ico` as the app
and installer icon. It is unsigned, installs per user (no admin prompt), and
does not include `amalgam-auth.exe`.

Test the installer file without installing it:

```powershell
Get-Item dist\Amalgam-The-Shattered-Realms-Setup-0.18.0.exe | Select-Object Name,Length
(Get-Item dist\Amalgam-The-Shattered-Realms-Setup-0.18.0.exe).VersionInfo | Format-List ProductName,FileDescription,FileVersion,ProductVersion,CompanyName
```

Do not run the setup file on the owner's PC during release checks.

## 5. Final checks

Run these in the repository root and keep the output with the release:

```powershell
cargo +nightly-2026-06-13 check --locked --workspace --bins
cargo +nightly-2026-06-13 test --locked -p veloren-voxygen-i18n-helpers --test ftl_syntax
cargo +nightly-2026-06-13 test --locked -p veloren-common --lib seam
cargo +nightly-2026-06-13 test --locked -p veloren-common --lib comp::inventory::item::tests
cargo +nightly-2026-06-13 test --locked -p veloren-common --lib recipe::tests
cargo +nightly-2026-06-13 test --locked -p veloren-server --lib persistence::json_models::tests
cargo +nightly-2026-06-13 test --locked -p veloren-common-base --lib userdata_dir
python scripts\check-amalgam-brand.py
python scripts\check-amalgam-brand.py --release
python scripts\check_commercial_gate.py
python scripts\build_website.py --check
python scripts\check_asset_files.py
python ..\.planning\check_doc_links.py
```

CI runs the same brand, website, asset, auth, translation, Seamcraft,
sandbox item and recipe, server persistence, and Amalgam client/server build
jobs on each push (`.github/workflows/amalgam-checks.yml`) and uploads the
`amalgam-linux-x64` artifact. The brand check now also fails if the old
Veloren engine name appears in a player-visible string outside approved
lineage, license, and asset-credit text.

## 6. Still open after this build

- The release binaries and dist archives were built before the executable
  rename; rebuild to produce `amalgam.exe` and `amalgam-server.exe`.
- The installer is unsigned and omits `amalgam-auth.exe` and its launcher.
- Login, join, restart, and play tests in the release build are not done.
- Sandbox editing has no dedicated tests yet (compile-checked only).
- Native translations, a permanent public title, and hosted account and game
  servers are still open.
