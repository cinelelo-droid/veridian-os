#!/usr/bin/env bash
# validate_phase3.sh — VeridianOS Phase 3 implementation validator (Linux/bash).
#
# Produces a deterministic ASCII verdict over the Phase 3 evidence on branch
# phase3-iommu-realization (base PHASE2_CLOSURE_HEAD 017977a). The output
# contract is implemented byte-identically by tools/validate_phase3.ps1
# (PowerShell 5.1); the two MUST agree, verified by `cmp` at execution time.
#
# Exit code: 0 => VERDICT: PHASE 3 VALIDATION PASS  (all checks PASS)
#            1 => VERDICT: VALIDATION FAIL          (any check FAIL)
#
# Checks (ids appear verbatim in the ps1 twin):
#   1   lineage (branch + PHASE2_CLOSURE_HEAD ancestor)
#   2   sealed refs resolve in MAIN and WT
#   3   frozen/phase4-inflight integrity
#   4   builds rc=0 (default + iommu-program + iommu-program-confirm)
#   5   worktree porcelain clean
#   6   AP_ONLINE_TIMEOUT=250_000 unchanged
#   7   C-10.1 cfg-split audit PASS (no iommu-program in default binary)
#   8   forbidden-token scan (MMIO only in iommu-program-gated modules)
#   9   IOMMU-enabled boots (AMD + Intel roundtrip PASS, zero #PF)
#   10  C-10.2 default-profile marker equivalence
#   11  WS4-CANON-1 boot matrix 23/23 green
#   12  host suite accounting 598/0/1
#   13  fuzz stats 0 crashes + manifest
set -u

WT="$(cd "$(dirname "$0")/.." && pwd)"
MAIN="/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os"
CLOSURE="017977a9f4bf851b96d36b3323e2471c6a7ec2a8"
SEAL_B="4d69764b517be78eac1305c93c4fa8737abf8f5a"
SEAL_E="552c5e7dcd6f4e88de99d3313360ad5a4e56df1f"
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TERM_COLOR=never

fail=0
printf 'VERIDIANOS PHASE 3 VALIDATOR\n'
emit() { printf 'CHECK-%s %s: %s\n' "$1" "$2" "$3"; }
P=PASS
F=FAIL

# --- marker helpers ---------------------------------------------------------
regex_escape() { printf '%s' "$1" | sed 's/[][(){}.*+?^$|\\]/\\&/g'; }
line_exact() { grep -Ec "^$(regex_escape "$2")[[:space:]]*$" "$1" 2>/dev/null; }
# Positive log evidence must be anchored at line start (wave47 forgery
# sweep): a substring match lets one forged echo line carrying every
# marker pass as boot evidence. has_substr is only for absence/forbidden
# checks, which stay fail-closed substring.
has_marker() { awk -v m="$2" 'index($0,m)==1{f=1} END{exit !f}' "$1" 2>/dev/null; }
has_substr() { grep -qF "$2" "$1" 2>/dev/null; }

# --- 1 lineage -------------------------------------------------------------
br=$(git -C "$WT" rev-parse --abbrev-ref HEAD 2>/dev/null)
anc=0
git -C "$WT" merge-base --is-ancestor "$CLOSURE" HEAD 2>/dev/null && anc=1
t=$P; { [ "$br" = "phase3-iommu-realization" ] && [ "$anc" -eq 1 ]; } || { t=$F; fail=1; }
emit "1" "lineage phase3-iommu-realization + closure 017977a ancestor" "$t"

# --- 2 seals (MAIN + WT) ---------------------------------------------------
ok=1
for repo in "$MAIN" "$WT"; do
  s1=$(git -C "$repo" rev-parse refs/seals/r02b-i3b-head 2>/dev/null)
  s2=$(git -C "$repo" rev-parse refs/seals/r02b-i3ar2-evidence 2>/dev/null)
  [ "$s1" = "$SEAL_B" ] || ok=0
  [ "$s2" = "$SEAL_E" ] || ok=0
done
t=$P; [ "$ok" -eq 1 ] || { t=$F; fail=1; }
emit "2" "sealed refs resolve MAIN+WT (r02b-i3b-head, r02b-i3ar2-evidence)" "$t"

