#!/usr/bin/env bash
# check-all.sh -- the one local command a reviewer runs before trusting a
# branch: the host invariant suite (INV-SYM pins included), every standalone
# host suite, and the manifest-feature compile gate. Offline by default.
#
# STAGES
#   1 host-suite        kernel/tests/r01a-host --lib. The kernel-side
#                       invariants, including the S6 INV-SYM pins (a mock BAR
#                       reaches register_device only as a broker-issued
#                       MMIOGrant): kernel/tests/r01a-host/src/virtio_tests/handoff.rs
#   2 crate suites      the standalone host-testable crates, each from a
#                       neutral cwd (the repo-root build-std setup breaks
#                       in-tree host builds with E0152)
#   3 manifest-features tools/check-manifest-features.sh -- every manifest
#                       member + kernel + init + bootloader, in the
#                       configuration the TCG image build uses
#   4 abi-freeze        OPTIONAL (--with-abi-freeze): tools/check-abi-freeze.sh
#                       needs full git history and a replay base, so it is
#                       not part of the default gate; CI runs it separately
#                       (.github/workflows/abi-freeze.yml)
#
# USAGE
#   tools/check-all.sh [--online] [--skip-host-suite] [--with-abi-freeze]
#                      [--toolchain CHANNEL] [--keep-going]
#
#   --online            allow the network (default: --offline)
#   --skip-host-suite   skip stage 1 (fast edit loop; NOT a review gate)
#   --require-host-suite  fail if stage 1 cannot run here (r01a-host needs
#                       std::os::unix; on Windows it auto-skips with a note)
#   --keep-going        run every stage even after a failure (default: stop)
#
# EXIT
#   0 every stage passed; 1 a stage failed; 2 usage/setup error
set -u

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
log_dir="$project_root/target/gate"
mkdir -p "$log_dir"

offline=1
skip_host=0
require_host=0
with_abi=0
keep_going=0
toolchain=""

die() { printf '[ERROR] %s\n' "$*" >&2; exit 2; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        --online) offline=0; shift ;;
        --offline) offline=1; shift ;;
        --skip-host-suite) skip_host=1; shift ;;
        --require-host-suite) require_host=1; shift ;;
        --with-abi-freeze) with_abi=1; shift ;;
        --keep-going) keep_going=1; shift ;;
        --toolchain) toolchain="${2:?}"; shift 2 ;;
        -h|--help) sed -n '2,36p' "$0"; exit 0 ;;
        *) die "unknown argument: $1" ;;
    esac
done

if [[ -z "$toolchain" && -f "$project_root/rust-toolchain.toml" ]]; then
    toolchain="$(sed -n 's/^channel *= *"\(.*\)".*/\1/p' "$project_root/rust-toolchain.toml" | head -1)"
fi
cargo_cmd=(cargo)
[[ -n "$toolchain" ]] && cargo_cmd=("${CARGO:-cargo}" "+$toolchain")
printf '[GATE] toolchain: %s\n' "${toolchain:-<default>}"

cargo_flags=()
[[ "$offline" -eq 1 ]] && cargo_flags+=(--offline)

# A neutral cwd: the repo-root .cargo/config.toml owns build-std for the
# freestanding targets, and it leaks into host builds (E0152).
neutral="$(mktemp -d "${TMPDIR:-/tmp}/veridian-gate.XXXXXX")" || die "mktemp failed"
trap 'rmdir "$neutral" 2>/dev/null' EXIT

summary=()
failures=()

run_stage() {  # <label> <log> <workdir> <cmd...>
    local label="$1" log="$2" workdir="$3"
    shift 3
    printf '\n[GATE] %s\n' "$label"
    if ( cd "$workdir" && "$@" ) >"$log" 2>&1; then
        local tally
        tally="$(awk -F'[ ;]' '/^test result:/ {p += $4; f += $6; n++}             END {if (n) printf "%d passed, %d failed across %d test target(s)", p, f, n}' "$log")"
        summary+=("ok   $label${tally:+  ($tally)}")
        return 0
    fi
    summary+=("FAIL $label  (log: $log)")
    failures+=("$label|$log")
    return 1
}

