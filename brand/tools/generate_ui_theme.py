#!/usr/bin/env python3
"""Generate the Amalgam in-game UI widget theme (replaces upstream widget art).

Palette: midnight ink panels, bronze resting borders, amber/gold highlights on
hover and selection, teal accents on press, bone text.

Outputs (same sizes as the upstream replacements, so layout is unchanged):
  assets/voxygen/element/ui/generic/buttons/button.png           212x52
  assets/voxygen/element/ui/generic/buttons/button_hover.png     212x52
  assets/voxygen/element/ui/generic/buttons/button_press.png     212x52
  assets/voxygen/element/ui/generic/frames/selection.png         186x47
  assets/voxygen/element/ui/generic/frames/selection_hover.png   186x47
  assets/voxygen/element/ui/generic/frames/selection_press.png   186x47
  assets/voxygen/element/ui/generic/textbox.png                  169x25
  assets/voxygen/element/ui/generic/slider/track.png             100x6
  assets/voxygen/element/ui/generic/slider/indicator.png         6x14
  assets/voxygen/element/ui/generic/slider/indicator_round.png   6x6
  assets/voxygen/element/ui/generic/slider/scrollbar.png         9x173
  assets/voxygen/element/ui/generic/slider/scrollbar_1.png       9x592
  assets/voxygen/element/ui/generic/buttons/checkbox/inactive.png        18x18
  assets/voxygen/element/ui/generic/buttons/checkbox/inactive_hover.png  18x18
  assets/voxygen/element/ui/generic/buttons/checkbox/press.png           18x18
  assets/voxygen/element/ui/generic/buttons/checkbox/active.png          18x18
  assets/voxygen/element/ui/generic/buttons/checkbox/hover.png           18x18
  assets/voxygen/element/ui/generic/buttons/radio/inactive.png           18x18
  assets/voxygen/element/ui/generic/buttons/radio/inactive_hover.png     18x18
  assets/voxygen/element/ui/generic/buttons/radio/press.png              18x18
  assets/voxygen/element/ui/generic/buttons/radio/active.png             18x18
  assets/voxygen/element/ui/generic/buttons/radio/hover.png              18x18
  assets/voxygen/element/ui/generic/buttons/close_btn.png                24x25
  assets/voxygen/element/ui/generic/buttons/close_btn_hover.png          24x25
  assets/voxygen/element/ui/generic/buttons/close_btn_press.png          24x25
  assets/voxygen/element/ui/generic/buttons/border.png                   40x40
  assets/voxygen/element/ui/generic/buttons/border_mo.png                40x40
  assets/voxygen/element/ui/generic/buttons/border_press.png             40x40
  assets/voxygen/element/ui/generic/buttons/border_pressed.png           40x40
  assets/voxygen/element/ui/generic/buttons/hotbar_index.png             40x40
  assets/voxygen/element/ui/generic/buttons/key_button.png               20x20
  assets/voxygen/element/ui/generic/buttons/key_button_press.png         20x20
  assets/voxygen/element/ui/generic/frames/banner_top.png                138x17

All button states use 212x52 (the 106x26 design at 2x) so borders render at the
same thickness for default, hover, and press.

Requirements: Python 3.11+, Pillow, numpy.
"""

from __future__ import annotations

from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
UI = ROOT / "assets/voxygen/element/ui/generic"

# Painted wood, carved stone, parchment and warm gold trim.
WOOD_DEEP = (36, 22, 13)
INK_DEEP = WOOD_DEEP
INK = (58, 36, 20)
INK_RAISED = (86, 56, 30)
STEEL = (116, 80, 44)
STEEL_LINE = (154, 112, 56)
BRONZE = (118, 80, 34)
BRONZE_LIGHT = (196, 148, 60)
AMBER = (232, 186, 96)
GOLD = (240, 198, 104)
GOLD_HOT = (255, 230, 168)
TEAL = (170, 124, 60)
TEAL_DEEP = (110, 76, 36)
PARCHMENT_DARK = (196, 168, 118)
PARCHMENT = (230, 210, 164)
PARCHMENT_LIGHT = (245, 233, 198)
STONE_DARK = (58, 54, 48)
STONE = (96, 90, 78)
STONE_LIGHT = (134, 126, 110)
INK_LINE = (52, 34, 18)


