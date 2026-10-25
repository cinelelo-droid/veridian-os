#!/usr/bin/env bash
# tools/fuzz/run.sh — coverage-guided fuzzing of the untrusted-input
# parsers: VRD1FS (BlockVfsTransport + virtio-blk d1_lookup) and the ELF
# loaders (kernel/src/loader/elf.rs differential vs init/src/elfplan.rs).
#
# Usage:
#   tools/fuzz/run.sh [all|kernel_elf|vrd1fs|d1_lookup] [seconds] [artifact_dir]
#   tools/fuzz/run.sh replay            # corpus + regressions, no fuzzing
#   tools/fuzz/run.sh vfuzz <target> [iterations] [seed]
#                                       # deterministic no-coverage fallback
#   tools/fuzz/run.sh merge <target> <new_corpus_dir>
#                                       # minimise new inputs into corpus/
#
# libFuzzer + ASan + sancov, the cargo-fuzz RUSTFLAGS (same discipline as
# tools/fuzz-phase4.sh: built from a neutral cwd with build-std disabled,
# for the host triple — x86_64 or aarch64). One fuzzing process at a time
# (-workers/-jobs are never set). New coverage goes to a scratch corpus in
# $VFZ_WORK (default /tmp/vfz-work); the committed corpus is read-only
# input — use `merge` to fold findings back in minimised.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
FZ="$ROOT/tools/fuzz"
TARGET_DIR="${VFZ_TARGET_DIR:-$ROOT/target-vrd1fs-elf-fuzz}"
WORK="${VFZ_WORK:-/tmp/vfz-work}"
export PATH="$HOME/.cargo/bin:$PATH"
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-$(sed -n 's/^channel *= *"\(.*\)"/\1/p' "$ROOT/rust-toolchain.toml")}"
TRIPLE="$(rustc -vV | sed -n 's/^host: //p')"
TARGETS=(kernel_elf vrd1fs d1_lookup)

mode="${1:-all}"

host_build() {
  ( cd / && CARGO_TARGET_DIR="$TARGET_DIR/host" cargo build -q --release \
      --manifest-path "$FZ/Cargo.toml" --bin vfuzz )
  echo "$TARGET_DIR/host/release/vfuzz"
}

case "$mode" in
  replay)
    ( cd / && CARGO_TARGET_DIR="$TARGET_DIR/host" cargo test -q --release \
        --manifest-path "$FZ/Cargo.toml" )
    exit $?
    ;;
  vfuzz)
    bin="$(host_build)"
    mkdir -p "$WORK"; cd "$WORK"
    exec "$bin" "$2" "$FZ/corpus/$2" "${3:-200000}" "${4:-1}"
    ;;
esac

export RUSTFLAGS=" -Cpasses=sancov-module -Cllvm-args=-sanitizer-coverage-level=4 -Cllvm-args=-sanitizer-coverage-inline-8bit-counters -Cllvm-args=-sanitizer-coverage-pc-table -Cllvm-args=-sanitizer-coverage-trace-compares --cfg fuzzing -Cllvm-args=-simplifycfg-branch-fold-threshold=0 -Zsanitizer=address -Cllvm-args=-sanitizer-coverage-stack-depth -Cdebug-assertions -Coverflow-checks -Ccodegen-units=1"
export ASAN_OPTIONS="detect_odr_violation=0:detect_leaks=0"

build_bin() {
  ( cd /tmp && CARGO_TARGET_DIR="$TARGET_DIR/libfuzzer" cargo build -q \
      --manifest-path "$FZ/fuzz/Cargo.toml" --target "$TRIPLE" --release \
      --config 'unstable.build-std=[]' --config 'profile.release.debug="line-tables-only"' \
      --bin "$1" >&2 )
  echo "$TARGET_DIR/libfuzzer/$TRIPLE/release/$1"
}

# Per-target input bound: an ELF image up to 16 KiB, a VRD1FS script up
# to 4 KiB (512-byte superblock + ops), a superblock + name.
max_len() { case "$1" in kernel_elf) echo 16384;; vrd1fs) echo 4096;; *) echo 640;; esac; }

if [[ "$mode" == "merge" ]]; then
  bin="$(build_bin "$2")"
  "$bin" -merge=1 "$FZ/corpus/$2" "$3"
  exit 0
fi

duration="${2:-1800}"
artifact_dir="${3:-$WORK/artifacts}"
mkdir -p "$artifact_dir"

run_one() {
  local name="$1" bin
  bin="$(build_bin "$name")"
  mkdir -p "$WORK/corpus-$name"
  echo "== fuzz $name (max ${duration}s, 1 process) =="
  "$bin" "$WORK/corpus-$name" "$FZ/corpus/$name" \
    -max_total_time="$duration" -max_len="$(max_len "$name")" -timeout=10 \
    -rss_limit_mb=2048 -artifact_prefix="$artifact_dir/$name-" -print_final_stats=1
}

if [[ "$mode" == "all" ]]; then
  for t in "${TARGETS[@]}"; do run_one "$t"; done
else
  run_one "$mode"
fi
