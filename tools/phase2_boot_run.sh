#!/usr/bin/env bash
# phase2_boot_run.sh — WS4-CANON-1 boot run wrapper for Phase 2 evidence.
#
# Reproduces the sealed Phase 1 sidecar contract (kernel/logs/ws4/matrix/*):
# the base runner tools/run-r02bi3ar2-kvm.sh plus the ws4_* sidecar fields
# (run id, runner exit, wall time, canonical env string, recorded-at) and the
# per-tier verification artifacts:
#   smp1 -> <cell>-<run>.classify.txt with CLASSIFICATION=BspOnly
#   smp2/smp4 -> <cell>-<run>.verify.txt with "PASS: R2 Success aps=N mask=M"
#
# Modes:
#   run      --smp N --run-id <cell>-<runNN> --out DIR
#       Executes the base runner into <out>/{logs,esp,ovmf}, measures wall time
#       with date +%s%N, then finalizes.
#   finalize --smp N --run-id <cell>-<runNN> --out DIR [--time-file F] [--runner-rc R]
#       Consumes an ALREADY-COMPLETED run in <out>/logs (r02bi3ar2-smpN.log +
#       .cmd.txt) and appends the ws4_* fields + verification artifacts.
#       Wall time comes from --time-file (/usr/bin/time -f wall=%e output) when
#       given (centisecond precision, documented) — never invented.
#
# Exit codes: 0 = run green per the closure-matrix row contract; 1 = RED.
# A red run is terminal: investigate; rerun shopping is forbidden (C-1).
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# Derived backend label (tools/boot_backend.sh); see append_sidecar.
# shellcheck source=tools/boot_backend.sh
source "$project_root/tools/boot_backend.sh"

mode="${1:?run|finalize}"; shift

smp="" run_id="" out="" time_file="" runner_rc="" accel_req="auto"
while [[ $# -gt 0 ]]; do
    case "$1" in
        --smp) smp="${2:?}"; shift 2 ;;
        --run-id) run_id="${2:?}"; shift 2 ;;
        --out) out="${2:?}"; shift 2 ;;
        --time-file) time_file="${2:?}"; shift 2 ;;
        --runner-rc) runner_rc="${2:?}"; shift 2 ;;
        --accel) accel_req="${2:?}"; shift 2 ;;
        *) echo "[phase2_boot_run] unknown arg: $1" >&2; exit 2 ;;
    esac
done
[[ -n "$smp" && -n "$run_id" && -n "$out" ]] || { echo "need --smp/--run-id/--out" >&2; exit 2; }
mkdir -p "$out"

qemu_ver="$(qemu-system-x86_64 --version | head -n1 | sed 's/QEMU emulator version //')"
host_kernel="$(uname -r)"
# env_string is built in append_sidecar from the derived backend label
# (sidecar provenance first, else live detection; UNKNOWN fail-closed).

log="$out/logs/r02bi3ar2-smp${smp}.log"
sidecar="$out/logs/r02bi3ar2-smp${smp}.cmd.txt"

green_check() { # closure_boot_matrix.sh row semantics
    local ok=1
    grep -q '^iter1_exit_status=124$' "$sidecar" || ok=0
    case "$smp" in
        1)
            grep -qE '^\[R02BI3B\] smp=1 semantics BspOnly mask=0x1 zero AP targets[[:space:]]*$' "$log" || ok=0
            grep -qE '^\[R02BI3AF0\] BSP-only before INIT[[:space:]]*$' "$log" || ok=0
            grep -qE '^\[R02BI1\] topology frozen .*compatibility=BspOnly[[:space:]]*$' "$log" || ok=0
            ;;
        2|4)
            local aps mask
            [[ "$smp" == 2 ]] && { aps=1; mask=0x3; } || { aps=3; mask=0xf; }
            grep -qE "^\[R02BI3AR2\] final online mask mask=${mask} expected_aps=${aps}[[:space:]]*\$" "$log" || ok=0
            grep -qE '^\[R02BI3AR2\] Online commit completed' "$log" || ok=0
            grep -qE '^\[R02BI3AR2\] AP deadline honored' "$log" || ok=0
            ;;
        *) echo "unsupported smp=$smp" >&2; exit 2 ;;
    esac
    [[ "$ok" -eq 1 ]]
}

