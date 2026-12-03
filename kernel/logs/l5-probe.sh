#!/bin/bash
# Lane 5 probe: mount the two contract files into a throwaway Linux host
# crate and run their in-file unit tests (the r01a-host suite cannot build
# on Windows — pre-existing std::os::unix pins — so the codec is validated
# here in WSL with the same `#[path]` mounting discipline the suite uses).
set -e
export PATH="$HOME/.cargo/bin:$PATH"
SELF_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO="${L5_REPO:-$(cd "$SELF_DIR/../.." && pwd)}"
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
  echo "#[path = \"$REPO/shared/src/slot_layout.rs\"]"
  echo "pub mod slot_layout;"
  echo "#[path = \"$REPO/shared/src/syscall_abi.rs\"]"
  echo "pub mod syscall_abi;"
  echo "#[path = \"$REPO/shared/src/run_exit_duty.rs\"]"
  echo "pub mod run_exit_duty;"
} > /tmp/l5probe/src/lib.rs
cd /tmp/l5probe && cargo test 2>&1 | tail -40
