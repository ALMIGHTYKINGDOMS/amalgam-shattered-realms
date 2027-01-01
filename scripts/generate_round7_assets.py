#!/usr/bin/env python3
"""Generate Round 7 Hearthwake realm art: 14 job villagers, 10 delve bosses, 2 portals.

Run from the repo root:
    python scripts/generate_round7_assets.py
"""
from __future__ import annotations

import hashlib
import re
import sys
import tempfile
import wave
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import generate_realm_art as realm  # noqa: E402

HEARTH = realm.REALMS["hearthwake_reach"][2]
BASE, LIGHT, DARK, ACCENT, GLOW, CLOTH, METAL, EXTRA = HEARTH

VILLAGER_JOBS = [
    "farmer", "blacksmith", "baker", "butcher", "fisherman", "miner",
    "woodcutter", "guard", "merchant", "innkeeper", "priest", "town_crier",
    "hearthkeeper", "ruler",
]

BOSSES = [
    ("delve_ashborn_warden", "Ashborn Warden"),
    ("delve_emberroot_matron", "Emberroot Matron"),
    ("delve_oldgrowth_keeper", "Oldgrowth Keeper"),
    ("delve_mill_revenant", "Mill Revenant"),
    ("delve_deep_keep_gatekeeper", "Deep Keep Gatekeeper"),
    ("delve_hollow_warden", "Hollow Warden"),
    ("delve_granary_boglight", "Granary Boglight"),
    ("delve_bell_tower_ravager", "Bell Tower Ravager"),
    ("delve_first_flame_sentinel", "First Flame Sentinel"),
    ("delve_tideglass_abyss_walker", "Tideglass Abyss Walker"),
]

PORTALS = [
    ("hearthwake_portal", "hearthwake_portal_enter"),
    ("hearthwake_return_portal", "hearthwake_portal_return"),
]


def lf(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text.replace("\r\n", "\n"), encoding="utf-8", newline="\n")


def texture(seed: str, colors) -> bytes:
    h = hashlib.md5(seed.encode()).digest()
    pixels = []
    for y in range(16):
        for x in range(16):
            n = (x * 7 + y * 11 + h[(x + y * 3) % 16]) % 16
            idx = 0 if n < 4 else 1 if n < 7 else 2 if n < 9 else 3 if n < 11 else 4 if n < 13 else 5 if n < 14 else 6 if n < 15 else 7
            if (x * 3 + y) % 11 == 0:
                idx = (idx + 1 + h[x % 8] % 4) % len(colors)
            pixels.append(min(idx, len(colors) - 1))
    return realm.indexed_png(16, 16, colors[:8], pixels)


def make_villager(job: str) -> realm.Vox:
    h = hashlib.md5(job.encode()).digest()
    v = realm.Vox(24, 18, 42)
    body_c = (BASE, CLOTH, ACCENT, METAL)[h[0] % 4]
    trim_c = (GLOW, LIGHT, EXTRA, ACCENT)[h[1] % 4]
    v.box(9, 15, 7, 11, 16, 32, body_c)              # torso
    v.ellipsoid(12, 9, 35, 4, 4, 4, LIGHT)           # head
    v.box(10, 14, 5, 7, 35, 37, trim_c)              # hair / cap trim
    v.box(9, 11, 7, 10, 5, 16, DARK)                 # legs
    v.box(13, 15, 7, 10, 5, 16, DARK)
    v.box(8, 11, 6, 11, 3, 5, METAL)                 # boots
    v.box(13, 16, 6, 11, 3, 5, METAL)
    v.box(6, 9, 7, 10, 20, 31, body_c)               # arms
    v.box(15, 18, 7, 10, 20, 31, body_c)
    # Job tools and silhouette hints.
    if job in ("farmer", "woodcutter"):
        v.box(18, 20, 8, 10, 14, 34, CLOTH)
        v.box(16, 22, 7, 11, 32, 35, METAL if job == "woodcutter" else ACCENT)
    elif job == "blacksmith":
        v.box(18, 21, 7, 11, 24, 28, METAL)
        v.box(19, 20, 8, 10, 12, 25, CLOTH)
    elif job in ("miner", "guard"):
        v.box(17, 21, 6, 12, 20, 30, METAL)
        v.box(18, 20, 7, 11, 30, 34, trim_c)
        if job == "miner":
            v.box(19, 20, 8, 10, 10, 22, CLOTH)
    elif job in ("baker", "innkeeper", "butcher", "fisherman"):
        v.box(6, 18, 4, 7, 18, 30, LIGHT if job != "butcher" else EXTRA)
        v.box(19, 20, 8, 10, 14, 30, CLOTH)
    elif job in ("merchant", "town_crier"):
        v.box(17, 22, 5, 11, 20, 32, trim_c)
        v.box(18, 21, 6, 10, 21, 31, ACCENT)
    elif job in ("priest", "hearthkeeper"):
        v.box(8, 16, 5, 9, 10, 34, body_c)
        v.box(11, 13, 6, 8, 28, 34, GLOW)
    elif job == "ruler":
        v.box(8, 16, 6, 10, 32, 39, trim_c)
        v.box(9, 15, 5, 6, 37, 39, GLOW)
        v.box(4, 20, 3, 7, 20, 32, ACCENT)
    v.put(12, 5, 32, GLOW)                           # job charm
    return v


