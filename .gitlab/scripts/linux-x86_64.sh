#!/bin/bash
export AMALGAM_USERDATA_STRATEGY=executable;
time cargo build --release --no-default-features --features default-publish;
# evaluate --bin instead, last time i checked (2021-07-14) it was 2 minutes slower on release (but faster on debug)

# compress debuginfos via zlib, which reduces the size by 50% while still beeing supported by most tools
objcopy --compress-debug-sections=zlib target/release/amalgam-server target/release/amalgam-server-compressed
objcopy --compress-debug-sections=zlib target/release/amalgam target/release/amalgam-compressed
mv target/release/amalgam-server-compressed target/release/amalgam-server
mv target/release/amalgam-compressed target/release/amalgam
