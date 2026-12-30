#!/usr/bin/env python3
"""Generate commercial-safe replacements for Amalgam's noncommercial assets.

On 2026-12-30 the asset audit listed three CC-BY-NC-SA 4.0 model assets by
Supa and horblegorble (a mineral ingot set, a wood log recolour, and the
"Vroom" debug glider). Noncommercial licenses block any paid release, so this
script replaces the ingots and the wood log with assets that allow commercial
use. The debug glider moved to an existing documented glider model, so its
model file was deleted instead.

Outputs:
  assets/voxygen/voxel/item/mineral/ingot/*.vox  (10 new original ingot models,
      CC0-1.0; small 7x4x2 beveled bar shapes with per-metal palettes)
  assets/voxygen/voxel/sprite/wood/wood.vox  (recolour of the Veloren
      hardwood.vox model, which uses the project's default GPL-3.0-or-later
      license; shape unchanged, palette remapped to an oak-brown ramp)

Both outputs write each used palette colour to slots N-1 and N so readers that
treat the 1-based voxel colour index either way show the same colour. Used
colour indexes are even numbers so the two slots never collide.

Run: python scripts/generate_commercial_safe_assets.py
"""

from __future__ import annotations

import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
INGOT_DIR = ROOT / "assets/voxygen/voxel/item/mineral/ingot"
WOOD_SOURCE = ROOT / "assets/voxygen/voxel/sprite/wood/hardwood.vox"
WOOD_TARGET = ROOT / "assets/voxygen/voxel/sprite/wood/wood.vox"
VOX_HEADER = b"VOX " + struct.pack("<I", 150)

# highlight, light, base, dark
INGOT_PALETTES = {
    "bloodsteel": ("f0a0a0", "d87878", "9c3c3c", "5c1e1e"),
    "bronze": ("f2cc90", "e0b070", "b07830", "6e4a1c"),
    "cobalt": ("b8c8ff", "8ea8ff", "4e66d8", "2c3a86"),
    "copper": ("ffc89a", "f0a878", "c8703c", "7e4420"),
    "gold": ("fff2b0", "ffe27a", "e0b23c", "9a7420"),
    "iron": ("f0f0f0", "d8d8d8", "9a9a9a", "5a5a5a"),
    "orichalcum": ("b0f8e0", "7ce8c8", "2cb890", "167058"),
    "silver": ("ffffff", "f5f7fa", "c9d0d8", "8a939e"),
    "steel": ("e8eef4", "cfd6de", "8e98a4", "545c66"),
    "tin": ("f6f4ec", "e6e4dc", "b8b4a6", "7c786c"),
}
INGOT_COLOR_INDEXES = (10, 12, 14, 16)  # highlight, light, base, dark
WOOD_RAMP = ("2a1a0e", "3d2715", "56381f", "7a512c", "a06a3c", "c88f55", "e3b377")


def hex_to_rgb(value: str) -> tuple[int, int, int]:
    return tuple(int(value[i : i + 2], 16) for i in (0, 2, 4))  # type: ignore[return-value]


def iter_chunks(data: bytes, start: int, end: int):
    pos = start
    while pos + 12 <= end:
        chunk_id = data[pos : pos + 4]
        content_len, children_len = struct.unpack_from("<II", data, pos + 4)
        yield chunk_id, data[pos + 12 : pos + 12 + content_len], pos + 12 + content_len, children_len
        pos += 12 + content_len + children_len


def read_vox(path: Path):
    """Read SIZE, XYZI voxels, and the raw RGBA palette from a simple .vox file."""
    data = path.read_bytes()
    if data[:4] != b"VOX ":
        raise SystemExit(f"{path}: not a MagicaVoxel file")
    size = None
    voxels: list[tuple[int, int, int, int]] = []
    palette = b""
    for chunk_id, content, children_start, children_len in iter_chunks(data, 8, len(data)):
        if chunk_id != b"MAIN":
            continue
        for sub_id, sub_content, _, _ in iter_chunks(data, children_start, children_start + children_len):
            if sub_id == b"SIZE":
                size = struct.unpack("<III", sub_content)
            elif sub_id == b"XYZI":
                count = struct.unpack_from("<I", sub_content, 0)[0]
                voxels = [
                    tuple(sub_content[4 + i * 4 : 8 + i * 4])  # type: ignore[misc]
                    for i in range(count)
                ]
            elif sub_id == b"RGBA":
                palette = sub_content
    if size is None or not voxels or len(palette) < 1024:
        raise SystemExit(f"{path}: missing SIZE, XYZI, or RGBA chunk")
    return size, voxels, palette


