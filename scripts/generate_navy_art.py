#!/usr/bin/env python3
"""Generate original navy art and sea sound files (no reused assets).

Generates, from deterministic seeds:
- VOX models, textures, icons and animation sets for sail variants, cannon
  tiers, figureheads, dock/harbour props and the Pirate King's flagship;
- the Pirate King's crown drop icon;
- missing sea sound OGG files (reload, wave wash, rigging, boarding clash,
  Pirate King voice, ghost whisper, kraken and leviathan calls);
- assets/common/navy/custom_art.ron, assets/common/navy/audio.ron and
  assets/common/navy/pirate_king_lair.ron references.

Run from the repository root: python scripts/generate_navy_art.py
"""

from __future__ import annotations

import hashlib
import shutil
import struct
import subprocess
import tempfile
import wave
import zlib
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
VOXEL = ROOT / "assets/voxygen/voxel/npc/navy"
TEXTURE = ROOT / "assets/voxygen/texture/navy"
ANIM = ROOT / "assets/common/navy/animations"
ICONS = ROOT / "assets/voxygen/element/items/navy"
SFX = ROOT / "assets/voxygen/audio/sfx/navy"
NAVY = ROOT / "assets/common/navy"
FFMPEG_FALLBACK = Path(
    r"C:/Users/David/.config/freebuff-desktop/runtimes/ffmpeg/b6.1.1/win32-x64/ffmpeg.exe"
)

# id, kind, primary RGB
NEW_ART = [
    ("sail_patched", "sail", (176, 142, 92)),
    ("sail_royal", "sail", (48, 86, 170)),
    ("sail_ghost", "sail", (120, 230, 224)),
    ("cannon_iron", "cannon", (96, 104, 112)),
    ("cannon_bronze", "cannon", (186, 128, 54)),
    ("cannon_obsidian", "cannon", (52, 44, 70)),
    ("figurehead_mermaid", "figurehead", (64, 172, 160)),
    ("figurehead_kraken", "figurehead", (140, 72, 92)),
    ("figurehead_ghost", "figurehead", (150, 226, 236)),
    ("dock_jetty", "prop", (120, 92, 58)),
    ("harbour_crane", "prop", (138, 102, 62)),
    ("harbour_crate", "prop", (158, 124, 76)),
    ("harbour_tavern_sign", "prop", (188, 144, 64)),
    ("pirate_king_ship", "flagship", (150, 30, 44)),
]

NEW_SOUNDS = [
    ("CannonReload", "cannon_reload", "cannon reload ratchet and rammer", "ships"),
    ("WaveWash", "wave_wash", "wave wash against the hull", "ships and coast"),
    ("Rigging", "rigging", "rope rigging and block creak", "ships"),
    ("BoardingClash", "boarding_clash", "steel and timber boarding clash", "boarding"),
    ("PirateKingVoice", "pirate_king_voice", "Pirate King voice line", "pirate king"),
    ("GhostWhisper", "ghost_whisper", "ghost ship whisper", "ghost ship"),
    ("KrakenCall", "kraken_call", "kraken deep call", "kraken"),
    ("LeviathanCall", "leviathan_call", "leviathan horn call", "leviathan"),
]


def seed_int(text: str, mod: int = 2**31 - 1) -> int:
    return int.from_bytes(hashlib.md5(text.encode()).digest()[:4], "little") % mod


def clamp(v: float) -> int:
    return max(0, min(255, int(v)))


