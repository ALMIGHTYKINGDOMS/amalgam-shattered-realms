#!/usr/bin/env python3
"""Validate the commercial-safe voxel files and glider references.

Guards the 2026-12-30 asset replacement: the 10 ingot models, the recoloured
wood log, and the debug glider wiring. It checks MagicaVoxel structure, the
expected sizes and voxel counts, the dual-slot palette on the generated files,
the removal of the noncommercial Vroom model, and that every glider named in the
three edited manifests has a model file.

Run: python scripts/check_asset_files.py
"""

from __future__ import annotations

import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
GLIDER_DIR = ROOT / "assets/voxygen/voxel/glider"
INGOT_DIR = ROOT / "assets/voxygen/voxel/item/mineral/ingot"
WOOD = ROOT / "assets/voxygen/voxel/sprite/wood/wood.vox"
HUMANOID = ROOT / "assets/voxygen/voxel/humanoid_glider_manifest.ron"
ITEM_IMAGE = ROOT / "assets/voxygen/item_image_manifest.ron"
ITEM_DROP = ROOT / "assets/voxygen/voxel/item_drop_manifest.ron"
INGOT_METALS = ("bloodsteel", "bronze", "cobalt", "copper", "gold", "iron", "orichalcum", "silver", "steel", "tin")


def parse_vox(path: Path):
    data = path.read_bytes()
    if data[:4] != b"VOX ":
        raise ValueError("missing VOX header")

    def chunks(start: int, end: int):
        pos = start
        while pos + 12 <= end:
            chunk_id = data[pos : pos + 4]
            content_len, children_len = struct.unpack_from("<II", data, pos + 4)
            if content_len + children_len > end - pos - 12:
                raise ValueError(f"chunk {chunk_id!r} overruns the file")
            yield chunk_id, data[pos + 12 : pos + 12 + content_len], pos + 12 + content_len, children_len
            pos += 12 + content_len + children_len

    info: dict[bytes, bytes] = {}
    for chunk_id, content, children_start, children_len in chunks(8, len(data)):
        if chunk_id != b"MAIN":
            continue
        for sub_id, sub_content, _, _ in chunks(children_start, children_start + children_len):
            info[sub_id] = sub_content

    if b"SIZE" not in info or b"XYZI" not in info or len(info.get(b"RGBA", b"")) != 1024:
        raise ValueError("missing SIZE, XYZI, or RGBA chunk")
    size = struct.unpack("<III", info[b"SIZE"])
    xyzi = info[b"XYZI"]
    count = struct.unpack_from("<I", xyzi, 0)[0]
    if len(xyzi) != 4 + count * 4:
        raise ValueError("XYZI length does not match voxel count")
    voxels = [tuple(xyzi[4 + i * 4 : 8 + i * 4]) for i in range(count)]
    if not voxels:
        raise ValueError("no voxels")
    for x, y, z, color in voxels:
        if x >= size[0] or y >= size[1] or z >= size[2]:
            raise ValueError(f"voxel ({x}, {y}, {z}) is outside size {size}")
        if color == 0:
            raise ValueError("voxel uses colour index 0")
    return size, voxels, info[b"RGBA"]


def check_dual_slot(path: Path, palette: bytes, voxels) -> None:
    for color in sorted({voxel[3] for voxel in voxels}):
        direct = palette[color * 4 : color * 4 + 4]
        shifted = palette[(color - 1) * 4 : (color - 1) * 4 + 4]
        if direct != shifted or direct[3] != 255:
            raise ValueError(f"{path.name}: colour {color} must have equal opaque palette slots")


def main() -> int:
    errors: list[str] = []

    for metal in INGOT_METALS:
        path = INGOT_DIR / f"{metal}.vox"
        if not path.is_file():
            errors.append(f"missing ingot model: {path.relative_to(ROOT)}")
            continue
        try:
            size, voxels, palette = parse_vox(path)
            if size != (7, 4, 2) or len(voxels) != 40:
                raise ValueError(f"expected size (7, 4, 2) with 40 voxels, got {size} with {len(voxels)}")
            check_dual_slot(path, palette, voxels)
        except ValueError as exc:
            errors.append(f"{path.relative_to(ROOT)}: {exc}")

    extra_ingots = sorted(p.name for p in INGOT_DIR.glob("*.vox") if p.stem not in INGOT_METALS)
    if extra_ingots:
        errors.append("unlisted ingot models (add them to the generator and credits): " + ", ".join(extra_ingots))

    if not WOOD.is_file():
        errors.append("missing wood log model: assets/voxygen/voxel/sprite/wood/wood.vox")
    else:
        try:
            size, voxels, palette = parse_vox(WOOD)
            if size != (11, 11, 7) or len(voxels) != 416:
                raise ValueError(f"expected size (11, 11, 7) with 416 voxels, got {size} with {len(voxels)}")
            check_dual_slot(WOOD, palette, voxels)
        except ValueError as exc:
            errors.append(f"{WOOD.relative_to(ROOT)}: {exc}")

    if (GLIDER_DIR / "vroom.vox").exists():
        errors.append("assets/voxygen/voxel/glider/vroom.vox must not exist (noncommercial model)")

    texts = {}
    for path in (HUMANOID, ITEM_IMAGE, ITEM_DROP):
        texts[path] = path.read_text(encoding="utf-8")
        if "vroom" in texts[path].lower():
            errors.append(f"{path.relative_to(ROOT)} still references vroom")

    humanoid, item_image, item_drop = texts[HUMANOID], texts[ITEM_IMAGE], texts[ITEM_DROP]
    if not re.search(r'"common\.items\.debug\.glider"\s*:\s*\(\s*vox_spec:\s*\("glider\.sunset"', humanoid):
        errors.append("humanoid_glider_manifest.ron: debug glider is not mapped to glider.sunset")
    if not re.search(r'Simple\("common\.items\.debug\.glider"\):\s*VoxTrans\(\s*"voxel\.glider\.sunset"', item_image):
        errors.append("item_image_manifest.ron: debug glider image is not mapped to voxel.glider.sunset")
    if not re.search(r'Simple\("common\.items\.debug\.glider"\):\s*"voxel\.glider\.sunset"', item_drop):
        errors.append("item_drop_manifest.ron: debug glider drop is not mapped to voxel.glider.sunset")

    referenced = set(re.findall(r'vox_spec:\s*\("glider\.([a-z0-9_]+)"', humanoid))
    referenced |= set(re.findall(r'"voxel\.glider\.([a-z0-9_]+)"', item_image))
    referenced |= set(re.findall(r'"voxel\.glider\.([a-z0-9_]+)"', item_drop))
    for name in sorted(referenced):
        if not (GLIDER_DIR / f"{name}.vox").is_file():
            errors.append(f"glider manifest references missing model: assets/voxygen/voxel/glider/{name}.vox")

    if errors:
        for error in errors:
            print(f"[FAIL] {error}")
        print(f"Asset file check: {len(errors)} failure(s)")
        return 1
    print(f"Asset file check: 10 ingots, wood log, and {len(referenced)} glider references OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
