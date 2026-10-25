#!/usr/bin/env bash
# host-tests.sh — run VeridianOS' complete HOST-side unit-test set with one
# command and print a per-suite summary (passed / failed / ignored).
#
# Usage:
#   tools/host-tests.sh [--list | --setup] [suite ...]
#     --list        print the suite names and exit
#     --setup       install the cross prerequisites for x86_64 suites on a
#                   non-x86_64 Debian/Ubuntu machine (sudo apt + rustup
#                   target add), then exit
#     suite ...     run only the named suites (default: all)
#
# Exit status: 0 only if every selected suite built and all its tests passed
# (SKIP-ENV, BUILD-FAIL and FAIL rows all make it non-zero).
#
# Environment knobs (all optional):
#   HOST_TEST_TARGET_DIR  cargo target dir root (default: <repo>/target-host-tests,
#                         gitignored; one sub-dir per suite)
#   HOST_TEST_LOG_DIR     where raw per-suite logs go (default: <target dir>/logs)
#   HOST_TEST_THREADS     libtest --test-threads (default: 1, matching
#                         tools/validate_phase6.sh — several harnesses mount
#                         kernel statics by #[path] and are not thread-safe)
#   CARGO_BUILD_JOBS      passed through to cargo (default: 1)
#   HOST_TEST_TRIPLE      force one target triple for every suite
#                         ("native" = the machine's own triple). Default: each
#                         suite runs on the native triple, except suites marked
#                         x86_64 below, which mount x86_64-only kernel sources
#                         (core::arch::x86_64, `in("eax")` asm) and only build
#                         for x86_64. On a non-x86_64 machine those are
#                         cross-linked with x86_64-linux-gnu-gcc and run under
#                         qemu-user (qemu-x86_64). Debian setup:
#                           sudo apt install qemu-user gcc-x86-64-linux-gnu libc6-dev-amd64-cross
#                           rustup target add --toolchain <pinned> x86_64-unknown-linux-gnu
#                         On an x86_64 machine everything is native.
#   Doctests are built and run for the cross target too (cargo's
#   doctest-xcompile is on by default in the pinned toolchain), and count
#   toward the totals.
#
# WHY IT RUNS CARGO FROM `/`:
#   cargo discovers .cargo/config.toml by walking up from the *CWD*, not the
#   manifest. The repo root config enables `-Z build-std` (core/alloc from
#   source -> E0152 duplicate `core` when linked with std), init/.cargo sets
#   build.target = x86_64-unknown-none, and
#   kernel/tests/phase5-platform-adapters/.cargo pins x86_64-unknown-linux-gnu
#   (wrong on non-x86 hosts). Running from `/` with --manifest-path keeps all
#   of those out and builds for the native host triple. Because rustup also
#   resolves rust-toolchain.toml from the CWD, the pinned channel is read from
#   rust-toolchain.toml and exported as RUSTUP_TOOLCHAIN.
#   This is the same discipline as tools/validate_phase6.sh (`cd / && cargo
#   test --manifest-path ...`) and init/tests/exec-loader-host/Cargo.toml.
#
# FUZZ CORPUS REPLAY (`*-fuzz-replay` suites): for the libFuzzer harnesses
# under kernel/tests/phase{2,3,4}-fuzz/fuzz, build the fuzz bins with plain
# cargo (libfuzzer-sys compiles libFuzzer itself; needs a C++ compiler, no
# cargo-fuzz, no sanitizer) and replay every committed corpus once
# (`<bin> -runs=0 corpus/<target>`). Each target counts as one test: passed
# when its whole corpus replays without a crash/assertion. This keeps the
# fuzz targets themselves from rotting (phase3's domain_authority target had
# stopped compiling). It is a replay, not a fuzz campaign.
# Since round 3 the phase4 targets (virtio_queue_fuzz, virtio_transport_fuzz,
# virtio_net_rx_fuzz) drive the real kernel/src/virtio code; campaigns for
# them: tools/fuzz-phase4.sh.
#
# `vrd1fs-elf-fuzz` (tools/fuzz) is a plain lib+tests crate: its tests
# replay the committed VRD1FS / ELF corpora and crash reproducers through
# the fuzz-target oracles (no libFuzzer needed); campaigns: tools/fuzz/run.sh.
#
# NOT COVERED (by design): cargo-fuzz campaigns (need cargo-fuzz +
# sanitizers; the replay suites above only re-run the corpora), the
# phase5/r02bi3ar2/vfs `fuzz/` sub-crates, the kernel binary itself (no
# lib target; its logic is host-tested through r01a-host's #[path] mounts),
# and the freestanding user binaries (init, vfs_server, ...), which only
# build for x86_64-unknown-none.
set -uo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
TOOLCHAIN="$(sed -n 's/^channel *= *"\(.*\)"/\1/p' "$REPO/rust-toolchain.toml" | head -n1)"
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-$TOOLCHAIN}"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-1}"
export CARGO_TERM_COLOR=never
export CARGO_INCREMENTAL=0
export RUST_MIN_STACK="${RUST_MIN_STACK:-16777216}"
TDIR="${HOST_TEST_TARGET_DIR:-$REPO/target-host-tests}"
LOGDIR="${HOST_TEST_LOG_DIR:-$TDIR/logs}"
THREADS="${HOST_TEST_THREADS:-1}"
mkdir -p "$LOGDIR"

