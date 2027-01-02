#!/usr/bin/env python3
"""Build a combined phone test APK from a branch.

Steps:
1. Create a throwaway git worktree from <branch> (detached HEAD).
2. Merge android-hardening and android-port into it, in that order. On a
   conflict the script prints every conflicted file and stops.
3. Patch versionCode to 100 and versionName to 0.1.1-phone-test in the
   throwaway worktree only.
4. Check that the phone test hooks are present (memory report, run memory
   tracker, Android startup log, device report, startup profile, sound unload).
5. Build the native library with cargo ndk and the release APK with Gradle.
6. Copy the APK out, print its sha256, and remove the throwaway worktree.

The script never merges into android-port (or any other branch), never pushes,
and only edits files inside the throwaway worktree. Use --dry-run to do the
git work, hook checks and patch in the throwaway worktree, print the build
commands, and skip the real build.
"""

import argparse
import hashlib
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

VERSION_CODE = 100
PHONE_TEST_VERSION = "0.1.1-phone-test"
PACK_TAG = "amalgam-android-v0.1.1-phone-test"
MERGE_BRANCHES = ["android-hardening", "android-port"]
BUILD_GRADLE = "voxygen/android/app/build.gradle"
APK_REL = "voxygen/android/app/build/outputs/apk/release/app-release.apk"

# (path in the merged tree, text that must be present)
PHONE_TEST_HOOKS = [
    ("voxygen/src/memory_report.rs", "MEMORY REPORT"),
    ("voxygen/src/run.rs", "RunMemoryTracker"),
    ("voxygen/src/android.rs", "startup_log"),
    ("voxygen/src/device_report.rs", "DeviceReport"),
    ("voxygen/src/startup_profile.rs", "STARTUP PROFILE"),
    ("voxygen/src/audio/soundcache.rs", "unload_world_cache"),
    ("voxygen/src/render/texture_compress.rs", "Etc2Rgba8UnormSrgb"),
]


class BuildError(Exception):
    pass


def run(cmd, cwd, check=True, capture=True):
    proc = subprocess.run(
        cmd,
        cwd=str(cwd),
        check=False,
        text=True,
        capture_output=capture,
    )
    if check and proc.returncode != 0:
        out = ""
        if proc.stdout:
            out += proc.stdout
        if proc.stderr:
            out += proc.stderr
        raise BuildError(f"command failed ({proc.returncode}): {' '.join(map(str, cmd))}\n{out}")
    return proc


def git(repo, args, check=True, capture=True):
    return run(
        ["git", "-c", "user.name=Amalgam Test Build", "-c", "user.email=test@amalgam.local", *args],
        repo,
        check=check,
        capture=capture,
    )


def repo_root(repo_arg):
    if repo_arg:
        root = Path(repo_arg).resolve()
    else:
        root = Path(run(["git", "rev-parse", "--show-toplevel"], Path.cwd()).stdout.strip())
    if not (root / ".git").exists():
        raise BuildError(f"not a git repository: {root}")
    return root


def resolve_branch(repo, branch):
    for candidate in (branch, f"origin/{branch}"):
        proc = git(repo, ["rev-parse", "--verify", "--quiet", f"{candidate}^{{commit}}"], check=False)
        if proc.returncode == 0:
            return candidate
    raise BuildError(f"branch not found: {branch}")


def create_worktree(repo, branch):
    base = resolve_branch(repo, branch)
    tmp = tempfile.mkdtemp(prefix="amalgam-test-apk-")
    os.rmdir(tmp)
    proc = git(repo, ["worktree", "add", "--detach", tmp, base], check=False)
    if proc.returncode != 0:
        raise BuildError(f"could not create worktree from {branch}: {proc.stderr.strip()}")
    return Path(tmp), base


def merge_branch(worktree, branch):
    """Merge one branch into the detached throwaway worktree.

    Returns None on success, or the list of conflicted files.
    """
    proc = git(
        worktree,
        ["merge", "--no-ff", "--no-edit", "-m", f"Merge branch '{branch}' for phone test APK", branch],
        check=False,
    )
    if proc.returncode == 0:
        print(f"merged: {branch}")
        return None
    conflicts_proc = git(worktree, ["diff", "--name-only", "--diff-filter=U"], check=False)
    conflicts = [line.strip() for line in conflicts_proc.stdout.splitlines() if line.strip()]
    print(f"MERGE CONFLICT: merging {branch} into the test worktree")
    if conflicts:
        for path in conflicts:
            print(f"  CONFLICT {path}")
    else:
        print(proc.stdout.strip())
        if proc.stderr.strip():
            print(proc.stderr.strip())
    git(worktree, ["merge", "--abort"], check=False)
    return conflicts


def patch_build_gradle(worktree):
    path = worktree / BUILD_GRADLE
    if not path.is_file():
        raise BuildError(f"missing {BUILD_GRADLE} in the merged tree")
    text = path.read_text(encoding="utf-8")
    new_text, n_code = re.subn(r"versionCode\s+\d+", f"versionCode {VERSION_CODE}", text, count=1)
    new_text, n_name = re.subn(
        r"versionName\s+'[^']*'",
        f"versionName '{PHONE_TEST_VERSION}'",
        new_text,
        count=1,
    )
    if n_code != 1 or n_name != 1:
        raise BuildError(
            f"could not patch versionCode/versionName in {BUILD_GRADLE} (code={n_code}, name={n_name})"
        )
    path.write_text(new_text, encoding="utf-8")
    print(f"patched: {BUILD_GRADLE} versionCode {VERSION_CODE}, versionName '{PHONE_TEST_VERSION}'")


