#!/usr/bin/env python3
"""Generate the Amalgam: The Shattered Realms brand asset family.

Source artwork (project-owned, see brand/README.md):
  brand/source/emblem.jpg    crystal shard emblem (square, dark navy ground)
  brand/source/key-art.jpg   voxel shattered-realms key art (wide)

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

The emblem art is placed in rounded badges beside a Metamorphous wordmark.
The SVG files keep the wordmark as outlines and embed the 256 px badge as PNG,
so consumers need no fonts or network access.

Requirements:
  Python 3.11+, Pillow, fontTools, numpy.
"""

from __future__ import annotations

import base64
import io
import math
import shutil
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parents[2]
FONT_TITLE = ROOT / "assets/voxygen/font/Metamorphous-Regular.ttf"
FONT_SUBTITLE = ROOT / "assets/voxygen/font/OpenSans-Regular.ttf"
SOURCE_DIR = ROOT / "brand/source"
EMBLEM_SRC = SOURCE_DIR / "emblem.jpg"
KEY_ART_SRC = SOURCE_DIR / "key-art.jpg"

BRAND_ROOT = ROOT / "brand"
LOGO_DIR = BRAND_ROOT / "logo"
ICON_DIR = BRAND_ROOT / "icon"
BANNER_DIR = BRAND_ROOT / "banner"

TITLE = "AMALGAM"
SUBTITLE = "THE SHATTERED REALMS"
TAGLINE = "A WORLD FORGED FROM WHAT BROKE"

INK = (7, 17, 29)
INK_DEEP = (3, 8, 14)
BONE = (244, 239, 228)
BONE_BRIGHT = (255, 253, 247)
BONE_SHADE = (226, 214, 184)
AMBER = (242, 188, 104)
GOLD = (255, 208, 120)
TEAL = (46, 217, 200)

SVG_BADGE_SIZE = 256
_BADGE_CACHE: dict[int, bytes] = {}


# --------------------------------------------------------------------------
# Source emblem and badge helpers
# --------------------------------------------------------------------------


def load_emblem(size: int) -> Image.Image:
    image = Image.open(EMBLEM_SRC).convert("RGB")
    return image.resize((size, size), Image.Resampling.LANCZOS).convert("RGBA")


def rounded_mask(size: int, radius: int) -> Image.Image:
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, size - 1, size - 1), radius=radius, fill=255)
    return mask


def png_bytes(image: Image.Image) -> bytes:
    buffer = io.BytesIO()
    image.save(buffer, format="PNG", optimize=True)
    return buffer.getvalue()


def badge_image(size: int, radius_ratio: float = 0.2) -> Image.Image:
    image = load_emblem(size)
    image.putalpha(rounded_mask(size, int(round(size * radius_ratio))))
    return image


def badge_data_uri(size: int = SVG_BADGE_SIZE) -> str:
    if size not in _BADGE_CACHE:
        _BADGE_CACHE[size] = png_bytes(badge_image(size))
    return "data:image/png;base64," + base64.b64encode(_BADGE_CACHE[size]).decode("ascii")


# --------------------------------------------------------------------------
# Outlined wordmark helpers (fontTools)
# --------------------------------------------------------------------------


def font_metrics(
    font_path: Path, size: float, text: str, tracking: float
) -> tuple[float, tuple[float, float, float, float]]:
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


def text_path(
    font_path: Path, size: float, text: str, tracking: float, x: float, baseline: float
) -> tuple[str, float]:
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


def fit_title(max_width: float, tracking_ratio: float = 0.075) -> tuple[int, float, float, float]:
    for size in range(170, 40, -1):
        tracking = round(size * tracking_ratio, 2)
        width, bounds = font_metrics(FONT_TITLE, size, TITLE, tracking)
        if width <= max_width:
            return size, tracking, width, bounds
    raise RuntimeError("Could not fit title into the requested width")


# --------------------------------------------------------------------------
# Raster wordmark helpers (Pillow)
# --------------------------------------------------------------------------


