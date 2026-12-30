#!/usr/bin/env python3
"""Generate the Amalgam: The Shattered Realms brand asset family.

Outputs:
  brand/logo/amalgam-mark.svg
  brand/logo/amalgam-compact.svg
  brand/logo/amalgam-compact.png
  brand/logo/amalgam-horizontal.svg
  brand/logo/amalgam-horizontal.png
  brand/icon/amalgam-icon.svg
  brand/icon/amalgam-icon-1024.png
  brand/icon/amalgam-icon-256.png
  brand/icon/amalgam.ico
  brand/banner/amalgam-banner.png

Runtime copies installed for the game:
  assets/voxygen/element/v_logo.png
  assets/voxygen/logo.ico
  assets/voxygen/com.amalgam.shatteredrealms.png

Requirements:
  Python 3.11+, Pillow, fontTools, and ImageMagick 7 (`magick` on PATH or MAGICK set).
  Vector text is converted to outlines, so consumers of the SVG files need no fonts.
"""

from __future__ import annotations

import math
import os
import random
import shutil
import subprocess
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parents[2]
FONT_TITLE = ROOT / "assets/voxygen/font/Metamorphous-Regular.ttf"
FONT_SUBTITLE = ROOT / "assets/voxygen/font/OpenSans-Regular.ttf"

BRAND_ROOT = ROOT / "brand"
LOGO_DIR = BRAND_ROOT / "logo"
ICON_DIR = BRAND_ROOT / "icon"
BANNER_DIR = BRAND_ROOT / "banner"

TITLE = "AMALGAM"
SUBTITLE = "THE SHATTERED REALMS"
TAGLINE = "A WORLD FORGED FROM WHAT BROKE"

INK = "#07111D"
BONE = "#F4EFE4"
AMBER = "#F2BC68"
TEAL = "#2ED9C8"

MARK_LEFT = "256,36 238,128 268,206 236,284 264,364 256,476 65.5,366 65.5,146"
MARK_RIGHT = "256,36 446.5,146 446.5,366 256,476 264,364 236,284 268,206 238,128"
SEAM_PATH = "M256,36 L238,128 L268,206 L236,284 L264,364 L256,476"


def run(cmd: list[str]) -> None:
    subprocess.run(cmd, check=True)


def magick() -> str:
    exe = os.environ.get("MAGICK") or shutil.which("magick")
    if not exe:
        raise SystemExit("ImageMagick 7 is required: put `magick` on PATH or set MAGICK.")
    return exe


def font_metrics(font_path: Path, size: float, text: str, tracking: float) -> tuple[float, tuple[float, float, float, float]]:
    """Return (advance width, ink bounds) for outlined text on baseline y=0."""
    font = TTFont(str(font_path))
    units = font["head"].unitsPerEm
    scale = size / units
    cmap = font.getBestCmap()
    glyph_set = font.getGlyphSet()
    hmtx = font["hmtx"]
    x = 0.0
    bounds: list[float] | None = None
    for ch in text:
        glyph_name = cmap[ord(ch)]
        glyph = glyph_set[glyph_name]
        pen = BoundsPen(glyph_set)
        glyph.draw(TransformPen(pen, (scale, 0, 0, -scale, x, 0)))
        if pen.bounds is not None:
            if bounds is None:
                bounds = list(pen.bounds)
            else:
                bounds[0] = min(bounds[0], pen.bounds[0])
                bounds[1] = min(bounds[1], pen.bounds[1])
                bounds[2] = max(bounds[2], pen.bounds[2])
                bounds[3] = max(bounds[3], pen.bounds[3])
        x += hmtx[glyph_name][0] * scale + tracking
    width = x - tracking
    return width, tuple(bounds or (0.0, 0.0, 0.0, 0.0))


