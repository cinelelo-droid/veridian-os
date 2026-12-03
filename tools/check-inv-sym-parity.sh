#!/usr/bin/env bash
# check-inv-sym-parity.sh — the INV-SYM provider-parity gate (R-LDD-7 step 2).
#
# The rule this gate enforces (ARCH-DECISION-3 / CRIT-DECAY (d)):
#
#     A native provider is authorised for `F` iff its `F-CONF` verdict
#     table is identical to the LDD provider's (timing rows excluded).
#
# `conformance/parity` is the checker that decides it; this script is the
# **entry point** that makes it a gate rather than a one-off: it re-runs the
# checker's own tests, then compares every table pair it is given (default:
# the two shipped BLK-CONF provider legs) and prints the same PASS/FAIL
# vocabulary the other gates use (`tools/check-abi-freeze.sh` → `PASS: …`).
#
# Usage:
#   tools/check-inv-sym-parity.sh                       # the shipped pair
#   tools/check-inv-sym-parity.sh A.txt B.txt           # one pair
#   tools/check-inv-sym-parity.sh A B C D               # pairs, even count
#   tools/check-inv-sym-parity.sh --strict-reason A B   # reason must match too
#   tools/check-inv-sym-parity.sh --exclude timing- A B # extra exempt prefix
#
# Exit codes (identical to the checker's, so CI needs no translation):
#   0  every pair IDENTICAL and the checker's tests pass
#   1  a pair DIVERGENT (or the checker's tests fail)
#   2  unusable input — unreadable/malformed table, or two different suites
#      (a pair that cannot be compared is never reported as parity)
#
# Run in CI by `.github/workflows/host.yml` (job `inv-sym-parity`). Host-native
# on Windows and Linux — the crate is std-only with no target-specific code, so
# no WSL/toolchain gymnastics are needed (unlike the r01a-host suite).
set -uo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

checker_manifest="$project_root/conformance/parity/Cargo.toml"
declare -a passthrough=()
declare -a paths=()

usage() {
    sed -n '2,30p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --strict-reason) passthrough+=("--strict-reason"); shift ;;
        --exclude) passthrough+=("--exclude" "${2:?--exclude needs a prefix}"); shift 2 ;;
        -h|--help) usage; exit 0 ;;
        --) shift; while [[ $# -gt 0 ]]; do paths+=("$1"); shift; done ;;
        -*) echo "check-inv-sym-parity: unknown flag $1" >&2; exit 2 ;;
        *) paths+=("$1"); shift ;;
    esac
done

if [[ ${#paths[@]} -eq 0 ]]; then
    paths=(
        "$project_root/conformance/blk/expected/loopback-host.txt"
        "$project_root/conformance/blk/expected/native-tcg.txt"
    )
fi
if (( ${#paths[@]} % 2 != 0 )); then
    echo "check-inv-sym-parity: tables must be given in pairs (got ${#paths[@]})" >&2
    exit 2
fi

# Resolve every table to an absolute path *now*: cargo runs from a neutral
# working directory below (see the note there), so relative table paths must
# not depend on it.
for i in "${!paths[@]}"; do
    path="${paths[$i]}"
    if [[ ! -f "$path" ]]; then
        echo "check-inv-sym-parity: no such table: $path" >&2
        exit 2
    fi
    abs_dir="$(cd "$(dirname "$path")" && pwd)"
    paths[$i]="$abs_dir/$(basename "$path")"
done

# Neutral working directory: the repo-root `.cargo/config.toml` sets
# `[unstable] build-std`, and cargo discovers config from the *current*
# directory — running from the repo root would drag the build-std setup into
# this host-native crate (the same E0152 workaround the workflows use).
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT

echo "== INV-SYM parity gate"
echo "   checker: $checker_manifest"
echo "   pairs:   $(( ${#paths[@]} / 2 ))"
echo

# 1) The checker's own tests: a gate that compares with an untested comparator
#    is a one-off wearing a gate's name.
echo "== checker tests"
(cd "$workdir" && cargo test --quiet --manifest-path "$checker_manifest") 2>&1 | tail -n 20
test_status=${PIPESTATUS[0]}
if [[ $test_status -ne 0 ]]; then
    echo "FAIL: the parity checker's own tests are red (exit $test_status)" >&2
    exit 1
fi
echo

# 2) Every pair, verdict-identical or not.
echo "== comparisons"
failures=0
refusals=0
pairs=0
for ((i = 0; i < ${#paths[@]}; i += 2)); do
    first="${paths[$i]}"
    second="${paths[$((i + 1))]}"
    pairs=$((pairs + 1))
    echo "-- [$pairs] $first vs $second"
    out="$(cargo run --quiet --manifest-path "$checker_manifest" -- \
        "$first" "$second" "${passthrough[@]+"${passthrough[@]}"}" 2>&1)"
    status=$?
    printf '%s\n' "$out" | sed 's/^/   /'
    case $status in
        0) echo "   PASS: verdict-identical" ;;
        1) echo "   FAIL: DIVERGENT — a provider swap is not authorised" >&2; failures=$((failures + 1)) ;;
        *) echo "   FAIL: REFUSED (exit $status) — a table that cannot be compared is not parity" >&2
           refusals=$((refusals + 1)) ;;
    esac
    echo
done

if (( failures > 0 || refusals > 0 )); then
    echo "FAIL: INV-SYM parity — $failures divergent, $refusals refused, of $pairs pair(s)" >&2
    (( refusals > 0 )) && exit 2
    exit 1
fi

echo "PASS: INV-SYM parity identical across $pairs pair(s) (timing rows exempt-and-counted)"
exit 0
