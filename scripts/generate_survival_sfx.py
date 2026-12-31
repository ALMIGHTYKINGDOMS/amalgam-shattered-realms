"""Generate the five original survival sound effects (plant, water, harvest,
cooking loop, cooking finish) as OGG Vorbis files using only the standard
library plus ffmpeg."""
from __future__ import annotations

import math
import random
import struct
import subprocess
import tempfile
import wave
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "assets" / "voxygen" / "audio" / "sfx" / "survival"
RATE = 44100


def envelope(t, dur, attack=0.01, release=0.08):
    if t < 0 or t > dur:
        return 0.0
    a = min(1.0, t / attack) if attack > 0 else 1.0
    r = min(1.0, (dur - t) / release) if release > 0 else 1.0
    return max(0.0, min(a, r))


def write_ogg(name: str, samples: list[float], loop: bool = False) -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    # Gentle fade at ends of one-shots; loops are generated periodic.
    peak = max(1e-6, max(abs(s) for s in samples))
    norm = [max(-1.0, min(1.0, s * 0.85 / peak)) for s in samples]
    with tempfile.TemporaryDirectory() as td:
        wav_path = Path(td) / f"{name}.wav"
        ogg_path = OUT / f"{name}.ogg"
        with wave.open(str(wav_path), "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(RATE)
            frames = bytearray()
            for s in norm:
                frames.extend(struct.pack("<h", int(s * 32767)))
            w.writeframes(bytes(frames))
        subprocess.run(
            [
                "ffmpeg", "-y", "-loglevel", "error", "-i", str(wav_path),
                "-c:a", "libvorbis", "-q:a", "4", str(ogg_path),
            ],
            check=True,
        )


def plant_sound():
    dur = 0.42
    n = int(RATE * dur)
    rng = random.Random(101)
    out = []
    noise = 0.0
    for i in range(n):
        t = i / RATE
        noise = noise * 0.86 + rng.uniform(-1.0, 1.0) * 0.14
        thud = math.sin(2 * math.pi * (110 - 55 * t / dur) * t) * math.exp(-t * 18) * 0.8
        rustle = noise * (0.35 + 0.35 * math.sin(2 * math.pi * 7 * t)) * envelope(t, dur, 0.02, 0.12)
        out.append((thud + rustle) * envelope(t, dur, 0.005, 0.08))
    return out


def water_sound():
    dur = 0.65
    n = int(RATE * dur)
    rng = random.Random(202)
    out = []
    noise = 0.0
    for i in range(n):
        t = i / RATE
        noise = noise * 0.78 + rng.uniform(-1.0, 1.0) * 0.22
        pour = noise * (0.5 + 0.25 * math.sin(2 * math.pi * 23 * t))
        drops = 0.0
        for k, start in enumerate((0.06, 0.16, 0.27, 0.39, 0.50)):
            dt = t - start
            if 0 <= dt < 0.05:
                f = 900 + k * 180
                drops += math.sin(2 * math.pi * f * dt) * math.exp(-dt * 70) * 0.4
        out.append((pour * 0.45 + drops) * envelope(t, dur, 0.015, 0.1))
    return out


def harvest_sound():
    dur = 0.48
    n = int(RATE * dur)
    rng = random.Random(303)
    out = []
    noise = 0.0
    for i in range(n):
        t = i / RATE
        noise = noise * 0.8 + rng.uniform(-1.0, 1.0) * 0.2
        snap = math.sin(2 * math.pi * (180 + 900 * math.exp(-t * 40)) * t) * math.exp(-t * 25) * 0.75
        rustle = noise * math.exp(-t * 5) * 0.5
        pluck = math.sin(2 * math.pi * 320 * t) * math.exp(-t * 12) * 0.25 if t > 0.12 else 0.0
        out.append((snap + rustle + pluck) * envelope(t, dur, 0.004, 0.1))
    return out


def cooking_loop_sound():
    # 1.5 seconds, periodic so it loops cleanly.
    dur = 1.5
    n = int(RATE * dur)
    rng = random.Random(404)
    out = []
    # Periodic noise via layered integer-cycle sines for a smooth simmer.
    for i in range(n):
        t = i / RATE
        simmer = (
            0.18 * math.sin(2 * math.pi * 3 * t)
            + 0.12 * math.sin(2 * math.pi * 5 * t + 0.7)
            + 0.07 * math.sin(2 * math.pi * 11 * t + 1.3)
        )
        bubbles = 0.0
        for k in range(4):
            bubble_t = ((t + k * 0.37) % dur)
            if bubble_t < 0.12:
                phase = bubble_t / 0.12
                bubbles += math.sin(2 * math.pi * (180 + k * 60) * bubble_t) * math.exp(-phase * 4) * 0.14
        out.append(simmer * 0.18 + bubbles)
    return out


def cooking_finish_sound():
    dur = 0.9
    n = int(RATE * dur)
    out = []
    for i in range(n):
        t = i / RATE
        bell = (
            math.sin(2 * math.pi * 880 * t) * math.exp(-t * 4.0) * 0.5
            + math.sin(2 * math.pi * 1320 * t) * math.exp(-t * 5.0) * 0.3
            + math.sin(2 * math.pi * 1760 * t) * math.exp(-t * 7.0) * 0.15
        )
        ding = math.sin(2 * math.pi * 660 * max(0.0, t - 0.16)) * math.exp(-max(0.0, t - 0.16) * 5.0) * 0.25 if t > 0.16 else 0.0
        out.append((bell + ding) * envelope(t, dur, 0.005, 0.25))
    return out


def main():
    write_ogg("plant", plant_sound())
    write_ogg("water", water_sound())
    write_ogg("harvest", harvest_sound())
    write_ogg("cooking_loop", cooking_loop_sound(), loop=True)
    write_ogg("cooking_finish", cooking_finish_sound())
    print("Generated 5 survival ogg files in", OUT)


if __name__ == "__main__":
    main()
