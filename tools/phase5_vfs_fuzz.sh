#!/usr/bin/env bash
# phase5_vfs_fuzz.sh — Fuzz harness for path/mount/fd_table.
# Builds 3 libFuzzer targets and runs each for >=1M runs OR 300s.
# Stop-on-red: any crash => abort, report, stop.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FUZZ="$ROOT/kernel/tests/phase5-vfs-fuzz"
TARGET_DIR="/home/leo1l/phase5-vfs-fuzz-build"
OUT="$ROOT/kernel/logs/phase5/vfs/step4/fuzz"
mkdir -p "$OUT" "$FUZZ/fuzz/corpus/path_fuzz" "$FUZZ/fuzz/corpus/mount_fuzz" "$FUZZ/fuzz/corpus/fd_table_fuzz"

export PATH="/home/leo1l/.cargo/bin:/usr/bin:/bin:$PATH"
export RUSTFLAGS=" -Cpasses=sancov-module -Cllvm-args=-sanitizer-coverage-level=4 -Cllvm-args=-sanitizer-coverage-inline-8bit-counters -Cllvm-args=-sanitizer-coverage-pc-table -Cllvm-args=-sanitizer-coverage-trace-compares --cfg fuzzing -Cllvm-args=-simplifycfg-branch-fold-threshold=0 -Zsanitizer=address -Cllvm-args=-sanitizer-coverage-stack-depth -Cdebug-assertions -Ccodegen-units=1"
export ASAN_OPTIONS="detect_odr_violation=0"

duration="${1:-300}"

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
    -max_total_time="$duration" -artifact_prefix="$OUT/" -print_final_stats=1 \
    2>&1 | tee "$OUT/$name.txt"
  local rc=${PIPESTATUS[0]}
  if [ "$rc" -ne 0 ]; then
    echo "RED: fuzz $name crashed (rc=$rc) — STOP-ON-RED" | tee -a "$OUT/RESULT.txt"
    exit 1
  fi
  echo "GREEN: fuzz $name 0 crashes (rc=$rc)" | tee -a "$OUT/RESULT.txt"
}

run_one path_fuzz
run_one mount_fuzz
run_one fd_table_fuzz

echo "fuzz-total-green=3/3 0 crashes" | tee -a "$OUT/RESULT.txt"
( cd "$OUT" && sha256sum *.txt > MANIFEST.sha256 )
echo "Fuzz complete: 3/3 green, MANIFEST.sha256 generated."
