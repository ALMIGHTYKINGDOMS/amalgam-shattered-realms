#!/usr/bin/env python3
"""Generate original CC0 ambience loops for Amalgam 3D overworld audio.

All sounds are procedural synthesis from scratch (no samples, no third-party
audio). Files are written as small mono OGG Vorbis loops to
assets/voxygen/audio/ambience/ and documented in docs/amalgam/AUDIO_CREDITS.md.
"""

from __future__ import annotations

import subprocess
import tempfile
import wave
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "voxygen" / "audio" / "ambience"
SR = 44100


def fade_loop(x: np.ndarray, seconds: float = 1.0) -> np.ndarray:
    """Crossfade the tail into the head so the clip loops without a seam."""
    n = len(x)
    f = min(int(seconds * SR), n // 4)
    if f <= 0:
        return x
    t = np.linspace(0.0, 1.0, f, dtype=np.float32)
    head = x[:f] * t + x[n - f :] * (1.0 - t)
    return np.concatenate([head, x[f : n - f]]).astype(np.float32)


def normalize(x: np.ndarray, peak: float = 0.7) -> np.ndarray:
    p = float(np.max(np.abs(x))) or 1.0
    return (x * (peak / p)).astype(np.float32)


def band_noise(n: int, rng: np.random.Generator, lo: float, hi: float) -> np.ndarray:
    """White noise shaped in the frequency domain to a soft band."""
    spec = np.fft.rfft(rng.standard_normal(n).astype(np.float64))
    freqs = np.fft.rfftfreq(n, 1.0 / SR)
    mask = np.zeros_like(freqs)
    if hi > lo:
        mask = np.clip((freqs - lo) / max(1.0, (hi - lo) * 0.25), 0.0, 1.0) * np.clip(
            (hi - freqs) / max(1.0, (hi - lo) * 0.25), 0.0, 1.0
        )
    x = np.fft.irfft(spec * mask, n=n)
    return (x / (np.max(np.abs(x)) or 1.0)).astype(np.float32)


def lowpass(x: np.ndarray, alpha: float) -> np.ndarray:
    out = np.empty_like(x)
    acc = 0.0
    for i, v in enumerate(x):
        acc += alpha * (float(v) - acc)
        out[i] = acc
    return out


def wind_bed(seconds: float, seed: int, lo: float, hi: float, gust: float) -> np.ndarray:
    rng = np.random.default_rng(seed)
    n = int(seconds * SR)
    t = np.arange(n, dtype=np.float32) / SR
    base = band_noise(n, rng, lo, hi)
    slow = 0.55 + 0.45 * np.sin(2 * np.pi * (0.07 + 0.02 * (seed % 3)) * t)
    gust_wave = np.clip(
        0.6 + 0.4 * np.sin(2 * np.pi * 0.13 * t + seed) + 0.2 * np.sin(2 * np.pi * 0.31 * t),
        0.0,
        1.2,
    )
    howl = band_noise(n, rng, 300.0, 700.0) * (0.25 * gust * gust_wave)
    body = band_noise(n, rng, lo * 2.0, hi * 1.5) * (0.35 * slow)
    return normalize(fade_loop(base * (0.55 + gust * gust_wave) + body + howl, 1.2), 0.65)


def chirp(t: np.ndarray, f0: float, f1: float, dur: float, vib: float = 0.0) -> np.ndarray:
    env = np.sin(np.pi * np.clip(t / dur, 0.0, 1.0)) ** 1.5
    f = f0 + (f1 - f0) * (t / dur) + vib * np.sin(2 * np.pi * 30.0 * t)
    return (np.sin(2 * np.pi * np.cumsum(f) / SR) * env).astype(np.float32)


def forest_birds(variant: int) -> np.ndarray:
    rng = np.random.default_rng(100 + variant)
    n = int(12.0 * SR)
    x = np.zeros(n, dtype=np.float32)
    bed = band_noise(n, rng, 250.0, 3500.0) * 0.06
    x += bed
    motifs = [
        [(2600, 4200, 0.09), (2800, 4700, 0.08)],
        [(1700, 2500, 0.22), (2300, 1800, 0.18)],
        [(3200, 3500, 0.04), (3500, 3100, 0.04), (3300, 3700, 0.05)],
        [(620, 780, 0.5), (700, 560, 0.55)],
    ]
    motif = motifs[variant % len(motifs)]
    times = np.linspace(0.6, 9.8, 7 + variant)
    for k, start in enumerate(times):
        start += float(rng.uniform(-0.25, 0.25))
        if start < 0.2:
            continue
        for j, (f0, f1, dur) in enumerate(motif):
            t0 = start + j * (dur + 0.03)
            i0 = int(t0 * SR)
            ln = int(dur * SR)
            if i0 + ln >= n:
                break
            c = chirp(np.arange(ln, dtype=np.float32) / SR, f0, f1, dur, 90.0)
            gain = 0.5 * (0.6 + 0.4 * rng.random()) * (1.0 - k * 0.07)
            x[i0 : i0 + ln] += c * gain
            # soft echo
            e0 = i0 + int(0.14 * SR)
            if e0 + ln < n:
                x[e0 : e0 + ln] += c * gain * 0.28
    return normalize(fade_loop(x, 1.0), 0.55)


def mountain_wind() -> np.ndarray:
    rng = np.random.default_rng(202)
    n = int(14.0 * SR)
    t = np.arange(n, dtype=np.float32) / SR
    slow = 0.55 + 0.45 * np.sin(2 * np.pi * 0.06 * t)
    base = band_noise(n, rng, 90.0, 520.0) * (0.65 + 0.35 * slow)
    body = band_noise(n, rng, 180.0, 900.0) * 0.3
    # thin high whistle that comes and goes over ridges
    whistle = band_noise(n, rng, 900.0, 1500.0) * (0.18 * np.clip(np.sin(2 * np.pi * 0.09 * t), 0.0, 1.0))
    return normalize(fade_loop(base + body + whistle, 1.2), 0.6)


def lake_water() -> np.ndarray:
    rng = np.random.default_rng(301)
    n = int(12.0 * SR)
    t = np.arange(n, dtype=np.float32) / SR
    lap = 0.45 + 0.35 * np.sin(2 * np.pi * 0.22 * t) + 0.2 * np.sin(2 * np.pi * 0.37 * t + 1.3)
    low = band_noise(n, rng, 180.0, 900.0) * (0.55 * np.clip(lap, 0.1, 1.0))
    ripple = band_noise(n, rng, 1500.0, 4200.0) * (0.16 * np.clip(lap, 0.0, 1.0))
    return normalize(fade_loop(low + ripple, 1.2), 0.55)


def cave_drips() -> np.ndarray:
    rng = np.random.default_rng(401)
    n = int(12.0 * SR)
    x = band_noise(n, rng, 40.0, 300.0) * 0.08
    for _ in range(14):
        i0 = int(rng.uniform(0.3, 11.0) * SR)
        dur = 0.11
        ln = int(dur * SR)
        if i0 + ln >= n:
            continue
        t = np.arange(ln, dtype=np.float32) / SR
        f = 1500.0 + 500.0 * np.exp(-t * 45.0)
        drop = np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-t * 28.0)
        g = float(rng.uniform(0.35, 0.9))
        x[i0 : i0 + ln] += drop.astype(np.float32) * g
        echo = i0 + int(0.19 * SR)
        if echo + ln < n:
            x[echo : echo + ln] += drop.astype(np.float32) * g * 0.35
    return normalize(fade_loop(x, 0.8), 0.6)


