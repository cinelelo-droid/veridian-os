#!/usr/bin/env bash
# Step 10 — Phase 3 fuzz harness runner (G3).
#
# Builds the two libFuzzer targets (dmar_ivrs_fuzz, domain_authority_fuzz)
# against the production DMAR/IVRS parsers + DMA-domain authority and runs
# them with ASan + sancov, bounded by time (>= 1M runs or 300 s each, C-4).
#
# libfuzzer-sys requires real std, so the build is done from a neutral cwd with
# `--config 'unstable.build-std=[]'` to neutralize the worktree-root build-std
# (which targets the freestanding kernel and would otherwise cause a duplicate
# `core` lang item). cargo-fuzz hardcodes its own `--config` and offers no
# build-std override, so we reproduce its exact sancov RUSTFLAGS and invoke the
# built binary directly (same discipline as tools/fuzz-r02bi3ar2.sh).
#
# Usage:
#   tools/fuzz-phase3.sh [target] [max_total_time_s] [artifact_dir]
#     target: dmar_ivrs | domain_authority | all   (default: all)
#     max_total_time_s: seconds per target          (default: 300)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FUZZ="$ROOT/kernel/tests/phase3-fuzz"
TARGET_DIR="$ROOT/target-phase3-fuzz"
OUT="$ROOT/kernel/logs/phase3/fuzz"
mkdir -p "$OUT"

target="${1:-all}"
duration="${2:-300}"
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
  run_one dmar_ivrs_fuzz
  run_one domain_authority_fuzz
else
  run_one "$target"
fi