def make_boss(index: int, boss_id: str) -> realm.Vox:
    h = hashlib.md5(boss_id.encode()).digest()
    v = realm.Vox(34, 26, 54)
    accent = (GLOW, ACCENT, EXTRA, LIGHT)[index % 4]
    skin = (DARK, METAL, BASE, CLOTH)[index % 4]
    v.box(11, 23, 9, 17, 24, 44, skin)                # torso
    v.ellipsoid(17, 12, 48, 6, 5, 6, LIGHT)          # head
    v.box(13, 21, 7, 9, 46, 49, accent)              # crown / mask glow
    v.box(11, 15, 9, 13, 6, 24, DARK)                # legs
    v.box(19, 23, 9, 13, 6, 24, DARK)
    v.box(9, 15, 8, 14, 3, 7, METAL)
    v.box(19, 25, 8, 14, 3, 7, METAL)
    v.box(6, 11, 9, 15, 28, 43, skin)                # arms
    v.box(23, 28, 9, 15, 28, 43, skin)
    v.box(3, 8, 8, 16, 32, 49, METAL if index % 2 == 0 else accent)
    v.box(26, 31, 8, 16, 32, 49, accent if index % 2 == 0 else METAL)
    # Unique body ornaments per boss index.
    for k in range(index + 2):
        x = 12 + (k * 3) % 10
        v.box(x, x + 2, 8, 9, 28 + (k * 3) % 12, 31 + (k * 3) % 12, accent)
    v.box(15, 19, 8, 9, 34, 38, accent)
    if index % 3 == 0:
        v.box(15, 19, 5, 8, 49, 52, skin)
    elif index % 3 == 1:
        v.box(9, 11, 8, 14, 44, 52, accent)
        v.box(23, 25, 8, 14, 44, 52, accent)
    else:
        v.box(10, 24, 5, 8, 40, 43, accent)
    return v


def make_portal(return_portal: bool) -> realm.Vox:
    v = realm.Vox(36, 14, 44)
    frame = EXTRA if return_portal else METAL
    glow = (120, 220, 255) if return_portal else GLOW
    v.box(4, 32, 4, 10, 3, 7, frame)                 # base
    v.box(4, 9, 4, 10, 3, 41, frame)                 # left pillar
    v.box(27, 32, 4, 10, 3, 41, frame)               # right pillar
    v.box(4, 32, 4, 10, 37, 42, frame)               # lintel
    v.box(8, 11, 5, 9, 8, 39, glow)                  # inner glow edges
    v.box(25, 28, 5, 9, 8, 39, glow)
    v.box(11, 25, 6, 8, 12, 37, glow)                # portal veil
    for z in range(10, 39, 5):
        v.box(12, 24, 5, 9, z, z + 2, (255, 255, 235) if return_portal else (255, 150, 60))
    if return_portal:
        v.box(15, 21, 5, 9, 24, 28, (90, 170, 255))
    else:
        v.box(15, 21, 5, 9, 22, 27, (255, 96, 40))
    return v


