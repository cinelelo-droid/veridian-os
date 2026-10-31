#!/usr/bin/env bash
# Synthetic unit tests for tools/verify-r02bi3a-log.sh (a-evid-corr,
# F-EVID-1-6 — the verifier had no self-test leg).
#
# Cover all three modes: correct Success / missing marker / wrong ack
# count / panic-then-success, correct PreInitFallback / armed AP /
# success marker on the fallback path, correct TerminalFailure /
# missing KERNEL PANIC / late Online ack, invalid mode, and the
# attempts=0 BSP-only success shape.
#
# Fixtures are generated in a mktemp dir; no source text, no broad
# token search, no `|| true`.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
V="$ROOT/tools/verify-r02bi3a-log.sh"
TMP=$(mktemp -d /tmp/verify-r02bi3a-tests.XXXXXX)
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
  local f="$1" aps="$2"
  cat >"$f" <<'EOF'
[R02BI3A] bootstrap clock selected clock=invariant-tsc
[R02BI3A] clock frequency validated frequency_hz=3700000002
[R02BI3A] INIT deadline honored
[R02BI3A] SIPI deadline honored
[R02BI3A] AP progress deadlines honored
[R02BI3A] architectural deadline protocol passed
EOF
  for i in $(seq 1 "$aps"); do
    echo "[R02BI2] AP online acknowledged logical_id=$i" >>"$f"
  done
}

# 1. correct Success (3 APs)
write_success "$TMP/s3.log" 3
expect_ok "success attempts=3" bash "$V" --log "$TMP/s3.log" --expected-attempts 3

# 2. missing required marker
write_success "$TMP/miss.log" 3
sed -i '/SIPI deadline honored/d' "$TMP/miss.log"
expect_fail "missing SIPI honored marker" bash "$V" --log "$TMP/miss.log" --expected-attempts 3

# 3. wrong ack count (3 acks but --expected-attempts 2)
write_success "$TMP/wrongcnt.log" 3
expect_fail "wrong ack count" bash "$V" --log "$TMP/wrongcnt.log" --expected-attempts 2

# 4. panic inside a success-shaped log
write_success "$TMP/panic.log" 3
echo "KERNEL PANIC" >>"$TMP/panic.log"
expect_fail "panic in success" bash "$V" --log "$TMP/panic.log" --expected-attempts 3

# 5. attempts=0 BSP-only success (no deadline-honored required)
cat >"$TMP/bsp.log" <<'EOF'
[R02BI3A] bootstrap clock selected clock=invariant-tsc
[R02BI3A] clock frequency validated frequency_hz=3700000002
[R02BI3A] architectural deadline protocol passed
EOF
expect_ok "bsp-only success attempts=0" bash "$V" --log "$TMP/bsp.log" --expected-attempts 0

# 6. correct PreInitFallback
cat >"$TMP/fb.log" <<'EOF'
[R02BI3A] bootstrap clock unavailable reason=hpet-absent
[R02BI3A] BSP-only before INIT
EOF
expect_ok "pre-init fallback" bash "$V" --log "$TMP/fb.log" --mode PreInitFallback

# 7. fallback armed an AP
cp "$TMP/fb.log" "$TMP/fbap.log"
echo "[R02BI2] AP attempt published logical_id=1" >>"$TMP/fbap.log"
expect_fail "fallback armed AP" bash "$V" --log "$TMP/fbap.log" --mode PreInitFallback

# 8. fallback reporting deadline success
cp "$TMP/fb.log" "$TMP/fbok.log"
echo "[R02BI3A] architectural deadline protocol passed" >>"$TMP/fbok.log"
expect_fail "fallback reports success" bash "$V" --log "$TMP/fbok.log" --mode PreInitFallback

# 9. correct TerminalFailure
cat >"$TMP/term.log" <<'EOF'
[R02BI3A] bootstrap timeout classified stage=SIPI
KERNEL PANIC
EOF
expect_ok "terminal failure" bash "$V" --log "$TMP/term.log" --mode TerminalFailure

# 10. terminal without KERNEL PANIC
cat >"$TMP/nopanic.log" <<'EOF'
[R02BI3A] bootstrap timeout classified stage=SIPI
EOF
expect_fail "terminal missing panic" bash "$V" --log "$TMP/nopanic.log" --mode TerminalFailure

# 11. terminal reaching Online
cp "$TMP/term.log" "$TMP/termon.log"
echo "[R02BI2] AP online acknowledged logical_id=1" >>"$TMP/termon.log"
expect_fail "terminal reached Online" bash "$V" --log "$TMP/termon.log" --mode TerminalFailure

# 12. invalid mode
expect_fail "invalid mode" bash "$V" --log "$TMP/s3.log" --mode Bogus

echo
echo "verify-r02bi3a self-tests: $pass passed, $fail failed"
[[ "$fail" -eq 0 ]]
