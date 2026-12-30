#!/usr/bin/env python3
"""Generate original CC0 ambient placeholders for the restricted Veloren tracks and the title tune.

These are deliberate alpha placeholders. They contain no third-party samples,
melodies, or recordings: every sound is synthesized from sine partials and
noise seeded by this script. Phase 8 replaces them with the final commissioned,
adaptive score.

Requirements: Python 3.11+, numpy, soundfile, and ffmpeg with libvorbis on PATH.
Outputs: eight .ogg paths under assets/voxygen/audio/soundtrack/ (seven
restricted tracks plus the uncredited title tune).

Audio is rendered to a temporary 16-bit WAV with soundfile and encoded to Ogg
Vorbis with ffmpeg. Direct Ogg writes from soundfile crashed on the Windows
editor machine and left zero-frame files, so do not switch back to them.
"""

from __future__ import annotations

import argparse
import math
import shutil
import subprocess
import tempfile
import time
from dataclasses import dataclass, field
from pathlib import Path

import numpy as np
import soundfile as sf

ROOT = Path(__file__).resolve().parents[1]
SR = 44100
TWO_PI = 2.0 * math.pi


def midi_hz(note: float) -> float:
    return 440.0 * (2.0 ** ((note - 69.0) / 12.0))


def pan_gains(pan: float) -> tuple[float, float]:
    angle = (max(-1.0, min(1.0, pan)) + 1.0) * math.pi / 4.0
    return math.cos(angle), math.sin(angle)


def adsr(n: int, attack: float, release: float) -> np.ndarray:
    env = np.ones(n, dtype=np.float32)
    a = min(n, max(1, int(attack * SR)))
    r = min(n, max(1, int(release * SR)))
    env[:a] *= np.sin(np.linspace(0.0, math.pi / 2.0, a, dtype=np.float32)) ** 2
    env[n - r:] *= np.cos(np.linspace(0.0, math.pi / 2.0, r, dtype=np.float32)) ** 2
    return env


def add_wrapped(buf: np.ndarray, start: int, left: np.ndarray, right: np.ndarray) -> None:
    n = buf.shape[0]
    length = len(left)
    if length == 0:
        return
    start %= n
    pos = 0
    while pos < length:
        take = min(n - start, length - pos)
        buf[start:start + take, 0] += left[pos:pos + take]
        buf[start:start + take, 1] += right[pos:pos + take]
        pos += take
        start = 0


def make_pad(
    freq: float,
    dur: float,
    amp: float,
    pan: float,
    attack: float,
    release: float,
    harmonics: tuple[tuple[float, float], ...],
    detune: float,
    lfo_rate: float,
    seed: int,
) -> tuple[np.ndarray, np.ndarray]:
    n = max(1, int(dur * SR))
    t = np.arange(n, dtype=np.float32) / SR
    rng = np.random.default_rng(seed)
    left = np.zeros(n, dtype=np.float32)
    right = np.zeros(n, dtype=np.float32)
    for k, (mult, hamp) in enumerate(harmonics):
        phase = rng.uniform(0.0, TWO_PI)
        for sign, arr in ((-1.0, left), (1.0, right)):
            f = freq * mult * (1.0 + sign * detune * (1.0 + 0.15 * k))
            if f * 2.05 < SR:
                arr += (hamp * (1.0 if k == 0 else 0.82)) * np.sin(TWO_PI * f * t + phase + sign * 0.4).astype(np.float32)
    lfo = 1.0 - 0.14 + 0.14 * np.sin(TWO_PI * lfo_rate * t + rng.uniform(0.0, TWO_PI))
    env = adsr(n, attack, release)
    gl, gr = pan_gains(pan)
    gain = amp * env * lfo
    return left * gain * gl, right * gain * gr


