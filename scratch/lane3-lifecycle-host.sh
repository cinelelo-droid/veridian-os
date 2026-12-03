#!/usr/bin/env bash
set -uo pipefail
LOCK=/c/Users/leo1l/Haze/repos/veridian-wt/.lck-build
WT=/c/Users/leo1l/Haze/repos/veridian-wt/n3-proc
OUT=$WT/kernel/logs/lane3/l3-host-tests.log
MANIFEST=$WT/kernel/tests/l3-lifecycle-host/Cargo.toml
n=0
while ! mkdir "$LOCK" 2>/dev/null; do
  n=$((n+1))
  if [ $((n % 3)) -eq 0 ]; then sleep 5; else sleep 1; fi
done
trap 'rmdir "$LOCK" 2>/dev/null' EXIT
: > "$OUT"
cd /tmp || exit 3
echo "=== l3-lifecycle-host: cargo test ===" >> "$OUT"
CARGO_TARGET_DIR=/tmp/l3-host-target cargo test --offline --manifest-path "$MANIFEST" -- --test-threads=1 >> "$OUT" 2>&1
echo "=== rc=$? ===" >> "$OUT"
echo "ALL-DONE" >> "$OUT"
