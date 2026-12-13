#!/usr/bin/env bash
# R0.2B-I.3A-F.0E serial-log semantic verifier.
#
# Modes:
#   success            — full temporary enable protocol
#   reject-no-write    — PreInitRejectedNoWrite (no enable store)
#   rejected-restored  — operational failure + verified restore
#   restore-unproven   — enable written but restore not proven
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
# Positive evidence must anchor at line start: a substring match lets one
# echoed/quoted line containing every marker forge a PASS. Forbidden/
# unexpected checks keep substring has() (fail-closed). Real serial
# markers are emitted at line start (verified in kernel/logs).
has_anchor(){ awk -v m="$1" 'index($0,m)==1{f=1} END{exit !f}' "$log"; }

# Panic / hard faults are never acceptable as soft WARN outcomes.
for bad in '#PF' '#UD' 'KERNEL PANIC' 'panic at' 'INIT_SENT' 'SIPI_SENT' 'AP attempt published'; do
  has "$bad" && fail "forbidden: $bad"
done

case "$mode" in
  success|Success)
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
    do has_anchor "$m" || fail "missing $m"; done
    has 'restore unproven' && fail "unexpected restore unproven"
    has 'enable rejected' && fail "unexpected enable rejected"
    has 'transaction rejected after verified restore' && fail "unexpected rejected-restored"
    pass "F.0E success protocol"
    ;;
  reject-no-write|RejectedNoWrite)
    has_anchor '[R02BI3AF0E] enable rejected reason=' || fail "missing reject"
    has_anchor '[R02BI3AF0E] BSP-only before INIT' || fail "missing BSP-only"
    has 'temporary enable written' && fail "unexpected store"
    has 'restore unproven' && fail "unexpected restore unproven"
    has 'HPET restore readback passed' && fail "unexpected restore readback"
    pass "F.0E RejectedNoWrite"
    ;;
  rejected-restored|RejectedRestored)
    # Operational failure after enable, but restore bit-equality proven.
    has_anchor '[R02BI3AF0E] HPET temporary enable written' || fail "missing enable store"
    has_anchor '[R02BI3AF0E] HPET original configuration restored' || fail "missing restore written"
    has_anchor '[R02BI3AF0E] HPET restore readback passed' || fail "missing restore readback"
    has_anchor '[R02BI3AF0E] transaction rejected after verified restore reason=' || fail "missing verified-restore reject"
    has_anchor '[R02BI3AF0E] BSP-only before INIT' || fail "missing BSP-only"
    has 'restore unproven' && fail "unexpected restore unproven after verified restore"
    has 'temporary enable protocol passed' && fail "unexpected success"
    pass "F.0E RejectedRestored"
    ;;
  restore-unproven|RestoreUnproven)
    has_anchor '[R02BI3AF0E] HPET temporary enable written' || fail "missing enable store"
    has_anchor '[R02BI3AF0E] restore unproven original_reason=' || fail "missing restore unproven"
    has_anchor '[R02BI3AF0E] BSP-only before INIT' || fail "missing BSP-only"
    has 'HPET restore readback passed' && fail "unexpected restore readback passed"
    has 'temporary enable protocol passed' && fail "unexpected success"
    has 'transaction rejected after verified restore' && fail "unexpected verified-restore path"
    pass "F.0E RestoreUnproven"
    ;;
  *) fail "bad mode $mode (use Success|RejectedNoWrite|RejectedRestored|RestoreUnproven)" ;;
esac