def make_pluck(
    freq: float,
    dur: float,
    amp: float,
    pan: float,
    bright: float,
    decay: float,
    seed: int,
) -> tuple[np.ndarray, np.ndarray]:
    n = max(1, int(dur * SR))
    t = np.arange(n, dtype=np.float32) / SR
    rng = np.random.default_rng(seed)
    sig = np.zeros(n, dtype=np.float32)
    partials = ((1.0, 1.0, 1.0), (2.0, 0.46, 0.62), (3.0, 0.24, 0.42), (4.0, 0.13, 0.30), (5.0, 0.07, 0.22))
    for k, (mult, hamp, hmul) in enumerate(partials):
        f = freq * mult
        if f * 1.02 >= SR * 0.5:
            continue
        sig += (hamp * (bright ** (0.75 * k))) * np.exp(-t / (decay * hmul)) * np.sin(
            TWO_PI * f * t + rng.uniform(0.0, 0.35)
        ).astype(np.float32)
    env = (1.0 - np.exp(-t / 0.004)) * adsr(n, 0.002, min(0.35, dur * 0.35)) * np.exp(-t / (decay * 1.8))
    gl, gr = pan_gains(pan)
    sig = sig * env * amp
    return sig * gl, sig * gr


def make_bell(
    freq: float,
    dur: float,
    amp: float,
    pan: float,
    decay: float,
    seed: int,
) -> tuple[np.ndarray, np.ndarray]:
    n = max(1, int(dur * SR))
    t = np.arange(n, dtype=np.float32) / SR
    rng = np.random.default_rng(seed)
    sig = np.zeros(n, dtype=np.float32)
    partials = ((1.0, 1.0, 1.0), (2.01, 0.42, 0.72), (2.76, 0.26, 0.56), (4.07, 0.15, 0.40), (5.43, 0.08, 0.28))
    for k, (mult, hamp, hmul) in enumerate(partials):
        f = freq * mult
        if f * 1.02 >= SR * 0.5:
            continue
        sig += hamp * np.exp(-t / (decay * hmul)) * np.sin(TWO_PI * f * t + rng.uniform(0.0, 0.25)).astype(np.float32)
    env = (1.0 - np.exp(-t / 0.006)) * adsr(n, 0.002, min(0.5, dur * 0.35))
    gl, gr = pan_gains(pan)
    sig = sig * env * amp
    return sig * gl, sig * gr


def make_bass(freq: float, dur: float, amp: float) -> tuple[np.ndarray, np.ndarray]:
    n = max(1, int(dur * SR))
    t = np.arange(n, dtype=np.float32) / SR
    env = adsr(n, min(0.9, dur * 0.2), min(2.2, dur * 0.35))
    sig = (np.sin(TWO_PI * freq * t) + 0.17 * np.sin(TWO_PI * 2.0 * freq * t + 0.3) + 0.05 * np.sin(TWO_PI * 3.0 * freq * t)).astype(np.float32)
    sig = sig * env * amp
    gl, gr = pan_gains(0.0)
    return sig * gl, sig * gr


def make_thump(freq: float, dur: float, amp: float) -> tuple[np.ndarray, np.ndarray]:
    n = max(1, int(dur * SR))
    t = np.arange(n, dtype=np.float32) / SR
    f = freq * (1.0 + 0.55 * np.exp(-t / 0.035))
    phase = TWO_PI * np.cumsum(f, dtype=np.float64) / SR
    env = np.exp(-t / 0.13) * (1.0 - np.exp(-t / 0.003))
    sig = (np.sin(phase) + 0.22 * np.sin(2.0 * phase + 0.2)).astype(np.float32) * env * amp
    gl, gr = pan_gains(0.0)
    return sig * gl, sig * gr


def make_drop(freq: float, amp: float, seed: int) -> tuple[np.ndarray, np.ndarray]:
    rng = np.random.default_rng(seed)
    dur = 1.6
    n = int(dur * SR)
    t = np.arange(n, dtype=np.float32) / SR
    f = freq * (1.0 + 0.8 * np.exp(-t / 0.035))
    phase = TWO_PI * np.cumsum(f, dtype=np.float64) / SR
    env = (1.0 - np.exp(-t / 0.002)) * np.exp(-t / 0.22) * adsr(n, 0.001, 0.3)
    sig = (np.sin(phase) + 0.3 * np.sin(2.01 * phase + rng.uniform(0, 0.3))).astype(np.float32) * env * amp
    pan = rng.uniform(-0.65, 0.65)
    gl, gr = pan_gains(pan)
    return sig * gl, sig * gr


