#!/usr/bin/env bash
# validate_phase5_recon.sh — VeridianOS Phase 5 reconciliation validator (Linux/bash).
#
# Produces a deterministic ASCII verdict over the Phase 5 reconciliation evidence
# on branch phase5-reconciled (base phase4-user-space-sandboxing + master merge).
# The output contract is implemented byte-identically by tools/validate_phase5_recon.ps1
# (PowerShell 5.1); the two MUST agree, verified by `cmp` at execution time.
#
# Exit code: 0 => VERDICT: PHASE 5 RECONCILIATION VALIDATION PASS  (all checks PASS)
#            1 => VERDICT: VALIDATION FAIL                        (any check FAIL)
#
# Checks (ids appear verbatim in the ps1 twin):
#   1   lineage (branch phase5-reconciled + phase4 closure ancestor + master merged)
#   2   sealed refs resolve in MAIN and WT
#   3   frozen/phase4-inflight integrity
#   4   builds rc=0 (default + virtio + pci-program + pci-program,iommu-program)
#   5   worktree porcelain clean
#   6   AP_ONLINE_TIMEOUT=250_000 unchanged
#   7   C-10.1 & C-11 cfg-split audit PASS (no iommu/pci in default binary)
#   8   forbidden-token scan (MMIO only in gated modules + forbid(unsafe_code))
#   9   Intel IOMMU G3 roundtrip boot evidence (7/7 markers present, zero #PF)
#   10  C-10.2 default-profile marker equivalence & zero Phase 4 leakage
#   11  WS4-CANON-1 boot matrix 23/23 green
#   12  host suite accounting 894/0/19
#   13  fuzz stats 0 crashes + manifest
set -u

WT="$(cd "$(dirname "$0")/.." && pwd)"
MAIN="/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os"
CLOSURE="00bc98ddf8519fb8398db988ea123a80ecf2e6a0"
SEAL_B="4d69764b517be78eac1305c93c4fa8737abf8f5a"
SEAL_E="552c5e7dcd6f4e88de99d3313360ad5a4e56df1f"
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TERM_COLOR=never

fail=0
printf 'VERIDIANOS PHASE 5 RECONCILIATION VALIDATOR\n'
emit() { printf 'CHECK-%s %s: %s\n' "$1" "$2" "$3"; }
P=PASS
F=FAIL

# --- marker helpers ---------------------------------------------------------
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
# master merge: check that master's HEAD (ead32314) is an ancestor of HEAD
master_anc=0
git -C "$WT" merge-base --is-ancestor "ead32314" HEAD 2>/dev/null && master_anc=1
t=$P; { [ "$br" = "phase5-reconciled" ] && [ "$anc" -eq 1 ] && [ "$master_anc" -eq 1 ]; } || { t=$F; fail=1; }
emit "1" "lineage phase5-reconciled + closure 00bc98d ancestor + master merged" "$t"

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

# --- 4 builds (default + virtio + pci-program + pci-program,iommu-program) --
b1=0; b2=0; b3=0; b4=0
( cd "$WT" && CARGO_TARGET_DIR=/home/leo1l/phase5-recon-build cargo build -p veridian-kernel --target x86_64-unknown-none ) >/dev/null 2>&1; b1=$?
( cd "$WT" && CARGO_TARGET_DIR=/home/leo1l/phase5-recon-build cargo build -p veridian-kernel --target x86_64-unknown-none --features virtio ) >/dev/null 2>&1; b2=$?
( cd "$WT" && CARGO_TARGET_DIR=/home/leo1l/phase5-recon-build cargo build -p veridian-kernel --target x86_64-unknown-none --features pci-program ) >/dev/null 2>&1; b3=$?
( cd "$WT" && CARGO_TARGET_DIR=/home/leo1l/phase5-recon-build cargo build -p veridian-kernel --target x86_64-unknown-none --features pci-program,iommu-program ) >/dev/null 2>&1; b4=$?
t=$P; { [ "$b1" -eq 0 ] && [ "$b2" -eq 0 ] && [ "$b3" -eq 0 ] && [ "$b4" -eq 0 ]; } || { t=$F; fail=1; }
emit "4" "no_std builds default + virtio + pci-program + pci-program,iommu-program rc=0" "$t"

