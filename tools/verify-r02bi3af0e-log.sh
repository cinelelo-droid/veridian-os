#!/usr/bin/env bash
set -euo pipefail
mode="success"
log=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --log) log="${2:?}"; shift 2 ;;
    --mode) mode="${2:?}"; shift 2 ;;
    *) echo "unknown $1" >&2; exit 2 ;;
  esac
done
[[ -f "$log" ]] || { echo "missing log" >&2; exit 2; }
fail(){ echo "FAIL: $*" >&2; exit 1; }
pass(){ echo "PASS: $*"; }
has(){ grep -Fq "$1" "$log"; }

for bad in '#PF' '#UD' 'KERNEL PANIC' 'panic at' 'INIT_SENT' 'SIPI_SENT' 'AP attempt published'; do
  has "$bad" && fail "forbidden: $bad"
done

case "$mode" in
  success)
    for m in \
      '[R02BI3AF0E] BSP-exclusive pre-IF transaction entered' \
      '[R02BI3AF0E] HPET config snapshot value=' \
      '[R02BI3AF0E] HPET timers quiescent timer_count=' \
      '[R02BI3AF0E] PM timer watchdog ready' \
      '[R02BI3AF0E] HPET temporary enable written' \
      '[R02BI3AF0E] HPET temporary enable readback passed' \
      '[R02BI3AF0E] HPET counter progress observed' \
      '[R02BI3AF0E] HPET original configuration restored' \
      '[R02BI3AF0E] HPET restore readback passed' \
      '[R02BI3AF0E] temporary enable protocol passed'
    do has "$m" || fail "missing $m"; done
    has 'restore unproven' && fail "unexpected restore unproven"
    has 'enable rejected' && fail "unexpected enable rejected"
    pass "F.0E success protocol"
    ;;
  reject-no-write)
    has '[R02BI3AF0E] enable rejected reason=' || fail "missing reject"
    has '[R02BI3AF0E] BSP-only before INIT' || fail "missing BSP-only"
    has 'temporary enable written' && fail "unexpected store"
    pass "F.0E rejected without store"
    ;;
  restore-unproven)
    has '[R02BI3AF0E] restore unproven reason=' || fail "missing restore unproven"
    has '[R02BI3AF0E] BSP-only before INIT' || fail "missing BSP-only"
    pass "F.0E restore unproven"
    ;;
  *) fail "bad mode $mode" ;;
esac
