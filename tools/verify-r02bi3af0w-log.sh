#!/usr/bin/env bash
# Verify R0.2B-I.3A-F.0W PM Timer watchdog serial logs.
set -euo pipefail

mode="success"
log=""

usage() {
  cat <<'U'
Usage: tools/verify-r02bi3af0w-log.sh --log PATH [--mode success|reject]
U
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --log) log="${2:?}"; shift 2 ;;
    --mode) mode="${2:?}"; shift 2 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "unknown: $1" >&2; exit 2 ;;
  esac
done

[[ -n "$log" && -f "$log" ]] || { echo "missing --log" >&2; exit 2; }

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "PASS: $*"; }
warn() { echo "WARN: $*" >&2; }

has() { grep -Fq "$1" "$log"; }

# Emit log lines until the first line containing the marker (inclusive).
prefix_until_marker() {
  local marker="$1"
  awk -v m="$marker" '1; index($0,m){exit}' "$log"
}

case "$mode" in
  success)
    # a-evid-corr (F-EVID-1-6): ordered — every marker must land in
    # protocol order (FADT → descriptor → access → width → progress →
    # watchdog ready → passed), not merely be present somewhere.
    ordered=(
      '[R02BI3AF0W] FADT validated'
      '[R02BI3AF0W] PM timer descriptor validated'
      '[R02BI3AF0W] PM timer access prepared'
      '[R02BI3AF0W] PM timer width validated'
      '[R02BI3AF0W] PM timer progress observed'
      '[R02BI3AF0W] PM timer watchdog ready'
      '[R02BI3AF0W] prerequisite protocol passed'
    )
    prev=0
    for m in "${ordered[@]}"; do
      ln="$(grep -nFm1 -- "$m" "$log" | cut -d: -f1 || true)"
      [[ -n "$ln" ]] || fail "missing success marker: $m"
      [[ "$ln" -gt "$prev" ]] || fail "out of order: $m"
      prev="$ln"
    done
    has '[R02BI3AF0W] watchdog rejected' && fail "unexpected rejection"

    pref=$(mktemp)
    prefix_until_marker '[R02BI3AF0W] prerequisite protocol passed' >"$pref"
    for bad in '#PF' '#UD' 'KERNEL PANIC' 'HPET write' 'INIT_SENT' 'SIPI_SENT' 'AP attempt published'; do
      if grep -Fq "$bad" "$pref"; then
        rm -f "$pref"
        fail "forbidden marker before F.0W completion: $bad"
      fi
    done
    rm -f "$pref"

    if has 'KERNEL PANIC'; then
      warn "post-F.0W KERNEL PANIC present (outside F.0W protocol window)"
    fi
    pass "F.0W success markers present; no INIT/SIPI/HPET-write before WatchdogReady"
    ;;
  reject)
    has '[R02BI3AF0W] watchdog rejected reason=' || fail "missing rejection"
    has '[R02BI3AF0W] BSP-only before INIT' || fail "missing BSP-only"
    has '[R02BI3AF0W] prerequisite protocol passed' && fail "protocol passed on reject path"
    for bad in 'HPET write' 'INIT_SENT' 'SIPI_SENT' 'AP attempt published'; do
      has "$bad" && fail "forbidden on reject path: $bad"
    done
    pass "F.0W rejection markers present; no INIT/SIPI"
    ;;
  *) fail "unknown mode $mode" ;;
esac
