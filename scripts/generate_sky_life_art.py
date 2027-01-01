#!/usr/bin/env python3
"""Generate original art for the four sky life creatures.

Each creature gets:
- its own VOX model under assets/voxygen/voxel/overworld_mobs/<id>.vox
- its own 512x512 palette texture under assets/voxygen/texture/overworld_mobs/<id>.png
- its own animation set with idle, fly, glide, attack, hit and death clips
  under assets/common/overworld_art/animations/<id>.ron
- its own 3D sound set under assets/voxygen/audio/sfx/overworld_mobs/
  (idle, attack, hurt, death clips plus a call sound)
- an entry in assets/common/overworld_art/mob_art.ron with its own loot table

The base helpers (VOX writer, palette texture writer, OGG writer) come from
scripts/generate_overworld_art.py. The four models, textures, animations and
sound sets are built here and are not shared with any other mob.

Run from the repository root:
    python scripts/generate_sky_life_art.py
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import generate_overworld_art as g  # noqa: E402

VOXEL = ROOT / "assets" / "voxygen" / "voxel" / "overworld_mobs"
TEXTURE = ROOT / "assets" / "voxygen" / "texture" / "overworld_mobs"
ANIM = ROOT / "assets" / "common" / "overworld_art" / "animations"
SFX = ROOT / "assets" / "voxygen" / "audio" / "sfx" / "overworld_mobs"
AMBIENT = ROOT / "assets" / "voxygen" / "audio" / "sfx" / "ambient"
MANIFEST = ROOT / "assets" / "common" / "overworld_art" / "mob_art.ron"

SKY_LIFE = [
    {
        "id": "sky_whale",
        "name": "Cloud Whale",
        "body": "meridian_leviathan",
        "keywords": "sky cloud whale",
        "sound": "skywhale",
        "call": "sky_whale_call",
        "params": (78, 34, 0.4, 0.2, 1.0),
        "loot_table": "common.loot_tables.creature.sky_caves.sky_whale",
    },
    {
        "id": "sky_drifter",
        "name": "Manta Drifter",
        "body": "rocksnapper",
        "keywords": "crystal blue_ drifter",
        "sound": "skydrifter",
        "call": "sky_drifter_hum",
        "params": (220, -60, 0.25, 0.0, 0.55),
        "loot_table": "common.loot_tables.creature.sky_caves.sky_drifter",
    },
    {
        "id": "high_skylark",
        "name": "High Skylark",
        "body": "cockatiel",
        "keywords": "moss wood skylark",
        "sound": "skyskylark",
        "call": "high_birds_flock",
        "params": (1250, 320, 0.12, 0.0, 0.3),
        "loot_table": "common.loot_tables.creature.sky_caves.high_skylark",
    },
    {
        "id": "sky_stalker",
        "name": "Sky Stalker",
        "body": "mossdrake",
        "keywords": "shadow dark stalker",
        "sound": "skypredator",
        "call": "sky_predator_cry",
        "params": (96, -70, 0.5, 0.45, 0.8),
        "loot_table": "common.loot_tables.creature.sky_caves.sky_stalker",
    },
]


# ---------------------------------------------------------------------------
# Models
# ---------------------------------------------------------------------------

def build_whale(p):
    v = g.Vox(64, 40, 36)
    body = lambda x, y, z: p["belly"] if z < 15 and abs(y - 20) < 6 else p["base"]
    v.ellipsoid(32, 20, 18, 23, 9, 9, body)
    v.ellipsoid(46, 20, 18, 7, 7, 7, p["light"])  # head
    v.box(20, 46, 19, 21, 16, 20, p["belly"])  # throat grooves
    # tail stock and flukes
    v.limb((12, 20, 19), (4, 20, 20), 3.5, 1.6, p["dark"])
    v.box(1, 6, 12, 28, 19, 21, p["dark"])
    v.box(2, 5, 8, 15, 20, 21, p["accent"])
    v.box(2, 5, 25, 32, 20, 21, p["accent"])
    # pectoral fins
    v.limb((30, 13, 15), (26, 4, 12), 3.0, 1.2, p["dark"])
    v.limb((30, 27, 15), (26, 36, 12), 3.0, 1.2, p["dark"])
    # dorsal ridge and barnacle glow spots
    for x in range(18, 48, 5):
        v.put(x, 20, 27, p["dark"])
        v.put(x + 1, 20, 27, p["glow"])
    v.put(50, 16, 20, p["glow"])
    v.put(50, 24, 20, p["glow"])
    return v


def build_drifter(p):
    v = g.Vox(44, 68, 22)
    # flat diamond body
    for y in range(0, 68):
        span = max(0, int(22 - abs(y - 34) * 1.15))
        for x in range(22 - span, 22 + span):
            for z in range(7, 11):
                c = p["belly"] if z == 7 else p["base"]
                v.put(x, y, z, c)
    v.ellipsoid(22, 34, 10, 12, 16, 4, p["dark"])
    # tapered wings left and right
    for i in range(0, 14):
        half = 20 - i
        for y in range(34 - half, 34 + half):
            for z in range(8, 10):
                v.put(22 + 10 + i, y, z, p["base"] if i % 3 else p["light"])
                v.put(22 - 10 - i, y, z, p["base"] if i % 3 else p["light"])
    # wing tips and eye patches
    v.box(35, 39, 30, 38, 8, 10, p["accent"])
    v.box(5, 9, 30, 38, 8, 10, p["accent"])
    v.put(22, 48, 11, p["glow"])
    v.put(18, 48, 11, p["glow"])
    v.put(26, 48, 11, p["glow"])
    # tail whip
    v.limb((22, 18, 9), (22, 2, 8), 2.2, 0.8, p["dark"])
    v.put(22, 2, 8, p["glow"])
    # gill ridges
    for y in (26, 30, 38, 42):
        v.put(22, y, 11, p["dark"])
    return v


def build_skylark(p):
    v = g.Vox(30, 34, 22)
    v.ellipsoid(15, 17, 11, 8, 5, 5, p["base"])
    v.ellipsoid(22, 17, 13, 4, 4, 4, p["light"])
    v.box(26, 30, 16, 18, 12, 14, p["tusk"])  # beak
    v.box(4, 10, 15, 19, 11, 14, p["dark"])  # tail
    # raised wings
    v.box(10, 20, 21, 33, 11, 13, p["light"])
    v.box(10, 20, 1, 13, 11, 13, p["light"])
    v.box(11, 16, 26, 34, 12, 13, p["accent"])
    v.box(11, 16, 0, 8, 12, 13, p["accent"])
    v.put(14, 25, 9, p["dark"])
    v.put(14, 9, 9, p["dark"])
    v.put(24, 15, 14, p["glow"])
    v.put(24, 19, 14, p["glow"])
    v.box(13, 17, 16, 18, 6, 8, p["dark"])  # feet
    return v


def build_stalker(p):
    v = g.Vox(56, 58, 34)
    v.ellipsoid(28, 29, 17, 16, 7, 7, p["base"])
    v.ellipsoid(44, 29, 17, 7, 5, 5, p["dark"])
    # hooked beak and crest
    v.box(50, 56, 27, 31, 15, 19, p["tusk"])
    v.limb((42, 29, 22), (49, 29, 25), 2.2, 1.0, p["accent"])
    v.put(45, 26, 18, p["glow"])
    v.put(45, 32, 18, p["glow"])
    # swept wings
    for i in range(0, 16):
        y0 = 8 + i
        y1 = 50 - i
        for x in range(28 - i // 2, 34 + i // 2):
            for z in range(18, 20):
                v.put(x, y0, z, p["base"] if i % 2 else p["dark"])
                v.put(x, y1, z, p["base"] if i % 2 else p["dark"])
    v.limb((20, 9, 19), (10, 4, 17), 1.8, 0.7, p["accent"])
    v.limb((20, 49, 19), (10, 54, 17), 1.8, 0.7, p["accent"])
    # barbed tail
    v.limb((12, 29, 17), (3, 29, 18), 3.0, 1.0, p["dark"])
    v.box(1, 5, 25, 33, 17, 19, p["accent"])
    # talons
    for y in (23, 35):
        v.limb((32, y, 11), (30, y, 6), 1.8, 0.6, p["tusk"])
    # back spines
    for x in range(18, 40, 4):
        v.put(x, 29, 24, p["glow"])
    return v


BUILDERS = {
    "sky_whale": build_whale,
    "sky_drifter": build_drifter,
    "high_skylark": build_skylark,
    "sky_stalker": build_stalker,
}


# ---------------------------------------------------------------------------
# Textures (512x512 indexed PNG, one pattern per creature)
# ---------------------------------------------------------------------------

def make_texture(mob, p, size=512):
    rng = g.seed_rand(mob["id"] + ":skytex")
    ramp = []
    for i in range(8):
        t = i / 7.0
        ramp.append(g.mix(p["dark"], p["base"], min(1.0, t * 2)))
    for i in range(8):
        ramp.append(g.mix(p["base"], p["light"], i / 7.0))
    ramp += [
        p["belly"], p["belly"], p["accent"], p["accent"], p["tusk"], p["tusk"],
        p["glow"], p["glow"], p["dark2"], p["dark2"],
        g.mix(p["dark"], p["accent"], 0.5), g.mix(p["base"], p["belly"], 0.5),
        g.mix(p["light"], p["glow"], 0.3), g.mix(p["dark2"], p["accent"], 0.4),
        p["dark"], p["light"],
    ]
    palette = [(0, 0, 0)] + ramp[:255]
    coarse = rng.random((size // 16 + 2, size // 16 + 2))
    mid = rng.random((size // 8 + 2, size // 8 + 2))
    fine = rng.random((size // 2 + 2, size // 2 + 2))

    def up(grid, div):
        gh, gw = grid.shape
        ys = np.minimum(np.arange(size) // div, gh - 1)
        xs = np.minimum(np.arange(size) // div, gw - 1)
        return grid[np.ix_(ys, xs)]

    noise = 0.5 * up(coarse, 16) + 0.32 * up(mid, 8) + 0.18 * up(fine, 2)
    yy, xx = np.mgrid[0:size, 0:size].astype(np.float32) / size
    kind = mob["id"]
    if kind == "sky_whale":
        bands = np.sin((yy * 22 + noise * 2.2) * np.pi) * 0.5 + 0.5
        v = noise * 0.5 + bands * 0.35 + (1 - xx) * 0.15
        idx = np.clip((v * 15).astype(np.int32), 0, 15)
        spots = up(mid, 8) > 0.8
        idx = np.where(spots, np.minimum(19, idx + 4), idx)
    elif kind == "sky_drifter":
        rays = np.abs((xx - 0.5) * (yy - 0.5)) * 40
        v = noise * 0.45 + (1 - np.minimum(1.0, rays)) * 0.55
        idx = np.clip((v * 15).astype(np.int32), 0, 15)
        stripes = (np.sin(yy * 40 * np.pi + xx * 8) > 0.82)
        idx = np.where(stripes, 18, idx)
    elif kind == "high_skylark":
        feather = np.abs(np.sin(xx * 34 * np.pi + np.sin(yy * 26 * np.pi) * 1.4))
        v = noise * 0.45 + (1 - feather) * 0.55
        idx = np.clip((v * 15).astype(np.int32), 0, 15)
        bars = (np.sin(yy * 18 * np.pi) > 0.7)
        idx = np.where(bars, 17, idx)
    else:
        scales = np.sin(xx * 44 * np.pi) * np.sin(yy * 44 * np.pi)
        v = noise * 0.55 + (scales * 0.5 + 0.5) * 0.45
        idx = np.clip((v * 15).astype(np.int32), 0, 15)
        scars = up(coarse, 16) > 0.72
        idx = np.where(scars, 20, idx)
    tile = rng.random((size // 64, size // 64)) > 0.88
    idx = np.where(np.kron(tile, np.ones((64, 64), dtype=bool)), 20, idx)
    idx = np.where(xx > 0.88, 16, idx)
    idx = np.where(xx < 0.05, 18, idx)
    return g.indexed_png(size, size, palette, idx.astype(np.uint8).flatten().tolist())


# ---------------------------------------------------------------------------
# Animations: own clip set per creature (idle, fly, glide, attack, hit, death)
# ---------------------------------------------------------------------------

def make_animation(mob):
    cid = mob["id"]
    clips = {
        "idle": (2.4, True, [(0.0, 0.0, 0.0, 0.0, 0.0), (1.2, 0.0, 1.5, 0.2, 2.0), (2.4, 0.0, 0.0, 0.0, 0.0)]),
        "fly": (1.2, True, [(0.0, 4.0, 0.0, 0.0, 0.0), (0.3, 4.0, -10.0, 0.4, 12.0), (0.6, 4.0, 0.0, 0.0, 0.0),
                            (0.9, 4.0, 10.0, 0.4, -12.0), (1.2, 4.0, 0.0, 0.0, 0.0)]),
        "glide": (2.8, True, [(0.0, 6.0, 4.0, 0.2, 0.0), (1.4, 6.0, 8.0, 0.0, 4.0), (2.8, 6.0, 4.0, 0.2, 0.0)]),
        "attack": (0.9, False, [(0.0, 0.0, 0.0, 0.0, 0.0), (0.25, 10.0, 18.0, 0.4, -18.0), (0.55, 16.0, -22.0, -0.4, 22.0),
                                (0.9, 2.0, 0.0, 0.0, 0.0)]),
        "hit": (0.5, False, [(0.0, 0.0, 0.0, 0.0, 0.0), (0.15, -6.0, 12.0, -0.3, 10.0), (0.5, 0.0, 0.0, 0.0, 0.0)]),
        "death": (1.8, False, [(0.0, 0.0, 0.0, 0.0, 0.0), (0.6, -4.0, -28.0, -0.6, 24.0), (1.8, -10.0, -70.0, -1.6, 40.0)]),
    }
    lines = [
        f"// Generated sky life animation set for: {cid}",
        "(",
        f'    family: "{cid}",',
        f'    archetype: "{cid}",',
        "    clips: [",
    ]
    for clip, (dur, looped, keys) in clips.items():
        lines += [
            "        (",
            f'            clip: "{clip}",',
            f"            duration: {dur},",
            f"            looped: {'true' if looped else 'false'},",
            "            keyframes: [",
        ]
        for t, fwd, tilt, bounce, swing in keys:
            for bone, scale in (("body", 1.0), ("wing", 1.4)):
                lines += [
                    "                (",
                    f"                    time: {t},",
                    f'                    bone: "{bone}",',
                    f"                    offset: ({round(fwd, 3)}, {round(bounce, 3)}, {round(swing * 0.02 * scale, 3)}),",
                    f"                    rotation: ({round(tilt * (0.5 if bone == 'wing' else 1.0), 2)}, 0.0, {round(swing * scale, 2)}),",
                    "                    scale: (1.0, 1.0, 1.0),",
                    "                ),",
                ]
        lines += ["            ],", "        ),"]
    lines += ["    ],", ")", ""]
    return "\n".join(lines)


# ---------------------------------------------------------------------------
# Sounds: own family clip set plus a call sound row
# ---------------------------------------------------------------------------

def write_sounds(mob):
    fam = mob["sound"]
    g.SOUND_PARAMS[fam] = mob["params"]
    clips = {}
    for clip in ("idle", "attack", "hurt", "death"):
        variants = 2 if clip in ("idle", "attack") else 1
        files = []
        for v in range(variants):
            name = f"{fam}_{clip}_{v + 1}.ogg"
            g.write_ogg(SFX / name, g.sound_samples(fam, clip, v))
            files.append(f"voxygen.audio.sfx.overworld_mobs.{fam}_{clip}_{v + 1}")
        clips[clip] = files
    call_rel = f"assets/voxygen/audio/sfx/ambient/{mob['call']}.ogg"
    if (ROOT / call_rel).is_file():
        clips["call"] = [f"voxygen.audio.sfx.ambient.{mob['call']}"]
    return clips


# ---------------------------------------------------------------------------
# Manifest update
# ---------------------------------------------------------------------------

def manifest_has(manifest_text, mob_id):
    return f'id: "{mob_id}"' in manifest_text


def update_manifest(sound_map):
    text = MANIFEST.read_text(encoding="utf-8")
    # Drop old generated sky life entries/sound families so the script is rerunnable.
    for mob in SKY_LIFE:
        text = re.sub(
            r"        \(\n            id: \"" + re.escape(mob["id"]) + r"\",.*?\n        \),\n",
            "",
            text,
            flags=re.S,
        )
    entries = []
    for mob in SKY_LIFE:
        entries += [
            "        (",
            f'            id: "{mob["id"]}",',
            f'            name: "{mob["name"]}",',
            f'            body: "{mob["body"]}",',
            f'            group: "sky_caves",',
            f'            archetype: "{mob["id"]}",',
            f'            model: "assets/voxygen/voxel/overworld_mobs/{mob["id"]}.vox",',
            f'            texture: "assets/voxygen/texture/overworld_mobs/{mob["id"]}.png",',
            f'            animation: "assets/common/overworld_art/animations/{mob["id"]}.ron",',
            f'            sound_family: "{mob["sound"]}",',
            f'            loot_table: "{mob["loot_table"]}",',
            "        ),",
        ]
    text = text.replace("    ],\n    sounds: {", "\n".join(entries) + "\n    ],\n    sounds: {", 1)
    # Sound families: remove old sky families first.
    for mob in SKY_LIFE:
        text = re.sub(
            r"        " + re.escape(mob["sound"]) + r": \(\n.*?\n        \),\n",
            "",
            text,
            flags=re.S,
        )
    sound_lines = []
    for mob in SKY_LIFE:
        fam = mob["sound"]
        clips = sound_map[fam]
        sound_lines.append(f"        {fam}: (")
        for clip, files in clips.items():
            quoted = ", ".join(f'"{f}"' for f in files)
            sound_lines.append(f"            {clip}: [{quoted}],")
        sound_lines.append("        ),")
    # Sky wind entry in the sound data.
    if "sky_wind" not in text:
        sound_lines += [
            "        sky_wind: (",
            '            wind: ["voxygen.audio.sfx.ambient.sky_wind"],',
            "        ),",
        ]
    text = text.replace("    },\n)", "\n".join(sound_lines) + "\n    },\n)", 1)
    MANIFEST.write_text(text, encoding="utf-8", newline="\n")


def main():
    for d in (VOXEL, TEXTURE, ANIM, SFX):
        d.mkdir(parents=True, exist_ok=True)
    sound_map = {}
    for mob in SKY_LIFE:
        pal_mob = {"id": mob["id"], "body_key": mob["keywords"]}
        p = g.mob_palette(pal_mob)
        v = BUILDERS[mob["id"]](p)
        v.save(VOXEL / f"{mob['id']}.vox")
        (TEXTURE / f"{mob['id']}.png").write_bytes(make_texture(mob, p))
        (ANIM / f"{mob['id']}.ron").write_text(make_animation(mob), encoding="utf-8", newline="\n")
        sound_map[mob["sound"]] = write_sounds(mob)
        print(f"sky life {mob['id']}: model, texture, animation, sounds")
    update_manifest(sound_map)
    print("updated mob_art.ron")


if __name__ == "__main__":
    main()