def text_path(font_path: Path, size: float, text: str, tracking: float, x: float, baseline: float) -> tuple[str, float]:
    """Return an SVG path `d` and its advance width, with text converted to outlines."""
    font = TTFont(str(font_path))
    units = font["head"].unitsPerEm
    scale = size / units
    cmap = font.getBestCmap()
    glyph_set = font.getGlyphSet()
    hmtx = font["hmtx"]
    commands: list[str] = []
    cursor = x
    for ch in text:
        glyph_name = cmap[ord(ch)]
        glyph = glyph_set[glyph_name]
        pen = SVGPathPen(glyph_set)
        glyph.draw(TransformPen(pen, (scale, 0, 0, -scale, cursor, baseline)))
        part = pen.getCommands()
        if part:
            commands.append(part)
        cursor += hmtx[glyph_name][0] * scale + tracking
    return " ".join(commands), cursor - tracking - x


def fit_title(max_width: float, tracking_ratio: float = 0.075) -> tuple[int, float, float]:
    for size in range(170, 60, -1):
        tracking = round(size * tracking_ratio, 2)
        width, _ = font_metrics(FONT_TITLE, size, TITLE, tracking)
        if width <= max_width:
            return size, tracking, width
    raise RuntimeError("Could not fit title into the requested width")


def mark_defs(prefix: str) -> str:
    return f"""
  <linearGradient id="{prefix}-left" x1="0.05" y1="0" x2="0.9" y2="1">
    <stop offset="0" stop-color="#6AF1DF"/>
    <stop offset="0.42" stop-color="#24C1C3"/>
    <stop offset="1" stop-color="#08687D"/>
  </linearGradient>
  <linearGradient id="{prefix}-right" x1="0.9" y1="0" x2="0.1" y2="1">
    <stop offset="0" stop-color="#FFEDC2"/>
    <stop offset="0.4" stop-color="#F7B85C"/>
    <stop offset="1" stop-color="#C86A2D"/>
  </linearGradient>
  <linearGradient id="{prefix}-seam" gradientUnits="userSpaceOnUse" x1="0" y1="36" x2="0" y2="476">
    <stop offset="0" stop-color="#FFF1B8"/>
    <stop offset="0.48" stop-color="#FFC857"/>
    <stop offset="1" stop-color="#FF9948"/>
  </linearGradient>"""


def mark_group(prefix: str, transform: str = "") -> str:
    """Return the shard-hex mark in its native 512x512 coordinate space."""
    return f"""
  <g transform="{transform}">
    <polygon points="{MARK_LEFT}" fill="url(#{prefix}-left)"/>
    <polygon points="{MARK_RIGHT}" fill="url(#{prefix}-right)"/>
    <polygon points="256,36 238,128 110,176 65.5,146" fill="#FFFFFF" opacity="0.11"/>
    <polygon points="65.5,366 232,302 264,364 256,476" fill="#042B38" opacity="0.30"/>
    <polygon points="446.5,146 256,36 238,128 400,176" fill="#FFFFFF" opacity="0.13"/>
    <polygon points="446.5,366 283,310 264,364 256,476" fill="#7A3314" opacity="0.22"/>
    <path d="M256,36 L65.5,146 L65.5,366 L256,476" fill="none" stroke="#FFFFFF" stroke-opacity="0.18" stroke-width="3"/>
    <path d="M256,36 L446.5,146 L446.5,366 L256,476" fill="none" stroke="#FFF1C9" stroke-opacity="0.25" stroke-width="3"/>
    <path d="{SEAM_PATH}" fill="none" stroke="#030912" stroke-width="23" stroke-linejoin="round"/>
    <path d="{SEAM_PATH}" fill="none" stroke="url(#{prefix}-seam)" stroke-width="9" stroke-linejoin="round"/>
    <path d="{SEAM_PATH}" fill="none" stroke="#FFF5CE" stroke-opacity="0.82" stroke-width="2.5" stroke-linejoin="round"/>
  </g>"""


def write_mark_svg() -> None:
    svg = f"""<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512" role="img" aria-labelledby="title desc">
  <title id="title">Amalgam mark</title>
  <desc id="desc">A faceted hexagonal crystal split into teal and amber halves and bound by a molten gold seam.</desc>
  <defs>{mark_defs("mark")}
  </defs>{mark_group("mark")}
</svg>
"""
    (LOGO_DIR / "amalgam-mark.svg").write_text(svg, encoding="utf-8")