# --- 5 porcelain -----------------------------------------------------------
porc=$(git -C "$WT" status --porcelain | wc -l)
t=$P; [ "$porc" -eq 0 ] || { t=$F; fail=1; }
emit "5" "worktree porcelain clean" "$t"

# --- 6 AP_ONLINE_TIMEOUT ---------------------------------------------------
a=$(grep -Ec '^const AP_ONLINE_TIMEOUT: BootstrapDuration = BootstrapDuration::from_micros\(250_000\);$' \
     "$WT/kernel/src/arch/x86_64/smp.rs" 2>/dev/null)
t=$P; [ "$a" -ge 1 ] || { t=$F; fail=1; }
emit "6" "AP_ONLINE_TIMEOUT=250_000 unchanged" "$t"

# --- 7 C-10.1 & C-11 cfg-split audit ---------------------------------------
audit=0
"$WT/tools/audit_iommu_cfg_split.sh" >/dev/null 2>&1 && audit=1
t=$P; [ "$audit" -eq 1 ] || { t=$F; fail=1; }
emit "7" "C-10.1 and C-11 cfg-split audit PASS (no iommu/pci in default binary)" "$t"

# --- 8 forbidden-token scan (unsafe/MMIO outside gates) --------------------
mmio_bad=0
while IFS= read -r f; do
  [ -n "$f" ] || continue
  case "$f" in
    */iommu/intel_vtd.rs|*/iommu/amd_vi.rs|*/virtio/transport.rs|*/pci/ecam.rs|*/syscall/mod.rs|crates/virtio-blk-driver/*) ;;
    *) mmio_bad=1 ;;
  esac
done < <(git -C "$WT" diff "$CLOSURE"..HEAD --name-only -- '*.rs' | while read -r f; do
  if git -C "$WT" diff "$CLOSURE"..HEAD -- "$f" | grep '^+' | grep -qE 'write_volatile|read_volatile'; then
    echo "$f"
  fi
done)
fb=$(grep -rc '^#!\[forbid(unsafe_code)\]$' "$WT/kernel/src/platform/mod.rs" "$WT/kernel/src/platform/broker/mod.rs" "$WT/kernel/src/virtio/core/mod.rs" "$WT/kernel/src/virtio/queue/mod.rs" 2>/dev/null | \
      awk -F: 'BEGIN{s=0} {s+=$2} END{print s}')
t=$P; { [ "$mmio_bad" -eq 0 ] && [ "$fb" -eq 4 ]; } || { t=$F; fail=1; }
emit "8" "forbidden-token MMIO only in gated modules + forbid(unsafe_code) in platform and virtio core" "$t"

# --- 9 Intel IOMMU G3 roundtrip boot evidence ------------------------------
g3_log="$WT/kernel/logs/phase5/recon/boot/intel-g3-roundtrip.log"
m1=0; m2=0; m3=0; m4=0; m5=0; m6=0; m7=0; pf=0
has_marker "$g3_log" '[PHASE4] virtio-pci transport initialized' && m1=1
has_marker "$g3_log" '[PHASE4] broker provisioned virtio-blk' && m2=1
has_marker "$g3_log" '[PHASE4] capability handoff complete' && m3=1
has_marker "$g3_log" '[PHASE4] ring-3 driver active' && m4=1
has_marker "$g3_log" '[PHASE4] dma translation verified' && m5=1
has_marker "$g3_log" '[PHASE4] single round-trip PASS' && m6=1
has_marker "$g3_log" '[PHASE4] clean shutdown / revocation PASS' && m7=1
grep -qE '#PF DEBUG' "$g3_log" 2>/dev/null && pf=1
t=$P
{ [ "$m1" -eq 1 ] && [ "$m2" -eq 1 ] && [ "$m3" -eq 1 ] && [ "$m4" -eq 1 ] && [ "$m5" -eq 1 ] && [ "$m6" -eq 1 ] && [ "$m7" -eq 1 ] && [ "$pf" -eq 0 ]; } \
  || { t=$F; fail=1; }
emit "9" "Intel IOMMU G3 roundtrip boot evidence 7/7 markers PASS zero #PF" "$t"

# --- 10 C-10.2 default-profile marker equivalence --------------------------
c102="$WT/kernel/logs/phase5/recon/boot/phase5-default-control.log"
dm1=0; dm2=0; dm3=0
has_marker "$c102" '[PMM] reservation self-test passed (17 ranges)' && dm1=1
has_marker "$c102" '[init] Initramfs loaded successfully at ring 3!' && dm2=1
has_substr "$c102" '[PHASE4]' || dm3=1
t=$P; { [ "$dm1" -eq 1 ] && [ "$dm2" -eq 1 ] && [ "$dm3" -eq 1 ]; } || { t=$F; fail=1; }
emit "10" "C-10.2 default-profile markers verified + zero Phase 4 leakage" "$t"

# --- 11 boot matrix 23/23 --------------------------------------------------
D11="$WT/kernel/logs/phase5/recon/matrix/WS4-CANON-1"
totok=0; grep -q 'matrix-total-green=23/23' "$D11/RESULT.txt" 2>/dev/null && totok=1
manok=0; (cd "$D11" && sha256sum -c MANIFEST.sha256 >/dev/null 2>&1) && manok=1
t=$P; { [ "$totok" -eq 1 ] && [ "$manok" -eq 1 ]; } || { t=$F; fail=1; }
emit "11" "WS4-CANON-1 boot matrix 23/23 green" "$t"

# --- 12 host suite accounting ----------------------------------------------
TA="$WT/kernel/logs/phase5/recon/TEST-ACCOUNTING-PHASE5-RECON.md"
ta1=0; ta2=0; ta3=0
grep -q '894 passed' "$TA" 2>/dev/null && ta1=1
grep -q '0 failed' "$TA" 2>/dev/null && ta2=1
grep -q '19 ignored' "$TA" 2>/dev/null && ta3=1
t=$P; { [ "$ta1" -eq 1 ] && [ "$ta2" -eq 1 ] && [ "$ta3" -eq 1 ]; } || { t=$F; fail=1; }
emit "12" "host suite accounting 894/0/19" "$t"

# --- 13 fuzz stats + manifest ----------------------------------------------
S13="$WT/kernel/logs/phase5/recon/fuzz"
mok=$( (cd "$S13" && sha256sum -c MANIFEST.sha256) 2>/dev/null | grep -c ': OK$' )
mfail=$( (cd "$S13" && sha256sum -c MANIFEST.sha256) 2>/dev/null | grep -c 'FAILED\|No such file' )
f1=0; grep -q 'zero crash/timeout/leak' "$S13/FUZZ-STATS-PHASE5-RECON.md" 2>/dev/null && f1=1
t=$P
{ [ "$mok" -ge 1 ] && [ "$mfail" -eq 0 ] && [ "$f1" -eq 1 ]; } || { t=$F; fail=1; }
emit "13" "fuzz 0 crashes + manifest verified" "$t"

# --- VERDICT + EXIT --------------------------------------------------------
if [ "$fail" -eq 0 ]; then
  printf 'VERDICT: PHASE 5 RECONCILIATION VALIDATION PASS\n'
  printf 'EXIT: 0\n'
  exit 0
else
  printf 'VERDICT: VALIDATION FAIL\n'
  printf 'EXIT: 1\n'
  exit 1
fi
