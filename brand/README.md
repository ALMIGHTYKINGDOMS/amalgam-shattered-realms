# Amalgam brand assets

Everything in this folder is built from project-owned source art and the
provided generators:

- `brand/source/emblem.jpg` (1024 x 1024): the crystal emblem. A tall faceted
  shard split into a teal half and an amber half by a jagged molten-gold seam,
  on a midnight-navy ground.
- `brand/source/key-art.jpg` (1392 x 752): the key art. A voxel world of
  shattered floating islands, a watchtower, a lantern bearer, and the split
  crystal above a golden rift.

Both source images were created for Amalgam on 2026-12-30 with the Freebuff
image generator. They are project-owned under GPL-3.0-or-later; no upstream
Veloren logo or art pixels are reused.

The wordmark is outlined from the repository's bundled, OFL-licensed
`assets/voxygen/font/Metamorphous-Regular.ttf`; the subtitle and tagline use
`assets/voxygen/font/OpenSans-Regular.ttf`.

## Asset map

| Asset | Dimensions | Background | Use |
|---|---|---|---|
| [`logo/amalgam-mark.svg`](logo/amalgam-mark.svg) | 512 x 512 | Rounded navy badge, transparent corners | Standalone emblem; social avatars, badges, embeds |
| [`logo/amalgam-compact.png`](logo/amalgam-compact.png) | 900 x 300 | Transparent, emblem badge + light wordmark | In-game main menu; tight horizontal placements |
| [`logo/amalgam-compact.svg`](logo/amalgam-compact.svg) | 900 x 300 | Transparent, vector wordmark + embedded badge | Editable compact lockup |
| [`logo/amalgam-horizontal.png`](logo/amalgam-horizontal.png) | 1200 x 400 | Transparent, emblem badge + light wordmark + subtitle | Primary full lockup for dark layouts |
| [`logo/amalgam-horizontal.svg`](logo/amalgam-horizontal.svg) | 1200 x 400 | Transparent, vector wordmark + embedded badge | Primary editable lockup; website header |
| [`icon/amalgam-icon.svg`](icon/amalgam-icon.svg) | 1024 x 1024 | Rounded navy tile, transparent corners | Master app icon (vector container, embedded art) |
| [`icon/amalgam-icon-1024.png`](icon/amalgam-icon-1024.png) | 1024 x 1024 | Opaque rounded navy tile | Store/marketing master |
| [`icon/amalgam-icon-256.png`](icon/amalgam-icon-256.png) | 256 x 256 | Opaque rounded navy tile | Linux desktop/app icon |
| [`icon/amalgam.ico`](icon/amalgam.ico) | 16, 24, 32, 48, 64, 128, 256 | Opaque rounded navy tile | Windows executable and shortcut icon |
| [`banner/amalgam-banner.png`](banner/amalgam-banner.png) | 1600 x 600 | Voxel key art with ink fade on the left | README header, repository social preview, website hero |
| [`backgrounds/amalgam-menu-1920x1080.png`](backgrounds/amalgam-menu-1920x1080.png) | 1920 x 1080 | Voxel key art with vignette | Main-menu backdrop master |
| [`installer/welcome.bmp`](installer/welcome.bmp) | 164 x 314 | Key art portrait crop with darkening | NSIS welcome bitmap |
| [`installer/header.bmp`](installer/header.bmp) | 150 x 57 | Key art crop | NSIS header bitmap |

The SVG lockups keep the wordmark as vector outlines (no `<text>`) and embed
the 256 px emblem badge as PNG, so consumers need no fonts or network access.

## Runtime copies

The generators install these copies so the game and packaging read predictable
paths:

| Runtime path | Source |
|---|---|
| `assets/voxygen/element/v_logo.png` | `brand/logo/amalgam-compact.png` |
| `assets/voxygen/logo.ico` | `brand/icon/amalgam.ico` |
| `assets/voxygen/com.amalgam.shatteredrealms.png` | `brand/icon/amalgam-icon-256.png` |
| `assets/voxygen/background/bg_main.jpg` | `brand/backgrounds/amalgam-menu-1920x1080.png` |

`voxygen/build.rs` embeds `assets/voxygen/logo.ico` as the Windows executable
icon. The Linux desktop entry and AppStream metadata use the
`com.amalgam.shatteredrealms` icon name and desktop file.

## In-game UI theme

`brand/tools/generate_ui_theme.py` generates 33 widget and ornament images in
`assets/voxygen/element/ui/generic/` at the same sizes as the upstream files
they replace (all three button states are 212 x 52 so borders match): buttons
(default, hover, press), selection frames (translucent), text box, slider
track/indicator, scrollbars, checkboxes, radio buttons, close buttons,
item-slot borders, hotbar brackets, key caps, and the menu `banner_top`
ornament. The style is midnight-ink panels (`#081320`, `#040A12`) with bronze
frames (`#86643A`), amber/gold hover and selection (`#F2BC68`, `#FFD078`), and
teal press accents (`#2ED9C8`).

The matching palette has one owner in code: `voxygen/src/ui/brand.rs`. The HUD
constants in `voxygen/src/hud/mod.rs` and the menu panels and text colors in
the main-menu and character-selection views all read from it.

## Backgrounds and clear space

- The ivory wordmark is designed for **Realm Ink** dark surfaces such as
  `#07111D`, `#0C1A28`, and `#0F2638`. On white or light backgrounds, place the
  lockup on a dark rectangle or use the icon instead.
- Keep clear space around the lockup equal to at least half the emblem badge's
  width on every side.
- Minimum digital widths: horizontal lockup 360 px, compact lockup 160 px,
  icon 16 px. Below those sizes, use the icon alone.
- Do not recolor, rotate, stretch, or retypeset the wordmark. Change the
  generator and regenerate instead.

## Rebuild

Requirements: Python 3.11+, Pillow, fontTools, and numpy. ImageMagick is not
needed for the generators; it is optional for quick previews.

```powershell
python brand/tools/generate_brand_assets.py
python brand/tools/generate_menu_art.py
python brand/tools/generate_ui_theme.py
python scripts/build_asset_audit.py
python scripts/build_website.py
python scripts/check-amalgam-brand.py
python scripts/build_website.py --check
```

The generators overwrite the files above and their runtime copies. They are
the only supported way to change the brand artwork. Generated files and the
generators belong in the same commit.

## Provenance

- Upstream Veloren logo files were removed from active runtime paths. Their
  unmodified originals remain in the Git baseline commit `ac1bebe` for
  auditability.
- Fonts used to outline the lockups are already distributed with the game and
  carry their own license files under `assets/voxygen/font/`.
- See [`docs/amalgam/PROVENANCE.md`](../docs/amalgam/PROVENANCE.md) for the
  full attribution and release-gate register.