def write_horizontal_svg() -> dict[str, float]:
    left = 372.0
    max_width = 760.0
    size, tracking, title_width = fit_title(max_width)
    _, title_bounds = font_metrics(FONT_TITLE, size, TITLE, tracking)
    title_top = 132.0
    title_baseline = title_top - title_bounds[1]
    title_bottom = title_baseline + title_bounds[3]
    title_x = left + (max_width - title_width) / 2.0
    title_d, _ = text_path(FONT_TITLE, size, TITLE, tracking, title_x, title_baseline)

    sub_size = 26
    sub_tracking = 8.2
    sub_width, _ = font_metrics(FONT_SUBTITLE, sub_size, SUBTITLE, sub_tracking)
    line_y = title_bottom + 26.0
    sub_baseline = line_y + 43.0
    sub_d, _ = text_path(FONT_SUBTITLE, sub_size, SUBTITLE, sub_tracking, left, sub_baseline)

    svg = f"""<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="400" viewBox="0 0 1200 400" role="img" aria-labelledby="title desc">
  <title id="title">Amalgam: The Shattered Realms</title>
  <desc id="desc">The Amalgam shard-hex mark beside the serif wordmark AMALGAM and the subtitle THE SHATTERED REALMS.</desc>
  <defs>{mark_defs("horiz")}
    <linearGradient id="word-fill" gradientUnits="userSpaceOnUse" x1="0" y1="{title_top:.2f}" x2="0" y2="{title_bottom:.2f}">
      <stop offset="0" stop-color="#FFFEFA"/>
      <stop offset="1" stop-color="#D9D1BF"/>
    </linearGradient>
  </defs>
  {mark_group("horiz", "translate(44 44) scale(0.62)")}
  <path d="{title_d}" fill="url(#word-fill)"/>
  <rect x="{left:.2f}" y="{line_y:.2f}" width="76" height="3" rx="1.5" fill="{AMBER}"/>
  <path d="{sub_d}" fill="{AMBER}" stroke="{AMBER}" stroke-width="0.55" stroke-linejoin="round"/>
</svg>
"""
    (LOGO_DIR / "amalgam-horizontal.svg").write_text(svg, encoding="utf-8")
    return {
        "title_size": size,
        "title_tracking": tracking,
        "title_width": title_width,
        "subtitle_width": sub_width,
        "sub_baseline": sub_baseline,
    }


def write_compact_svg() -> None:
    """A tighter lockup for the in-game main menu and other narrow placements."""
    max_width = 590.0
    size, tracking, title_width = fit_title(max_width, tracking_ratio=0.07)
    _, bounds = font_metrics(FONT_TITLE, size, TITLE, tracking)
    title_x = 280.0 + (max_width - title_width) / 2.0
    title_top = 150.0 - (bounds[3] - bounds[1]) / 2.0
    baseline = title_top - bounds[1]
    title_d, _ = text_path(FONT_TITLE, size, TITLE, tracking, title_x, baseline)
    svg = f"""<svg xmlns="http://www.w3.org/2000/svg" width="900" height="300" viewBox="0 0 900 300" role="img" aria-labelledby="title desc">
  <title id="title">Amalgam</title>
  <desc id="desc">Compact Amalgam lockup: the shard-hex mark beside the AMALGAM wordmark.</desc>
  <defs>{mark_defs("compact")}
    <linearGradient id="compact-word-fill" gradientUnits="userSpaceOnUse" x1="0" y1="{title_top:.2f}" x2="0" y2="{title_top + (bounds[3] - bounds[1]):.2f}">
      <stop offset="0" stop-color="#FFFEFA"/>
      <stop offset="1" stop-color="#DDD5C3"/>
    </linearGradient>
  </defs>
  {mark_group("compact", "translate(20 22) scale(0.51)")}
  <path d="{title_d}" fill="url(#compact-word-fill)" stroke="url(#compact-word-fill)" stroke-width="1.2" stroke-linejoin="round"/>
</svg>
"""
    (LOGO_DIR / "amalgam-compact.svg").write_text(svg, encoding="utf-8")


