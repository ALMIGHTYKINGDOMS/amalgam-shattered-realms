#!/usr/bin/env bash
# Amalgam engine: Linux release build (also used to cross build from Windows).
#
# Ways to build, in the order this script tries:
#  1. Native Linux host: plain cargo.
#  2. Cross build from Windows/Linux with cargo-zigbuild (needs zig + cargo-zigbuild).
#  3. Cross build with cross (needs Docker).
# If none of the tools exist the script stops with a clear message.
set -euo pipefail

cd "$(dirname "$0")/../.."
TARGET="${TARGET:-x86_64-unknown-linux-gnu}"

if ! command -v cargo >/dev/null 2>&1; then
    echo "cargo not found; install Rust from https://rustup.rs" >&2
    exit 1
fi

HOST="$(rustc -vV | sed -n 's/^host: //p')"

if [ "$HOST" = "$TARGET" ]; then
    echo "== native Linux release build ($TARGET) =="
    cargo build --release -p veloren-common -p veloren-server -p veloren-voxygen --message-format short
    echo "Linux build finished."
    exit 0
fi

echo "Host is $HOST, target is $TARGET: cross build needed."
if rustup target list --installed | grep -qx "$TARGET" || true; then :; fi
if ! rustup target list --installed 2>/dev/null | grep -qx "$TARGET"; then
    echo "Installing Rust target $TARGET..."
    rustup target add "$TARGET" || true
fi

if command -v cargo-zigbuild >/dev/null 2>&1 && command -v zig >/dev/null 2>&1; then
    echo "== cross build with cargo-zigbuild ($TARGET) =="
    cargo zigbuild --release --target "$TARGET" -p veloren-common -p veloren-server -p veloren-voxygen --message-format short
    echo "Linux cross build finished."
    exit 0
fi
if command -v cross >/dev/null 2>&1; then
    echo "== cross build with cross ($TARGET) =="
    cross build --release --target "$TARGET" -p veloren-common -p veloren-server -p veloren-voxygen --message-format short
    echo "Linux cross build finished."
    exit 0
fi

echo "No Linux cross tool found on this host." >&2
echo "Install one of: cargo-zigbuild with zig (rustup cargo install cargo-zigbuild; pip install ziglang)," >&2
echo "or cross (cargo install cross), or run this script on a Linux machine." >&2
echo "Also needed on Windows hosts: a Linux linker/SDK, and the system libraries the game links (ALSA, udev, X11/Wayland)." >&2
exit 1
