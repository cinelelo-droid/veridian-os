#!/usr/bin/env bash
# Step 7 — Phase 4 fuzz harness runner.
#
# Builds the three libFuzzer targets and runs them with ASan + sancov
# (+ debug-assertions, overflow-checks), bounded by time (default 300 s each):
#   virtio_queue_fuzz      real split-queue parse/acquire/complete
#                          (kernel/src/virtio/queue/*)
#   virtio_transport_fuzz  real PCI cap parse + MSI-X policy + SETUP_QUEUE /
#                          NOTIFY gates (virtio/{transport,msix,queue_gate}.rs)
#   virtio_net_rx_fuzz     real virtio-net rx parsers (virtio/net.rs)
# Until round 3 (2026-10-24) the first two targets fuzzed private struct
# copies, not kernel code; see docs/hark-host-test-baseline.md.
# Builds for the host triple (x86_64 or aarch64). Usage:
#   tools/fuzz-phase4.sh [all|<target>] [seconds] [artifact_dir]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FUZZ="$ROOT/kernel/tests/phase4-fuzz"
TARGET_DIR="$ROOT/target-phase4-fuzz"
OUT="$ROOT/kernel/logs/phase4/fuzz"
mkdir -p "$OUT"

target="${1:-all}"
duration="${2:-300}"
artifact_dir="${3:-$OUT}"

TARGETS=(virtio_queue_fuzz virtio_transport_fuzz virtio_net_rx_fuzz)
for t in "${TARGETS[@]}"; do mkdir -p "$FUZZ/fuzz/corpus/$t"; done
# cargo runs from /tmp (keeps the repo .cargo/config build-std out), so the
# pinned toolchain has to be named explicitly.
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-$(sed -n 's/^channel *= *"\(.*\)"/\1/p' "$ROOT/rust-toolchain.toml")}"
TRIPLE="$(rustc -vV | sed -n 's/^host: //p')"

export RUSTFLAGS=" -Cpasses=sancov-module -Cllvm-args=-sanitizer-coverage-level=4 -Cllvm-args=-sanitizer-coverage-inline-8bit-counters -Cllvm-args=-sanitizer-coverage-pc-table -Cllvm-args=-sanitizer-coverage-trace-compares --cfg fuzzing -Cllvm-args=-simplifycfg-branch-fold-threshold=0 -Zsanitizer=address -Cllvm-args=-sanitizer-coverage-stack-depth -Cdebug-assertions -Coverflow-checks -Ccodegen-units=1"
export ASAN_OPTIONS="detect_odr_violation=0:detect_leaks=0"

build_bin() {
  local name="$1"
  local bin="$TARGET_DIR/$TRIPLE/release/$name"
  if [[ ! -x "$bin" ]]; then
    echo "== building $name ==" >&2
    ( cd /tmp && CARGO_TARGET_DIR="$TARGET_DIR" cargo build \
        --manifest-path "$FUZZ/fuzz/Cargo.toml" --target "$TRIPLE" --release \
        --config 'unstable.build-std=[]' --config 'profile.release.debug="line-tables-only"' \
        --bin "$name" >/dev/null )
  fi
  echo "$bin"
}

run_one() {
  local name="$1"
  local bin
  bin="$(build_bin "$name")"
  echo "== fuzz $name (max ${duration}s) =="
  "$bin" "$FUZZ/fuzz/corpus/$name" \
    -max_total_time="$duration" -artifact_prefix="$artifact_dir/" -print_final_stats=1
}

if [[ "$target" == "all" ]]; then
  for t in "${TARGETS[@]}"; do run_one "$t"; done
else
  run_one "$target"
fi
