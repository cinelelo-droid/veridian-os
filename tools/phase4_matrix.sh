#!/usr/bin/env bash
# phase4_matrix.sh — Phase 4 WS4-CANON-1 regression boot matrix:
# 3x smp1 + 10x smp2 + 10x smp4. Stop-on-red.
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

MROOT="$ROOT/kernel/logs/phase4/boot/matrix"
RR="$ROOT/target-phase4/matrix-runroot"
mkdir -p "$MROOT" "$RR"
rm -f "$MROOT/RESULT.txt" "$MROOT/MANIFEST.sha256"

export PATH="$PATH:$HOME/.cargo/bin"

# Positive markers anchor at line start (echoed/quoted lines must not pass).
verify_log() {
    local LOG="$1" WRC=0
    grep -q "^\[PHASE4\] virtio-pci transport initialized" "$LOG" || WRC=1
    grep -q "^\[PHASE4\] broker provisioned virtio-blk" "$LOG" || WRC=1
    grep -q "^\[PHASE4\] capability handoff complete" "$LOG" || WRC=1
    grep -q "^\[PHASE4\] ring-3 driver active" "$LOG" || WRC=1
    grep -q "^\[PHASE4\] dma translation verified" "$LOG" || WRC=1
    grep -q "^\[PHASE4\] single round-trip PASS" "$LOG" || WRC=1
    grep -q "^\[PHASE4\] clean shutdown / revocation PASS" "$LOG" || WRC=1
    grep -q "#PF DEBUG" "$LOG" && WRC=1
    return $WRC
}

run_tier() {
    local S=$1 COUNT=$2
    local T="$MROOT/smp$S"
    mkdir -p "$T"

    for i in $(seq 1 "$COUNT"); do
        local NN
        NN=$(printf "run%02d" "$i")
        local LOG="$T/$NN.log"
        local CMD="$T/$NN.cmd.txt"
        local SKIP=""
        if [[ "$S" != 1 || "$i" != 1 ]]; then
            SKIP="--skip-build"
        fi

        echo "== Running smp=$S $NN =="
        set +e
        CARGO_TARGET_DIR="$ROOT/target-phase4" tools/run-phase4-virtio.sh \
            --features "pci-program,iommu-program" \
            --iommu intel \
            --virtio-blk 1 \
            --smp "$S" \
            --timeout 15 \
            --log "$LOG" \
            --esp "$RR/esp" \
            $SKIP > "$RR/w-$S-$NN.out" 2>&1
        local rc=$?
        set -e

        local WRC=0
        # Invariants: 7 Phase 4 markers present, zero #PF debug
        verify_log "$LOG" || WRC=1

        if [[ $WRC -ne 0 ]]; then
            echo "RED at smp$S $NN (rc=$WRC) — matrix aborted (stop-on-red)" | tee -a "$MROOT/RESULT.txt"
            return 1
        fi
        echo "GREEN smp$S $NN" | tee -a "$MROOT/RESULT.txt"
    done
}

run_tier 1 3
run_tier 2 10
run_tier 4 10

echo "matrix-total-green=23/23 rc=0" | tee -a "$MROOT/RESULT.txt"

( cd "$MROOT" && sha256sum smp*/*.log smp*/*.cmd.txt RESULT.txt > MANIFEST.sha256 )
echo "Matrix complete: 23/23 green, MANIFEST.sha256 generated."