def cave_rumble() -> np.ndarray:
    rng = np.random.default_rng(402)
    n = int(12.0 * SR)
    t = np.arange(n, dtype=np.float32) / SR
    low = band_noise(n, rng, 18.0, 90.0)
    mid = band_noise(n, rng, 90.0, 260.0) * 0.3
    swell = 0.65 + 0.35 * np.sin(2 * np.pi * 0.08 * t)
    return normalize(fade_loop((low + mid) * swell, 1.2), 0.7)


def chatter(dense: bool, seed: int) -> np.ndarray:
    rng = np.random.default_rng(seed)
    n = int(12.0 * SR)
    x = np.zeros(n, dtype=np.float32)
    voices = 18 if dense else 10
    t_base = np.arange(int(0.5 * SR), dtype=np.float32) / SR
    for v in range(voices):
        f0 = float(rng.uniform(110.0, 310.0))
        syllables = 11 if dense else 6
        for _ in range(syllables):
            start = float(rng.uniform(0.2, 11.2))
            dur = float(rng.uniform(0.09, 0.24))
            ln = int(dur * SR)
            i0 = int(start * SR)
            if i0 + ln >= n:
                continue
            t = np.arange(ln, dtype=np.float32) / SR
            env = np.sin(np.pi * t / dur) ** 1.3
            fm = 1.0 + 0.06 * np.sin(2 * np.pi * 5.0 * t + v)
            f = f0 * fm * (1.0 + 0.12 * np.sin(np.pi * t / dur))
            sig = np.sin(2 * np.pi * np.cumsum(f) / SR) + 0.25 * np.sin(4 * np.pi * np.cumsum(f) / SR)
            noise = band_noise(ln, rng, 300.0, 1800.0) * 0.35
            x[i0 : i0 + ln] += (sig * 0.6 + noise) * env * float(rng.uniform(0.15, 0.4))
    if dense:
        # market bell and a distant call
        for t0 in (2.2, 7.4):
            i0 = int(t0 * SR)
            ln = int(1.2 * SR)
            t = np.arange(ln, dtype=np.float32) / SR
            bell = (
                np.sin(2 * np.pi * 880.0 * t)
                + 0.5 * np.sin(2 * np.pi * 1760.0 * t)
                + 0.25 * np.sin(2 * np.pi * 2640.0 * t)
            ) * np.exp(-t * 3.5)
            x[i0 : i0 + ln] += bell.astype(np.float32) * 0.16
    return normalize(fade_loop(x, 1.0), 0.5)


