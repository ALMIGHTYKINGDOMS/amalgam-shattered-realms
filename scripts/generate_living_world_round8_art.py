#!/usr/bin/env python3
"""Generate the Round 8 living world art: season ground and leaf swatches,
season crop icons, companion portraits, waystone, claim block, home chest,
name sign and sailing boat sprite. Pure standard library, no image packages.

Run from the repository root:
    python scripts/generate_living_world_round8_art.py
"""
import os
import stat
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "assets", "common", "living_world", "art")


def png_bytes(width, height, pixels):
    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    raw = b"".join(b"\x00" + bytes(pixels[y * width * 4:(y + 1) * width * 4]) for y in range(height))
    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def clamp(v):
    return max(0, min(255, int(round(v))))


def shade(rgb, amount):
    return (clamp(rgb[0] + amount), clamp(rgb[1] + amount), clamp(rgb[2] + amount))


def write_png(name, width, height, painter):
    pixels = [0] * (width * height * 4)
    for y in range(height):
        for x in range(width):
            rgb, alpha = painter(x, y, width, height)
            i = (y * width + x) * 4
            pixels[i:i + 4] = [clamp(rgb[0]), clamp(rgb[1]), clamp(rgb[2]), clamp(255 * alpha)]
    os.makedirs(OUT, exist_ok=True)
    with open(os.path.join(OUT, name), "wb") as handle:
        handle.write(png_bytes(width, height, pixels))
    return name


def noise(x, y, seed):
    n = (x * 374761393 + y * 668265263 + seed * 1442695041) & 0xFFFFFFFF
    n = (n ^ (n >> 13)) * 1274126177 & 0xFFFFFFFF
    return ((n ^ (n >> 16)) & 0xFF) / 255.0