NATIVE="$(rustc -vV 2>/dev/null | sed -n 's/^host: //p')"
X86=x86_64-unknown-linux-gnu
FORCE="${HOST_TEST_TRIPLE:-}"
[ "$FORCE" = "native" ] && FORCE="$NATIVE"
if [ "$NATIVE" != "$X86" ]; then
  # Only consulted when an x86_64 suite actually runs on a non-x86_64 machine.
  export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="${CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER:-x86_64-linux-gnu-gcc}"
  export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER="${CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER:-qemu-x86_64 -L /usr/x86_64-linux-gnu}"
fi
triple_for() { # $1 = suite arch (any|x86_64)
  if [ -n "$FORCE" ]; then echo "$FORCE"
  elif [ "$1" = "x86_64" ]; then echo "$X86"
  else echo "$NATIVE"; fi
}
check_cross() { # $1 = triple
  [ "$1" = "$NATIVE" ] && return 0
  [ "$1" != "$X86" ] && { echo "host-tests: don't know how to run $1 tests on $NATIVE (run tools/host-tests.sh --setup)"; return 1; }
  command -v x86_64-linux-gnu-gcc >/dev/null || { echo "host-tests: need x86_64-linux-gnu-gcc (gcc-x86-64-linux-gnu) to cross-link $1 (run tools/host-tests.sh --setup)"; return 1; }
  command -v qemu-x86_64 >/dev/null || { echo "host-tests: need qemu-x86_64 (qemu-user) to run $1 tests on $NATIVE (run tools/host-tests.sh --setup)"; return 1; }
}

# name | manifest (repo-relative) | extra cargo args | arch (any|x86_64)
# arch=x86_64: the suite mounts x86_64-only kernel code (r01a-host) or has
# x86_64-gated backends whose tests only exist there (microtensor-core's
# AVX2/x86 backends) — the production target is x86_64 either way.
# Root-workspace members share one target dir ("ws"); standalone harnesses
# (each declares its own [workspace]) get their own.
SUITES=(
  "shared|Cargo.toml|-p veridian-shared"
  "microtensor-core|Cargo.toml|-p microtensor-core|x86_64"
  "microtensor-kv-cache|Cargo.toml|-p microtensor-kv-cache"
  "veridian-vfs-core|Cargo.toml|-p veridian-vfs-proto"
  "r01a-host|kernel/tests/r01a-host/Cargo.toml||x86_64"
  "phase5-component-manifest|kernel/tests/phase5-component-manifest/Cargo.toml|"
  "phase5-gcp-adapter|kernel/tests/phase5-gcp-adapter/Cargo.toml|"
  "phase5-platform-adapters|kernel/tests/phase5-platform-adapters/Cargo.toml|"
  "phase2-fuzz|kernel/tests/phase2-fuzz/Cargo.toml|"
  "phase3-fuzz|kernel/tests/phase3-fuzz/Cargo.toml|"
  "phase4-fuzz|kernel/tests/phase4-fuzz/Cargo.toml|"
  "phase5-fuzz|kernel/tests/phase5-fuzz/Cargo.toml|"
  "phase5-vfs-fuzz|kernel/tests/phase5-vfs-fuzz/Cargo.toml|"
  "r02bi3ar2-fuzz|kernel/tests/r02bi3ar2-fuzz/Cargo.toml|"
  "init-exec-loader-host|init/tests/exec-loader-host/Cargo.toml|"
  "vrd1fs-elf-fuzz|tools/fuzz/Cargo.toml|"
)
# name | cargo-fuzz sub-crate manifest (repo-relative). Always native triple.
FUZZ_SUITES=(
  "phase2-fuzz-replay|kernel/tests/phase2-fuzz/fuzz/Cargo.toml"
  "phase3-fuzz-replay|kernel/tests/phase3-fuzz/fuzz/Cargo.toml"
  "phase4-fuzz-replay|kernel/tests/phase4-fuzz/fuzz/Cargo.toml"
)

