#!/usr/bin/env bash
# Synthetic unit tests for tools/verify-r02bi3af-log.sh
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
V="$ROOT/tools/verify-r02bi3af-log.sh"
TMP=$(mktemp -d /tmp/verify-r02bi3af-tests.XXXXXX)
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
    cat "$TMP/err" >&2 || true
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

write_success_base() {
  local f="$1" mask="$2" aps="$3"
  cat >"$f" <<EOF
[R02BI3AF] HPET calibration required
[R02BI3AF] temporary HPET calibration transaction entered
[R02BI3AF] calibration sample index=0 frequency_hz=3700000001
[R02BI3AF] calibration sample index=1 frequency_hz=3700000002
[R02BI3AF] calibration sample index=2 frequency_hz=3700000000
[R02BI3AF] calibration sample index=3 frequency_hz=3700000003
[R02BI3AF] calibration sample index=4 frequency_hz=3700000004
[R02BI3AF] calibration samples stable samples=5 median_hz=3700000002 max_deviation_ppm=10
[R02BI3AF] HPET configuration restore verified
[R02BI3AF] frequency source selected source=hpet-calibrated frequency_hz=3700000002
[R02BI3AF] calibration protocol passed
[R02BI3A] bootstrap clock selected clock=invariant-tsc frequency_hz=3700000002
EOF
  if [[ "$aps" -ge 1 ]]; then
    for i in $(seq 1 "$aps"); do
      echo "[R02BI3A] AP progress deadlines honored clock=invariant-tsc logical_id=$i apic_id=$i attempt_epoch=$i stage=Online" >>"$f"
    done
  fi
  echo "[R02A1] OBSERVE_BEFORE_USERLAND selected_mask=$mask online_mask=$mask ready_mask=$mask" >>"$f"
}

# 1-3 success profiles
write_success_base "$TMP/s1.log" 0x1 0
expect_ok "success smp1" bash "$V" --log "$TMP/s1.log" --mode Success --expect-aps 0 --expect-mask 0x1

write_success_base "$TMP/s2.log" 0x3 1
expect_ok "success smp2" bash "$V" --log "$TMP/s2.log" --mode Success --expect-aps 1 --expect-mask 0x3

write_success_base "$TMP/s4.log" 0xf 3
expect_ok "success smp4" bash "$V" --log "$TMP/s4.log" --mode Success --expect-aps 3 --expect-mask 0xF

# 4 AP count too low
write_success_base "$TMP/low.log" 0x3 0
expect_fail "ap count low" bash "$V" --log "$TMP/low.log" --mode Success --expect-aps 1 --expect-mask 0x3

# 5 AP count too high
write_success_base "$TMP/high.log" 0x3 2
expect_fail "ap count high" bash "$V" --log "$TMP/high.log" --mode Success --expect-aps 1 --expect-mask 0x3

# 6 mask missing
write_success_base "$TMP/nomask.log" 0x3 1
sed -i '/OBSERVE_BEFORE_USERLAND/d' "$TMP/nomask.log"
expect_fail "mask missing" bash "$V" --log "$TMP/nomask.log" --mode Success --expect-aps 1 --expect-mask 0x3

# 7 mask wrong
write_success_base "$TMP/badmask.log" 0x1 1
expect_fail "mask wrong" bash "$V" --log "$TMP/badmask.log" --mode Success --expect-aps 1 --expect-mask 0x3

# 8 contradictory masks
write_success_base "$TMP/contra.log" 0x3 1
echo "[R02A1] OBSERVE_BEFORE_USERLAND selected_mask=0x1 online_mask=0x1 ready_mask=0x1" >>"$TMP/contra.log"
expect_fail "mask contradictory" bash "$V" --log "$TMP/contra.log" --mode Success --expect-aps 1 --expect-mask 0x3

# 9 AP marker absent when expected
write_success_base "$TMP/noap.log" 0x3 0
expect_fail "ap marker absent" bash "$V" --log "$TMP/noap.log" --mode Success --expect-aps 1 --expect-mask 0x3

# 10 missing required args
write_success_base "$TMP/ok.log" 0x1 0
expect_fail "missing expect-aps" bash "$V" --log "$TMP/ok.log" --mode Success --expect-mask 0x1
expect_fail "missing expect-mask" bash "$V" --log "$TMP/ok.log" --mode Success --expect-aps 0

# 11 missing log
expect_fail "missing log" bash "$V" --log "$TMP/does-not-exist.log" --mode Success --expect-aps 0 --expect-mask 0x1

# 12 RestoreUnproven on Success profile
write_success_base "$TMP/unproven.log" 0x1 0
echo "[R02BI3AF] calibration restore unproven reason=restore-readback-mismatch; BSP-only before INIT" >>"$TMP/unproven.log"
expect_fail "restore unproven on success" bash "$V" --log "$TMP/unproven.log" --mode Success --expect-aps 0 --expect-mask 0x1

# Partial mask must not match (0x3 inside 0x30)
write_success_base "$TMP/partial.log" 0x30 0
expect_fail "partial mask" bash "$V" --log "$TMP/partial.log" --mode Success --expect-aps 0 --expect-mask 0x3

echo
echo "verifier self-tests: $pass passed, $fail failed"
[[ "$fail" -eq 0 ]]