def write_animation(path: Path, family: str, clips) -> None:
    lines = [
        f"// Hearthwake Round 7 animation set: {family}",
        "(",
        f'    family: "{family}",',
        '    archetype: "biped",',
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
            lines += [
                "                (",
                f"                    time: {t},",
                '                    bone: "torso",',
                f"                    offset: ({round(fwd, 3)}, {round(bounce, 3)}, {round(swing * 0.02, 3)}),",
                f"                    rotation: ({round(tilt, 2)}, 0.0, {round(swing, 2)}),",
                "                    scale: (1.0, 1.0, 1.0),",
                "                ),",
            ]
        lines += ["            ],", "        ),"]
    lines += ["    ],", ")", ""]
    lf(path, "\n".join(lines))


def villager_anim(job: str):
    h = int.from_bytes(hashlib.md5(job.encode()).digest()[:2], "little")
    a = round(0.12 + (h % 9) * 0.02, 2)
    b = round(1.1 + (h % 7) * 0.08, 2)
    return {
        "idle": (2.0, True, [(0.0, 0.0, 0.0, 0.0, 0.0), (0.6, 0.0, 0.3 + a, 0.5, 2.0 + a * 4),
                             (1.2, 0.0, 0.0, 0.0, 0.0), (1.8, 0.0, 0.0, 0.8, -2.0),
                             (2.0, 0.0, 0.0, 0.0, 0.0)]),
        "work": (b, True, [(0.0, 0.0, 0.0, 0.0, -8.0), (round(b * 0.25, 3), 0.45 + a, 14.0, 0.35, 24.0),
                           (round(b * 0.5, 3), 0.0, 2.0, 0.0, 4.0), (round(b * 0.75, 3), -0.3, -8.0, -0.2, -14.0),
                           (b, 0.0, 0.0, 0.0, -8.0)]),
        "walk": (0.8, True, [(0.0, 0.0, 0.0, 0.0, -18.0), (0.2, 0.15, 1.8, 0.06, 0.0),
                             (0.4, 0.0, 0.0, 0.0, 18.0), (0.6, 0.15, 1.8, 0.06, 0.0),
                             (0.8, 0.0, 0.0, 0.0, -18.0)]),
        "attack": (0.68, False, [(0.0, 0.0, 0.0, 0.0, 0.0), (0.18, -0.5, -12.0, -0.8, 20.0),
                                 (0.34, 1.0, 20.0, 1.2, -16.0), (0.5, 0.5, 6.0, 0.2, -4.0),
                                 (0.68, 0.0, 0.0, 0.0, 0.0)]),
        "death": (1.4, False, [(0.0, 0.0, 0.0, 0.0, 0.0), (0.4, -0.6, -12.0, -1.2, 14.0),
                               (0.9, -1.6, -50.0, -4.0, 26.0), (1.2, -2.2, -82.0, -7.0, 36.0),
                               (1.4, -2.5, -90.0, -8.0, 40.0)]),
    }


def boss_anim(boss_id: str):
    h = int.from_bytes(hashlib.md5(boss_id.encode()).digest()[:2], "little")
    slow = round(0.9 + (h % 7) * 0.07, 2)
    swing = round(24 + (h % 13), 2)
    return {
        "idle": (round(3.0 * slow, 2), True, [(0.0, 0.0, 0.0, 0.0, 0.0),
                                              (round(0.75 * slow, 2), 0.0, 1.4, 0.5, 7.0),
                                              (round(1.5 * slow, 2), 0.0, 0.0, 0.0, 0.0),
                                              (round(2.25 * slow, 2), 0.0, 1.4, 0.5, 7.0),
                                              (round(3.0 * slow, 2), 0.0, 0.0, 0.0, 0.0)]),
        "walk": (1.3, True, [(0.0, 0.0, 0.0, 0.0, -16.0), (0.32, 0.25, 2.0, 0.1, 0.0),
                             (0.65, 0.0, 0.0, 0.0, 16.0), (0.98, 0.25, 2.0, 0.1, 0.0),
                             (1.3, 0.0, 0.0, 0.0, -16.0)]),
        "attack": (0.95, False, [(0.0, 0.0, 0.0, 0.0, 0.0),
                                 (0.24, -0.6, -18.0, 1.0, swing),
                                 (0.48, 1.4, 28.0, -0.6, -swing * 0.8),
                                 (0.7, 0.8, 10.0, 0.0, -8.0), (0.95, 0.0, 0.0, 0.0, 0.0)]),
        "death": (1.9, False, [(0.0, 0.0, 0.0, 0.0, 0.0), (0.5, -0.8, -15.0, 0.5, 12.0),
                               (1.1, -2.0, -60.0, 1.2, 28.0), (1.6, -2.8, -96.0, 1.8, 38.0),
                               (1.9, -3.0, -104.0, 2.0, 40.0)]),
    }


def synth(clip: str, variant: int, seed: str, sr: int = 44100):
    import numpy as np
    h = hashlib.md5(seed.encode()).digest()
    base = 110.0 + (h[0] % 90)
    dur = {"idle": 0.7, "attack": 0.8, "hurt": 0.55, "death": 1.5}[clip]
    n = int(sr * dur)
    rng = np.random.default_rng(int.from_bytes(h[:8], "little") + variant)
    t = np.arange(n, dtype=np.float32) / sr
    env = np.clip(np.minimum(1.0, t / 0.03) * np.minimum(1.0, (dur - t) / 0.18), 0.0, 1.0)
    f0 = base * (0.9 + 0.2 * variant) * (1.35 if clip == "attack" else 0.7 if clip == "death" else 1.0)
    freq = f0 * (1.0 + 0.35 * t / dur)
    phase = 2 * np.pi * np.cumsum(freq) / sr
    sig = 0.7 * np.sin(phase) + 0.35 * np.sin(2.0 * phase) + 0.2 * np.sin(3.0 * phase)
    sig = sig + 0.22 * rng.standard_normal(n).astype(np.float32) * np.linspace(1.0, 0.15, n)
    sig *= env
    peak = float(np.max(np.abs(sig))) or 1.0
    return (sig * 0.8 / peak).astype(np.float32)


def write_ogg(path: Path, samples) -> None:
    import numpy as np
    import subprocess
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as td:
        wav = Path(td) / "s.wav"
        pcm = np.clip(samples * 32767.0, -32768, 32767).astype("<i2")
        with wave.open(str(wav), "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(44100)
            w.writeframes(pcm.tobytes())
        subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", str(wav), "-ac", "1",
                        "-c:a", "libvorbis", "-q:a", "3", str(path)], check=True)


