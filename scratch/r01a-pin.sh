#!/usr/bin/env bash
# Run one r01a-host pin (or module filter) on this host, no rebuild and
# no build lock: the test binary is executed directly.
#
#   bash scratch/r01a-pin.sh r_bootcheck_iomem_gate
#   bash scratch/r01a-pin.sh row33_ipc_call
#   bash scratch/r01a-pin.sh r_sec_regress1 --nocapture
#
# Build it first (once, under the shared build mutex):
#   bash scratch/lane3-r01a.sh build
set -uo pipefail
WT=/c/Users/leo1l/Haze/repos/veridian-wt/n3-proc
FILTER=${1:?usage: r01a-pin.sh <libtest-filter> [libtest args...]}
shift || true
BIN=$(ls -t /tmp/r01a-win-target3/debug/deps/r01a_host_invariants-*.exe \
           /tmp/r01a-win-target2/debug/deps/r01a_host_invariants-*.exe \
           /tmp/r01a-win-target/debug/deps/r01a_host_invariants-*.exe 2>/dev/null | head -1)
if [ -z "$BIN" ]; then
  echo "no test binary — run: bash scratch/lane3-r01a.sh build" >&2
  exit 3
fi
export RUST_MIN_STACK=16777216
export R01A_HOST_REPO_ROOT="$(cygpath -m "$WT")"
export PYTHONUTF8=1
cd /tmp || exit 3
"$BIN" --test-threads=1 "$FILTER" "$@"
