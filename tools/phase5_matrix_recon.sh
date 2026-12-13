#!/usr/bin/env bash
# phase5_matrix_recon.sh — Phase 5 reconciliation regression boot matrix.
# WS4-CANON-1: 3x smp1 + 10x smp2 + 10x smp4, Intel IOMMU (23/23).
# Plus AMD IOMMU roundtrip (smp1/smp2/smp4 with G3 driver round-trip).
# Stop-on-red. Evidence -> kernel/logs/phase5/recon/matrix/.
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

export PATH="$PATH:$HOME/.cargo/bin"
export CARGO_TERM_COLOR=never
# Fast ext4 build cache (kernel already built here); durable run-root on Windows fs.
export CARGO_TARGET_DIR=/home/leo1l/phase5-recon-build

MROOT="$ROOT/kernel/logs/phase5/recon/matrix"
RR="$ROOT/target-phase5/matrix-runroot"
mkdir -p "$MROOT/intel" "$MROOT/amd" "$RR"
rm -f "$MROOT/intel/RESULT.txt" "$MROOT/intel/MANIFEST.sha256" \
      "$MROOT/amd/RESULT.txt" "$MROOT/amd/MANIFEST.sha256"

FEATURES="pci-program,iommu-program"
MARKERS=(
  "[PHASE4] virtio-pci transport initialized"
  "[PHASE4] broker provisioned virtio-blk"
  "[PHASE4] capability handoff complete"
  "[PHASE4] ring-3 driver active"
  "[PHASE4] dma translation verified"
  "[PHASE4] single round-trip PASS"
  "[PHASE4] clean shutdown / revocation PASS"
)

verify_log() {
  local log="$1" m bad=0
  # Positive markers anchor at line start (echoed/quoted lines must not pass).
  for m in "${MARKERS[@]}"; do awk -v m="$m" 'index($0,m)==1{f=1} END{exit !f}' "$log" || bad=1; done
  grep -q "#PF DEBUG" "$log" && bad=1
  return $bad
}

# ---- Intel WS4-CANON-1 matrix (23/23) ----
run_tier() {
  local S=$1 COUNT=$2
  local T="$MROOT/intel/smp$S"
  mkdir -p "$T"
  for i in $(seq 1 "$COUNT"); do
    local NN; NN=$(printf "run%02d" "$i")
    local LOG="$T/$NN.log" CMD="$T/$NN.cmd.txt" SKIP=""
    [[ "$S" != 1 || "$i" != 1 ]] && SKIP="--skip-build"
    echo "== Intel smp=$S $NN =="
    set +e
    tools/run-phase4-virtio.sh --features "$FEATURES" --iommu intel --virtio-blk 1 \
      --smp "$S" --timeout 20 --log "$LOG" --esp "$RR/esp-intel" $SKIP \
      > "$RR/w-intel-$S-$NN.out" 2>&1
    local rc=$?
    set -e
    if [[ $rc -ne 0 ]] || ! verify_log "$LOG"; then
      echo "RED at intel smp$S $NN (rc=$rc) — matrix aborted (stop-on-red)" | tee -a "$MROOT/intel/RESULT.txt"
      exit 1
    fi
    echo "GREEN intel smp$S $NN" | tee -a "$MROOT/intel/RESULT.txt"
  done
}

run_tier 1 3
run_tier 2 10
run_tier 4 10
echo "matrix-total-green=23/23 rc=0" | tee -a "$MROOT/intel/RESULT.txt"
( cd "$MROOT/intel" && sha256sum smp*/*.log smp*/*.cmd.txt RESULT.txt > MANIFEST.sha256 )
echo "Intel matrix complete: 23/23 green, MANIFEST.sha256 generated."

# ---- AMD IOMMU roundtrip (smp1/smp2/smp4 with G3 driver round-trip) ----
amd_fail=0
for S in 1 2 4; do
  aT="$MROOT/amd/smp$S"
  mkdir -p "$aT"
  aLOG="$aT/run01.log"
  echo "== AMD roundtrip smp=$S =="
  set +e
  tools/run-phase4-virtio.sh --features "$FEATURES" --iommu amd --virtio-blk 1 \
    --with-virtio-driver --smp "$S" --timeout 30 --log "$aLOG" --esp "$RR/esp-amd" \
    > "$RR/w-amd-$S.out" 2>&1
  rc=$?
  set -e
  if [[ $rc -ne 0 ]] || ! verify_log "$LOG"; then
    echo "RED at amd smp$S (rc=$rc) — aborted (stop-on-red)" | tee -a "$MROOT/amd/RESULT.txt"
    exit 1
  fi
  echo "GREEN amd smp$S roundtrip" | tee -a "$MROOT/amd/RESULT.txt"
done
echo "amd-roundtrip-green=3/3 rc=0" | tee -a "$MROOT/amd/RESULT.txt"
( cd "$MROOT/amd" && sha256sum smp*/*.log smp*/*.cmd.txt RESULT.txt > MANIFEST.sha256 )
echo "AMD roundtrip complete: 3/3 green, MANIFEST.sha256 generated."
echo "ALL MATRIX DONE"
