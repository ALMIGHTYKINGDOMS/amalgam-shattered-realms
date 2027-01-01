#!/usr/bin/env python3
"""Generate sky-cave assets: entity configs, loot tables and ambient loops.

Writes:
- assets/common/entity/sky_caves/<mob>.ron
- assets/common/loot_tables/creature/sky_caves/<mob>.ron
- assets/voxygen/audio/sfx/ambient/cave_<theme>.ogg (synthesised CC0 loops)

All sounds are procedural synthesis from scratch. No samples are used.
"""

from __future__ import annotations

import subprocess
import tempfile
import wave
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
ENTITY_DIR = ROOT / "assets" / "common" / "entity" / "sky_caves"
LOOT_DIR = ROOT / "assets" / "common" / "loot_tables" / "creature" / "sky_caves"
SFX_DIR = ROOT / "assets" / "voxygen" / "audio" / "sfx" / "ambient"
SR = 44100

# (id, body, alignment, drops: [(item, min, max)])
MOBS = [
    ("moss_crawler", "crawler_moss", "Enemy", [
        ("common.items.crafting_ing.hide.carapace", 1, 3),
        ("common.items.crafting_ing.animal_misc.strong_pincer", 1, 2),
    ]),
    ("mossdrake", "mossdrake", "Enemy", [
        ("common.items.crafting_ing.animal_misc.venom_sac", 1, 2),
        ("common.items.crafting_ing.hide.carapace", 2, 4),
    ]),
    ("crystal_weaver", "cave_spider", "Enemy", [
        ("common.items.crafting_ing.sticky_thread", 2, 5),
        ("common.items.mineral.gem.amethyst", 1, 2),
    ]),
    ("shardback_beetle", "stag_beetle", "Enemy", [
        ("common.items.crafting_ing.hide.carapace", 2, 4),
        ("common.items.mineral.gem.topaz", 1, 2),
    ]),
    ("glowcap_spider", "cave_spider", "Enemy", [
        ("common.items.crafting_ing.sticky_thread", 2, 4),
        ("common.items.crafting_ing.animal_misc.viscous_ooze", 1, 3),
    ]),
    ("spore_gnasher", "weevil", "Enemy", [
        ("common.items.crafting_ing.animal_misc.viscous_ooze", 2, 4),
        ("common.items.crafting_ing.stones", 2, 4),
    ]),
    ("frostfang_prowler", "frostfang", "Enemy", [
        ("common.items.crafting_ing.hide.carapace", 2, 4),
        ("common.items.crafting_ing.animal_misc.strong_pincer", 2, 3),
    ]),
    ("rime_asp", "asp", "Enemy", [
        ("common.items.crafting_ing.animal_misc.venom_sac", 1, 3),
        ("common.items.mineral.gem.sapphire", 1, 2),
    ]),
    ("magma_salamander", "salamander", "Enemy", [
        ("common.items.crafting_ing.living_embers", 2, 4),
        ("common.items.mineral.ore.iron", 1, 3),
    ]),
    ("ember_lizard", "sunlizard", "Enemy", [
        ("common.items.crafting_ing.living_embers", 2, 3),
        ("common.items.mineral.gem.ruby", 1, 2),
    ]),
    ("abyss_snapper", "rocksnapper", "Enemy", [
        ("common.items.crafting_ing.hide.carapace", 3, 5),
        ("common.items.mineral.ore.cobalt", 1, 3),
    ]),
    ("void_wraith", "wendigo", "Enemy", [
        ("common.items.crafting_ing.animal_misc.venom_sac", 2, 4),
        ("common.items.mineral.gem.diamond", 1, 1),
    ]),
    ("verde_roc", "roc", "Enemy", [
        ("common.items.mineral.gem.diamond", 1, 2),
        ("common.items.mineral.gem.emerald", 1, 2),
    ]),
    ("glass_wyvern", "wyvern_cloud", "Enemy", [
        ("common.items.mineral.gem.sapphire", 1, 2),
        ("common.items.mineral.gem.topaz", 2, 3),
    ]),
    ("storm_cockatrice", "cockatrice", "Enemy", [
        ("common.items.mineral.gem.emerald", 1, 2),
        ("common.items.mineral.gem.amethyst", 2, 3),
    ]),
    ("cinder_tarasque", "tarasque", "Enemy", [
        ("common.items.mineral.gem.ruby", 2, 3),
        ("common.items.crafting_ing.living_embers", 3, 6),
    ]),
    ("delver_miner", "dwarf", "Enemy", [
        ("common.items.mineral.ore.coal", 1, 3),
        ("common.items.utility.coins", 5, 12),
    ]),
    ("mine_foreman", "humanoid", "Npc", [
        ("common.items.mineral.ingot.iron", 1, 2),
        ("common.items.utility.coins", 10, 20),
    ]),
    ("sky_whale", "meridian_leviathan", "Wild", [
        ("common.items.crafting_ing.hide.carapace", 4, 8),
        ("common.items.crafting_ing.animal_misc.strong_pincer", 2, 4),
    ]),
    ("sky_drifter", "rocksnapper", "Wild", [
        ("common.items.crafting_ing.animal_misc.venom_sac", 1, 3),
        ("common.items.mineral.gem.topaz", 1, 2),
    ]),
    ("high_skylark", "cockatiel", "Wild", [
        ("common.items.crafting_ing.animal_misc.feather", 1, 4),
        ("common.items.food.meat.bird_raw", 1, 2),
    ]),
    ("sky_stalker", "mossdrake", "Enemy", [
        ("common.items.crafting_ing.animal_misc.strong_pincer", 2, 5),
        ("common.items.mineral.gem.sapphire", 1, 3),
    ]),
]


