"""Generate the Amalgam realistic PBR texture pack (albedo, normal, roughness).

Pure Python (no dependencies). Each map is 64x64 and tileable.
Run from the repo root: python scripts/gen_pbr_textures.py
"""

import math
import os
import random
import struct
import zlib

SIZE = 64
OUT_DIR = os.path.join("assets", "voxygen", "texture", "pbr")


def write_png(path, width, height, rows):
    """rows: list of bytearray RGB rows."""
    def chunk(tag, data):
        c = struct.pack(">I", len(data)) + tag + data
        return c + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    raw = b"".join(b"\x00" + bytes(row) for row in rows)
    png = b"\x89PNG\r\n\x1a\n"
    png += chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(raw, 9))
    png += chunk(b"IEND", b"")
    with open(path, "wb") as f:
        f.write(png)


def tile_noise(seed, cells, octaves=3):
    """Value noise on a torus, returns SIZE x SIZE floats in 0..1."""
    rng = random.Random(seed)
    layers = []
    amp = 1.0
    total = 0.0
    for o in range(octaves):
        n = cells * (2 ** o)
        grid = [[rng.random() for _ in range(n)] for _ in range(n)]
        layers.append((n, grid, amp))
        total += amp
        amp *= 0.5
    out = [[0.0] * SIZE for _ in range(SIZE)]
    for y in range(SIZE):
        for x in range(SIZE):
            v = 0.0
            for n, grid, a in layers:
                fx = x / SIZE * n
                fy = y / SIZE * n
                x0 = int(math.floor(fx)) % n
                y0 = int(math.floor(fy)) % n
                x1 = (x0 + 1) % n
                y1 = (y0 + 1) % n
                tx = fx - math.floor(fx)
                ty = fy - math.floor(fy)
                tx = tx * tx * (3 - 2 * tx)
                ty = ty * ty * (3 - 2 * ty)
                v00 = grid[y0][x0]
                v10 = grid[y0][x1]
                v01 = grid[y1][x0]
                v11 = grid[y1][x1]
                v += a * ((v00 * (1 - tx) + v10 * tx) * (1 - ty) + (v01 * (1 - tx) + v11 * tx) * ty)
            out[y][x] = v / total
    return out


def clamp(v, lo=0.0, hi=1.0):
    return max(lo, min(hi, v))


# family: (base rgb, height noise cells, height amplitude, roughness base, roughness var, metallic-ish spec)
FAMILIES = {
    "grass": ((64, 112, 42), 8, 0.8, 0.82, 0.12),
    "earth": ((104, 78, 52), 5, 1.0, 0.92, 0.08),
    "rock": ((112, 112, 118), 4, 1.4, 0.68, 0.18),
    "sand": ((194, 172, 118), 10, 0.45, 0.86, 0.08),
    "snow": ((224, 232, 240), 6, 0.35, 0.55, 0.12),
    "wood": ((118, 78, 44), 12, 0.7, 0.74, 0.12),
    "leaves": ((48, 96, 40), 9, 0.9, 0.78, 0.12),
    "ice": ((168, 206, 228), 5, 0.4, 0.22, 0.16),
}


def main():
    os.makedirs(OUT_DIR, exist_ok=True)
    total_bytes = 0
    for index, (name, (base, cells, hamp, rbase, rvar)) in enumerate(FAMILIES.items()):
        rng = random.Random(1000 + index)
        h = tile_noise(101 + index, cells)
        detail = tile_noise(202 + index, 24, octaves=1)
        # Wood wants vertical streaks.
        if name == "wood":
            for y in range(SIZE):
                for x in range(SIZE):
                    h[y][x] = clamp(0.5 + 0.5 * math.sin((x / SIZE) * 6 * math.pi * 3 + h[y][x] * 2.5))
        # Leaves want clumpy gaps.
        if name == "leaves":
            for y in range(SIZE):
                for x in range(SIZE):
                    h[y][x] = clamp(h[y][x] * 1.3 - 0.15)
        # Snow and ice get a small sparkle.
        sparkle = [[(rng.random() if (name in ("snow", "ice") and rng.random() < 0.03) else 0.0) for _ in range(SIZE)] for _ in range(SIZE)]

        albedo_rows = []
        normal_rows = []
        rough_rows = []
        for y in range(SIZE):
            arow = bytearray()
            nrow = bytearray()
            rrow = bytearray()
            for x in range(SIZE):
                hv = h[y][x]
                dv = detail[y][x]
                # Albedo with height-based shading and slight noise variation.
                shade = 0.72 + 0.42 * hv + 0.10 * (dv - 0.5)
                if name == "grass":
                    col = (base[0] * shade, base[1] * shade, base[2] * shade)
                    col = (col[0] * (0.9 + 0.2 * dv), col[1] * (0.9 + 0.15 * hv), col[2] * 0.9)
                elif name == "snow":
                    col = (base[0] * (0.92 + 0.1 * hv), base[1] * (0.92 + 0.1 * hv), base[2] * (0.94 + 0.08 * hv))
                elif name == "ice":
                    col = (base[0] * (0.85 + 0.25 * hv), base[1] * (0.88 + 0.2 * hv), base[2] * (0.95 + 0.1 * hv))
                else:
                    col = (base[0] * shade, base[1] * shade, base[2] * shade)
                s = sparkle[y][x]
                for c in col:
                    arow.append(int(clamp(c + s * 90, 0, 255)))
                # Normal map from height gradient (wrap for tiling).
                hl = h[y][(x - 1) % SIZE]
                hr = h[y][(x + 1) % SIZE]
                hu = h[(y - 1) % SIZE][x]
                hd = h[(y + 1) % SIZE][x]
                dx = (hr - hl) * hamp * 2.2
                dy = (hd - hu) * hamp * 2.2
                nz = 1.0
                length = math.sqrt(dx * dx + dy * dy + nz * nz)
                nx, ny, nz = -dx / length, -dy / length, nz / length
                nrow.append(int(clamp((nx * 0.5 + 0.5) * 255, 0, 255)))
                nrow.append(int(clamp((ny * 0.5 + 0.5) * 255, 0, 255)))
                nrow.append(int(clamp((nz * 0.5 + 0.5) * 255, 0, 255)))
                # Roughness map: lower where shiny (ice/snow) and in valleys.
                rv = clamp(rbase + rvar * (dv - 0.5) - 0.12 * (hv - 0.5) * amp_sign(name))
                rv = int(clamp(rv, 0.05, 1.0) * 255)
                rrow.extend((rv, rv, rv))
            albedo_rows.append(arow)
            normal_rows.append(nrow)
            rough_rows.append(rrow)

        for suffix, rows in (("albedo", albedo_rows), ("normal", normal_rows), ("roughness", rough_rows)):
            path = os.path.join(OUT_DIR, f"{name}_{suffix}.png")
            write_png(path, SIZE, SIZE, rows)
            size = os.path.getsize(path)
            total_bytes += size
            print(f"{path}: {size} bytes")
    print(f"total: {total_bytes} bytes")


def amp_sign(name):
    return 1.0 if name in ("rock", "wood") else 0.5


if __name__ == "__main__":
    main()
