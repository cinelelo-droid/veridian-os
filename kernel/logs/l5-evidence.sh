#!/bin/bash
# Lane 5 evidence capture — writes kernel/logs/l5-bridge/pins.txt.
# Run through WSL (see kernel/logs/l5-run-r01a-host.sh for the why):
#   MSYS_NO_PATHCONV=1 wsl -d Ubuntu -- bash <repo>/kernel/logs/l5-evidence.sh
export PATH="$HOME/.cargo/bin:$PATH"
SELF_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO="${L5_REPO:-$(cd "$SELF_DIR/../.." && pwd)}"
OUT=$REPO/kernel/logs/l5-bridge
mkdir -p "$OUT"
cd /
export R01A_HOST_REPO_ROOT="$REPO"
export RUST_MIN_STACK=8388608
# Same memory frugality as l5-run-r01a-host.sh (this box is shared by nine
# lanes; without these the cold `rustc --test` dies in LLVM with
# "IO failure on output stream: Cannot allocate memory").
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-1}"
export CARGO_PROFILE_TEST_DEBUG="${CARGO_PROFILE_TEST_DEBUG:-0}"
export CARGO_PROFILE_TEST_INCREMENTAL="${CARGO_PROFILE_TEST_INCREMENTAL:-false}"

{
  echo "# Lane 5 (alpha/l5-linux-bridge) — host test evidence"
  echo "# repo: $REPO"
  echo "# date(utc): $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "# platform: WSL $(uname -sr) — the r01a-host suite is Linux-only here"
  echo "#   (compile-time R01A_HOST_REPO_ROOT + three std::os::unix pins)"
  echo "# rustc: $(rustc --version)"
  # `git` cannot read this worktree from WSL: $REPO/.git holds a Windows
  # path, so every command dies with "not a git repository: <repo>/C:/…".
  # The commit is recorded in the commit message instead.
  echo "# head: $(sed -n 's#^ref: ##p' "$REPO/.git/HEAD" 2>/dev/null || echo '(see commit message)')"
  echo
  echo "## (b) shared/src/run_exit_duty.rs + shared/src/ldd_app_contract.rs"
  echo "## unit tests, in a throwaway crate that mounts only those files"
  echo "## (plus vbridge_contract.rs, so the frozen file's own tests re-run)"
} > "$OUT/pins.txt"
bash "$SELF_DIR/l5-probe.sh" 2>&1 | sed -e 's/\x1b\[[0-9;]*m//g' >> "$OUT/pins.txt"

{
  echo
  echo "## r01a-host pins: r_l5_bridge (PROC family) + r_l5_exit_duty (task b)"
} >> "$OUT/pins.txt"
cargo test --manifest-path "$REPO/kernel/tests/r01a-host/Cargo.toml" --lib r_l5_ 2>&1 \
  | sed -e 's/\x1b\[[0-9;]*m//g' \
  | grep -aE "^(running|test |test result)" >> "$OUT/pins.txt"

{
  echo
  echo "## (c) conformance/parity — INV-SYM checker (host-native crate)"
} >> "$OUT/pins.txt"
( cd / && cargo test --manifest-path "$REPO/conformance/parity/Cargo.toml" ) 2>&1 \
  | sed -e 's/\x1b\[[0-9;]*m//g' \
  | grep -aE "^(running|test |test result)" >> "$OUT/pins.txt"
{
  echo
  echo "## (c) the INV-SYM gate entry point — the same script CI runs"
  echo "## (tools/check-inv-sym-parity.sh: checker tests, then the pairs)"
} >> "$OUT/pins.txt"
bash "$REPO/tools/check-inv-sym-parity.sh" > "$OUT/.gate.raw" 2>&1
gate_rc=$?
bash "$REPO/tools/check-inv-sym-parity.sh" --self-test >> "$OUT/.gate.raw" 2>&1
echo "gate_self_test_exit=$?" >> "$OUT/.gate.raw"
sed -e 's/\x1b\[[0-9;]*m//g' "$OUT/.gate.raw" >> "$OUT/pins.txt"
rm -f "$OUT/.gate.raw"
echo "gate_exit=$gate_rc" >> "$OUT/pins.txt"

{
  echo
  echo "## (c) INV-SYM, observed on this tree: the two shipped BLK-CONF"
  echo "## provider legs compared by the checker"
} >> "$OUT/pins.txt"
( cd "$REPO" && cargo run -q --manifest-path conformance/parity/Cargo.toml -- \
    conformance/blk/expected/loopback-host.txt \
    conformance/blk/expected/native-tcg.txt ) 2>&1 >> "$OUT/pins.txt"
echo "exit=$?" >> "$OUT/pins.txt"

echo "wrote $OUT/pins.txt"
