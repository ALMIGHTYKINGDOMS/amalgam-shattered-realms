#!/usr/bin/env python3
"""Upload the optional Android asset packs and asset-packs.json to the GitHub
release that holds the APK.

The release tag must already exist and should be the same tag as the APK
release. This script does not touch the website and does not upload the APK.

Usage:
  python scripts/android/publish_asset_packs.py --tag v0.1.1
  python scripts/android/publish_asset_packs.py --tag v0.1.1 --dry-run
  python scripts/android/publish_asset_packs.py --tag v0.1.1 --repo OWNER/REPO

Requirements: GitHub CLI (`gh`) logged in with access to the repository, and
Python 3. The packs are built from the current assets/ folder, so run this on
the same commit as the APK release.
"""

import argparse
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import asset_packs  # noqa: E402


def run(cmd, check=True):
    print("+ " + " ".join(cmd))
    result = subprocess.run(cmd)
    if check and result.returncode != 0:
        raise SystemExit(f"Command failed ({result.returncode}): {' '.join(cmd)}")
    return result.returncode


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", default=asset_packs.DEFAULT_REPO, help="GitHub OWNER/REPO")
    parser.add_argument("--tag", required=True, help="Existing release tag shared with the APK")
    parser.add_argument(
        "--out-dir",
        type=Path,
        help="Folder for built zips and asset-packs.json (default: temp folder)",
    )
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Build and print the files, but do not upload them",
    )
    args = parser.parse_args()

    if not args.dry_run and shutil.which("gh") is None:
        print("GitHub CLI 'gh' was not found in PATH. Install it and log in first.", file=sys.stderr)
        return 1

    if not args.dry_run:
        auth = subprocess.run(
            ["gh", "auth", "status"],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        if auth.returncode != 0:
            print(
                f"`gh` is not logged in. Run `gh auth login` (or set GH_TOKEN) with write access to {args.repo}.",
                file=sys.stderr,
            )
            return 1
        result = subprocess.run(
            ["gh", "release", "view", args.tag, "--repo", args.repo],
            stdout=subprocess.DEVNULL,
        )
        if result.returncode != 0:
            print(
                f"Release tag {args.tag} was not found in {args.repo}. "
                "Publish the APK release with that tag first, then upload the packs to it.",
                file=sys.stderr,
            )
            return 1

    temp_dir = None
    if args.out_dir:
        out_dir = args.out_dir
    else:
        temp_dir = tempfile.TemporaryDirectory(prefix="amalgam-asset-packs-")
        out_dir = Path(temp_dir.name)

    try:
        entries, manifest_path = asset_packs.build_release(out_dir, args.repo, args.tag)
        try:
            asset_packs.verify_release_manifest(out_dir, manifest_path)
        except ValueError as err:
            print(f"Manifest check failed: {err}", file=sys.stderr)
            return 1
        print("Manifest check passed: every size, unpacked_size and sha256 matches the built zips.")
        pack_files = [out_dir / f"{entry['name']}.zip" for entry in entries]
        files = [str(path) for path in pack_files] + [str(manifest_path)]

        if args.dry_run:
            print("Dry run: would upload these release assets:")
            for entry in entries:
                path = out_dir / f"{entry['name']}.zip"
                print(
                    f"  {path}  {entry['size']} bytes  unpacked {entry['unpacked_size']} bytes  "
                    f"sha256 {entry['sha256']}"
                )
            print(f"  {manifest_path}  url asset-packs.json")
            if shutil.which("gh") is None:
                gh_note = "gh is not installed in this PATH"
            else:
                gh_note = "gh is installed"
            print(
                f"Dry run: tag {args.tag} on {args.repo}; nothing was uploaded. "
                f"A real upload needs an existing release, `gh auth login` (or GH_TOKEN) with "
                f"write access to {args.repo}, and gh installed ({gh_note})."
            )
            return 0

        # Upload the packs first, then the manifest, so the game never sees a
        # manifest that points at files that are not on the release yet.
        run(
            [
                "gh",
                "release",
                "upload",
                args.tag,
                "--repo",
                args.repo,
                "--clobber",
                *[str(path) for path in pack_files],
            ]
        )
        run(
            [
                "gh",
                "release",
                "upload",
                args.tag,
                "--repo",
                args.repo,
                "--clobber",
                str(manifest_path),
            ]
        )
        print(f"Uploaded {len(pack_files)} packs and asset-packs.json to release {args.tag}.")
        return 0
    finally:
        if temp_dir is not None:
            temp_dir.cleanup()


if __name__ == "__main__":
    sys.exit(main())