def write_entity(mob_id: str, body: str, alignment: str) -> None:
    if mob_id in ("delver_miner", "mine_foreman"):
        loadout = """    inventory: (
        loadout: Inline((
            inherit: Asset("common.loadout.world.traveler0.linen"),
            active_hands: None,
        )),
    ),"""
    else:
        loadout = """    inventory: (
        loadout: FromBody,
    ),"""
    text = f"""#![enable(implicit_some)]
(
    name: Automatic,
    body: RandomWith("{body}"),
    alignment: Alignment({alignment}),
    loot: LootTable("common.loot_tables.creature.sky_caves.{mob_id}"),
{loadout}
    meta: [],
)
"""
    (ENTITY_DIR / f"{mob_id}.ron").write_text(text, encoding="utf-8", newline="\n")


def write_loot(mob_id: str, drops: list[tuple[str, int, int]]) -> None:
    lines = ["["]
    for item, lo, hi in drops:
        lines.append(f'    (1.0, MultiDrop(Item("{item}"), {lo}, {hi})),')
    lines.append("]")
    (LOOT_DIR / f"{mob_id}.ron").write_text(
        "\n".join(lines) + "\n", encoding="utf-8", newline="\n"
    )


# ---------------------------------------------------------------------------
# Ambient 3D loops
# ---------------------------------------------------------------------------

def band_noise(n: int, rng: np.random.Generator, lo: float, hi: float) -> np.ndarray:
    spec = np.fft.rfft(rng.standard_normal(n).astype(np.float64))
    freqs = np.fft.rfftfreq(n, 1.0 / SR)
    mask = np.zeros_like(freqs)
    if hi > lo:
        mask = np.clip((freqs - lo) / max(1.0, (hi - lo) * 0.25), 0.0, 1.0) * np.clip(
            (hi - freqs) / max(1.0, (hi - lo) * 0.25), 0.0, 1.0
        )
    x = np.fft.irfft(spec * mask, n=n)
    return (x / (np.max(np.abs(x)) or 1.0)).astype(np.float32)


def normalize(x: np.ndarray, peak: float = 0.65) -> np.ndarray:
    p = float(np.max(np.abs(x))) or 1.0
    return (x * (peak / p)).astype(np.float32)