def main() -> None:
    vox_dir = ROOT / "assets/voxygen/voxel/realm_villagers"
    tex_dir = ROOT / "assets/voxygen/texture/realm_villagers/hearthwake_reach"
    anim_dir = ROOT / "assets/common/realm_art/animations"
    for job in VILLAGER_JOBS:
        make_villager(job).save(vox_dir / f"hearthwake_villager_{job}.vox")
        (tex_dir / f"hearthwake_villager_{job}.png").parent.mkdir(parents=True, exist_ok=True)
        (tex_dir / f"hearthwake_villager_{job}.png").write_bytes(texture(f"villager:{job}", [BASE, LIGHT, DARK, ACCENT, GLOW, CLOTH, METAL, EXTRA]))
        write_animation(anim_dir / f"hearthwake_villager_{job}.ron", f"hearthwake_villager_{job}", villager_anim(job))

    boss_vox = ROOT / "assets/voxygen/voxel/realm_delve_bosses"
    boss_tex = ROOT / "assets/voxygen/texture/realm_delve_bosses/hearthwake_reach"
    sfx = ROOT / "assets/voxygen/audio/sfx/overworld_mobs"
    for i, (boss_id, name) in enumerate(BOSSES):
        make_boss(i, boss_id).save(boss_vox / f"{boss_id}.vox")
        boss_tex.mkdir(parents=True, exist_ok=True)
        (boss_tex / f"{boss_id}.png").write_bytes(texture(f"boss:{boss_id}", [DARK, METAL, LIGHT, ACCENT, GLOW, CLOTH, BASE, EXTRA]))
        write_animation(anim_dir / f"hearthwake_{boss_id}.ron", f"hearthwake_{boss_id}", boss_anim(boss_id))
        for clip in ("idle", "attack", "hurt", "death"):
            variants = 2 if clip in ("idle", "attack") else 1
            for v in range(variants):
                write_ogg(sfx / f"hearthwake_{boss_id}_{clip}_{v + 1}.ogg", synth(clip, v, boss_id))
        # Entity config copy of the old realm mob with its own loot table.
        old = {
            "delve_ashborn_warden": "hearthwake_bear",
            "delve_emberroot_matron": "hearthwake_cockatrice",
            "delve_oldgrowth_keeper": "hearthwake_tursus",
            "delve_mill_revenant": "hearthwake_werewolf",
            "delve_deep_keep_gatekeeper": "hearthwake_grolgar",
            "delve_hollow_warden": "hearthwake_maneater",
            "delve_granary_boglight": "hearthwake_goblin_thug",
            "delve_bell_tower_ravager": "hearthwake_tiger",
            "delve_first_flame_sentinel": "hearthwake_saber",
            "delve_tideglass_abyss_walker": "hearthwake_logger",
        }[boss_id]
        src = (ROOT / f"assets/common/entity/realm/hearthwake/{old}.ron").read_text(encoding="utf-8")
        src = re.sub(r'loot: LootTable\("[^"]+"\)', f'loot: LootTable("common.loot_tables.bosses.hearthwake_{boss_id}")', src)
        src = "#![enable(implicit_some)]\n// Own Hearthwake delve boss config with unique art and loot.\n" + src.replace("#![enable(implicit_some)]\n", "")
        lf(ROOT / f"assets/common/entity/bosses/hearthwake_{boss_id}.ron", src)

    # Add the ten delve bosses to the overworld mob art manifest.
    manifest_path = ROOT / "assets/common/overworld_art/mob_art.ron"
    manifest = manifest_path.read_text(encoding="utf-8")
    entries = []
    for boss_id, name in BOSSES:
        entries.append(
            "        (\n"
            f'            id: "hearthwake_{boss_id}",\n'
            f'            name: "{name}",\n'
            '            body: "haniwa_general",\n'
            '            group: "bosses",\n'
            '            archetype: "biped_large",\n'
            f'            model: "assets/voxygen/voxel/realm_delve_bosses/{boss_id}.vox",\n'
            f'            texture: "assets/voxygen/texture/realm_delve_bosses/hearthwake_reach/{boss_id}.png",\n'
            f'            animation: "assets/common/realm_art/animations/hearthwake_{boss_id}.ron",\n'
            f'            sound_family: "hearthwake_{boss_id}",\n'
            f'            loot_table: "common.loot_tables.bosses.hearthwake_{boss_id}",\n'
            "        ),\n"
        )
    if 'id: "hearthwake_delve_ashborn_warden"' not in manifest:
        idx = manifest.rfind("\n    ],\n)")
        manifest = manifest[:idx] + "\n" + "".join(entries) + manifest[idx:]
        lf(manifest_path, manifest)

    # Portal models, textures and sounds.
    portal_vox = ROOT / "assets/voxygen/voxel/realm_portals"
    portal_tex = ROOT / "assets/voxygen/texture/realm_portals"
    for model_name, sound_name in PORTALS:
        make_portal("return" in model_name).save(portal_vox / f"{model_name}.vox")
        portal_tex.mkdir(parents=True, exist_ok=True)
        (portal_tex / f"{model_name}.png").write_bytes(texture(f"portal:{model_name}", [METAL, EXTRA, GLOW, LIGHT, ACCENT, CLOTH, DARK, BASE]))
        write_ogg(ROOT / f"assets/voxygen/audio/sfx/ambient/{sound_name}.ogg", synth("idle", 0, model_name))

    print(f"villagers={len(VILLAGER_JOBS)} bosses={len(BOSSES)} portals={len(PORTALS)}")


if __name__ == "__main__":
    main()
