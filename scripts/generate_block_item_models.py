"""Generate small, original MagicaVoxel icons for Amalgam building blocks."""

from __future__ import annotations

import itertools
import random
import struct
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "assets" / "voxygen" / "voxel" / "item" / "blocks"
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


if __name__ == "__main__":
    main()
