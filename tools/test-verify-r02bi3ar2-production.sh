#!/usr/bin/env bash
# Synthetic unit tests for tools/verify-r02bi3ar2-production.sh
# (a-evid-corr, F-EVID-1-6 — the verifier had no self-test leg).
#
# Cover all four profiles: correct marker sets, missing markers,
# forbidden markers, the qemu-system kill-notice filter, and the
# unknown-profile path.
#
# Fixtures are generated in a mktemp dir; no source text, no broad
# token search, no `|| true`.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
V="$ROOT/tools/verify-r02bi3ar2-production.sh"
TMP=$(mktemp -d /tmp/verify-r02bi3ar2prod-tests.XXXXXX)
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

# --- r01c2-smp-migration -------------------------------------------------
# 1. correct (documented reachable state: fixture registered)
cat >"$TMP/c2.log" <<'EOF'
[R01C2] fixture registered
EOF
expect_ok "r01c2 fixture" bash "$V" --log "$TMP/c2.log" --profile r01c2-smp-migration

# 2. fixture + panic
cp "$TMP/c2.log" "$TMP/c2p.log"
echo "KERNEL PANIC" >>"$TMP/c2p.log"
expect_fail "r01c2 panic" bash "$V" --log "$TMP/c2p.log" --profile r01c2-smp-migration

# 3. fixture missing
echo "boot noise" >"$TMP/c2m.log"
expect_fail "r01c2 missing fixture" bash "$V" --log "$TMP/c2m.log" --profile r01c2-smp-migration

# --- r01d-tlb-ack-runtime ------------------------------------------------
write_r01d() {
  cat >"$1" <<'EOF'
[R01D] local shootdown passed
[R01D] two-cpu acknowledged shootdown passed
[R01D] stale translation eliminated
[R01D] duplicate and stale acknowledgments contained
[R01D] fixture reclaim occurred after acknowledged completion
[R01D] concurrent requests serialized safely
[R01D] all TLB acknowledgment tests passed
EOF
}
# 4. correct
write_r01d "$TMP/d.log"
expect_ok "r01d runtime" bash "$V" --log "$TMP/d.log" --profile r01d-tlb-ack-runtime

# 5. missing a marker
sed '/stale translation eliminated/d' "$TMP/d.log" > "$TMP/dm.log"
expect_fail "r01d missing marker" bash "$V" --log "$TMP/dm.log" --profile r01d-tlb-ack-runtime

# 6. forbidden TimedOut
cp "$TMP/d.log" "$TMP/dt.log"
echo "[R01D] request 4 TimedOut" >>"$TMP/dt.log"
expect_fail "r01d TimedOut" bash "$V" --log "$TMP/dt.log" --profile r01d-tlb-ack-runtime

# --- r01d-tlb-ack-timeout ------------------------------------------------
# 7. correct
cat >"$TMP/dto.log" <<'EOF'
[R01D] timeout prevented unsafe reclamation
[R01D] controlled timeout leaves reclamation forbidden; halting by contract
KERNEL PANIC
EOF
expect_ok "r01d timeout" bash "$V" --log "$TMP/dto.log" --profile r01d-tlb-ack-timeout

# 8. missing KERNEL PANIC
sed '/KERNEL PANIC/d' "$TMP/dto.log" > "$TMP/dto2.log"
expect_fail "r01d timeout missing panic" bash "$V" --log "$TMP/dto2.log" --profile r01d-tlb-ack-timeout

# --- r01e-tcb-pf-diagnostic ----------------------------------------------
write_r01e() {
  cat >"$1" <<'EOF'
[R01E] TCB mapping validated
[R01E] TCB entered Ring 3
[R01E] TCB payload completed
[R01E] subsequent userland boot passed
[R01E] base boot stabilization passed
[llm_agent] Booting...
[vision_agent] Booting...
EOF
}
# 9. correct
write_r01e "$TMP/e.log"
expect_ok "r01e base boot" bash "$V" --log "$TMP/e.log" --profile r01e-tcb-pf-diagnostic

# 10. forbidden #PF
cp "$TMP/e.log" "$TMP/epf.log"
echo "#PF at 0xdeadbeef" >>"$TMP/epf.log"
expect_fail "r01e #PF" bash "$V" --log "$TMP/epf.log" --profile r01e-tcb-pf-diagnostic

# 11. qemu-system kill-notice is filtered (harness artifact, not kernel)
write_r01e "$TMP/eq.log"
echo 'qemu-system-x86_64: terminating on signal 15 (timeout)' >>"$TMP/eq.log"
expect_ok "qemu kill-notice filtered" bash "$V" --log "$TMP/eq.log" --profile r01e-tcb-pf-diagnostic

# 12. unknown profile
expect_fail "unknown profile" bash "$V" --log "$TMP/e.log" --profile bogus-profile

echo
echo "verify-r02bi3ar2-production self-tests: $pass passed, $fail failed"
[[ "$fail" -eq 0 ]]
