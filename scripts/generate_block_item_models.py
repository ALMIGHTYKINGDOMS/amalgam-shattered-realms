"""Generate small, original MagicaVoxel icons for Amalgam building blocks."""

from __future__ import annotations

import itertools
import random
import struct
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "assets" / "voxygen" / "voxel" / "item" / "blocks"
STATION_OUTPUT = ROOT / "assets" / "voxygen" / "voxel" / "sprite" / "crafting_station"
SIZE = 16
VARIANTS = (-12, -6, 0, 6, 12)


def chunk(name: bytes, content: bytes = b"", children: bytes = b"") -> bytes:
    return name + struct.pack("<II", len(content), len(children)) + content + children


def palette_for(
    base: tuple[int, int, int], extra: tuple[int, int, int] | None = None
) -> list[tuple[int, int, int, int]]:
    colors = [(0, 0, 0, 0)]
    for color_base in (base, extra):
        if color_base is None:
            continue
        for dr, dg, db in itertools.product(VARIANTS, repeat=3):
            colors.append(
                tuple(
                    max(0, min(255, color_base[i] + delta))
                    for i, delta in enumerate((dr, dg, db))
                )
                + (255,)
            )
    return colors[:256]


def nearest_palette_index(rgb: tuple[int, int, int], palette: list[tuple[int, int, int, int]]) -> int:
    return min(
        range(1, len(palette)),
        key=lambda index: sum((palette[index][axis] - rgb[axis]) ** 2 for axis in range(3)),
    )


def generate(
    name: str,
    base: tuple[int, int, int],
    mode: str,
    extra: tuple[int, int, int] | None = None,
) -> None:
    rng = random.Random(name)
    palette = palette_for(base, extra)
    voxels = bytearray()
    for z in range(SIZE):
        for y in range(SIZE):
            for x in range(SIZE):
                rgb = list(base)
                grain = rng.randint(-10, 10)
                if mode == "grass" and z >= SIZE - 3:
                    rgb = [66, 105, 53]
                    grain = rng.randint(-9, 9)
                elif mode == "wood":
                    seam = x % 4 == 0 if y in (0, SIZE - 1) else y % 4 == 0
                    grain = rng.randint(-8, 8) - (12 if seam else 0)
                    if x in (3, 12) and y in (3, 12) and z in (4, 11):
                        grain -= 9
                elif mode == "stone" and (x + y * 3 + z * 5) % 37 == 0:
                    grain -= 10
                elif mode == "sand" and rng.random() < 0.025:
                    grain += 9
                rgb = tuple(max(0, min(255, channel + grain)) for channel in rgb)
                index = nearest_palette_index(rgb, palette)
                voxels.extend((x, y, z, index))

    size_chunk = chunk(b"SIZE", struct.pack("<iii", SIZE, SIZE, SIZE))
    xyzi_chunk = chunk(b"XYZI", struct.pack("<I", SIZE**3) + bytes(voxels))
    rgba_chunk = chunk(b"RGBA", b"".join(bytes(color) for color in palette))
    children = size_chunk + xyzi_chunk + rgba_chunk
    main = chunk(b"MAIN", children=children)
    (OUTPUT / f"{name}.vox").write_bytes(b"VOX " + struct.pack("<I", 150) + main)


