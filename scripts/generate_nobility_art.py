"""Generate the noble, guard and prisoner overworld art sets.

Each of the three NPCs gets its own VOX model, its own 512x512 palette texture
and its own animation set with idle, walk and jail_escort_walk clips. No
overworld villager model is reused or recoloured.

Generated files:
  assets/voxygen/voxel/overworld_mobs/<id>.vox
  assets/voxygen/texture/overworld_mobs/<id>.png
  assets/common/overworld_art/animations/<id>.ron
  assets/common/overworld_art/nobility_art.ron

Run from the repository root:
    python scripts/generate_nobility_art.py
"""

from __future__ import annotations

import importlib.util
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
VOXEL = ROOT / "assets" / "voxygen" / "voxel" / "overworld_mobs"
TEXTURE = ROOT / "assets" / "voxygen" / "texture" / "overworld_mobs"
ART = ROOT / "assets" / "common" / "overworld_art"
ANIM = ART / "animations"

_spec = importlib.util.spec_from_file_location(
    "generate_overworld_art", Path(__file__).with_name("generate_overworld_art.py")
)
_goa = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_goa)
Vox = _goa.Vox

PURPLE_DARK = (58, 34, 78)
PURPLE = (96, 58, 128)
PURPLE_LIGHT = (132, 92, 168)
GOLD = (226, 184, 72)
GOLD_DARK = (164, 124, 44)
SKIN = (214, 172, 138)
SKIN_DARK = (162, 118, 88)
HAIR = (78, 66, 58)
STEEL_DARK = (74, 82, 92)
STEEL = (140, 150, 162)
STEEL_LIGHT = (196, 204, 214)
RED = (168, 40, 44)
RED_DARK = (112, 26, 32)
WOOD = (124, 86, 52)
WOOD_DARK = (84, 56, 36)
LEATHER = (94, 66, 44)
IRON = (78, 80, 86)
IRON_LIGHT = (120, 124, 132)
RAG = (118, 108, 92)
RAG_DARK = (76, 68, 58)
RUST = (128, 74, 44)


def S(v):
    return max(1, int(round(v)))


def build_noble():
    """Tall robed lord: gold-trimmed purple robe, fur-collared cloak, circlet
    with red jewel and a gold sceptre."""
    sx, sy, sz = 38, 50, 22
    v = Vox(sx, sy, sz)
    cx, cz = sx // 2, sz // 2
    # Flared robe skirt with gold hem.
    for y in range(2, 24):
        t = (y - 2) / 21.0
        half = S(6.4 - 2.2 * t)
        for x in range(cx - half, cx + half + 1):
            for z in range(cz - half + 1, cz + half):
                col = PURPLE if (x + y + z) % 7 else PURPLE_DARK
                v.put(x, y, z, col)
        if y == 2:
            for x in range(cx - half, cx + half + 1):
                for z in range(cz - half + 1, cz + half):
                    v.put(x, y, z, GOLD)
    # Gold front trim strip down the robe.
    for y in range(3, 24):
        v.put(cx, y, cz + S(3.2 - (y - 2) * 0.05), GOLD if y % 4 else GOLD_DARK)
    # Torso.
    v.box(cx - 4, cx + 5, 24, 34, cz - 3, cz + 4, PURPLE)
    v.box(cx - 2, cx + 3, 27, 33, cz + 4, cz + 5, GOLD)
    # Fur-collared cloak behind and over the shoulders.
    v.box(cx - 5, cx + 6, 20, 35, cz - 5, cz - 3, PURPLE_DARK)
    v.box(cx - 6, cx + 7, 32, 36, cz - 4, cz + 3, (226, 220, 204))
    v.box(cx - 6, cx + 7, 35, 36, cz - 5, cz + 4, (188, 180, 164))
    # Left arm hanging in a wide sleeve.
    v.box(cx - 7, cx - 5, 24, 33, cz - 1, cz + 3, PURPLE)
    v.box(cx - 7, cx - 5, 20, 25, cz - 1, cz + 3, PURPLE_DARK)
    v.put(cx - 6, 20, cz + 2, SKIN)
    # Right arm raised holding the sceptre.
    v.box(cx + 5, cx + 7, 27, 33, cz - 1, cz + 3, PURPLE)
    v.box(cx + 7, cx + 9, 29, 32, cz, cz + 4, PURPLE_LIGHT)
    v.box(cx + 8, cx + 10, 31, 33, cz + 2, cz + 5, SKIN)
    # Gold sceptre with orb and finial.
    for y in range(6, 42):
        v.put(cx + 9, y, cz + 5, GOLD if y % 5 else GOLD_DARK)
        v.put(cx + 10, y, cz + 5, GOLD_DARK)
    v.ellipsoid(cx + 9.5, 42, cz + 5, 2.2, 2.2, 2.2, GOLD)
    v.put(cx + 9, 43, cz + 6, RED)
    # Head: skin, grey beard, dark hair and gold circlet with a jewel.
    v.ellipsoid(cx, 39, cz + 1, 3.6, 3.8, 3.4, SKIN)
    v.ellipsoid(cx, 36, cz + 2, 3.0, 2.2, 2.4, HAIR)
    v.box(cx - 3, cx + 4, 38, 40, cz - 1, cz + 2, HAIR)
    for x in range(cx - 4, cx + 5):
        v.put(x, 42, cz + 2, GOLD)
        v.put(x, 42, cz - 1, GOLD)
    for x in range(cx - 4, cx + 5):
        v.put(x, 43, cz + 1, GOLD)
    v.put(cx, 43, cz + 5, RED)
    v.put(cx, 44, cz + 4, GOLD)
    v.put(cx, 45, cz + 4, GOLD)
    v.put(cx - 1, 39, cz + 4, HAIR)
    v.put(cx + 1, 39, cz + 4, HAIR)
    return v


