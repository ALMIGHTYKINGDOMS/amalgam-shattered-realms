# Amalgam build pipeline

**Date:** 2027-01-01

One flow for every change: check, build, release. All scripts run on Windows
with PowerShell available. They use `cargo` from `PATH`. When `cargo` is not in
`PATH`, they also look in `%CARGO_HOME%\bin` and `%USERPROFILE%\.cargo\bin`
(where rustup installs it).

## 1. One-time setup

Install the git pre-push hook. It runs `scripts/check.ps1` on every
`git push` and refuses the push when the check fails.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/git-hooks/install-hooks.ps1
```

The hook goes into the shared git hooks folder, so it covers the main worktree
and every linked worktree. Skip it once with `git push --no-verify` (not
recommended).

## 2. One command to check

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/check.ps1
```

What it does:

1. `cargo check --all-targets -p veloren-common`
2. `cargo test -p veloren-common`
3. `cargo check --all-targets -p veloren-server`
4. `cargo test -p veloren-server`
5. `cargo check --all-targets -p veloren-voxygen`
6. `cargo test -p veloren-voxygen`

It prints one line per crate with the error count:

```
[PASS] veloren-common  check: 0 errors  tests: 0 failures
[FAIL] veloren-server  check: 3 errors  tests: skipped (check failed)
```

The exit code is 0 when every crate passes and 1 when anything fails.

Use one shared target folder so crates compile once for all chats:

```powershell
$env:CARGO_TARGET_DIR = "C:\Users\David\Downloads\veloren-master\r4-target"
```

The scripts use `CARGO_TARGET_DIR` when it is set, or `<repo>\target` when it
is not. Pass `-TargetDir <path>` to override it for one run.

## 3. One command to build the game

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build.ps1
```

What it does:

1. Runs `scripts/check.ps1`. Stops here when it fails.
2. `cargo build --release -p veloren-voxygen --bin amalgam`.
3. Copies the exe to `Build_Amalgam\Amalgam.exe`.
4. Prints the version, commit hash and size.

The exe is a development build. It needs the `assets` folder next to it to
run.

## 4. One command to cut a release

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/release.ps1
```

What it does:

1. Bumps `[workspace.package] version` in `Cargo.toml` by 0.0.1 (for example
   0.18.0 to 0.18.1). Every crate uses this version through
   `version.workspace = true`.
2. Adds a dated entry at the top of `docs/amalgam/CHANGELOG.md`.
3. Runs `scripts/build.ps1`.
4. Prints the paths for upload: `Build_Amalgam\Amalgam.exe`,
   `docs/amalgam/CHANGELOG.md`, `Cargo.toml`.

The release script does not commit or push. Edit the changelog entry, check
`git diff`, then commit and push. `Cargo.lock` picks up the new version during
the build.

Note: `ENGINE_VERSION` in `common/src/brand.rs` is a separate constant with its
own tests. `release.ps1` does not change it. Edit it by hand when the engine
version must change.

## 5. Pre-push hook

`scripts/git-hooks/pre-push` runs `scripts/check.ps1` and exits non-zero when
the check fails, so git cancels the push. When check.ps1 is missing or
PowerShell cannot be found, the hook also refuses the push.

## 6. Order of work for each chat

1. Work in your own worktree on your own branch (see
   [OWNERS.md](OWNERS.md)).
2. Run `scripts/check.ps1` before you commit.
3. Commit only your files.
4. Push. The pre-push hook runs the check again.
