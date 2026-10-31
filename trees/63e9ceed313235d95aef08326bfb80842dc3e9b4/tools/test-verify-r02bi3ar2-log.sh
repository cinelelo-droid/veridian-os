#!/usr/bin/env bash
# Synthetic unit tests for tools/verify-r02bi3ar2-log.sh (14 fixtures).
#
# Cover the corrected verifier contract: correct Success, wrong/missing/
# contradictory/partial mask, timeout-then-accepted, timeout-then-rejection-only,
# authorization without commit, commit without authorization, effect before
# authorization, premature next AP, stale epoch, terminal overwritten, and
# expectation text mistaken for evidence.
#
# Fixtures are generated in a mktemp dir; no source text, no broad token search,
# no `|| true`.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
V="$ROOT/tools/verify-r02bi3ar2-log.sh"
TMP=$(mktemp -d /tmp/verify-r02bi3ar2-tests.XXXXXX)
trap 'rm -rf "$TMP"' EXIT
pass=0
fail=0

expect_ok() {
  local name="$1"; shift
  if "$@" >"$TMP/out" 2>"$TMP/err"; then
    echo "OK  $name"
    pass=$((pass+1))
  else
    echo "FAIL $name (expected success)" >&2
    if [[ -s "$TMP/err" ]]; then cat "$TMP/err" >&2; fi
    fail=$((fail+1))
  fi
}

expect_fail() {
  local name="$1"; shift
  if "$@" >"$TMP/out" 2>"$TMP/err"; then
    echo "FAIL $name (expected non-zero)" >&2
    fail=$((fail+1))
  else
    echo "OK  $name"
    pass=$((pass+1))
  fi
}

# R2 success base: calibration + per-AP quadruple + final mask.
write_success_base() {
  local f="$1" mask="$2" aps="$3"
  cat >"$f" <<EOF
[R02BI3AF] HPET calibration required
[R02BI3AF] temporary HPET calibration transaction entered
[R02BI3AF] calibration samples stable samples=5
[R02BI3AF] HPET configuration restore verified
[R02BI3AF] frequency source selected source=hpet-calibrated frequency_hz=3700000002
[R02BI3AF] calibration protocol passed
[R02BI3AR2] bootstrap clock selected clock=invariant-tsc frequency_hz=3700000002
[R02BI3AR2] legacy bootstrap compatibility checked compatibility=Compatible selected_mask=$mask
EOF
  if [[ "$aps" -ge 1 ]]; then
    for i in $(seq 1 "$aps"); do
      echo "[R02BI3AR2] AP Online arbitration won clock=invariant-tsc logical_id=$i apic_id=$i attempt_epoch=1" >>"$f"
      echo "[R02BI3AR2] Online commit completed clock=invariant-tsc logical_id=$i apic_id=$i attempt_epoch=1" >>"$f"
      echo "[R02BI3AR2] online mask updated clock=invariant-tsc logical_id=$i apic_id=$i attempt_epoch=1" >>"$f"
      echo "[R02BI3AR2] AP deadline honored clock=invariant-tsc logical_id=$i apic_id=$i attempt_epoch=1 target=OnlineAuthorized" >>"$f"
    done
  fi
  echo "[R02BI3AR2] final online mask mask=$mask expected_aps=$aps" >>"$f"
}

# Case-insensitive mask: write_success_base uses the mask verbatim for markers;
# provide a normalized variant comparator through the verifier expected arg.

# 1. correct Success (smp4)
write_success_base "$TMP/s4.log" 0xf 4
expect_ok "success smp4" bash "$V" --log "$TMP/s4.log" --mode Success --expect-aps 4 --expect-mask 0xf

# 2. wrong expected mask
write_success_base "$TMP/badmask.log" 0xf 4
expect_fail "wrong expected mask" bash "$V" --log "$TMP/badmask.log" --mode Success --expect-aps 4 --expect-mask 0x3

# 3. missing mask (no final online mask)
write_success_base "$TMP/nomask.log" 0xf 4
sed -i '/final online mask/d' "$TMP/nomask.log"
expect_fail "missing mask" bash "$V" --log "$TMP/nomask.log" --mode Success --expect-aps 4 --expect-mask 0xf

# 4. contradictory mask (two distinct final masks)
write_success_base "$TMP/contra.log" 0xf 4
echo "[R02BI3AR2] final online mask mask=0x3 expected_aps=4" >>"$TMP/contra.log"
expect_fail "contradictory mask" bash "$V" --log "$TMP/contra.log" --mode Success --expect-aps 4 --expect-mask 0xf

# 5. partial mask token (0x3 inside 0x30)
write_success_base "$TMP/partial.log" 0x30 4
expect_fail "partial mask token" bash "$V" --log "$TMP/partial.log" --mode Success --expect-aps 4 --expect-mask 0x3

# 6. timeout then accepted Online (terminal marker present in Success)
write_success_base "$TMP/taccepted.log" 0xf 4
echo "[R02BI3AR2] BSP terminal arbitration won clock=invariant-tsc logical_id=1 apic_id=1 attempt_epoch=1 stage=OnlineAuthorized previous=SchedulerReady" >>"$TMP/taccepted.log"
expect_fail "timeout then accepted Online" bash "$V" --log "$TMP/taccepted.log" --mode Success --expect-aps 4 --expect-mask 0xf