def make_noise(n: int, amp: float, seed: int, center: float, bandwidth: float) -> np.ndarray:
    rng = np.random.default_rng(seed)
    noise = rng.standard_normal((n, 2), dtype=np.float32)
    spec = np.fft.rfft(noise, axis=0)
    freqs = np.fft.rfftfreq(n, 1.0 / SR).astype(np.float32)
    shape = np.exp(-0.5 * ((np.log(np.maximum(freqs, 1.0)) - math.log(center)) / bandwidth) ** 2)
    shape *= 1.0 / (1.0 + (freqs / 7000.0) ** 4)
    shaped = np.fft.irfft(spec * shape[:, None], n=n, axis=0).astype(np.float32)
    shaped /= (float(np.max(np.abs(shaped))) + 1e-9)
    t = np.arange(n, dtype=np.float32) / SR
    lfo = 0.72 + 0.28 * np.sin(TWO_PI * 0.019 * t + rng.uniform(0.0, TWO_PI))
    return shaped * (lfo[:, None] * amp)


SPACE_TAPS = ((0.17, 0.50), (0.31, 0.33), (0.53, 0.22), (0.79, 0.15), (1.13, 0.09), (1.59, 0.05))


def add_space(buf: np.ndarray, amount: float, taps: tuple[tuple[float, float], ...] = SPACE_TAPS) -> np.ndarray:
    n = buf.shape[0]
    wet = np.zeros_like(buf)
    cross = 0.22
    for delay, gain in taps:
        d = int(delay * SR)
        dl = d + int(0.013 * SR)
        dr = d + int(0.009 * SR)
        wet[:, 0] += gain * ((1.0 - cross) * np.roll(buf[:, 0], d) + cross * np.roll(buf[:, 1], dl))
        wet[:, 1] += gain * ((1.0 - cross) * np.roll(buf[:, 1], dr) + cross * np.roll(buf[:, 0], d))
    return (buf * (1.0 - 0.30 * amount) + wet * amount).astype(np.float32)


@dataclass
class TrackSpec:
    path: str
    title: str
    old_title: str
    duration: float
    bpm: float
    sections: int
    progression: list[list[int]]
    pad_amp: float = 0.028
    pad_harmonics: tuple[tuple[float, float], ...] = ((1.0, 1.0), (2.0, 0.24), (3.0, 0.09))
    pad_attack: float = 4.0
    pad_release: float = 4.5
    pad_overlap: float = 3.0
    pad_detune: float = 0.0014
    pad_lfo: float = 0.07
    bass_amp: float = 0.08
    bass_dur_factor: float = 0.82
    bass_waltz: bool = False
    arp_step: int | None = None
    arp_pattern: list[int | None] = field(default_factory=list)
    arp_amp: float = 0.055
    arp_bright: float = 0.4
    arp_decay: float = 2.0
    arp_octave: int = 1
    arp_dur: float = 2.8
    melody_pattern: list[tuple[float, int, int, float]] = field(default_factory=list)
    melody_amp: float = 0.06
    melody_decay: float = 2.6
    melody_instrument: str = "bell"
    air_offset: int | None = None
    air_octave: int | None = None
    air_amp: float = 0.0
    noise_amp: float = 0.02
    noise_center: float = 500.0
    noise_bandwidth: float = 1.0
    space: float = 0.5
    heartbeat: tuple[float, float, float, float] | None = None  # interval_beats, gap_sec, freq, amp
    drops: tuple[int, float, float] | None = None  # count, interval_beats, amp
    seed: int = 1