stage_crate() {  # <crate dir relative to root>
    local rel="$1" label
    label="crate $rel"
    [[ -f "$project_root/$rel/Cargo.toml" ]] || { summary+=("skip $label (absent)"); return 0; }
    run_stage "$label" "$log_dir/$(basename "$rel").log" "$neutral" \
        env CARGO_TARGET_DIR="$log_dir/target" RUST_MIN_STACK=16777216 \
        "${cargo_cmd[@]}" test "${cargo_flags[@]}" --manifest-path "$project_root/$rel/Cargo.toml"
}

stop_early() { [[ "${#failures[@]}" -gt 0 && "$keep_going" -eq 0 ]]; }

# ---- 1. Kernel host invariants (INV-SYM pins) -------------------------
case "$(uname -s 2>/dev/null || echo unknown)" in
    Linux|Darwin) host_suite_runnable=1 ;;
    *) host_suite_runnable=0 ;;
esac

if [[ "$skip_host" -eq 1 ]]; then
    summary+=("skip host-suite (--skip-host-suite)")
elif [[ "$host_suite_runnable" -eq 0 ]]; then
    # r01a-host is a host *Linux* suite: it reaches for std::os::unix and
    # PermissionsExt::mode (src/r42_3.rs, src/r_e2e_shell_lifecycle.rs), so it
    # cannot build on Windows. Say so instead of failing the gate on a
    # platform fact; --require-host-suite makes it a hard failure anyway.
    summary+=("skip host-suite (needs std::os::unix: Linux/macOS or CI; --require-host-suite to enforce)")
    if [[ "$require_host" -eq 1 ]]; then
        failures+=("host-suite (unsupported on $(uname -s 2>/dev/null || echo unknown))|$log_dir/r01a-host.log")
    fi
else
    run_stage "host-suite (r01a-host, INV-SYM pins)" "$log_dir/r01a-host.log" "$neutral"         env R01A_HOST_REPO_ROOT="$project_root" RUST_MIN_STACK=16777216         "${cargo_cmd[@]}" test "${cargo_flags[@]}"         --manifest-path "$project_root/kernel/tests/r01a-host/Cargo.toml" --lib
fi

# ---- 2. Standalone host suites ---------------------------------------
if ! stop_early; then
    for rel in         crates/veridian-vfs-core         crates/tmpfs-core         crates/blkfs-core         crates/blkfs-svc         crates/elf-image         crates/vfs-server-core         crates/virtio-blk-core         crates/microtensor-core         crates/microtensor-kv-cache
    do
        stage_crate "$rel"
        stop_early && break
    done
fi

# ---- 3. Manifest-feature compile gate --------------------------------
if ! stop_early; then
    gate_flags=()
    [[ "$offline" -eq 1 ]] && gate_flags+=(--offline)
    run_stage "manifest-features" "$log_dir/manifest-features.log" "$project_root"         bash "$project_root/tools/check-manifest-features.sh" "${gate_flags[@]}"
fi

# ---- 4. Optional ABI freeze guard ------------------------------------
if [[ "$with_abi" -eq 1 ]] && ! stop_early; then
    run_stage "abi-freeze (needs full git history)" "$log_dir/abi-freeze.log" "$project_root"         bash "$project_root/tools/check-abi-freeze.sh"
fi

# ---- Verdict ---------------------------------------------------------
printf '\n====================== gate summary ======================\n'
for line in "${summary[@]}"; do printf '  %s\n' "$line"; done
printf '  logs: %s\n' "$log_dir"

if [[ "${#failures[@]}" -eq 0 ]]; then
    printf 'RESULT: PASS -- host invariants, host suites and the manifest-feature gate all green\n'
    exit 0
fi

printf '\nRESULT: FAIL -- %d stage(s):\n' "${#failures[@]}"
for entry in "${failures[@]}"; do
    IFS='|' read -r label log <<<"$entry"
    printf '\n---- %s ----\n' "$label"
    grep -E '^(error|test .* FAILED|failures:)' "$log" | head -5 | sed 's/^/  /'
    [[ -z "$(grep -E '^(error|test .* FAILED)' "$log")" ]] && tail -5 "$log" | sed 's/^/  /'
done
exit 1
