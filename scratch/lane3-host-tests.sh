#!/usr/bin/env bash
# Lane 3 host-test baseline — corrected invocation.
#
# The repo's .cargo/config.toml sets `[unstable] build-std` for the
# freestanding kernel workspace. Cargo discovers config from the CWD
# ancestry, so a host `cargo test` started INSIDE the worktree tries to
# build std from source and dies with "duplicate lang item in crate
# `core`. The documented invocation therefore starts outside the tree
# (/tmp) and names the manifest path explicitly
# (docs/validation/2026-11-05-pr907-autofix.md).
set -uo pipefail
LOCK=/c/Users/leo1l/Haze/repos/veridian-wt/.lck-build
WT=/c/Users/leo1l/Haze/repos/veridian-wt/n3-proc
OUT=$WT/scratch/lane3-host-tests.log
HOST_MANIFEST=$WT/kernel/tests/r01a-host/Cargo.toml

n=0
while ! mkdir "$LOCK" 2>/dev/null; do
  n=$((n+1))
  if [ $((n % 3)) -eq 0 ]; then sleep 5; else sleep 1; fi
done
trap 'rmdir "$LOCK" 2>/dev/null' EXIT

: > "$OUT"
export RUST_MIN_STACK=16777216
export R01A_HOST_REPO_ROOT="$WT"
export CARGO_TARGET_DIR="$WT/scratch/host-target"
cd /tmp || exit 1

run_filter() {
  local label="$1" filter="$2"
  echo "=== $label (filter: $filter) ===" >> "$OUT"
  cargo test --offline --lib --manifest-path "$HOST_MANIFEST" \
      -- --test-threads=1 "$filter" 2>&1 | grep -E "^test result:|^running |^error|^failures:|^test .* FAILED" >> "$OUT"
}

# Lifecycle-targeted modules first.
for f in u5_spawn u_rev track_u8 u_corr2 r_pm_wait u7_demos; do
  run_filter "$f" "$f"
done
# The pm door / pm-internals audits + the SYS_CALL wrapper pins.
for f in r_audit_door1 r_audit_door2 r_audit_pmint r40_3; do
  run_filter "$f" "$f"
done

echo "ALL-DONE" >> "$OUT"
