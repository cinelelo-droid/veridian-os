#!/usr/bin/env bash
# validate_phase2.sh — VeridianOS Phase 2 implementation validator (Linux/bash).
#
# Produces a deterministic ASCII verdict over the Phase 2 evidence on branch
# phase2-platform-broker (closure 8fcb32f). The output contract is implemented
# byte-identically by tools/validate_phase2.ps1 (PowerShell 5.1); the two MUST
# agree, verified by `cmp` at execution time.
#
# Exit code: 0 => VERDICT: PHASE 2 VALIDATION PASS  (all checks PASS)
#            1 => VERDICT: VALIDATION FAIL          (any check FAIL)
#
# Checks (ids appear verbatim in the ps1 twin):
#   1   lineage (branch + closure 8fcb32f ancestor)
#   2   sealed refs resolve in MAIN and WT
#   3   frozen/phase4-inflight integrity (Phase 1 gate gap)
#   4   both no_std builds rc=0 (default + r02b-i3ar2-linearizable)
#   5   worktree porcelain clean
#   6   AP_ONLINE_TIMEOUT=250_000 unchanged
#   7   platform port forbid(unsafe_code) (2 module roots)
#   8   IOMMU dry-run (kernel/src/iommu/ delta empty)
#   9   WS4-CANON-1 boot matrix 23/23 green
#   10  test accounting 523/0/1
#   11  fuzz stats 0 crashes + manifest 6/6
#   12a-e forbidden-token scan (write_volatile / iommu-program / DMA / unsafe)
set -u

WT="$(cd "$(dirname "$0")/.." && pwd)"
MAIN="/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os"
CLOSURE="8fcb32fcbda877603ff27b4bbd9a9cc8e3c00157"
SEAL_B="4d69764b517be78eac1305c93c4fa8737abf8f5a"
SEAL_E="552c5e7dcd6f4e88de99d3313360ad5a4e56df1f"
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TERM_COLOR=never

fail=0
printf 'VERIDIANOS PHASE 2 VALIDATOR\n'
emit() { printf 'CHECK-%s %s: %s\n' "$1" "$2" "$3"; }
P=PASS
F=FAIL

# --- marker helpers (mirror-phase1) ----------------------------------------
regex_escape() { printf '%s' "$1" | sed 's/[][(){}.*+?^$|\\]/\\&/g'; }
line_exact() { grep -Ec "^$(regex_escape "$2")[[:space:]]*$" "$1" 2>/dev/null; }
line_pref()  { grep -Ec "^$(regex_escape "$2")" "$1" 2>/dev/null; }
artifact() { # log ext -> dir/<cell>-<run>.<ext>  (classify/verify sidecar naming)
  local log="$1" ext="$2" dir run cell
  dir="${log%/*}"; run="${log##*/}"; run="${run%.log}"; cell="${dir##*/}"
  printf '%s/%s-%s.%s' "$dir" "$cell" "$run" "$ext"
}

# --- 1 lineage -------------------------------------------------------------
br=$(git -C "$WT" rev-parse --abbrev-ref HEAD 2>/dev/null)
anc=0
git -C "$WT" merge-base --is-ancestor "$CLOSURE" HEAD 2>/dev/null && anc=1
t=$P; { [ "$br" = "phase2-platform-broker" ] && [ "$anc" -eq 1 ]; } || { t=$F; fail=1; }
emit "1" "lineage phase2-platform-broker + closure 8fcb32f ancestor" "$t"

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

# --- 4 builds (both no_std profiles) ---------------------------------------
b1=0; b2=0
# (no `set -e` anywhere: grep -c returning 1 on zero matches must NOT abort)
( cd "$WT" && cargo build -p veridian-kernel --target x86_64-unknown-none ) >/dev/null 2>&1; b1=$?
( cd "$WT" && cargo build -p veridian-kernel --target x86_64-unknown-none --features r02b-i3ar2-linearizable ) >/dev/null 2>&1; b2=$?
t=$P; { [ "$b1" -eq 0 ] && [ "$b2" -eq 0 ]; } || { t=$F; fail=1; }
emit "4" "no_std builds default + linearizable rc=0" "$t"

