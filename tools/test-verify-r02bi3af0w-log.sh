#!/usr/bin/env bash
# Synthetic unit tests for tools/verify-r02bi3af0w-log.sh (a-evid-corr,
# F-EVID-1-6 — the verifier was presence-only with no self-test leg;
# success is now order-checked).
#
# Cover: correct success (protocol order), shuffled order, missing
# marker, watchdog rejected, forbidden marker before completion,
# post-completion KERNEL PANIC (warn-only), correct reject +
# contradicted rejects, invalid mode.
#
# Fixtures are generated in a mktemp dir; no source text, no broad
# token search, no `|| true`.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
V="$ROOT/tools/verify-r02bi3af0w-log.sh"
TMP=$(mktemp -d /tmp/verify-r02bi3af0w-tests.XXXXXX)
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
[R02BI3AF0W] FADT validated
[R02BI3AF0W] PM timer descriptor validated
[R02BI3AF0W] PM timer access prepared
[R02BI3AF0W] PM timer width validated
[R02BI3AF0W] PM timer progress observed
[R02BI3AF0W] PM timer watchdog ready
[R02BI3AF0W] prerequisite protocol passed
EOF
}

# 1. correct success
write_success "$TMP/ok.log"
expect_ok "f0w success" bash "$V" --log "$TMP/ok.log" --mode success

# 2. shuffled order — passed before watchdog ready
write_success "$TMP/shuf.log"
sed -i '/prerequisite protocol passed/d' "$TMP/shuf.log"
sed -i '/FADT validated/a [R02BI3AF0W] prerequisite protocol passed' "$TMP/shuf.log"
expect_fail "shuffled order rejected" bash "$V" --log "$TMP/shuf.log" --mode success

# 3. missing marker
write_success "$TMP/miss.log"
sed -i '/PM timer width validated/d' "$TMP/miss.log"
expect_fail "missing width marker" bash "$V" --log "$TMP/miss.log" --mode success

# 4. watchdog rejected inside success log
write_success "$TMP/rej.log"
echo "[R02BI3AF0W] watchdog rejected reason=test" >>"$TMP/rej.log"
expect_fail "rejection in success" bash "$V" --log "$TMP/rej.log" --mode success

# 5. forbidden marker before completion
write_success "$TMP/forb.log"
sed -i '/PM timer progress observed/i HPET write attempted' "$TMP/forb.log"
expect_fail "HPET write before passed" bash "$V" --log "$TMP/forb.log" --mode success

# 6. KERNEL PANIC after completion — warn only
write_success "$TMP/postpanic.log"
echo "KERNEL PANIC" >>"$TMP/postpanic.log"
expect_ok "post-completion panic warn-only" bash "$V" --log "$TMP/postpanic.log" --mode success

# 7. correct reject
cat >"$TMP/rej2.log" <<'EOF'
[R02BI3AF0W] watchdog rejected reason=pm-timer-stalled
[R02BI3AF0W] BSP-only before INIT
EOF
expect_ok "reject" bash "$V" --log "$TMP/rej2.log" --mode reject

# 8. reject claiming protocol passed
cp "$TMP/rej2.log" "$TMP/rej3.log"
echo "[R02BI3AF0W] prerequisite protocol passed" >>"$TMP/rej3.log"
expect_fail "reject claiming pass" bash "$V" --log "$TMP/rej3.log" --mode reject

# 9. reject with forbidden INIT_SENT
cp "$TMP/rej2.log" "$TMP/rej4.log"
echo "INIT_SENT" >>"$TMP/rej4.log"
expect_fail "reject with INIT_SENT" bash "$V" --log "$TMP/rej4.log" --mode reject

# 10. reject missing BSP-only
cat >"$TMP/rej5.log" <<'EOF'
[R02BI3AF0W] watchdog rejected reason=pm-timer-stalled
EOF
expect_fail "reject missing BSP-only" bash "$V" --log "$TMP/rej5.log" --mode reject

# 11. invalid mode
expect_fail "invalid mode" bash "$V" --log "$TMP/ok.log" --mode bogus

echo
echo "verify-r02bi3af0w self-tests: $pass passed, $fail failed"
[[ "$fail" -eq 0 ]]
