#!/usr/bin/env bash
# s10_matrix.sh — Phase 2 WS4-CANON-1 boot matrix (S10): 3x smp1 + 10x smp2
# + 10x smp4. Stop-on-red: aborts the whole matrix on any non-green run.
# Artifacts per run: <matrix-root>/<tier>/runNN.{log,cmd.txt} + classify
# (smp1) / verify (smp2, smp4) sidecars. The base image is built once;
# iterations 2+ reuse the staged ESP (--skip-build) — same kernel binary,
# only QEMU -smp differs, exactly like the sealed Phase 1 matrix profile.
set -uo pipefail
cd "$(dirname "$0")/.."
export PATH="$PATH:$HOME/.cargo/bin"
RR="${RR:-/mnt/c/Users/leo1l/.gemini/antigravity/scratch/p2-runroot}"
MROOT="${MROOT:-kernel/logs/phase2/s10/matrix}"
RED=0

run_tier() {
    local S=$1 COUNT=$2
    local T=$MROOT/smp$S
    mkdir -p "$T"
    for i in $(seq 1 "$COUNT"); do
        local NN
        NN=$(printf "run%02d" "$i")
        # fresh log/sidecar for this iteration
        rm -f "$RR/logs/r02bi3ar2-smp$S.log" "$RR/logs/r02bi3ar2-smp$S.cmd.txt" \
              "$RR/smp$S-m.run.classify.txt" "$RR/smp$S-m.run.verify.txt"
        local MODE_ARGS=()
        if [[ $i -eq 1 ]]; then
            MODE_ARGS=(run)
        else
            # base runner with --skip-build; wrapper cannot pass it through,
            # so drive the base runner directly, then finalize via wrapper.
            tools/run-r02bi3ar2-kvm.sh --run-root "$RR" --smp "$S" --skip-build \
                > "$RR/w-$NN.out" 2>&1
            local rc=$?
            tools/phase2_boot_run.sh finalize --smp "$S" --run-id "smp$S-m" --out "$RR" \
                --runner-rc "$rc" >> "$RR/w-$NN.out" 2>&1 || true
        fi
        if [[ $i -eq 1 ]]; then
            tools/phase2_boot_run.sh "${MODE_ARGS[@]}" --smp "$S" --run-id "smp$S-m" \
                --out "$RR" > "$RR/w-$NN.out" 2>&1
        fi
        local WRC=$?
        cp "$RR/logs/r02bi3ar2-smp$S.log" "$T/$NN.log"
        cp "$RR/logs/r02bi3ar2-smp$S.cmd.txt" "$T/$NN.cmd.txt"
        if [[ "$S" == 1 ]]; then
            cp "$RR/smp$S-m.classify.txt" "$T/smp1-$NN.classify.txt" 2>/dev/null
            grep -q "^CLASSIFICATION=BspOnly$" "$T/smp1-$NN.classify.txt" 2>/dev/null || WRC=1
        else
            cp "$RR/smp$S-m.verify.txt" "$T/smp$S-$NN.verify.txt" 2>/dev/null
            grep -q "^PASS: R2 Success" "$T/smp$S-$NN.verify.txt" 2>/dev/null || WRC=1
        fi
        # hard invariants for every run
        grep -q "#PF DEBUG" "$T/$NN.log" && WRC=1
        grep -q "PHASE2. platform manifest frozen" "$T/$NN.log" || WRC=1
        grep -q "device broker initialized" "$T/$NN.log" || WRC=1
        grep -q "reservation self-test passed" "$T/$NN.log" || WRC=1
        if [[ $WRC -ne 0 ]]; then
            echo "RED at smp$S $NN (rc=$WRC) — matrix aborted (stop-on-red)" | tee -a "$MROOT/RESULT.txt"
            return 1
        fi
        echo "GREEN smp$S $NN" | tee -a "$MROOT/RESULT.txt"
    done
    return 0
}

mkdir -p "$MROOT"
: > "$MROOT/RESULT.txt"
run_tier 1 3 && run_tier 2 10 && run_tier 4 10
RC=$?
TOTAL=$(grep -c "^GREEN" "$MROOT/RESULT.txt")
echo "matrix-total-green=$TOTAL/23 rc=$RC" | tee -a "$MROOT/RESULT.txt"
exit $RC
