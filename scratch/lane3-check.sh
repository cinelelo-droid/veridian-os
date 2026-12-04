#!/usr/bin/env bash
set -uo pipefail
LOCK=/c/Users/leo1l/Haze/repos/veridian-wt/.lck-build
WT=/c/Users/leo1l/Haze/repos/veridian-wt/n3-proc
OUT=$WT/kernel/logs/lane3/l3-ipc-copyout-check.log
n=0
while ! mkdir "$LOCK" 2>/dev/null; do
  n=$((n+1)); if [ $((n % 3)) -eq 0 ]; then sleep 5; else sleep 1; fi
done
trap 'rmdir "$LOCK" 2>/dev/null' EXIT
: > "$OUT"
cd "$WT" || exit 3
echo "=== cargo check -p ipc_copyout --target x86_64-unknown-none ===" >> "$OUT"
cargo check -p ipc_copyout --target x86_64-unknown-none >> "$OUT" 2>&1
echo "=== rc=$? ===" >> "$OUT"
echo ALL-DONE >> "$OUT"
