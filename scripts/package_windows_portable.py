#!/usr/bin/env python3
"""Package a Windows portable zip for Amalgam: The Shattered Realms.

Build the inputs first (for example with `cargo +nightly-2026-06-13 build
--release --bin veloren-voxygen --bin veloren-server-cli --bin amalgam-auth`).
The script packs the programs, launchers, assets (without assets/test),
LICENSE, and PLAY.txt into one top-level folder, so players can extract the
zip anywhere. The launchers cd into that folder, which lets the game find
`assets/` next to the executables and keeps `userdata/` inside the folder.

Output:
  dist/Amalgam-The-Shattered-Realms-<version>-windows-x64-portable.zip
  dist/Amalgam-The-Shattered-Realms-<version>-windows-x64-portable.zip.sha256

Use `--check` (Windows only) to extract the zip to a temp folder, run --help on
the three programs, and remove the temp folder again.
"""

from __future__ import annotations

import argparse
import hashlib
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DIST = ROOT / "dist"
TOP = "Amalgam-The-Shattered-Realms"
FIXED_DATE = (2026, 1, 1, 0, 0, 0)
STORED_SUFFIXES = {".ogg", ".png", ".jpg", ".jpeg", ".webp", ".flac", ".zip"}
COMPRESS_LEVEL = 6

# Release binary -> launcher in the zip.
PROGRAMS = {
    "veloren-voxygen.exe": "amalgam.cmd",
    "veloren-server-cli.exe": "amalgam-server.cmd",
    "amalgam-auth.exe": "amalgam-auth.cmd",
}
LAUNCHER_DIR = "packaging/launchers"
ASSET_ITEMS = [
    "assets/common",
    "assets/voxygen",
    "assets/world",
    "assets/server",
    "assets/credits.ron",
]

PLAY_TEXT = """Amalgam: The Shattered Realms - Windows portable build (alpha)

1. Extract this folder anywhere you like.
2. Singleplayer: double-click amalgam.cmd, then choose Singleplayer.
3. Local multiplayer (optional):
   a. Run amalgam-auth.cmd (account portal: http://localhost:8081/account/).
   b. Run amalgam-server.cmd (game server on localhost:14004).
   c. Run amalgam.cmd, choose Multiplayer, create an account at the portal, and join localhost:14004.
4. Saves, settings, and logs live in the "userdata" folder next to the executables.

Ports: 8081 for accounts, 14004 for the game.
The client defaults to those local addresses, so online play needs a server and
account service with public HTTPS addresses (see docs/amalgam/SELF_HOSTING.md).

This is an alpha build. It is based on Veloren (GPL-3.0-or-later) and is not
affiliated with or endorsed by the Veloren project.
Source: https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms
Do not redistribute builds until the asset license audit is closed.
"""


def workspace_version() -> str:
    text = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    match = re.search(r'^version\s*=\s*"([^"]+)"', text, re.MULTILINE)
    if not match:
        raise SystemExit("Could not read the workspace version from Cargo.toml")
    return match.group(1)


def collect_files() -> list[tuple[Path, str]]:
    entries: list[tuple[Path, str]] = []
    for binary, launcher in PROGRAMS.items():
        path = ROOT / "target" / "release" / binary
        if not path.is_file():
            raise SystemExit(
                f"Missing {path.relative_to(ROOT)}. Build the release binaries first:\n"
                "  cargo +nightly-2026-06-13 build --release --bin veloren-voxygen "
                "--bin veloren-server-cli --bin amalgam-auth"
            )
        entries.append((path, binary))
        launcher_path = ROOT / LAUNCHER_DIR / launcher
        if not launcher_path.is_file():
            raise SystemExit(f"Missing launcher {LAUNCHER_DIR}/{launcher}")
        entries.append((launcher_path, launcher))
    license_path = ROOT / "LICENSE"
    if not license_path.is_file():
        raise SystemExit("Missing LICENSE")
    entries.append((license_path, "LICENSE"))

    for rel in ASSET_ITEMS:
        path = ROOT / rel
        if not path.exists():
            raise SystemExit(f"Missing asset path {rel}")
        if path.is_file():
            entries.append((path, rel))
        else:
            for child in sorted(path.rglob("*")):
                if child.is_file():
                    entries.append((child, child.relative_to(ROOT).as_posix()))
    return entries


def entry_info(arcname: str, suffix: str) -> zipfile.ZipInfo:
    info = zipfile.ZipInfo(arcname, date_time=FIXED_DATE)
    info.external_attr = 0o644 << 16
    info.compress_type = (
        zipfile.ZIP_STORED if suffix.lower() in STORED_SUFFIXES else zipfile.ZIP_DEFLATED
    )
    return info


def add_bytes(zf: zipfile.ZipFile, arcname: str, data: bytes) -> None:
    zf.writestr(entry_info(arcname, ""), data)


def add_file(zf: zipfile.ZipFile, path: Path, arcname: str) -> None:
    with open(path, "rb") as src, zf.open(entry_info(arcname, path.suffix), "w", force_zip64=True) as dst:
        shutil.copyfileobj(src, dst, length=1024 * 1024)


def sha256_of(path: Path) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def run_check(zip_path: Path) -> None:
    if sys.platform != "win32":
        raise SystemExit("--check runs the Windows executables and needs Windows")
    with tempfile.TemporaryDirectory(prefix="amalgam-portable-check-") as tmp:
        with zipfile.ZipFile(zip_path) as zf:
            zf.extractall(tmp)
        root = Path(tmp) / TOP
        for binary, needle in {
            "veloren-voxygen.exe": "Amalgam",
            "veloren-server-cli.exe": "Amalgam server",
            "amalgam-auth.exe": "Amalgam account",
        }.items():
            result = subprocess.run(
                [str(root / binary), "--help"], capture_output=True, timeout=120
            )
            output = (result.stdout + result.stderr).decode("utf-8", errors="replace")
            if result.returncode != 0 or needle not in output:
                raise SystemExit(
                    f"Smoke check failed for {binary} (exit {result.returncode}):\n{output[:500]}"
                )
            print(f"ok {binary} --help")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--version", default=workspace_version())
    parser.add_argument(
        "--check", action="store_true", help="extract the zip and run --help on each program"
    )
    args = parser.parse_args()

    entries = collect_files()
    DIST.mkdir(exist_ok=True)
    stem = f"{TOP}-{args.version}-windows-x64-portable"
    zip_path = DIST / f"{stem}.zip"
    total_raw = 0

    with zipfile.ZipFile(
        zip_path,
        "w",
        compression=zipfile.ZIP_DEFLATED,
        compresslevel=COMPRESS_LEVEL,
        allowZip64=True,
    ) as zf:
        add_bytes(zf, f"{TOP}/PLAY.txt", PLAY_TEXT.encode("utf-8"))
        for path, arc in entries:
            total_raw += path.stat().st_size
            add_file(zf, path, f"{TOP}/{arc}")

    digest = sha256_of(zip_path)
    (DIST / f"{stem}.zip.sha256").write_bytes(f"{digest}  {zip_path.name}\n".encode("utf-8"))
    size_mb = zip_path.stat().st_size / (1024 * 1024)
    raw_mb = total_raw / (1024 * 1024)
    print(f"wrote {zip_path.relative_to(ROOT)} ({size_mb:.1f} MB from {raw_mb:.1f} MB raw, {len(entries) + 1} files)")
    print(f"sha256 {digest}")
    if args.check:
        run_check(zip_path)
    return 0


if __name__ == "__main__":
    sys.exit(main())
