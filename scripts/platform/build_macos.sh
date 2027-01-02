#!/usr/bin/env bash
# Amalgam engine: macOS release build.
#
# Needs on the build machine:
#  - a Mac with Xcode command line tools (Metal backend and system frameworks)
#  - Rust targets: aarch64-apple-darwin (Apple silicon), x86_64-apple-darwin (Intel)
# A cross build from Windows or Linux needs osxcross with an Apple SDK, which
# needs Apple hardware/licence agreement to set up. This script stops with a
# clear message when the host and tools do not match.
set -euo pipefail

cd "$(dirname "$0")/../.."

HOST="$(rustc -vV | sed -n 's/^host: //p')"
if [ "$HOST" != "aarch64-apple-darwin" ] && [ "$HOST" != "x86_64-apple-darwin" ]; then
    if ! command -v oa64-clang >/dev/null 2>&1 && ! command -v x86_64-apple-darwin-clang >/dev/null 2>&1; then
        echo "macOS build needs a Mac host with Xcode, or an osxcross toolchain with an Apple SDK." >&2
        echo "Current host is $HOST; no Apple cross toolchain found." >&2
        exit 1
    fi
    echo "note: non-Mac host with osxcross-like tools detected; cross build is not tested."
fi

if [ "$HOST" = "aarch64-apple-darwin" ]; then
    TARGET="aarch64-apple-darwin"
else
    TARGET="x86_64-apple-darwin"
fi
if command -v rustup >/dev/null 2>&1 && ! rustup target list --installed | grep -qx "$TARGET"; then
    rustup target add "$TARGET"
fi

echo "== macOS release build ($TARGET) =="
cargo build --release --target "$TARGET" -p veloren-common -p veloren-server -p veloren-voxygen --message-format short
echo "macOS build finished. Next step: wrap the binary in an .app bundle and codesign (not in this repo yet)."
