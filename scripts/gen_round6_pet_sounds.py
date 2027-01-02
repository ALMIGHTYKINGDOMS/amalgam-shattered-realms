#!/usr/bin/env python3
"""Generate the 12 Round 6 pet sounds: tame and follow calls for six pets.

Each pet has a distinct call (different pitch set and envelope), and tame vs
follow calls differ within every pet. Output is mono OGG Vorbis under
assets/voxygen/audio/sfx/overworld_round6/.
"""

from __future__ import annotations

import struct
import subprocess
import tempfile
import wave
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "assets/voxygen/audio/sfx/overworld_round6"
SR = 44100

# One base frequency and call contour per pet, so each pet sounds unique.
PETS = {
    "hearth_pup": (310.0, [1.0, 1.12, 0.9]),
    "moss_cat": (440.0, [1.0, 1.26, 1.12]),
    "ember_finch": (820.0, [1.0, 1.32, 1.5]),
    "tide_otter": (520.0, [1.0, 1.08, 1.2]),
    "cliff_kid": (360.0, [1.0, 1.06, 0.94]),
    "dusk_owl": (250.0, [1.0, 0.86, 0.8]),
}


def normalized(x: np.ndarray, peak: float = 0.5) -> np.ndarray:
    m = float(np.max(np.abs(x))) or 1.0
    return (x / m * peak).astype(np.float32)


def pet_call(pet_id: str, index: int, tame: bool) -> np.ndarray:
    base, contour = PETS[pet_id]
    rng = np.random.default_rng(1000 + index * 17 + (0 if tame else 53))
    # Tame calls are short, bright two-note greetings. Follow calls are a
    # softer three-note chirp with a tiny vibrato.
    notes = contour if tame else list(reversed(contour)) + [contour[0]]
    seconds = 0.55 if tame else 0.42
    n = int(SR * seconds)
    t = np.arange(n, dtype=np.float32) / SR
    out = np.zeros(n, dtype=np.float32)
    note_len = seconds / len(notes)
    for i, mul in enumerate(notes):
        i0 = int(i * note_len * SR)
        i1 = min(n, int((i + 1) * note_len * SR))
        tt = np.arange(i1 - i0, dtype=np.float32) / SR
        env = np.sin(np.pi * np.clip(tt / max(note_len, 1e-3), 0, 1)) ** 1.4
        freq = base * mul * (1.0 + (0.02 * np.sin(2 * np.pi * 7.0 * tt) if not tame else 0.0))
        phase = 2 * np.pi * np.cumsum(freq) / SR
        tone = np.sin(phase) * 0.62
        if tame:
            tone += np.sin(phase * 2.0) * 0.16
        else:
            tone += np.sin(phase * 1.5) * 0.1
        out[i0:i1] += tone * env
    noise = rng.standard_normal(n).astype(np.float32) * (0.006 if tame else 0.004)
    fade = np.minimum(1.0, np.minimum(t / 0.03, (seconds - t) / 0.05).clip(0, 1))
    return normalized((out + noise) * fade, 0.46)


def write_ogg(path: Path, samples: np.ndarray) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    pcm = np.clip(samples * 32767.0, -32768, 32767).astype("<i2")
    with tempfile.TemporaryDirectory() as td:
        wav = Path(td) / "pet.wav"
        with wave.open(str(wav), "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(SR)
            w.writeframes(pcm.tobytes())
        subprocess.run(
            ["ffmpeg", "-y", "-loglevel", "error", "-i", str(wav), "-ac", "1",
             "-c:a", "libvorbis", "-q:a", "3", str(path)],
            check=True,
        )


def main() -> None:
    written = 0
    for index, pet_id in enumerate(PETS):
        for tame, suffix in ((True, "tame"), (False, "follow")):
            path = OUT / f"pet_{pet_id}_{suffix}.ogg"
            write_ogg(path, pet_call(pet_id, index, tame))
            written += 1
    print(f"wrote {written} pet sounds to {OUT}")


if __name__ == "__main__":
    main()
