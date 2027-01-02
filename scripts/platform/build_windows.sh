#!/usr/bin/env bash
# Amalgam engine: Windows release build.
# Host: Windows with the MSVC Rust toolchain (the normal build machine).
# Other hosts need a Windows cross toolchain (not set up here).
set -euo pipefail

cd "$(dirname "$0")/../.."

if ! command -v cargo >/dev/null 2>&1; then
    echo "cargo not found; install Rust from https://rustup.rs" >&2
    exit 1
fi
if [ "$(rustc -vV | sed -n 's/^host: //p')" != "x86_64-pc-windows-msvc" ]; then
    echo "note: this script is meant for a Windows MSVC host; current host is $(rustc -vV | sed -n 's/^host: //p')." >&2
fi

echo "== Windows release build: client, server, common =="
cargo build --release -p veloren-common -p veloren-server -p veloren-voxygen --message-format short
echo "Windows build finished."
