# Amalgam brand assets

Everything in this folder is generated from the project-owned design source in
[`brand/tools/generate_brand_assets.py`](tools/generate_brand_assets.py). The
wordmark is outlined from the repository's bundled, OFL-licensed
`assets/voxygen/font/Metamorphous-Regular.ttf`; the tagline uses
`assets/voxygen/font/OpenSans-Regular.ttf`. No upstream Veloren logo pixels or
outlines are reused.

## Asset map

| Asset | Dimensions | Background | Use |
|---|---|---|---|
| [`logo/amalgam-mark.svg`](logo/amalgam-mark.svg) | 512 x 512 | Transparent | Standalone shard-hex symbol; social avatars, badges, embeds |
| [`logo/amalgam-compact.png`](logo/amalgam-compact.png) | 900 x 300 | Transparent, light wordmark for dark surfaces | In-game main menu; tight horizontal placements |
| [`logo/amalgam-compact.svg`](logo/amalgam-compact.svg) | 900 x 300 | Transparent, light wordmark for dark surfaces | Editable compact lockup |
| [`logo/amalgam-horizontal.png`](logo/amalgam-horizontal.png) | 1200 x 400 | Transparent, light wordmark for dark surfaces | Primary full lockup for dark layouts and presentations |
| [`logo/amalgam-horizontal.svg`](logo/amalgam-horizontal.svg) | 1200 x 400 | Transparent, light wordmark for dark surfaces | Primary editable lockup |
| [`icon/amalgam-icon.svg`](icon/amalgam-icon.svg) | 1024 x 1024 | Opaque rounded dark tile | Master app icon |
| [`icon/amalgam-icon-1024.png`](icon/amalgam-icon-1024.png) | 1024 x 1024 | Opaque rounded dark tile | Store/marketing master |
| [`icon/amalgam-icon-256.png`](icon/amalgam-icon-256.png) | 256 x 256 | Opaque rounded dark tile | Linux desktop/app icon |
| [`icon/amalgam.ico`](icon/amalgam.ico) | 16, 24, 32, 48, 64, 128, 256 | Opaque rounded dark tile | Windows executable and shortcut icon |
| [`banner/amalgam-banner.png`](banner/amalgam-banner.png) | 1600 x 600 | Dark atmospheric artwork | README header, repository social preview, press kit |

The horizontal lockup is the full formal signature: mark + `AMALGAM` +
`THE SHATTERED REALMS`. The compact lockup drops the subtitle so the wordmark
stays legible in the main menu. The icon drops the wordmark entirely.

## Runtime copies

The generator installs these copies so the game and packaging read predictable
paths:

| Runtime path | Source |
|---|---|
| `assets/voxygen/element/v_logo.png` | `brand/logo/amalgam-compact.png` |
| `assets/voxygen/logo.ico` | `brand/icon/amalgam.ico` |
| `assets/voxygen/com.amalgam.shatteredrealms.png` | `brand/icon/amalgam-icon-256.png` |

`voxygen/build.rs` embeds `assets/voxygen/logo.ico` as the Windows executable
icon. The Linux desktop entry and AppStream metadata use the
`com.amalgam.shatteredrealms` icon name and desktop file.

## Backgrounds and clear space

- The ivory wordmark is designed for **Realm Ink** dark surfaces such as
  `#07111D`, `#0C1A28`, and `#0F2638`. On white or light backgrounds, place the
  lockup on a dark rectangle or use the icon instead.
- Keep clear space around the lockup equal to at least half the mark's width
  on every side.
- Minimum digital widths: horizontal lockup 360 px, compact lockup 160 px,
  icon 16 px. Below those sizes, use the icon alone.
- Do not redraw, recolor, rotate, stretch, add a glow, or retypeset the
  wordmark. Change the generator and regenerate instead.

## Rebuild

Requirements: Python 3.11+, Pillow, fontTools, and ImageMagick 7 with the
`rsvg` delegate. Put `magick` on `PATH` or set the `MAGICK` environment variable
to the executable.

```powershell
python brand/tools/generate_brand_assets.py
python scripts/check-amalgam-brand.py
```

The generator overwrites the files above and their runtime copies. It is the
only supported way to change the brand artwork. Generated PNG/SVG files and the
generator belong in the same commit.

## Provenance

- Upstream Veloren logo files were removed from active runtime paths in this
  pass. Their unmodified originals remain in the Git baseline commit
  `ac1bebe` for auditability.
- Fonts used to outline the lockups are already distributed with the game and
  carry their own license files under `assets/voxygen/font/`.
- See [`docs/amalgam/PROVENANCE.md`](../docs/amalgam/PROVENANCE.md) for the
  full attribution and release-gate register.