def fade_loop(x: np.ndarray, seconds: float = 0.8) -> np.ndarray:
    n = len(x)
    f = min(int(seconds * SR), n // 4)
    if f <= 0:
        return x
    t = np.linspace(0.0, 1.0, f, dtype=np.float32)
    head = x[:f] * t + x[n - f :] * (1.0 - t)
    return np.concatenate([head, x[f : n - f]]).astype(np.float32)


def tone(n: int, freq: float, amp: float = 1.0) -> np.ndarray:
    t = np.arange(n, dtype=np.float32) / SR
    return (np.sin(2 * np.pi * freq * t) * amp).astype(np.float32)


def cave_moss(seed: int) -> np.ndarray:
    rng = np.random.default_rng(seed)
    n = int(9.0 * SR)
    t = np.arange(n, dtype=np.float32) / SR
    x = band_noise(n, rng, 60.0, 380.0) * (0.35 + 0.15 * np.sin(2 * np.pi * 0.11 * t))
    for _ in range(9):
        i0 = int(rng.uniform(0.3, 8.2) * SR)
        ln = int(0.14 * SR)
        tt = np.arange(ln, dtype=np.float32) / SR
        drop = np.sin(2 * np.pi * (700.0 + 400.0 * np.exp(-tt * 40.0)) * tt) * np.exp(-tt * 25.0)
        x[i0 : i0 + ln] += drop * 0.35
    return normalize(fade_loop(x))


def cave_crystal(seed: int) -> np.ndarray:
    rng = np.random.default_rng(seed)
    n = int(9.0 * SR)
    t = np.arange(n, dtype=np.float32) / SR
    x = band_noise(n, rng, 300.0, 1600.0) * 0.12
    notes = [523.25, 659.25, 783.99, 1046.5, 1174.66, 1318.51]
    for k in range(18):
        f = notes[int(rng.integers(0, len(notes)))]
        i0 = int(rng.uniform(0.0, 8.0) * SR)
        ln = int(rng.uniform(1.0, 2.4) * SR)
        ln = min(ln, n - i0)
        tt = np.arange(ln, dtype=np.float32) / SR
        env = np.exp(-tt * 2.2) * (1.0 - np.exp(-tt * 40.0))
        x[i0 : i0 + ln] += (np.sin(2 * np.pi * f * tt) + 0.4 * np.sin(2 * np.pi * f * 2.0 * tt)) * env * 0.22
    return normalize(fade_loop(x, 1.0))


def cave_fungal(seed: int) -> np.ndarray:
    rng = np.random.default_rng(seed)
    n = int(9.0 * SR)
    t = np.arange(n, dtype=np.float32) / SR
    x = band_noise(n, rng, 80.0, 500.0) * 0.2
    for f, rate, ph in [(174.6, 0.23, 0.0), (261.6, 0.31, 1.1), (349.2, 0.17, 2.3)]:
        lfo = 0.5 + 0.5 * np.sin(2 * np.pi * rate * t + ph)
        x += np.sin(2 * np.pi * f * t * (1.0 + 0.004 * np.sin(2 * np.pi * 0.21 * t))) * lfo * 0.13
    for _ in range(10):
        i0 = int(rng.uniform(0.2, 8.5) * SR)
        ln = int(0.12 * SR)
        tt = np.arange(ln, dtype=np.float32) / SR
        blip = np.sin(2 * np.pi * (260.0 + 140.0 * np.sin(tt * 55.0)) * tt) * np.exp(-tt * 22.0)
        x[i0 : i0 + ln] += blip * 0.18
    return normalize(fade_loop(x))


def cave_ice(seed: int) -> np.ndarray:
    rng = np.random.default_rng(seed)
    n = int(9.0 * SR)
    t = np.arange(n, dtype=np.float32) / SR
    x = band_noise(n, rng, 900.0, 4200.0) * (0.18 + 0.08 * np.sin(2 * np.pi * 0.09 * t))
    x += band_noise(n, rng, 60.0, 240.0) * 0.18
    for _ in range(6):
        i0 = int(rng.uniform(0.2, 8.2) * SR)
        ln = int(0.35 * SR)
        tt = np.arange(ln, dtype=np.float32) / SR
        crack = band_noise(ln, rng, 1800.0, 5200.0) * np.exp(-tt * 18.0)
        x[i0 : i0 + ln] += crack * 0.4
    return normalize(fade_loop(x))


def cave_lava(seed: int) -> np.ndarray:
    rng = np.random.default_rng(seed)
    n = int(9.0 * SR)
    t = np.arange(n, dtype=np.float32) / SR
    x = band_noise(n, rng, 20.0, 90.0) * 0.7
    x += band_noise(n, rng, 90.0, 300.0) * (0.18 + 0.08 * np.sin(2 * np.pi * 0.13 * t))
    for _ in range(16):
        i0 = int(rng.uniform(0.1, 8.7) * SR)
        ln = int(rng.uniform(0.08, 0.22) * SR)
        tt = np.arange(ln, dtype=np.float32) / SR
        f = rng.uniform(90.0, 180.0)
        bubble = np.sin(2 * np.pi * (f + 120.0 * tt / tt[-1]) * tt) * np.exp(-tt * 12.0)
        x[i0 : i0 + ln] += bubble * 0.3
    return normalize(fade_loop(x))


def cave_abyss(seed: int) -> np.ndarray:
    rng = np.random.default_rng(seed)
    n = int(9.0 * SR)
    t = np.arange(n, dtype=np.float32) / SR
    x = band_noise(n, rng, 14.0, 60.0) * 0.8
    x += band_noise(n, rng, 120.0, 420.0) * (0.1 + 0.06 * np.sin(2 * np.pi * 0.07 * t))
    for f, rate in [(55.0, 0.11), (82.5, 0.09), (110.0, 0.13)]:
        x += np.sin(2 * np.pi * f * t + 0.6 * np.sin(2 * np.pi * rate * t)) * 0.16
    for _ in range(5):
        i0 = int(rng.uniform(0.5, 7.5) * SR)
        ln = int(1.2 * SR)
        ln = min(ln, n - i0)
        tt = np.arange(ln, dtype=np.float32) / SR
        whisper = band_noise(ln, rng, 500.0, 1100.0) * np.sin(np.pi * tt / tt[-1]) ** 2
        x[i0 : i0 + ln] += whisper * 0.2
    return normalize(fade_loop(x, 1.2))


def cave_drip(seed: int, base: float) -> np.ndarray:
    """Short looping water drip set for one cave theme."""
    rng = np.random.default_rng(seed)
    n = int(2.4 * SR)
    x = band_noise(n, rng, 140.0, 900.0) * 0.05
    for _ in range(5):
        i0 = int(rng.uniform(0.15, 2.0) * SR)
        ln = int(0.22 * SR)
        ln = min(ln, n - i0)
        tt = np.arange(ln, dtype=np.float32) / SR
        f = base * (1.0 + 0.6 * np.exp(-tt * 35.0))
        drop = np.sin(2 * np.pi * f * tt) * np.exp(-tt * 16.0)
        x[i0 : i0 + ln] += drop * 0.55
    return normalize(fade_loop(x, 0.25))


def cave_echo(seed: int, base: float) -> np.ndarray:
    """Short looping echo ping set for one cave theme."""
    rng = np.random.default_rng(seed)
    n = int(2.8 * SR)
    t = np.arange(n, dtype=np.float32) / SR
    x = band_noise(n, rng, 40.0, 240.0) * 0.08
    for k in range(3):
        i0 = int(rng.uniform(0.1, 1.3) * SR)
        ln = n - i0
        tt = np.arange(ln, dtype=np.float32) / SR
        f = base * (1.0 + 0.03 * k)
        ping = (np.sin(2 * np.pi * f * tt) + 0.35 * np.sin(2 * np.pi * f * 1.5 * tt)) * np.exp(
            -tt * 2.6
        )
        x[i0:] += ping * 0.32
    x += 0.04 * np.sin(2 * np.pi * base * 0.5 * t) * np.sin(2 * np.pi * 0.13 * t)
    return normalize(fade_loop(x, 0.35))


def sky_wind(seed: int) -> np.ndarray:
    """Looping high-altitude wind with slow gusts."""
    rng = np.random.default_rng(seed)
    n = int(8.0 * SR)
    t = np.arange(n, dtype=np.float32) / SR
    high = band_noise(n, rng, 180.0, 1500.0) * (0.35 + 0.25 * np.sin(2 * np.pi * 0.09 * t) + 0.15 * np.sin(2 * np.pi * 0.23 * t + 1.0))
    low = band_noise(n, rng, 30.0, 180.0) * (0.5 + 0.35 * np.sin(2 * np.pi * 0.07 * t))
    return normalize(fade_loop(high * 0.5 + low * 0.4, 0.8), 0.55)


def sky_whale_call(seed: int) -> np.ndarray:
    """Long low whale call that drifts up and down."""
    rng = np.random.default_rng(seed)
    n = int(5.0 * SR)
    t = np.arange(n, dtype=np.float32) / SR
    glide = 92.0 + 38.0 * np.sin(2 * np.pi * 0.11 * t) + 12.0 * np.sin(2 * np.pi * 0.37 * t)
    phase = 2 * np.pi * np.cumsum(glide) / SR
    x = np.sin(phase) * 0.5 + 0.25 * np.sin(2.0 * phase) + 0.12 * np.sin(3.0 * phase)
    env = np.sin(np.pi * t / t[-1]) ** 2
    x = x * env + band_noise(n, rng, 60.0, 300.0) * 0.12
    return normalize(fade_loop(x, 0.8), 0.6)


def sky_drifter_hum(seed: int) -> np.ndarray:
    """Soft humming pulse of a manta drifter."""
    rng = np.random.default_rng(seed)
    n = int(6.0 * SR)
    t = np.arange(n, dtype=np.float32) / SR
    x = np.sin(2 * np.pi * 138.6 * t) * (0.35 + 0.2 * np.sin(2 * np.pi * 0.3 * t))
    x += np.sin(2 * np.pi * 207.7 * t) * (0.18 + 0.12 * np.sin(2 * np.pi * 0.2 * t + 1.0))
    x += band_noise(n, rng, 100.0, 700.0) * 0.18
    return normalize(fade_loop(x, 0.7), 0.5)


def high_birds_flock(seed: int) -> np.ndarray:
    """Loose looping flock of high bird calls."""
    rng = np.random.default_rng(seed)
    n = int(7.0 * SR)
    x = band_noise(n, rng, 300.0, 1200.0) * 0.05
    for _ in range(26):
        i0 = int(rng.uniform(0.0, 6.3) * SR)
        ln = int(rng.uniform(0.08, 0.22) * SR)
        ln = min(ln, n - i0)
        tt = np.arange(ln, dtype=np.float32) / SR
        f0 = rng.uniform(2200.0, 3800.0)
        chirp = np.sin(2 * np.pi * (f0 + 900.0 * np.sin(2 * np.pi * 18.0 * tt)) * tt)
        env = np.sin(np.pi * tt / tt[-1]) ** 2
        x[i0 : i0 + ln] += chirp * env * rng.uniform(0.25, 0.6)
    return normalize(fade_loop(x, 0.6), 0.55)


def sky_predator_cry(seed: int) -> np.ndarray:
    """Sharp diving cry of the sky predator."""
    rng = np.random.default_rng(seed)
    n = int(2.2 * SR)
    t = np.arange(n, dtype=np.float32) / SR
    f = 760.0 - 420.0 * (t / t[-1]) + 80.0 * np.sin(2 * np.pi * 22.0 * t)
    phase = 2 * np.pi * np.cumsum(f) / SR
    x = np.sin(phase) * 0.55 + 0.3 * np.sin(2.0 * phase) + 0.15 * np.sin(3.0 * phase)
    x *= np.exp(-t * 1.9) * (1.0 - np.exp(-t * 60.0))
    x += band_noise(n, rng, 500.0, 2400.0) * np.exp(-t * 4.0) * 0.22
    return normalize(fade_loop(x, 0.3), 0.6)


def write_ogg(name: str, samples: np.ndarray) -> None:
    SFX_DIR.mkdir(parents=True, exist_ok=True)
    path = SFX_DIR / f"{name}.ogg"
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
                "ffmpeg", "-y", "-loglevel", "error", "-i", str(wav),
                "-ac", "1", "-c:a", "libvorbis", "-q:a", "3", str(path),
            ],
            check=True,
        )
    print(f"wrote {path.relative_to(ROOT)} ({len(samples) / SR:.2f}s)")


