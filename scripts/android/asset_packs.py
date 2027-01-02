#!/usr/bin/env python3
"""Android asset pack plan and pack builder.

The base pack ships inside the APK. Music, extra languages, high resolution
textures and world maps are optional packs published as assets on the same
GitHub release as the APK, together with a small manifest the game reads.

Optional packs:
  music                    voxygen/audio/soundtrack/**
  extra_languages          voxygen/i18n/** except en/**, README.md and the
                           small _manifest.ron language list files
  high_resolution_textures voxygen/texture/**/*.jpg and PNG files >= 512 px
  world_maps               world/map/**

Usage:
  python scripts/android/asset_packs.py --write-manifest scripts/android/asset_packs.json
  python scripts/android/asset_packs.py --build-base path/to/base-pack.zip
  python scripts/android/asset_packs.py --build-release out_dir --repo OWNER/REPO --tag TAG

`--build-release` writes each optional pack zip and `asset-packs.json` with
`name`, `size`, `sha256` and `url` for every pack. `publish_asset_packs.py`
uploads those files to an existing GitHub release.
"""

import argparse
import hashlib
import json
import os
import struct
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ASSETS = ROOT / "assets"

PACK_ORDER = ["music", "extra_languages", "high_resolution_textures", "world_maps"]
DEFAULT_REPO = "ALMIGHTYKINGDOMS/amalgam-shattered-realms"


def png_width(path: Path):
    try:
        with path.open("rb") as f:
            head = f.read(24)
    except OSError:
        return None
    if len(head) == 24 and head[:8] == b"\x89PNG\r\n\x1a\n":
        return struct.unpack(">II", head[16:24])[0]
    return None


def optional_pack(rel: str, path: Path):
    """Return the optional pack name for an asset path, or None for base."""
    rel = rel.replace("\\", "/")
    low = rel.lower()
    if low.startswith("voxygen/audio/soundtrack/"):
        return "music"
    if low.startswith("voxygen/i18n/"):
        if low.startswith("voxygen/i18n/en/") or low == "voxygen/i18n/readme.md":
            return None
        # Keep the tiny per-language manifest in the base pack so the language
        # picker can list every language and offer the download prompt.
        if low.endswith("/_manifest.ron"):
            return None
        return "extra_languages"
    if low.startswith("world/map/"):
        return "world_maps"
    if low.startswith("voxygen/texture/"):
        if low.endswith(".jpg") or low.endswith(".jpeg"):
            return "high_resolution_textures"
        if low.endswith(".png"):
            width = png_width(path)
            if width is not None and width >= 512:
                return "high_resolution_textures"
    if low.startswith("test/"):
        return "test_only"
    return None


PACK_NOTES = {
    "music": "Soundtrack music. Without it the game is silent.",
    "extra_languages": "Localization text files except English. Without it the game uses English.",
    "high_resolution_textures": "512 px and larger PNGs plus JPG block texture maps. Without it the base PBR and library textures are used.",
    "world_maps": "Prebuilt world map files. Without them a world is generated and its map is drawn.",
    "test_only": "Test assets, never shipped.",
}


def collect():
    packs = {}
    base = {"bytes": 0, "files": 0}
    test = {"bytes": 0, "files": 0}
    total = {"bytes": 0, "files": 0}
    for dirpath, _dirnames, filenames in os.walk(ASSETS):
        for name in filenames:
            path = Path(dirpath) / name
            rel = path.relative_to(ASSETS).as_posix()
            try:
                size = path.stat().st_size
            except OSError:
                continue
            total["bytes"] += size
            total["files"] += 1
            if rel.startswith("test/"):
                test["bytes"] += size
                test["files"] += 1
                continue
            pack = optional_pack(rel, path)
            if pack:
                entry = packs.setdefault(pack, {"bytes": 0, "files": 0})
                entry["bytes"] += size
                entry["files"] += 1
            else:
                base["bytes"] += size
                base["files"] += 1
    return base, packs, test, total


