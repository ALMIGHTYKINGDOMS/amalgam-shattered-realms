#!/usr/bin/env python3
"""Tests that asset-packs.json always matches the optional pack zips it lists.

Run from the workspace root:
  python -m unittest scripts/android/test_asset_packs_manifest.py
"""

import json
import shutil
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import asset_packs  # noqa: E402


class ReleaseManifestMatchesZips(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.temp = tempfile.TemporaryDirectory(prefix="amalgam-pack-manifest-test-")
        cls.out_dir = Path(cls.temp.name) / "packs"
        cls.entries, cls.manifest_path = asset_packs.build_release(
            cls.out_dir, asset_packs.DEFAULT_REPO, "amalgam-android-test"
        )

    @classmethod
    def tearDownClass(cls):
        cls.temp.cleanup()

    def _corrupted_manifest(self, mutate) -> Path:
        data = json.loads(self.manifest_path.read_text(encoding="utf-8"))
        mutate(data)
        path = Path(self.temp.name) / "asset-packs-corrupt.json"
        path.write_text(json.dumps(data), encoding="utf-8")
        return path

    def test_manifest_matches_built_zips(self):
        entries = asset_packs.verify_release_manifest(self.out_dir, self.manifest_path)
        self.assertEqual(
            sorted(entry["name"] for entry in entries),
            sorted(asset_packs.PACK_ORDER),
        )
        for entry in entries:
            zip_path = self.out_dir / f"{entry['name']}.zip"
            self.assertTrue(zip_path.is_file())
            self.assertEqual(entry["size"], zip_path.stat().st_size)
            self.assertEqual(entry["sha256"], asset_packs.sha256_file(zip_path))
            with zipfile.ZipFile(zip_path) as zf:
                self.assertEqual(
                    entry["unpacked_size"],
                    sum(info.file_size for info in zf.infolist()),
                )

    def test_manifest_size_disagreeing_with_zip_fails(self):
        def mutate(data):
            data["packs"][0]["size"] += 1

        corrupt = self._corrupted_manifest(mutate)
        with self.assertRaisesRegex(ValueError, "manifest size"):
            asset_packs.verify_release_manifest(self.out_dir, corrupt)

    def test_manifest_sha256_disagreeing_with_zip_fails(self):
        def mutate(data):
            sha = data["packs"][0]["sha256"]
            data["packs"][0]["sha256"] = ("0" if sha[0] != "0" else "1") + sha[1:]

        corrupt = self._corrupted_manifest(mutate)
        with self.assertRaisesRegex(ValueError, "manifest sha256"):
            asset_packs.verify_release_manifest(self.out_dir, corrupt)

    def test_manifest_unpacked_size_disagreeing_with_zip_fails(self):
        def mutate(data):
            data["packs"][0]["unpacked_size"] += 1

        corrupt = self._corrupted_manifest(mutate)
        with self.assertRaisesRegex(ValueError, "manifest unpacked_size"):
            asset_packs.verify_release_manifest(self.out_dir, corrupt)

    def test_missing_zip_for_manifest_entry_fails(self):
        copy_dir = Path(self.temp.name) / "missing-zip"
        if copy_dir.exists():
            shutil.rmtree(copy_dir)
        copy_dir.mkdir()
        for entry in self.entries:
            src = self.out_dir / f"{entry['name']}.zip"
            if entry["name"] == asset_packs.PACK_ORDER[0]:
                continue
            shutil.copy2(src, copy_dir / src.name)
        manifest_copy = copy_dir / "asset-packs.json"
        shutil.copy2(self.manifest_path, manifest_copy)
        with self.assertRaisesRegex(ValueError, "has no zip"):
            asset_packs.verify_release_manifest(copy_dir, manifest_copy)


if __name__ == "__main__":
    unittest.main()
