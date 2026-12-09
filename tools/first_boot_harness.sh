#!/usr/bin/env bash
# first_boot_harness.sh -- first-boot (smp=1) harness from the solo runbook
# docs/validation/2026-12-09-boot-qemu-runbook-solo-4531a4be9.md sec.2.
#
# Detection: qemu-system-x86_64 on PATH plus OVMF firmware, using the same
# candidate paths as tools/run-r02bi3ar2-kvm.sh find_ovmf_args()
# (pflash pair OVMF_CODE_4M.fd/OVMF_VARS_4M.fd else OVMF_CODE.fd/
# OVMF_VARS.fd under an OVMF dir, else unified OVMF.fd).
#
# Absent (either missing): prints STATUS=BLOCKED, the exact install command
# `sudo apt install qemu-system-x86 ovmf`, and exits 77 -- distinct from
# RED (1), usage (2) and QEMU timeout-idle (124). No boot is attempted and
# no boot evidence is claimed.
#
# Present: delegates to the runbook profile
#   tools/phase2_boot_run.sh run --smp 1 --run-id <id> --out <DIR>
# (which builds the ESP and runs `timeout --foreground 90s
# qemu-system-x86_64 -accel kvm -cpu host,migratable=off -machine q35
# -m 256M ...`). That present path is UNVERIFIED on the authoring host
# (no QEMU there; runbook sec.3) -- this script says so on every present
# run, and --check-only exercises detection only.
#
# Overrides (defaults shown): FIRST_BOOT_QEMU_BIN=qemu-system-x86_64,
# FIRST_BOOT_OVMF_DIRS=/usr/share/OVMF:/usr/share/ovmf:/usr/share/qemu:target/ovmf
# (colon-separated), FIRST_BOOT_RUNNER=tools/phase2_boot_run.sh.
# Overrides exist so tools/test_first_boot_harness.sh can run today with
# fake qemu/OVMF fixtures; production defaults match the runner.
set -uo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# Derived backend label (tools/boot_backend.sh): qemu accel + kernel
# provenance; UNKNOWN fail-closed when qemu is absent.
# shellcheck source=tools/boot_backend.sh
source "$project_root/tools/boot_backend.sh"

qemu_bin="${FIRST_BOOT_QEMU_BIN:-qemu-system-x86_64}"
ovmf_dirs="${FIRST_BOOT_OVMF_DIRS:-/usr/share/OVMF:/usr/share/ovmf:/usr/share/qemu:$project_root/target/ovmf}"
runner="${FIRST_BOOT_RUNNER:-$project_root/tools/phase2_boot_run.sh}"
check_only=0
smp=1
run_id=""
out=""

usage() {
    echo "usage: first_boot_harness.sh [--check-only] [--smp 1] [--run-id ID --out DIR]" >&2
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --check-only) check_only=1; shift ;;
        --smp) smp="${2:?}"; shift 2 ;;
        --run-id) run_id="${2:?}"; shift 2 ;;
        --out) out="${2:?}"; shift 2 ;;
        *) echo "first_boot_harness: unknown arg: $1" >&2; usage; exit 2 ;;
    esac
done
[[ "$smp" == "1" ]] || { echo "first_boot_harness: only --smp 1 (runbook sec.2 first-boot profile)" >&2; exit 2; }

missing=()
qemu_path=""
if [[ "$qemu_bin" == */* ]]; then
    [[ -x "$qemu_bin" ]] && qemu_path="$qemu_bin"
else
    qemu_path="$(command -v "$qemu_bin" 2>/dev/null || true)"
fi
[[ -n "$qemu_path" ]] || missing+=("qemu-system-x86_64")

ovmf_code="" ovmf_vars="" ovmf_unified=""
IFS=':' read -r -a ovmf_dir_list <<<"$ovmf_dirs"
for dir in "${ovmf_dir_list[@]}"; do
    [[ -z "$ovmf_code" && -r "$dir/OVMF_CODE_4M.fd" ]] && ovmf_code="$dir/OVMF_CODE_4M.fd"
    [[ -z "$ovmf_code" && -r "$dir/OVMF_CODE.fd" ]] && ovmf_code="$dir/OVMF_CODE.fd"
    [[ -z "$ovmf_vars" && -r "$dir/OVMF_VARS_4M.fd" ]] && ovmf_vars="$dir/OVMF_VARS_4M.fd"
    [[ -z "$ovmf_vars" && -r "$dir/OVMF_VARS.fd" ]] && ovmf_vars="$dir/OVMF_VARS.fd"
    [[ -z "$ovmf_unified" && -r "$dir/OVMF.fd" ]] && ovmf_unified="$dir/OVMF.fd"
done
if [[ -n "$ovmf_code" && -n "$ovmf_vars" ]]; then
    ovmf_desc="pflash code=$ovmf_code vars=$ovmf_vars"
elif [[ -n "$ovmf_unified" ]]; then
    ovmf_desc="unified $ovmf_unified"
else
    missing+=("OVMF firmware (OVMF_CODE_4M.fd/OVMF_VARS_4M.fd pair or OVMF.fd under: $ovmf_dirs)")
fi

if [[ ${#missing[@]} -gt 0 ]]; then
    echo "STATUS=BLOCKED"
    for item in "${missing[@]}"; do
        echo "missing: $item"
    done
    if [[ -n "$qemu_path" ]]; then
        echo "backend=$(detect_boot_backend "$qemu_path")"
    else
        echo "backend=UNKNOWN"
    fi
    echo "install: sudo apt install qemu-system-x86 ovmf"
    echo "profile (runbook sec.2): tools/phase2_boot_run.sh run --smp 1 --run-id <cell>-<runNN> --out <DIR>"
    echo "note: no QEMU/OVMF on this host; nothing was booted and no boot evidence is claimed"
    exit 77
fi

echo "STATUS=READY"
echo "qemu=$qemu_path"
echo "qemu_version=$("$qemu_path" --version 2>/dev/null | head -n 1)"
echo "backend=$(detect_boot_backend "$qemu_path")"
echo "ovmf=$ovmf_desc"
echo "profile=tools/phase2_boot_run.sh run --smp 1 (timeout 90s, -accel kvm, q35, 256M)"
echo "NOTE=present path UNVERIFIED on authoring host (no QEMU there, runbook sec.3); delegation below is unobserved"

if [[ "$check_only" -eq 1 ]]; then
    exit 0
fi

[[ -n "$run_id" && -n "$out" ]] || { echo "first_boot_harness: run mode needs --run-id and --out" >&2; usage; exit 2; }
[[ -x "$runner" ]] || { echo "first_boot_harness: runner not executable: $runner" >&2; exit 2; }
exec "$runner" run --smp "$smp" --run-id "$run_id" --out "$out"