def manifest(base, packs, test, total):
    def mb(n):
        return round(n / (1024 * 1024), 2)

    optional = {}
    for name in PACK_ORDER:
        entry = packs.get(name, {"bytes": 0, "files": 0})
        optional[name] = {
            "bytes": entry["bytes"],
            "mb": mb(entry["bytes"]),
            "files": entry["files"],
            "note": PACK_NOTES[name],
        }
    return {
        "version": 1,
        "source": "assets/",
        "rules": {
            "music": "voxygen/audio/soundtrack/**",
            "extra_languages": "voxygen/i18n/** except en/**, README.md and _manifest.ron files",
            "high_resolution_textures": "voxygen/texture/**/*.jpg or .jpeg, and PNG files with width >= 512 px",
            "world_maps": "world/map/**",
            "test_only": "test/** (never shipped)",
        },
        "base_pack": {"bytes": base["bytes"], "mb": mb(base["bytes"]), "files": base["files"]},
        "optional_packs": optional,
        "test_only": {"bytes": test["bytes"], "mb": mb(test["bytes"]), "files": test["files"]},
        "all_assets": {"bytes": total["bytes"], "mb": mb(total["bytes"]), "files": total["files"]},
    }


def pack_files(pack_name):
    for dirpath, _dirnames, filenames in os.walk(ASSETS):
        for name in sorted(filenames):
            path = Path(dirpath) / name
            rel = path.relative_to(ASSETS).as_posix()
            if optional_pack(rel, path) == pack_name:
                yield path, rel


def base_files():
    for dirpath, _dirnames, filenames in os.walk(ASSETS):
        for name in sorted(filenames):
            path = Path(dirpath) / name
            rel = path.relative_to(ASSETS).as_posix()
            if optional_pack(rel, path) is None:
                yield path, rel


