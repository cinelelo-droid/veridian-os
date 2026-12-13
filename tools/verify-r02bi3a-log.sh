#!/usr/bin/env bash
# Bash port of tools/verify-r02bi3a-log.ps1 for WSL/KVM evidence runs.
set -euo pipefail

mode="Success"
expected_attempts=3
log_path=""

usage() {
    cat <<'USAGE'
Usage:
  tools/verify-r02bi3a-log.sh --log PATH [--mode Success|PreInitFallback|TerminalFailure] [--expected-attempts N]
USAGE
}

die() { printf '[R02BI3A verifier] FAIL: %s\n' "$*" >&2; exit 1; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        --log) log_path="${2:?}"; shift 2 ;;
        --mode) mode="${2:?}"; shift 2 ;;
        --expected-attempts) expected_attempts="${2:?}"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) die "unknown argument: $1" ;;
    esac
done

[[ -n "$log_path" ]] || die "--log required"
[[ -f "$log_path" ]] || die "log not found: $log_path"
log="$(cat "$log_path")"

contains() { [[ "$log" == *"$1"* ]]; }
# Positive evidence must anchor at line start: one echoed/quoted line
# containing every marker must not pass. Forbidden checks keep
# substring contains() (fail-closed).
has_anchor() { awk -v m="$1" 'index($0,m)==1{f=1} END{exit !f}' "$log_path"; }
count_anchor() { awk -v m="$1" 'index($0,m)==1{n++} END{print n+0}' "$log_path"; }
has_bsp_only() { awk '(index($0,"[R02BI3A]")==1 || index($0,"[R02BI3AF0]")==1 || index($0,"[R02BI3AF]")==1) && index($0,"BSP-only before INIT")>0{f=1} END{exit !f}' "$log_path"; }

case "$mode" in
    Success)
        required=(
            '[R02BI3A] bootstrap clock selected'
            '[R02BI3A] clock frequency validated'
            '[R02BI3A] architectural deadline protocol passed'
        )
        if [[ "$expected_attempts" -gt 0 ]]; then
            required+=(
                '[R02BI3A] INIT deadline honored'
                '[R02BI3A] SIPI deadline honored'
                '[R02BI3A] AP progress deadlines honored'
            )
        fi
        contains 'KERNEL PANIC' && die "unexpected kernel panic"
        missing=()
        for m in "${required[@]}"; do
            has_anchor "$m" || missing+=("$m")
        done
        if [[ ${#missing[@]} -gt 0 ]]; then
            die "missing markers: ${missing[*]}"
        fi
        online="$(count_anchor '[R02BI2] AP online acknowledged')"
        [[ "$online" -eq "$expected_attempts" ]] || die "expected $expected_attempts AP acknowledgments, saw $online"
        ;;
    PreInitFallback)
        required=(
            '[R02BI3A] bootstrap clock unavailable'
        )
        missing=()
        for m in "${required[@]}"; do
            has_anchor "$m" || missing+=("$m")
        done
        has_bsp_only || missing+=('BSP-only before INIT (anchored)')
        if [[ ${#missing[@]} -gt 0 ]]; then
            die "missing markers: ${missing[*]}"
        fi
        if contains '[R02BI2] AP attempt published' \
            || contains 'KERNEL PANIC' \
            || contains '[R02BI3A] architectural deadline protocol passed'; then
            die "pre-INIT fallback armed an AP, panicked, or reported deadline success"
        fi
        ;;
    TerminalFailure)
        required=(
            '[R02BI3A] bootstrap timeout classified'
            '║            KERNEL PANIC'
        )
        missing=()
        for m in "${required[@]}"; do
            has_anchor "$m" || missing+=("$m")
        done
        if [[ ${#missing[@]} -gt 0 ]]; then
            die "missing markers: ${missing[*]}"
        fi
        contains '[R02BI2] AP online acknowledged' && die "terminal deadline fault reached Online"
        ;;
    *)
        die "invalid mode: $mode"
        ;;
esac

printf '[R02BI3A verifier] PASS %s %s\n' "$mode" "$log_path"