def make_palette(colors: dict[int, tuple[int, int, int]]) -> bytes:
    out = bytearray(1024)
    for index, (red, green, blue) in colors.items():
        for slot in (index - 1, index):
            out[slot * 4 : slot * 4 + 4] = bytes((red, green, blue, 255))
    return bytes(out)


def write_vox(path: Path, size: tuple[int, int, int], voxels, colors: dict[int, tuple[int, int, int]]) -> None:
    size_chunk = b"SIZE" + struct.pack("<II", 12, 0) + struct.pack("<III", *size)
    body = bytearray(struct.pack("<I", len(voxels)))
    for x, y, z, color in voxels:
        body += bytes((x, y, z, color))
    xyzi_chunk = b"XYZI" + struct.pack("<II", len(body), 0) + bytes(body)
    rgba_chunk = b"RGBA" + struct.pack("<II", 1024, 0) + make_palette(colors)
    children = size_chunk + xyzi_chunk + rgba_chunk
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(VOX_HEADER + b"MAIN" + struct.pack("<II", 0, len(children)) + children)


def ingot_voxels() -> list[tuple[int, int, int, int]]:
    """A 7x4x2 beveled bar: 24 bottom voxels and 16 top voxels (40 total)."""
    highlight, light, base, dark = INGOT_COLOR_INDEXES
    voxels: list[tuple[int, int, int, int]] = []
    for x in range(7):
        for y in range(4):
            if x in (0, 6) and y in (0, 3):
                continue
            voxels.append((x, y, 0, dark if x == 0 else base))
    for x in range(1, 6):
        for y in range(4):
            if x in (1, 5) and y in (0, 3):
                continue
            voxels.append((x, y, 1, highlight if 2 <= x <= 4 and 1 <= y <= 2 else light))
    return voxels


def write_ingots() -> None:
    voxels = ingot_voxels()
    for metal, shades in sorted(INGOT_PALETTES.items()):
        colors = {index: hex_to_rgb(shade) for index, shade in zip(INGOT_COLOR_INDEXES, shades)}
        path = INGOT_DIR / f"{metal}.vox"
        write_vox(path, (7, 4, 2), voxels, colors)
        print(f"wrote {path.relative_to(ROOT)} ({len(voxels)} voxels)")


def write_wood() -> None:
    size, voxels, palette = read_vox(WOOD_SOURCE)
    used = sorted({color for *_, color in voxels})
    # Read the straight palette slot (the convention used by the source files).
    luminance = {
        color: 0.2126 * palette[color * 4] + 0.7152 * palette[color * 4 + 1] + 0.0722 * palette[color * 4 + 2]
        for color in used
    }
    ordered = sorted(used, key=lambda color: luminance[color])  # dark to light
    if len(ordered) > len(WOOD_RAMP):
        raise SystemExit("hardwood.vox uses more colours than the wood ramp has")
    if len(ordered) == 1:
        picks = [WOOD_RAMP[-1]]
    else:
        last = len(WOOD_RAMP) - 1
        picks = [WOOD_RAMP[round(i * last / (len(ordered) - 1))] for i in range(len(ordered))]
    remap: dict[int, int] = {}
    colors: dict[int, tuple[int, int, int]] = {}
    for position, old_color in enumerate(ordered):
        new_index = 10 + position * 2
        remap[old_color] = new_index
        colors[new_index] = hex_to_rgb(picks[position])
    new_voxels = [(x, y, z, remap[color]) for x, y, z, color in voxels]
    write_vox(WOOD_TARGET, size, new_voxels, colors)
    print(f"wrote {WOOD_TARGET.relative_to(ROOT)} ({len(new_voxels)} voxels, {len(colors)} colours)")


def main() -> int:
    write_ingots()
    write_wood()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