def render(w: int, h: int, draw_fn, ss: int = 4) -> Image.Image:
    """Draw at ss-times resolution and downsample for smooth edges."""
    img = Image.new("RGBA", (w * ss, h * ss), (0, 0, 0, 0))
    draw_fn(img, w * ss, h * ss, ss)
    return img.resize((w, h), Image.Resampling.LANCZOS)


def gradient_panel(
    w: int, h: int, radius: float, top: tuple[int, int, int], bottom: tuple[int, int, int], mask_ss: int = 4
) -> Image.Image:
    """Return an RGBA rounded panel filled with a vertical gradient."""
    mask = Image.new("L", (w * mask_ss, h * mask_ss), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        (0, 0, w * mask_ss - 1, h * mask_ss - 1), radius=radius * mask_ss, fill=255
    )
    mask = mask.resize((w, h), Image.Resampling.LANCZOS)
    ys = np.linspace(0.0, 1.0, h, dtype=np.float32)[:, None]
    t = np.array(top, dtype=np.float32)[None, :] * (1.0 - ys) + np.array(bottom, dtype=np.float32)[None, :] * ys
    arr = np.repeat(t.astype(np.uint8)[:, None, :], w, axis=1)
    panel = Image.fromarray(arr).convert("RGBA")
    panel.putalpha(mask)
    return panel


