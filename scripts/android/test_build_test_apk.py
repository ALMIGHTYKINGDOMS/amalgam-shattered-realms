#!/usr/bin/env python3
"""Tests for scripts/android/build_test_apk.py using temporary git repositories."""

import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "build_test_apk.py"

BUILD_GRADLE = """android {
    defaultConfig {
        versionCode 5
        versionName '0.1.1'
    }
}
"""

HOOK_FILES = {
    "voxygen/src/memory_report.rs": 'pub fn report_line() -> String { "MEMORY REPORT".into() }\n',
    "voxygen/src/run.rs": "pub struct RunMemoryTracker;\n",
    "voxygen/src/android.rs": "pub fn startup_log(msg: &str) {}\n",
    "voxygen/src/device_report.rs": "pub struct DeviceReport;\n",
    "voxygen/src/startup_profile.rs": 'pub fn profile() -> &\'static str { "STARTUP PROFILE" }\n',
    "voxygen/src/audio/soundcache.rs": "pub fn unload_world_cache() {}\n",
    "voxygen/src/render/texture_compress.rs": "const F: wgpu::TextureFormat = wgpu::TextureFormat::Etc2Rgba8UnormSrgb;\n",
}


def run_git(repo, args):
    proc = subprocess.run(
        ["git", "-c", "user.name=Test", "-c", "user.email=test@example.com", *args],
        cwd=str(repo),
        text=True,
        capture_output=True,
        check=True,
    )
    return proc.stdout.strip()


def commit_files(repo, files, message):
    for rel, content in files.items():
        path = Path(repo) / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")
    run_git(repo, ["add", "-A"])
    run_git(repo, ["commit", "-m", message])


def make_repo(conflict=False):
    tmp = tempfile.mkdtemp(prefix="amalgam-test-apk-repo-")
    repo = Path(tmp) / "repo"
    repo.mkdir()
    run_git(repo, ["init", "-b", "main"])
    base_files = {
        "voxygen/android/app/build.gradle": BUILD_GRADLE,
        "voxygen/android/app/build.gradle.orig": BUILD_GRADLE,
        "shared.txt": "base\n",
        **HOOK_FILES,
    }
    commit_files(repo, base_files, "base")
    base_hash = run_git(repo, ["rev-parse", "HEAD"])

    # Feature branch to build from.
    run_git(repo, ["checkout", "-b", "feature-test"])
    commit_files(repo, {"feature.txt": "feature\n"}, "feature")
    run_git(repo, ["checkout", "main"])

    # android-hardening branch.
    run_git(repo, ["checkout", "-b", "android-hardening"])
    if conflict:
        commit_files(repo, {"shared.txt": "hardening\n"}, "hardening conflict")
    else:
        commit_files(repo, {"hardening.txt": "hardening\n"}, "hardening work")
    run_git(repo, ["checkout", "main"])

    # android-port branch.
    run_git(repo, ["checkout", "-b", "android-port"])
    if conflict:
        commit_files(repo, {"shared.txt": "port\n"}, "port conflict")
    else:
        commit_files(repo, {"port.txt": "port\n"}, "port work")
    run_git(repo, ["checkout", "main"])
    return repo, base_hash


class BuildTestApkTests(unittest.TestCase):
    def setUp(self):
        self.tempdirs = []

    def tearDown(self):
        for d in self.tempdirs:
            shutil.rmtree(d, ignore_errors=True)

    def repo(self, conflict=False):
        repo, _ = make_repo(conflict=conflict)
        self.tempdirs.append(str(Path(repo).parent))
        return repo

    def run_script(self, repo, *args):
        return subprocess.run(
            [sys.executable, str(SCRIPT), *args, "--repo", str(repo)],
            text=True,
            capture_output=True,
        )

    def worktree_list(self, repo):
        return run_git(repo, ["worktree", "list", "--porcelain"])

    def test_dry_run_merges_cleanly_and_prints_build_plan(self):
        repo = self.repo()
        hardening_before = run_git(repo, ["rev-parse", "android-hardening"])
        port_before = run_git(repo, ["rev-parse", "android-port"])
        feature_before = run_git(repo, ["rev-parse", "feature-test"])

        proc = self.run_script(repo, "feature-test", "--dry-run")
        out = proc.stdout + proc.stderr
        self.assertEqual(proc.returncode, 0, out)
        self.assertIn("merged: android-hardening", out)
        self.assertIn("merged: android-port", out)
        self.assertIn("versionCode 100", out)
        self.assertIn("versionName '0.1.1-phone-test'", out)
        self.assertIn("phone test hooks: ok", out)
        self.assertIn("cargo ndk -t arm64-v8a -P 26", out)
        self.assertIn("assembleRelease", out)
        self.assertIn("amalgam-android-v0.1.1-phone-test", out)
        self.assertIn("dry run: build commands not run", out)

        # No branch was changed and the throwaway worktree was removed.
        self.assertEqual(hardening_before, run_git(repo, ["rev-parse", "android-hardening"]))
        self.assertEqual(port_before, run_git(repo, ["rev-parse", "android-port"]))
        self.assertEqual(feature_before, run_git(repo, ["rev-parse", "feature-test"]))
        self.assertEqual(run_git(repo, ["branch", "--show-current"]), "main")
        self.assertEqual(self.worktree_list(repo).count("worktree "), 1)
        # The merged feature files are not in the real worktree.
        self.assertFalse((repo / "feature.txt").exists())
        self.assertFalse((repo / "port.txt").exists())

    def test_dry_run_prints_conflicts_and_leaves_branches_alone(self):
        repo = self.repo(conflict=True)
        hardening_before = run_git(repo, ["rev-parse", "android-hardening"])
        port_before = run_git(repo, ["rev-parse", "android-port"])

        proc = self.run_script(repo, "feature-test", "--dry-run")
        out = proc.stdout + proc.stderr
        self.assertEqual(proc.returncode, 2, out)
        self.assertIn("MERGE CONFLICT", out)
        self.assertIn("shared.txt", out)
        self.assertIn("conflicts from android-port", out)

        self.assertEqual(hardening_before, run_git(repo, ["rev-parse", "android-hardening"]))
        self.assertEqual(port_before, run_git(repo, ["rev-parse", "android-port"]))
        self.assertEqual(run_git(repo, ["branch", "--show-current"]), "main")
        self.assertEqual(self.worktree_list(repo).count("worktree "), 1)
        # No merge left in progress in the main working tree.
        status = run_git(repo, ["status", "--porcelain"])
        self.assertEqual(status, "")

    def test_missing_branch_fails(self):
        repo = self.repo()
        proc = self.run_script(repo, "no-such-branch", "--dry-run")
        self.assertEqual(proc.returncode, 1)
        self.assertIn("branch not found", proc.stderr)

    def test_missing_phone_test_hook_fails(self):
        repo = self.repo()
        run_git(repo, ["checkout", "feature-test"])
        Path(repo / "voxygen/src/startup_profile.rs").unlink()
        run_git(repo, ["add", "-A"])
        run_git(repo, ["commit", "-m", "drop hook"])
        run_git(repo, ["checkout", "main"])
        proc = self.run_script(repo, "feature-test", "--dry-run")
        out = proc.stdout + proc.stderr
        self.assertEqual(proc.returncode, 3, out)
        self.assertIn("phone test hooks: MISSING", out)
        self.assertIn("startup_profile.rs", out)


if __name__ == "__main__":
    unittest.main()