# 7. timeout then rejection only (terminal-only log for PostInitTerminal)
write_terminal_base() {
  local f="$1"
  cat >"$f" <<EOF
[R02BI3AF] HPET calibration required
[R02BI3AF] temporary HPET calibration transaction entered
[R02BI3AF] calibration samples stable samples=5
[R02BI3AF] HPET configuration restore verified
[R02BI3AF] frequency source selected source=hpet-calibrated frequency_hz=3700000002
[R02BI3AF] calibration protocol passed
[R02BI3AR2] bootstrap clock selected clock=invariant-tsc frequency_hz=3700000002
[R02BI3AR2] legacy bootstrap compatibility checked compatibility=Compatible selected_mask=0x1
[R02BI3AR2] BSP terminal arbitration won clock=invariant-tsc logical_id=1 apic_id=1 attempt_epoch=1 stage=OnlineAuthorized previous=SchedulerReady
[R02BI3AR2] post-INIT deadline timeout is terminal; slot quarantined
EOF
}
write_terminal_base "$TMP/treject.log"
echo "[R02BI3AR2] late AP transition rejected logical_id=1 apic_id=1 observed=OnlineAuthorized" >>"$TMP/treject.log"
expect_fail "timeout then rejection only (Success)" bash "$V" --log "$TMP/treject.log" --mode Success --expect-aps 4 --expect-mask 0xf
expect_ok "timeout then rejection only (PostInitTerminal)" bash "$V" --log "$TMP/treject.log" --mode PostInitTerminal

# 8. authorization without commit
write_success_base "$TMP/authnocommit.log" 0x1 1
sed -i '/Online commit completed/d;/online mask updated/d;/AP deadline honored/d' "$TMP/authnocommit.log"
expect_fail "authorization without commit" bash "$V" --log "$TMP/authnocommit.log" --mode Success --expect-aps 1 --expect-mask 0x1

# 9. commit without authorization
write_success_base "$TMP/commitnoauth.log" 0x1 1
sed -i '/AP Online arbitration won/d' "$TMP/commitnoauth.log"
expect_fail "commit without authorization" bash "$V" --log "$TMP/commitnoauth.log" --mode Success --expect-aps 1 --expect-mask 0x1

# 10. effect before authorization (mask updated without won)
write_success_base "$TMP/effectpre.log" 0x1 1
sed -i '/AP Online arbitration won/d;/Online commit completed/d' "$TMP/effectpre.log"
expect_fail "effect before authorization" bash "$V" --log "$TMP/effectpre.log" --mode Success --expect-aps 1 --expect-mask 0x1

# 11. premature next AP (AP2 won before AP1 commit)
{
  cat <<'EOF'
[R02BI3AF] calibration samples stable samples=5
[R02BI3AF] HPET configuration restore verified
[R02BI3AF] frequency source selected source=hpet-calibrated frequency_hz=3700000002
[R02BI3AF] calibration protocol passed
[R02BI3AR2] AP Online arbitration won clock=invariant-tsc logical_id=1 apic_id=1 attempt_epoch=1
[R02BI3AR2] AP Online arbitration won clock=invariant-tsc logical_id=2 apic_id=2 attempt_epoch=1
[R02BI3AR2] Online commit completed clock=invariant-tsc logical_id=1 apic_id=1 attempt_epoch=1
[R02BI3AR2] online mask updated clock=invariant-tsc logical_id=1 apic_id=1 attempt_epoch=1
[R02BI3AR2] AP deadline honored clock=invariant-tsc logical_id=1 apic_id=1 attempt_epoch=1 target=OnlineAuthorized
[R02BI3AR2] Online commit completed clock=invariant-tsc logical_id=2 apic_id=2 attempt_epoch=1
[R02BI3AR2] online mask updated clock=invariant-tsc logical_id=2 apic_id=2 attempt_epoch=1
[R02BI3AR2] AP deadline honored clock=invariant-tsc logical_id=2 apic_id=2 attempt_epoch=1 target=OnlineAuthorized
[R02BI3AR2] final online mask mask=0x3 expected_aps=2
EOF
} > "$TMP/premature.log"
expect_fail "premature next AP" bash "$V" --log "$TMP/premature.log" --mode Success --expect-aps 2 --expect-mask 0x3

# 12. stale epoch (inconsistent attempt_epoch across markers)
write_success_base "$TMP/stale.log" 0x1 1
sed -i '/AP deadline honored/ s/attempt_epoch=1/attempt_epoch=2/' "$TMP/stale.log"
expect_fail "stale epoch" bash "$V" --log "$TMP/stale.log" --mode Success --expect-aps 1 --expect-mask 0x1

# 13. terminal overwritten (Success profile auth+commit then terminal marker)
write_success_base "$TMP/termover.log" 0xf 4
echo "[R02BI3AR2] BSP terminal arbitration won clock=invariant-tsc logical_id=1 apic_id=1 attempt_epoch=1 stage=OnlineAuthorized previous=SchedulerReady" >>"$TMP/termover.log"
echo "[R02BI3AR2] post-INIT deadline timeout is terminal; slot quarantined" >>"$TMP/termover.log"
expect_fail "terminal overwritten" bash "$V" --log "$TMP/termover.log" --mode Success --expect-aps 4 --expect-mask 0xf
expect_fail "terminal overwritten (PostInitTerminal auth present)" bash "$V" --log "$TMP/termover.log" --mode PostInitTerminal

# 14. expectation text mistaken for evidence: a log containing only the
#     expectation phrases (no real anchored markers) must be rejected.
cat >"$TMP/expecttext.log" <<EOF
[R02BI3AF] frequency source selected source=hpet-calibrated frequency_hz=3700000002
[R02BI3AF] calibration protocol passed
expected_aps=4 mask=0xf AP Online arbitration won
Online commit completed online mask updated AP deadline honored
EOF
expect_fail "expectation text mistaken for evidence" bash "$V" --log "$TMP/expecttext.log" --mode Success --expect-aps 4 --expect-mask 0xf

echo
echo "verifier self-tests: $pass passed, $fail failed"
[[ "$fail" -eq 0 ]]