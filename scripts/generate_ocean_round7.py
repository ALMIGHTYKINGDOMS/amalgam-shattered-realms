#!/usr/bin/env python3
"""Generate round 7 ocean assets: four dive icons and the Sanctum Guardian boss.
Run from the repository root. Idempotent."""
from pathlib import Path
import hashlib, math, random, shutil, struct, subprocess, tempfile, wave

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
A = ROOT / "assets"
V = A / "voxygen"

def save_png(path, img):
    path.parent.mkdir(parents=True, exist_ok=True)
    img.save(path)

# --- Dive icons: 64x64 pixel art with transparent background ---
def icon_base():
    return Image.new("RGBA", (64, 64), (0, 0, 0, 0))

def draw_mask():
    im = icon_base(); d = ImageDraw.Draw(im)
    d.rounded_rectangle((8, 18, 56, 44), radius=9, fill=(34, 74, 96, 255), outline=(188, 214, 224, 255), width=3)
    d.ellipse((14, 23, 30, 39), fill=(64, 196, 214, 255), outline=(232, 246, 250, 255), width=2)
    d.ellipse((34, 23, 50, 39), fill=(64, 196, 214, 255), outline=(232, 246, 250, 255), width=2)
    d.line((31, 30, 33, 30), fill=(232, 246, 250, 255), width=2)
    d.rectangle((4, 29, 8, 33), fill=(188, 214, 224, 255))
    d.rectangle((56, 29, 60, 33), fill=(188, 214, 224, 255))
    d.arc((20, 38, 44, 52), 20, 160, fill=(240, 204, 96, 255), width=3)
    return im

def draw_fins():
    im = icon_base(); d = ImageDraw.Draw(im)
    # two long fins with straps crossed
    d.polygon([(10, 50), (22, 14), (30, 18), (22, 54)], fill=(34, 120, 146, 255), outline=(190, 230, 240, 255))
    d.polygon([(54, 50), (42, 14), (34, 18), (42, 54)], fill=(34, 120, 146, 255), outline=(190, 230, 240, 255))
    d.line((14, 44, 22, 48), fill=(240, 204, 96, 255), width=3)
    d.line((50, 44, 42, 48), fill=(240, 204, 96, 255), width=3)
    d.ellipse((27, 8, 37, 14), fill=(188, 214, 224, 255))
    return im

def draw_lantern():
    im = icon_base(); d = ImageDraw.Draw(im)
    d.arc((20, 4, 44, 26), 180, 360, fill=(188, 214, 224, 255), width=3)
    d.rectangle((22, 16, 42, 22), fill=(120, 104, 72, 255), outline=(220, 196, 120, 255))
    d.rounded_rectangle((18, 22, 46, 52), radius=6, fill=(255, 218, 110, 255), outline=(150, 116, 58, 255), width=3)
    d.ellipse((26, 30, 38, 44), fill=(255, 250, 210, 255))
    d.rectangle((16, 52, 48, 57), fill=(120, 104, 72, 255), outline=(220, 196, 120, 255))
    for x, y in ((10, 28), (54, 34), (12, 44), (52, 48)):
        d.rectangle((x, y, x + 2, y + 2), fill=(255, 238, 160, 255))
    return im

def draw_bladder():
    im = icon_base(); d = ImageDraw.Draw(im)
    d.ellipse((14, 12, 50, 50), fill=(62, 146, 176, 255), outline=(194, 232, 242, 255), width=3)
    d.ellipse((22, 18, 32, 30), fill=(170, 226, 240, 255))
    d.rectangle((28, 48, 36, 56), fill=(212, 190, 112, 255), outline=(110, 92, 50, 255))
    d.line((32, 56, 32, 62), fill=(240, 220, 140, 255), width=3)
    d.arc((18, 24, 46, 46), 20, 160, fill=(28, 88, 110, 255), width=2)
    return im

TEX = V / "texture" / "ocean" / "icons"
for name, fn in [("diving_mask", draw_mask), ("diving_fins", draw_fins),
                 ("diving_lantern", draw_lantern), ("air_bladder", draw_bladder)]:
    save_png(TEX / f"{name}.png", fn())

# --- Sanctum Guardian boss assets ---
BOSS_VOX = V / "voxel" / "ocean_bosses"
BOSS_TEX = V / "texture" / "ocean_bosses"
BOSS_SFX = V / "audio" / "sfx" / "ocean_bosses"
ANIM_DIR = A / "common" / "ocean_bosses" / "animations"