# --- 3 frozen/phase4-inflight integrity ------------------------------------
fc=$(git -C "$MAIN" rev-list --count master..frozen/phase4-inflight 2>/dev/null)
fp=$(git -C "$MAIN" show -s --format=%p frozen/phase4-inflight 2>/dev/null)
set -- $fp
npar=$#
isanc=0
git -C "$MAIN" merge-base --is-ancestor frozen/phase4-inflight master 2>/dev/null && isanc=1
t=$P; { [ "$fc" -eq 1 ] && [ "$npar" -eq 1 ] && [ "$isanc" -eq 0 ]; } || { t=$F; fail=1; }
emit "3" "frozen/phase4-inflight single non-merge not-ancestor-of-master" "$t"

# --- 4 builds (default + iommu-program + confirm) --------------------------
b1=0; b2=0; b3=0
( cd "$WT" && CARGO_TARGET_DIR="$WT/target-phase3" cargo build -p veridian-kernel --target x86_64-unknown-none ) >/dev/null 2>&1; b1=$?
( cd "$WT" && CARGO_TARGET_DIR="$WT/target-phase3" cargo build -p veridian-kernel --target x86_64-unknown-none --features iommu-program ) >/dev/null 2>&1; b2=$?
( cd "$WT" && CARGO_TARGET_DIR="$WT/target-phase3" cargo build -p veridian-kernel --target x86_64-unknown-none --features iommu-program,iommu-program-confirm ) >/dev/null 2>&1; b3=$?
t=$P; { [ "$b1" -eq 0 ] && [ "$b2" -eq 0 ] && [ "$b3" -eq 0 ]; } || { t=$F; fail=1; }
emit "4" "no_std builds default + iommu-program + confirm rc=0" "$t"

# --- 5 porcelain -----------------------------------------------------------
porc=$(git -C "$WT" status --porcelain | wc -l)
t=$P; [ "$porc" -eq 0 ] || { t=$F; fail=1; }
emit "5" "worktree porcelain clean" "$t"

# --- 6 AP_ONLINE_TIMEOUT ---------------------------------------------------
a=$(grep -Ec '^const AP_ONLINE_TIMEOUT: BootstrapDuration = BootstrapDuration::from_micros\(250_000\);$' \
     "$WT/kernel/src/arch/x86_64/smp.rs" 2>/dev/null)
t=$P; [ "$a" -ge 1 ] || { t=$F; fail=1; }
emit "6" "AP_ONLINE_TIMEOUT=250_000 unchanged" "$t"

# --- 7 C-10.1 cfg-split audit ----------------------------------------------
audit=0
"$WT/tools/audit_iommu_cfg_split.sh" >/dev/null 2>&1 && audit=1
t=$P; [ "$audit" -eq 1 ] || { t=$F; fail=1; }
emit "7" "C-10.1 cfg-split audit PASS (default has no iommu-program)" "$t"

# --- 8 forbidden-token scan (unsafe/MMIO outside iommu-program gate) -------
# Files in the Phase 3 delta that ADD write_volatile/read_volatile (MMIO) must
# be exactly the gated programming modules (intel_vtd.rs, amd_vi.rs).
mmio_bad=0
while IFS= read -r f; do
  [ -n "$f" ] || continue
  case "$f" in
    */iommu/intel_vtd.rs|*/iommu/amd_vi.rs) ;;
    *) mmio_bad=1 ;;
  esac
done < <(git -C "$WT" diff "$CLOSURE"..HEAD --name-only -- '*.rs' | while read -r f; do
  if git -C "$WT" diff "$CLOSURE"..HEAD -- "$f" | grep '^+' | grep -qE 'write_volatile|read_volatile'; then
    echo "$f"
  fi
done)
# platform port stays forbid(unsafe_code).
fb=$(grep -rc '^#!\[forbid(unsafe_code)\]$' "$WT/kernel/src/platform/mod.rs" "$WT/kernel/src/platform/broker/mod.rs" 2>/dev/null | \
      awk -F: 'BEGIN{s=0} {s+=$2} END{print s}')
t=$P; { [ "$mmio_bad" -eq 0 ] && [ "$fb" -eq 2 ]; } || { t=$F; fail=1; }
emit "8" "forbidden-token MMIO only in iommu-program gate + platform forbid(unsafe_code)" "$t"

