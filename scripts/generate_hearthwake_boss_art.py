"""Generate own Hearthwake boss models, textures, animation sets and sounds.

Adds:
- assets/voxygen/voxel/realm_mobs/{kiln_wraith,forge_heart_warden}.vox
- assets/voxygen/texture/realm_mobs/hearthwake_reach/{kiln_wraith,forge_heart_warden}.png
- assets/common/realm_art/animations/hearthwake_boss.ron
- assets/common/realm_art/animations/hearthbound_hearthwake.ron
- assets/voxygen/audio/sfx/overworld_mobs/hearthwake_*.ogg
- assets/voxygen/audio/sfx/overworld_mobs/hearthwake_boss_*.ogg

Run from the repository root:
    python scripts/generate_hearthwake_boss_art.py
"""

from __future__ import annotations

import hashlib
import subprocess
import sys
import tempfile
import wave
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import generate_realm_art as realm  # noqa: E402

VOXEL = ROOT / "assets" / "voxygen" / "voxel" / "realm_mobs"
TEXTURE = ROOT / "assets" / "voxygen" / "texture" / "realm_mobs" / "hearthwake_reach"
ANIM = ROOT / "assets" / "common" / "realm_art" / "animations"
SFX = ROOT / "assets" / "voxygen" / "audio" / "sfx" / "overworld_mobs"

HEARTH = realm.REALMS["hearthwake_reach"][2]
BASE, LIGHT, DARK, ACCENT, GLOW, CLOTH, METAL, EXTRA = HEARTH


def boss_texture(name: str) -> bytes:
    colors = [BASE, DARK, LIGHT, ACCENT, GLOW, CLOTH, METAL, EXTRA]
    h = hashlib.md5(name.encode()).digest()
    pixels = []
    for y in range(16):
        for x in range(16):
            n = (x * 5 + y * 13 + h[(x * 3 + y) % 16]) % 16
            idx = 0 if n < 5 else 1 if n < 8 else 2 if n < 10 else 3 if n < 12 else 4 if n < 14 else 5 if n < 15 else 6
            if (x + y * 2) % 7 == 0:
                idx = 7
            pixels.append(idx)
    return realm.indexed_png(16, 16, colors, pixels)