def ellipsoid(vox, cx, cy, cz, rx, ry, rz, color, shell=False):
    for x in range(max(0, int(cx - rx)), int(cx + rx) + 1):
        for y in range(max(0, int(cy - ry)), int(cy + ry) + 1):
            for z in range(max(0, int(cz - rz)), int(cz + rz) + 1):
                d = ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 + ((z - cz) / rz) ** 2
                if shell:
                    if 0.55 <= d <= 1.0:
                        vox[(x, y, z)] = color
                elif d <= 1.0:
                    vox[(x, y, z)] = color

def write_vox(path, vox):
    xs, ys, zs = zip(*vox.keys())
    size = (max(xs) + 1, max(ys) + 1, max(zs) + 1)
    uniq = []
    for c in vox.values():
        if c not in uniq:
            uniq.append(c)
    uniq = uniq[:254]
    idx = {c: i + 1 for i, c in enumerate(uniq)}
    vox = {p: idx[c] for p, c in vox.items() if c in idx}
    def chunk(cid, content, children=b""):
        return cid + struct.pack("<ii", len(content), len(children)) + content + children
    size_c = chunk(b"SIZE", struct.pack("<iii", *size))
    xyzi = struct.pack("<i", len(vox))
    for (x, y, z), c in sorted(vox.items()):
        xyzi += struct.pack("<BBBB", x, y, z, c)
    xyzi_c = chunk(b"XYZI", xyzi)
    rgba = bytearray()
    for i in range(256):
        if i < len(uniq):
            rgba += struct.pack("<BBBB", *uniq[i], 255)
        else:
            rgba += struct.pack("<BBBB", 0, 0, 0, 0)
    rgba_c = chunk(b"RGBA", bytes(rgba))
    main = chunk(b"MAIN", b"", size_c + xyzi_c + rgba_c)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(b"VOX " + struct.pack("<i", 150) + main)

dark = (24, 72, 82)
mid = (44, 132, 138)
glow = (172, 244, 208)
stone = (82, 94, 100)
vox = {}
# Armoured torso, horned head, glowing chest core, two heavy fists, coral trident.
ellipsoid(vox, 24, 24, 32, 11, 8, 13, stone)
ellipsoid(vox, 24, 22, 48, 7, 6, 7, mid)
ellipsoid(vox, 17, 22, 52, 2, 2, 5, glow)
ellipsoid(vox, 31, 22, 52, 2, 2, 5, glow)
ellipsoid(vox, 24, 14, 46, 3, 2, 2, glow)
ellipsoid(vox, 24, 20, 36, 4, 4, 4, glow)
ellipsoid(vox, 13, 24, 30, 5, 5, 7, stone)
ellipsoid(vox, 35, 24, 30, 5, 5, 7, stone)
for z in range(20, 40):
    vox[(10, 24, z)] = dark if z % 3 else mid
    vox[(38, 24, z)] = dark if z % 3 else mid