def ground_swatch(rgb, seed):
    def painter(x, y, w, h):
        n = noise(x // 2, y // 2, seed) * 26 - 13
        ridge = 8 if (x + y + seed) % 7 == 0 else 0
        return shade(rgb, n + ridge - 4), 1.0
    return painter


def leaf_swatch(rgb, seed, bare=False):
    def painter(x, y, w, h):
        if bare:
            trunk = abs(x - w // 2) <= 1 and y > h // 3
            if trunk:
                return (96, 72, 52), 1.0
            branch = (y > 5 and abs((x - w // 2) - (y - 5) * 0.6) < 1.2) or (
                y > 7 and abs((x - w // 2) + (y - 7) * 0.5) < 1.2
            )
            if branch:
                return (112, 86, 62), 1.0
            return (0, 0, 0), 0.0
        n = noise(x, y, seed) * 30 - 15
        edge = 0 if (x in (0, w - 1) or y in (0, h - 1)) else 10
        return shade(rgb, n + edge), 1.0
    return painter


def crop_icon(main_rgb, seed, tall=False):
    def painter(x, y, w, h):
        stem = abs(x - w // 2) <= 1 and y >= h // 2 - 2
        if stem:
            return (72, 128, 62), 1.0
        head_top = 2 if tall else h // 3
        head_bottom = h - 4 if tall else h - 4
        if 2 <= abs(x - w // 2) <= 5 and head_top <= y <= head_bottom:
            if (y + seed) % 3 == 0:
                return shade(main_rgb, -18), 1.0
            return shade(main_rgb, noise(x, y, seed) * 16 - 8), 1.0
        leaf = y > h - 5 and abs(x - w // 2) <= 5 - (h - y)
        if leaf:
            return (96, 158, 76), 1.0
        return (0, 0, 0), 0.0
    return painter


def companion_portrait(rgb, accent, seed):
    def painter(x, y, w, h):
        cx, cy = w / 2.0, h / 2.0
        d = (x - cx) ** 2 + (y - cy) ** 2
        if d <= (w * 0.36) ** 2:
            n = noise(x, y, seed) * 18 - 9
            if y < h * 0.36:
                return shade(rgb, 28 + n), 1.0  # hat or helm
            return shade(rgb, n), 1.0
        if abs(x - cx) <= w * 0.32 and y > h * 0.72:
            return accent, 1.0
        return (0, 0, 0), 0.0
    return painter


def waystone_icon(x, y, w, h):
    cx = w / 2.0
    if abs(x - cx) <= 4 and 3 <= y <= h - 3:
        if abs(x - cx) <= 1 and 8 <= y <= h - 12:
            return (120, 226, 255), 1.0
        return shade((146, 154, 170), noise(x, y, 7) * 22 - 11), 1.0
    if abs(x - cx) <= 5 and y in (h - 4, h - 3):
        return (104, 112, 126), 1.0
    return (0, 0, 0), 0.0


def block_icon(rgb, border, seed):
    def painter(x, y, w, h):
        if x in (0, 1, w - 2, w - 1) or y in (0, 1, h - 2, h - 1):
            return border, 1.0
        if (x + y) % 5 == 0:
            return shade(rgb, 22), 1.0
        return shade(rgb, noise(x, y, seed) * 20 - 10), 1.0
    return painter


def chest_icon(x, y, w, h):
    if 1 <= x < w - 1 and 2 <= y < h - 2:
        if y == h // 2:
            return (60, 44, 28), 1.0
        if abs(x - w // 2) <= 1 and abs(y - h // 2) <= 1:
            return (232, 196, 86), 1.0
        return shade((150, 108, 62), noise(x, y, 11) * 16 - 8), 1.0
    return (0, 0, 0), 0.0


def sign_icon(x, y, w, h):
    if 2 <= x < w - 2 and 2 <= y <= h // 2 + 1:
        if y in (4, 7):
            return (92, 64, 40), 1.0
        return (188, 150, 104), 1.0
    if abs(x - w // 2) <= 1 and y > h // 2:
        return (110, 80, 52), 1.0
    return (0, 0, 0), 0.0


def boat_icon(x, y, w, h):
    hull = y >= h - 9 and abs(x - w / 2.0) <= (w / 2.0 - 2) * (1.0 - (y - (h - 9)) / 12.0)
    if hull:
        return shade((120, 84, 52), noise(x, y, 5) * 16 - 8), 1.0
    mast = abs(x - w / 2.0) <= 0.8 and 3 <= y < h - 9
    if mast:
        return (98, 72, 48), 1.0
    sail = 5 <= x < w / 2.0 - 1 and 5 <= y < h - 12
    if sail:
        return (232, 226, 208) if (x + y) % 6 else (204, 196, 178), 1.0
    if y >= h - 3 and abs(x - w / 2.0) <= w / 2.0 - 3:
        return (72, 144, 196), 1.0
    return (0, 0, 0), 0.0


def main():
    files = []
    ground = {
        "season_spring_ground.png": (126, 178, 92),
        "season_summer_ground.png": (186, 170, 92),
        "season_autumn_ground.png": (152, 118, 74),
        "season_winter_ground.png": (198, 208, 218),
    }
    for i, (name, rgb) in enumerate(ground.items()):
        files.append((write_png(name, 16, 16, ground_swatch(rgb, i + 1)), "season ground"))
    leaves = {
        "season_spring_leaf.png": ((132, 204, 104), False),
        "season_summer_leaf.png": ((92, 162, 74), False),
        "season_autumn_leaf.png": ((206, 124, 48), False),
        "season_winter_leaf.png": ((118, 132, 146), True),
    }
    for i, (name, (rgb, bare)) in enumerate(leaves.items()):
        files.append((write_png(name, 16, 16, leaf_swatch(rgb, i + 11, bare)), "season leaf"))

    crops = {
        "crop_spring_barley.png": ((206, 184, 92), False),
        "crop_spring_pea.png": ((126, 190, 96), False),
        "crop_summer_oats.png": ((226, 202, 116), True),
        "crop_summer_berry.png": ((196, 78, 92), False),
        "crop_autumn_beet.png": ((142, 58, 92), False),
        "crop_autumn_cabbage.png": ((158, 188, 112), False),
        "crop_winter_kale.png": ((86, 126, 108), True),
        "crop_winter_turnip.png": ((224, 216, 196), False),
    }
    for i, (name, (rgb, tall)) in enumerate(crops.items()):
        files.append((write_png(name, 16, 16, crop_icon(rgb, i + 3, tall)), "season crop"))

    files.append((write_png("companion_mira.png", 24, 24, companion_portrait((196, 88, 74), (236, 204, 128), 2)), "companion look"))
    files.append((write_png("companion_borin.png", 24, 24, companion_portrait((76, 120, 186), (210, 196, 156), 4)), "companion look"))
    files.append((write_png("companion_sable.png", 24, 24, companion_portrait((92, 150, 104), (120, 96, 72), 6)), "companion look"))
    files.append((write_png("waystone.png", 24, 24, waystone_icon), "waystone"))
    files.append((write_png("claim_block.png", 16, 16, block_icon((120, 150, 172), (226, 214, 150), 8)), "player home claim block"))
    files.append((write_png("home_chest.png", 16, 16, chest_icon), "player home chest"))
    files.append((write_png("name_sign.png", 16, 16, sign_icon), "player home name sign"))
    files.append((write_png("sail_boat.png", 32, 32, boat_icon), "sailing ship"))

    manifest_path = os.path.join(ROOT, "assets", "common", "living_world", "round8_art.ron")
    lines = ["// Round 8 living world art manifest. Generated by", "// scripts/generate_living_world_round8_art.py.", "(", "    schema_version: 1,", "    art: ["]
    for name, purpose in files:
        lines.append(f'        (file: "art/{name}", purpose: "{purpose}"),')
    lines.extend(["    ],", ")", ""])
    with open(manifest_path, "w", encoding="utf-8", newline="\n") as handle:
        handle.write("\n".join(lines))
    print(f"wrote {len(files)} art files and round8_art.ron")


if __name__ == "__main__":
    main()
