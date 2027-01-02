#!/usr/bin/env python3
"""Give every overworld block its own top, bottom and side texture.

The 75 original overworld blocks reused one texture for several face
directions. This script draws missing faces in the same procedural style as
the overworld block library, for each affected existing block, and updates the
catalog and the overworld library material table.

Run after the audit lists the missing faces:
    python scripts/generate_overworld_unique_faces.py
"""

from __future__ import annotations

import hashlib
import math
import random
import re
import sys
from collections import defaultdict
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import generate_overworld_block_library as glb  # noqa: E402

CATALOG = ROOT / "assets/common/overworld_library/blocks.ron"
TEX_OUT = ROOT / "assets/voxygen/texture/overworld_library"
MANIFEST = TEX_OUT / "manifest.ron"
OVERWORLD_TEX = ROOT / "assets/voxygen/texture/overworld"
SIZE = glb.SIZE


def texture_file(spec: str) -> Path:
    rel = spec[len("voxygen."):].replace(".", "/") if spec.startswith("voxygen.") else spec.replace(".", "/")
    base = ROOT / "assets/voxygen" / rel
    for ext in (".png", ".jpg"):
        candidate = base.with_suffix(ext)
        if candidate.is_file():
            return candidate
    raise FileNotFoundError(base)


def clamp(v: float) -> int:
    return max(0, min(255, int(round(v))))


def base_colour(path: Path) -> tuple[int, int, int]:
    img = Image.open(path).convert("RGB")
    px = list(img.getdata())
    n = len(px)
    return (
        sum(p[0] for p in px) // n,
        sum(p[1] for p in px) // n,
        sum(p[2] for p in px) // n,
    )


def faces_for(bid: str) -> tuple[str, str, str]:
    if bid.startswith("log_"):
        return "log_end", "log_end", "log_side"
    if bid.startswith("planks_"):
        return "plank", "plank", "plank"
    if bid.startswith("leaves_"):
        return "leaves", "leaves", "leaves"
    if bid.startswith("ore_") or bid.startswith("gem_"):
        return "stone", "stone", "stone"
    if bid.startswith("metal_"):
        return "metal", "metal", "metal"
    if bid.startswith("wool_"):
        return "wool", "wool", "wool"
    if bid in ("thatch", "straw", "hay", "wattle"):
        return "thatch", "thatch", "thatch"
    if bid in ("roof_tiles", "roof_ridge"):
        return "roof", "roof", "roof"
    if bid in ("bricks", "stone_bricks", "cobble", "stone_mossy"):
        return "brick", "brick", "brick"
    if bid in ("snow", "snow_packed"):
        return "snow", "snow", "snow"
    if bid == "ice":
        return "ice", "ice", "ice"
    if bid in ("sand", "sand_desert"):
        return "sand", "sand", "sand"
    if bid in ("grass", "moss", "crop_soil", "farmland"):
        return "moss", "soil", "soil"
    if bid in ("dirt", "coarse_dirt", "mud", "clay", "path", "gravel", "water_edge"):
        return "soil", "soil", "soil"
    if bid == "glass":
        return "glass", "glass", "glass"
    if bid == "cloth":
        return "cloth", "cloth", "cloth"
    if bid == "glowing_mushroom":
        return "mushroom", "mushroom", "mushroom"
    if bid == "plaster":
        return "plaster", "plaster", "plaster"
    return "stone", "stone", "stone"


def make_face(bid: str, face: str, style: str, base: tuple[int, int, int]):
    rng = random.Random(int(hashlib.sha256(f"unique-face:{bid}:{face}".encode()).hexdigest()[:16], 16))
    params = {
        "cell": rng.choice([4, 5, 6, 7, 8]),
        "rows": rng.choice([5, 6, 7, 8, 9]),
        "offx": rng.randrange(0, 64),
        "offy": rng.randrange(0, 64),
        "phase": rng.random() * math.tau,
        "amp": 0.8 + rng.random() * 0.55,
        "stage": 0,
    }
    face_mul = {"top": 1.05, "bottom": 0.84, "side": 1.0}[face]
    rough_base = glb.style_rough(style)
    albedo = Image.new("RGB", (SIZE, SIZE))
    normal = Image.new("RGB", (SIZE, SIZE))
    rough = Image.new("RGB", (SIZE, SIZE))
    ap, np_, rp = albedo.load(), normal.load(), rough.load()
    height = [[0.0] * SIZE for _ in range(SIZE)]
    hue = hashlib.sha256(f"unique-face-hue:{bid}:{face}".encode()).digest()
    for y in range(SIZE):
        for x in range(SIZE):
            n1 = rng.random()
            n2 = rng.random()
            h, light = glb.pattern(style, x, y, params, n1, n2)
            height[y][x] = h
            grain = (n1 - 0.5) * 24.0
            shade = 1.0 + light * 0.55 + grain / 255.0
            r = base[0] * face_mul * shade + (hue[0] - 128) * 0.035
            g = base[1] * face_mul * shade + (hue[1] - 128) * 0.035
            b = base[2] * face_mul * shade + (hue[2] - 128) * 0.035
            ap[x, y] = (clamp(r), clamp(g), clamp(b))
            rv = clamp((rough_base + (n2 - 0.5) * 0.22 - light * 0.2) * 255)
            rp[x, y] = (rv, rv, rv)
    for y in range(SIZE):
        for x in range(SIZE):
            hl = height[y][(x - 1) % SIZE]
            hr = height[y][(x + 1) % SIZE]
            hu = height[(y - 1) % SIZE][x]
            hd = height[(y + 1) % SIZE][x]
            dx = (hr - hl) * 5.0
            dy = (hd - hu) * 5.0
            nx, ny, nz = -dx, -dy, 1.0
            length = math.sqrt(nx * nx + ny * ny + nz * nz)
            nx, ny, nz = nx / length, ny / length, nz / length
            np_[x, y] = (
                clamp((nx * 0.5 + 0.5) * 255),
                clamp((ny * 0.5 + 0.5) * 255),
                clamp((nz * 0.5 + 0.5) * 255),
            )
    return albedo, normal, rough


