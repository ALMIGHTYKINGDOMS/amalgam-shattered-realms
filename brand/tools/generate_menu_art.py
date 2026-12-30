#!/usr/bin/env python3
"""Generate the Amalgam main-menu backdrop and installer art from the key art.

Input:
  brand/source/key-art.jpg               voxel shattered-realms key art

Outputs:
  brand/backgrounds/amalgam-menu-1920x1080.png
  assets/voxygen/background/bg_main.jpg  (runtime main-menu backdrop)
  brand/installer/welcome.bmp            (NSIS welcome bitmap, 164x314)
  brand/installer/header.bmp             (NSIS header bitmap, 150x57)

Requirements: Python 3.11+, Pillow, numpy.
"""

from __future__ import annotations

from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
KEY_ART = ROOT / "brand/source/key-art.jpg"
W, H = 1920, 1080
INK = np.array([5, 11, 20], dtype=np.float32)


def load_16x9() -> Image.Image:
    src = Image.open(KEY_ART).convert("RGB")
    sw, sh = src.size
    target = 16 / 9
    if sw / sh > target:
        cw = int(round(sh * target))
        x0 = (sw - cw) // 2
        box = (x0, 0, x0 + cw, sh)
    else:
        ch = int(round(sw / target))
        y0 = (sh - ch) // 2
        box = (0, y0, sw, y0 + ch)
    return src.crop(box).resize((W, H), Image.Resampling.LANCZOS)


def generate() -> None:
    out = load_16x9().filter(ImageFilter.UnsharpMask(radius=1.6, percent=55, threshold=2))

    # Soft vignette, bottom darkening for the version label, light top veil.
    arr = np.asarray(out, dtype=np.float32)
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    nx = (xx / (W - 1)) * 2.0 - 1.0
    ny = (yy / (H - 1)) * 2.0 - 1.0
    radius = np.sqrt((nx * 0.92) ** 2 + (ny * 0.86) ** 2)
    vignette = np.clip((radius - 0.58) / 0.72, 0.0, 1.0) ** 1.8 * 0.40
    bottom = np.clip((ny - 0.55) / 0.45, 0.0, 1.0) ** 1.5 * 0.34
    top = np.clip((-ny - 0.62) / 0.38, 0.0, 1.0) ** 1.6 * 0.16
    alpha = np.clip(vignette + bottom + top, 0.0, 0.60)[..., None]
    arr = arr * (1.0 - alpha) + INK[None, None, :] * alpha
    out = Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8))

    bg_dir = ROOT / "brand/backgrounds"
    inst_dir = ROOT / "brand/installer"
    bg_dir.mkdir(parents=True, exist_ok=True)
    inst_dir.mkdir(parents=True, exist_ok=True)

    master = bg_dir / "amalgam-menu-1920x1080.png"
    out.save(master, optimize=True)
    runtime = ROOT / "assets/voxygen/background/bg_main.jpg"
    out.save(runtime, "JPEG", quality=90, optimize=True, progressive=True)

    # Installer welcome bitmap: portrait crop centered on the crystal shard,
    # with a darkening gradient at the bottom for installer text.
    crop_w = int(round(H * 164 / 314))
    center_x = int(round(W * 0.62))
    x0 = max(0, min(W - crop_w, center_x - crop_w // 2))
    welcome = out.crop((x0, 0, x0 + crop_w, H)).resize((164, 314), Image.Resampling.LANCZOS).convert("RGBA")
    grad = np.zeros((314, 164, 4), dtype=np.uint8)
    ys = np.linspace(0.0, 1.0, 314, dtype=np.float32)
    alpha_col = (18 + 150 * np.clip((ys - 0.35) / 0.65, 0.0, 1.0) ** 1.4).astype(np.uint8)
    grad[..., 0] = 4
    grad[..., 1] = 10
    grad[..., 2] = 18
    grad[..., 3] = alpha_col[:, None]
    welcome = Image.alpha_composite(welcome, Image.fromarray(grad)).convert("RGB")
    welcome.save(inst_dir / "welcome.bmp", "BMP")

    # Installer header bitmap: crop of the crystal and sunset sky.
    hx = int(round(W * 0.62)) - 250
    hy = 150
    header = out.crop((hx, hy, hx + 450, hy + 171)).resize((150, 57), Image.Resampling.LANCZOS)
    header.save(inst_dir / "header.bmp", "BMP")

    print(f"wrote {master.relative_to(ROOT)} ({master.stat().st_size} bytes)")
    print(f"wrote {runtime.relative_to(ROOT)} ({runtime.stat().st_size} bytes)")
    print(f"wrote {(inst_dir / 'welcome.bmp').relative_to(ROOT)} and header.bmp")


if __name__ == "__main__":
    generate()
