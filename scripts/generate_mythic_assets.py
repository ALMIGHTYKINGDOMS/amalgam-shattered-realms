"""Generate the finished AAA art and audio set for the mythic overworld.

Run from the repository root:
    python scripts/generate_mythic_assets.py

Every mythic creature gets:
- an own VOX model (details differ per creature, none borrowed)
- an own 512x512 palette texture
- an own animation set with idle, move, attack, hit, death and phase-change
- an own synthesized 3D sound family with idle, roar, wingbeat/footfall,
  attack, hurt, death and phase-change clips

Lair and arena props get own VOX models and textures. The dragon lair gets a
wind and bone-rattle ambience loop. Each secret boss gets its own theme sting.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import generate_overworld_art as oa  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
VOXEL = ROOT / "assets" / "voxygen" / "voxel" / "overworld_mobs"
TEXTURE = ROOT / "assets" / "voxygen" / "texture" / "overworld_mobs"
ANIM = ROOT / "assets" / "common" / "overworld_art" / "animations"
AUDIO = ROOT / "assets" / "voxygen" / "audio" / "sfx" / "overworld_mobs"
AMBIENCE = ROOT / "assets" / "voxygen" / "audio" / "ambience"
ART = ROOT / "assets" / "common" / "overworld_art"
ENTITY_BOSS = ROOT / "assets" / "common" / "entity" / "bosses"
RATE = 22050

# id -> (archetype, winged, sound family)
CREATURES = {
    "griffin": ("bird_large", True, "griffin"),
    "swamp_hydra": ("quadruped_low", False, "hydra"),
    "ember_phoenix": ("bird_large", True, "phoenix"),
    "meridian_leviathan": ("biped_large", False, "leviathan"),
    "ancient_titan": ("biped_large", False, "titan"),
    "wyrm": ("bird_large", True, "wyrm"),
    "drake": ("quadruped_low", False, "dragon"),
    "elder_dragon": ("bird_large", True, "elder_dragon"),
    "bridge_troll": ("biped_large", False, "troll"),
    "ashen_colossus": ("biped_large", False, "ashen_colossus"),
    "starfall_herald": ("biped_large", False, "starfall_herald"),
}


def pal(base, light, dark, accent, glow):
    return {
        "base": oa.vary(base, "base", 14),
        "light": oa.vary(light, "light", 12),
        "dark": oa.vary(dark, "dark", 10),
        "accent": oa.vary(accent, "accent", 14),
        "glow": oa.vary(glow, "glow", 20),
        "belly": oa.vary(oa.mix(light, (240, 228, 206), 0.55), "belly", 8),
        "tusk": oa.vary((236, 226, 198), "tusk", 8),
        "dark2": oa.vary((32, 28, 28), "dark2", 8),
    }


PALETTES = {
    "griffin": pal((196, 170, 118), (238, 220, 176), (108, 88, 60), (214, 156, 66), (255, 214, 92)),
    "swamp_hydra": pal((74, 118, 66), (136, 172, 92), (38, 62, 42), (150, 68, 120), (190, 255, 96)),
    "ember_phoenix": pal((196, 74, 32), (250, 166, 54), (92, 30, 24), (255, 214, 96), (255, 244, 170)),
    "meridian_leviathan": pal((42, 92, 112), (104, 164, 182), (18, 42, 62), (88, 220, 214), (168, 255, 238)),
    "ancient_titan": pal((116, 104, 92), (172, 158, 136), (62, 54, 48), (198, 142, 62), (255, 196, 84)),
    "wyrm": pal((156, 174, 196), (222, 234, 246), (74, 92, 118), (104, 190, 232), (204, 246, 255)),
    "drake": pal((148, 66, 46), (206, 112, 60), (68, 32, 28), (238, 160, 54), (255, 214, 98)),
    "elder_dragon": pal((92, 58, 52), (154, 108, 82), (42, 28, 28), (204, 78, 46), (255, 182, 72)),
    "bridge_troll": pal((112, 118, 102), (160, 166, 146), (56, 62, 52), (138, 102, 72), (236, 168, 66)),
    "ashen_colossus": pal((74, 66, 64), (122, 108, 100), (32, 28, 28), (228, 86, 34), (255, 148, 46)),
    "starfall_herald": pal((62, 72, 126), (120, 138, 206), (26, 32, 66), (190, 206, 255), (188, 232, 255)),
}


def box(v, x0, x1, y0, y1, z0, z1, col):
    v.box(x0, x1, y0, y1, z0, z1, col)


def wings(v, cx, y, cz, span, pal_, sweep=0.35):
    for side in (-1, 1):
        z0 = cz + side * 4
        z1 = cz + side * span
        lo, hi = min(z0, z1), max(z0, z1)
        # Wing arm bone.
        v.limb((cx - 4, y + 4, z0), (cx - 8, y + 10, z1), 2.2, 0.9, pal_["dark"])
        # Membrane with finger ribs and scalloped trailing edge.
        for i in range(4):
            for t in range(12):
                f = t / 11.0
                zz = int(lo + (hi - lo) * f)
                xa = cx - 2 - int(4 * f) - i * 2
                xb = xa - int(8 - 5 * f) + i
                yy = y + 4 + int(6 * f) - i
                for x in range(xa, max(xa + 1, xb)):
                    for dy in range(-1, 2):
                        v.put(x, yy + dy, zz, pal_["base"] if i % 2 else pal_["dark"])
        box(v, cx - 5, cx + 3, y + 3, y + 7, lo, hi, pal_["dark"])


def tail_chain(v, cx, y, cz, length, pal_, step=-4, thick=3, droop=0):
    px, py = cx, y
    for i in range(length):
        nx, ny = px + step, py - (droop if i > length // 2 else 0)
        v.limb((px, py, cz), (nx, ny, cz), thick - i * 0.15, thick - (i + 1) * 0.15, pal_["base"] if i % 2 else pal_["dark"])
        px, py = nx, ny
    # Tail blade.
    box(v, px - 6, px, py - 2, py + 3, cz - 2, cz + 3, pal_["accent"])


def build_griffin(p):
    v = oa.Vox(74, 60, 76)
    cx, cy, cz = 38, 30, 38
    # Lion rear body and chest.
    v.ellipsoid(cx - 6, cy, cz, 17, 10, 11, oa.fur_shader(p, "griffin"))
    v.ellipsoid(cx + 8, cy + 2, cz, 11, 10, 10, oa.fur_shader(p, "griffin-chest"))
    v.ellipsoid(cx + 2, cy - 4, cz, 14, 5, 8, p["belly"])
    # Four legs with feathered forelegs and talons.
    for lx, fore in ((cx - 12, False), (cx + 8, True)):
        for side in (-7, 7):
            v.limb((lx, cy - 6, cz + side), (lx + (2 if fore else 0), 4, cz + side), 3.2, 1.6, p["base"] if fore else p["dark"])
            box(v, lx - 2, lx + 5, 0, 4, cz + side - 3, cz + side + 4, p["accent"])
            for t in (-1, 1):
                box(v, lx + 4, lx + 9, 0, 2, cz + side + t * 2, cz + side + t * 2 + 1, p["tusk"])
    # Lion tail tuft.
    tail_chain(v, cx - 22, cy + 2, cz, 6, p, step=-3, thick=2.4, droop=1)
    # Eagle neck and head.
    v.limb((cx + 12, cy + 5, cz), (cx + 22, cy + 17, cz), 5.5, 4.0, p["light"])
    v.ellipsoid(cx + 24, cy + 20, cz, 7, 6.2, 6.4, oa.fur_shader(p, "griffin-head"))
    # Hooked beak and brow.
    box(v, cx + 29, cx + 37, cy + 17, cy + 22, cz - 2, cz + 2, p["accent"])
    box(v, cx + 33, cx + 37, cy + 15, cy + 18, cz - 1, cz + 1, p["glow"])
    for side in (-4, 4):
        box(v, cx + 25, cx + 27, cy + 23, cy + 25, cz + side - 1, cz + side + 2, p["glow"])
        # Ear tufts / crest feathers.
        v.limb((cx + 20, cy + 25, cz + side), (cx + 14, cy + 31, cz + side * 2), 1.4, 0.5, p["dark"])
    # Feathered wings, much larger than any common roc.
    wings(v, cx, cy + 4, cz, 32, p)
    # Chest feathers.
    for i in range(7):
        box(v, cx + 6 + i, cx + 8 + i, cy - 8 + i // 2, cy - 5 + i // 2, cz - 6 + i, cz + 7 - i, p["accent"])
    return v


def build_hydra(p):
    v = oa.Vox(88, 64, 74)
    cx, cy, cz = 36, 22, 37
    # Heavy swamp body.
    v.ellipsoid(cx, cy, cz, 20, 10, 12, oa.fur_shader(p, "hydra"))
    v.ellipsoid(cx + 6, cy - 3, cz, 16, 6, 9, p["belly"])
    # Four splayed legs with webbed feet.
    for lx in (cx - 11, cx + 10):
        for side in (-9, 9):
            v.limb((lx, cy - 5, cz + side), (lx + (3 if lx > cx else -2), 3, cz + side * 1.5), 3.8, 2.2, p["dark"])
            box(v, lx - 2, lx + 7, 0, 3, cz + side * 1.5 - 4, cz + side * 1.5 + 4, p["accent"])
    # Tail drags behind in the mud.
    tail_chain(v, cx - 18, cy, cz, 9, p, step=-3, thick=3.4, droop=1)
    # Three long necks, each with a horned head and jaw.
    necks = [(-12, 1.0), (0, 1.12), (12, 0.94)]
    for idx, (dz, sc) in enumerate(necks):
        nx = cx + 13
        ny = cy + 6
        hx = cx + 20 + idx * 2
        hy = cy + 26 + idx * 3
        hz = cz + dz
        v.limb((nx, ny, cz + dz // 2), ((nx + hx) // 2, (ny + hy) // 2 + 2, hz), 4.6 * sc, 3.1 * sc, p["base"])
        v.limb(((nx + hx) // 2, (ny + hy) // 2 + 2, hz), (hx, hy, hz), 3.1 * sc, 2.5 * sc, p["dark"])
        v.ellipsoid(hx + 3, hy + 1, hz, 6 * sc, 4.4 * sc, 4.2 * sc, p["base"])
        # Open jaw and fangs.
        box(v, hx + 7, hx + 14, hy - 2, hy + 1, hz - 2, hz + 2, p["dark"])
        box(v, hx + 7, hx + 12, hy - 5, hy - 2, hz - 2, hz + 2, p["accent"])
        for t in (-1, 1):
            box(v, hx + 9, hx + 11, hy - 4, hy - 1, hz + t * 2, hz + t * 2 + 1, p["tusk"])
            box(v, hx + 4, hx + 6, hy + 2, hy + 4, hz + t * 3 - 1, hz + t * 3 + 1, p["glow"])
            v.limb((hx, hy + 3, hz + t * 3), (hx - 5, hy + 9, hz + t * 5), 1.6, 0.5, p["tusk"])
        # Neck spines.
        for s in range(4):
            box(v, nx + 2 + s * 3, nx + 4 + s * 3, ny + 4 + s * 4, ny + 7 + s * 4, hz - 1, hz + 1, p["accent"])
    # Swamp fungus patches.
    for i in range(8):
        x = cx - 14 + (i * 5) % 28
        v.put(x, cy + 9, cz + ((i * 7) % 18) - 9, p["glow"])
    return v


def build_phoenix(p):
    v = oa.Vox(78, 68, 72)
    cx, cy, cz = 36, 34, 36
    # Slim fiery body.
    v.ellipsoid(cx, cy, cz, 14, 8, 7, oa.fur_shader(p, "phoenix"))
    v.ellipsoid(cx + 4, cy - 3, cz, 10, 4, 5, p["belly"])
    # Long neck and head with swept crest.
    v.limb((cx + 8, cy + 4, cz), (cx + 18, cy + 17, cz), 4.2, 2.8, p["base"])
    v.ellipsoid(cx + 20, cy + 20, cz, 5, 4.4, 4.4, p["light"])
    box(v, cx + 24, cx + 31, cy + 18, cy + 21, cz - 2, cz + 2, p["accent"])
    for i in range(5):
        v.limb((cx + 17 - i, cy + 23, cz), (cx + 11 - i * 2, cy + 30 + i, cz), 1.4, 0.5, p["glow"])
    for side in (-3, 3):
        box(v, cx + 21, cx + 23, cy + 21, cy + 23, cz + side - 1, cz + side + 2, p["glow"])
    # Huge flame wings with feather fingers.
    wings(v, cx, cy + 3, cz, 32, p, sweep=0.5)
    # Long streaming tail feathers.
    for i in range(7):
        dz = (i - 3) * 2
        v.limb((cx - 12, cy + 2, cz + dz // 2), (cx - 34 - abs(dz), cy - 4 + abs(dz) // 2, cz + dz * 2), 2.0, 0.5, p["accent"] if i % 2 else p["glow"])
    # Talons.
    for side in (-5, 5):
        v.limb((cx + 1, cy - 6, cz + side), (cx + 2, 3, cz + side), 2.2, 1.4, p["dark"])
        for t in (-2, 0, 2):
            box(v, cx + 2, cx + 7, 0, 2, cz + side + t, cz + side + t + 1, p["glow"])
    return v


def build_leviathan(p):
    v = oa.Vox(96, 60, 64)
    cx, cy, cz = 46, 22, 32
    # Long serpentine body in an S curve.
    pts = [(cx + 26, cy + 4), (cx + 14, cy + 10), (cx, cy + 12), (cx - 14, cy + 6), (cx - 24, cy - 2), (cx - 34, cy - 8), (cx - 44, cy - 4)]
    for i in range(len(pts) - 1):
        v.limb((pts[i][0], pts[i][1], cz), (pts[i + 1][0], pts[i + 1][1], cz), 10 - i * 1.1, 9 - (i + 1) * 1.1, p["base"] if i % 2 else p["dark"])
    # Armoured back plates and belly bands.
    for i in range(20):
        x = cx - 36 + i * 3
        yb = cy + 12 - abs(i - 10) * 0.6
        box(v, x, x + 2, yb + 4, yb + 10, cz - 3, cz + 3, p["accent"])
        box(v, x, x + 2, yb - 8, yb - 4, cz - 6, cz + 6, p["belly"])
    # Finned head with open maw and whiskers.
    hx, hy = cx + 38, cy + 8
    v.ellipsoid(hx, hy, cz, 10, 7, 8, p["light"])
    box(v, hx + 6, hx + 18, hy - 5, hy + 2, cz - 5, cz + 5, p["dark"])
    box(v, hx + 6, hx + 12, hy - 8, hy - 4, cz - 5, cz + 5, p["accent"])
    for side in (-7, 7):
        box(v, hx + 1, hx + 3, hy + 2, hy + 4, cz + side - 2, cz + side + 2, p["glow"])
        v.limb((hx - 2, hy + 4, cz + side), (hx - 20, hy + 10, cz + side * 2), 1.8, 0.5, p["tusk"])
        # Side fins.
        for f in range(5):
            v.limb((hx - 8, hy - 2, cz + side), (hx - 16 - f * 2, hy - 12 - f * 2, cz + side * 3), 1.4, 0.5, p["accent"])
    # Dorsal fin sail.
    for i in range(7):
        v.limb((cx - 12 + i * 4, cy + 18, cz), (cx - 16 + i * 4, cy + 30, cz), 2.0, 0.6, p["accent"] if i % 2 else p["glow"])
    # Pectoral fins.
    for side in (-1, 1):
        v.limb((cx + 10, cy - 4, cz + side * 8), (cx - 2, cy - 12, cz + side * 22), 3.0, 0.8, p["dark"])
    return v


def build_titan(p):
    v = oa.Vox(66, 100, 62)
    cx, cz = 33, 31
    # Colossal legs and slab feet.
    for side in (-9, 9):
        v.ellipsoid(cx, 30, cz + side, 11, 20, 10, oa.fur_shader(p, "titan-leg"))
        box(v, cx - 8, cx + 14, 0, 8, cz + side - 10, cz + side + 10, p["dark"])
        box(v, cx - 4, cx + 10, 8, 14, cz + side - 7, cz + side + 7, p["accent"])
    # Massive torso with stone plates.
    v.ellipsoid(cx, 66, cz, 22, 24, 16, oa.fur_shader(p, "titan-torso"))
    for i in range(5):
        box(v, cx - 16 + i, cx + 16 - i, 54 + i * 6, 63 + i * 6, cz - 17, cz - 12 + i, p["light"])
        box(v, cx - 16 + i, cx + 16 - i, 54 + i * 6, 63 + i * 6, cz + 12 - i, cz + 17, p["dark"])
    v.ellipsoid(cx, 62, cz, 14, 12, 6, p["glow"])
    # Shoulders and huge arms.
    for side in (-1, 1):
        v.ellipsoid(cx, 82, cz + side * 19, 12, 11, 11, p["dark"])
        v.limb((cx, 80, cz + side * 22), (cx + 5, 54, cz + side * 27), 7.5, 6.0, p["base"])
        v.limb((cx + 5, 54, cz + side * 27), (cx + 7, 32, cz + side * 24), 6.0, 5.0, p["dark"])
        box(v, cx + 1, cx + 15, 24, 34, cz + side * 24 - 6, cz + side * 24 + 6, p["accent"])
    # Low brutal head sunk between shoulders.
    v.ellipsoid(cx + 2, 89, cz, 8, 7, 8, p["light"])
    box(v, cx + 6, cx + 12, 86, 90, cz - 5, cz + 5, p["dark"])
    for side in (-4, 4):
        box(v, cx + 3, cx + 5, 90, 92, cz + side - 1, cz + side + 2, p["glow"])
    # Broken crown shards and glowing core veins.
    for i in range(5):
        v.limb((cx - 5 + i * 2, 93, cz), (cx - 7 + i * 2, 99 - i % 2 * 2, cz), 1.4, 0.5, p["accent"])
    for i in range(8):
        v.put(cx + 8 + i * 2, 50 + i * 5, cz + (i % 3 - 1) * 5, p["glow"])
    return v


def build_wyrm(p):
    v = oa.Vox(82, 74, 84)
    cx, cy, cz = 40, 36, 42
    # Long wyvern body with four walking legs and a second wing pair.
    v.ellipsoid(cx, cy, cz, 18, 10, 10, oa.fur_shader(p, "wyrm"))
    v.ellipsoid(cx + 4, cy - 4, cz, 14, 4, 6, p["belly"])
    # Long neck and narrow head with frost horns.
    v.limb((cx + 13, cy + 4, cz), (cx + 25, cy + 16, cz), 4.8, 3.3, p["base"])
    v.ellipsoid(cx + 28, cy + 18, cz, 7, 5.2, 5.0, p["light"])
    box(v, cx + 33, cx + 43, cy + 16, cy + 20, cz - 3, cz + 3, p["dark"])
    for side in (-3, 3):
        v.limb((cx + 26, cy + 21, cz + side), (cx + 18, cy + 30, cz + side * 2), 2.0, 0.5, p["tusk"])
        box(v, cx + 29, cx + 31, cy + 19, cy + 21, cz + side - 1, cz + side + 2, p["glow"])
    # Long tail with icy blade.
    tail_chain(v, cx - 16, cy, cz, 10, p, step=-3, thick=3.2, droop=0)
    # Legs.
    for lx in (cx - 10, cx + 9):
        for side in (-7, 7):
            v.limb((lx, cy - 5, cz + side), (lx + 2, 3, cz + side * 1.5), 3.0, 1.8, p["dark"])
            box(v, lx, lx + 7, 0, 3, cz + side * 1.5 - 3, cz + side * 1.5 + 3, p["accent"])
    # Main wings and smaller second wings.
    wings(v, cx, cy + 4, cz, 34, p, sweep=0.55)
    wings(v, cx - 10, cy + 1, cz, 20, p, sweep=0.35)
    # Frost spines down the back.
    for i in range(10):
        v.limb((cx - 14 + i * 3, cy + 9, cz), (cx - 16 + i * 3, cy + 15 + (i % 2) * 2, cz), 1.5, 0.4, p["glow"])
    return v


def build_drake(p):
    v = oa.Vox(78, 56, 54)
    cx, cy, cz = 38, 22, 27
    # Heavy wingless fire drake with low slung body.
    v.ellipsoid(cx, cy, cz, 21, 10, 11, oa.fur_shader(p, "drake"))
    v.ellipsoid(cx + 3, cy - 4, cz, 16, 5, 8, p["belly"])
    # Big horned head.
    v.limb((cx + 14, cy + 4, cz), (cx + 24, cy + 10, cz), 6.0, 4.8, p["base"])
    v.ellipsoid(cx + 27, cy + 11, cz, 8, 6, 6.4, p["light"])
    box(v, cx + 32, cx + 42, cy + 8, cy + 13, cz - 4, cz + 4, p["dark"])
    box(v, cx + 34, cx + 40, cy + 13, cy + 15, cz - 3, cz + 3, p["accent"])
    for side in (-4, 4):
        v.limb((cx + 24, cy + 15, cz + side), (cx + 17, cy + 25, cz + side * 2), 2.2, 0.5, p["tusk"])
        box(v, cx + 28, cx + 30, cy + 12, cy + 14, cz + side - 1, cz + side + 2, p["glow"])
        # Flame vents on the neck.
        for i in range(4):
            box(v, cx + 16 + i * 2, cx + 18 + i * 2, cy + 6 + i, cy + 8 + i, cz + side * 3 - 1, cz + side * 3 + 1, p["glow"])
    # Four stout legs and claws.
    for lx in (cx - 12, cx + 11):
        for side in (-8, 8):
            v.limb((lx, cy - 5, cz + side), (lx + (3 if lx > cx else -2), 3, cz + side * 1.4), 4.0, 2.4, p["dark"])
            box(v, lx - 2, lx + 8, 0, 3, cz + side * 1.4 - 4, cz + side * 1.4 + 4, p["accent"])
            for t in (-2, 0, 2):
                box(v, lx + 6, lx + 10, 0, 2, cz + side * 1.4 + t, cz + side * 1.4 + t + 1, p["tusk"])
    # Tail with flame club.
    tail_chain(v, cx - 19, cy, cz, 8, p, step=-3, thick=3.6, droop=1)
    # Back sail plates.
    for i in range(9):
        v.limb((cx - 16 + i * 4, cy + 8, cz), (cx - 18 + i * 4, cy + 16 - abs(i - 4), cz), 1.8, 0.4, p["accent"])
    return v


def build_elder_dragon(p):
    v = oa.Vox(98, 84, 92)
    cx, cy, cz = 48, 40, 46
    # Ancient dragon: huge body, long horned head and four wings.
    v.ellipsoid(cx, cy, cz, 24, 14, 14, oa.fur_shader(p, "elder"))
    v.ellipsoid(cx + 4, cy - 5, cz, 18, 6, 8, p["belly"])
    # Armoured neck and skull.
    v.limb((cx + 16, cy + 6, cz), (cx + 30, cy + 19, cz), 7.0, 5.0, p["base"])
    v.ellipsoid(cx + 34, cy + 21, cz, 10, 7, 7.5, p["light"])
    box(v, cx + 41, cx + 54, cy + 18, cy + 23, cz - 5, cz + 5, p["dark"])
    box(v, cx + 42, cx + 49, cy + 24, cy + 27, cz - 4, cz + 4, p["accent"])
    for side in (-5, 5):
        # Two pairs of long swept horns.
        v.limb((cx + 30, cy + 25, cz + side), (cx + 16, cy + 39, cz + side * 2), 2.8, 0.6, p["tusk"])
        v.limb((cx + 27, cy + 23, cz + side * 2), (cx + 12, cy + 31, cz + side * 3), 2.0, 0.5, p["accent"])
        box(v, cx + 36, cx + 38, cy + 22, cy + 24, cz + side - 1, cz + side + 2, p["glow"])
        for t in range(5):
            box(v, cx + 42 + t, cx + 43 + t, cy + 18, cy + 20, cz + side * 2, cz + side * 2 + 2, p["tusk"])
    # Four legs with claws.
    for lx in (cx - 14, cx + 12):
        for side in (-9, 9):
            v.limb((lx, cy - 7, cz + side), (lx + (4 if lx > cx else -3), 4, cz + side * 1.5), 5.0, 2.8, p["dark"])
            box(v, lx - 2, lx + 10, 0, 4, cz + side * 1.5 - 5, cz + side * 1.5 + 5, p["accent"])
            for t in (-3, 0, 3):
                box(v, lx + 8, lx + 13, 0, 3, cz + side * 1.5 + t, cz + side * 1.5 + t + 1, p["tusk"])
    # Sweeping tail with spade.
    tail_chain(v, cx - 24, cy, cz, 11, p, step=-3, thick=4.4, droop=1)
    # Two huge wing pairs.
    wings(v, cx, cy + 5, cz, 38, p, sweep=0.6)
    wings(v, cx - 12, cy + 2, cz, 24, p, sweep=0.4)
    # Dorsal spines and ancient scars.
    for i in range(11):
        v.limb((cx - 18 + i * 3, cy + 11, cz), (cx - 22 + i * 3, cy + 22 - abs(i - 5), cz), 2.0, 0.4, p["accent"])
    for i in range(10):
        v.put(cx - 12 + (i * 5) % 25, cy - 6 + (i * 3) % 8, cz + 10 - (i % 5) * 4, p["glow"])
    return v


def build_troll(p):
    v = oa.Vox(64, 92, 58)
    cx, cz = 32, 29
    # Hunched swamp troll with long arms, tusks and warden stone.
    for side in (-8, 8):
        v.ellipsoid(cx, 26, cz + side, 9, 17, 8, oa.fur_shader(p, "troll-leg"))
        box(v, cx - 7, cx + 12, 0, 6, cz + side - 8, cz + side + 8, p["dark"])
    v.ellipsoid(cx, 55, cz, 19, 23, 14, oa.fur_shader(p, "troll-torso"))
    v.ellipsoid(cx, 52, cz, 12, 13, 6, p["belly"])
    # Shoulder mantle of river stones.
    for side in (-1, 1):
        v.ellipsoid(cx, 70, cz + side * 17, 11, 10, 10, p["dark"])
        v.limb((cx, 67, cz + side * 21), (cx + 7, 50, cz + side * 25), 6.5, 5.5, p["base"])
        v.limb((cx + 7, 50, cz + side * 25), (cx + 10, 28, cz + side * 20), 5.5, 4.8, p["dark"])
        box(v, cx + 4, cx + 16, 22, 32, cz + side * 20 - 5, cz + side * 20 + 5, p["accent"])
    # Low head with heavy jaw, tusks and moss hair.
    v.ellipsoid(cx + 5, 78, cz, 8, 7, 8, p["light"])
    box(v, cx + 9, cx + 16, 74, 80, cz - 6, cz + 6, p["base"])
    for side in (-4, 4):
        box(v, cx + 8, cx + 10, 80, 82, cz + side - 1, cz + side + 2, p["glow"])
        v.limb((cx + 12, 75, cz + side * 2), (cx + 17, 70, cz + side * 3), 1.8, 0.7, p["tusk"])
    for i in range(7):
        v.limb((cx, 83, cz - 6 + i * 2), (cx - 6, 88 - i % 2 * 3, cz - 5 + i * 2), 1.4, 0.4, p["base"])
    # Bridge ward stone strapped on the back.
    box(v, cx - 20, cx - 11, 48, 68, cz - 8, cz + 8, p["accent"])
    box(v, cx - 22, cx - 19, 54, 62, cz - 3, cz + 3, p["glow"])
    return v


def build_ashen_colossus(p):
    v = oa.Vox(70, 104, 66)
    cx, cz = 35, 33
    # Charred giant with a broken crown, ember seams and slab armour.
    for side in (-10, 10):
        v.ellipsoid(cx, 30, cz + side, 12, 22, 11, oa.fur_shader(p, "ashen-leg"))
        box(v, cx - 9, cx + 15, 0, 9, cz + side - 11, cz + side + 11, p["dark"])
        for t in (-5, 0, 5):
            box(v, cx + 6, cx + 15, 0, 5, cz + side + t, cz + side + t + 2, p["accent"])
    v.ellipsoid(cx, 68, cz, 24, 26, 17, oa.fur_shader(p, "ashen-torso"))
    for i in range(6):
        box(v, cx - 18 + i, cx + 18 - i, 52 + i * 7, 62 + i * 7, cz - 18, cz - 13 + i, p["light"])
    # Glowing ember cracks across the chest.
    for i in range(10):
        v.put(cx - 10 + i * 2, 56 + (i * 3) % 18, cz - 16, p["glow"])
        v.put(cx - 8 + i * 2, 64 + (i * 5) % 12, cz - 17, p["accent"])
    # Huge pauldrons and burning fists.
    for side in (-1, 1):
        v.ellipsoid(cx, 85, cz + side * 20, 13, 12, 12, p["dark"])
        v.limb((cx, 82, cz + side * 23), (cx + 7, 52, cz + side * 28), 8.5, 6.5, p["base"])
        v.limb((cx + 7, 52, cz + side * 28), (cx + 10, 28, cz + side * 25), 6.5, 5.5, p["dark"])
        box(v, cx + 4, cx + 19, 20, 32, cz + side * 25 - 7, cz + side * 25 + 7, p["accent"])
        for t in range(3):
            box(v, cx + 16, cx + 21, 20, 23, cz + side * 25 - 5 + t * 4, cz + side * 25 - 2 + t * 4, p["glow"])
    # Head with a crown of broken ash spikes.
    v.ellipsoid(cx + 3, 94, cz, 9, 8, 9, p["light"])
    box(v, cx + 7, cx + 14, 90, 95, cz - 5, cz + 5, p["dark"])
    for side in (-4, 4):
        box(v, cx + 4, cx + 6, 95, 97, cz + side - 1, cz + side + 2, p["glow"])
    for i in range(7):
        v.limb((cx - 6 + i * 3, 99, cz), (cx - 8 + i * 3, 104 - (i % 2) * 4, cz), 1.8, 0.5, p["accent"])
    # Ash flakes around the shoulders.
    for i in range(12):
        v.put(cx - 22 + (i * 7) % 44, 86 + (i % 3) * 4, cz + ((i * 11) % 30) - 15, p["glow"])
    return v


def build_starfall_herald(p):
    v = oa.Vox(72, 106, 70)
    cx, cz = 36, 35
    # Tall celestial herald with star halo, layered robe armour and staff.
    for side in (-8, 8):
        v.ellipsoid(cx, 28, cz + side, 8, 19, 7, oa.fur_shader(p, "herald-leg"))
        box(v, cx - 7, cx + 12, 0, 6, cz + side - 7, cz + side + 7, p["accent"])
    v.ellipsoid(cx, 60, cz, 18, 25, 13, oa.fur_shader(p, "herald-torso"))
    # Layered star-metal robe plates.
    for i in range(7):
        box(v, cx - 16 + i, cx + 16 - i, 36 + i * 6, 45 + i * 6, cz - 14, cz - 10 + i, p["light"])
        box(v, cx - 16 + i, cx + 16 - i, 36 + i * 6, 45 + i * 6, cz + 10 - i, cz + 14, p["dark"])
    # Shoulders, arms and open palms.
    for side in (-1, 1):
        v.ellipsoid(cx, 78, cz + side * 16, 10, 10, 10, p["dark"])
        v.limb((cx, 74, cz + side * 18), (cx + 6, 52, cz + side * 24), 6.2, 4.8, p["base"])
        v.limb((cx + 6, 52, cz + side * 24), (cx + 12, 34, cz + side * 22), 4.8, 4.0, p["light"])
        box(v, cx + 9, cx + 17, 30, 36, cz + side * 22 - 5, cz + side * 22 + 5, p["glow"])
    # Hooded helm with glowing visor.
    v.ellipsoid(cx + 3, 86, cz, 8, 8, 8, p["light"])
    box(v, cx + 8, cx + 14, 84, 88, cz - 4, cz + 4, p["dark"])
    box(v, cx + 11, cx + 13, 84, 86, cz - 3, cz + 3, p["glow"])
    # Rising star halo of seven points.
    for i in range(7):
        ang = (i - 3) * 0.42
        x1 = cx + 2 + int(14 * np.cos(ang))
        y1 = 96 + int(14 * np.sin(ang))
        v.limb((cx + 2, 94, cz), (x1, y1, cz), 1.6, 0.5, p["glow"] if i % 2 else p["accent"])
    v.ellipsoid(cx + 2, 96, cz, 7, 7, 2, p["glow"])
    # Staff in right hand with star crystal.
    v.limb((cx + 12, 30, cz + 24), (cx + 12, 102, cz + 24), 1.6, 1.2, p["dark"])
    v.ellipsoid(cx + 12, 103, cz + 24, 5, 5, 5, p["glow"])
    for i in range(4):
        v.limb((cx + 12, 103, cz + 24), (cx + 12 + (i - 1.5) * 6, 110, cz + 24 + (i % 2 - 0.5) * 4), 1.2, 0.4, p["accent"])
    return v


BUILDERS = {
    "griffin": build_griffin,
    "swamp_hydra": build_hydra,
    "ember_phoenix": build_phoenix,
    "meridian_leviathan": build_leviathan,
    "ancient_titan": build_titan,
    "wyrm": build_wyrm,
    "drake": build_drake,
    "elder_dragon": build_elder_dragon,
    "bridge_troll": build_troll,
    "ashen_colossus": build_ashen_colossus,
    "starfall_herald": build_starfall_herald,
}


# ---------------------------------------------------------------------------
# Per-creature animation set: idle, move, walk, run, attack, hit, death,
# phase_change.
# ---------------------------------------------------------------------------


def animation_file(cid, archetype, winged):
    root = {
        "bird_large": "body",
        "quadruped_low": "torso",
        "biped_large": "torso",
    }[archetype]
    clips = {
        "idle": (2.4, True, [(0.0, 0.0, 0.0, 0.0, 0.0), (0.8, 0.0, 1.5, 0.5, 8.0), (1.6, 0.0, 0.0, 0.0, 0.0), (2.4, 0.0, 1.5, 0.5, 8.0)]),
        "walk": (1.0, True, [(0.0, 0.0, 0.0, 0.0, -22.0), (0.25, 0.15, 1.5, 0.0, 0.0), (0.5, 0.0, 0.0, 0.0, 22.0), (0.75, 0.15, 1.5, 0.0, 0.0), (1.0, 0.0, 0.0, 0.0, -22.0)]),
        "move": (0.9, True, [(0.0, 0.1, 2.0, 0.0, -16.0), (0.45, 0.25, -2.0, 0.7, 16.0), (0.9, 0.1, 2.0, 0.0, -16.0)]),
        "run": (0.56, True, [(0.0, 0.35, 4.0, 0.0, -42.0), (0.14, 0.5, 2.0, 0.8, 0.0), (0.28, 0.35, 4.0, 0.0, 42.0), (0.42, 0.5, 2.0, 0.8, 0.0), (0.56, 0.35, 4.0, 0.0, -42.0)]),
        "attack": (0.62, False, [(0.0, 0.0, 0.0, 0.0, 0.0), (0.18, -0.4, -14.0, 2.0, 26.0), (0.34, 0.9, 24.0, -1.0, -18.0), (0.46, 0.6, 8.0, 0.0, -6.0), (0.62, 0.0, 0.0, 0.0, 0.0)]),
        "hit": (0.35, False, [(0.0, 0.0, 0.0, 0.0, 0.0), (0.1, -0.35, -18.0, 1.2, 14.0), (0.24, 0.1, 6.0, 0.2, -4.0), (0.35, 0.0, 0.0, 0.0, 0.0)]),
        "death": (1.3, False, [(0.0, 0.0, 0.0, 0.0, 0.0), (0.35, -0.4, -10.0, -4.0, 10.0), (0.8, -1.2, -48.0, 10.0, 26.0), (1.1, -2.0, -84.0, 18.0, 34.0), (1.3, -2.4, -90.0, 20.0, 36.0)]),
        "phase_change": (1.1, False, [(0.0, 0.0, 0.0, 0.0, 0.0), (0.25, -0.5, -8.0, 3.0, 12.0), (0.5, 0.2, 18.0, -2.0, -24.0), (0.75, 0.0, 6.0, 1.0, 18.0), (1.1, 0.0, 0.0, 0.0, 0.0)]),
    }
    lines = [
        f"// Generated mythic creature animation set: {cid}",
        "(",
        f'    family: "{cid}",',
        f'    archetype: "{archetype}",',
        "    clips: [",
    ]
    for clip, (dur, looped, keys) in clips.items():
        lines += ["        (", f'            clip: "{clip}",', f"            duration: {dur},", f"            looped: {'true' if looped else 'false'},", "            keyframes: ["]
        for t, fwd, tilt, bounce, swing in keys:
            lines += [
                "                (",
                f"                    time: {t},",
                f'                    bone: "{root}",',
                f"                    offset: ({round(fwd, 3)}, {round(bounce, 3)}, {round(swing * 0.02, 3)}),",
                f"                    rotation: ({round(tilt, 2)}, 0.0, {round(swing, 2)}),",
                "                    scale: (1.0, 1.0, 1.0),",
                "                ),",
            ]
            if winged:
                lines += [
                    "                (",
                    f"                    time: {t},",
                    '                    bone: "wing",',
                    f"                    offset: (0.0, {round(bounce * 0.5, 3)}, 0.0),",
                    f"                    rotation: ({round(tilt * 0.5, 2)}, 0.0, {round(swing * 1.4, 2)}),",
                    "                    scale: (1.0, 1.0, 1.0),",
                    "                ),",
                ]
        lines += ["            ],", "        ),"]
    lines += ["    ],", ")", ""]
    return "\n".join(lines)


def update_mob_art():
    path = ART / "mob_art.ron"
    text = path.read_text(encoding="utf-8")
    for cid in CREATURES:
        if cid in ("ashen_colossus", "starfall_herald"):
            continue
        pat = re.compile(r'(id: "' + re.escape(cid) + r'",.*?animation: ")([^"]+)(")', re.S)
        text, n = pat.subn(r"\1assets/common/overworld_art/animations/" + cid + r".ron\3", text, count=1)
        assert n == 1, f"mob_art entry missing for {cid}"
    # Leviathan gets its own voice family.
    text = text.replace(
        'animation: "assets/common/overworld_art/animations/meridian_leviathan.ron",\n            sound_family: "giant",',
        'animation: "assets/common/overworld_art/animations/meridian_leviathan.ron",\n            sound_family: "leviathan",',
    )
    new_entries = []
    for cid, name, body, group, arch, family, loot in [
        ("ashen_colossus", "Ashen Colossus", "gigas_fire", "bosses", "biped_large", "ashen_colossus", "common.loot_tables.bosses.cinder_colossus"),
        ("starfall_herald", "Starfall Herald", "gigas_frost", "bosses", "biped_large", "starfall_herald", "common.loot_tables.bosses.starfall_archon"),
    ]:
        if f'id: "{cid}"' in text:
            continue
        new_entries += [
            "        (",
            f'            id: "{cid}",',
            f'            name: "{name}",',
            f'            body: "{body}",',
            f'            group: "{group}",',
            f'            archetype: "{arch}",',
            f'            model: "assets/voxygen/voxel/overworld_mobs/{cid}.vox",',
            f'            texture: "assets/voxygen/texture/overworld_mobs/{cid}.png",',
            f'            animation: "assets/common/overworld_art/animations/{cid}.ron",',
            f'            sound_family: "{family}",',
            f'            loot_table: "{loot}",',
            "        ),",
        ]
    if new_entries:
        marker = "    ],\n    sounds: {"
        assert marker in text, "mob_art sounds marker missing"
        text = text.replace(marker, "\n".join(new_entries) + "\n" + marker, 1)
    # New voice families need entries in the mob_art sounds map too.
    for family in ("leviathan", "ashen_colossus", "starfall_herald"):
        if f"        {family}: (" in text:
            continue
        block = (
            f"        {family}: (\n"
            f'            idle: ["voxygen.audio.sfx.overworld_mobs.{family}_idle_1", "voxygen.audio.sfx.overworld_mobs.{family}_idle_2"],\n'
            f'            attack: ["voxygen.audio.sfx.overworld_mobs.{family}_attack_1", "voxygen.audio.sfx.overworld_mobs.{family}_attack_2"],\n'
            f'            hurt: ["voxygen.audio.sfx.overworld_mobs.{family}_hurt_1"],\n'
            f'            death: ["voxygen.audio.sfx.overworld_mobs.{family}_death_1"],\n'
            "        ),\n"
        )
        marker = "    sounds: {\n"
        assert marker in text, "mob_art sounds marker missing"
        text = text.replace(marker, marker + block, 1)
    path.write_text(text, encoding="utf-8", newline="\n")


def write_entities():
    for cid, body, loot, note in [
        ("ashen_colossus", "gigas_fire", "common.loot_tables.bosses.cinder_colossus", "The Ashen Colossus, hidden secret boss of the ash arena."),
        ("starfall_herald", "gigas_frost", "common.loot_tables.bosses.starfall_archon", "The Starfall Herald, hidden secret boss of the starfall arena."),
    ]:
        text = (
            "#![enable(implicit_some)]\n"
            f"// {note}\n"
            "(\n"
            "    name: Automatic,\n"
            f'    body: RandomWith("{body}"),\n'
            "    alignment: Alignment(Enemy),\n"
            f'    loot: LootTable("{loot}"),\n'
            "    inventory: (\n"
            "        loadout: FromBody,\n"
            "    ),\n"
            "    meta: [],\n"
            ")\n"
        )
        (ENTITY_BOSS / f"{cid}.ron").write_text(text, encoding="utf-8", newline="\n")


# ---------------------------------------------------------------------------
# Audio synthesis: unique per family and clip, phoenix, lair and theme stings
# ---------------------------------------------------------------------------

AUDIO_PARAMS = {
    # pitch Hz, sweep, noise mix, buzz, base dur secs, growl
    "griffin": (310, 180, 0.34, 0.10, 0.80, 0.35),
    "hydra": (120, -60, 0.55, 0.30, 1.05, 0.60),
    "phoenix": (520, 420, 0.18, 0.05, 0.85, 0.25),
    "leviathan": (66, -34, 0.72, 0.42, 1.35, 0.75),
    "titan": (52, -22, 0.50, 0.55, 1.30, 0.80),
    "wyrm": (98, 70, 0.48, 0.38, 1.10, 0.65),
    "dragon": (142, 40, 0.42, 0.45, 0.95, 0.60),
    "elder_dragon": (58, -26, 0.52, 0.50, 1.45, 0.78),
    "troll": (88, -40, 0.38, 0.32, 1.00, 0.70),
    "ashen_colossus": (48, -18, 0.60, 0.48, 1.40, 0.82),
    "starfall_herald": (440, 320, 0.16, 0.08, 1.15, 0.22),
}


def synth_family(family, clip, variant):
    pitch, sweep, noise_mix, buzz, base_dur, growl = AUDIO_PARAMS[family]
    dur = base_dur * (1.2 if clip in ("death", "roar", "phase_change", "theme") else 1.0)
    if clip in ("wingbeat", "footfall"):
        dur = 0.42
    n = int(RATE * dur)
    rng = np.random.default_rng(oa.seed_int(f"mythic:{family}:{clip}:{variant}", 2**31 - 1))
    t = np.arange(n, dtype=np.float32) / RATE
    if clip == "wingbeat":
        env = np.exp(-t * 7.0) * (0.35 + 0.65 * np.abs(np.sin(2 * np.pi * (3.5 + variant) * t)))
        noise = rng.standard_normal(n).astype(np.float32)
        sig = np.convolve(noise, np.ones(18) / 18.0, mode="same") * env * 2.2
        return (sig * 0.8 / (np.max(np.abs(sig)) or 1.0)).astype(np.float32)
    if clip == "footfall":
        thump = np.sin(2 * np.pi * (36 - variant * 4) * t) * np.exp(-t * 8.0)
        noise = rng.standard_normal(n).astype(np.float32) * np.exp(-t * 20.0)
        sig = thump * 0.8 + np.convolve(noise, np.ones(12) / 12.0, mode="same") * 2.0
        return (sig * 0.8 / (np.max(np.abs(sig)) or 1.0)).astype(np.float32)
    attack = {"idle": 0.18, "roar": 0.08, "attack": 0.05, "hurt": 0.03, "death": 0.02, "phase_change": 0.04}[clip]
    release = {"idle": 0.24, "roar": 0.35, "attack": 0.18, "hurt": 0.12, "death": 0.5, "phase_change": 0.28}[clip]
    env = np.clip(np.minimum(1.0, t / max(1e-3, attack)) * np.minimum(1.0, (dur - t) / max(1e-3, release)), 0.0, 1.0)
    f0 = pitch * (0.88 + 0.26 * variant)
    if clip == "attack":
        f0 *= 1.22
    if clip == "roar":
        f0 *= 0.92
    if clip == "death":
        f0 *= 0.74
    if clip == "phase_change":
        f0 *= 1.08
    sweep_amt = {"idle": 0.35, "roar": 0.8, "attack": 0.65, "hurt": 0.5, "death": 1.0, "phase_change": 0.9}[clip]
    freq = f0 + sweep * sweep_amt * (t / dur)
    phase = 2 * np.pi * np.cumsum(freq) / RATE
    tone = np.sin(phase) + 0.38 * np.sin(2.02 * phase) + 0.2 * np.sin(3.01 * phase)
    # Sub-harmonic growl and rasp for large beasts.
    tone *= 1.0 + growl * 0.28 * np.sign(np.sin(phase * 0.5 + 0.3))
    if buzz > 0:
        tone *= 0.65 + 0.35 * np.sign(np.sin(phase * 0.25 + variant))
    noise = rng.standard_normal(n).astype(np.float32)
    lp = np.zeros(n, dtype=np.float32)
    a = 0.16
    acc = 0.0
    for i in range(n):
        acc = acc * (1.0 - a) + noise[i] * a
        lp[i] = acc
    sig = (1.0 - noise_mix) * tone + noise_mix * lp * 3.0
    sig *= 0.84 + 0.16 * np.sin(2 * np.pi * (5.0 + variant * 2 + (2.0 if clip == "phase_change" else 0.0)) * t)
    sig *= env
    peak = float(np.max(np.abs(sig))) or 1.0
    return (sig * 0.8 / peak).astype(np.float32)


def generate_creature_audio():
    manifest = {}
    clip_specs = [
        ("idle", 2), ("roar", 1), ("attack", 2), ("hurt", 1), ("death", 1), ("phase_change", 1),
    ]
    for cid, (_arch, winged, family) in CREATURES.items():
        if family in manifest:
            continue
        clips = {}
        for clip, variants in clip_specs + [("wingbeat" if winged else "footfall", 1)]:
            files = []
            for v in range(variants):
                name = f"{family}_{clip}_{v + 1}.ogg"
                oa.write_ogg(AUDIO / name, synth_family(family, clip, v))
                files.append(f"voxygen.audio.sfx.overworld_mobs.{family}_{clip}_{v + 1}")
            clips[clip] = files
        manifest[family] = clips
    return manifest


def write_sting(path, notes, dur, rng_seed):
    n = int(RATE * dur)
    t = np.arange(n, dtype=np.float32) / RATE
    sig = np.zeros(n, dtype=np.float32)
    for idx, (hz, start, amp) in enumerate(notes):
        s = int(start * RATE)
        if s >= n:
            continue
        tt = t[: n - s]
        env = np.exp(-tt * 1.6) * np.minimum(1.0, tt / 0.02)
        tone = np.sin(2 * np.pi * hz * tt) + 0.3 * np.sin(2 * np.pi * hz * 2.01 * tt) + 0.15 * np.sin(2 * np.pi * hz * 3.0 * tt)
        sig[s:] += amp * tone * env
    rng = np.random.default_rng(rng_seed)
    hiss = rng.standard_normal(n).astype(np.float32)
    sig += 0.08 * np.convolve(hiss, np.ones(9) / 9.0, mode="same") * np.exp(-t * 3.0)
    peak = float(np.max(np.abs(sig))) or 1.0
    oa.write_ogg(path, (sig * 0.8 / peak).astype(np.float32))


def generate_ambience_and_themes():
    # Dragon lair ambience: low cave wind with slow gusts and dry bone rattle.
    dur = 14.0
    n = int(RATE * dur)
    t = np.arange(n, dtype=np.float32) / RATE
    rng = np.random.default_rng(918273)
    noise = rng.standard_normal(n).astype(np.float32)
    wind = np.zeros(n, dtype=np.float32)
    acc = 0.0
    for i in range(n):
        acc = acc * 0.985 + noise[i] * 0.015
        wind[i] = acc
    gust = 0.55 + 0.45 * np.sin(2 * np.pi * 0.11 * t) * np.sin(2 * np.pi * 0.037 * t + 1.0)
    wind = wind * gust * 6.0
    rattle = np.zeros(n, dtype=np.float32)
    for k in range(46):
        pos = int(rng.uniform(0.3, dur - 0.5) * RATE)
        clen = int(rng.uniform(0.03, 0.09) * RATE)
        ct = np.arange(clen, dtype=np.float32) / RATE
        click = np.sin(2 * np.pi * rng.uniform(900, 2400) * ct) * np.exp(-ct * rng.uniform(35, 90))
        nclick = rng.standard_normal(clen).astype(np.float32) * np.exp(-ct * 120) * 0.4
        rattle[pos:pos + clen] += (click + nclick) * rng.uniform(0.25, 0.8)
    loop = wind + rattle
    fade = int(0.4 * RATE)
    env = np.ones(n, dtype=np.float32)
    env[:fade] = np.linspace(0.0, 1.0, fade)
    env[-fade:] = np.linspace(1.0, 0.0, fade)
    loop *= env
    peak = float(np.max(np.abs(loop))) or 1.0
    oa.write_ogg(AMBIENCE / "mythic_lair_ambience.ogg", (loop * 0.75 / peak).astype(np.float32))

    # Distinct secret boss theme stings.
    write_sting(
        AUDIO / "theme_ashen_colossus.ogg",
        [(55, 0.0, 0.9), (65.4, 0.35, 0.7), (82.4, 0.7, 0.65), (110, 0.7, 0.5), (49, 1.4, 1.0), (73.4, 1.8, 0.6), (98, 2.3, 0.5)],
        4.2,
        111,
    )
    write_sting(
        AUDIO / "theme_starfall_herald.ogg",
        [(392, 0.0, 0.6), (493.9, 0.18, 0.6), (587.3, 0.36, 0.65), (783.99, 0.54, 0.75), (987.8, 0.9, 0.5), (293.7, 1.5, 0.8), (440, 2.0, 0.55)],
        4.2,
        222,
    )


def write_audio_manifest(manifest):
    lines = ["// Generated mythic audio manifest.", "(", "    creatures: ["]
    for cid, (_arch, _winged, family) in CREATURES.items():
        clips = manifest[family]
        lines += ["        (", f'            id: "{cid}",', f'            sound_family: "{family}",', "            clips: {"]
        for clip, files in clips.items():
            f = ", ".join(f'"{x}"' for x in files)
            lines.append(f'                {clip}: [{f}],')
        lines += ["            },", "        ),"]
    lines += [
        "    ],",
        "    lair_ambience: (",
        '        path: "voxygen.audio.ambience.mythic_lair_ambience",',
        '        layers: ["wind", "bone_rattle"],',
        "        looped: true,",
        "    ),",
        "    secret_boss_themes: [",
        '        (id: "ashen_colossus", path: "voxygen.audio.sfx.overworld_mobs.theme_ashen_colossus"),',
        '        (id: "starfall_herald", path: "voxygen.audio.sfx.overworld_mobs.theme_starfall_herald"),',
        "    ],",
        ")",
        "",
    ]
    (ART / "mythic_audio.ron").write_text("\n".join(lines), encoding="utf-8", newline="\n")


# ---------------------------------------------------------------------------
# Lair and arena props: own VOX model and 512x512 texture per prop
# ---------------------------------------------------------------------------

PROPS = ["hoard_pile", "dragon_egg_clutch", "bone_field", "perch", "arena_pillars", "arena_ring", "mural_warning"]


def build_prop(prop):
    p = pal((140, 122, 96), (206, 188, 150), (66, 56, 46), (212, 168, 66), (255, 208, 96))
    if prop == "hoard_pile":
        v = oa.Vox(48, 34, 48)
        for cx, cy, cz, r in [(24, 8, 24, 16), (14, 7, 18, 9), (35, 7, 30, 9), (25, 15, 24, 8), (18, 14, 32, 6)]:
            v.ellipsoid(cx, cy, cz, r, r * 0.55, r, p["accent"])
        for i in range(40):
            x, y = (i * 11) % 40 + 4, (i * 7) % 38 + 4
            v.put(x, 12 + (i % 8), y, p["glow"] if i % 3 else p["light"])
        return v
    if prop == "dragon_egg_clutch":
        v = oa.Vox(44, 32, 36)
        for cx, cz, r in [(12, 12, 6), (24, 18, 7), (34, 11, 6), (20, 8, 5), (30, 27, 5)]:
            v.ellipsoid(cx, 8, cz, r, r * 1.35, r, p["accent"])
            for i in range(6):
                v.put(cx + (i % 3 - 1) * 2, 8 + (i % 4) * 2, cz + (i % 2) * 3 - 1, p["dark"])
        # Nest twigs.
        for i in range(18):
            v.put(4 + (i * 5) % 36, 1 + (i % 2), 4 + (i * 7) % 28, p["dark"])
        return v
    if prop == "bone_field":
        v = oa.Vox(48, 22, 48)
        b = pal((220, 210, 190), (250, 244, 228), (128, 116, 98), (190, 170, 130), (255, 240, 200))
        for i in range(12):
            x, z = 6 + (i * 11) % 34, 6 + (i * 17) % 34
            v.limb((x, 2, z), (x + 8 + i % 3, 4 + i % 4, z + (i % 5) - 2), 1.6, 1.0, b["base"])
            v.ellipsoid(x, 3, z, 3.4, 2.4, 2.8, b["light"])
            v.put(x + 1, 3, z + 1, b["dark2"])
        # Skull and ribs.
        v.ellipsoid(24, 8, 24, 7, 5, 6, b["base"])
        v.box(20, 28, 4, 7, 22, 26, b["dark"])
        for i in range(4):
            for s in (-1, 1):
                v.limb((24 + i * 2, 12 - i, 24), (22 + i * 2, 5, 24 + s * 8), 1.1, 0.7, b["light"])
        return v
    if prop == "perch":
        v = oa.Vox(44, 60, 44)
        st = pal((120, 112, 100), (170, 160, 144), (58, 52, 48), (180, 140, 70), (255, 200, 90))
        v.ellipsoid(22, 6, 22, 18, 7, 18, st["dark"])
        for i in range(5):
            v.limb((22, 10, 22), (10 + i * 6, 58 - abs(i - 2) * 6, 10 + (i * 7) % 22), 3.2, 1.2, st["base"] if i % 2 else st["light"])
        v.box(6, 38, 56, 60, 18, 26, st["accent"])
        for i in range(6):
            v.put(8 + i * 5, 57, 22, st["glow"])
        return v
    if prop == "arena_pillars":
        v = oa.Vox(48, 72, 48)
        st = pal((86, 80, 92), (140, 132, 154), (42, 40, 48), (186, 164, 220), (210, 190, 255))
        for cx, cz in [(10, 10), (38, 10), (10, 38), (38, 38)]:
            v.box(cx - 5, cx + 5, 0, 64, cz - 5, cz + 5, st["base"])
            for i in range(6):
                v.box(cx - 6, cx + 6, 4 + i * 10, 7 + i * 10, cz - 6, cz + 6, st["dark"])
            v.box(cx - 7, cx + 7, 64, 69, cz - 7, cz + 7, st["accent"])
            v.ellipsoid(cx, 69, cz, 3, 3, 3, st["glow"])
        return v
    if prop == "arena_ring":
        v = oa.Vox(64, 22, 64)
        st = pal((86, 80, 92), (150, 142, 166), (42, 40, 48), (194, 170, 230), (220, 200, 255))
        for x in range(64):
            for z in range(64):
                d = ((x - 32) ** 2 + (z - 32) ** 2) ** 0.5
                if 22 <= d <= 27:
                    v.put(x, 6, z, st["base"] if (x + z) % 5 else st["light"])
                elif 27 < d <= 29:
                    v.put(x, 12, z, st["dark"])
                if abs(x - 32) <= 2 and abs(z - 32) >= 22:
                    v.put(x, 8, z, st["accent"])
                if abs(z - 32) <= 2 and abs(x - 32) >= 22:
                    v.put(x, 8, z, st["accent"])
        # Eight star markers around the ring.
        for i in range(8):
            a = i * np.pi / 4
            x, z = int(32 + 24 * np.cos(a)), int(32 + 24 * np.sin(a))
            v.ellipsoid(x, 9, z, 2.2, 1.2, 2.2, st["glow"])
        return v
    # Warning mural: carved stone slab with a dragon skull and bones.
    p = pal((104, 96, 86), (160, 150, 132), (48, 44, 40), (220, 100, 56), (255, 190, 72))
    v = oa.Vox(56, 36, 16)
    v.box(2, 54, 2, 34, 2, 12, p["base"])
    for i in range(8):
        v.box(4, 52, 4 + i * 4, 5 + i * 4, 11, 12, p["dark"] if i % 2 else p["light"])
    # Dragon skull motif.
    v.ellipsoid(28, 22, 12, 9, 7, 2, p["light"])
    v.box(18, 38, 14, 19, 11, 13, p["accent"])
    v.box(15, 20, 26, 31, 11, 13, p["glow"])
    v.box(36, 41, 26, 31, 11, 13, p["glow"])
    for i in range(4):
        v.limb((22 + i * 4, 26, 12), (16 + i * 4, 34, 12), 1.2, 0.4, p["tusk"])
    return v


def generate_props():
    prop_dir_v = VOXEL / "mythic_props"
    prop_dir_t = TEXTURE / "mythic_props"
    prop_dir_v.mkdir(parents=True, exist_ok=True)
    prop_dir_t.mkdir(parents=True, exist_ok=True)
    lines = ["// Generated lair and arena prop manifest.", "["]
    for prop in PROPS:
        v = build_prop(prop)
        v.save(prop_dir_v / f"{prop}.vox")
        palette = pal((140, 122, 96), (206, 188, 150), (66, 56, 46), (212, 168, 66), (255, 208, 96))
        (prop_dir_t / f"{prop}.png").write_bytes(oa.make_texture({"id": "prop_" + prop, "archetype": "prop"}, palette))
        lines += [
            "    (",
            f'        id: "{prop}",',
            f'        model: "assets/voxygen/voxel/overworld_mobs/mythic_props/{prop}.vox",',
            f'        texture: "assets/voxygen/texture/overworld_mobs/mythic_props/{prop}.png",',
            "    ),",
        ]
    lines += ["]", ""]
    (ART / "mythic_props.ron").write_text("\n".join(lines), encoding="utf-8", newline="\n")


def main():
    VOXEL.mkdir(parents=True, exist_ok=True)
    TEXTURE.mkdir(parents=True, exist_ok=True)
    ANIM.mkdir(parents=True, exist_ok=True)
    AUDIO.mkdir(parents=True, exist_ok=True)
    AMBIENCE.mkdir(parents=True, exist_ok=True)
    for cid, (arch, winged, _family) in CREATURES.items():
        p = PALETTES[cid]
        v = BUILDERS[cid](p)
        v.save(VOXEL / f"{cid}.vox")
        (TEXTURE / f"{cid}.png").write_bytes(oa.make_texture({"id": cid, "archetype": arch}, p))
        (ANIM / f"{cid}.ron").write_text(animation_file(cid, arch, winged), encoding="utf-8", newline="\n")
    update_mob_art()
    write_entities()
    manifest = generate_creature_audio()
    generate_ambience_and_themes()
    write_audio_manifest(manifest)
    generate_props()
    print(f"Wrote {len(CREATURES)} creature models, textures, animations and sound families.")
    print(f"Wrote {len(PROPS)} prop models and textures, lair ambience and two theme stings.")


if __name__ == "__main__":
    main()