TRACKS: list[TrackSpec] = [
    TrackSpec(
        path="assets/voxygen/audio/soundtrack/town/life_of_a_background_mob.ogg",
        title="Hearthwake Morning",
        old_title="Life of a Background Mob",
        duration=233.17,
        bpm=84.0,
        sections=16,
        progression=[
            [48, 55, 62, 64, 67], [45, 52, 60, 64, 71], [41, 48, 57, 64, 67], [43, 50, 57, 62, 64],
            [48, 55, 62, 64, 71], [40, 52, 59, 62, 67], [41, 48, 57, 64, 67], [43, 50, 57, 62, 64],
        ],
        pad_amp=0.026, pad_harmonics=((1.0, 1.0), (2.0, 0.28), (3.0, 0.10)),
        pad_attack=3.8, pad_release=4.2, pad_overlap=3.0,
        bass_amp=0.085, bass_dur_factor=0.7,
        arp_step=2, arp_pattern=[0, None, 2, 1, 3, None, 2, 4, 0, 2, None, 3, 2, 4, 1, None],
        arp_amp=0.060, arp_bright=0.36, arp_decay=1.8, arp_octave=1, arp_dur=2.4,
        melody_pattern=[(0.0, 2, 1, 2.0), (1.5, 4, 1, 1.0), (2.5, 3, 1, 2.0), (5.0, 2, 2, 1.5), (6.5, 4, 1, 1.0)],
        melody_amp=0.070, melody_decay=2.2, melody_instrument="pluck",
        noise_amp=0.018, noise_center=450.0, noise_bandwidth=0.9, space=0.42, seed=101,
    ),
    TrackSpec(
        path="assets/voxygen/audio/soundtrack/overworld/moonlit_canopy.ogg",
        title="Moonlit Canopy (Amalgam placeholder)",
        old_title="Moonlit Canopy",
        duration=169.33,
        bpm=70.0,
        sections=12,
        progression=[
            [50, 57, 60, 64, 65], [46, 53, 57, 62, 65], [43, 50, 53, 58, 60], [45, 52, 55, 60, 62],
            [50, 57, 60, 64, 65], [41, 48, 57, 64, 67], [46, 53, 57, 62, 65], [45, 52, 55, 60, 62],
        ],
        pad_amp=0.030, pad_harmonics=((1.0, 1.0), (2.0, 0.18), (3.0, 0.05)),
        pad_attack=4.5, pad_release=4.5, pad_overlap=3.0,
        bass_amp=0.072, bass_dur_factor=0.8,
        arp_step=2, arp_pattern=[0, None, 2, 1, 3, None, 4, 2, None, 2, 1, 3, None, 2, None, 4],
        arp_amp=0.052, arp_bright=0.28, arp_decay=2.6, arp_octave=1, arp_dur=3.2,
        melody_pattern=[(0.0, 3, 2, 2.0), (3.0, 2, 1, 1.5), (6.0, 4, 2, 2.0), (10.0, 3, 1, 1.5)],
        melody_amp=0.060, melody_decay=3.2, melody_instrument="bell",
        noise_amp=0.028, noise_center=700.0, noise_bandwidth=1.0, space=0.55, seed=202,
    ),
    TrackSpec(
        path="assets/voxygen/audio/soundtrack/dungeon/a_hearts_ice-cold_protection.ogg",
        title="A Heart's Ice-Cold Protection (Amalgam placeholder)",
        old_title="A Heart's IceCold Protection",
        duration=204.84,
        bpm=56.0,
        sections=12,
        progression=[
            [45, 52, 60, 64, 71], [41, 48, 57, 60, 64], [38, 45, 53, 57, 60], [40, 47, 52, 57, 59],
            [45, 52, 60, 64, 71], [48, 55, 59, 64, 67], [41, 48, 57, 60, 64], [40, 47, 52, 57, 59],
        ],
        pad_amp=0.029, pad_harmonics=((1.0, 1.0), (2.0, 0.14), (3.0, 0.20), (4.0, 0.06)),
        pad_attack=5.0, pad_release=5.5, pad_overlap=3.5, pad_lfo=0.05,
        bass_amp=0.085, bass_dur_factor=0.96,
        arp_step=1, arp_pattern=[None, 2, None, 4, None, 3, None, 1],
        arp_amp=0.050, arp_bright=0.40, arp_decay=2.8, arp_octave=1, arp_dur=3.5,
        melody_pattern=[(0.0, 3, 2, 3.0), (4.0, 1, 1, 2.0), (8.0, 4, 2, 2.5), (12.0, 2, 1, 2.0)],
        melody_amp=0.064, melody_decay=3.5, melody_instrument="bell",
        noise_amp=0.030, noise_center=1100.0, noise_bandwidth=1.1, space=0.62, seed=303,
    ),
    TrackSpec(
        path="assets/voxygen/audio/soundtrack/overworld/stargazing.ogg",
        title="Stargazing (Amalgam placeholder)",
        old_title="Stargazing",
        duration=215.20,
        bpm=66.0,
        sections=16,
        progression=[
            [52, 56, 59, 63, 66], [47, 54, 58, 63, 66], [49, 52, 56, 59, 63], [45, 52, 57, 60, 64],
            [42, 49, 54, 57, 61], [44, 51, 56, 59, 63], [45, 52, 57, 60, 64], [47, 54, 58, 63, 66],
        ],
        pad_amp=0.027, pad_harmonics=((1.0, 1.0), (2.0, 0.32), (3.0, 0.14), (4.0, 0.07)),
        pad_attack=4.2, pad_release=4.5, pad_overlap=3.0,
        bass_amp=0.068, bass_dur_factor=0.8,
        arp_step=2, arp_pattern=[0, None, 2, 4, None, 3, 1, None, 2, None, 4, 3, None, 1, 2, None],
        arp_amp=0.050, arp_bright=0.50, arp_decay=2.4, arp_octave=1, arp_dur=3.0,
        melody_pattern=[(0.0, 2, 2, 2.5), (2.0, 4, 2, 1.5), (4.0, 3, 1, 2.0), (8.0, 4, 2, 2.5), (10.0, 2, 1, 1.5)],
        melody_amp=0.060, melody_decay=3.0, melody_instrument="bell",
        air_offset=2, air_octave=2, air_amp=0.010,
        noise_amp=0.016, noise_center=800.0, noise_bandwidth=1.2, space=0.55, seed=404,
    ),
    TrackSpec(
        path="assets/voxygen/audio/soundtrack/cave/cavernous_hollow.ogg",
        title="Cavernous Hollow (Amalgam placeholder)",
        old_title="Cavernous Hollow",
        duration=254.76,
        bpm=48.0,
        sections=12,
        progression=[
            [38, 45, 50, 53, 57], [38, 45, 50, 53, 57], [34, 41, 53, 57, 60], [34, 41, 53, 57, 60],
            [31, 38, 46, 53, 57], [31, 38, 46, 53, 57], [33, 40, 45, 50, 57], [33, 40, 45, 50, 57],
            [38, 45, 50, 53, 57], [29, 41, 48, 52, 57], [34, 41, 53, 57, 60], [33, 40, 45, 50, 57],
        ],
        pad_amp=0.032, pad_harmonics=((1.0, 1.0), (2.0, 0.22), (3.0, 0.06)),
        pad_attack=6.0, pad_release=6.0, pad_overlap=4.0, pad_lfo=0.045,
        bass_amp=0.10, bass_dur_factor=0.9,
        melody_pattern=[], arp_pattern=[],
        drops=(28, 6.0, 0.050),
        noise_amp=0.034, noise_center=250.0, noise_bandwidth=1.0, space=0.66, seed=505,
    ),
    TrackSpec(
        path="assets/voxygen/audio/soundtrack/dungeon/still_hearts_coffin.ogg",
        title="Still Heart's Coffin (Amalgam placeholder)",
        old_title="Still Heart's Coffin",
        duration=199.68,
        bpm=54.0,
        sections=12,
        progression=[
            [50, 57, 62, 65, 69], [50, 57, 62, 65, 69], [46, 53, 58, 62, 65], [46, 53, 58, 62, 65],
            [43, 50, 55, 58, 62], [43, 50, 55, 58, 62], [45, 52, 57, 62, 64], [45, 52, 57, 61, 64],
            [50, 57, 62, 65, 69], [46, 53, 58, 62, 65], [43, 50, 55, 58, 62], [45, 52, 57, 62, 64],
        ],
        pad_amp=0.030, pad_harmonics=((1.0, 1.0), (2.0, 0.22), (3.0, 0.08)),
        pad_attack=5.5, pad_release=5.5, pad_overlap=3.5, pad_lfo=0.055,
        bass_amp=0.082, bass_dur_factor=0.85,
        arp_step=1, arp_pattern=[None, 2, None, None, 4, None, None, 2],
        arp_amp=0.043, arp_bright=0.32, arp_decay=2.5, arp_octave=1, arp_dur=3.2,
        melody_pattern=[(0.0, 2, 2, 3.0), (5.0, 4, 1, 2.0), (9.0, 3, 2, 2.5), (12.0, 1, 1, 1.5)],
        melody_amp=0.060, melody_decay=3.5, melody_instrument="bell",
        heartbeat=(4.0, 0.34, 52.0, 0.15),
        noise_amp=0.022, noise_center=350.0, noise_bandwidth=0.9, space=0.60, seed=606,
    ),
    TrackSpec(
        path="assets/voxygen/audio/soundtrack/overworld/ballerine_macabre.ogg",
        title="Ballerine Macabre (Amalgam placeholder)",
        old_title="Ballerine Macabre",
        duration=192.04,
        bpm=60.0 * 288.0 / 192.04,
        sections=24,
        progression=[
            [45, 52, 57, 60, 64], [40, 47, 52, 56, 59], [45, 52, 57, 60, 64], [38, 45, 50, 53, 57],
            [41, 48, 53, 57, 60], [40, 47, 52, 56, 59], [45, 52, 57, 60, 64], [40, 47, 52, 56, 59],
        ],
        pad_amp=0.023, pad_harmonics=((1.0, 1.0), (2.0, 0.26), (3.0, 0.10)),
        pad_attack=3.2, pad_release=3.5, pad_overlap=2.5, pad_lfo=0.08,
        bass_amp=0.080, bass_waltz=True,
        arp_step=2, arp_pattern=[0, 2, 4, 1, 3, 2],
        arp_amp=0.066, arp_bright=0.55, arp_decay=1.2, arp_octave=1, arp_dur=2.1,
        melody_pattern=[
            (0.0, 3, 1, 1.0), (1.0, 2, 1, 0.5), (1.5, 4, 2, 0.75), (2.5, 3, 1, 0.75),
            (3.5, 1, 1, 1.0), (4.5, 2, 1, 0.5), (5.0, 3, 1, 1.0), (6.0, 4, 2, 1.0),
            (7.0, 3, 1, 0.5), (7.5, 2, 1, 0.75), (8.5, 1, 1, 1.0), (9.5, 3, 1, 1.25),
        ],
        melody_amp=0.058, melody_decay=1.9, melody_instrument="bell",
        noise_amp=0.012, noise_center=600.0, noise_bandwidth=1.0, space=0.50, seed=707,
    ),
    TrackSpec(
        path="assets/voxygen/audio/soundtrack/veloren_title_tune.ogg",
        title="Shattered Realms (Amalgam title placeholder)",
        old_title="Veloren Title Tune",
        duration=43.0,
        bpm=72.0,
        sections=4,
        progression=[
            [50, 57, 62, 66, 69], [46, 53, 58, 62, 65], [43, 50, 55, 58, 62], [45, 52, 57, 60, 64],
        ],
        pad_amp=0.030, pad_harmonics=((1.0, 1.0), (2.0, 0.26), (3.0, 0.10)),
        pad_attack=2.6, pad_release=2.8, pad_overlap=2.0, pad_lfo=0.09,
        bass_amp=0.078, bass_dur_factor=0.82,
        arp_step=2, arp_pattern=[0, None, 2, 4, 3, None, 2, 1, 4, None, 3, 2],
        arp_amp=0.058, arp_bright=0.46, arp_decay=1.8, arp_octave=1, arp_dur=2.2,
        melody_pattern=[
            (0.0, 2, 2, 1.5), (1.5, 4, 2, 1.0), (2.5, 3, 1, 1.5), (4.0, 1, 1, 1.0),
            (5.0, 2, 2, 2.0), (7.0, 4, 2, 1.0),
        ],
        melody_amp=0.066, melody_decay=2.4, melody_instrument="bell",
        noise_amp=0.014, noise_center=650.0, noise_bandwidth=1.0, space=0.50, seed=808,
    ),
]


