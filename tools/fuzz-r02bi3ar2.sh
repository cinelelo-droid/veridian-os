#!/usr/bin/env bash
# Step 12 — R2 packed-word classifier fuzz harness runner.
#
# Builds the two libFuzzer targets (word_classifier, op_sequence) against the
# production `bootstrap_slot.rs` classifiers and runs them with ASan + sancov.
#
# libfuzzer-sys requires real std, so the build is done from a neutral cwd with
# `--config 'unstable.build-std=[]'` to neutralize the worktree-root build-std
# (which targets the freestanding kernel and would otherwise cause a duplicate
# `core` lang item). cargo-fuzz hardcodes its own `--config` and offers no
# build-std override, so we reproduce its exact sancov RUSTFLAGS and invoke the
# built binary directly.
#
# Usage:
#   tools/fuzz-r02bi3ar2.sh [target] [max_total_time_s] [artifact_dir]
#     target: word_classifier | op_sequence | madt_normalize | all   (default: all)
#   `all` runs the two original R2 targets (word_classifier, op_sequence) and
#   does NOT include madt_normalize (added for the Phase 1 closure bundle;
#   its artifacts go to the closure dir, keeping the sealed R2 evidence paths
#   untouched).
#     max_total_time_s: seconds per target run         (default: 600)
#     artifact_dir: where crashes/timeouts are written (default: fuzz/ dir)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FUZZ="$ROOT/kernel/tests/r02bi3ar2-fuzz"
TARGET_DIR="$ROOT/target-r2-fuzz"
OUT="$ROOT/kernel/logs/r02bi3ar2/fuzz"
mkdir -p "$OUT"

target="${1:-all}"
duration="${2:-600}"
artifact_dir="${3:-$OUT}"

export RUSTFLAGS=" -Cpasses=sancov-module -Cllvm-args=-sanitizer-coverage-level=4 -Cllvm-args=-sanitizer-coverage-inline-8bit-counters -Cllvm-args=-sanitizer-coverage-pc-table -Cllvm-args=-sanitizer-coverage-trace-compares --cfg fuzzing -Cllvm-args=-simplifycfg-branch-fold-threshold=0 -Zsanitizer=address -Cllvm-args=-sanitizer-coverage-stack-depth -Cdebug-assertions -Ccodegen-units=1"
export ASAN_OPTIONS="detect_odr_violation=0"

build_bin() {
  local name="$1"
  local bin="$TARGET_DIR/x86_64-unknown-linux-gnu/release/$name"
  if [[ ! -x "$bin" ]]; then
    echo "== building $name =="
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
  run_one word_classifier
  run_one op_sequence
else
  run_one "$target"
fi