def rounded_stroke(w: int, h: int, inset: float, radius: float, color: tuple[int, int, int, int], width: float, ss: int = 4) -> Image.Image:
    img = Image.new("RGBA", (w * ss, h * ss), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    i = inset * ss
    d.rounded_rectangle(
        (i, i, w * ss - 1 - i, h * ss - 1 - i),
        radius=max(0.0, (radius - inset) * ss),
        outline=color,
        width=max(1, int(round(width * ss))),
    )
    return img.resize((w, h), Image.Resampling.LANCZOS)


def soft_glow(w: int, h: int, radius: float, color: tuple[int, int, int], alpha: int, blur: float, inset: float = 1.0) -> Image.Image:
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle((inset, inset, w - 1 - inset, h - 1 - inset), radius=radius, outline=(*color, alpha), width=2)
    return img.filter(ImageFilter.GaussianBlur(blur))


def button_art(w: int, h: int, state: str) -> Image.Image:
    """Button background at logical 106x26 proportions."""
    lw, lh = 106, 26
    if state == "default":
        top, bottom, border = (17, 36, 54), (8, 20, 33), (*BRONZE, 255)
    elif state == "hover":
        top, bottom, border = (24, 50, 68), (11, 26, 40), (*AMBER, 255)
    else:
        top, bottom, border = (12, 56, 68), (7, 31, 42), (*TEAL, 255)

    def draw(img: Image.Image, W: int, H: int, ss: int) -> None:
        k = W / lw
        panel = gradient_panel(W, H, 4.0 * k, top, bottom, mask_ss=1)
        img.alpha_composite(panel)
        d = ImageDraw.Draw(img)
        if state != "default":
            d.rounded_rectangle((1.0 * k, 1.0 * k, W - 1 - 1.0 * k, H - 1 - 1.0 * k), radius=4.0 * k, outline=border, width=max(1, int(round(1.3 * k))))
        else:
            d.rounded_rectangle((0.7 * k, 0.7 * k, W - 1 - 0.7 * k, H - 1 - 0.7 * k), radius=3.6 * k, outline=border, width=max(1, int(round(1.0 * k))))
        # top inner highlight
        d.line((5.0 * k, 2.2 * k, W - 5.0 * k, 2.2 * k), fill=(176, 220, 228, 46), width=max(1, int(round(0.8 * k))))

    base = render(lw, lh, draw, ss=4).resize((w, h), Image.Resampling.LANCZOS)
    if state == "default":
        return base
    glow = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    gcol = AMBER if state == "hover" else TEAL
    gd.rounded_rectangle((2, 2, w - 3, h - 3), radius=8, outline=(*gcol, 85), width=3)
    glow = glow.filter(ImageFilter.GaussianBlur(2.2))
    glow.alpha_composite(base)
    return glow


def with_alpha(image: Image.Image, factor: float) -> Image.Image:
    r, g, b, a = image.split()
    a = a.point(lambda value: int(value * factor))
    return Image.merge("RGBA", (r, g, b, a))


def selection_art(state: str) -> Image.Image:
    w, h = 186, 47
    if state == "default":
        top, bottom, border = (12, 27, 43), (7, 17, 29), (*STEEL_LINE, 235)
    elif state == "hover":
        top, bottom, border = (17, 40, 56), (9, 23, 37), (*AMBER, 255)
    else:
        top, bottom, border = (10, 46, 58), (6, 27, 38), (*TEAL, 255)

    result = gradient_panel(w, h, 6, top, bottom)
    stroke = rounded_stroke(w, h, 1.0, 6, border, 1.4 if state != "default" else 1.0)
    result.alpha_composite(stroke)
    if state == "hover":
        glow = soft_glow(w, h, 6, AMBER, 90, 1.6)
        glow.alpha_composite(result)
        result = glow
    elif state == "press":
        glow = soft_glow(w, h, 6, TEAL, 85, 1.6)
        glow.alpha_composite(result)
        result = glow
    # subtle top highlight
    hl = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    ImageDraw.Draw(hl).line((10, 3, w - 11, 3), fill=(170, 214, 224, 34), width=1)
    result.alpha_composite(hl)
    # Keep selections translucent so they read as highlights over menus and the 3D view.
    return with_alpha(result, 0.84)


def textbox_art() -> Image.Image:
    w, h = 169, 25
    result = gradient_panel(w, h, 4, INK_DEEP, (6, 15, 26))
    result.alpha_composite(rounded_stroke(w, h, 1.0, 4, (*STEEL_LINE, 235), 1.2))
    shadow = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    ImageDraw.Draw(shadow).line((6, 3, w - 7, 3), fill=(0, 0, 0, 110), width=2)
    result.alpha_composite(shadow)
    return result


def track_art() -> Image.Image:
    w, h = 100, 6
    result = gradient_panel(w, h, 3, INK_DEEP, (7, 17, 29))
    result.alpha_composite(rounded_stroke(w, h, 0.5, 3, (*STEEL_LINE, 230), 1.0))
    return result


def indicator_art() -> Image.Image:
    w, h = 6, 14
    result = gradient_panel(w, h, 3, GOLD, (198, 128, 52))
    result.alpha_composite(rounded_stroke(w, h, 0.5, 3, (*GOLD_HOT, 200), 1.0))
    return result


def indicator_round_art() -> Image.Image:
    w = h = 6
    img = Image.new("RGBA", (w * 4, h * 4), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.ellipse((2, 2, w * 4 - 3, h * 4 - 3), fill=(*AMBER, 255))
    d.ellipse((6, 5, 15, 11), fill=(*GOLD_HOT, 190))
    return img.resize((w, h), Image.Resampling.LANCZOS)


def scrollbar_art(h: int) -> Image.Image:
    w = 9
    result = gradient_panel(w, h, 4, TEAL_DEEP, STEEL)
    result.alpha_composite(rounded_stroke(w, h, 0.5, 4, (8, 22, 32, 255), 1.0))
    hl = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    ImageDraw.Draw(hl).line((3, 8, 3, h - 9), fill=(150, 230, 226, 60), width=1)
    result.alpha_composite(hl)
    return result


def checkbox_art(state: str) -> Image.Image:
    w = h = 18
    if state == "inactive":
        top, bottom, border, width = INK_DEEP, INK, (*BRONZE, 255), 1.4
    elif state == "inactive_hover":
        top, bottom, border, width = (10, 24, 38), (6, 16, 27), (*AMBER, 255), 1.6
    elif state == "press":
        top, bottom, border, width = (14, 48, 58), (8, 30, 40), (*TEAL, 255), 1.6
    elif state == "active":
        top, bottom, border, width = (16, 40, 54), (9, 24, 38), (*AMBER, 255), 1.6
    else:  # hover (active + hover)
        top, bottom, border, width = (22, 52, 66), (12, 32, 46), (*GOLD_HOT, 255), 1.8

    result = gradient_panel(w, h, 4, top, bottom)
    result.alpha_composite(rounded_stroke(w, h, 1.0, 4, border, width))

    if state in ("active", "hover"):
        tick_col = GOLD_HOT if state == "hover" else GOLD
        ss = 8
        img = Image.new("RGBA", (w * ss, h * ss), (0, 0, 0, 0))
        d = ImageDraw.Draw(img)
        pts = [(4.6 * ss, 9.0 * ss), (7.9 * ss, 12.4 * ss), (13.8 * ss, 5.6 * ss)]
        d.line(pts, fill=(*tick_col, 255), width=int(round(2.5 * ss)), joint="curve")
        for x, y in pts:
            r = 1.25 * ss
            d.ellipse((x - r, y - r, x + r, y + r), fill=(*tick_col, 255))
        result.alpha_composite(img.resize((w, h), Image.Resampling.LANCZOS))
    return result


def radio_art(state: str) -> Image.Image:
    w = h = 18
    ss = 8
    img = Image.new("RGBA", (w * ss, h * ss), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    cx = cy = (w * ss - 1) / 2.0
    if state == "inactive":
        fill, ring = INK_DEEP, (*BRONZE, 255)
    elif state == "inactive_hover":
        fill, ring = (9, 22, 36), (*AMBER, 255)
    elif state == "press":
        fill, ring = (10, 40, 50), (*TEAL, 255)
    elif state == "active":
        fill, ring = (14, 34, 48), (*AMBER, 255)
    else:
        fill, ring = (18, 44, 58), (*GOLD_HOT, 255)

    r_out = 8.4 * ss
    d.ellipse((cx - r_out, cy - r_out, cx + r_out, cy + r_out), fill=(*fill, 255), outline=ring, width=int(round(1.8 * ss)))
    if state in ("active", "hover"):
        dot = GOLD_HOT if state == "hover" else GOLD
        r_dot = 3.3 * ss
        d.ellipse((cx - r_dot, cy - r_dot, cx + r_dot, cy + r_dot), fill=(*dot, 255))
        r_hi = 1.1 * ss
        d.ellipse((cx - r_dot * 0.45 - r_hi, cy - r_dot * 0.45 - r_hi, cx - r_dot * 0.45 + r_hi, cy - r_dot * 0.45 + r_hi), fill=(255, 245, 220, 200))
    return img.resize((w, h), Image.Resampling.LANCZOS)


def close_btn_art(state: str) -> Image.Image:
    w, h = 24, 25
    if state == "default":
        top, bottom, border, x_col = (20, 28, 36), (9, 15, 22), (*BRONZE, 255), (224, 108, 82)
    elif state == "hover":
        top, bottom, border, x_col = (30, 34, 40), (14, 18, 24), (240, 150, 100, 255), (255, 150, 112)
    else:
        top, bottom, border, x_col = (10, 42, 50), (6, 26, 34), (*TEAL, 255), (255, 184, 140)

    result = gradient_panel(w, h, 5, top, bottom)
    result.alpha_composite(rounded_stroke(w, h, 1.0, 5, border, 1.4))
    ss = 8
    img = Image.new("RGBA", (w * ss, h * ss), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    width = int(round(2.5 * ss))
    for a, b in [((7.4, 8.0), (16.6, 17.0)), ((16.6, 8.0), (7.4, 17.0))]:
        p0 = (a[0] * ss, a[1] * ss)
        p1 = (b[0] * ss, b[1] * ss)
        d.line((p0, p1), fill=(*x_col, 255), width=width)
        for x, y in (p0, p1):
            r = 1.25 * ss
            d.ellipse((x - r, y - r, x + r, y + r), fill=(*x_col, 255))
    result.alpha_composite(img.resize((w, h), Image.Resampling.LANCZOS))
    if state == "hover":
        glow = soft_glow(w, h, 5, (255, 170, 120), 95, 1.8)
        glow.alpha_composite(result)
        return glow
    return result


def slot_border_art(state: str) -> Image.Image:
    w = h = 40
    ss = 4
    if state == "default":
        img = Image.new("RGBA", (w * ss, h * ss), (0, 0, 0, 0))
        d = ImageDraw.Draw(img)
        d.rounded_rectangle((2 * ss, 2 * ss, (w - 2) * ss, (h - 2) * ss), radius=6 * ss, outline=(*BRONZE, 190), width=int(1.6 * ss))
        return img.resize((w, h), Image.Resampling.LANCZOS)
    if state == "hover":
        img = Image.new("RGBA", (w * ss, h * ss), (0, 0, 0, 0))
        d = ImageDraw.Draw(img)
        d.rounded_rectangle((2 * ss, 2 * ss, (w - 2) * ss, (h - 2) * ss), radius=6 * ss, outline=(*AMBER, 235), width=int(1.8 * ss))
        img = img.resize((w, h), Image.Resampling.LANCZOS)
        glow = soft_glow(w, h, 6, AMBER, 80, 1.8, inset=2.0)
        glow.alpha_composite(img)
        return glow
    if state == "press":
        img = Image.new("RGBA", (w * ss, h * ss), (0, 0, 0, 0))
        d = ImageDraw.Draw(img)
        d.rounded_rectangle((2 * ss, 2 * ss, (w - 2) * ss, (h - 2) * ss), radius=6 * ss,
                            fill=(*AMBER, 96), outline=(*GOLD, 255), width=int(2.0 * ss))
        img = img.resize((w, h), Image.Resampling.LANCZOS)
        glow = soft_glow(w, h, 6, AMBER, 90, 2.0, inset=2.0)
        glow.alpha_composite(img)
        return glow
    # pressed: bright gold outline + inner teal seam
    img = Image.new("RGBA", (w * ss, h * ss), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle((2 * ss, 2 * ss, (w - 2) * ss, (h - 2) * ss), radius=6 * ss, outline=(255, 220, 150, 235), width=int(2.0 * ss))
    d.rounded_rectangle((5 * ss, 5 * ss, (w - 5) * ss, (h - 5) * ss), radius=4 * ss, outline=(*TEAL, 120), width=int(1.2 * ss))
    return img.resize((w, h), Image.Resampling.LANCZOS)


def hotbar_index_art() -> Image.Image:
    w = h = 40
    ss = 8
    img = Image.new("RGBA", (w * ss, h * ss), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle((4 * ss, 4 * ss, (w - 4) * ss, (h - 4) * ss), radius=7 * ss, outline=(*AMBER, 200), width=int(2.2 * ss))
    d.rounded_rectangle((7 * ss, 7 * ss, (w - 7) * ss, (h - 7) * ss), radius=5 * ss, outline=(*TEAL, 70), width=int(1.0 * ss))
    base = img.resize((w, h), Image.Resampling.LANCZOS)
    glow = soft_glow(w, h, 7, AMBER, 95, 2.0, inset=4.0)
    glow.alpha_composite(base)
    return glow


def key_button_art(pressed: bool) -> Image.Image:
    w = h = 20
    if pressed:
        top, bottom, border, offset = (12, 46, 56), (7, 28, 38), (*AMBER, 255), 1
    else:
        top, bottom, border, offset = (18, 38, 56), (8, 20, 33), (*BRONZE, 255), 0

    ss = 4
    img = Image.new("RGBA", (w * ss, h * ss), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    draw_box = (1.0, 1.0 + offset, w - 1.0, h - 1.0 - (1 - offset))
    # bottom ledge
    if not pressed:
        d.rounded_rectangle((1 * ss, 2.5 * ss, (w - 1) * ss, (h - 1) * ss), radius=4 * ss, fill=(3, 8, 14, 255))
    mask = Image.new("L", (w * ss, h * ss), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        (draw_box[0] * ss, draw_box[1] * ss, draw_box[2] * ss, draw_box[3] * ss), radius=4 * ss, fill=255
    )
    mask = mask.resize((w, h), Image.Resampling.LANCZOS)
    panel = gradient_panel(w, h, 4, top, bottom)
    panel.putalpha(mask)
    img = img.resize((w, h), Image.Resampling.LANCZOS)
    img.alpha_composite(panel)
    border_img = Image.new("RGBA", (w * ss, h * ss), (0, 0, 0, 0))
    ImageDraw.Draw(border_img).rounded_rectangle(
        (draw_box[0] * ss, draw_box[1] * ss, draw_box[2] * ss, draw_box[3] * ss), radius=4 * ss, outline=border, width=int(1.4 * ss)
    )
    img.alpha_composite(border_img.resize((w, h), Image.Resampling.LANCZOS))
    return img


def banner_top_art() -> Image.Image:
    """Menu banner ornament: ink ribbon with a teal/amber seam and a gold-split crystal."""
    w, h = 138, 17
    result = gradient_panel(w, h, 5, (14, 30, 46), (6, 16, 27))
    result.alpha_composite(rounded_stroke(w, h, 0.8, 5, (*BRONZE, 230), 1.2))
    result = with_alpha(result, 0.96)

    ss = 8
    img = Image.new("RGBA", (w * ss, h * ss), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    cy = (h * ss) / 2.0
    d.line((12 * ss, cy, 60 * ss, cy), fill=(*TEAL, 190), width=int(1.4 * ss))
    d.line((78 * ss, cy, 126 * ss, cy), fill=(*AMBER, 220), width=int(1.4 * ss))
    left_pts = [(69 * ss, 2 * ss), (61.5 * ss, cy), (69 * ss, 15 * ss)]
    right_pts = [(69 * ss, 2 * ss), (76.5 * ss, cy), (69 * ss, 15 * ss)]
    d.polygon(left_pts, fill=(46, 190, 180, 255))
    d.polygon(right_pts, fill=(*AMBER, 255))
    d.line((69 * ss, 2 * ss, 69 * ss, 15 * ss), fill=(255, 236, 180, 255), width=int(1.6 * ss))
    result.alpha_composite(img.resize((w, h), Image.Resampling.LANCZOS))

    glow = soft_glow(w, h, 5, AMBER, 70, 1.5, inset=2.0)
    glow.alpha_composite(result)
    return glow


def _textured_base(w: int, h: int, seed: int, top: tuple[int, int, int], bottom: tuple[int, int, int], amp: float) -> np.ndarray:
    rng = np.random.default_rng(seed)
    ys = np.linspace(0.0, 1.0, h, dtype=np.float32)[:, None]
    base = np.array(top, dtype=np.float32)[None, :] * (1.0 - ys) + np.array(bottom, dtype=np.float32)[None, :] * ys
    arr = np.repeat(base[:, None, :], w, axis=1)
    grain = rng.normal(0.0, amp, (h, w)).astype(np.float32)
    # Horizontal brushed grain, stronger than vertical noise (painted wood / parchment fibres).
    horizontal = np.cumsum(rng.normal(0.0, amp * 0.35, (h, max(1, w // 12))).astype(np.float32), axis=1)
    horizontal = np.repeat(horizontal, 13, axis=1)[:, :w]
    horizontal -= horizontal.mean(axis=1, keepdims=True)
    arr += (grain + horizontal)[..., None]
    return np.clip(arr, 0, 255)


def _rounded_mask(w: int, h: int, radius: int) -> Image.Image:
    ss = 4
    mask = Image.new("L", (w * ss, h * ss), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, w * ss - 1, h * ss - 1), radius=radius * ss, fill=255)
    return mask.resize((w, h), Image.Resampling.LANCZOS)


def _trim(img: Image.Image, w: int, h: int, border: int, wood: bool) -> None:
    d = ImageDraw.Draw(img)
    r = max(6, min(18, min(w, h) // 18))
    # Outer dark wood/stone lip, then a bright gold trim line and a darker inner shadow.
    d.rounded_rectangle((0, 0, w - 1, h - 1), radius=r, outline=(*WOOD_DEEP, 255), width=border)
    d.rounded_rectangle((border - 1, border - 1, w - border, h - border), radius=max(2, r - border // 2), outline=(*GOLD, 255), width=max(2, border // 4))
    d.rounded_rectangle((border + 2, border + 2, w - border - 3, h - border - 3), radius=max(1, r - border // 2), outline=(*INK_LINE, 170), width=max(1, border // 8))
    if wood:
        # Plank seams and iron rivets.
        for x in range(border * 3, w - border * 2, max(48, w // 5)):
            d.line((x, border, x, h - border), fill=(*WOOD_DEEP, 55), width=1)
        stud = max(4, border // 2)
        for cx, cy in ((border, border), (w - border, border), (border, h - border), (w - border, h - border)):
            d.ellipse((cx - stud, cy - stud, cx + stud, cy + stud), fill=(*GOLD, 255), outline=(*WOOD_DEEP, 255))
            d.ellipse((cx - stud // 2, cy - stud // 2, cx + stud // 3, cy + stud // 3), fill=(*GOLD_HOT, 220))


def parchment_panel_art(w: int, h: int) -> Image.Image:
    border = max(14, min(28, min(w, h) // 16))
    arr = _textured_base(w, h, 11, PARCHMENT_LIGHT, PARCHMENT_DARK, 3.4)
    # Mottled parchment blotches.
    rng = np.random.default_rng(5)
    small = rng.normal(0.0, 10.0, (max(3, h // 24), max(3, w // 24))).astype(np.float32)
    blot = np.asarray(Image.fromarray(small).resize((w, h), Image.Resampling.BICUBIC), dtype=np.float32)
    arr += blot[..., None]
    img = Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8)).convert("RGBA")
    img.putalpha(_rounded_mask(w, h, max(8, border // 2)))
    # Painted wood frame around the parchment.
    frame = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    fd = ImageDraw.Draw(frame)
    r = max(8, border // 2)
    fd.rounded_rectangle((0, 0, w - 1, h - 1), radius=r, outline=(*WOOD_DEEP, 255), width=border + 2)
    fd.rounded_rectangle((border // 3, border // 3, w - 1 - border // 3, h - 1 - border // 3), radius=r, outline=(*GOLD, 255), width=max(2, border // 4))
    fd.rounded_rectangle((border, border, w - 1 - border, h - 1 - border), radius=max(2, r // 2), outline=(*INK_LINE, 130), width=2)
    wood_px = _textured_base(w, h, 17, (104, 68, 36), (62, 38, 20), 2.2)
    wood_img = Image.fromarray(wood_px.astype(np.uint8)).convert("RGBA")
    mask = Image.new("L", (w, h), 0)
    md = ImageDraw.Draw(mask)
    md.rounded_rectangle((0, 0, w - 1, h - 1), radius=r, fill=255)
    md.rounded_rectangle((border, border, w - 1 - border, h - 1 - border), radius=max(2, r // 2), fill=0)
    frame = Image.composite(wood_img, frame, mask)
    fd = ImageDraw.Draw(frame)
    fd.rounded_rectangle((border // 3, border // 3, w - 1 - border // 3, h - 1 - border // 3), radius=r, outline=(*GOLD, 255), width=max(2, border // 4))
    for cx, cy in ((border, border), (w - border, border), (border, h - border), (w - border, h - border)):
        st = max(3, border // 3)
        fd.ellipse((cx - st, cy - st, cx + st, cy + st), fill=(*GOLD, 255), outline=(*WOOD_DEEP, 255))
    img.alpha_composite(frame)
    return img


def wood_panel_art(w: int, h: int) -> Image.Image:
    border = max(14, min(26, min(w, h) // 18))
    arr = _textured_base(w, h, 23, (96, 62, 34), (48, 29, 16), 2.8)
    img = Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8)).convert("RGBA")
    img.putalpha(_rounded_mask(w, h, max(8, border // 2)))
    _trim(img, w, h, border, True)
    return img


def stone_panel_art(w: int, h: int) -> Image.Image:
    border = max(14, min(26, min(w, h) // 18))
    arr = _textured_base(w, h, 31, STONE_LIGHT, STONE_DARK, 4.0)
    img = Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8)).convert("RGBA")
    img.putalpha(_rounded_mask(w, h, max(8, border // 2)))
    d = ImageDraw.Draw(img)
    rng = np.random.default_rng(7)
    for _ in range(max(4, (w * h) // 90000)):
        x = int(rng.integers(border * 2, max(border * 2 + 1, w - border * 2)))
        y = int(rng.integers(border * 2, max(border * 2 + 1, h - border * 2)))
        d.line((x, y, x + int(rng.integers(-28, 28)), y + int(rng.integers(18, 48))), fill=(*STONE_DARK, 180), width=2)
    _trim(img, w, h, border, False)
    d.rounded_rectangle((border + 4, border + 4, w - border - 5, h - border - 5), radius=max(2, border // 2), outline=(*STONE_DARK, 170), width=2)
    return img


def hud_plate_art(w: int, h: int) -> Image.Image:
    arr = _textured_base(w, h, 41, (80, 52, 30), (34, 21, 12), 2.4)
    img = Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8)).convert("RGBA")
    img = img.resize((w, h), Image.Resampling.LANCZOS)
    mask = Image.new("L", (w, h), 0)
    ImageDraw.Draw(mask).rounded_rectangle((2, 2, w - 3, h - 3), radius=16, fill=235)
    img.putalpha(mask)
    d = ImageDraw.Draw(img)
    d.rounded_rectangle((2, 2, w - 3, h - 3), radius=16, outline=(*WOOD_DEEP, 255), width=4)
    d.rounded_rectangle((6, 6, w - 7, h - 7), radius=12, outline=(*GOLD, 235), width=2)
    d.rounded_rectangle((10, 10, w - 11, h - 11), radius=8, outline=(*INK_LINE, 130), width=1)
    for cx in (16, w - 17, w // 2):
        st = 3
        d.ellipse((cx - st, 8 - st, cx + st, 8 + st), fill=(*GOLD, 255), outline=(*WOOD_DEEP, 255))
        d.ellipse((cx - st, h - 9 - st, cx + st, h - 9 + st), fill=(*GOLD, 255), outline=(*WOOD_DEEP, 255))
    return img


def painted_slot_art() -> Image.Image:
    w = h = 40
    ss = 4
    arr = _textured_base(w * ss, h * ss, 53, (72, 46, 27), (36, 22, 13), 2.0)
    img = Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8)).convert("RGBA").resize((w, h), Image.Resampling.LANCZOS)
    mask = Image.new("L", (w, h), 0)
    ImageDraw.Draw(mask).rounded_rectangle((1, 1, w - 2, h - 2), radius=6, fill=245)
    img.putalpha(mask)
    d = ImageDraw.Draw(img)
    d.rounded_rectangle((1, 1, w - 2, h - 2), radius=6, outline=(*WOOD_DEEP, 255), width=3)
    d.rounded_rectangle((4, 4, w - 5, h - 5), radius=4, outline=(*GOLD, 235), width=1)
    d.line((7, 5, w - 8, 5), fill=(*GOLD_HOT, 90), width=1)
    return img


def save(path: Path, image: Image.Image) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    image.save(path, optimize=True)


def main() -> None:
    outputs: list[tuple[str, Image.Image]] = [
        ("buttons/button.png", button_art(212, 52, "default")),
        ("buttons/button_hover.png", button_art(212, 52, "hover")),
        ("buttons/button_press.png", button_art(212, 52, "press")),
        ("frames/selection.png", selection_art("default")),
        ("frames/selection_hover.png", selection_art("hover")),
        ("frames/selection_press.png", selection_art("press")),
        ("textbox.png", textbox_art()),
        ("slider/track.png", track_art()),
        ("slider/indicator.png", indicator_art()),
        ("slider/indicator_round.png", indicator_round_art()),
        ("slider/scrollbar.png", scrollbar_art(173)),
        ("slider/scrollbar_1.png", scrollbar_art(592)),
        ("buttons/close_btn.png", close_btn_art("default")),
        ("buttons/close_btn_hover.png", close_btn_art("hover")),
        ("buttons/close_btn_press.png", close_btn_art("press")),
        ("buttons/border.png", slot_border_art("default")),
        ("buttons/border_mo.png", slot_border_art("hover")),
        ("buttons/border_press.png", slot_border_art("press")),
        ("buttons/border_pressed.png", slot_border_art("pressed")),
        ("buttons/hotbar_index.png", hotbar_index_art()),
        ("buttons/key_button.png", key_button_art(False)),
        ("buttons/key_button_press.png", key_button_art(True)),
        ("frames/banner_top.png", banner_top_art()),
        ("frames/panel_parchment.png", parchment_panel_art(601, 443)),
        ("frames/panel_wood.png", wood_panel_art(440, 534)),
        ("frames/panel_wood_wide.png", wood_panel_art(601, 443)),
        ("frames/panel_quest.png", wood_panel_art(749, 234)),
        ("frames/panel_class.png", stone_panel_art(720, 570)),
        ("frames/panel_stone.png", stone_panel_art(512, 512)),
        ("frames/hud_plate.png", hud_plate_art(512, 96)),
    ]
    for state in ("inactive", "inactive_hover", "press", "active", "hover"):
        outputs.append((f"buttons/checkbox/{state}.png", checkbox_art(state)))
        outputs.append((f"buttons/radio/{state}.png", radio_art(state)))

    for rel, image in outputs:
        save(UI / rel, image)

    # HUD hotbar slots share the painted wood and gold trim.
    skillbar_dir = ROOT / "assets/voxygen/element/ui/skillbar"
    painted_slot_art().save(skillbar_dir / "slot.png", optimize=True)
    print(f"Generated {len(outputs)} painted wood/stone/parchment/gold UI images")


if __name__ == "__main__":
    main()