def kiln_wraith() -> realm.Vox:
    # A tall, hooded smoke spirit with a burning ember core and trailing wisps.
    v = realm.Vox(26, 22, 46)
    v.ellipsoid(13, 11, 30, 6, 5, 12, CLOTH)          # cloak body
    v.ellipsoid(13, 11, 40, 5, 4, 5, DARK)            # hood
    v.ellipsoid(13, 8, 41, 3, 2, 3, DARK)             # face recess
    v.box(11, 15, 5, 8, 40, 41, GLOW)                 # burning eyes
    v.box(12, 14, 5, 7, 30, 34, GLOW)                 # ember core
    v.ellipsoid(13, 11, 27, 4, 3, 4, EXTRA)
    for side in (7, 19):
        v.ellipsoid(side, 11, 32, 3, 2, 7, BASE)      # arms / sleeves
        v.box(side - 1, side + 1, 8, 11, 24, 26, GLOW)  # claw embers
    # Smoke wisp trail instead of legs, tapering to the ground.
    for z in range(6, 22):
        r = max(1, (z - 4) // 5)
        v.ellipsoid(13, 11, z, r + 2, r + 1, 2, mix_dark(DARK, CLOTH, z))
    for i in range(5):
        v.put(9 + i * 2, 6 + (i % 2), 12 + i * 4, mix(DARK, GLOW, 0.4))
    return v


def forge_heart_warden() -> realm.Vox:
    # A broad armoured forge-keeper with a burning heart, apron and hammer.
    v = realm.Vox(30, 22, 46)
    v.box(9, 21, 7, 15, 20, 38, METAL)                # torso plate
    v.box(8, 22, 8, 14, 33, 38, DARK)                 # shoulders
    v.ellipsoid(15, 11, 30, 4, 3, 4, GLOW)            # burning heart core
    v.ellipsoid(15, 11, 30, 2, 2, 2, EXTRA)
    v.ellipsoid(15, 10, 41, 5, 4, 5, METAL)           # helm
    v.box(12, 18, 6, 8, 41, 43, GLOW)                 # visor glow
    v.box(10, 20, 5, 8, 22, 34, CLOTH)                # forge apron
    v.box(11, 13, 7, 11, 8, 20, DARK)                 # legs
    v.box(17, 19, 7, 11, 8, 20, DARK)
    v.box(10, 14, 5, 10, 6, 8, METAL)                 # boots
    v.box(16, 20, 5, 10, 6, 8, METAL)
    # Left arm and hammer.
    v.box(5, 9, 8, 12, 22, 34, METAL)
    v.box(4, 8, 8, 12, 17, 21, BASE)
    v.box(5, 7, 9, 11, 20, 32, CLOTH)                 # haft
    v.box(2, 10, 6, 13, 31, 35, METAL)                # hammer head
    v.box(3, 9, 7, 12, 32, 34, EXTRA)
    # Right arm and shield plate.
    v.box(21, 25, 8, 12, 22, 34, METAL)
    v.box(22, 27, 4, 8, 18, 32, DARK)
    v.box(23, 26, 3, 5, 21, 29, EXTRA)
    # Forge vents and rivets.
    for z in (24, 28, 32):
        v.box(11, 13, 6, 7, z, z + 1, GLOW)
        v.box(17, 19, 6, 7, z, z + 1, GLOW)
    return v


def mix(a, b, t):
    return tuple(realm.clamp(a[i] + (b[i] - a[i]) * t) for i in range(3))


def mix_dark(a, b, z):
    return mix(a, b, max(0.0, min(1.0, (z - 6) / 20)))


def write_animation(path: Path, family: str, root: str, boss: bool):
    if boss:
        clips = {
            "idle": (3.2, True, [(0.0, 0.0, 0.0, 0.0, 0.0), (0.8, 0.0, 1.4, 0.5, 7.0),
                                 (1.6, 0.0, 0.0, 0.0, 0.0), (2.4, 0.0, 1.4, 0.5, 7.0),
                                 (3.2, 0.0, 0.0, 0.0, 0.0)]),
            "walk": (1.3, True, [(0.0, 0.0, 0.0, 0.0, -16.0), (0.32, 0.25, 2.0, 0.1, 0.0),
                                 (0.65, 0.0, 0.0, 0.0, 16.0), (0.98, 0.25, 2.0, 0.1, 0.0),
                                 (1.3, 0.0, 0.0, 0.0, -16.0)]),
            "attack": (0.95, False, [(0.0, 0.0, 0.0, 0.0, 0.0), (0.24, -0.6, -18.0, 1.0, 34.0),
                                     (0.48, 1.4, 28.0, -0.6, -26.0), (0.7, 0.8, 10.0, 0.0, -8.0),
                                     (0.95, 0.0, 0.0, 0.0, 0.0)]),
            "death": (1.9, False, [(0.0, 0.0, 0.0, 0.0, 0.0), (0.5, -0.8, -15.0, 0.5, 12.0),
                                   (1.1, -2.0, -60.0, 1.2, 28.0), (1.6, -2.8, -96.0, 1.8, 38.0),
                                   (1.9, -3.0, -104.0, 2.0, 40.0)]),
        }
    else:
        clips = {
            "idle": (2.0, True, [(0.0, 0.0, 0.0, 0.0, 0.0), (0.5, 0.3, 0.4, 0.8, 2.0),
                                 (1.0, 0.0, 0.0, 0.0, 0.0), (1.5, -0.3, -0.4, -0.4, -2.0),
                                 (2.0, 0.0, 0.0, 0.0, 0.0)]),
            "walk": (0.8, True, [(0.0, 0.0, 0.0, 0.0, -20.0), (0.2, 0.15, 1.8, 0.06, 0.0),
                                 (0.4, 0.0, 0.0, 0.0, 20.0), (0.6, 0.15, 1.8, 0.06, 0.0),
                                 (0.8, 0.0, 0.0, 0.0, -20.0)]),
            "attack": (0.68, False, [(0.0, 0.0, 0.0, 0.0, 0.0), (0.18, -0.5, -12.0, -0.8, 20.0),
                                     (0.34, 1.0, 20.0, 1.2, -16.0), (0.5, 0.5, 6.0, 0.2, -4.0),
                                     (0.68, 0.0, 0.0, 0.0, 0.0)]),
            "death": (1.4, False, [(0.0, 0.0, 0.0, 0.0, 0.0), (0.4, -0.6, -12.0, -1.2, 14.0),
                                   (0.9, -1.6, -50.0, -4.0, 26.0), (1.2, -2.2, -82.0, -7.0, 36.0),
                                   (1.4, -2.5, -90.0, -8.0, 40.0)]),
        }
    lines = [
        f"// Generated Hearthwake animation set for family: {family}",
        "(",
        f'    family: "{family}",',
        f'    archetype: "{"boss" if boss else "biped"}",',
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
                f'                    bone: "{root}",',
                f"                    offset: ({round(fwd, 3)}, {round(bounce, 3)}, {round(swing * 0.02, 3)}),",
                f"                    rotation: ({round(tilt, 2)}, 0.0, {round(swing, 2)}),",
                "                    scale: (1.0, 1.0, 1.0),",
                "                ),",
            ]
        lines += ["            ],", "        ),"]
    lines += ["    ],", ")", ""]
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n".join(lines), encoding="utf-8", newline="\n")


def synth_sound(family: str, clip: str, variant: int, sr: int = 44100):
    import numpy as np

    if family == "hearthwake":
        pitch, dur, noise = 320.0, 0.55, 0.18
    else:
        pitch, dur, noise = 92.0, 1.25, 0.32
    if clip == "death":
        dur *= 1.25
    n = int(sr * dur)
    rng = np.random.default_rng(int.from_bytes(hashlib.md5(f"{family}:{clip}:{variant}".encode()).digest()[:8], "little"))
    t = np.arange(n, dtype=np.float32) / sr
    attack = {"idle": 0.08, "attack": 0.03, "hurt": 0.02, "death": 0.02}[clip]
    release = {"idle": 0.18, "attack": 0.12, "hurt": 0.1, "death": 0.4}[clip]
    env = np.clip(np.minimum(1.0, t / attack) * np.minimum(1.0, (dur - t) / release), 0.0, 1.0)
    f0 = pitch * (0.92 + 0.18 * variant)
    if clip == "attack":
        f0 *= 1.3
    if clip == "death":
        f0 *= 0.72
    sweep = 1.0 if family == "hearthwake" else 0.45
    freq = f0 * (1.0 + sweep * t / dur * (0.35 if clip == "idle" else 1.0))
    phase = 2 * np.pi * np.cumsum(freq) / sr
    if family == "hearthwake":
        tone = 0.7 * np.sin(phase) + 0.4 * np.sin(2.0 * phase) + 0.2 * np.sin(3.0 * phase)
        crackle = np.sign(np.sin(phase * 0.21)) * 0.18
        sig = tone + crackle
    else:
        tone = 0.8 * np.sin(phase) + 0.35 * np.sin(0.5 * phase) + 0.18 * np.sin(3.0 * phase)
        sig = 0.7 * tone + 0.3 * np.sign(np.sin(phase * 0.5))
    sig = sig + noise * rng.standard_normal(n).astype(np.float32) * np.linspace(1.0, 0.15, n)
    sig *= env
    peak = float(np.max(np.abs(sig))) or 1.0
    return (sig * 0.8 / peak).astype(np.float32)


def write_ogg(path: Path, samples):
    import numpy as np

    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as td:
        wav = Path(td) / "s.wav"
        pcm = np.clip(samples * 32767.0, -32768, 32767).astype("<i2")
        with wave.open(str(wav), "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(44100)
            w.writeframes(pcm.tobytes())
        subprocess.run(
            ["ffmpeg", "-y", "-loglevel", "error", "-i", str(wav), "-ac", "1",
             "-c:a", "libvorbis", "-q:a", "3", str(path)],
            check=True,
        )


def main():
    for name, model in (("kiln_wraith", kiln_wraith()), ("forge_heart_warden", forge_heart_warden())):
        model.save(VOXEL / f"{name}.vox")
        (TEXTURE / f"{name}.png").write_bytes(boss_texture(name))
        print(f"wrote {name}.vox and {name}.png")
    write_animation(ANIM / "hearthwake_boss.ron", "hearthwake_boss", "torso", True)
    write_animation(ANIM / "hearthbound_hearthwake.ron", "hearthbound_hearthwake", "root", False)
    for family in ("hearthwake", "hearthwake_boss"):
        for clip in ("idle", "attack", "hurt", "death"):
            variants = 2 if clip in ("idle", "attack") else 1
            for v in range(variants):
                name = f"{family}_{clip}_{v + 1}.ogg"
                write_ogg(SFX / name, synth_sound(family, clip, v))
        print(f"wrote {family} sounds")
    print("done")


if __name__ == "__main__":
    main()