def build_track(spec: TrackSpec) -> np.ndarray:
    rng = np.random.default_rng(spec.seed)
    n = int(round(spec.duration * SR))
    buf = np.zeros((n, 2), dtype=np.float32)
    sec = spec.duration / spec.sections
    beat = 60.0 / spec.bpm
    prog = spec.progression
    chord_at = lambda t: prog[min(spec.sections - 1, int(t / sec)) % len(prog)]

    # Pads (crossfading across section boundaries and wrapping at the loop point).
    for s in range(spec.sections):
        chord = prog[s % len(prog)]
        start = int(round(s * sec * SR))
        seed_base = spec.seed * 1000 + s * 97
        for i, note in enumerate(chord):
            pan = (-0.48, -0.22, 0.0, 0.22, 0.48)[i % 5]
            left, right = make_pad(
                midi_hz(note), sec + spec.pad_overlap, spec.pad_amp, pan,
                spec.pad_attack, spec.pad_release, spec.pad_harmonics,
                spec.pad_detune, spec.pad_lfo, seed_base + i,
            )
            add_wrapped(buf, start, left, right)
        if spec.air_octave is not None and spec.air_offset is not None:
            note = chord[spec.air_offset % len(chord)] + 12 * spec.air_octave
            left, right = make_pad(
                midi_hz(note), sec + spec.pad_overlap, spec.air_amp, 0.15,
                5.0, 5.0, ((1.0, 1.0), (2.0, 0.22), (3.0, 0.08)),
                0.002, 0.09, seed_base + 31,
            )
            add_wrapped(buf, start, left, right)

    # Bass: one root per section; optionally a waltz pattern of root/fifth/third.
    if spec.bass_waltz:
        bars = int(math.floor(spec.duration / (beat * 3.0)))
        for b in range(bars):
            t = b * beat * 3.0
            chord = chord_at(t)
            root = chord[0] - 12 if chord[0] >= 36 else chord[0]
            for offset_beats, idx, amp_mul in ((0.0, 0, 1.0), (1.0, 1, 0.55), (2.0, 2, 0.45)):
                note = (chord[idx] - 12) if chord[idx] >= 36 else chord[idx]
                dur = beat * (1.25 if offset_beats == 0.0 else 0.8)
                left, right = make_bass(midi_hz(note), dur, spec.bass_amp * amp_mul)
                add_wrapped(buf, int(round((t + offset_beats * beat) * SR)), left, right)
            _ = root
    else:
        for s in range(spec.sections):
            chord = prog[s % len(prog)]
            root = chord[0] - 12 if chord[0] >= 36 else chord[0]
            left, right = make_bass(
                midi_hz(root), sec * spec.bass_dur_factor, spec.bass_amp,
            )
            add_wrapped(buf, int(round(s * sec * SR)), left, right)

    # Arpeggios on a beat grid; each step reads the chord at its actual time.
    if spec.arp_step and spec.arp_pattern:
        step_len = beat / spec.arp_step
        steps = int(spec.duration / step_len)
        for i in range(steps):
            t = i * step_len
            idx = spec.arp_pattern[i % len(spec.arp_pattern)]
            if idx is None:
                continue
            chord = chord_at(t)
            note = chord[idx % len(chord)] + 12 * spec.arp_octave
            jitter = rng.uniform(-0.004, 0.004)
            accent = 1.0 if i % len(spec.arp_pattern) == 0 else rng.uniform(0.72, 0.9)
            duration = rng.uniform(spec.arp_dur * 0.82, spec.arp_dur * 1.15)
            left, right = make_pluck(
                midi_hz(note), duration, spec.arp_amp * accent,
                pan=float(np.clip(-0.55 + 1.1 * ((i * 7) % 13) / 12.0, -0.7, 0.7)),
                bright=spec.arp_bright, decay=spec.arp_decay, seed=int(rng.integers(0, 1_000_000)),
            )
            add_wrapped(buf, int(round((t + jitter) * SR)), left, right)

    # One melodic phrase per section, aligned to the chord change.
    if spec.melody_pattern:
        for s in range(spec.sections):
            chord = prog[s % len(prog)]
            start = s * sec
            for beat_offset, chord_idx, octave, note_beats in spec.melody_pattern:
                t = start + beat_offset * beat
                if t >= spec.duration - 0.2:
                    continue
                note = chord[chord_idx % len(chord)] + 12 * octave
                duration = max(1.6, min(spec.duration - t, note_beats * beat * 1.7 + 0.8))
                if spec.melody_instrument == "pluck":
                    left, right = make_pluck(
                        midi_hz(note), duration, spec.melody_amp, pan=float(rng.uniform(-0.25, 0.25)),
                        bright=0.42, decay=spec.melody_decay, seed=int(rng.integers(0, 1_000_000)),
                    )
                else:
                    left, right = make_bell(
                        midi_hz(note), duration, spec.melody_amp, pan=float(rng.uniform(-0.3, 0.3)),
                        decay=spec.melody_decay, seed=int(rng.integers(0, 1_000_000)),
                    )
                add_wrapped(buf, int(round(t * SR)), left, right)

    # Heartbeat pulses (two thumps) on a beat interval.
    if spec.heartbeat:
        interval_beats, gap, freq, amp = spec.heartbeat
        interval_s = interval_beats * beat
        beats = int(spec.duration / interval_s) + 1
        for b in range(beats):
            t = b * interval_s
            if t >= spec.duration:
                break
            left, right = make_thump(freq, 0.7, amp)
            add_wrapped(buf, int(round(t * SR)), left, right)
            left2, right2 = make_thump(freq * 0.88, 0.7, amp * 0.66)
            add_wrapped(buf, int(round((t + gap) * SR)), left2, right2)

    # Water-drop-like plucks for cavern ambience.
    if spec.drops:
        count, interval_beats, amp = spec.drops
        interval_s = interval_beats * beat
        pitches = (84, 79, 86, 76, 81, 91)
        for i in range(count):
            t = i * interval_s + rng.uniform(-0.9, 0.9) + interval_s * 0.35
            t %= spec.duration
            left, right = make_drop(midi_hz(pitches[i % len(pitches)]), amp * rng.uniform(0.65, 1.0), seed=spec.seed + i * 13)
            add_wrapped(buf, int(round(t * SR)), left, right)

    if spec.noise_amp > 0.0:
        buf += make_noise(n, spec.noise_amp, spec.seed + 9001, spec.noise_center, spec.noise_bandwidth)

    buf = add_space(buf, spec.space)
    buf -= np.mean(buf, axis=0, keepdims=True)
    peak = float(np.max(np.abs(buf))) + 1e-9
    buf *= 0.88 / peak

    # 8 ms safety fades; the circular arrangement keeps the loop musical.
    fade = int(0.008 * SR)
    buf[:fade] *= np.linspace(0.0, 1.0, fade, dtype=np.float32)[:, None]
    buf[-fade:] *= np.linspace(1.0, 0.0, fade, dtype=np.float32)[:, None]
    return buf.astype(np.float32)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", help="generate only tracks whose path contains this text")
    parser.add_argument("--dry-run", action="store_true", help="synthesize and report without writing files")
    args = parser.parse_args()

    selected = [s for s in TRACKS if not args.only or args.only.lower() in s.path.lower()]
    if not selected:
        raise SystemExit(f"No tracks match --only {args.only!r}")
    ffmpeg = shutil.which("ffmpeg")
    if not args.dry_run and ffmpeg is None:
        raise SystemExit("ffmpeg is required to encode Ogg Vorbis; add it to PATH")
    for spec in selected:
        started = time.time()
        audio = build_track(spec)
        out = ROOT / spec.path
        if not args.dry_run:
            out.parent.mkdir(parents=True, exist_ok=True)
            with tempfile.TemporaryDirectory() as tmp_dir:
                wav = Path(tmp_dir) / "track.wav"
                sf.write(str(wav), audio, SR, format="WAV", subtype="PCM_16")
                subprocess.run(
                    [
                        ffmpeg, "-y", "-loglevel", "error", "-i", str(wav),
                        "-c:a", "libvorbis", "-q:a", "3", "-map_metadata", "-1",
                        str(out),
                    ],
                    check=True,
                )
        info = sf.info(str(out)) if not args.dry_run else None
        if info is not None and info.frames == 0:
            raise SystemExit(f"encoded track has zero frames: {out}")
        rms = float(np.sqrt(np.mean(audio.astype(np.float64) ** 2)))
        print(
            f"{spec.title}: {audio.shape[0] / SR:.2f}s stereo, peak={float(np.max(np.abs(audio))):.3f}, "
            f"rms={rms:.4f}, {time.time() - started:.1f}s synth"
            + (f", wrote {out.relative_to(ROOT)} ({info.frames / info.samplerate:.2f}s, {out.stat().st_size / 1_048_576:.2f} MiB)" if info else " (dry run)")
        )
        if info is not None and abs(info.frames / info.samplerate - spec.duration) > 0.2:
            raise SystemExit(f"encoded duration differs from spec by more than 0.2s: {out}")


if __name__ == "__main__":
    main()