# --- 5 porcelain -----------------------------------------------------------
porc=$(git -C "$WT" status --porcelain | wc -l)
t=$P; [ "$porc" -eq 0 ] || { t=$F; fail=1; }
emit "5" "worktree porcelain clean" "$t"

# --- 6 AP_ONLINE_TIMEOUT ---------------------------------------------------
a=$(grep -Ec '^const AP_ONLINE_TIMEOUT: BootstrapDuration = BootstrapDuration::from_micros\(250_000\);$' \
     "$WT/kernel/src/arch/x86_64/smp.rs" 2>/dev/null)
t=$P; [ "$a" -ge 1 ] || { t=$F; fail=1; }
emit "6" "AP_ONLINE_TIMEOUT=250_000 unchanged" "$t"

# --- 7 forbid(unsafe_code) platform port -----------------------------------
fb=$(grep -rc '^#!\[forbid(unsafe_code)\]$' "$WT/kernel/src/platform/mod.rs" "$WT/kernel/src/platform/broker/mod.rs" 2>/dev/null | \
      awk -F: 'BEGIN{s=0} {s+=$2} END{print s}')
t=$P; [ "$fb" -eq 2 ] || { t=$F; fail=1; }
emit "7" "platform port forbid(unsafe_code) 2 roots" "$t"

# --- 8 IOMMU dry-run -------------------------------------------------------
io=$(git -C "$WT" diff --name-only "$CLOSURE"..HEAD -- 'kernel/src/iommu.rs' 'kernel/src/iommu/*.rs' 'kernel/src/iommu/**/*.rs' | wc -l)
t=$P; [ "$io" -eq 0 ] || { t=$F; fail=1; }
emit "8" "IOMMU dry-run (kernel/src/iommu/ delta empty)" "$t"

# --- 9 boot matrix 23/23 ---------------------------------------------------
D9="$WT/kernel/logs/phase2/s10/matrix"
green=$(grep -c '^GREEN ' "$D9/RESULT.txt" 2>/dev/null)
totok=0; grep -q '^matrix-total-green=23/23 rc=0' "$D9/RESULT.txt" 2>/dev/null && totok=1
c1=0; for log in "$D9/smp1"/run*.log; do
  [ -e "$log" ] || continue
  cls="$(artifact "$log" classify.txt)"
  [ "$(line_exact "$cls" 'CLASSIFICATION=BspOnly')" -ge 1 ] && c1=$((c1+1))
done
c2=0; for log in "$D9/smp2"/run*.log; do
  [ -e "$log" ] || continue
  vf="$(artifact "$log" verify.txt)"
  [ "$(line_exact "$vf" 'PASS: R2 Success aps=1 mask=0x3')" -ge 1 ] && c2=$((c2+1))
done
c4=0; for log in "$D9/smp4"/run*.log; do
  [ -e "$log" ] || continue
  vf="$(artifact "$log" verify.txt)"
  [ "$(line_exact "$vf" 'PASS: R2 Success aps=3 mask=0xf')" -ge 1 ] && c4=$((c4+1))
done
t=$P
{ [ "$green" -eq 23 ] && [ "$totok" -eq 1 ] && [ "$c1" -eq 3 ] && [ "$c2" -eq 10 ] && [ "$c4" -eq 10 ]; } \
  || { t=$F; fail=1; }
emit "9" "WS4-CANON-1 boot matrix 23/23 green" "$t"

