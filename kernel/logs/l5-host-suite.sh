#!/bin/bash
# Lane 5: run the r01a-host pin module r_l5_bridge in WSL (the suite is
# Linux-only: three pre-existing pin modules use std::os::unix /
# PermissionsExt, so a Windows build cannot finish).
export PATH="$HOME/.cargo/bin:$PATH"
REPO=/mnt/c/Users/leo1l/Haze/repos/veridian-wt/n5-linuxbridge
cd /
export R01A_HOST_REPO_ROOT="$REPO"
export RUST_MIN_STACK=8388608
exec cargo test --manifest-path "$REPO/kernel/tests/r01a-host/Cargo.toml" r_l5_bridge