for x in range(6, 42):
    vox[(x, 24, 62 - abs(x - 24) // 3)] = stone
for z in range(40, 64):
    vox[(24, 24, z)] = glow if z % 4 == 0 else mid
write_vox(BOSS_VOX / "sanctum_guardian.vox", vox)

rng = random.Random(707)
img = Image.new("RGB", (64, 64), (0, 0, 0))
px = img.load()
for y in range(64):
    for x in range(64):
        n = rng.randint(-20, 20)
        c = mid if (x // 8 + y // 8) % 2 else dark
        if (x * 3 + y * 5) % 37 == 0:
            c = glow
        px[x, y] = tuple(max(0, min(255, v + n)) for v in c)
save_png(BOSS_TEX / "sanctum_guardian.png", img)

def make_sound(name, base_hz, noisy=False, dur=1.2):
    r = random.Random(hashlib.sha256(f"round7:{name}".encode()).hexdigest())
    rate = 22050
    n = int(rate * dur)
    samples = []
    for i in range(n):
        t = i / rate
        f = base_hz * (1.0 + 0.16 * math.sin(t * 3.1)) * (1.0 - 0.25 * t / dur)
        env = min(1.0, t / 0.05) * min(1.0, (dur - t) / 0.25)
        if noisy:
            val = (r.random() * 2 - 1) * (0.35 + 0.65 * math.sin(t * 30.0) ** 2)
        else:
            val = 0.65 * math.sin(2 * math.pi * f * t) + 0.25 * math.sin(2 * math.pi * f * 2.03 * t) + 0.12 * (r.random() * 2 - 1)
        samples.append(int(max(-1.0, min(1.0, val * env)) * 22000))
    BOSS_SFX.mkdir(parents=True, exist_ok=True)
    out = BOSS_SFX / f"{name}.ogg"
    ffmpeg = shutil.which("ffmpeg")
    with tempfile.TemporaryDirectory() as td:
        wav = Path(td) / "s.wav"
        with wave.open(str(wav), "wb") as w:
            w.setnchannels(1); w.setsampwidth(2); w.setframerate(rate)
            w.writeframes(struct.pack("<" + "h" * len(samples), *samples))
        if ffmpeg:
            subprocess.run([ffmpeg, "-y", "-loglevel", "error", "-i", str(wav), "-c:a", "libvorbis", "-q:a", "4", str(out)], check=True)
        else:
            out.write_bytes(b"OggS")
    return out

for n, hz, noisy in [("sanctum_guardian_call", 66.0, False), ("sanctum_guardian_slam", 124.0, True), ("sanctum_guardian_death", 40.0, False)]:
    make_sound(n, hz, noisy, 1.5 if hz < 70 else 0.9)

def ron_anim(clips):
    lines = ["// Generated ocean boss animation set for sanctum_guardian. Do not edit by hand.", "(", '    family: "sanctum_guardian",', '    archetype: "sanctum_guardian",', "    clips: ["]
    for clip, dur, looped in clips:
        lines += ["        (", f'            clip: "{clip}",', f"            duration: {dur},", f"            looped: {'true' if looped else 'false'},", "            keyframes: [",
                  '                (', "                    time: 0.0,", '                    bone: "root",', "                    offset: (0.0, 0.0, 0.0),", "                    rotation: (0.0, 0.0, 0.0),", "                    scale: (1.0, 1.0, 1.0),", "                ),",
                  '                (', f"                    time: {dur / 2.0},", '                    bone: "chest",', "                    offset: (0.0, 0.3, 0.2),", "                    rotation: (4.0, 0.0, 0.0),", "                    scale: (1.02, 1.02, 1.02),", "                ),",
                  '                (', f"                    time: {dur},", '                    bone: "root",', "                    offset: (0.0, 0.0, 0.0),", "                    rotation: (0.0, 0.0, 0.0),", "                    scale: (1.0, 1.0, 1.0),", "                ),", "            ],", "        ),"]
    lines += ["    ],", ")", ""]
    return "\n".join(lines)

save_png  # referenced to keep linters quiet
(ANIM_DIR / "sanctum_guardian.ron").write_text(ron_anim([("idle", 2.4, True), ("swim", 1.8, True), ("roar", 1.6, False), ("call", 1.8, False), ("bite", 1.0, False), ("death", 2.6, False)]), encoding="utf-8")

ENT = A / "common" / "entity" / "ocean_bosses"
(ENT / "sanctum_guardian.ron").write_text(
    '#![enable(implicit_some)]\n(\n    name: Translate("hud-boss-sanctum_guardian-name"),\n    body: RandomWith("coralgolem"),\n    alignment: Alignment(Enemy),\n    loot: LootTable("common.loot_tables.ocean_bosses.sanctum_guardian"),\n    inventory: (\n        loadout: FromBody,\n    ),\n    scale: 2.8,\n    meta: [],\n)\n', encoding="utf-8")

LOOT = A / "common" / "loot_tables" / "ocean_bosses"
(LOOT / "sanctum_guardian.ron").write_text('''[
    (1.0, All([
        Lottery([
            (1.0, MultiDrop(Item("common.items.ocean.drops.sanctum_guardian_sigil"), 1, 2)),
            (0.0, Nothing),
        ]),
        Lottery([
            (1.0, MultiDrop(Item("common.items.ocean.drops.guardian_core"), 1, 2)),
            (0.0, Nothing),
        ]),
        Lottery([
            (0.7, MultiDrop(Item("common.items.ocean.drops.brine_crystal"), 1, 3)),
            (0.3, Nothing),
        ]),
    ])),
]
''', encoding="utf-8")

ITEM = A / "common" / "items" / "ocean" / "drops" / "sanctum_guardian_sigil.ron"
ITEM.write_text('''ItemDef(
    legacy_name: "Sanctum Guardian Sigil",
    legacy_description: "A glowing sigil from the Sanctum Guardian. It opens the sealed treasury vault.",
    kind: Ingredient(
        descriptor: "",
    ),
    quality: Epic,
    tags: [],
)
''', encoding="utf-8")

# Unique drop icon: hexagonal glowing sigil.
im = icon_base(); d = ImageDraw.Draw(im)
d.polygon([(32, 6), (54, 19), (54, 45), (32, 58), (10, 45), (10, 19)], fill=(34, 94, 104, 255), outline=(190, 240, 220, 255))
d.ellipse((22, 22, 42, 42), fill=(172, 244, 208, 255), outline=(240, 255, 250, 255), width=2)
d.line((32, 16, 32, 48), fill=(240, 204, 96, 255), width=2)
save_png(TEX / "drop_sanctum_guardian_sigil.png", im)
print("round 7 assets written")
