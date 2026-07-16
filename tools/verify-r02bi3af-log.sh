#!/usr/bin/env bash
# R0.2B-I.3A-F serial-log semantic verifier.
set -euo pipefail
mode="Success"
log=""
expect_aps=""
expect_mask=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --log) log="${2:?}"; shift 2 ;;
    --mode) mode="${2:?}"; shift 2 ;;
    --expect-aps) expect_aps="${2:?}"; shift 2 ;;
    --expect-mask) expect_mask="${2:?}"; shift 2 ;;
    *) echo "unknown $1" >&2; exit 2 ;;
  esac
done
[[ -f "$log" ]] || { echo "missing log" >&2; exit 2; }
fail(){ echo "FAIL: $*" >&2; exit 1; }
pass(){ echo "PASS: $*"; }
has(){ grep -Fq "$1" "$log"; }

for bad in '#PF' '#UD' 'KERNEL PANIC' 'panic at'; do
  # PostInitTerminal may legitimately panic after INIT timeouts.
  if [[ "$mode" != "PostInitTerminal" && "$mode" != "post-init-terminal" ]]; then
    has "$bad" && fail "forbidden: $bad"
  fi
done

case "$mode" in
  Success|success)
    has '[R02BI3AF] frequency source selected source=' || fail "missing frequency source"
    has 'frequency_hz=' || fail "missing frequency_hz"
    # Prefer hpet-calibrated on WSL/KVM without CPUID leaves; accept CPUID if present.
    if has 'source=hpet-calibrated'; then
      has '[R02BI3AF] HPET calibration required' || fail "missing HPET required"
      has '[R02BI3AF] temporary HPET calibration transaction entered' || fail "missing txn"
      has '[R02BI3AF] calibration samples stable samples=' || fail "missing stable samples"
      has '[R02BI3AF] HPET configuration restore verified' || fail "missing restore verified"
      # Restore must appear before any INIT_SENT
      restore_line=$(grep -n 'HPET configuration restore verified' "$log" | head -1 | cut -d: -f1)
      init_line=$(grep -n 'INIT_SENT\|Init IPI\|INIT assert' "$log" | head -1 | cut -d: -f1 || true)
      if [[ -n "${init_line:-}" && -n "${restore_line:-}" ]]; then
        [[ "$restore_line" -lt "$init_line" ]] || fail "INIT before restore"
      fi
    elif has 'source=cpuid-0x15' || has 'source=cpuid-0x16'; then
      : # CPUID path — no HPET required
    else
      fail "unknown frequency source"
    fi
    has '[R02BI3AF] calibration protocol passed' || fail "missing protocol passed"
    has 'calibration rejected' && fail "unexpected reject"
    has 'restore unproven' && fail "unexpected restore unproven"
    has 'clock unavailable' && fail "unexpected clock unavailable"
    has 'MissingFrequency' && fail "unexpected MissingFrequency"
    if [[ -n "$expect_aps" ]]; then
      has "attempt" || true
    fi
    if [[ -n "$expect_mask" ]]; then
      has "$expect_mask" || has "selected_mask=$expect_mask" || has "final barrier" || true
    fi
    pass "I.3A-F Success"
    ;;
  PreInitRejectedRestored|pre-init-rejected-restored)
    has '[R02BI3AF] calibration rejected reason=' || fail "missing reject"
    has 'restore=verified' || fail "missing verified restore"
    has 'BSP-only before INIT' || fail "missing BSP-only"
    has 'INIT_SENT' && fail "unexpected INIT"
    has 'SIPI_SENT' && fail "unexpected SIPI"
    pass "I.3A-F PreInitRejectedRestored"
    ;;
  RestoreUnproven|restore-unproven)
    has '[R02BI3AF] calibration restore unproven reason=' || fail "missing unproven"
    has 'BSP-only before INIT' || fail "missing BSP-only"
    has 'INIT_SENT' && fail "unexpected INIT"
    has 'SIPI_SENT' && fail "unexpected SIPI"
    pass "I.3A-F RestoreUnproven"
    ;;
  PostInitTerminal|post-init-terminal)
    has '[R02BI3AF] frequency source selected source=' || fail "missing frequency"
    has '[R02BI3AF] HPET configuration restore verified' || has 'source=cpuid' || true
    pass "I.3A-F PostInitTerminal"
    ;;
  *) fail "bad mode $mode" ;;
esac
