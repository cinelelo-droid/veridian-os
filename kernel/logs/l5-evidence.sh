#!/bin/bash
# Lane 5 evidence: capture the pin run and the standalone codec probe
# into kernel/logs/l5-bridge/ (a .txt so the repo's *.log ignore does not
# swallow it).
export PATH="$HOME/.cargo/bin:$PATH"
REPO=/mnt/c/Users/leo1l/Haze/repos/veridian-wt/n5-linuxbridge
OUT=$REPO/kernel/logs/l5-bridge
mkdir -p "$OUT"
cd /
export R01A_HOST_REPO_ROOT="$REPO"
export RUST_MIN_STACK=8388608
{
  echo "# Lane 5 (alpha/l5-linux-bridge) — host test evidence"
  echo "# tree: $REPO"
  echo "# date(utc): $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "# platform: WSL $(uname -sr) (the r01a-host suite is Linux-only:"
  echo "#   three pre-existing pin modules use std::os::unix)"
  echo "# rustc: $(rustc --version)"
  echo
  echo "## shared/src/ldd_app_contract.rs unit tests (probe crate mounting"
  echo "## only vbridge_contract.rs + ldd_app_contract.rs)"
} > "$OUT/pins.txt"
bash "$REPO/kernel/logs/l5-probe.sh" 2>&1 \
  | sed -e 's/\x1b\[[0-9;]*m//g' >> "$OUT/pins.txt"
{
  echo
  echo "## r01a-host pins: r_l5_bridge (17)"
} >> "$OUT/pins.txt"
cargo test --manifest-path "$REPO/kernel/tests/r01a-host/Cargo.toml" --lib r_l5_bridge 2>&1 \
  | sed -e 's/\x1b\[[0-9;]*m//g' \
  | grep -aE "^(running|test |test result)" >> "$OUT/pins.txt"
echo "wrote $OUT/pins.txt"
