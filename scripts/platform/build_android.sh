#!/usr/bin/env bash
# Amalgam engine: Android build through the NDK flow.
#
# Needs on the build machine:
#  - ANDROID_NDK_HOME (or ANDROID_NDK_ROOT) pointing at an installed NDK
#  - Rust Android targets: aarch64-linux-android (64-bit phone), armv7-linux-androideabi (32-bit phone)
#  - cargo-ndk (cargo install cargo-ndk) for the NDK clang/wrapper setup
# The NDK is not installed on the current build PC (see docs/amalgam/PLATFORM_PORT_PLAN.md);
# this script checks and stops with a clear message instead of claiming a build.
set -euo pipefail

cd "$(dirname "$0")/../.."

ndk="${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-}}"
if [ -z "$ndk" ] || [ ! -d "$ndk" ]; then
    echo "Android NDK not found. Set ANDROID_NDK_HOME to an installed NDK (Android Studio > SDK Manager > NDK)." >&2
    exit 1
fi
if ! command -v cargo-ndk >/dev/null 2>&1; then
    echo "cargo-ndk not found. Install with: cargo install cargo-ndk" >&2
    exit 1
fi
for target in aarch64-linux-android armv7-linux-androideabi; do
    if ! rustup target list --installed 2>/dev/null | grep -qx "$target"; then
        echo "Installing Rust target $target..."
        rustup target add "$target"
    fi
done

echo "== Android release build (NDK at $ndk) =="
# cargo-ndk picks the NDK from ANDROID_NDK_HOME and sets the linkers.
cargo ndk -t arm64-v8a -t armeabi-v7a -o target/android build --release \
    -p veloren-common -p veloren-server -p veloren-voxygen --message-format short
echo "Android build finished. Shared libraries are in target/android/<abi>/."
echo "Next step: package the libraries and assets into the app with the Android Gradle project (not in this repo yet)."