def check_phone_test_hooks(worktree):
    missing = []
    for rel, needle in PHONE_TEST_HOOKS:
        path = worktree / rel
        if not path.is_file() or needle not in path.read_text(encoding="utf-8", errors="replace"):
            missing.append(f"{rel} ({needle})")
    if missing:
        print(f"phone test hooks: MISSING {len(missing)}/{len(PHONE_TEST_HOOKS)}")
        for item in missing:
            print(f"  MISSING {item}")
        return False
    print(f"phone test hooks: ok ({len(PHONE_TEST_HOOKS)}/{len(PHONE_TEST_HOOKS)})")
    return True


def find_gradle(worktree):
    env = os.environ.get("GRADLE")
    if env:
        return env
    wrapper = worktree / "voxygen/android/gradlew"
    if wrapper.is_file():
        return str(wrapper)
    gradlew_bat = worktree / "voxygen/android/gradlew.bat"
    if gradlew_bat.is_file():
        return str(gradlew_bat)
    found = shutil.which("gradle") or shutil.which("gradle.bat")
    if found:
        return found
    raise BuildError(
        "Gradle not found. Set GRADLE to the Gradle executable (for example the "
        "gradle.bat from the wrapper distribution) or add gradle to PATH."
    )


def native_command():
    return [
        "cargo",
        "ndk",
        "-t",
        "arm64-v8a",
        "-P",
        "26",
        "-o",
        "voxygen/android/app/src/main/jniLibs",
        "build",
        "--profile",
        "android-release",
        "-p",
        "amalgam-android",
    ]


def gradle_command(gradle):
    return [gradle, "--no-daemon", "assembleRelease", f"-PpackTag={PACK_TAG}"]


def build_apk(worktree, out_path):
    cargo = native_command()
    print("build: " + " ".join(cargo))
    subprocess.run(cargo, cwd=str(worktree), check=True)
    gradle = find_gradle(worktree)
    gradle_cmd = gradle_command(gradle)
    print("build: " + " ".join(gradle_cmd))
    subprocess.run(gradle_cmd, cwd=str(worktree / "voxygen/android"), check=True)
    apk = worktree / APK_REL
    if not apk.is_file():
        raise BuildError(f"APK was not produced at {APK_REL}")
    out = Path(out_path).resolve()
    out.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(apk, out)
    digest = hashlib.sha256(out.read_bytes()).hexdigest()
    print(f"APK: {out}")
    print(f"APK bytes: {out.stat().st_size}")
    print(f"APK sha256: {digest}")
    return out


def remove_worktree(repo, worktree):
    git(repo, ["worktree", "remove", "--force", str(worktree)], check=False)
    git(repo, ["worktree", "prune"], check=False)


def main(argv=None):
    parser = argparse.ArgumentParser(
        description="Merge android-hardening and android-port in a throwaway worktree and build a phone test APK."
    )
    parser.add_argument("branch", help="base branch for the test build")
    parser.add_argument(
        "--repo",
        default=None,
        help="repository root (default: the git repository of the current directory)",
    )
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="do the git work, hooks check and version patch, print build commands, skip the build",
    )
    parser.add_argument(
        "--keep-worktree",
        action="store_true",
        help="keep the throwaway worktree for inspection",
    )
    parser.add_argument(
        "--out",
        default=None,
        help="where to copy the built APK (default: <repo>/amalgam-phone-test.apk)",
    )
    args = parser.parse_args(argv)

    worktree = None
    repo = None
    try:
        repo = repo_root(args.repo)
        print(f"== Combined phone test APK build{' (dry run)' if args.dry_run else ''} ==")
        base = resolve_branch(repo, args.branch)
        worktree, base = create_worktree(repo, args.branch)
        print(f"base: {args.branch} ({base})")
        print(f"worktree: {worktree}")
        for branch in MERGE_BRANCHES:
            conflicts = merge_branch(worktree, branch)
            if conflicts is not None:
                print(f"conflicts from {branch}: {len(conflicts)} file(s)")
                return 2
        patch_build_gradle(worktree)
        if not check_phone_test_hooks(worktree):
            return 3
        out_default = repo / "amalgam-phone-test.apk"
        out_path = Path(args.out) if args.out else out_default
        if args.dry_run:
            print("dry run: build commands not run")
            print("  " + " ".join(native_command()))
            print("  " + " ".join(gradle_command("<gradle>")))
            print(f"  APK output: {out_path}")
            return 0
        build_apk(worktree, out_path)
        return 0
    except BuildError as err:
        print(f"ERROR: {err}", file=sys.stderr)
        return 1
    finally:
        if worktree is not None and repo is not None:
            if args.keep_worktree:
                print(f"worktree kept: {worktree}")
            else:
                remove_worktree(repo, worktree)


if __name__ == "__main__":
    sys.exit(main())