def text_mask(
    width: int,
    height: int,
    font_path: Path,
    size: float,
    text: str,
    tracking: float,
    x: float,
    baseline: float,
    ss: int = 2,
) -> Image.Image:
    """Render tracked text into an anti-aliased `L` mask placed on a canvas."""
    mask = Image.new("L", (width * ss, height * ss), 0)
    draw = ImageDraw.Draw(mask)
    font = ImageFont.truetype(str(font_path), int(round(size * ss)))
    ttf = TTFont(str(font_path))
    units = ttf["head"].unitsPerEm
    scale = size / units
    cmap = ttf.getBestCmap()
    hmtx = ttf["hmtx"]
    cursor = x
    for ch in text:
        draw.text((cursor * ss, baseline * ss), ch, font=font, fill=255, anchor="ls")
        cursor += hmtx[cmap[ord(ch)]][0] * scale + tracking
    return mask.resize((width, height), Image.Resampling.LANCZOS)


def tracked_width(font_path: Path, size: float, text: str, tracking: float) -> float:
    width, _ = font_metrics(font_path, size, text, tracking)
    return width


def add_text_with_gradient(
    canvas: Image.Image,
    mask: Image.Image,
    top_y: float,
    bottom_y: float,
    color_top: tuple[int, int, int],
    color_bottom: tuple[int, int, int],
    shadow_offset: int = 5,
    shadow_alpha: float = 0.55,
) -> None:
    width, height = canvas.size
    shifted = Image.new("L", (width, height), 0)
    shifted.paste(mask, (0, shadow_offset))
    shadow_mask = shifted.filter(ImageFilter.GaussianBlur(6))
    shadow_layer = Image.new("RGBA", (width, height), (2, 6, 12, 0))
    shadow_layer.putalpha(Image.eval(shadow_mask, lambda v: int(v * shadow_alpha)))
    canvas.alpha_composite(shadow_layer)

    ys = np.clip((np.arange(height, dtype=np.float32) - top_y) / max(1.0, bottom_y - top_y), 0.0, 1.0)
    top = np.array(color_top, dtype=np.float32)
    bottom = np.array(color_bottom, dtype=np.float32)
    columns = (top[None, :] * (1.0 - ys[:, None]) + bottom[None, :] * ys[:, None]).astype(np.uint8)
    gradient = np.repeat(columns[:, None, :], width, axis=1)
    layer = Image.fromarray(gradient).convert("RGBA")
    layer.putalpha(mask)
    canvas.alpha_composite(layer)


def add_solid_text(
    canvas: Image.Image,
    mask: Image.Image,
    color: tuple[int, int, int],
    alpha: int = 255,
) -> None:
    layer = Image.new("RGBA", canvas.size, (*color, 0))
    layer.putalpha(Image.eval(mask, lambda v: int(v * alpha / 255)) if alpha < 255 else mask)
    canvas.alpha_composite(layer)


# --------------------------------------------------------------------------
# SVG outputs
# --------------------------------------------------------------------------


def write_mark_svg() -> None:
    desc = (
        "The Amalgam emblem: a crystal shard split into a teal half and an amber half by a "
        "molten gold seam, on a rounded midnight-navy badge."
    )
    svg = f"""<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512" role="img" aria-labelledby="title desc">
  <title id="title">Amalgam emblem</title>
  <desc id="desc">{desc}</desc>
  <image x="0" y="0" width="512" height="512" href="{badge_data_uri()}"/>
</svg>
"""
    (LOGO_DIR / "amalgam-mark.svg").write_text(svg, encoding="utf-8")


