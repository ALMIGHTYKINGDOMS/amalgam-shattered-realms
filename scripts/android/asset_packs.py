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
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ASSETS = ROOT / "assets"

PACK_ORDER = ["music", "extra_languages", "high_resolution_textures", "world_maps"]
DEFAULT_REPO = "ALMIGHTYKINGDOMS/amalgam-shattered-realms"
# Best deflate level the Android zip reader (glue) can stream. Stored (0) and
# deflated (8) entries are both supported by the glue.
BASE_PACK_COMPRESSLEVEL = 9
# Size limits checked by test_round6_pack.py (before/after figures are tracked
# in docs/amalgam/ANDROID_PORT.md).
BASE_PACK_ZIP_MAX_BYTES = 115 * 1024 * 1024
BASE_PACK_RAW_MAX_BYTES = 155 * 1024 * 1024

# Fonts the phone UI needs in the base pack. Every other font file and font
# license moves to extra_languages.
BASE_FONTS = {
    "voxygen/font/gonotocurrent.ttf",
    "voxygen/font/alkhemikal.ttf",
    "voxygen/font/haxrcorp_4089_cyrillic_altgr_extended.ttf",
    "voxygen/font/gonotocurrent-license.txt",
    "voxygen/font/haxrcorp_4089_cyrillic_altgr-license.txt",
}

# ETC2 terrain atlas files generated for the phone base pack. The source
# overworld library PNGs they replace are not shipped in any pack: the phone
# uses these files and the PC build uses the repository assets directly.
ETC2_TERRAIN_REL = [
    f"voxygen/texture/overworld_library/precompiled/terrain_{quality}_{map_name}.etc2"
    for quality in ("full", "half", "low")
    for map_name in ("albedo", "normal", "roughness")
]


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
    if low.startswith("voxygen/font/"):
        return None if low in BASE_FONTS else "extra_languages"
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
    if low.startswith("voxygen/texture/overworld_library/"):
        # Item icons stay in the base pack. The 8,352 32 px map PNGs are
        # replaced by the precompiled ETC2 terrain atlases below.
        if low.endswith(".png") and not low.startswith("voxygen/texture/overworld_library/icons/"):
            return "replaced"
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
    replaced = {"bytes": 0, "files": 0}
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
            if pack == "replaced":
                replaced["bytes"] += size
                replaced["files"] += 1
            elif pack:
                entry = packs.setdefault(pack, {"bytes": 0, "files": 0})
                entry["bytes"] += size
                entry["files"] += 1
            else:
                base["bytes"] += size
                base["files"] += 1
    return base, packs, test, replaced, total


def etc2_expected_bytes():
    """Total bytes of the 9 precompiled ETC2 terrain atlas files.

    Matches the Rust layout: 2304x1728 library atlas scaled to Full/Half/Low,
    3 maps, mip levels while both dimensions are multiples of 4, 1 byte per
    pixel per RGBA8 ETC2 mip level.
    """
    widths_heights = [(2304, 1728), (1152, 864), (576, 432)]
    total = 0
    for w, h in widths_heights:
        while True:
            total += w * h
            nw, nh = w // 2, h // 2
            if nw < 4 or nh < 4 or nw % 4 or nh % 4:
                break
            w, h = nw, nh
    return total * 3


def manifest(base, packs, test, total, replaced=None):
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
            "extra_languages": "voxygen/i18n/** except en/**, README.md and _manifest.ron files, plus all fonts except the base font whitelist",
            "high_resolution_textures": "voxygen/texture/**/*.jpg or .jpeg, and PNG files with width >= 512 px",
            "world_maps": "world/map/**",
            "replaced_by_precompiled": "voxygen/texture/overworld_library/**/*.png except icons/**, replaced in the phone base pack by 9 precompiled ETC2 terrain atlas files",
            "test_only": "test/** (never shipped)",
        },
        "base_pack": {"bytes": base["bytes"], "mb": mb(base["bytes"]), "files": base["files"]},
        "precompiled_etc2": {
            "bytes": etc2_expected_bytes(),
            "files": len(ETC2_TERRAIN_REL),
            "note": "Generated ETC2 RGBA8 terrain atlas mip chains added to the phone base pack.",
        },
        "optional_packs": optional,
        "replaced_by_precompiled": {
            "bytes": (replaced or {"bytes": 0})["bytes"],
            "mb": mb((replaced or {"bytes": 0})["bytes"]),
            "files": (replaced or {"files": 0})["files"],
        },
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


def precompiled_etc2_files():
    """Return {relative path: ETC2 bytes} for the 9 phone terrain atlas files.

    Files are cached on disk outside the repository (AMALGAM_ETC2_CACHE or the
    system temp folder) so repeated pack builds and tests do not re-encode the
    2,852 library layers. The cache key covers the encoder and the manifest.
    """
    if str(ROOT / "scripts/android") not in sys.path:
        sys.path.insert(0, str(ROOT / "scripts/android"))
    import etc2_encode

    manifest_path = ASSETS / "voxygen/texture/overworld_library/manifest.ron"
    encoder_path = Path(__file__).resolve().parent / "etc2_encode.py"
    digest = hashlib.sha256()
    digest.update(encoder_path.read_bytes())
    digest.update(manifest_path.read_bytes())
    key = digest.hexdigest()[:16]
    cache_root = Path(
        os.environ.get("AMALGAM_ETC2_CACHE")
        or (Path(tempfile.gettempdir()) / "amalgam-etc2-cache")
    )
    cache_dir = cache_root / key
    paths = [cache_dir / rel for rel in ETC2_TERRAIN_REL]
    if all(p.is_file() and p.stat().st_size > 0 for p in paths):
        return {rel: (cache_dir / rel).read_bytes() for rel in ETC2_TERRAIN_REL}

    print("Generating precompiled ETC2 terrain atlases (first build, cached after)...")
    built = etc2_encode.build_precompiled_files(ASSETS, log=print)
    missing = [rel for rel in ETC2_TERRAIN_REL if rel not in built]
    if missing:
        raise SystemExit(f"ETC2 build did not produce: {missing}")
    cache_dir.mkdir(parents=True, exist_ok=True)
    for rel, data in built.items():
        target = cache_dir / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        tmp = target.with_suffix(target.suffix + f".tmp{os.getpid()}")
        tmp.write_bytes(data)
        os.replace(tmp, target)
    return {rel: built[rel] for rel in ETC2_TERRAIN_REL}


def build_base_zip(out_path: Path):
    out_path.parent.mkdir(parents=True, exist_ok=True)
    count = 0
    raw_bytes = 0
    # Best deflate level that the Android zip reader (glue) can still stream.
    # The glue supports stored (0) and deflated (8) entries at any level.
    with zipfile.ZipFile(out_path, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=BASE_PACK_COMPRESSLEVEL) as zf:
        for path, rel in base_files():
            try:
                zf.write(path, rel)
                raw_bytes += path.stat().st_size
                count += 1
            except OSError:
                continue
        for rel, data in precompiled_etc2_files().items():
            zf.writestr(rel, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=BASE_PACK_COMPRESSLEVEL)
            raw_bytes += len(data)
            count += 1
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
    base, packs, test, replaced, total = collect()
    data = manifest(base, packs, test, total, replaced)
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
