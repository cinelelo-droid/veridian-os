#!/bin/bash
# Lane 5 probe: mount the two contract files into a throwaway Linux host
# crate and run their in-file unit tests (the r01a-host suite cannot build
# on Windows — pre-existing std::os::unix pins — so the codec is validated
# here in WSL with the same `#[path]` mounting discipline the suite uses).
set -e
export PATH="$HOME/.cargo/bin:$PATH"
REPO=/mnt/c/Users/leo1l/Haze/repos/veridian-wt/n5-linuxbridge
rm -rf /tmp/l5probe && mkdir -p /tmp/l5probe/src
cat > /tmp/l5probe/Cargo.toml <<'TOML'
[package]
name = "l5probe"
version = "0.1.0"
edition = "2024"
[workspace]
TOML
{
  echo "#[path = \"$REPO/shared/src/vbridge_contract.rs\"]"
  echo "pub mod vbridge_contract;"
  echo "#[path = \"$REPO/shared/src/ldd_app_contract.rs\"]"
  echo "pub mod ldd_app_contract;"
} > /tmp/l5probe/src/lib.rs
cd /tmp/l5probe && cargo test 2>&1 | tail -40