append_sidecar() {
    local wall_ns wall_ms
    if [[ -n "$time_file" ]]; then
        # /usr/bin/time -f wall=%e => centisecond precision; ms = %e*1000
        wall_ms="$(awk -F= '/^wall=/{printf "%d", $2*1000}' "$time_file")"
        wall_ns=$((wall_ms * 1000000))
    elif [[ -n "${start_ns:-}" ]]; then
        wall_ns="$(($(date +%s%N) - start_ns))"
        wall_ms=$((wall_ns / 1000000))
    else
        # finalize mode without a time file: derive from the sidecar's own
        # recorded start/end timestamps (second precision, documented).
        local ts_start ts_end
        ts_start="$(grep -m1 '^timestamp_start=' "$sidecar" | cut -d= -f2)"
        ts_end="$(grep -m1 '^timestamp_end=' "$sidecar" | cut -d= -f2)"
        wall_ns="$(( ($(date -d "$ts_end" +%s%N) - $(date -d "$ts_start" +%s%N)) ))"
        wall_ms=$((wall_ns / 1000000))
    fi
    [[ -n "$runner_rc" ]] || runner_rc=124
    # Backend provenance: the finished run's own sidecar wins; otherwise
    # detect live. accel follows the backend suffix; anything else is
    # fail-closed UNKNOWN (never the historical hardcoded WSL2-KVM).
    local backend_label accel_label cpu_label env_string
    backend_label="$(grep -m1 '^backend=' "$sidecar" 2>/dev/null | cut -d= -f2- || true)"
    [[ -n "$backend_label" ]] || backend_label="$(detect_boot_backend)"
    case "$backend_label" in
        *-KVM) accel_label="kvm"; cpu_label="host,migratable=off" ;;
        *-TCG) accel_label="tcg"; cpu_label="max" ;;
        *) backend_label="UNKNOWN"; accel_label="UNKNOWN"; cpu_label="UNKNOWN" ;;
    esac
    env_string="WS4-CANON-1|qemu=${qemu_ver}|accel=${accel_label}|cpu=${cpu_label}|machine=q35|mem=256M|smp=${smp}|features=r02b-i3ar2-linearizable|timeout=90s|ovmf=4M|backend=${backend_label}|host=${host_kernel}"
    {
        echo "ws4_run_id=${run_id}"
        echo "ws4_runner_exit=${runner_rc}"
        echo "ws4_wall_time_ns=${wall_ns}"
        echo "ws4_wall_time_ms=${wall_ms}"
        echo "ws4_env_string=${env_string}"
        echo "ws4_recorded_at=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    } >> "$sidecar"
}

emit_artifacts() {
    case "$smp" in
        1)
            if green_check; then cls=BspOnly; else cls=RED; fi
            printf 'CLASSIFICATION=%s\n' "$cls" > "$out/${run_id}.classify.txt"
            ;;
        2|4)
            local aps mask
            [[ "$smp" == 2 ]] && { aps=1; mask=0x3; } || { aps=3; mask=0xf; }
            if "$project_root/tools/verify-r02bi3ar2-log.sh" --log "$log" --mode Success \
                    --expect-aps "$aps" --expect-mask "$mask" > "$out/${run_id}.verify.txt" 2>&1; then
                :
            else
                echo "RED: verifier rejected smp=$smp log" >&2
            fi
            ;;
    esac
}

case "$mode" in
    run)
        start_ns="$(date +%s%N)"
        set +e
        "$project_root/tools/run-r02bi3ar2-kvm.sh" --run-root "$out" --smp "$smp" --accel "$accel_req"
        runner_rc=$?
        set -e
        append_sidecar   # uses runner_rc; wall from start_ns
        emit_artifacts
        ;;
    finalize)
        [[ -f "$log" && -f "$sidecar" ]] || { echo "missing $log/.cmd.txt" >&2; exit 2; }
        append_sidecar
        emit_artifacts
        ;;
esac

if green_check; then
    echo "GREEN smp=$smp run_id=$run_id"
else
    echo "RED smp=$smp run_id=$run_id — investigate; rerun shopping forbidden (C-1)" >&2
    exit 1
fi