def write_horizontal_svg() -> dict[str, float]:
    left = 392.0
    max_width = 764.0
    size, tracking, title_width, title_bounds = fit_title(max_width)
    title_top = 92.0
    title_baseline = title_top - title_bounds[1]
    title_bottom = title_baseline + title_bounds[3]
    title_x = left + (max_width - title_width) / 2.0
    title_d, _ = text_path(FONT_TITLE, size, TITLE, tracking, title_x, title_baseline)

    sub_size = 27
    sub_tracking = 8.4
    line_y = title_bottom + 26.0
    sub_baseline = line_y + 48.0
    sub_d, sub_width = text_path(FONT_SUBTITLE, sub_size, SUBTITLE, sub_tracking, left, sub_baseline)

    svg = f"""<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="400" viewBox="0 0 1200 400" role="img" aria-labelledby="title desc">
  <title id="title">Amalgam: The Shattered Realms</title>
  <desc id="desc">The rounded Amalgam crystal-shard emblem beside the Metamorphous wordmark AMALGAM and the subtitle THE SHATTERED REALMS.</desc>
  <defs>
    <linearGradient id="word-fill" gradientUnits="userSpaceOnUse" x1="0" y1="{title_top:.2f}" x2="0" y2="{title_bottom:.2f}">
      <stop offset="0" stop-color="#FFFDF7"/>
      <stop offset="1" stop-color="#E2D6B8"/>
    </linearGradient>
  </defs>
  <image x="44" y="48" width="304" height="304" href="{badge_data_uri()}"/>
  <path d="{title_d}" fill="url(#word-fill)"/>
  <rect x="{left:.2f}" y="{line_y:.2f}" width="84" height="4" rx="2" fill="#F2BC68"/>
  <path d="{sub_d}" fill="#F2BC68" stroke="#F2BC68" stroke-width="0.55" stroke-linejoin="round"/>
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
    left = 304.0
    max_width = 578.0
    size, tracking, title_width, title_bounds = fit_title(max_width, tracking_ratio=0.07)
    ink_height = title_bounds[3] - title_bounds[1]
    title_top = 150.0 - ink_height / 2.0
    baseline = title_top - title_bounds[1]
    title_x = left + (max_width - title_width) / 2.0
    title_d, _ = text_path(FONT_TITLE, size, TITLE, tracking, title_x, baseline)
    svg = f"""<svg xmlns="http://www.w3.org/2000/svg" width="900" height="300" viewBox="0 0 900 300" role="img" aria-labelledby="title desc">
  <title id="title">Amalgam</title>
  <desc id="desc">Compact Amalgam lockup: the rounded crystal-shard emblem beside the AMALGAM wordmark.</desc>
  <defs>
    <linearGradient id="compact-word-fill" gradientUnits="userSpaceOnUse" x1="0" y1="{title_top:.2f}" x2="0" y2="{title_top + ink_height:.2f}">
      <stop offset="0" stop-color="#FFFDF7"/>
      <stop offset="1" stop-color="#E2D6B8"/>
    </linearGradient>
  </defs>
  <image x="16" y="18" width="264" height="264" href="{badge_data_uri()}"/>
  <path d="{title_d}" fill="url(#compact-word-fill)"/>
</svg>
"""
    (LOGO_DIR / "amalgam-compact.svg").write_text(svg, encoding="utf-8")


def write_icon_svg() -> None:
    svg = f"""<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024" role="img" aria-labelledby="title desc">
  <title id="title">Amalgam app icon</title>
  <desc id="desc">A rounded midnight-navy tile containing the Amalgam crystal shard emblem, teal on the left and amber on the right with a blazing gold seam.</desc>
  <image x="0" y="0" width="1024" height="1024" href="{badge_data_uri(512)}"/>
