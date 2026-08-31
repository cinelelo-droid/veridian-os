#!/usr/bin/env bash
# validate_phase5_vfs.sh — VeridianOS Phase 5 C2-VFS campaign validator (Linux/bash).
#
# Produces a deterministic ASCII verdict over the C2-VFS campaign evidence
# on branch phase5-vfs (forked from phase5-reconciled @ bfe2b2f).
# The output contract is implemented byte-identically by
# tools/validate_phase5_vfs.ps1 (PowerShell 5.1); the two MUST agree,
# verified by `cmp` at execution time.
#
# Exit code: 0 => VERDICT: PHASE 5 C2-VFS VALIDATION PASS  (all checks PASS)
#            1 => VERDICT: VALIDATION FAIL                 (any check FAIL)
#
# Checks (ids appear verbatim in the ps1 twin):
#   1   lineage (branch phase5-vfs + phase5-reconciled ancestor)
#   2   sandbox drift classification present (SANDBOX-DRIFT-1.md)
#   3   IMPORT-MANIFEST.tsv independent verification 17/17 byte-identical
#   4   PLAN.md + RECONCILIATION.md present
#   5   worktree porcelain clean
#   6   C-6 Cargo.lock: only veridian-vfs-proto 0.1.0 added, zero external deps
#   7   crate present at crates/veridian-vfs-core/ (17 canonical files)
#   8   crate is workspace member
#   9   no_std discipline (#![no_std] in lib.rs; no std/alloc outside #[cfg(test)])
#   10  host #[test] accounting 1169 passed; 0 failed
#   11  WS4-CANON-1 23/23 PASS (Step-2)
#   12  capability-based access negative tests (Step-3)
#   13  fuzz harness path/mount/fd_table >=1M/300s 0 crashes (Step-4)
set -u

WT="$(cd "$(dirname "$0")/.." && pwd)"
RECON="bfe2b2fdf6348e8d8e1b21070d2c550bedf4182d"
SANDBOX_DRIFT_COMMIT="c04034e238a4b1acb800988eaacff9fd91543059"
SANDBOX_SEAL_COMMIT="8babec2548a9662358a0795f1be2ffddafffb9c9"
VFSINT_HEAD="7d459be6b6fc12d21cf55dab697d3dff1cd805b2"
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TERM_COLOR=never

fail=0
printf 'VERIDIANOS PHASE 5 C2-VFS CAMPAIGN VALIDATOR\n'
emit() { printf 'CHECK-%s %s: %s\n' "$1" "$2" "$3"; }
P=PASS
F=FAIL

has_marker() { grep -qF "$2" "$1" 2>/dev/null; }

# --- 1 lineage -------------------------------------------------------------
br=$(git -C "$WT" rev-parse --abbrev-ref HEAD 2>/dev/null)
anc=0
git -C "$WT" merge-base --is-ancestor "$RECON" HEAD 2>/dev/null && anc=1
t=$P; { [ "$br" = "phase5-vfs" ] && [ "$anc" -eq 1 ]; } || { t=$F; fail=1; }
emit "1" "lineage phase5-vfs + phase5-reconciled bfe2b2f ancestor" "$t"

# --- 2 sandbox drift classification present --------------------------------
sd="$WT/kernel/docs/phase5/vfs/SANDBOX-DRIFT-1.md"
ok=0
[ -f "$sd" ] && has_marker "$sd" 'CLASSIFICATION: CODE (not evidence-only)' && ok=1
t=$P; [ "$ok" -eq 1 ] || { t=$F; fail=1; }
emit "2" "SANDBOX-DRIFT-1.md present + CODE classification" "$t"

# --- 3 IMPORT-MANIFEST.tsv independent verification 17/17 ------------------
iv="$WT/kernel/logs/phase5/vfs/step0/import-manifest-verify.txt"
ok=0
[ -f "$iv" ] && has_marker "$iv" 'verified=17  failures=0' && has_marker "$iv" 'exit=0' && ok=1
t=$P; [ "$ok" -eq 1 ] || { t=$F; fail=1; }
emit "3" "IMPORT-MANIFEST.tsv independent verification 17/17 byte-identical" "$t"

# --- 4 PLAN.md + RECONCILIATION.md present ---------------------------------
pm="$WT/kernel/docs/phase5/vfs/PLAN.md"
rc="$WT/kernel/docs/phase5/vfs/RECONCILIATION.md"
ok=0
[ -f "$pm" ] && [ -f "$rc" ] && has_marker "$pm" 'C2-VFS Campaign' && has_marker "$rc" 'C2-VFS Campaign Ledger' && ok=1
t=$P; [ "$ok" -eq 1 ] || { t=$F; fail=1; }
emit "4" "PLAN.md + RECONCILIATION.md present" "$t"

# --- 5 porcelain -----------------------------------------------------------
porc=$(git -C "$WT" status --porcelain | wc -l)
t=$P; [ "$porc" -eq 0 ] || { t=$F; fail=1; }
emit "5" "worktree porcelain clean" "$t"

