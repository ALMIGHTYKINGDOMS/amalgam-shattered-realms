"""Generate the Hearthwake Reach building block set and its PBR art.

Writes:
  assets/common/realm_content/hearthwake_reach_buildings.ron
  assets/voxygen/texture/realms/hearthwake_reach/buildings/*.png

Every building block has its own top, side and bottom textures, each with its
own albedo, normal and roughness map. Blocks are grouped by building level
(1..=5) and building role (wall, floor, roof, ridge, beam, pillar, door,
window, stain, trim, foundation).

Usage: python scripts/generate_realm_building_blocks.py
"""

from __future__ import annotations

import hashlib
import json
import math
import random
import re
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
CONTENT = ROOT / "assets" / "common" / "realm_content"
HEARTHWAKE_BLOCKS = CONTENT / "hearthwake_reach_blocks.ron"
OUT_RON = CONTENT / "hearthwake_reach_buildings.ron"
OUT_TEX = ROOT / "assets" / "voxygen" / "texture" / "realms" / "hearthwake_reach" / "buildings"

SIZE = 32
TEX_PREFIX = "voxygen.texture.realms.hearthwake_reach.buildings"

# Level materials: (level name, wall colour, roof colour, floor colour, trim colour)
LEVELS = [
    ("L1 Thatch and Timber", (128, 96, 62), (142, 138, 82), (150, 124, 88), (104, 74, 44)),
    ("L2 Oak and Kelp", (144, 108, 68), (118, 132, 76), (164, 132, 92), (114, 82, 48)),
    ("L3 Coast Stone and Clay", (132, 118, 98), (156, 98, 72), (140, 126, 108), (120, 100, 78)),
    ("L4 Hearth Brick and Copper", (156, 88, 64), (178, 112, 68), (152, 104, 80), (140, 88, 56)),
    ("L5 Sea-Glass and Basalt", (82, 90, 96), (72, 146, 142), (104, 108, 110), (64, 70, 74)),
]

ROLES = [
    ("wall", "Wall", "wall"),
    ("wall_alt", "Wall Alternate", "wall_alt"),
    ("wall_civic", "Civic Wall", "wall_civic"),
    ("floor", "Floor", "floor"),
    ("floor_alt", "Floor Alternate", "floor_alt"),
    ("floor_civic", "Civic Floor", "floor_civic"),
    ("roof", "Roof Tiles", "roof"),
    ("roof_alt", "Roof Alternate", "roof_alt"),
    ("ridge", "Roof Ridge", "ridge"),
    ("beam", "Beam", "beam"),
    ("pillar", "Pillar", "pillar"),
    ("door", "Door Frame", "door"),
    ("window", "Window Frame", "window"),
    ("stain", "Stained Stone", "stain"),
    ("trim", "Trim", "trim"),
    ("foundation", "Foundation", "foundation"),
]

FACES = ["top", "side", "bottom"]
MAPS = ["albedo", "normal", "roughness"]


def clamp(v: float) -> int:
    return max(0, min(255, int(v)))


def hash_seed(text: str) -> int:
    return int.from_bytes(hashlib.sha256(text.encode()).digest()[:8], "big")


def existing_colors() -> set[tuple[int, int, int]]:
    if not HEARTHWAKE_BLOCKS.exists():
        return set()
    text = HEARTHWAKE_BLOCKS.read_text()
    return {(int(a), int(b), int(c)) for a, b, c in re.findall(r"color:\s*\((\d+),\s*(\d+),\s*(\d+)\)", text)}