def parse_blocks(text: str):
    blocks = text.split("        (\n")[1:]
    parsed = []
    for raw in blocks:
        bid = re.search(r'\bid: "([^"]+)"', raw).group(1)
        if "existing: true" not in raw:
            continue
        m = re.search(r'textures: \(\s*top: "([^"]+)",\s*bottom: "([^"]+)",\s*side: "([^"]+)"', raw)
        parsed.append((bid, raw, m.group(1), m.group(2), m.group(3)))
    return parsed


def main() -> int:
    text = CATALOG.read_text(encoding="utf-8")
    blocks = parse_blocks(text)
    uses = defaultdict(list)
    affected = set()
    for bid, raw, top, bottom, side in blocks:
        for face, spec in zip(("top", "bottom", "side"), (top, bottom, side)):
            uses[spec].append((bid, face))
        if len({top, bottom, side}) < 3:
            affected.add(bid)
    for spec, users in uses.items():
        blocks_using = {bid for bid, _ in users}
        if len(blocks_using) > 1:
            affected.update(blocks_using)
    # A block whose shared path was only with an affected block still needs
    # checking unless all its paths are distinct and no path remains shared.
    # Regenerate every block touched by a repeated face or a shared texture.
    for bid, raw, top, bottom, side in blocks:
        if len(uses[bottom]) > 1 and any(b in affected for b, _ in uses[bottom]):
            affected.add(bid)
        if len(uses[top]) > 1 and any(b in affected for b, _ in uses[top]):
            affected.add(bid)
        if len(uses[side]) > 1 and any(b in affected for b, _ in uses[side]):
            affected.add(bid)
    print(f"existing blocks: {len(blocks)}, missing or shared faces: {len(affected)}")

    manifest = MANIFEST.read_text(encoding="utf-8")
    layer_count = len(re.findall(r"OverworldLayer\(", manifest))
    new_layers = []
    replacement_rows = {}
    catalog_repls = []
    idx = layer_count
    for bid, raw, top, bottom, side in blocks:
        if bid not in affected:
            continue
        base = base_colour(texture_file(top))
        styles = faces_for(bid)
        specs = {}
        for face, style in zip(("top", "bottom", "side"), styles):
            layer_id = f"{bid}_unique_{face}_v0"
            albedo, normal, rough = make_face(bid, face, style, base)
            prefix = f"{bid}_unique_{face}_v0"
            albedo.save(TEX_OUT / f"{prefix}_albedo.png")
            normal.save(TEX_OUT / f"{prefix}_normal.png")
            rough.save(TEX_OUT / f"{prefix}_roughness.png")
            new_layers.append(
                "        OverworldLayer("
                f'id: "{layer_id}", '
                f'albedo: "voxygen.texture.overworld_library.{prefix}_albedo", '
                f'normal: "voxygen.texture.overworld_library.{prefix}_normal", '
                f'roughness: "voxygen.texture.overworld_library.{prefix}_roughness"'
                "),"
            )
            specs[face] = f"voxygen.texture.overworld_library.{prefix}_albedo"
        catalog_repls.append((raw, specs))
        replacement_rows[bid] = (idx, idx + 1, idx + 2)
        idx += 3

    # Update the catalog texture block for each affected existing block.
    for raw, specs in catalog_repls:
        old = re.search(r'textures: \(\s*top: "[^"]+",\s*bottom: "[^"]+",\s*side: "[^"]+"', raw)
        assert old
        new_block = (
            "textures: (\n"
            f'                top: "{specs["top"]}",\n'
            f'                bottom: "{specs["bottom"]}",\n'
            f'                side: "{specs["side"]}"'
        )
        text = text.replace(raw, raw.replace(old.group(0), new_block, 1), 1)
    CATALOG.write_text(text, encoding="utf-8", newline="\n")

    # Append the new layers to the overworld library material table.
    marker = "\n    ],\n    block_types: ["
    assert marker in manifest
    manifest = manifest.replace(marker, "\n" + "\n".join(new_layers) + marker, 1)
    manifest = re.sub(
        r"    rows: \d+,",
        f"    rows: {(layer_count + len(new_layers) + 63) // 64},",
        manifest,
        count=1,
    )
    for bid, (top_i, bottom_i, side_i) in replacement_rows.items():
        pattern = re.compile(
            r'(OverworldBlockType\(id: "' + re.escape(bid) + r'",[^\n]*?top: )(-?\d+)(, bottom: )(-?\d+)(, side: )(-?\d+)(,)'
        )
        manifest, n = pattern.subn(
            lambda m: f"{m.group(1)}{top_i}{m.group(3)}{bottom_i}{m.group(5)}{side_i}{m.group(7)}",
            manifest,
            count=1,
        )
        assert n == 1, f"manifest block type row missing for {bid}"
    MANIFEST.write_text(manifest, encoding="utf-8", newline="\n")
    print(f"wrote {len(affected) * 3} faces and {len(new_layers)} manifest layers")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