def build_base_zip(out_path: Path):
    out_path.parent.mkdir(parents=True, exist_ok=True)
    count = 0
    raw_bytes = 0
    with zipfile.ZipFile(out_path, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as zf:
        for path, rel in base_files():
            try:
                zf.write(path, rel)
                raw_bytes += path.stat().st_size
                count += 1
            except OSError:
                continue
    size = out_path.stat().st_size
    print(f"Base pack: {out_path}")
    print(f"  files: {count}")
    print(f"  raw:   {raw_bytes / (1024 * 1024):.1f} MB")
    print(f"  zip:   {size / (1024 * 1024):.1f} MB ({size} bytes)")
    return size


def sha256_file(path: Path):
    digest = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def build_pack_zip(pack_name: str, out_path: Path):
    out_path.parent.mkdir(parents=True, exist_ok=True)
    count = 0
    raw_bytes = 0
    with zipfile.ZipFile(out_path, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as zf:
        for path, rel in pack_files(pack_name):
            try:
                zf.write(path, rel)
                raw_bytes += path.stat().st_size
                count += 1
            except OSError:
                continue
    if count == 0:
        raise SystemExit(f"No assets found for pack {pack_name}")
    size = out_path.stat().st_size
    sha = sha256_file(out_path)
    print(f"Optional pack {pack_name}: {out_path}")
    print(f"  files: {count}")
    print(f"  raw:   {raw_bytes / (1024 * 1024):.1f} MB")
    print(f"  zip:   {size / (1024 * 1024):.1f} MB ({size} bytes)")
    print(f"  sha256: {sha}")
    return {"name": pack_name, "size": size, "sha256": sha, "unpacked_size": raw_bytes}


def build_release(out_dir: Path, repo: str, tag: str):
    out_dir.mkdir(parents=True, exist_ok=True)
    repo = repo.strip("/")
    entries = []
    for pack_name in PACK_ORDER:
        out_path = out_dir / f"{pack_name}.zip"
        entry = build_pack_zip(pack_name, out_path)
        entry["url"] = f"https://github.com/{repo}/releases/download/{tag}/{pack_name}.zip"
        entries.append(
            {
                "name": entry["name"],
                "size": entry["size"],
                "unpacked_size": entry["unpacked_size"],
                "sha256": entry["sha256"],
                "url": entry["url"],
            }
        )
    release_manifest = {"version": 1, "tag": tag, "packs": entries}
    manifest_path = out_dir / "asset-packs.json"
    manifest_path.write_text(json.dumps(release_manifest, indent=2) + "\n", encoding="utf-8")
    total = sum(entry["size"] for entry in entries)
    print(f"Release manifest: {manifest_path}")
    print(f"Optional packs total: {total / (1024 * 1024):.1f} MB ({total} bytes)")
    return entries, manifest_path


def verify_release_manifest(out_dir: Path, manifest_path: Path):
    """Check that every manifest entry matches the built zip exactly.

    Raises ValueError when a pack zip is missing, a byte size or sha256 does
    not match, or the recorded unpacked size disagrees with the zip contents.
    """
    data = json.loads(Path(manifest_path).read_text(encoding="utf-8"))
    entries = data.get("packs")
    if not isinstance(entries, list) or len(entries) != len(PACK_ORDER):
        raise ValueError(f"manifest {manifest_path} must list {len(PACK_ORDER)} packs")
    names = []
    for entry in entries:
        name = entry.get("name")
        names.append(name)
        if name not in PACK_ORDER:
            raise ValueError(f"manifest has unknown pack name: {name!r}")
        path = Path(out_dir) / f"{name}.zip"
        if not path.is_file():
            raise ValueError(f"manifest pack {name} has no zip at {path}")
        actual_size = path.stat().st_size
        size = entry.get("size")
        if size != actual_size:
            raise ValueError(
                f"manifest size for {name} is {size}, but {path.name} is {actual_size} bytes"
            )
        sha = entry.get("sha256")
        actual_sha = sha256_file(path)
        if not isinstance(sha, str) or sha.lower() != actual_sha:
            raise ValueError(
                f"manifest sha256 for {name} is {sha}, but {path.name} is {actual_sha}"
            )
        with zipfile.ZipFile(path) as zf:
            actual_unpacked = sum(info.file_size for info in zf.infolist())
        unpacked = entry.get("unpacked_size")
        if unpacked != actual_unpacked:
            raise ValueError(
                f"manifest unpacked_size for {name} is {unpacked}, but {path.name} unpacks to {actual_unpacked} bytes"
            )
    if sorted(names) != sorted(PACK_ORDER):
        raise ValueError(f"manifest packs are {sorted(names)}, expected {sorted(PACK_ORDER)}")
    return entries


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write-manifest", type=Path, help="Write the pack size plan JSON")
    parser.add_argument("--build-base", type=Path, help="Build the base pack zip")
    parser.add_argument(
        "--build-release",
        type=Path,
        help="Build all optional pack zips and asset-packs.json into this folder",
    )
    parser.add_argument("--repo", default=DEFAULT_REPO, help="GitHub OWNER/REPO for pack URLs")
    parser.add_argument("--tag", default="latest", help="Release tag that holds the APK and packs")
    args = parser.parse_args()
    if not args.write_manifest and not args.build_base and not args.build_release:
        parser.print_help()
        return 1
    base, packs, test, total = collect()
    data = manifest(base, packs, test, total)
    if args.write_manifest:
        args.write_manifest.parent.mkdir(parents=True, exist_ok=True)
        args.write_manifest.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
        print(f"Wrote manifest: {args.write_manifest}")
    print(
        f"Assets: {data['all_assets']['mb']} MB ({data['all_assets']['files']} files); "
        f"base: {data['base_pack']['mb']} MB ({data['base_pack']['files']} files)"
    )
    for name, entry in data["optional_packs"].items():
        print(f"  optional {name}: {entry['mb']} MB ({entry['files']} files)")
    if args.build_base:
        build_base_zip(args.build_base)
    if args.build_release:
        build_release(args.build_release, args.repo, args.tag)
    return 0


if __name__ == "__main__":
    sys.exit(main())