# --- 9 IOMMU-enabled boots (AMD + Intel) -----------------------------------
BA="$WT/kernel/logs/phase3/boots"
amd_rt=0; amd_pf=0; intel_rt=0; intel_pf=0
has_marker "$BA/amd/run01.log" '[PHASE3] iommu roundtrip PASS' && amd_rt=1
grep -qE '#PF DEBUG' "$BA/amd/run01.log" 2>/dev/null && amd_pf=1
has_marker "$BA/intel/run01.log" '[PHASE3] iommu roundtrip PASS' && intel_rt=1
grep -qE '#PF DEBUG' "$BA/intel/run01.log" 2>/dev/null && intel_pf=1
te_amd=0; awk 'index($0,"[IOMMU]")==1 && index($0,"te_enabled_units=1"){f=1} END{exit !f}' "$BA/amd/run01.log" 2>/dev/null && te_amd=1
t=$P
{ [ "$amd_rt" -eq 1 ] && [ "$intel_rt" -eq 1 ] && [ "$amd_pf" -eq 0 ] && [ "$intel_pf" -eq 0 ] && [ "$te_amd" -eq 1 ]; } \
  || { t=$F; fail=1; }
emit "9" "IOMMU boots AMD+Intel roundtrip PASS te_enabled_units=1 zero #PF" "$t"

# --- 10 C-10.2 default-profile marker equivalence --------------------------
c102="$BA/c102/run01.log"
m1=0; m2=0; m3=0
has_marker "$c102" '[PHASE2] platform manifest frozen ioapics=1 mask=0x1 installed=true' && m1=1
has_marker "$c102" '[PHASE2] device broker initialized devices=1 ownership-before-userland=true' && m2=1
has_marker "$c102" '[PMM] reservation self-test passed (17 ranges)' && m3=1
t=$P; { [ "$m1" -eq 1 ] && [ "$m2" -eq 1 ] && [ "$m3" -eq 1 ]; } || { t=$F; fail=1; }
emit "10" "C-10.2 default-profile markers identical to Phase 2 closure" "$t"

# --- 11 boot matrix 23/23 --------------------------------------------------
D11="$BA/matrix"
green=$(grep -c '^GREEN ' "$D11/RESULT.txt" 2>/dev/null)
totok=0; grep -q '^matrix-total-green=23/23 rc=0' "$D11/RESULT.txt" 2>/dev/null && totok=1
t=$P; { [ "$green" -eq 23 ] && [ "$totok" -eq 1 ]; } || { t=$F; fail=1; }
emit "11" "WS4-CANON-1 boot matrix 23/23 green" "$t"

# --- 12 host suite accounting ----------------------------------------------
TA="$WT/kernel/logs/phase3/TEST-ACCOUNTING.md"
ta1=0; ta2=0; ta3=0
grep -q '598 passed' "$TA" 2>/dev/null && ta1=1
grep -q '0 failed' "$TA" 2>/dev/null && ta2=1
grep -q '1 ignored' "$TA" 2>/dev/null && ta3=1
t=$P; { [ "$ta1" -eq 1 ] && [ "$ta2" -eq 1 ] && [ "$ta3" -eq 1 ]; } || { t=$F; fail=1; }
emit "12" "host suite accounting 598/0/1" "$t"

# --- 13 fuzz stats + manifest ----------------------------------------------
S13="$WT/kernel/logs/phase3/fuzz"
mok=$( (cd "$S13" && sha256sum -c MANIFEST.sha256) 2>/dev/null | grep -c ': OK$' )
mfail=$( (cd "$S13" && sha256sum -c MANIFEST.sha256) 2>/dev/null | grep -c 'FAILED\|No such file' )
f1=0; grep -q 'zero crash/timeout/leak' "$S13/FUZZ-STATS-PHASE3.md" 2>/dev/null && f1=1
t=$P
{ [ "$mok" -ge 2 ] && [ "$mfail" -eq 0 ] && [ "$f1" -eq 1 ]; } || { t=$F; fail=1; }
emit "13" "fuzz 0 crashes + manifest verified" "$t"

# --- VERDICT + EXIT --------------------------------------------------------
if [ "$fail" -eq 0 ]; then
  printf 'VERDICT: PHASE 3 VALIDATION PASS\n'
  printf 'EXIT: 0\n'
  exit 0
else
  printf 'VERDICT: VALIDATION FAIL\n'
  printf 'EXIT: 1\n'
  exit 1
fi
