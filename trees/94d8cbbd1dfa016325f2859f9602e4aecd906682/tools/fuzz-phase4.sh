#!/usr/bin/env bash
# Step 7 — Phase 4 fuzz harness runner.
#
# Builds the two libFuzzer targets (virtio_queue_fuzz, virtio_transport_fuzz)
# against the production VirtIO queue parser + PCI transport capability walker
# and runs them with ASan + sancov, bounded by time (>= 1M runs or 300 s each).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FUZZ="$ROOT/kernel/tests/phase4-fuzz"
TARGET_DIR="$ROOT/target-phase4-fuzz"
OUT="$ROOT/kernel/logs/phase4/fuzz"
mkdir -p "$OUT"

target="${1:-all}"
duration="${2:-300}"
artifact_dir="${3:-$OUT}"

mkdir -p "$FUZZ/fuzz/corpus/virtio_queue_fuzz" "$FUZZ/fuzz/corpus/virtio_transport_fuzz"

export RUSTFLAGS=" -Cpasses=sancov-module -Cllvm-args=-sanitizer-coverage-level=4 -Cllvm-args=-sanitizer-coverage-inline-8bit-counters -Cllvm-args=-sanitizer-coverage-pc-table -Cllvm-args=-sanitizer-coverage-trace-compares --cfg fuzzing -Cllvm-args=-simplifycfg-branch-fold-threshold=0 -Zsanitizer=address -Cllvm-args=-sanitizer-coverage-stack-depth -Cdebug-assertions -Ccodegen-units=1"
export ASAN_OPTIONS="detect_odr_violation=0"

build_bin() {
  local name="$1"
  local bin="$TARGET_DIR/x86_64-unknown-linux-gnu/release/$name"
  if [[ ! -x "$bin" ]]; then
    echo "== building $name ==" >&2
    ( cd /tmp && CARGO_TARGET_DIR="$TARGET_DIR" cargo build \
        --manifest-path "$FUZZ/fuzz/Cargo.toml" --target x86_64-unknown-linux-gnu --release \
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
  run_one virtio_queue_fuzz
  run_one virtio_transport_fuzz
else
  run_one "$target"
fi
