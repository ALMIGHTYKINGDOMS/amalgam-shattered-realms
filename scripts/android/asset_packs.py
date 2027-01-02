#!/usr/bin/env python3
"""Android asset pack plan: list base vs optional asset packs and build a
trimmed base pack zip.

This changes no game behaviour. It only measures the current assets and builds a
zip for the base pack so the size can be tracked while the split is planned.

Optional packs:
  music                    voxygen/audio/soundtrack/**
  extra_languages          voxygen/i18n/** except voxygen/i18n/en/** and README.md
  high_resolution_textures voxygen/texture/**/*.jpg and PNG files wider than 256 px
  world_maps               world/map/**

Usage:
  python scripts/android/asset_packs.py --write-manifest scripts/android/asset_packs.json
  python scripts/android/asset_packs.py --build-base path/to/base-pack.zip
"""

import argparse
import fnmatch
import json
import os
import struct
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ASSETS = ROOT / "assets"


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
    "music": "Soundtrack music (download on demand, or stream from the server).",
    "extra_languages": "All localizations except English (download per language in settings).",
    "high_resolution_textures": "512 px and larger PNGs plus all JPG block texture maps; a lower-resolution fallback stays in the base pack.",
    "world_maps": "Prebuilt world map files. New worlds can be generated or downloaded.",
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
    for name in ["music", "extra_languages", "high_resolution_textures", "world_maps"]:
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
            "extra_languages": "voxygen/i18n/** except voxygen/i18n/en/** and README.md",
            "high_resolution_textures": "voxygen/texture/**/*.jpg or .jpeg, and PNG files with width >= 512 px",
            "world_maps": "world/map/**",
            "test_only": "test/** (never shipped)",
        },
        "base_pack": {"bytes": base["bytes"], "mb": mb(base["bytes"]), "files": base["files"]},
        "optional_packs": optional,
        "test_only": {"bytes": test["bytes"], "mb": mb(test["bytes"]), "files": test["files"]},
        "all_assets": {"bytes": total["bytes"], "mb": mb(total["bytes"]), "files": total["files"]},
    }


def build_base_zip(out_path: Path):
    out_path.parent.mkdir(parents=True, exist_ok=True)
    count = 0
    raw_bytes = 0
    with zipfile.ZipFile(out_path, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as zf:
        for dirpath, _dirnames, filenames in os.walk(ASSETS):
            for name in sorted(filenames):
                path = Path(dirpath) / name
                rel = path.relative_to(ASSETS).as_posix()
                if optional_pack(rel, path) is not None:
                    continue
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


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write-manifest", type=Path, help="Write the pack manifest JSON")
    parser.add_argument("--build-base", type=Path, help="Build the trimmed base pack zip")
    args = parser.parse_args()
    if not args.write_manifest and not args.build_base:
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
    return 0


if __name__ == "__main__":
    sys.exit(main())
