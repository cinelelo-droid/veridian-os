#!/bin/bash
# Lane 5: run one pin module by name (cheap after the first build).
export PATH="$HOME/.cargo/bin:$PATH"
REPO=/mnt/c/Users/leo1l/Haze/repos/veridian-wt/n5-linuxbridge
cd /
export R01A_HOST_REPO_ROOT="$REPO"
export RUST_MIN_STACK=8388608
exec cargo test --manifest-path "$REPO/kernel/tests/r01a-host/Cargo.toml" --lib "$1"
