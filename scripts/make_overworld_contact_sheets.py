#!/usr/bin/env python3
"""Render PNG contact sheets for the Round 4 overworld block faces.

Sheet 1: the 210 new albedo block faces (70 blocks x top, bottom, side),
with the block name under each face.
Sheet 2: all 630 PBR maps (the 210 faces x albedo, normal, roughness).
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
TEX = ROOT / "assets/voxygen/texture/overworld_library"
CATALOG = ROOT / "assets/common/overworld_library/blocks.ron"
OUT = ROOT / "docs/amalgam"
FACES_PNG = OUT / "OVERWORLD_ROUND4_BLOCK_FACES.png"
PBR_PNG = OUT / "OVERWORLD_ROUND4_PBR_MAPS.png"

FACES = ("top", "bottom", "side")
MAPS = ("albedo", "normal", "roughness")


def load_font(size: int):
    for name in ("arial.ttf", "segoeui.ttf", "DejaVuSans.ttf", "C:/Windows/Fonts/arial.ttf"):
        try:
            return ImageFont.truetype(name, size)
        except OSError:
            continue
    return ImageFont.load_default()


def catalog_names() -> dict[str, str]:
    text = CATALOG.read_text(encoding="utf-8")
    names = {}
    for match in re.finditer(
        r'id:\s*"([^"]+)".*?name:\s*"([^"]+)"', text, re.S
    ):
        names.setdefault(match.group(1), match.group(2))
    return names


def wrap_label(draw: ImageDraw.ImageDraw, text: str, font, max_width: int) -> list[str]:
    words = text.split()
    lines: list[str] = []
    line = ""
    for word in words:
        trial = f"{line} {word}".strip()
        if draw.textlength(trial, font=font) <= max_width or not line:
            line = trial
        else:
            lines.append(line)
            line = word
    if line:
        lines.append(line)
    return lines[:2]


def make_sheet(items: list[tuple[Path, str]], cols: int, tile: int, cell_w: int,
               label_size: int, title: str, out: Path) -> None:
    rows = (len(items) + cols - 1) // cols
    label_h = 52
    header_h = 56
    pad = 8
    cell_h = tile + label_h + pad
    width = cols * cell_w
    height = header_h + rows * cell_h + pad
    img = Image.new("RGB", (width, height), (28, 30, 34))
    draw = ImageDraw.Draw(img)
    title_font = load_font(28)
    label_font = load_font(label_size)
    draw.text((16, 12), title, fill=(238, 234, 224), font=title_font)
    for index, (path, label) in enumerate(items):
        col = index % cols
        row = index // cols
        x = col * cell_w
        y = header_h + row * cell_h
        try:
            face = Image.open(path).convert("RGB")
            face = face.resize((tile, tile), Image.Resampling.NEAREST)
            img.paste(face, (x + (cell_w - tile) // 2, y + 4))
        except OSError:
            draw.rectangle(
                [x + (cell_w - tile) // 2, y + 4,
                 x + (cell_w + tile) // 2, y + 4 + tile],
                outline=(180, 60, 60),
            )
        lines = wrap_label(draw, label, label_font, cell_w - 12)
        text_y = y + tile + 8
        for line in lines:
            text_w = draw.textlength(line, font=label_font)
            draw.text((x + (cell_w - text_w) / 2, text_y), line,
                      fill=(230, 228, 220), font=label_font)
            text_y += label_size + 3
    out.parent.mkdir(parents=True, exist_ok=True)
    img.save(out, format="PNG", optimize=True)
    print(f"wrote {out.relative_to(ROOT)}: {len(items)} tiles, {width}x{height}")


def main() -> int:
    names = catalog_names()
    files = sorted(TEX.glob("*_unique_*_v0_albedo.png"))
    by_block: dict[str, dict[str, Path]] = {}
    for path in files:
        m = re.match(r"(.+)_unique_(top|bottom|side)_v0_albedo\.png$", path.name)
        if not m:
            continue
        by_block.setdefault(m.group(1), {})[m.group(2)] = path
    complete = sorted(
        (bid, faces) for bid, faces in by_block.items()
        if all(face in faces for face in FACES)
    )
    if len(complete) != 70:
        print(f"expected 70 blocks with unique faces, found {len(complete)}", file=sys.stderr)
        return 1
    face_items = []
    pbr_items = []
    for bid, faces in complete:
        name = names.get(bid, bid)
        for face in FACES:
            albedo = faces[face]
            face_items.append((albedo, f"{name} — {face}"))
            base = albedo.name[: -len("_albedo.png")]
            for map_name in MAPS:
                path = TEX / f"{base}_{map_name}.png"
                pbr_items.append((path, f"{name} — {face} — {map_name}"))
    if len(face_items) != 210 or len(pbr_items) != 630:
        print(f"unexpected tile counts: {len(face_items)} faces, {len(pbr_items)} maps",
              file=sys.stderr)
        return 1
    make_sheet(
        face_items,
        cols=10,
        tile=176,
        cell_w=220,
        label_size=13,
        title="Amalgam Round 4 — 210 New Overworld Block Faces (70 blocks x 3 faces)",
        out=FACES_PNG,
    )
    make_sheet(
        pbr_items,
        cols=12,
        tile=112,
        cell_w=160,
        label_size=10,
        title="Amalgam Round 4 — 630 New Overworld PBR Maps (albedo, normal, roughness)",
        out=PBR_PNG,
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