def unique_color(used: set[tuple[int, int, int]], base, seed: int):
    h = hashlib.sha256(f"hw_building:{seed}".encode()).digest()
    color = tuple(clamp(base[i] + (h[i] - 128) // 10) for i in range(3))
    step = 0
    while color in used:
        step += 1
        color = tuple(clamp(color[i] + ((step * (i + 2)) % 7) - 3) for i in range(3))
        if step > 2000:
            raise RuntimeError("no unique building block colour")
    used.add(color)
    return color


def base_color(level: int, role: str):
    _, wall, roof, floor, trim = LEVELS[level - 1]
    if role in ("wall", "wall_alt", "wall_civic", "pillar", "stain"):
        c = wall
        if role == "wall_alt":
            c = tuple(clamp(v * 1.06 + 6) for v in c)
        elif role == "wall_civic":
            c = tuple(clamp(v * 0.9 + 12) for v in c)
        elif role == "stain":
            c = tuple(clamp(v * 0.78 + 4) for v in c)
        return c
    if role in ("roof", "roof_alt", "ridge"):
        c = roof
        if role == "roof_alt":
            c = tuple(clamp(v * 0.92) for v in c)
        elif role == "ridge":
            c = tuple(clamp(v * 0.8) for v in c)
        return c
    if role in ("floor", "floor_alt", "floor_civic", "foundation"):
        c = floor if role != "foundation" else trim
        if role == "floor_alt":
            c = tuple(clamp(v * 0.92) for v in c)
        elif role == "floor_civic":
            c = tuple(clamp(v * 1.08 + 4) for v in c)
        return c
    return trim


def draw_maps(block_id: str, role: str, level: int, face: str, rgb, rng: random.Random):
    size = SIZE
    height = [[0.0] * size for _ in range(size)]
    albedo = Image.new("RGB", (size, size))
    normal = Image.new("RGB", (size, size))
    rough = Image.new("RGB", (size, size))
    apx, npx, rpx = albedo.load(), normal.load(), rough.load()
    face_shift = {"top": 0.0, "side": 0.08, "bottom": -0.06}[face]
    for y in range(size):
        for x in range(size):
            n1 = rng.random()
            n2 = rng.random()
            if role in ("wall", "wall_alt", "wall_civic", "stain"):
                if level <= 2:
                    # Timber planks with a beam every eight rows.
                    seam = 1.0 if y % 8 == 0 or (x + (y // 8) * 5) % 16 == 0 else 0.0
                    grain = 0.5 + 0.5 * math.sin(x * 0.7 + y * 0.13)
                    h = 0.55 + grain * 0.18 - seam * 0.4 + (n1 - 0.5) * 0.1
                    light = grain * 0.12 - seam * 0.32
                else:
                    # Stone or brick courses; level 5 adds sea-glass bands.
                    course = y // 8
                    mortar = 1.0 if y % 8 == 0 or (x + (course % 2) * 8) % 16 == 0 else 0.0
                    h = 0.65 - mortar * 0.45 + (n1 - 0.5) * 0.14
                    light = -mortar * 0.34
                    if level == 5 and (y % 16 in (6, 7)):
                        h += 0.15
                        light += 0.16
            elif role in ("floor", "floor_alt", "floor_civic", "foundation"):
                if level <= 2:
                    band = 0.5 + 0.5 * math.sin(y * 0.85)
                    h = 0.42 + band * 0.22 + (n1 - 0.5) * 0.1
                    light = band * 0.16 - 0.08
                else:
                    tile = ((x // 16) + (y // 16)) % 2
                    seam = 1.0 if x % 16 == 0 or y % 16 == 0 else 0.0
                    h = 0.62 - seam * 0.45 + tile * 0.1 + (n1 - 0.5) * 0.1
                    light = tile * 0.14 - seam * 0.26
                    if role == "floor_civic":
                        h += 0.12
                        light += 0.1
            elif role in ("roof", "roof_alt", "ridge"):
                if level == 1:
                    # Thatch rows: long straw strokes.
                    straw = 0.5 + 0.5 * math.sin(x * 1.7 + y * 0.22)
                    band = 1.0 if y % 8 == 0 else 0.0
                    h = 0.36 + straw * 0.32 - band * 0.26 + (n1 - 0.5) * 0.15
                    light = straw * 0.14 - band * 0.24
                else:
                    # Shingles / slates / copper plates.
                    sh = 0.5 + 0.5 * math.sin((x / 8.0) * math.pi) * (1.0 - (y % 8) / 11.0)
                    seam = 1.0 if y % 8 == 0 else 0.0
                    h = 0.35 + sh * 0.45 - seam * 0.3 + (n1 - 0.5) * 0.08
                    light = sh * 0.2 - seam * 0.24
                    if level >= 4:
                        light += 0.05 * math.sin((x + y) * 0.3)
                if role == "ridge":
                    h += 0.22
                    light += 0.12
            elif role in ("beam", "pillar", "trim", "door", "window"):
                grain = 0.5 + 0.5 * math.sin(y * 0.55 + x * 0.14)
                plank = 1.0 if x % 8 == 0 else 0.0
                h = 0.48 + grain * 0.26 - plank * 0.3 + (n1 - 0.5) * 0.08
                light = grain * 0.14 - plank * 0.22
                if role == "window":
                    glass = 1.0 if (x % 12 in (3, 4, 5, 6, 7, 8)) and (y % 12 in (3, 4, 5, 6, 7, 8)) else 0.0
                    h = 0.7 if glass else 0.35 + grain * 0.2
                    light = 0.22 if glass else -0.08
                elif role == "door":
                    seam = 1.0 if y % 10 == 0 else 0.0
                    h -= seam * 0.25
                    light -= seam * 0.2
            else:
                h = 0.5 + (n1 - 0.5) * 0.2
                light = (n1 - 0.5) * 0.14
            if face == "top" and role in ("roof", "roof_alt"):
                light += 0.08
            if face == "bottom":
                light -= 0.12
            height[y][x] = h
            grain = (n1 - 0.5) * 26.0
            shade = 1.0 + light + grain / 255.0 + face_shift
            if role == "window" and level == 5:
                # Sea-glass sheen on the top tier.
                shade += 0.12 * math.sin((x + y) * 0.4)
            if role == "stain":
                vein = max(0.0, math.sin((x - y) * 0.35 + n1 * 2.0) - 0.35)
                shade -= vein * 0.12
            apx[x, y] = (
                clamp(rgb[0] * shade),
                clamp(rgb[1] * shade),
                clamp(rgb[2] * shade),
            )
            r = 190 + (n2 - 0.5) * 80
            if role in ("roof", "roof_alt", "ridge"):
                r -= 30 if level == 1 else 10
            if role in ("window",) and level >= 4:
                r -= 70
            if role in ("floor", "floor_civic") and level >= 3:
                r -= 45
            rpx[x, y] = (clamp(r), clamp(r), clamp(r))
    for y in range(size):
        for x in range(size):
            hl = height[y][(x - 1) % size]
            hr = height[y][(x + 1) % size]
            hu = height[(y - 1) % size][x]
            hd = height[(y + 1) % size][x]
            dx = (hr - hl) * 5.5
            dy = (hd - hu) * 5.5
            nx, ny, nz = -dx, -dy, 1.0
            inv = 1.0 / math.sqrt(nx * nx + ny * ny + nz * nz)
            npx[x, y] = (
                clamp((nx * inv * 0.5 + 0.5) * 255),
                clamp((ny * inv * 0.5 + 0.5) * 255),
                clamp((nz * inv * 0.5 + 0.5) * 255),
            )
    return albedo, normal, rough


def main():
    used = existing_colors()
    OUT_TEX.mkdir(parents=True, exist_ok=True)
    # Remove only our own stale files so other realm art stays untouched.
    for stale in OUT_TEX.glob("hw_bld_*.png"):
        stale.unlink()
    blocks = []
    for level, (level_name, *_rgb) in enumerate(LEVELS, start=1):
        for role, role_name, role_slug in ROLES:
            bid = f"hw_bld_l{level}_{role_slug}"
            name = f"Hearthwake {level_name} {role_name}"
            color = unique_color(used, base_color(level, role), f"{level}:{role}")
            textures = {}
            for face in FACES:
                face_rgb = color
                if face == "top" and role in ("wall", "wall_alt", "wall_civic", "stain", "foundation"):
                    face_rgb = tuple(clamp(v * 0.94 + 6) for v in color)
                elif face == "bottom":
                    face_rgb = tuple(clamp(v * 0.82) for v in color)
                elif face == "side" and role.startswith("roof"):
                    face_rgb = tuple(clamp(v * 1.04 + 4) for v in color)
                rng = random.Random(hash_seed(f"{bid}:{face}"))
                albedo, normal, rough = draw_maps(bid, role, level, face, face_rgb, rng)
                paths = {}
                for map_name, img in zip(MAPS, (albedo, normal, rough)):
                    filename = f"{bid}_{face}_{map_name}.png"
                    img.save(OUT_TEX / filename, format="PNG", optimize=True)
                    paths[map_name] = f"{TEX_PREFIX}.{bid}_{face}_{map_name}"
                textures[face] = paths
            blocks.append(
                {
                    "id": bid,
                    "name": name,
                    "role": role,
                    "level": level,
                    "color": color,
                    "textures": textures,
                }
            )

    lines = [
        "// Generated by scripts/generate_realm_building_blocks.py. Do not edit by hand.",
        "(",
        '    realm_id: "hearthwake_reach",',
        '    realm_name: "Hearthwake Reach",',
        "    blocks: [",
    ]
    for b in blocks:
        lines += [
            "        (",
            f'            id: {json.dumps(b["id"])},',
            f'            name: {json.dumps(b["name"])},',
            f'            role: {json.dumps(b["role"])},',
            f'            level: {b["level"]},',
            f'            color: ({b["color"][0]}, {b["color"][1]}, {b["color"][2]}),',
            "            textures: (",
        ]
        for face in FACES:
            lines.append(f"                {face}: (")
            for map_name in MAPS:
                lines.append(
                    f'                    {map_name}: {json.dumps(b["textures"][face][map_name])},'
                )
            lines.append("                ),")
        lines += ["            ),", "        ),"]
    lines += ["    ],", ")", ""]
    OUT_RON.write_bytes("\n".join(lines).encode())
    print(f"wrote {len(blocks)} building blocks and {len(blocks) * len(FACES) * len(MAPS)} textures")


if __name__ == "__main__":
    main()