def build_guard():
    """Town guard: crested steel helmet, breastplate and pauldrons, red tabard,
    a long spear in the right hand and a round shield on the left arm."""
    sx, sy, sz = 36, 50, 22
    v = Vox(sx, sy, sz)
    cx, cz = sx // 2, sz // 2
    # Legs: greaves and dark boots.
    for lx in (cx - 4, cx + 2):
        v.box(lx, lx + 2, 2, 13, cz - 2, cz + 3, STEEL_DARK)
        v.box(lx, lx + 2, 0, 3, cz - 3, cz + 4, LEATHER)
        v.box(lx, lx + 2, 10, 12, cz - 2, cz + 3, STEEL)
    # Red tabard skirt.
    v.box(cx - 4, cx + 4, 12, 19, cz - 3, cz + 4, RED)
    v.box(cx - 1, cx + 2, 12, 19, cz + 4, cz + 5, GOLD)
    # Torso with steel breastplate.
    v.box(cx - 4, cx + 4, 19, 30, cz - 3, cz + 3, STEEL_DARK)
    v.box(cx - 4, cx + 4, 20, 29, cz + 3, cz + 4, STEEL)
    v.box(cx - 2, cx + 2, 23, 28, cz + 4, cz + 5, STEEL_LIGHT)
    v.box(cx - 1, cx + 1, 22, 27, cz + 4, cz + 5, GOLD)
    # Belt and tassets.
    v.box(cx - 5, cx + 5, 18, 20, cz - 4, cz + 4, LEATHER)
    v.put(cx, 19, cz + 5, GOLD)
    # Steel pauldrons.
    for px in (cx - 6, cx + 6):
        v.ellipsoid(px, 29, cz, 2.4, 2.2, 3.0, STEEL)
        v.ellipsoid(px, 30, cz, 1.6, 1.2, 2.0, STEEL_LIGHT)
    # Right arm holds the spear.
    v.box(cx + 4, cx + 6, 20, 29, cz - 1, cz + 3, LEATHER)
    v.box(cx + 6, cx + 8, 23, 28, cz, cz + 4, STEEL_DARK)
    # Spear: long shaft, butt cap, steel head with crossguard.
    for y in range(1, 45):
        v.put(cx + 8, y, cz + 5, WOOD if y % 6 else WOOD_DARK)
    v.box(cx + 8, cx + 9, 0, 2, cz + 5, cz + 6, IRON)
    for x in range(cx + 7, cx + 10):
        v.put(x, 40, cz + 5, IRON_LIGHT)
    v.box(cx + 8, cx + 9, 41, 45, cz + 5, cz + 6, STEEL_LIGHT)
    v.put(cx + 8, 46, cz + 5, STEEL)
    # Left arm with round shield (wood planks, steel rim and boss).
    v.box(cx - 6, cx - 4, 20, 28, cz - 1, cz + 3, LEATHER)
    v.ellipsoid(cx - 7, 22, cz + 3, 1.6, 5.2, 4.6, WOOD)
    for y in range(18, 27):
        if y % 2 == 0:
            v.put(cx - 8, y, cz + 3, WOOD_DARK)
    for dy in (-2, 2):
        v.put(cx - 8, 22 + dy, cz + 3, IRON)
    v.put(cx - 8, 22, cz + 3, IRON_LIGHT)
    # Head, steel helmet with visor slit and red plume.
    v.box(cx - 2, cx + 2, 30, 33, cz - 2, cz + 2, SKIN_DARK)
    v.ellipsoid(cx, 35, cz, 4.0, 4.0, 3.8, STEEL_DARK)
    v.ellipsoid(cx, 36, cz + 1, 3.2, 2.6, 3.2, STEEL)
    v.box(cx - 3, cx + 4, 34, 36, cz + 3, cz + 4, STEEL_DARK)
    v.box(cx - 2, cx + 3, 35, 36, cz + 4, cz + 5, (24, 24, 28))
    v.box(cx - 1, cx + 1, 37, 43, cz - 5, cz + 3, RED)
    v.box(cx - 1, cx + 1, 41, 45, cz - 4, cz, RED_DARK)
    v.put(cx, 38, cz + 3, RED_DARK)
    return v