def generate_seamforge_station() -> None:
    """Write the Seamforge world sprite: stone plinth, iron forge body with a
    glowing ember firebox, anvil top, gold/teal seam inlays, and a chimney with
    ember glow at the vent. Palette indices 9-11 are Fire and 12-13 are Glowy in
    sprite_manifest.ron."""
    size = (12, 12, 16)
    # (name, rgb, palette index)
    palette_entries = [
        ("stone_dark", (58, 60, 70), 1),
        ("stone", (78, 82, 94), 2),
        ("stone_light", (100, 104, 116), 3),
        ("iron_dark", (42, 45, 55), 4),
        ("iron", (60, 64, 76), 5),
        ("iron_light", (82, 86, 100), 6),
        ("gold", (228, 170, 60), 7),
        ("gold_dark", (170, 120, 36), 8),
        ("ember_dark", (150, 65, 20), 9),
        ("ember", (236, 120, 32), 10),
        ("ember_hot", (255, 196, 70), 11),
        ("teal", (38, 150, 146), 12),
        ("teal_light", (70, 196, 186), 13),
        ("soot", (28, 28, 36), 14),
    ]
    palette = [(0, 0, 0, 0)]
    index = {}
    for name, rgb, idx in palette_entries:
        palette.append(rgb + (255,))
        index[name] = idx
    assert len(palette) == max(index.values()) + 1

    rng = random.Random("seamforge_station")
    voxels: dict[tuple[int, int, int], int] = {}

    def put(x: int, y: int, z: int, key: str) -> None:
        if 0 <= x < size[0] and 0 <= y < size[1] and 0 <= z < size[2]:
            voxels[(x, y, z)] = index[key]

    def fill(x0: int, x1: int, y0: int, y1: int, z0: int, z1: int, key: str) -> None:
        for z in range(z0, z1):
            for y in range(y0, y1):
                for x in range(x0, x1):
                    put(x, y, z, key)

    # Stone plinth with an iron rim.
    fill(1, 11, 1, 11, 0, 2, "stone")
    fill(1, 11, 1, 2, 0, 2, "stone_dark")
    fill(1, 11, 10, 11, 0, 2, "stone_dark")
    fill(1, 2, 1, 11, 0, 2, "stone_dark")
    fill(10, 11, 1, 11, 0, 2, "stone_dark")
    for cx, cy in ((1, 1), (10, 1), (1, 10), (10, 10)):
        put(cx, cy, 1, "iron_light")

    # Iron forge body.
    fill(3, 9, 3, 9, 2, 8, "iron")
    fill(3, 9, 3, 9, 2, 3, "iron_dark")
    fill(3, 9, 8, 9, 2, 8, "iron_dark")
    fill(3, 4, 3, 9, 2, 8, "iron_dark")
    fill(8, 9, 3, 9, 2, 8, "iron_dark")

    # Firebox opening on the front face, with an ember glow and soot frame.
    fill(4, 9, 3, 4, 2, 6, "soot")
    fill(5, 9, 3, 4, 2, 5, "ember_dark")
    fill(6, 9, 3, 4, 2, 4, "ember")
    fill(6, 8, 3, 4, 3, 4, "ember_hot")
    put(5, 3, 5, "ember")
    put(8, 3, 5, "ember")
    fill(4, 5, 3, 4, 2, 6, "soot")
    fill(8, 9, 3, 4, 2, 6, "soot")
    fill(4, 9, 3, 4, 5, 6, "soot")

    # Gold seam inlay and teal side channels.
    fill(4, 9, 3, 4, 6, 7, "gold")
    put(3, 3, 3, "teal")
    put(3, 3, 4, "teal_light")
    put(3, 3, 5, "teal")
    put(3, 3, 6, "teal_light")
    put(3, 3, 7, "teal")
    put(8, 3, 3, "teal")
    put(8, 3, 4, "teal_light")
    put(8, 3, 5, "teal")
    put(8, 3, 6, "teal_light")
    put(8, 3, 7, "teal")

    # Anvil top with a horn and a bright working face.
    fill(2, 10, 3, 9, 8, 9, "iron_dark")
    fill(2, 10, 4, 9, 9, 10, "iron")
    fill(3, 9, 4, 8, 10, 11, "iron_light")
    fill(0, 2, 5, 7, 9, 11, "iron")
    put(0, 5, 10, "iron_light")
    put(1, 5, 10, "iron_light")
    fill(4, 9, 8, 9, 9, 10, "gold_dark")

    # Chimney at the back, with a glowing vent and ember slot.
    fill(8, 12, 8, 12, 7, 16, "stone")
    fill(8, 12, 8, 9, 7, 16, "stone")
    fill(8, 9, 8, 12, 7, 16, "stone_light")
    fill(11, 12, 8, 12, 7, 16, "stone_dark")
    fill(8, 12, 11, 12, 7, 16, "stone_dark")
    fill(9, 11, 9, 11, 14, 16, "ember_dark")
    fill(9, 11, 9, 11, 15, 16, "ember_hot")
    put(9, 8, 11, "ember")
    put(10, 8, 11, "ember_hot")
    put(10, 8, 12, "ember")
    put(9, 8, 12, "ember_dark")
    fill(9, 12, 9, 12, 15, 16, "soot")
    fill(8, 12, 8, 10, 15, 16, "stone_dark")

    voxel_bytes = bytearray()
    for (x, y, z), idx in sorted(voxels.items()):
        voxel_bytes.extend((x, y, z, idx))

    size_chunk = chunk(b"SIZE", struct.pack("<iii", *size))
    count = len(voxel_bytes) // 4
    xyzi_chunk = chunk(b"XYZI", struct.pack("<I", count) + bytes(voxel_bytes))
    rgba_chunk = chunk(b"RGBA", b"".join(bytes(color) for color in palette))
    children = size_chunk + xyzi_chunk + rgba_chunk
    main = chunk(b"MAIN", children=children)
    STATION_OUTPUT.mkdir(parents=True, exist_ok=True)
    (STATION_OUTPUT / "seamforge.vox").write_bytes(
        b"VOX " + struct.pack("<I", 150) + main
    )


def main() -> None:
    OUTPUT.mkdir(parents=True, exist_ok=True)
    for name, base, mode, extra in (
        ("earth", (92, 65, 44), "earth", None),
        ("grass", (92, 65, 44), "grass", (66, 105, 53)),
        ("sand", (191, 165, 110), "sand", None),
        ("stone", (106, 110, 117), "stone", None),
        ("wood", (126, 84, 52), "wood", None),
    ):
        generate(name, base, mode, extra)
    generate_seamforge_station()


if __name__ == "__main__":
    main()