# name | command (run from the repo root). Source-pin scripts: no cargo, no
# target triple; they print a libtest-style "test result:" line.
SCRIPT_SUITES=(
  "asm-syscall-clobbers|python3 tools/asm-syscall-clobber-check.py"
)

if [ "${1:-}" = "--setup" ]; then
  set -e
  # cc/c++ are needed by every suite (linker) and by libfuzzer-sys's build
  # script (the *-fuzz-replay suites); the sandbox loses them on restart.
  sudo apt-get install -y build-essential
  if [ "$NATIVE" = "$X86" ]; then echo "host-tests: native x86_64, no cross setup needed"; exit 0; fi
  sudo apt-get install -y qemu-user gcc-x86-64-linux-gnu libc6-dev-amd64-cross
  rustup target add --toolchain "$RUSTUP_TOOLCHAIN" "$X86"
  exit 0
fi
if [ "${1:-}" = "--list" ]; then
  for s in "${SUITES[@]}" "${FUZZ_SUITES[@]}" "${SCRIPT_SUITES[@]}"; do echo "${s%%|*}"; done
  exit 0
fi

want() { # $1 = suite name
  [ "${#SELECT[@]}" -eq 0 ] && return 0
  local x; for x in "${SELECT[@]}"; do [ "$x" = "$1" ] && return 0; done
  return 1
}
SELECT=("$@")

printf 'host-tests: repo=%s toolchain=%s machine=%s forced-triple=%s threads=%s\n' \
  "$REPO" "$RUSTUP_TOOLCHAIN" "$NATIVE" "${FORCE:-none}" "$THREADS"

ROWS=()
TOT_P=0; TOT_F=0; TOT_I=0; BAD=0
for s in "${SUITES[@]}"; do
  IFS='|' read -r name manifest extra arch <<<"$s"
  want "$name" || continue
  TRIPLE="$(triple_for "${arch:-any}")"
  how="native"; [ "$TRIPLE" != "$NATIVE" ] && how="qemu-user"
  if ! check_cross "$TRIPLE"; then
    ROWS+=("$(printf '%-28s %-10s %7s %7s %8s %6s  %s' "$name" "SKIP-ENV" - - - - "$TRIPLE")")
    BAD=$((BAD+1)); continue
  fi
  if [ "$manifest" = "Cargo.toml" ]; then td="$TDIR/ws"; else td="$TDIR/$name"; fi
  td="$td-$TRIPLE"
  log="$LOGDIR/$TRIPLE/$name.log"; mkdir -p "$LOGDIR/$TRIPLE"
  echo "=== $name ($manifest $extra) [$TRIPLE, $how] -> $log"
  # Several standalone harnesses do not commit a Cargo.lock; don't leave the
  # one cargo generates behind as an untracked file.
  lock="$(dirname "$REPO/$manifest")/Cargo.lock"; made_lock=0
  [ -e "$lock" ] || made_lock=1
  start=$(date +%s)
  # shellcheck disable=SC2086
  (cd / && cargo test --manifest-path "$REPO/$manifest" $extra --target "$TRIPLE" --target-dir "$td" \
      --no-fail-fast -- --test-threads="$THREADS") >"$log" 2>&1
  rc=$?
  [ "$made_lock" -eq 1 ] && rm -f "$lock"
  secs=$(( $(date +%s) - start ))
  # Sum every libtest "test result:" line (unit, integration, doc tests).
  read -r p f i nres < <(awk '/^test result:/ {
      for (k=1;k<=NF;k++){ if($(k+1) ~ /^passed;?/) p+=$k; if($(k+1) ~ /^failed;?/) f+=$k; if($(k+1) ~ /^ignored;?/) i+=$k }
      n++ } END { printf "%d %d %d %d\n", p, f, i, n }' "$log")
  status="ok"
  if [ "$rc" -ne 0 ]; then
    if [ "$nres" -eq 0 ] || grep -q '^error: could not compile' "$log"; then
      status="BUILD-FAIL"
    else
      status="FAIL"
    fi
    BAD=$((BAD+1))
  fi
  TOT_P=$((TOT_P+p)); TOT_F=$((TOT_F+f)); TOT_I=$((TOT_I+i))
  ROWS+=("$(printf '%-28s %-10s %7d %7d %8d %6ss  %s (%s)' "$name" "$status" "$p" "$f" "$i" "$secs" "$TRIPLE" "$how")")
  if [ "$f" -gt 0 ]; then
    grep -E '^test .* FAILED$' "$log" | sed 's/^/    /'
  fi
  if [ "$status" = "BUILD-FAIL" ]; then
    grep -m5 -E '^error' "$log" | sed 's/^/    /'
  fi