def write_icon_svg() -> None:
    svg = f"""<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024" role="img" aria-labelledby="title desc">
  <title id="title">Amalgam app icon</title>
  <desc id="desc">A rounded dark tile containing the teal-and-amber Amalgam shard crystal with a glowing gold seam.</desc>
  <defs>
    <clipPath id="tile-clip"><rect width="1024" height="1024" rx="216"/></clipPath>
    <linearGradient id="tile-bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#172C40"/>
      <stop offset="0.55" stop-color="#0C1B29"/>
      <stop offset="1" stop-color="#060C15"/>
    </linearGradient>
    <radialGradient id="glow-teal" cx="0.5" cy="0.5" r="0.5">
      <stop offset="0" stop-color="#2ED9C8" stop-opacity="0.34"/>
      <stop offset="1" stop-color="#2ED9C8" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="glow-amber" cx="0.5" cy="0.5" r="0.5">
      <stop offset="0" stop-color="#F4B860" stop-opacity="0.27"/>
      <stop offset="1" stop-color="#F4B860" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="floor-shadow" cx="0.5" cy="0.5" r="0.5">
      <stop offset="0" stop-color="#01050A" stop-opacity="0.72"/>
      <stop offset="1" stop-color="#01050A" stop-opacity="0"/>
    </radialGradient>
    <filter id="blur-16" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="16"/></filter>
    {mark_defs("icon")}
  </defs>
  <g clip-path="url(#tile-clip)">
    <rect width="1024" height="1024" fill="url(#tile-bg)"/>
    <circle cx="236" cy="842" r="430" fill="url(#glow-teal)"/>
    <circle cx="812" cy="190" r="410" fill="url(#glow-amber)"/>
    <ellipse cx="512" cy="822" rx="310" ry="52" fill="url(#floor-shadow)"/>
    <g opacity="0.28" filter="url(#blur-16)" transform="translate(0 22)">
      <polygon points="{MARK_LEFT}" fill="#01050A"/>
      <polygon points="{MARK_RIGHT}" fill="#01050A"/>
    </g>
  </g>
  {mark_group("icon", "translate(189.4 189.4) scale(1.26)")}
  <rect x="18" y="18" width="988" height="988" rx="200" fill="none" stroke="#FFFFFF" stroke-opacity="0.09" stroke-width="3"/>
  <rect x="34" y="34" width="956" height="956" rx="184" fill="none" stroke="#9DE8E0" stroke-opacity="0.06" stroke-width="2"/>
</svg>
"""
    (ICON_DIR / "amalgam-icon.svg").write_text(svg, encoding="utf-8")


def rasterize(svg_path: Path, png_path: Path, width: int | None = None, height: int | None = None) -> None:
    cmd = [magick(), "-background", "none", str(svg_path)]
    if width is not None and height is not None:
        cmd += ["-resize", f"{width}x{height}"]
    # Strip timestamps and ancillary metadata so regeneration is byte-stable.
    cmd += ["-strip", str(png_path)]
    run(cmd)


def make_ico(png_1024: Path, ico_path: Path) -> None:
    image = Image.open(png_1024).convert("RGBA")
    sizes = [(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
    image.save(ico_path, format="ICO", sizes=sizes)


def lerp_color(a: tuple[int, int, int], b: tuple[int, int, int], t: float) -> tuple[int, int, int]:
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))  # type: ignore[return-value]


def tracked_text(
    draw: ImageDraw.ImageDraw,
    center_x: float,
    top_y: float,
    text: str,
    font: ImageFont.FreeTypeFont,
    fill: tuple[int, int, int, int],
    tracking: float,
) -> None:
    advances = [draw.textlength(ch, font=font) for ch in text]
    total = sum(advances) + tracking * (len(text) - 1)
    x = center_x - total / 2.0
    for ch, advance in zip(text, advances):
        draw.text((x, top_y), ch, font=font, fill=fill)
        x += advance + tracking


