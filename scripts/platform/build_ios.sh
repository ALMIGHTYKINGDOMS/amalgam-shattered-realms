#!/usr/bin/env bash
# Amalgam engine: iOS build.
#
# Honest limits:
#  - The first real iOS build needs a Mac with Xcode, the Rust iOS targets, an
#    Xcode iOS project (not in this repo yet), and an Apple Developer account
#    for signing and running on a device or App Store Connect.
#  - No part of iOS has been built or run yet. This script is written and
#    syntax-checked on the Windows build PC; it stops with a clear message
#    outside a Mac.
set -euo pipefail

cd "$(dirname "$0")/../.."

HOST="$(rustc -vV | sed -n 's/^host: //p')"
if [ "$HOST" != "aarch64-apple-darwin" ] && [ "$HOST" != "x86_64-apple-darwin" ]; then
    echo "iOS build needs a Mac with Xcode, the Rust iOS targets and an Apple Developer account for signing." >&2
    echo "Current host is $HOST. Nothing was built." >&2
    exit 1
fi
if ! command -v xcodebuild >/dev/null 2>&1; then
    echo "xcodebuild not found. Install Xcode from the Mac App Store and accept its licence." >&2
    exit 1
fi
for target in aarch64-apple-ios aarch64-apple-ios-sim; do
    if ! rustup target list --installed 2>/dev/null | grep -qx "$target"; then
        echo "Installing Rust target $target..."
        rustup target add "$target"
    fi
done

echo "== iOS release build (device + simulator) =="
cargo build --release --target aarch64-apple-ios -p veloren-common -p veloren-voxygen --message-format short
cargo build --release --target aarch64-apple-ios-sim -p veloren-common -p veloren-voxygen --message-format short
echo "iOS Rust libraries built. Next steps (not in this repo yet): Xcode app project, Info.plist,"
echo "bundle the assets, sign with your Apple Developer team, then run on a Mac or device."
