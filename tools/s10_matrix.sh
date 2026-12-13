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

# Positive log markers anchor at line start (echoed/quoted lines must
# not pass); #PF DEBUG stays substring (fail-closed).
verify_log_markers() {
    local log="$1" WRC=0
    grep -q "#PF DEBUG" "$log" && WRC=1
    grep -q "^\[PHASE2\] platform manifest frozen" "$log" || WRC=1
    grep -q "^\[PHASE2\] device broker initialized" "$log" || WRC=1
    grep -q "^\[PMM\] reservation self-test passed" "$log" || WRC=1
    return $WRC
}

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
        # Wrapper exit code is the per-run verdict (phase2 green_check:
        # iter1_exit_status=124 + tier markers). It must propagate on every
        # iteration -- never discarded -- or a RED finalize goes silently
        # green whenever the verify/classify artifact alone looks PASS.
        local WRC=0
        if [[ $i -eq 1 ]]; then
            tools/phase2_boot_run.sh run --smp "$S" --run-id "smp$S-m" \
                --out "$RR" > "$RR/w-$NN.out" 2>&1
            WRC=$?
        else
            # base runner with --skip-build; wrapper cannot pass it through,
            # so drive the base runner directly, then finalize via wrapper.
            tools/run-r02bi3ar2-kvm.sh --run-root "$RR" --smp "$S" --skip-build \
                > "$RR/w-$NN.out" 2>&1
            local rc=$?
            tools/phase2_boot_run.sh finalize --smp "$S" --run-id "smp$S-m" --out "$RR" \
                --runner-rc "$rc" >> "$RR/w-$NN.out" 2>&1
            WRC=$?
        fi
        cp "$RR/logs/r02bi3ar2-smp$S.log" "$T/$NN.log" || WRC=1
        cp "$RR/logs/r02bi3ar2-smp$S.cmd.txt" "$T/$NN.cmd.txt" || WRC=1
        if [[ "$S" == 1 ]]; then
            cp "$RR/smp$S-m.classify.txt" "$T/smp1-$NN.classify.txt" 2>/dev/null
            grep -q "^CLASSIFICATION=BspOnly$" "$T/smp1-$NN.classify.txt" 2>/dev/null || WRC=1
        else
            cp "$RR/smp$S-m.verify.txt" "$T/smp$S-$NN.verify.txt" 2>/dev/null
            grep -q "^PASS: R2 Success" "$T/smp$S-$NN.verify.txt" 2>/dev/null || WRC=1
        fi
        # WS4 sidecar contract: every key phase2_boot_run.sh append_sidecar
        # writes must be present with its value domain intact, plus the
        # closure iter1_exit_status=124 invariant (closure_boot_matrix.sh).
        # Missing or drifted keys are RED, never silently green.
        # ws4_recorded_at fields are range-checked (month/day/hour/min/sec),
        # not digits-only: 2026-13-45T99:99:99Z must be RED.
        local SC="$T/$NN.cmd.txt"
        grep -q '^iter1_exit_status=124$' "$SC" 2>/dev/null || WRC=1
        grep -q "^ws4_run_id=smp$S-m$" "$SC" 2>/dev/null || WRC=1
        grep -qE '^ws4_runner_exit=[0-9]+$' "$SC" 2>/dev/null || WRC=1
        grep -qE '^ws4_wall_time_ns=[0-9]+$' "$SC" 2>/dev/null || WRC=1
        grep -qE '^ws4_wall_time_ms=[0-9]+$' "$SC" 2>/dev/null || WRC=1
        grep -qE '^ws4_recorded_at=[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])T([01][0-9]|2[0-3]):[0-5][0-9]:[0-5][0-9]Z$' "$SC" 2>/dev/null || WRC=1
        grep -qE '^backend=(WSL2-KVM|WSL2-TCG|LINUX-KVM|LINUX-TCG|UNKNOWN)$' "$SC" 2>/dev/null || WRC=1
        # env_string is one anchored line (never a loose fragment
        # alternation): backend must be a canonical label at its field
        # boundary, so FOO-KVM-style prefixes fail even when accel agrees.
        grep -qE "^ws4_env_string=WS4-CANON-1[|]qemu=[^|]+[|]accel=(kvm|tcg|UNKNOWN)[|]cpu=(host,migratable=off|max|UNKNOWN)[|]machine=q35[|]mem=256M[|]smp=$S[|]features=r02b-i3ar2-linearizable[|]timeout=90s[|]ovmf=4M[|]backend=(WSL2-KVM|WSL2-TCG|LINUX-KVM|LINUX-TCG|UNKNOWN)[|]host=[^|]+$" "$SC" 2>/dev/null || WRC=1
        local env_accel env_backend env_cpu
        env_accel="$(grep -m1 '^ws4_env_string=' "$SC" 2>/dev/null | tr '|' '\n' | sed -n 's/^accel=//p' | head -n 1)"
        env_backend="$(grep -m1 '^ws4_env_string=' "$SC" 2>/dev/null | tr '|' '\n' | sed -n 's/^backend=//p' | head -n 1)"
        env_cpu="$(grep -m1 '^ws4_env_string=' "$SC" 2>/dev/null | tr '|' '\n' | sed -n 's/^cpu=//p' | head -n 1)"
        case "$env_accel/$env_backend/$env_cpu" in
            kvm/WSL2-KVM/host,migratable=off|kvm/LINUX-KVM/host,migratable=off) ;;
            tcg/WSL2-TCG/max|tcg/LINUX-TCG/max) ;;
            UNKNOWN/UNKNOWN/UNKNOWN) ;;
            *) WRC=1 ;;
        esac
        # hard invariants for every run
        verify_log_markers "$T/$NN.log" || WRC=1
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