def build_prisoner():
    """Hunched convict: ragged striped trousers, torn tunic, bare arms, iron
    collar and wrist shackles joined by a chain."""
    sx, sy, sz = 30, 38, 20
    v = Vox(sx, sy, sz)
    cx, cz = sx // 2, sz // 2
    # Stripe pattern for the trousers.
    stripe = (RAG, RAG_DARK)
    for lx in (cx - 4, cx + 2):
        for y in range(1, 11):
            col = stripe[(y // 2) % 2]
            v.box(lx, lx + 2, y, y + 1, cz - 2, cz + 3, col)
        v.box(lx, lx + 2, 0, 1, cz - 2, cz + 4, SKIN_DARK)
    # Tattered tunic torso, shifted forward for a hunched pose.
    v.box(cx - 4, cx + 4, 10, 20, cz - 2, cz + 4, RAG)
    v.box(cx - 3, cx + 1, 11, 15, cz + 4, cz + 5, RAG_DARK)
    v.box(cx + 1, cx + 4, 16, 20, cz + 4, cz + 5, RUST)
    v.box(cx - 4, cx + 4, 10, 11, cz - 2, cz + 4, RAG_DARK)
    # One bare shoulder on the left; short torn sleeve on the right.
    v.ellipsoid(cx - 5, 19, cz + 1, 1.8, 1.8, 2.2, SKIN_DARK)
    v.box(cx + 4, cx + 6, 16, 20, cz, cz + 3, RAG_DARK)
    # Both arms held forward and together, wrists shackled.
    v.box(cx - 6, cx - 4, 14, 19, cz + 1, cz + 5, SKIN_DARK)
    v.box(cx + 4, cx + 6, 14, 19, cz + 1, cz + 5, SKIN_DARK)
    v.box(cx - 5, cx + 5, 13, 16, cz + 4, cz + 7, SKIN_DARK)
    # Iron shackles at both wrists.
    for wx in (cx - 4, cx + 4):
        v.box(wx - 1, wx + 2, 13, 16, cz + 5, cz + 8, IRON)
        v.put(wx, 15, cz + 8, IRON_LIGHT)
    # Chain links between the wrists and hanging down.
    for i in range(4):
        x = cx - 3 + i * 2
        v.put(x, 14 + (i % 2), cz + 8, IRON_LIGHT if i % 2 else IRON)
    for y in range(6, 14):
        v.put(cx, y, cz + 7, IRON if y % 2 else IRON_LIGHT)
    v.put(cx, 5, cz + 7, IRON)
    # Hunched head pushed forward: gaunt face, cropped hair, neck collar.
    v.box(cx - 2, cx + 2, 19, 21, cz + 1, cz + 4, SKIN_DARK)
    v.ellipsoid(cx, 23, cz + 3, 3.2, 3.4, 3.2, SKIN)
    v.box(cx - 3, cx + 4, 25, 27, cz, cz + 4, HAIR)
    v.box(cx - 3, cx + 4, 24, 26, cz - 1, cz + 2, HAIR)
    v.put(cx - 1, 24, cz + 6, (32, 28, 28))
    v.put(cx + 1, 24, cz + 6, (32, 28, 28))
    v.put(cx, 22, cz + 6, RAG_DARK)
    v.box(cx - 3, cx + 4, 19, 21, cz - 1, cz + 1, IRON)
    v.put(cx, 20, cz + 1, IRON_LIGHT)
    return v


def make_texture(kind: str) -> bytes:
    size = 512
    yy, xx = np.mgrid[0:size, 0:size].astype(np.float32) / size
    rng = np.random.default_rng(int.from_bytes(kind.encode()[:4].ljust(4, b"x"), "little"))
    noise = rng.random((size // 16 + 2, size // 16 + 2)).astype(np.float32)
    ys = np.minimum(np.arange(size) // 16, noise.shape[0] - 1)
    xs = np.minimum(np.arange(size) // 16, noise.shape[1] - 1)
    grain = noise[np.ix_(ys, xs)]
    img = np.zeros((size, size, 3), np.float32)
    if kind == "noble_lord":
        base = np.array([104, 64, 138], np.float32)
        img[:] = base * (0.72 + 0.4 * grain)[..., None]
        # Gold damask diamonds.
        d = np.abs((xx * 8) % 1 - 0.5) + np.abs((yy * 8) % 1 - 0.5)
        damask = (d < 0.28).astype(np.float32)
        img = img * (1 - 0.5 * damask[..., None]) + np.array([220, 180, 76], np.float32) * 0.5 * damask[..., None]
        # Cream fur band at the top and gold hem at the bottom.
        img[:34] = np.array([226, 220, 204], np.float32) * (0.82 + 0.28 * grain[:34, :, None])
        img[-22:] = np.array([216, 174, 66], np.float32) * (0.78 + 0.3 * grain[-22:, :, None])
        img[60:64] = np.array([70, 36, 92], np.float32)
    elif kind == "guard_spearman":
        base = np.array([132, 144, 158], np.float32)
        img[:] = base * (0.68 + 0.46 * grain)[..., None]
        # Riveted scale rows.
        scales = (np.sin(xx * 26 * np.pi) * np.sin(yy * 26 * np.pi) > 0.2).astype(np.float32)
        img = img * (0.82 + 0.2 * scales[..., None])
        img[:40] = np.array([160, 38, 42], np.float32) * (0.76 + 0.34 * grain[:40, :, None])
        img[40:46] = np.array([72, 80, 90], np.float32)
        img[-30:] = np.array([88, 62, 42], np.float32) * (0.76 + 0.34 * grain[-30:, :, None])
        rivets = ((np.abs((xx * 12) % 1 - 0.5) < 0.06) & (np.abs((yy * 12) % 1 - 0.5) < 0.06)).astype(np.float32)
        img = img * (1 - 0.5 * rivets[..., None]) + np.array([204, 212, 222], np.float32) * 0.5 * rivets[..., None]
    else:
        base = np.array([116, 106, 90], np.float32)
        img[:] = base * (0.64 + 0.5 * grain)[..., None]
        # Burlap weave and prison stripes.
        weave = 0.5 + 0.5 * np.sin(xx * 62 * np.pi) * np.sin(yy * 62 * np.pi)
        img *= (0.86 + 0.2 * weave[..., None])
        stripes = ((np.floor(yy * 14) % 2) == 0).astype(np.float32)
        img = img * (1 - 0.35 * stripes[..., None]) + np.array([70, 62, 52], np.float32) * 0.35 * stripes[..., None]
        stain = ((xx - 0.3) ** 2 + (yy - 0.6) ** 2 < 0.01).astype(np.float32)
        img = img * (1 - 0.5 * stain[..., None]) + np.array([128, 74, 44], np.float32) * 0.5 * stain[..., None]
        # Iron chain band strips.
        for band in (0.08, 0.92):
            m = (np.abs(yy - band) < 0.025).astype(np.float32)
            img = img * (1 - m[..., None]) + np.array([86, 88, 94], np.float32) * m[..., None]
    img = np.clip(img, 0, 255).astype(np.uint8)
    from io import BytesIO

    buf = BytesIO()
    Image.fromarray(img, "RGB").save(buf, format="PNG", optimize=True)
    return buf.getvalue()


def key(time, bone, offset, rotation):
    return (time, bone, offset, rotation)


def animation_ron(entry_id: str, clips: dict) -> str:
    lines = [
        f"// Generated noble-life animation set for: {entry_id}",
        "(",
        f'    family: "{entry_id}",',
        '    archetype: "humanoid",',
        "    clips: [",
    ]
    for clip, (duration, looped, keys) in clips.items():
        lines += [
            "        (",
            f'            clip: "{clip}",',
            f"            duration: {duration},",
            f"            looped: {'true' if looped else 'false'},",
            "            keyframes: [",
        ]
        for t, bone, offset, rotation in keys:
            lines += [
                "                (",
                f"                    time: {t},",
                f'                    bone: "{bone}",',
                f"                    offset: ({offset[0]}, {offset[1]}, {offset[2]}),",
                f"                    rotation: ({rotation[0]}, {rotation[1]}, {rotation[2]}),",
                "                    scale: (1.0, 1.0, 1.0),",
                "                ),",
            ]
        lines += ["            ],", "        ),"]
    lines += ["    ],", ")", ""]
    return "\n".join(lines)


def clips_for(entry_id: str) -> dict:
    torso = "torso"
    if entry_id == "noble_lord":
        return {
            "idle": (3.2, True, [
                key(0.0, torso, (0.0, 0.0, 0.0), (0.0, 0.0, 0.0)),
                key(0.8, "head", (0.0, 0.0, 0.0), (2.0, 0.0, -6.0)),
                key(1.6, torso, (0.0, 0.02, 0.0), (0.0, 0.0, 1.5)),
                key(2.4, "head", (0.0, 0.0, 0.0), (-1.5, 0.0, 5.0)),
                key(3.2, torso, (0.0, 0.0, 0.0), (0.0, 0.0, 0.0)),
            ]),
            "walk": (1.3, True, [
                key(0.0, torso, (0.0, 0.0, -0.22), (0.0, 0.0, -8.0)),
                key(0.325, "leg_l", (0.18, 0.0, 0.0), (0.0, 0.0, 18.0)),
                key(0.65, torso, (0.0, 0.0, 0.22), (1.0, 0.0, 8.0)),
                key(0.975, "leg_r", (-0.18, 0.0, 0.0), (0.0, 0.0, -18.0)),
                key(1.3, torso, (0.0, 0.0, -0.22), (0.0, 0.0, -8.0)),
            ]),
            "jail_escort_walk": (1.5, True, [
                key(0.0, torso, (0.0, 0.06, 0.0), (4.0, 0.0, 0.0)),
                key(0.375, "arm_r", (0.0, 0.04, 0.0), (-12.0, 0.0, 6.0)),
                key(0.75, torso, (0.0, 0.0, 0.2), (0.0, 0.0, 4.0)),
                key(1.125, "head", (0.0, 0.0, 0.0), (10.0, 0.0, -8.0)),
                key(1.5, torso, (0.0, 0.06, 0.0), (4.0, 0.0, 0.0)),
            ]),
        }
    if entry_id == "guard_spearman":
        return {
            "idle": (2.0, True, [
                key(0.0, torso, (0.0, 0.0, 0.0), (0.0, 0.0, 0.0)),
                key(0.5, "arm_r", (0.0, 0.01, 0.0), (0.0, 0.0, 2.0)),
                key(1.0, "head", (0.0, 0.0, 0.0), (0.0, 8.0, 0.0)),
                key(1.5, "arm_r", (0.0, 0.0, 0.0), (0.0, 0.0, -2.0)),
                key(2.0, torso, (0.0, 0.0, 0.0), (0.0, 0.0, 0.0)),
            ]),
            "walk": (0.9, True, [
                key(0.0, torso, (0.0, 0.02, -0.3), (2.0, 0.0, -14.0)),
                key(0.225, "leg_l", (0.24, 0.0, 0.0), (0.0, 0.0, 24.0)),
                key(0.45, torso, (0.0, 0.0, 0.3), (0.0, 0.0, 14.0)),
                key(0.675, "leg_r", (-0.24, 0.0, 0.0), (0.0, 0.0, -24.0)),
                key(0.9, torso, (0.0, 0.02, -0.3), (2.0, 0.0, -14.0)),
            ]),
            "jail_escort_walk": (1.15, True, [
                key(0.0, torso, (0.18, 0.0, 0.0), (0.0, 0.0, 10.0)),
                key(0.2875, "arm_l", (0.2, 0.05, 0.0), (0.0, 14.0, 0.0)),
                key(0.575, torso, (0.26, 0.0, 0.12), (3.0, 0.0, -4.0)),
                key(0.8625, "arm_r", (0.0, 0.0, 0.18), (-14.0, 0.0, 0.0)),
                key(1.15, torso, (0.18, 0.0, 0.0), (0.0, 0.0, 10.0)),
            ]),
        }
    return {
        "idle": (2.6, True, [
            key(0.0, torso, (0.0, -0.1, 0.08), (14.0, 0.0, 0.0)),
            key(0.65, "torso", (0.0, -0.08, 0.08), (16.0, 0.0, 2.0)),
            key(1.3, "head", (0.0, -0.04, 0.0), (22.0, 0.0, -4.0)),
            key(1.95, "torso", (0.0, -0.12, 0.08), (12.0, 0.0, -1.5)),
            key(2.6, torso, (0.0, -0.1, 0.08), (14.0, 0.0, 0.0)),
        ]),
        "walk": (1.6, True, [
            key(0.0, torso, (0.0, -0.16, -0.2), (20.0, 0.0, -10.0)),
            key(0.4, "leg_r", (0.15, 0.0, 0.05), (0.0, 0.0, 14.0)),
            key(0.8, torso, (0.0, -0.14, 0.18), (18.0, 0.0, 9.0)),
            key(1.2, "leg_l", (-0.15, 0.0, 0.05), (0.0, 0.0, -14.0)),
            key(1.6, torso, (0.0, -0.16, -0.2), (20.0, 0.0, -10.0)),
        ]),
        "jail_escort_walk": (1.75, True, [
            key(0.0, torso, (0.0, -0.12, 0.12), (24.0, 0.0, 0.0)),
            key(0.4375, "arm_l", (0.04, -0.02, 0.28), (36.0, 0.0, 0.0)),
            key(0.875, "arm_r", (-0.04, -0.02, 0.28), (36.0, 0.0, 0.0)),
            key(1.3125, "head", (0.0, -0.14, 0.02), (30.0, 0.0, 6.0)),
            key(1.75, torso, (0.0, -0.12, 0.12), (24.0, 0.0, 0.0)),
        ]),
    }


def main():
    VOXEL.mkdir(parents=True, exist_ok=True)
    TEXTURE.mkdir(parents=True, exist_ok=True)
    ANIM.mkdir(parents=True, exist_ok=True)
    entries = [
        ("noble_lord", "Noble Lord", "noble", "nobility/noble", build_noble),
        ("guard_spearman", "Guard Spearman", "guard", "nobility/guard", build_guard),
        ("prisoner_convict", "Prisoner Convict", "prisoner", "nobility/prisoner", build_prisoner),
    ]
    manifest = [
        "// Noble, guard and prisoner overworld art manifest (3 unique model sets).",
        "// Generated by scripts/generate_nobility_art.py.",
        "(",
        "    mobs: [",
    ]
    for entry_id, name, body, group, builder in entries:
        model = builder()
        model_rel = f"assets/voxygen/voxel/overworld_mobs/{entry_id}.vox"
        tex_rel = f"assets/voxygen/texture/overworld_mobs/{entry_id}.png"
        anim_rel = f"assets/common/overworld_art/animations/{entry_id}.ron"
        model.save(ROOT / model_rel)
        (ROOT / tex_rel).write_bytes(make_texture(entry_id))
        (ROOT / anim_rel).write_text(
            animation_ron(entry_id, clips_for(entry_id)), encoding="utf-8", newline="\n"
        )
        manifest += [
            "        (",
            f'            id: "{entry_id}",',
            f'            name: "{name}",',
            f'            body: "{body}",',
            f'            group: "{group}",',
            '            archetype: "humanoid",',
            f'            model: "{model_rel}",',
            f'            texture: "{tex_rel}",',
            f'            animation: "{anim_rel}",',
            '            sound_family: "giant",',
            "        ),",
        ]
        print(f"wrote {entry_id}: {model.size} voxels={len(model.voxels)}")
    manifest += ["    ],", ")", ""]
    (ART / "nobility_art.ron").write_text("\n".join(manifest), encoding="utf-8", newline="\n")
    print("wrote assets/common/overworld_art/nobility_art.ron")


if __name__ == "__main__":
    main()
