#!/usr/bin/env bash
# Rebuild r01a-host into a second target dir while the full-suite run
# still holds the first binary open (Windows cannot replace a running
# image).
set -uo pipefail
LOCK=/c/Users/leo1l/Haze/repos/veridian-wt/.lck-build
WT=/c/Users/leo1l/Haze/repos/veridian-wt/n3-proc
MANIFEST=$WT/kernel/tests/r01a-host/Cargo.toml
OUT=$WT/kernel/logs/lane3/r01a-host-windows-build2.log
n=0
while ! mkdir "$LOCK" 2>/dev/null; do
  n=$((n+1)); if [ $((n % 3)) -eq 0 ]; then sleep 5; else sleep 1; fi
done
trap 'rmdir "$LOCK" 2>/dev/null' EXIT
: > "$OUT"
# Compile-time `env!("R01A_HOST_REPO_ROOT")` sites (7 modules) bake
# this value into the binary, and native tools must be able to use it:
# a Windows-form path, not MSYS /c/....
export R01A_HOST_REPO_ROOT="$(cygpath -m "$WT")"
cd /tmp || exit 3
CARGO_TARGET_DIR=/tmp/r01a-win-target2 cargo test --offline --no-run \
  --manifest-path "$MANIFEST" --lib >> "$OUT" 2>&1
echo "=== build2 rc=$? ===" >> "$OUT"
echo ALL-DONE >> "$OUT"
