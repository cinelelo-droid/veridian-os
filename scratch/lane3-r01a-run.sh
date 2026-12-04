#!/usr/bin/env bash
# Execute the already-built r01a-host test binary (no cargo => no build
# lock; pure CPU). One thread per process, the documented recipe.
set -uo pipefail
WT=/c/Users/leo1l/Haze/repos/veridian-wt/n3-proc
OUT=${OUT:-$WT/kernel/logs/lane3/r01a-host-windows-run.log}
BIN=${1:-}
[ -n "$BIN" ] || BIN=${BIN:-$(ls -t /tmp/r01a-win-target2/debug/deps/r01a_host_invariants-*.exe /tmp/r01a-win-target/debug/deps/r01a_host_invariants-*.exe 2>/dev/null | head -1)}
THREADS=${THREADS:-4}
: > "$OUT"
export RUST_MIN_STACK=16777216
# Native binaries (Rust tests spawning `git`, python generators)
# need a Windows-form root; an MSYS /c/... path is not a repo to them.
export R01A_HOST_REPO_ROOT="$(cygpath -m "$WT")"
export PYTHONUTF8=1
cd /tmp || exit 3
"$BIN" --test-threads="$THREADS" --nocapture >> "$OUT" 2>&1
rc=$?
{
  echo "=== run rc=$rc ==="
  echo "=== tally ==="
  grep -c '^test .* \.\.\. ok$' "$OUT" | sed 's/^/passed=/'
  { grep -c '^FAILED$' "$OUT"; grep -c '^test .* \.\.\. FAILED$' "$OUT"; } | awk '{s+=$1} END {print "failed="s}'
  grep -c '\[R01A-HOST-SKIP\]' "$OUT" | sed 's/^/skipped=/'
  echo "=== libtest summary ==="
  grep '^test result:' "$OUT" | tail -1; echo "threads=$THREADS"
  echo "=== failure modules ==="
  grep '^thread .*panicked at src' "$OUT" | sed 's|.*panicked at src\||' | cut -d: -f1 | sort | uniq -c | sort -rn | head -40
} >> "$OUT"
echo ALL-DONE >> "$OUT"
