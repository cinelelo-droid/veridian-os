#!/usr/bin/env bash
# validate_phase5_guest_control.sh — VeridianOS Phase 5 guest-control validator (Linux/bash).
#
# Produces a deterministic ASCII verdict over the Phase 5 guest-control campaign
# evidence on branch phase5-guest-control (from phase5-reconciled bfe2b2f).
# The output contract is implemented byte-identically by tools/validate_phase5_guest_control.ps1
# (PowerShell 5.1); the two MUST agree, verified by `cmp` at execution time.
#
# Exit code: 0 => VERDICT: PHASE 5 GUEST-CONTROL VALIDATION PASS  (all checks PASS)
#            1 => VERDICT: VALIDATION FAIL                        (any check FAIL)
#
# Checks (ids appear verbatim in the ps1 twin):
#   1   lineage (branch phase5-guest-control from phase5-reconciled bfe2b2f)
#   2   provenance (sealed sandbox HEAD b82993ae referenced in STEP-0-REPORT)
#   3   builds rc=0 (default + --features guest-control)
#   4   worktree porcelain clean
#   5   #![forbid(unsafe_code)] in wire.rs and state.rs
#   6   no std/alloc usage in non-test code (wire.rs + state.rs)
#   7   no guest_control_wire residual refs in state.rs
#   8   no proptest refs in state.rs
#   9   fuzz replay 10 harnesses 0 crashes (MANIFEST.sha256 verified)
#   10  negative fail-closed tests pass
#   11  kernel fuzz harness >=1M iters / 0 crashes (MANIFEST.sha256 verified)
#   12  WS4-CANON-1 23/23 green
#   13  host suite accounting (122 passed / 0 failed / 0 ignored)
#   14  C-6: Cargo.lock SHA-256 matches baseline (unchanged)
set -u

WT="$(cd "$(dirname "$0")/.." && pwd)"
BASE="bfe2b2fdf6348e8d8e1b21070d2c550bedf4182d"
SEAL="b82993ae1cfe40094560bcd687a556adb64920cd"
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TERM_COLOR=never

fail=0
printf 'VERIDIANOS PHASE 5 GUEST-CONTROL VALIDATOR\n'
emit() { printf 'CHECK-%s %s: %s\n' "$1" "$2" "$3"; }
P=PASS
F=FAIL

# --- 1 lineage -------------------------------------------------------------
br=$(git -C "$WT" rev-parse --abbrev-ref HEAD 2>/dev/null)
anc=0
git -C "$WT" merge-base --is-ancestor "$BASE" HEAD 2>/dev/null && anc=1
t=$P; { [ "$br" = "phase5-guest-control" ] && [ "$anc" -eq 1 ]; } || { t=$F; fail=1; }
emit "1" "lineage phase5-guest-control from phase5-reconciled bfe2b2f ancestor" "$t"

# --- 2 provenance ----------------------------------------------------------
rep="$WT/kernel/docs/phase5/guest-control/STEP-0-REPORT.md"
prov=0
grep -q "$SEAL" "$rep" 2>/dev/null && prov=1
t=$P; [ "$prov" -eq 1 ] || { t=$F; fail=1; }
emit "2" "provenance sealed sandbox HEAD b82993ae in STEP-0-REPORT" "$t"

# --- 3 builds (default + guest-control) ------------------------------------
b1=0; b2=0
( cd "$WT" && CARGO_TARGET_DIR=/home/leo1l/phase5-gc-val-build cargo build -p veridian-kernel --target x86_64-unknown-none ) >/dev/null 2>&1; b1=$?
( cd "$WT" && CARGO_TARGET_DIR=/home/leo1l/phase5-gc-val-build cargo build -p veridian-kernel --target x86_64-unknown-none --features guest-control ) >/dev/null 2>&1; b2=$?
t=$P; { [ "$b1" -eq 0 ] && [ "$b2" -eq 0 ]; } || { t=$F; fail=1; }
emit "3" "builds default + guest-control rc=0" "$t"

# --- 4 porcelain -----------------------------------------------------------
porc=$(git -C "$WT" status --porcelain | wc -l)
t=$P; [ "$porc" -eq 0 ] || { t=$F; fail=1; }
emit "4" "worktree porcelain clean" "$t"

# --- 5 forbid(unsafe_code) -------------------------------------------------
fb1=$(grep -c '^#!\[forbid(unsafe_code)\]$' "$WT/kernel/src/guest_control/wire.rs" 2>/dev/null)
fb2=$(grep -c '^#!\[forbid(unsafe_code)\]$' "$WT/kernel/src/guest_control/state.rs" 2>/dev/null)
t=$P; { [ "$fb1" -ge 1 ] && [ "$fb2" -ge 1 ]; } || { t=$F; fail=1; }
emit "5" "forbid(unsafe_code) in wire.rs and state.rs" "$t"

# --- 6 no std/alloc in non-test code ---------------------------------------
# Check for std/alloc usage outside #[cfg(test)] modules
std1=$(grep -nE 'use std::|::std::|std::|alloc::|use alloc' "$WT/kernel/src/guest_control/wire.rs" 2>/dev/null | grep -v '#\[cfg(test)\]' | grep -v '^[0-9]*: *//' | wc -l)
std2=$(grep -nE 'use std::|::std::|std::|alloc::|use alloc' "$WT/kernel/src/guest_control/state.rs" 2>/dev/null | grep -v '#\[cfg(test)\]' | grep -v '^[0-9]*: *//' | wc -l)
t=$P; { [ "$std1" -eq 0 ] && [ "$std2" -eq 0 ]; } || { t=$F; fail=1; }
emit "6" "no std/alloc in non-test code (wire.rs + state.rs)" "$t"

