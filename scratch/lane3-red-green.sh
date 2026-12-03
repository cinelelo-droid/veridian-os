#!/usr/bin/env bash
# Armed-pin demonstration: the ipc_copyout clobber pin is RED at the
# pre-fix shape and GREEN at the fixed one.
set -uo pipefail
LOCK=/c/Users/leo1l/Haze/repos/veridian-wt/.lck-build
WT=/c/Users/leo1l/Haze/repos/veridian-wt/n3-proc
OUT=$WT/kernel/logs/lane3/l3-pin-red-green.log
MANIFEST=$WT/kernel/tests/l3-lifecycle-host/Cargo.toml
SRC=ipc_copyout/src/main.rs

n=0
while ! mkdir "$LOCK" 2>/dev/null; do
  n=$((n+1)); if [ $((n % 3)) -eq 0 ]; then sleep 5; else sleep 1; fi
done
restore() { cd "$WT" && git checkout -- "$SRC" 2>/dev/null; rmdir "$LOCK" 2>/dev/null; }
trap restore EXIT

: > "$OUT"
cd /tmp || exit 3

# --- RED: the pre-aeb16f170 shape -----------------------------------
cd "$WT" || exit 3
python - "$SRC" <<'PY'
import sys
p=sys.argv[1]
s=open(p,encoding='utf-8').read()
s=s.replace('inout("rdi") ep => _,','in("rdi") ep,')
s=s.replace('inout("rsi") word0 => _,','in("rsi") word0,')
open(p,'w',encoding='utf-8').write(s)
PY
grep -n 'in("rdi") ep\|in("rsi") word0' "$SRC" >> "$OUT"
cd /tmp || exit 3
echo "=== RED run (pre-fix shape) ===" >> "$OUT"
CARGO_TARGET_DIR=/tmp/l3-host-target cargo test --offline --manifest-path "$MANIFEST" \
  -- --test-threads=1 l3_ipc_call_wrappers >> "$OUT" 2>&1
echo "=== RED rc=$? ===" >> "$OUT"

# --- GREEN: restore the committed fix -------------------------------
cd "$WT" || exit 3
git checkout -- "$SRC"
cd /tmp || exit 3
echo "=== GREEN run (committed fix) ===" >> "$OUT"
CARGO_TARGET_DIR=/tmp/l3-host-target cargo test --offline --manifest-path "$MANIFEST" \
  -- --test-threads=1 l3_ipc_call_wrappers >> "$OUT" 2>&1
echo "=== GREEN rc=$? ===" >> "$OUT"
echo "ALL-DONE" >> "$OUT"