class Vox:
    def __init__(self, sx: int, sy: int, sz: int, q: int = 8):
        self.size = (sx, sy, sz)
        self.voxels: dict[tuple[int, int, int], tuple[int, int, int]] = {}
        self.q = q

    def put(self, x, y, z, rgb):
        sx, sy, sz = self.size
        if 0 <= x < sx and 0 <= y < sy and 0 <= z < sz:
            q = self.q
            self.voxels[(int(x), int(y), int(z))] = tuple(
                max(q, min(255, (int(c) // q) * q)) for c in rgb
            )

    def box(self, x0, x1, y0, y1, z0, z1, rgb):
        for y in range(int(y0), int(y1)):
            for z in range(int(z0), int(z1)):
                for x in range(int(x0), int(x1)):
                    self.put(x, y, z, rgb(x, y, z) if callable(rgb) else rgb)

    def ellipsoid(self, cx, cy, cz, rx, ry, rz, rgb):
        sx, sy, sz = self.size
        for y in range(max(0, int(cy - ry)), min(sy, int(cy + ry) + 1)):
            for z in range(max(0, int(cz - rz)), min(sz, int(cz + rz) + 1)):
                for x in range(max(0, int(cx - rx)), min(sx, int(cx + rx) + 1)):
                    if ((x - cx) / max(rx, 0.01)) ** 2 + (
                        (y - cy) / max(ry, 0.01)
                    ) ** 2 + ((z - cz) / max(rz, 0.01)) ** 2 <= 1.0:
                        self.put(x, y, z, rgb(x, y, z) if callable(rgb) else rgb)

    def save(self, path: Path):
        path.parent.mkdir(parents=True, exist_ok=True)
        colors = sorted(set(self.voxels.values()))
        if len(colors) > 254:
            q = self.q * 2
            self.voxels = {
                k: tuple(max(q, min(255, (c // q) * q)) for c in v)
                for k, v in self.voxels.items()
            }
            colors = sorted(set(self.voxels.values()))
        index = {c: i + 1 for i, c in enumerate(colors)}
        payload = bytearray()
        for (x, y, z), c in sorted(self.voxels.items()):
            payload.extend((x, y, z, index[c]))
        palette = [(0, 0, 0, 0)] + [c + (255,) for c in colors]
        palette += [(0, 0, 0, 0)] * (256 - len(palette))

        def chunk(name, content=b"", children=b""):
            return name + struct.pack("<II", len(content), len(children)) + content + children

        main = chunk(
            b"MAIN",
            children=chunk(b"SIZE", struct.pack("<iii", *self.size))
            + chunk(b"XYZI", struct.pack("<I", len(self.voxels)) + bytes(payload))
            + chunk(b"RGBA", b"".join(bytes(c) for c in palette)),
        )
        path.write_bytes(b"VOX " + struct.pack("<I", 150) + main)


def png_chunk(name: bytes, data: bytes) -> bytes:
    return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data) & 0xFFFFFFFF)


def write_png(path: Path, w: int, h: int, rgb: np.ndarray):
    path.parent.mkdir(parents=True, exist_ok=True)
    raw = b"".join(b"\x00" + rgb[y].astype(np.uint8).tobytes() for y in range(h))
    data = (
        b"\x89PNG\r\n\x1a\n"
        + png_chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
        + png_chunk(b"IDAT", zlib.compress(raw, 9))
        + png_chunk(b"IEND", b"")
    )
    path.write_bytes(data)


def make_texture(art_id: str, color: tuple[int, int, int], size: int = 256) -> np.ndarray:
    rng = np.random.default_rng(seed_int(art_id))
    arr = np.zeros((size, size, 3), dtype=np.int32)
    base = np.array(color, dtype=np.int32)
    ys, xs = np.mgrid[0:size, 0:size]
    wave = (np.sin(xs / 13.0 + seed_int(art_id, 31)) + np.cos(ys / 17.0)) * 14.0
    noise = rng.integers(-18, 19, size=(size, size))
    for c in range(3):
        arr[:, :, c] = np.clip(base[c] + wave + noise, 0, 255)
    # Plank seams and rivets so every sheet reads as a real material.
    arr[(ys % 32) < 2] = np.clip(base * 0.62, 0, 255)
    arr[np.broadcast_to((xs % 48) < 2, (size, size))] = np.clip(base * 0.7, 0, 255)
    riv = ((xs % 32 == 16) & (ys % 32 == 16))
    arr[riv] = np.clip(base * 1.25 + 30, 0, 255)
    return arr.astype(np.uint8)


def make_icon(art_id: str, color: tuple[int, int, int], size: int = 64) -> np.ndarray:
    rng = np.random.default_rng(seed_int("icon:" + art_id))
    arr = np.full((size, size, 3), 18, dtype=np.int32)
    base = np.array(color, dtype=np.int32)
    cx, cy = size // 2, size // 2
    ys, xs = np.mgrid[0:size, 0:size]
    # Unique diamond-badge silhouette with a seeded emblem inside.
    mask = (np.abs(xs - cx) + np.abs(ys - cy)) <= 25
    arr[mask] = np.clip(base * 0.55, 0, 255)
    inner = (np.abs(xs - cx) + np.abs(ys - cy)) <= 19
    arr[inner] = np.clip(base, 0, 255)
    for _ in range(9):
        px, py = int(rng.integers(18, 46)), int(rng.integers(18, 46))
        w, h = int(rng.integers(2, 5)), int(rng.integers(2, 5))
        arr[py : py + h, px : px + w] = np.clip(base * 1.25 + 18, 0, 255)
    edge = (np.abs(xs - cx) + np.abs(ys - cy)) == 20
    arr[edge] = np.clip(base * 1.4 + 20, 0, 255)
    return arr.astype(np.uint8)


def build_model(art_id: str, kind: str, color: tuple[int, int, int]) -> Vox:
    rng = np.random.default_rng(seed_int("vox:" + art_id))
    base = np.array(color, dtype=np.int32)
    dark = np.clip(base * 0.55, 0, 255).astype(int)
    light = np.clip(base * 1.3 + 25, 0, 255).astype(int)
    gold = np.array((214, 172, 66), dtype=int)
    if kind == "sail":
        v = Vox(44, 32, 56)
        v.box(20, 24, 2, 30, 2, 54, dark)  # mast
        v.box(8, 36, 5, 8, 30, 34, dark)  # yard
        for y in range(9, 13):
            for x in range(8, 36):
                if art_id == "sail_patched" and (x < 15 or x > 29) and y > 10:
                    continue
                shade = light if (x + y) % 5 else base
                if art_id == "sail_ghost" and (x + y) % 3 == 0:
                    shade = (210, 255, 250)
                if art_id == "sail_royal" and 16 <= x <= 28 and 9 <= y <= 11:
                    shade = gold
                v.put(x, y, 10 + (x // 3) % 4, shade)
        # rigging lines
        for z in range(12, 54, 3):
            v.box(10, 34, 14, 16, z, z + 2, dark)
        return v
    if kind == "cannon":
        v = Vox(40, 26, 24)
        v.box(6, 34, 2, 20, 2, 8, dark)  # carriage
        v.box(10, 16, 8, 18, 2, 10, (84, 62, 42))
        v.box(28, 36, 8, 18, 2, 10, (84, 62, 42))
        v.box(8, 36, 10, 18, 7, 15, base)  # barrel
        v.box(9, 35, 11, 17, 3, 12, base)
        v.box(34, 39, 8, 20, 6, 16, dark)  # muzzle
        v.box(4, 9, 12, 16, 4, 12, dark)  # cascabel
        v.box(14, 18, 4, 8, 13, 17, light)
        v.box(24, 28, 4, 8, 13, 17, light)
        if art_id == "cannon_bronze":
            v.box(16, 28, 10, 18, 15, 17, gold)
        if art_id == "cannon_obsidian":
            v.box(16, 28, 10, 18, 15, 17, (120, 92, 180))
        return v
    if kind == "figurehead":
        v = Vox(36, 30, 44)
        v.box(4, 12, 2, 28, 2, 34, (92, 70, 46))  # stem
        v.ellipsoid(20, 12, 24, 10, 9, 12, base)  # head/body
        if art_id == "figurehead_mermaid":
            v.ellipsoid(26, 13, 22, 7, 6, 7, (226, 190, 150))
            for i in range(4):
                v.box(8, 18, 5, 9, 10 + i * 6, 14 + i * 6, gold)
            v.box(14, 18, 4, 8, 30, 38, light)
        elif art_id == "figurehead_kraken":
            for i in range(5):
                z = 4 + i * 7
                v.box(8 + i, 20 + i, 2, 8, z, z + 5, base)
                v.box(6 + i, 10 + i, 6, 12, z, z + 3, light)
            v.box(26, 32, 10, 16, 30, 36, (240, 236, 220))
        else:
            v.ellipsoid(25, 14, 25, 6, 5, 6, (220, 250, 250))
            v.box(26, 30, 11, 14, 28, 34, dark)
            for i in range(3):
                v.box(12, 18, 5, 9, 12 + i * 8, 16 + i * 8, light)
        return v
    if kind == "prop":
        if art_id == "dock_jetty":
            v = Vox(64, 22, 20)
            v.box(2, 62, 4, 10, 4, 8, base)  # deck planks
            for z in range(4, 8, 2):
                v.box(2, 62, 9, 12, z, z + 1, dark)
            for x in (6, 22, 38, 56):
                v.box(x, x + 5, 2, 18, 0, 5, dark)
                v.box(x, x + 5, 12, 18, 9, 13, (94, 72, 46))
            v.box(2, 62, 4, 8, 12, 16, light)
        elif art_id == "harbour_crane":
            v = Vox(48, 34, 52)
            v.box(4, 10, 2, 32, 2, 46, dark)  # post
            v.box(6, 36, 22, 28, 42, 46, base)  # boom
            v.box(32, 52, 22, 26, 0, 44, base)  # jib
            for z in range(8, 46, 6):
                v.box(8, 14, 8, 24, z, z + 3, light)
            v.box(4, 14, 16, 20, 24, 28, (214, 172, 66))
            v.box(40, 43, 28, 34, 4, 12, dark)
            v.box(37, 46, 4, 10, 2, 8, (120, 92, 58))
        elif art_id == "harbour_crate":
            v = Vox(40, 30, 38)
            v.box(3, 19, 3, 15, 2, 16, base)
            v.box(20, 37, 3, 15, 2, 16, light)
            v.box(8, 33, 16, 27, 2, 16, base)
            v.box(4, 18, 4, 14, 18, 26, light)
            for x0, x1 in ((3, 19), (20, 37)):
                v.box(x0, x1, 15, 17, 2, 16, dark)
                v.box(x0, x1, 3, 15, 15, 17, dark)
            v.box(10, 30, 27, 31, 2, 14, gold)
        else:
            v = Vox(42, 28, 48)
            v.box(4, 9, 2, 26, 2, 42, dark)
            v.box(6, 38, 18, 24, 28, 36, base)  # sign board
            v.box(8, 36, 24, 26, 30, 34, gold)
            v.box(12, 32, 11, 14, 12, 40, light)
            v.box(0, 8, 12, 20, 22, 27, (196, 60, 52))  # lantern
            v.box(3, 38, 16, 20, 38, 41, dark)
            v.box(18, 23, 26, 44, 4, 8, (120, 92, 58))
        return v
    # Pirate King flagship: black and gold galleon with high stern castle.
    v = Vox(76, 34, 58)
    hull_dark = (34, 26, 34)
    hull_mid = (92, 34, 42)
    v.box(6, 70, 4, 16, 10, 28, hull_dark)
    v.box(2, 74, 12, 20, 8, 30, hull_mid)
    v.box(60, 76, 16, 30, 10, 40, hull_dark)  # stern castle
    v.box(62, 72, 24, 30, 20, 38, gold)
    v.box(4, 14, 14, 22, 12, 34, hull_mid)  # bow
    v.box(14, 18, 20, 30, 38, 42, gold)  # figurehead crown
    for x in (18, 36, 54):
        v.box(x, x + 4, 2, 34, 26, 52, (64, 44, 36))  # masts
        for z in range(30, 46, 4):
            v.box(x - 12, x + 16, 20, 23, z, z + 2, hull_dark)
        v.box(x - 10, x + 14, 23, 26, 28, 47, (104, 34, 48))
        v.box(x, x + 4, 26, 36, 24, 54, gold)
    for x in range(10, 68, 6):
        v.box(x, x + 2, 20, 23, 24, 26, gold)
    for z in range(10, 30, 5):
        v.box(70, 75, 15, 19, z, z + 3, (232, 196, 86))
    v.box(36, 40, 34, 40, 44, 48, (230, 210, 170))
    return v


def animation_ron(art_id: str) -> str:
    lines = [
        f"// Generated navy animation set for {art_id}. Clips: idle, move, attack, hit, death.",
        "(",
        f'    family: "navy_{art_id}",',
        f'    archetype: "{art_id}",',
        "    clips: [",
    ]
    clips = [
        ("idle", 2.4, True, (0.0, 0.0, 0.0), (0.0, 0.0, 0.0), (0.0, 0.0, 0.15), (0.0, 0.0, 2.0)),
        ("move", 1.2, True, (0.0, 0.0, 0.0), (0.0, 0.0, 0.0), (0.35, 0.0, 0.2), (0.0, 4.0, 6.0)),
        ("attack", 0.8, False, (0.0, 0.0, 0.0), (0.0, 0.0, 0.0), (0.6, 0.0, 0.0), (0.0, -8.0, 0.0)),
        ("hit", 0.6, False, (0.0, 0.0, 0.0), (0.0, 0.0, 0.0), (-0.25, 0.0, 0.1), (3.0, 0.0, 0.0)),
        ("death", 1.6, False, (0.0, 0.0, 0.0), (0.0, 0.0, 0.0), (0.0, 0.0, -0.4), (0.0, 0.0, -14.0)),
    ]
    for clip, duration, looped, o0, r0, o1, r1 in clips:
        lines += [
            "        (",
            f'            clip: "{clip}",',
            f"            duration: {duration:.2f},",
            f"            looped: {'true' if looped else 'false'},",
            "            keyframes: [",
        ]
        rows = [(0.0, o0, r0), (duration * 0.5, o1, r1), (duration, o0, r0)]
        for t, off, rot in rows:
            lines += [
                "                (",
                f"                    time: {t:.2f},",
                '                    bone: "body",',
                f"                    offset: ({off[0]:.2f}, {off[1]:.2f}, {off[2]:.2f}),",
                f"                    rotation: ({rot[0]:.2f}, {rot[1]:.2f}, {rot[2]:.2f}),",
                "                    scale: (1.00, 1.00, 1.00),",
                "                ),",
            ]
        lines += ["            ],", "        ),"]
    lines += ["    ],", ")", ""]
    return "\n".join(lines)


def sound_samples(name: str) -> np.ndarray:
    sr = 22050
    dur = 1.8
    n = int(sr * dur)
    t = np.arange(n, dtype=np.float32) / sr
    rng = np.random.default_rng(seed_int("sfx:" + name))
    noise = rng.standard_normal(n).astype(np.float32)
    if name == "cannon_reload":
        x = np.zeros(n, dtype=np.float32)
        for k in range(5):
            i0 = int((0.12 + k * 0.31) * sr)
            ln = int(0.14 * sr)
            tt = np.arange(ln, dtype=np.float32) / sr
            click = np.sin(2 * np.pi * (280 + 60 * k) * tt) * np.exp(-tt * 28)
            ratchet = noise[i0 : i0 + ln] * np.exp(-tt * 40) * 0.7
            x[i0 : i0 + ln] += (click + ratchet) * (0.9 - 0.08 * k)
        x += np.sin(2 * np.pi * 66 * t) * np.clip(t - 0.8, 0, 1) * np.exp(-(t - 0.8).clip(0) * 6) * 0.35
    elif name == "wave_wash":
        swell = (0.4 + 0.6 * np.sin(2 * np.pi * 0.55 * t - 0.7) ** 2).astype(np.float32)
        x = noise * swell * 0.6
        spec = np.fft.rfft(x)
        freqs = np.fft.rfftfreq(n, 1 / sr)
        spec *= np.clip((freqs - 80) / 300, 0, 1) * np.clip((2600 - freqs) / 1400, 0, 1)
        x = np.fft.irfft(spec, n=n).astype(np.float32)
    elif name == "rigging":
        x = np.zeros(n, dtype=np.float32)
        for k in range(4):
            f = 150 + 35 * k
            wobble = np.sin(2 * np.pi * (f + 22 * np.sin(2 * np.pi * 0.7 * t)) * t)
            x += wobble * np.sin(2 * np.pi * (0.21 + 0.07 * k) * t).clip(0, 1) * 0.3
        x += noise * 0.15 * (0.5 + 0.5 * np.sin(2 * np.pi * 0.5 * t))
    elif name == "boarding_clash":
        x = np.zeros(n, dtype=np.float32)
        for k in range(6):
            i0 = int((0.08 + k * 0.27) * sr)
            ln = int(0.35 * sr)
            tt = np.arange(ln, dtype=np.float32) / sr
            ring = sum(np.sin(2 * np.pi * f * tt) for f in (620, 910, 1430, 1870)) * np.exp(-tt * 11)
            boom = noise[i0 : i0 + ln] * np.exp(-tt * 18) * 0.6
            x[i0 : i0 + ln] += (ring * 0.25 + boom) * (0.9 - 0.1 * k)
    elif name == "pirate_king_voice":
        f0 = 82 + 10 * np.sin(2 * np.pi * 1.4 * t)
        phase = 2 * np.pi * np.cumsum(f0) / sr
        x = sum(np.sin(k * phase) / k for k in range(1, 7)) * 0.55
        x *= 0.55 + 0.45 * np.sign(np.sin(2 * np.pi * 4.5 * t))
        x += noise * 0.12 * np.sign(np.sin(2 * np.pi * 3.0 * t))
        env = np.minimum(1, t / 0.12) * np.minimum(1, (dur - t) / 0.25)
        x *= np.clip(env, 0, 1)
    elif name == "ghost_whisper":
        x = noise * (0.3 + 0.3 * np.sin(2 * np.pi * 1.1 * t) ** 2)
        spec = np.fft.rfft(x)
        freqs = np.fft.rfftfreq(n, 1 / sr)
        spec *= np.clip((freqs - 800) / 700, 0, 1) * np.clip((4200 - freqs) / 1200, 0, 1)
        x = np.fft.irfft(spec, n=n).astype(np.float32)
        x *= 0.6 + 0.4 * np.sin(2 * np.pi * 6.5 * t)
    elif name == "kraken_call":
        f0 = 48 + 12 * np.sin(2 * np.pi * 0.6 * t)
        phase = 2 * np.pi * np.cumsum(f0) / sr
        x = np.sin(phase) + 0.45 * np.sin(2 * phase) + 0.25 * np.sin(3 * phase)
        x *= 0.5 + 0.5 * np.sin(2 * np.pi * 7 * t) ** 2
        x += noise * 0.22 * (0.5 + 0.5 * np.sin(2 * np.pi * 2.5 * t))
        env = np.minimum(1, t / 0.25) * np.minimum(1, (dur - t) / 0.4)
        x *= np.clip(env, 0, 1)
    else:  # leviathan_call
        f0 = 34 + 6 * np.sin(2 * np.pi * 0.35 * t)
        phase = 2 * np.pi * np.cumsum(f0) / sr
        x = np.sin(phase) + 0.5 * np.sin(2.0 * phase) + 0.2 * np.sin(0.5 * phase)
        x += noise * 0.1 * np.clip(np.sin(2 * np.pi * 0.45 * t), 0, 1)
        env = np.minimum(1, t / 0.4) * np.minimum(1, (dur - t) / 0.5)
        x *= np.clip(env, 0, 1)
    peak = float(np.max(np.abs(x))) or 1.0
    return (x * 0.82 / peak).astype(np.float32)


def write_ogg(path: Path, samples: np.ndarray):
    path.parent.mkdir(parents=True, exist_ok=True)
    ffmpeg = shutil.which("ffmpeg") or (str(FFMPEG_FALLBACK) if FFMPEG_FALLBACK.exists() else "ffmpeg")
    sr = 22050
    with tempfile.TemporaryDirectory() as td:
        wav = Path(td) / "s.wav"
        pcm = np.clip(samples * 32767.0, -32768, 32767).astype("<i2")
        with wave.open(str(wav), "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(sr)
            w.writeframes(pcm.tobytes())
        subprocess.run(
            [ffmpeg, "-y", "-loglevel", "error", "-i", str(wav), "-ac", "1",
             "-c:a", "libvorbis", "-q:a", "3", str(path)],
            check=True,
        )


CUSTOM_ART = [
    ("sail_patched", "sail", (176, 142, 92)),
    ("sail_royal", "sail", (48, 86, 170)),
    ("sail_ghost", "sail", (120, 230, 224)),
    ("cannon_iron", "cannon", (96, 104, 112)),
    ("cannon_bronze", "cannon", (186, 128, 54)),
    ("cannon_obsidian", "cannon", (52, 44, 70)),
    ("figurehead_mermaid", "figurehead", (64, 172, 160)),
    ("figurehead_kraken", "figurehead", (140, 72, 92)),
    ("figurehead_ghost", "figurehead", (150, 226, 236)),
    ("dock_jetty", "prop", (120, 92, 58)),
    ("harbour_crane", "prop", (138, 102, 62)),
    ("harbour_crate", "prop", (158, 124, 76)),
    ("harbour_tavern_sign", "prop", (188, 144, 64)),
    ("pirate_king_ship", "flagship", (150, 30, 44)),
]

OLD_SOUNDS = [
    ("CannonFire", "cannon_fire", "ship broadside cannon fire", "ships"),
    ("HullHit", "hull_hit", "cannon ball hits the hull", "ships"),
    ("HullCreak", "creak_wood", "wooden hull creak", "ships"),
    ("SailFlap", "sail_flap", "sail flap in the wind", "ships"),
    ("WaterLapping", "water_lapping", "water lapping at the hull", "ships and harbour"),
    ("CrewShout", "crew_shout", "crew shout and orders", "ships and harbour"),
    ("SeaSerpentRoar", "serpent_roar", "sea serpent roar", "sea serpent"),
    ("MermaidSong", "mermaid_song", "mermaid song", "mermaid"),
    ("GhostShipBell", "ghost_ship_bell", "ghost ship bell", "ghost ship"),
    ("PirateKingTheme", "pirate_king_theme", "Pirate King theme", "pirate king"),
]


def main():
    # New art files
    for art_id, kind, color in NEW_ART:
        model = build_model(art_id, kind, color)
        model.save(VOXEL / f"{art_id}.vox")
        write_png(TEXTURE / f"{art_id}.png", 256, 256, make_texture(art_id, color))
        write_png(ICONS / f"{art_id}.png", 64, 64, make_icon(art_id, color))
        (ANIM / f"{art_id}.ron").write_text(animation_ron(art_id), encoding="utf-8")
    # Pirate King crown drop icon (unique item)
    write_png(ICONS / "pirate_king_crown.png", 64, 64, make_icon("pirate_king_crown", (224, 180, 58)))
    # New sound files
    for _, file_stem, _, _ in NEW_SOUNDS:
        write_ogg(SFX / f"{file_stem}.ogg", sound_samples(file_stem))

    # Custom art manifest with all 14 new entries.
    lines = [
        "// Original custom navy art: sail variants, cannons, figureheads, dock",
        "// and harbour props, and the Pirate King's own flagship.",
        "(",
        "    entries: [",
    ]
    for art_id, kind, color in CUSTOM_ART:
        lines += [
            "        (",
            f'            id: "{art_id}",',
            f'            kind: "{kind}",',
            f'            model: "npc.navy.{art_id}",',
            f'            model_file: "assets/voxygen/voxel/npc/navy/{art_id}.vox",',
            f'            texture_file: "assets/voxygen/texture/navy/{art_id}.png",',
            f'            animation_file: "assets/common/navy/animations/{art_id}.ron",',
            f'            icon_file: "assets/voxygen/element/items/navy/{art_id}.png",',
            f"            primary_color: ({color[0]}, {color[1]}, {color[2]}),",
            "        ),",
        ]
    lines += ["    ],", ")", ""]
    (NAVY / "custom_art.ron").write_text("\n".join(lines), encoding="utf-8")

    # Full audio manifest: all 18 sea sound events.
    sound_lines = [
        "// Sea sound events. All files are original synthesized OGG Vorbis.",
        "(",
        "    sounds: [",
    ]
    entries = []
    for event, file_stem, usage, _ in OLD_SOUNDS:
        entries.append((event, file_stem, usage))
    for event, file_stem, usage, _ in NEW_SOUNDS:
        entries.append((event, file_stem, usage))
    for event, file_stem, usage in entries:
        sound_lines += [
            "        (",
            f'            event: "{event}",',
            f'            asset: "voxygen.audio.sfx.navy.{file_stem}",',
            f'            file: "assets/voxygen/audio/sfx/navy/{file_stem}.ogg",',
            f'            usage: "{usage}",',
            "        ),",
        ]
    sound_lines += ["    ],", ")", ""]
    (NAVY / "audio.ron").write_text("\n".join(sound_lines), encoding="utf-8")

    # Update Pirate King lair flagship references to his own art and crown drop.
    lair = (NAVY / "pirate_king_lair.ron").read_text(encoding="utf-8")
    lair = lair.replace(
        'flagship: "Galleon",',
        'flagship: "PirateKingFlagship",\n'
        '        flagship_model: "npc.navy.pirate_king_ship",\n'
        '        flagship_model_file: "assets/voxygen/voxel/npc/navy/pirate_king_ship.vox",\n'
        '        flagship_texture_file: "assets/voxygen/texture/navy/pirate_king_ship.png",\n'
        '        flagship_animation_file: "assets/common/navy/animations/pirate_king_ship.ron",',
    )
    lair = lair.replace(
        '            "common.items.navy.crew_relic",\n        ],\n    ),\n    island:',
        '            "common.items.navy.crew_relic",\n'
        '            "common.items.navy.pirate_king_crown",\n        ],\n    ),\n    island:',
    )
    if "pirate_king_crown" not in lair.split("island:")[0]:
        raise RuntimeError("failed to add crown drop to pirate_king_lair.ron")
    (NAVY / "pirate_king_lair.ron").write_text(lair, encoding="utf-8")
    print(f"Wrote {len(NEW_ART)} art entries and {len(NEW_SOUNDS)} new sounds.")


if __name__ == "__main__":
    main()
