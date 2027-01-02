#!/usr/bin/env python3
"""Round 6 phone base-pack checks: ETC2, font strip, best compression, size.

Run from the workspace root:
  python -m unittest scripts/android/test_round6_pack.py
"""

import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import asset_packs  # noqa: E402


def mip_pixels(width, height):
    total = 0
    w, h = width, height
    while True:
        total += w * h
        nw, nh = w // 2, h // 2
        if nw < 4 or nh < 4 or nw % 4 or nh % 4:
            break
        w, h = nw, nh
    return total


class Round6BasePack(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.temp = tempfile.TemporaryDirectory(prefix="amalgam-round6-pack-test-")
        cls.zip_path = Path(cls.temp.name) / "base-pack.zip"
        cls.zip_size = asset_packs.build_base_zip(cls.zip_path)
        cls.zf = zipfile.ZipFile(cls.zip_path)
        cls.infos = {info.filename: info for info in cls.zf.infolist()}

    @classmethod
    def tearDownClass(cls):
        cls.zf.close()
        cls.temp.cleanup()

    def test_base_pack_size_is_cut(self):
        raw = sum(info.file_size for info in self.infos.values())
        print(
            f"ROUND6 PACK: files={len(self.infos)} raw={raw / (1024 * 1024):.2f} MiB "
            f"zip={self.zip_size / (1024 * 1024):.2f} MiB"
        )
        self.assertEqual(asset_packs.BASE_PACK_COMPRESSLEVEL, 9)
        self.assertLess(self.zip_size, asset_packs.BASE_PACK_ZIP_MAX_BYTES)
        self.assertLess(raw, asset_packs.BASE_PACK_RAW_MAX_BYTES)
        self.assertFalse(
            any(
                rel.startswith("voxygen/audio/soundtrack/")
                or rel.startswith("world/map/")
                for rel in self.infos
            )
        )

    def test_all_entries_use_streamable_deflate_or_store(self):
        allowed = {zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED}
        for rel, info in self.infos.items():
            self.assertIn(info.compress_type, allowed, rel)
        # The base pack must be deflated with level 9, not stored.
        non_empty = [i for i in self.infos.values() if i.file_size > 0]
        self.assertTrue(non_empty)
        self.assertGreaterEqual(
            sum(1 for i in non_empty if i.compress_type == zipfile.ZIP_DEFLATED),
            int(len(non_empty) * 0.9),
        )

    def test_phone_eternal_etc2_atlases_are_in_the_pack(self):
        expected_qualities = {"full": (2304, 1728), "half": (1152, 864), "low": (576, 432)}
        for quality, (w, h) in expected_qualities.items():
            expected_size = mip_pixels(w, h)
            for map_name in ("albedo", "normal", "roughness"):
                rel = f"voxygen/texture/overworld_library/precompiled/terrain_{quality}_{map_name}.etc2"
                self.assertIn(rel, self.infos)
                self.assertEqual(
                    self.infos[rel].file_size,
                    expected_size,
                    f"{rel} has wrong mip chain size",
                )
        self.assertEqual(
            sum(
                self.infos[rel].file_size for rel in asset_packs.ETC2_TERRAIN_REL
            ),
            asset_packs.etc2_expected_bytes(),
        )

    def test_library_source_pngs_are_replaced_not_stored(self):
        manifest = "voxygen/texture/overworld_library/manifest.ron"
        self.assertIn(manifest, self.infos)
        for rel in self.infos:
            if (
                rel.startswith("voxygen/texture/overworld_library/")
                and rel.endswith(".png")
                and not rel.startswith("voxygen/texture/overworld_library/icons/")
            ):
                self.fail(f"library source PNG left in phone base pack: {rel}")
        # Item icons stay in the base pack for the UI.
        self.assertTrue(
            any(
                rel.startswith("voxygen/texture/overworld_library/icons/")
                for rel in self.infos
            )
        )

    def test_unused_fonts_are_not_in_the_base_pack(self):
        present_fonts = {
            rel.lower() for rel in self.infos if rel.startswith("voxygen/font/")
        }
        self.assertEqual(present_fonts, asset_packs.BASE_FONTS)
        font_dir = asset_packs.ASSETS / "voxygen/font"
        moved = []
        for path in font_dir.rglob("*"):
            if not path.is_file():
                continue
            rel = path.relative_to(asset_packs.ASSETS).as_posix()
            if rel.lower() in asset_packs.BASE_FONTS:
                continue
            self.assertEqual(
                asset_packs.optional_pack(rel, path),
                "extra_languages",
                f"font {rel} must move to extra_languages",
            )
            moved.append(rel)
        self.assertTrue(moved, "expected extra fonts to move out of base")
        self.assertGreaterEqual(len(moved), 10)

    def test_pc_assets_stay_lossless(self):
        # PC uses the repository assets directly. The source library PNGs stay
        # in assets/ for PC's lossless RGBA8 path, and 512 px PNGs and JPGs
        # still go to the lossless optional texture pack.
        library_dir = asset_packs.ASSETS / "voxygen/texture/overworld_library"
        source_pngs = [
            p
            for p in library_dir.rglob("*.png")
            if "icons" not in p.relative_to(library_dir).parts
        ]
        self.assertGreaterEqual(len(source_pngs), 8000)
        for path in source_pngs[:20]:
            self.assertGreater(path.stat().st_size, 0)
            rel = path.relative_to(asset_packs.ASSETS).as_posix()
            self.assertEqual(
                asset_packs.optional_pack(rel, path),
                "replaced",
                "source PNG must not be shipped in the phone base pack",
            )
        manifest = library_dir / "manifest.ron"
        text = manifest.read_text(encoding="utf-8")
        self.assertGreater(text.count("OverworldLayer("), 3000)
        # Lossless high resolution textures still route to their optional pack.
        jpg = next(asset_packs.ASSETS.glob("voxygen/texture/**/*.jpg"))
        self.assertEqual(
            asset_packs.optional_pack(
                jpg.relative_to(asset_packs.ASSETS).as_posix(), jpg
            ),
            "high_resolution_textures",
        )


if __name__ == "__main__":
    unittest.main()
