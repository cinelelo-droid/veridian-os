#!/usr/bin/env bash
# Synthetic unit tests for tools/verify-r02bi3af0e-log.sh (a-evid-corr,
# F-EVID-1-6 — the verifier was presence-only with no self-test leg;
# success is now order-checked).
#
# Cover: correct success (in protocol order), missing marker, shuffled
# order, forbidden marker, all three rejection modes correct +
# contradicted, invalid mode.
#
# Fixtures are generated in a mktemp dir; no source text, no broad
# token search, no `|| true`.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
V="$ROOT/tools/verify-r02bi3af0e-log.sh"
TMP=$(mktemp -d /tmp/verify-r02bi3af0e-tests.XXXXXX)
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

write_success() {
  cat >"$1" <<'EOF'
[R02BI3AF0E] BSP-exclusive pre-IF transaction entered
[R02BI3AF0E] HPET config snapshot value=0x300
[R02BI3AF0E] HPET timers quiescent timer_count=0
[R02BI3AF0E] PM timer watchdog ready
[R02BI3AF0E] HPET temporary enable written
[R02BI3AF0E] HPET temporary enable readback passed
[R02BI3AF0E] HPET counter progress observed
[R02BI3AF0E] HPET original configuration restored
[R02BI3AF0E] HPET restore readback passed
[R02BI3AF0E] temporary enable protocol passed
EOF
}

# 1. correct success
write_success "$TMP/ok.log"
expect_ok "f0e success" bash "$V" --log "$TMP/ok.log" --mode Success

# 2. missing marker
write_success "$TMP/miss.log"
sed -i '/counter progress observed/d' "$TMP/miss.log"
expect_fail "missing progress marker" bash "$V" --log "$TMP/miss.log" --mode Success

# 3. shuffled order — all markers present but passed before enable
write_success "$TMP/shuf.log"
sed -i '/temporary enable protocol passed/d' "$TMP/shuf.log"
sed -i '/BSP-exclusive pre-IF transaction entered/a [R02BI3AF0E] temporary enable protocol passed' "$TMP/shuf.log"
expect_fail "shuffled order rejected" bash "$V" --log "$TMP/shuf.log" --mode Success

# 4. forbidden marker inside success-shaped log
write_success "$TMP/bad.log"
echo "INIT_SENT" >>"$TMP/bad.log"
expect_fail "forbidden INIT_SENT" bash "$V" --log "$TMP/bad.log" --mode Success

# 5. success log contradicting with restore unproven
write_success "$TMP/contra.log"
echo "[R02BI3AF0E] restore unproven original_reason=test" >>"$TMP/contra.log"
expect_fail "restore unproven in success" bash "$V" --log "$TMP/contra.log" --mode Success

# 6. correct RejectedNoWrite
cat >"$TMP/rnw.log" <<'EOF'
[R02BI3AF0E] enable rejected reason=pre-init-guard
[R02BI3AF0E] BSP-only before INIT
EOF
expect_ok "reject-no-write" bash "$V" --log "$TMP/rnw.log" --mode RejectedNoWrite

# 7. RejectedNoWrite claiming an enable store
cp "$TMP/rnw.log" "$TMP/rnw2.log"
echo "[R02BI3AF0E] HPET temporary enable written" >>"$TMP/rnw2.log"
expect_fail "reject-no-write with store" bash "$V" --log "$TMP/rnw2.log" --mode RejectedNoWrite

# 8. correct RejectedRestored
cat >"$TMP/rr.log" <<'EOF'
[R02BI3AF0E] HPET temporary enable written
[R02BI3AF0E] HPET original configuration restored
[R02BI3AF0E] HPET restore readback passed
[R02BI3AF0E] transaction rejected after verified restore reason=counter-stalled
[R02BI3AF0E] BSP-only before INIT
EOF
expect_ok "rejected-restored" bash "$V" --log "$TMP/rr.log" --mode RejectedRestored

# 9. RejectedRestored missing the verified-restore reject
sed '/verified restore reason=/d' "$TMP/rr.log" > "$TMP/rr2.log"
expect_fail "rejected-restored missing reject" bash "$V" --log "$TMP/rr2.log" --mode RejectedRestored

# 10. correct RestoreUnproven
cat >"$TMP/ru.log" <<'EOF'
[R02BI3AF0E] HPET temporary enable written
[R02BI3AF0E] restore unproven original_reason=counter-stalled
[R02BI3AF0E] BSP-only before INIT
EOF
expect_ok "restore-unproven" bash "$V" --log "$TMP/ru.log" --mode RestoreUnproven

# 11. RestoreUnproven claiming restore readback passed
cp "$TMP/ru.log" "$TMP/ru2.log"
echo "[R02BI3AF0E] HPET restore readback passed" >>"$TMP/ru2.log"
expect_fail "unproven claiming readback" bash "$V" --log "$TMP/ru2.log" --mode RestoreUnproven

# 12. invalid mode
expect_fail "invalid mode" bash "$V" --log "$TMP/ok.log" --mode Bogus

echo
echo "verify-r02bi3af0e self-tests: $pass passed, $fail failed"
[[ "$fail" -eq 0 ]]