def crickets_night() -> np.ndarray:
    rng = np.random.default_rng(601)
    n = int(10.0 * SR)
    x = np.zeros(n, dtype=np.float32)
    for c in range(4):
        f = 3800.0 + c * 420.0 + float(rng.uniform(-120.0, 120.0))
        period = 0.55 + 0.12 * c
        pulses = 4 + (c % 2)
        t = 0.2 + c * 0.11
        while t < 9.4:
            for p in range(pulses):
                dur = 0.018
                ln = int(dur * SR)
                i0 = int((t + p * 0.035) * SR)
                if i0 + ln >= n:
                    break
                tt = np.arange(ln, dtype=np.float32) / SR
                env = np.sin(np.pi * tt / dur) ** 1.2
                sig = np.sin(2 * np.pi * f * tt)
                x[i0 : i0 + ln] += (sig * env).astype(np.float32) * (0.32 - c * 0.04)
            t += period
    x += band_noise(n, rng, 200.0, 1200.0) * 0.03
    return normalize(fade_loop(x, 0.8), 0.5)


def snow_hush() -> np.ndarray:
    rng = np.random.default_rng(701)
    n = int(12.0 * SR)
    t = np.arange(n, dtype=np.float32) / SR
    soft = band_noise(n, rng, 120.0, 900.0)
    air = band_noise(n, rng, 1800.0, 5000.0) * 0.15
    swell = 0.75 + 0.25 * np.sin(2 * np.pi * 0.1 * t)
    x = (soft * 0.9 + air) * swell
    return normalize(fade_loop(x, 1.2), 0.42)


def write_ogg(name: str, samples: np.ndarray) -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    path = OUT / f"{name}.ogg"
    pcm = np.clip(samples * 32767.0, -32768, 32767).astype("<i2")
    with tempfile.TemporaryDirectory() as td:
        wav = Path(td) / "s.wav"
        with wave.open(str(wav), "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(SR)
            w.writeframes(pcm.tobytes())
        subprocess.run(
            [
                "ffmpeg",
                "-y",
                "-loglevel",
                "error",
                "-i",
                str(wav),
                "-ac",
                "1",
                "-c:a",
                "libvorbis",
                "-q:a",
                "3",
                str(path),
            ],
            check=True,
        )
    print(f"wrote {path.relative_to(ROOT)} ({len(samples)} samples, {len(samples)/SR:.2f}s)")


def main() -> None:
    sounds = {
        "forest_birds_1": forest_birds(0),
        "forest_birds_2": forest_birds(1),
        "forest_birds_3": forest_birds(2),
        "forest_birds_4": forest_birds(3),
        "mountain_wind": mountain_wind(),
        "lake_water": lake_water(),
        "cave_drips": cave_drips(),
        "cave_rumble": cave_rumble(),
        "village_chatter": chatter(False, 501),
        "market_chatter": chatter(True, 502),
        "crickets_night": crickets_night(),
        "snow_hush": snow_hush(),
        "storm_wind": wind_bed(14.0, 801, 120.0, 700.0, 1.3),
    }
    for name, samples in sounds.items():
        write_ogg(name, samples)


if __name__ == "__main__":
    main()