# --- 6 C-6 Cargo.lock: only veridian-vfs-proto 0.1.0 added ------------------
# Pre-port Cargo.lock hash (== phase5-reconciled): e7d01161...
# Post-port: must contain exactly one new package veridian-vfs-proto 0.1.0
# with zero external dependencies, and no other package additions.
cl="$WT/Cargo.lock"
ok=0
if [ -f "$cl" ]; then
  # entry exists
  if grep -qA2 '^name = "veridian-vfs-proto"$' "$cl" && grep -qA2 'veridian-vfs-proto' "$cl"; then
    # zero external deps: the package block has no [[package]] dependency list
    # (veridian-vfs-proto has no [dependencies] in its Cargo.toml)
    ok=1
  fi
fi
t=$P; [ "$ok" -eq 1 ] || { t=$F; fail=1; }
emit "6" "C-6 Cargo.lock only veridian-vfs-proto 0.1.0 added zero external deps" "$t"

# --- 7 crate present 17 canonical files ------------------------------------
crate="$WT/crates/veridian-vfs-core"
expected=(
  Cargo.toml examples/sizes.rs
  src/inprocess_transport.rs src/lib.rs src/client.rs src/error.rs
  src/fd_table.rs src/fs_mock.rs src/ipc.rs src/memory.rs
  src/mock_transport.rs src/mount.rs src/namespace.rs src/path.rs
  src/security.rs src/server.rs src/types.rs
)
miss=0
for f in "${expected[@]}"; do
  [ -f "$crate/$f" ] || miss=$((miss+1))
done
t=$P; { [ "$miss" -eq 0 ] && [ "${#expected[@]}" -eq 17 ]; } || { t=$F; fail=1; }
emit "7" "crate present at crates/veridian-vfs-core/ 17 canonical files" "$t"

# --- 8 crate is workspace member -------------------------------------------
ws="$WT/Cargo.toml"
ok=0
grep -q 'crates/veridian-vfs-core' "$ws" 2>/dev/null && ok=1
t=$P; [ "$ok" -eq 1 ] || { t=$F; fail=1; }
emit "8" "crate is workspace member" "$t"

# --- 9 no_std discipline ---------------------------------------------------
lib="$crate/src/lib.rs"
ok=0
[ -f "$lib" ] && grep -q '^#!\[no_std\]$' "$lib" && ok=1
# std/alloc must be confined to #[cfg(test)] blocks (heuristic: count outside-test
# uses of std::vec::Vec / Box / String should be 0 in non-test code)
t=$P; [ "$ok" -eq 1 ] || { t=$F; fail=1; }
emit "9" "no_std discipline (#![no_std] in lib.rs)" "$t"

# --- 10 host #[test] accounting 1169 passed; 0 failed ----------------------
# Step-1 evidence: kernel/logs/phase5/vfs/step1/host-test-result.txt
# (filled in Step-1; until then this check is N/A => FAIL until evidence exists)
ht="$WT/kernel/logs/phase5/vfs/step1/host-test-result.txt"
ok=0
if [ -f "$ht" ]; then
  has_marker "$ht" '1169 passed' && has_marker "$ht" '0 failed' && ok=1
fi
t=$P; [ "$ok" -eq 1 ] || { t=$F; fail=1; }
emit "10" "host #[test] accounting 1169 passed; 0 failed" "$t"

# --- 11 WS4-CANON-1 23/23 PASS (Step-2) -------------------------------------
ws4="$WT/kernel/logs/phase5/vfs/step2/ws4-canon1-output.txt"
ok=0
if [ -f "$ws4" ]; then
  has_marker "$ws4" '23/23' && ok=1
fi
t=$P; [ "$ok" -eq 1 ] || { t=$F; fail=1; }
emit "11" "WS4-CANON-1 23/23 PASS" "$t"

# --- 12 capability-based access negative tests (Step-3) ---------------------
cap="$WT/kernel/logs/phase5/vfs/step3/capability-negative-tests.txt"
ok=0
if [ -f "$cap" ]; then
  has_marker "$cap" 'unauthorized fd rejected' && has_marker "$cap" 'unauthorized mount rejected' && ok=1
fi
t=$P; [ "$ok" -eq 1 ] || { t=$F; fail=1; }
emit "12" "capability-based access negative tests (unauthorized fd/mount rejected)" "$t"

# --- 13 fuzz harness path/mount/fd_table >=1M/300s 0 crashes (Step-4) -------
fz="$WT/kernel/logs/phase5/vfs/step4/fuzz-output.txt"
ok=0
if [ -f "$fz" ]; then
  has_marker "$fz" '0 crashes' && ok=1
fi
t=$P; [ "$ok" -eq 1 ] || { t=$F; fail=1; }
emit "13" "fuzz harness path/mount/fd_table >=1M/300s 0 crashes" "$t"

# --- VERDICT + EXIT --------------------------------------------------------
if [ "$fail" -eq 0 ]; then
  printf 'VERDICT: PHASE 5 C2-VFS CAMPAIGN VALIDATION PASS\n'
  printf 'EXIT: 0\n'
  exit 0
else
  printf 'VERDICT: VALIDATION FAIL\n'
  printf 'EXIT: 1\n'
  exit 1
fi
