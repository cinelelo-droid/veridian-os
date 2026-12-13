#!/usr/bin/env bash
# phase5_vfs_ws4_canon1_matrix.sh — WS4-CANON-1 SMP reliability matrix for phase5-vfs.
# 3x smp1 (BspOnly) + 10x smp2 (aps=1 mask=0x3) + 10x smp4 (aps=3 mask=0xf) = 23/23.
# Feature: r02b-i3ar2-linearizable. Timeout 90s, exit 124 = EXPECTED idle-boot terminal.
# Evidence -> kernel/logs/phase5/vfs/step2/WS4-CANON-1/{smp1,smp2,smp4}/runNN.log
# Uses canonical phase2_boot_run.sh wrapper semantics via run-r02bi3ar2-kvm.sh.
# Stop-on-red. Interrupted runs re-run whole (neither PASS nor FAIL).
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

export PATH="/home/leo1l/.cargo/bin:/usr/bin:/bin:$PATH"
export CARGO_TERM_COLOR=never
export CARGO_TARGET_DIR=/home/leo1l/phase5-vfs-build

MROOT="$ROOT/kernel/logs/phase5/vfs/step2/WS4-CANON-1"
RR="$ROOT/target-phase5/ws4-runroot-vfs"
mkdir -p "$MROOT/smp1" "$MROOT/smp2" "$MROOT/smp4" "$RR"
rm -f "$MROOT/RESULT.txt" "$MROOT/MANIFEST.sha256"

FEAT="r02b-i3ar2-linearizable"

# Markers per closure_boot_matrix.sh
verify_smp1() {
  local log="$1"
  grep -qE '^\[R02BI3B\] smp=1 semantics BspOnly mask=0x1 zero AP targets' "$log" || return 1
  grep -qE '^\[R02BI3AF0\] BSP-only before INIT' "$log" || return 1
  grep -Eq '^\[R02BI1\] topology frozen .*compatibility=BspOnly[[:space:]]*$' "$log" || return 1
  return 0
}
verify_smp2() {
  local log="$1"
  grep -qE '^\[R02BI3AR2\] final online mask mask=0x3 expected_aps=1([[:space:]]|$)' "$log" || return 1
  grep -qE '^\[R02BI3AR2\] Online commit completed' "$log" || return 1
  grep -qE '^\[R02BI3AR2\] AP deadline honored' "$log" || return 1
  return 0
}
verify_smp4() {
  local log="$1"
  grep -qE '^\[R02BI3AR2\] final online mask mask=0xf expected_aps=3([[:space:]]|$)' "$log" || return 1
  grep -qE '^\[R02BI3AR2\] Online commit completed' "$log" || return 1
  grep -qE '^\[R02BI3AR2\] AP deadline honored' "$log" || return 1
  return 0
}

run_tier() {
  local S="$1" COUNT="$2" VERIFY="$3"
  local T="$MROOT/smp$S"
  for i in $(seq 1 "$COUNT"); do
    local NN; NN=$(printf "run%02d" "$i")
    local LOG="$T/$NN.log"
    local CMD="$T/$NN.cmd.txt"
    local SKIP=""
    [[ "$i" -ne 1 ]] && SKIP="--skip-build"
    echo "== WS4-CANON-1 vfs smp=$S $NN =="
    # Record the exact command
    echo "tools/run-r02bi3ar2-kvm.sh --features $FEAT --smp $S --timeout 90 --log $LOG --esp $RR/esp-smp$S $SKIP" > "$CMD"
    set +e
    tools/run-r02bi3ar2-kvm.sh --features "$FEAT" --smp "$S" --timeout 90 \
      --log "$LOG" --esp "$RR/esp-smp$S" $SKIP > "$RR/w-smp$S-$NN.out" 2>&1
    local rc=$?
    set -e
    # exit 124 = expected timeout (idle boot). Verify markers.
    if ! "$VERIFY" "$LOG"; then
      echo "RED at smp$S $NN (markers missing) — matrix aborted (stop-on-red)" | tee -a "$MROOT/RESULT.txt"
      echo "runner rc=$rc" >> "$MROOT/RESULT.txt"
      exit 1
    fi
    echo "GREEN smp$S $NN (rc=$rc, markers OK)" | tee -a "$MROOT/RESULT.txt"
  done
}

run_tier 1 3 verify_smp1
run_tier 2 10 verify_smp2
run_tier 4 10 verify_smp4
echo "matrix-total-green=23/23 rc=0" | tee -a "$MROOT/RESULT.txt"
( cd "$MROOT" && sha256sum smp*/*.log smp*/*.cmd.txt RESULT.txt > MANIFEST.sha256 )
echo "WS4-CANON-1 vfs matrix complete: 23/23 green, MANIFEST.sha256 generated."