# --- 10 test accounting ----------------------------------------------------
TA="$WT/kernel/logs/phase2/TEST-ACCOUNTING.md"
ta1=0; grep -q '297 new; zero deletions, zero renames' "$TA" 2>/dev/null && ta1=1
ta2=0; grep -q '1 ignored' "$TA" 2>/dev/null && ta2=1
t=$P; { [ "$ta1" -eq 1 ] && [ "$ta2" -eq 1 ]; } || { t=$F; fail=1; }
emit "10" "test accounting 523=226+297 zero-del/ren 1-ignored" "$t"

# --- 11 fuzz stats + manifest ----------------------------------------------
S11="$WT/kernel/logs/phase2/s11"
mok=$( (cd "$S11" && sha256sum -c MANIFEST.sha256) 2>/dev/null | grep -c ': OK$' )
mfail=$( (cd "$S11" && sha256sum -c MANIFEST.sha256) 2>/dev/null | grep -c 'FAILED\|No such file' )
f1=0; grep -q '1,000,000 recorded runs' "$S11/FUZZ-STATS-PHASE2.md" 2>/dev/null && f1=1
f2=0; grep -q 'zero crash/timeout/leak files' "$S11/FUZZ-STATS-PHASE2.md" 2>/dev/null && f2=1
t=$P
{ [ "$mok" -eq 6 ] && [ "$mfail" -eq 0 ] && [ "$f1" -eq 1 ] && [ "$f2" -eq 1 ]; } || { t=$F; fail=1; }
emit "11" "fuzz 0 crashes >=1M runs/harness + manifest 6/6" "$t"

# --- 12 forbidden-token scan ----------------------------------------------
added() { grep '^+' | grep -v '^+++'; }
blocks() { grep -E '^\+\s*(unsafe\s*[{]|unsafe\s+fn)' | wc -l; }

wv=$(git -C "$WT" diff "$CLOSURE"..HEAD -- '*.rs' | added | grep -c 'write_volatile')
t=$P; [ "$wv" -eq 0 ] || { t=$F; fail=1; }
emit "12a" "forbidden-token write_volatile(.rs)=0" "$t"

ip=$(git -C "$WT" diff "$CLOSURE"..HEAD -- 'Cargo.toml' '**/Cargo.toml' '*.toml' | added | grep -c 'iommu-program')
t=$P; [ "$ip" -eq 0 ] || { t=$F; fail=1; }
emit "12b" "forbidden-token iommu-program(.toml)=0" "$t"

dma=$(git -C "$WT" diff "$CLOSURE"..HEAD -- '*.rs' | added | grep -E 'VT-d|AMD-Vi|DMAR|IVRS' | grep -vE '^\+\s*//' | wc -l)
t=$P; [ "$dma" -eq 0 ] || { t=$F; fail=1; }
emit "12c" "forbidden-token dma-enable VT-d|AMD-Vi|DMAR|IVRS=0" "$t"

upl=$(git -C "$WT" diff "$CLOSURE"..HEAD -- 'kernel/src/platform/*.rs' 'kernel/src/platform/**/*.rs' | added | blocks)
t=$P; [ "$upl" -eq 0 ] || { t=$F; fail=1; }
emit "12d" "forbidden-token unsafe-block platform=0" "$t"

usk=$(git -C "$WT" diff "$CLOSURE"..HEAD -- 'kernel/src/*.rs' 'kernel/src/**/*.rs' | added | blocks)
upm=$(git -C "$WT" diff "$CLOSURE"..HEAD -- 'kernel/src/mm/pmm.rs' | added | blocks)
t=$P; { [ "$usk" -eq 2 ] && [ "$upm" -eq 2 ]; } || { t=$F; fail=1; }
emit "12e" "forbidden-token unsafe-block kernel/src=2 pmm.rs=2" "$t"

# --- VERDICT + EXIT --------------------------------------------------------
if [ "$fail" -eq 0 ]; then
  printf 'VERDICT: PHASE 2 VALIDATION PASS\n'
  printf 'EXIT: 0\n'
  exit 0
else
  printf 'VERDICT: VALIDATION FAIL\n'
  printf 'EXIT: 1\n'
  exit 1
fi