def main() -> None:
    ENTITY_DIR.mkdir(parents=True, exist_ok=True)
    LOOT_DIR.mkdir(parents=True, exist_ok=True)
    for mob_id, body, alignment, drops in MOBS:
        write_entity(mob_id, body, alignment)
        write_loot(mob_id, drops)
    print(f"wrote {len(MOBS)} entity configs and {len(MOBS)} loot tables")
    loops = {
        "cave_moss": cave_moss(701),
        "cave_crystal": cave_crystal(702),
        "cave_fungal": cave_fungal(703),
        "cave_ice": cave_ice(704),
        "cave_lava": cave_lava(705),
        "cave_abyss": cave_abyss(706),
    }
    for name, samples in loops.items():
        write_ogg(name, samples)
    theme_bases = {
        "moss": 520.0,
        "crystal": 780.0,
        "fungal": 360.0,
        "ice": 900.0,
        "lava": 260.0,
        "abyss": 180.0,
    }
    for i, (theme, base) in enumerate(theme_bases.items()):
        write_ogg(f"cave_{theme}_drip", cave_drip(800 + i, base))
        write_ogg(f"cave_{theme}_echo", cave_echo(810 + i, base * 0.6))
    write_ogg("sky_wind", sky_wind(900))
    write_ogg("sky_whale_call", sky_whale_call(910))
    write_ogg("sky_drifter_hum", sky_drifter_hum(911))
    write_ogg("high_birds_flock", high_birds_flock(912))
    write_ogg("sky_predator_cry", sky_predator_cry(913))


if __name__ == "__main__":
    main()