done

for s in "${FUZZ_SUITES[@]}"; do
  IFS='|' read -r name manifest <<<"$s"
  want "$name" || continue
  fdir="$(dirname "$REPO/$manifest")"
  td="$TDIR/$name-$NATIVE"
  log="$LOGDIR/$NATIVE/$name.log"; mkdir -p "$LOGDIR/$NATIVE"
  echo "=== $name ($manifest) [$NATIVE, corpus replay] -> $log"
  start=$(date +%s)
  (cd / && cargo build --manifest-path "$REPO/$manifest" --target "$NATIVE" --target-dir "$td" --bins) >"$log" 2>&1
  rc=$?
  p=0; f=0
  if [ "$rc" -eq 0 ]; then
    for src in "$fdir"/fuzz_targets/*.rs; do
      t="$(basename "$src" .rs)"; bin="$td/$NATIVE/debug/$t"
      if [ -d "$fdir/corpus/$t" ]; then
        echo "--- replay $t ($(find "$fdir/corpus/$t" -type f | wc -l) inputs)" >>"$log"
        "$bin" -runs=0 "$fdir/corpus/$t" >>"$log" 2>&1
      else
        echo "--- $t: no committed corpus, 1000 generated inputs" >>"$log"
        "$bin" -runs=1000 -seed=1 >>"$log" 2>&1
      fi
      if [ $? -eq 0 ]; then p=$((p+1)); echo "replay $t ... ok" >>"$log"
      else f=$((f+1)); echo "replay $t ... FAILED" >>"$log"; fi
    done
  fi
  secs=$(( $(date +%s) - start ))
  status="ok"
  if [ "$rc" -ne 0 ]; then status="BUILD-FAIL"; BAD=$((BAD+1)); grep -m5 -E '^error' "$log" | sed 's/^/    /'
  elif [ "$f" -gt 0 ]; then status="FAIL"; BAD=$((BAD+1)); grep -E '^replay .* FAILED$' "$log" | sed 's/^/    /'; fi
  TOT_P=$((TOT_P+p)); TOT_F=$((TOT_F+f))
  ROWS+=("$(printf '%-28s %-10s %7d %7d %8d %6ss  %s (%s)' "$name" "$status" "$p" "$f" 0 "$secs" "$NATIVE" "replay")")
done

for s in "${SCRIPT_SUITES[@]}"; do
  IFS='|' read -r name cmd <<<"$s"
  want "$name" || continue
  log="$LOGDIR/script/$name.log"; mkdir -p "$LOGDIR/script"
  echo "=== $name ($cmd) [source pin] -> $log"
  start=$(date +%s)
  # shellcheck disable=SC2086
  (cd "$REPO" && $cmd) >"$log" 2>&1
  rc=$?
  secs=$(( $(date +%s) - start ))
  read -r p f < <(awk '/^test result:/ { for (k=1;k<=NF;k++){ if($(k+1) ~ /^passed;?/) p+=$k; if($(k+1) ~ /^failed;?/) f+=$k } }
      END { printf "%d %d\n", p, f }' "$log")
  status="ok"
  if [ "$rc" -ne 0 ]; then status="FAIL"; BAD=$((BAD+1)); grep -E '^(VIOLATION|KERNEL-PIN)' "$log" | sed 's/^/    /'; fi
  TOT_P=$((TOT_P+p)); TOT_F=$((TOT_F+f))
  ROWS+=("$(printf '%-28s %-10s %7d %7d %8d %6ss  %s' "$name" "$status" "$p" "$f" 0 "$secs" "script")")
done

echo
printf '%-28s %-10s %7s %7s %8s %7s  %s\n' SUITE STATUS PASSED FAILED IGNORED TIME TARGET
for r in "${ROWS[@]}"; do echo "$r"; done
printf '%-28s %-10s %7d %7d %8d\n' TOTAL "$([ $BAD -eq 0 ] && echo ok || echo "$BAD bad")" "$TOT_P" "$TOT_F" "$TOT_I"
[ "$BAD" -eq 0 ]