</svg>
"""
    (ICON_DIR / "amalgam-icon.svg").write_text(svg, encoding="utf-8")


# --------------------------------------------------------------------------
# Raster outputs
# --------------------------------------------------------------------------


def make_horizontal_png() -> None:
    canvas = Image.new("RGBA", (1200, 400), (0, 0, 0, 0))
    canvas.alpha_composite(badge_image(304), (44, 48))

    left = 392.0
    max_width = 764.0
    size, tracking, title_width, title_bounds = fit_title(max_width)
    title_top = 92.0
    baseline = title_top - title_bounds[1]
    title_bottom = baseline + title_bounds[3]
    title_x = left + (max_width - title_width) / 2.0

    mask = text_mask(1200, 400, FONT_TITLE, size, TITLE, tracking, title_x, baseline)
    add_text_with_gradient(canvas, mask, title_top, title_bottom, BONE_BRIGHT, BONE_SHADE)

    line_y = title_bottom + 26.0
    layer = Image.new("RGBA", (1200, 400), (0, 0, 0, 0))
    ImageDraw.Draw(layer).rounded_rectangle((left, line_y, left + 84, line_y + 4), radius=2, fill=(*AMBER, 255))
    canvas.alpha_composite(layer)

    sub_size = 27
    sub_tracking = 8.4
    sub_baseline = line_y + 48.0
    sub_mask = text_mask(1200, 400, FONT_SUBTITLE, sub_size, SUBTITLE, sub_tracking, left, sub_baseline)
    add_solid_text(canvas, sub_mask, AMBER)

    canvas.save(LOGO_DIR / "amalgam-horizontal.png", optimize=True)


def make_compact_png() -> None:
    canvas = Image.new("RGBA", (900, 300), (0, 0, 0, 0))
    canvas.alpha_composite(badge_image(264), (16, 18))

    left = 304.0
    max_width = 578.0
    size, tracking, title_width, title_bounds = fit_title(max_width, tracking_ratio=0.07)
    ink_height = title_bounds[3] - title_bounds[1]
    title_top = 150.0 - ink_height / 2.0
    baseline = title_top - title_bounds[1]
    title_x = left + (max_width - title_width) / 2.0

    mask = text_mask(900, 300, FONT_TITLE, size, TITLE, tracking, title_x, baseline)
    add_text_with_gradient(canvas, mask, title_top, title_top + ink_height, BONE_BRIGHT, BONE_SHADE)
    canvas.save(LOGO_DIR / "amalgam-compact.png", optimize=True)


def make_icon_1024() -> Image.Image:
    size = 1024
    emblem = load_emblem(size)
    mask = rounded_mask(size, 216)
    tile = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    tile.paste(emblem, (0, 0), mask)

    rim = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(rim)
    draw.rounded_rectangle((20, 20, size - 21, size - 21), radius=198, outline=(255, 255, 255, 30), width=4)
    draw.rounded_rectangle((40, 40, size - 41, size - 41), radius=180, outline=(157, 232, 224, 18), width=2)
    tile.alpha_composite(rim)
    return tile


def make_ico(png_1024: Path, ico_path: Path) -> None:
    image = Image.open(png_1024).convert("RGBA")
    sizes = [(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
    image.save(ico_path, format="ICO", sizes=sizes)


def tracked_text_draw(
    canvas: Image.Image,
    center_x: float,
    top_y: float,
    text: str,
    font_path: Path,
    size: float,
    tracking: float,
    color: tuple[int, int, int],
    ss: int = 2,
) -> float:
    """Draw tracked text top-aligned around center_x; return drawn width."""
    width_est = tracked_width(font_path, size, text, tracking)
    _, bounds = font_metrics(font_path, size, text, tracking)
    baseline = top_y - bounds[1]
    x = center_x - width_est / 2.0
    mask = text_mask(canvas.width, canvas.height, font_path, size, text, tracking, x, baseline, ss)
    add_solid_text(canvas, mask, color)
    return width_est


def make_banner() -> None:
    """1600x600 banner: voxel key art on the right, ink fade on the left, logo + tagline."""
    w, h = 1600, 600
    art = Image.open(KEY_ART_SRC).convert("RGB")
    art_h = h
    art_w = int(round(art.width * art_h / art.height))
    art = art.resize((art_w, art_h), Image.Resampling.LANCZOS)

    canvas = Image.new("RGB", (w, h), INK)
    canvas.paste(art, (w - art_w, 0))
    canvas = canvas.convert("RGBA")

    # Left ink fade hides the seam and keeps the lockup readable.
    xs = np.arange(w, dtype=np.float32)
    fade = np.ones(w, dtype=np.float32)
    start, end = 430.0, 930.0
    ramp = np.clip((xs - start) / (end - start), 0.0, 1.0)
    smooth = ramp * ramp * (3.0 - 2.0 * ramp)
    fade = 1.0 - smooth
    fade_alpha = (fade * 0.96)[None, :, None]
    arr = np.asarray(canvas, dtype=np.float32)
    ink = np.array(INK, dtype=np.float32)[None, None, :]
    arr[..., :3] = arr[..., :3] * (1.0 - fade_alpha) + ink * fade_alpha
    canvas = Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8))

    # Soft teal glow bottom-left and amber wash top-left for depth.
    glow = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    gd.ellipse((-260, 330, 520, 900), fill=(*TEAL, 34))
    gd.ellipse((-160, -260, 560, 300), fill=(*AMBER, 22))
    glow = glow.filter(ImageFilter.GaussianBlur(120))
    canvas.alpha_composite(glow)

    # Vignette on the right edge.
    vignette = Image.new("L", (w, h), 0)
    vd = ImageDraw.Draw(vignette)
    vd.rectangle((w - 6, 0, w, h), fill=255)
    vignette = vignette.filter(ImageFilter.GaussianBlur(26))
    dark = Image.new("RGBA", (w, h), (2, 7, 13, 255))
    dark.putalpha(Image.eval(vignette, lambda v: int(v * 0.55)))
    canvas.alpha_composite(dark)

    logo = Image.open(LOGO_DIR / "amalgam-horizontal.png").convert("RGBA")
    lw = 660
    lh = int(round(lw * logo.height / logo.width))
    logo = logo.resize((lw, lh), Image.Resampling.LANCZOS)
    canvas.alpha_composite(logo, (46, 48))

    # Thin amber rule above the tagline.
    rule_y = 322
    rule = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    ImageDraw.Draw(rule).rounded_rectangle((66, rule_y, 66 + 56, rule_y + 3), radius=1, fill=(*AMBER, 225))
    canvas.alpha_composite(rule)

    tag_top = 344.0
    tag_size = 24.0
    tag_tracking = 6.4
    tag_w = tracked_width(FONT_SUBTITLE, tag_size, TAGLINE, tag_tracking)
    tag_x = 66.0
    _, tag_bounds = font_metrics(FONT_SUBTITLE, tag_size, TAGLINE, tag_tracking)
    tag_baseline = tag_top - tag_bounds[1]
    tag_mask = text_mask(w, h, FONT_SUBTITLE, tag_size, TAGLINE, tag_tracking, tag_x, tag_baseline)
    add_solid_text(canvas, tag_mask, AMBER)
    assert tag_x + tag_w < 700, "tagline runs into the key art"

    out = canvas.convert("RGB")
    out.save(BANNER_DIR / "amalgam-banner.png", optimize=True)


def install_runtime_assets(ico_path: Path, icon_256: Path) -> None:
    shutil.copyfile(LOGO_DIR / "amalgam-compact.png", ROOT / "assets/voxygen/element/v_logo.png")
    shutil.copyfile(ico_path, ROOT / "assets/voxygen/logo.ico")
    shutil.copyfile(icon_256, ROOT / "assets/voxygen/com.amalgam.shatteredrealms.png")


def main() -> None:
    for directory in (LOGO_DIR, ICON_DIR, BANNER_DIR, ROOT / "assets/voxygen/element", ROOT / "assets/voxygen"):
        directory.mkdir(parents=True, exist_ok=True)
    for source in (EMBLEM_SRC, KEY_ART_SRC):
        if not source.is_file():
            raise SystemExit(f"Missing brand source art: {source.relative_to(ROOT)}")

    write_mark_svg()
    metrics = write_horizontal_svg()
    write_compact_svg()
    write_icon_svg()

    make_horizontal_png()
    make_compact_png()

    icon_1024 = make_icon_1024()
    icon_1024.save(ICON_DIR / "amalgam-icon-1024.png", optimize=True)
    icon_1024.resize((256, 256), Image.Resampling.LANCZOS).save(ICON_DIR / "amalgam-icon-256.png", optimize=True)
    make_ico(ICON_DIR / "amalgam-icon-1024.png", ICON_DIR / "amalgam.ico")

    make_banner()
    install_runtime_assets(ICON_DIR / "amalgam.ico", ICON_DIR / "amalgam-icon-256.png")

    print("Generated Amalgam brand assets:")
    for key, value in metrics.items():
        print(f"  {key}: {value:.2f}" if isinstance(value, float) else f"  {key}: {value}")


if __name__ == "__main__":
    main()