def make_banner(horizontal_png: Path) -> None:
    ss = 2
    w, h = 1600 * ss, 600 * ss
    random.seed(1818)

    # Base diagonal gradient.
    bg = Image.new("RGB", (w, h))
    px = bg.load()
    c0 = (6, 15, 26)
    c1 = (15, 37, 54)
    for y in range(h):
        for x in range(w):
            t = min(1.0, max(0.0, (x / w) * 0.62 + (y / h) * 0.38))
            px[x, y] = lerp_color(c0, c1, t)
    canvas = bg.convert("RGBA")

    # Large atmospheric glows.
    glow = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    gd.ellipse((int(-330 * ss), int(190 * ss), int(560 * ss), int(1080 * ss)), fill=(36, 207, 196, 76))
    gd.ellipse((int(1080 * ss), int(-350 * ss), int(1980 * ss), int(500 * ss)), fill=(244, 180, 88, 64))
    gd.ellipse((int(450 * ss), int(-240 * ss), int(1150 * ss), int(460 * ss)), fill=(72, 92, 178, 36))
    glow = glow.filter(ImageFilter.GaussianBlur(210 * ss))
    canvas = Image.alpha_composite(canvas, glow)

    layer = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    ld = ImageDraw.Draw(layer)
    cx, cy = 800 * ss, 300 * ss

    # Multi-faceted shards pushed toward the corners so the center stays legible.
    edges = [(0.0, 0.25), (0.0, 0.75), (1.0, 0.2), (1.0, 0.8), (0.24, 0.0), (0.74, 0.0), (0.26, 1.0), (0.78, 1.0)]
    for index, (ex, ey) in enumerate(edges):
        for _ in range(3):
            bx = ex * w + random.uniform(-150, 150) * ss
            by = ey * h + random.uniform(-95, 95) * ss
            length = random.uniform(70, 190) * ss
            angle = math.atan2(cy - by, cx - bx) + random.uniform(-0.65, 0.65)
            spread = random.uniform(0.28, 0.6)
            p1 = (bx + length * math.cos(angle), by + length * math.sin(angle))
            p2 = (bx + length * 0.53 * math.cos(angle + spread), by + length * 0.53 * math.sin(angle + spread))
            warm = index in (1, 2, 3, 5)
            base = (246, 185, 92) if warm else (62, 220, 207)
            alpha = random.randint(18, 58)
            ld.polygon([(bx, by), p1, p2], fill=(*base, alpha))
            ld.line([(bx, by), p1], fill=(*base, min(105, alpha + 45)), width=2 * ss)
            inner = (bx * 0.7 + p1[0] * 0.3, by * 0.7 + p1[1] * 0.3)
            ld.line([inner, p2], fill=(*base, min(80, alpha + 24)), width=1 * ss)

    # Faint fracture lines near the corners.
    for _ in range(9):
        side = random.choice(("left", "right"))
        x0 = random.uniform(0, 250) * ss if side == "left" else w - random.uniform(0, 250) * ss
        y0 = random.uniform(0, h)
        ang = random.uniform(-0.55, 0.55) + (0.0 if side == "left" else math.pi)
        length = random.uniform(130, 380) * ss
        last = (x0, y0)
        points = [last]
        for _ in range(3):
            nx = last[0] + length / 3 * math.cos(ang + random.uniform(-0.3, 0.3))
            ny = last[1] + length / 3 * math.sin(ang + random.uniform(-0.3, 0.3))
            points.append((nx, ny))
            last = (nx, ny)
        ld.line(points, fill=(190, 226, 228, random.randint(18, 42)), width=1 * ss)

    layer = layer.filter(ImageFilter.GaussianBlur(0.7 * ss))
    canvas = Image.alpha_composite(canvas, layer)

    # Vignette.
    vignette = Image.new("L", (w, h), 0)
    vd = ImageDraw.Draw(vignette)
    vd.ellipse((int(-w * 0.18), int(-h * 0.32), int(w * 1.18), int(h * 1.32)), fill=255)
    vignette = vignette.filter(ImageFilter.GaussianBlur(170 * ss))
    dark = Image.new("RGBA", (w, h), (2, 7, 13, 255))
    dark.putalpha(Image.eval(vignette, lambda v: int((255 - v) * 0.62)))
    canvas = Image.alpha_composite(canvas, dark)

    # Horizontal logo.
    logo = Image.open(horizontal_png).convert("RGBA")
    lw = int(1040 * ss)
    lh = int(round(lw * logo.height / logo.width))
    logo = logo.resize((lw, lh), Image.Resampling.LANCZOS)
    canvas.alpha_composite(logo, ((w - lw) // 2, int(58 * ss)))

    draw = ImageDraw.Draw(canvas)
    tag_font = ImageFont.truetype(str(FONT_SUBTITLE), int(28 * ss))
    tag_top = int(456 * ss)
    tracked_text(draw, w / 2, tag_top, TAGLINE, tag_font, (242, 188, 104, 255), 7.2 * ss)

    # Small flanking rules keep the tagline anchored.
    rule_y = int(472 * ss)
    rule_w = int(52 * ss)
    gap = int(26 * ss)
    line_col = (242, 188, 104, 135)
    # The measured tagline width mirrors tracked_text.
    advances = [draw.textlength(ch, font=tag_font) for ch in TAGLINE]
    text_w = sum(advances) + 7.2 * ss * (len(TAGLINE) - 1)
    left_end = int(w / 2 - text_w / 2 - gap)
    right_start = int(w / 2 + text_w / 2 + gap)
    draw.rectangle((left_end - rule_w, rule_y, left_end, rule_y + 2 * ss), fill=line_col)
    draw.rectangle((right_start, rule_y, right_start + rule_w, rule_y + 2 * ss), fill=line_col)

    out = canvas.convert("RGB").resize((1600, 600), Image.Resampling.LANCZOS)
    out.save(BANNER_DIR / "amalgam-banner.png", optimize=True)


def install_runtime_assets(ico_path: Path, icon_256: Path) -> None:
    shutil.copyfile(LOGO_DIR / "amalgam-compact.png", ROOT / "assets/voxygen/element/v_logo.png")
    shutil.copyfile(ico_path, ROOT / "assets/voxygen/logo.ico")
    shutil.copyfile(icon_256, ROOT / "assets/voxygen/com.amalgam.shatteredrealms.png")


def main() -> None:
    for directory in (LOGO_DIR, ICON_DIR, BANNER_DIR, ROOT / "assets/voxygen/element", ROOT / "assets/voxygen"):
        directory.mkdir(parents=True, exist_ok=True)

    write_mark_svg()
    metrics = write_horizontal_svg()
    write_compact_svg()
    write_icon_svg()

    rasterize(LOGO_DIR / "amalgam-horizontal.svg", LOGO_DIR / "amalgam-horizontal.png", 1200, 400)
    rasterize(LOGO_DIR / "amalgam-compact.svg", LOGO_DIR / "amalgam-compact.png", 900, 300)
    rasterize(ICON_DIR / "amalgam-icon.svg", ICON_DIR / "amalgam-icon-1024.png", 1024, 1024)

    icon_1024 = Image.open(ICON_DIR / "amalgam-icon-1024.png").convert("RGBA")
    icon_1024.resize((256, 256), Image.Resampling.LANCZOS).save(ICON_DIR / "amalgam-icon-256.png", optimize=True)
    make_ico(ICON_DIR / "amalgam-icon-1024.png", ICON_DIR / "amalgam.ico")

    make_banner(LOGO_DIR / "amalgam-horizontal.png")
    install_runtime_assets(ICON_DIR / "amalgam.ico", ICON_DIR / "amalgam-icon-256.png")

    print("Generated Amalgam brand assets:")
    for key, value in metrics.items():
        print(f"  {key}: {value:.2f}" if isinstance(value, float) else f"  {key}: {value}")


if __name__ == "__main__":
    main()
