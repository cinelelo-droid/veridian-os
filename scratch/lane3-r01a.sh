#!/usr/bin/env bash
# r01a-host on Windows/MSVC — build (--no-run) or run the full suite.
# Invoked from /tmp so the repo's .cargo/config.toml build-std is not
# inherited; CARGO_TARGET_DIR stays outside the worktree.
set -uo pipefail
MODE=${1:-run}
LOCK=/c/Users/leo1l/Haze/repos/veridian-wt/.lck-build
WT=/c/Users/leo1l/Haze/repos/veridian-wt/n3-proc
MANIFEST=$WT/kernel/tests/r01a-host/Cargo.toml
OUT=${OUT:-$WT/kernel/logs/lane3/r01a-host-windows-$MODE.log}

n=0
while ! mkdir "$LOCK" 2>/dev/null; do
  n=$((n+1)); if [ $((n % 3)) -eq 0 ]; then sleep 5; else sleep 1; fi
done
trap 'rmdir "$LOCK" 2>/dev/null' EXIT

: > "$OUT"
export RUST_MIN_STACK=16777216
# Compile-time `env!("R01A_HOST_REPO_ROOT")` sites (7 modules) bake
# this value into the binary, and native tools must be able to use it:
# a Windows-form path, not MSYS /c/....
export R01A_HOST_REPO_ROOT="$(cygpath -m "$WT")"
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-/tmp/r01a-win-target}
cd /tmp || exit 3

if [ "$MODE" = build ]; then
  cargo test --offline --no-run --manifest-path "$MANIFEST" --lib >> "$OUT" 2>&1
  echo "=== build rc=$? ===" >> "$OUT"
else
  cargo test --offline --manifest-path "$MANIFEST" --lib -- \
      --test-threads=1 --nocapture >> "$OUT" 2>&1
  rc=$?
  {
    echo "=== run rc=$rc ==="
    echo "=== tally ==="
    grep -c '^test .* \.\.\. ok$' "$OUT" | sed 's/^/passed=/'
    grep -c '^test .* \.\.\. FAILED$' "$OUT" | sed 's/^/failed=/'
    grep -c '^\[R01A-HOST-SKIP\]' "$OUT" | sed 's/^/skipped=/'
  } >> "$OUT"
fi
echo ALL-DONE >> "$OUT"