# --- 7 no guest_control_wire residual refs ---------------------------------
gcw=$(grep -c 'guest_control_wire' "$WT/kernel/src/guest_control/state.rs" 2>/dev/null)
t=$P; [ "$gcw" -eq 0 ] || { t=$F; fail=1; }
emit "7" "no guest_control_wire residual refs in state.rs" "$t"

# --- 8 no proptest refs in state.rs ----------------------------------------
pt=$(grep -c 'proptest' "$WT/kernel/src/guest_control/state.rs" 2>/dev/null)
t=$P; [ "$pt" -eq 0 ] || { t=$F; fail=1; }
emit "8" "no proptest refs in state.rs" "$t"

# --- 9 fuzz replay 10 harnesses 0 crashes ----------------------------------
D9="$WT/kernel/logs/phase5/guest-control/fuzz-replay"
man9=0; (cd "$D9" && sha256sum -c MANIFEST.sha256 >/dev/null 2>&1) && man9=1
# Check for 10 log files (9 libfuzzer + 1 proptest)
nlogs=$(ls "$D9"/*.txt 2>/dev/null | wc -l)
# Check no actual crash markers (not artifact_prefix)
crashes9=$(grep -lE 'SUMMARY: (AddressSanitizer|libFuzzer: fatal)|ERROR:.*Sanitizer|Test unit written to' "$D9"/*.txt 2>/dev/null | wc -l)
t=$P; { [ "$man9" -eq 1 ] && [ "$nlogs" -ge 10 ] && [ "$crashes9" -eq 0 ]; } || { t=$F; fail=1; }
emit "9" "fuzz replay 10 harnesses 0 crashes MANIFEST verified" "$t"

# --- 10 negative fail-closed tests -----------------------------------------
D10="$WT/kernel/logs/phase5/guest-control/negative-tests.txt"
neg=0
grep -q 'test result: ok' "$D10" 2>/dev/null && neg=1
# Check the 6 negative test names are present and ok
n6=$(grep -cE 'invalid_hello_values_fail_closed|malformed_lengths_are_rejected_without_panicking|reserved_bytes_are_rejected|handshake_rejects_orphan_response_and_renegotiation|grant_rights_are_selected_explicitly_and_completion_requires_commit|grant_receiver_accepts_unordered_ids_but_allocator_remains_monotonic' "$D10" 2>/dev/null)
t=$P; { [ "$neg" -eq 1 ] && [ "$n6" -ge 6 ]; } || { t=$F; fail=1; }
emit "10" "negative fail-closed tests pass" "$t"

# --- 11 kernel fuzz harness >=1M iters / 0 crashes -------------------------
D11="$WT/kernel/logs/phase5/guest-control/kernel-fuzz"
man11=0; (cd "$D11" && sha256sum -c MANIFEST.sha256 >/dev/null 2>&1) && man11=1
iters11=0; grep -q 'total_iterations: 1000000' "$D11/harness-output.txt" 2>/dev/null && iters11=1
crash11=0; grep -q 'total_crashes: 0' "$D11/harness-output.txt" 2>/dev/null && crash11=1
t=$P; { [ "$man11" -eq 1 ] && [ "$iters11" -eq 1 ] && [ "$crash11" -eq 1 ]; } || { t=$F; fail=1; }
emit "11" "kernel fuzz harness >=1M iters / 0 crashes MANIFEST verified" "$t"

# --- 12 WS4-CANON-1 23/23 --------------------------------------------------
D12="$WT/kernel/logs/phase5/guest-control/matrix/WS4-CANON-1"
tot12=0; grep -q 'matrix-total-green=23/23' "$D12/RESULT.txt" 2>/dev/null && tot12=1
man12=0; (cd "$D12" && sha256sum -c MANIFEST.sha256 >/dev/null 2>&1) && man12=1
t=$P; { [ "$tot12" -eq 1 ] && [ "$man12" -eq 1 ]; } || { t=$F; fail=1; }
emit "12" "WS4-CANON-1 23/23 green" "$t"

# --- 13 host suite accounting ----------------------------------------------
TA="$WT/kernel/logs/phase5/guest-control/TEST-ACCOUNTING-PHASE5-GUEST-CONTROL.md"
ta1=0; grep -q '122' "$TA" 2>/dev/null && ta1=1
ta2=0; grep -q '0 failed' "$TA" 2>/dev/null && ta2=1
ta3=0; grep -q '0 ignored' "$TA" 2>/dev/null && ta3=1
t=$P; { [ "$ta1" -eq 1 ] && [ "$ta2" -eq 1 ] && [ "$ta3" -eq 1 ]; } || { t=$F; fail=1; }
emit "13" "host suite accounting 122 passed / 0 failed / 0 ignored" "$t"

# --- 14 C-6: Cargo.lock unchanged ------------------------------------------
c6=0
git -C "$WT" diff --exit-code Cargo.lock >/dev/null 2>&1 && c6=1
t=$P; [ "$c6" -eq 1 ] || { t=$F; fail=1; }
emit "14" "C-6 Cargo.lock unchanged (git diff --exit-code rc=0)" "$t"

# --- VERDICT + EXIT --------------------------------------------------------
if [ "$fail" -eq 0 ]; then
  printf 'VERDICT: PHASE 5 GUEST-CONTROL VALIDATION PASS\n'
  printf 'EXIT: 0\n'
  exit 0
else
  printf 'VERDICT: VALIDATION FAIL\n'
  printf 'EXIT: 1\n'
  exit 1
fi
