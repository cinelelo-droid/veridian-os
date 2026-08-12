#!/usr/bin/env bash
# Audit regression suite (V-001..V-006) QEMU/KVM runner (WSL-friendly).
#
# Builds the bootloader + kernel with the `audit-tests` feature into a
# temporary ESP under RUN_ROOT and boots with:
#   -accel kvm -cpu host,migratable=off -machine q35
#
# The audit self-tests emit [AUDIT] serial markers before the initrd stage,
# so no init/agents are staged; the kernel idles after the suite.
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

build_mode="debug"
memory_mib=256
smp=4
timeout_s=120
kernel_features="audit-tests"
log_path=""
esp_dir=""
run_root="${RUN_ROOT:-}"
skip_build=0
display_none=1

usage() {
    cat <<'USAGE'
Usage:
  tools/run-audit-tests-kvm.sh [options]

Options:
  --features FEATURES   Kernel features (default: audit-tests)
  --smp N               QEMU -smp N (default: 4; the kernel hardcodes a 4-AP
                        legacy boot list without topology features, so -smp 1
                        would make the AP boot time out terminal; use --smp 4)
  --timeout SECONDS     External timeout (default: 120)
  --memory MiB          QEMU RAM (default: 256)
  --log PATH            Serial log path (required unless RUN_ROOT set)
  --esp DIR             Temporary ESP directory (required unless RUN_ROOT set)
  --run-root DIR        Artifact root; defaults log/esp/ovmf under it
  --skip-build          Reuse already-built ESP contents
  --release             Release build
  --show-display        Do not pass -display none
USAGE
}

log() { printf '%s\n' "$*"; }
die() { printf '[ERROR] %s\n' "$*" >&2; exit 1; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        --features) kernel_features="${2:?}"; shift 2 ;;
        --smp) smp="${2:?}"; shift 2 ;;
        --timeout) timeout_s="${2:?}"; shift 2 ;;
        --memory) memory_mib="${2:?}"; shift 2 ;;
        --log) log_path="${2:?}"; shift 2 ;;
        --esp) esp_dir="${2:?}"; shift 2 ;;
        --run-root) run_root="${2:?}"; shift 2 ;;
        --skip-build) skip_build=1; shift ;;
        --release) build_mode="release"; shift ;;
        --show-display) display_none=0; shift ;;
        -h|--help) usage; exit 0 ;;
        *) die "unknown argument: $1" ;;
    esac
done

export PATH="$PATH:$HOME/.cargo/bin"
command -v cargo >/dev/null || die "cargo not found"
command -v qemu-system-x86_64 >/dev/null || die "qemu-system-x86_64 not found"
command -v timeout >/dev/null || die "timeout not found"

[[ -e /dev/kvm ]] || die "HostKvmUnavailable: /dev/kvm not found"
test -r /dev/kvm -a -w /dev/kvm || die "HostKvmUnavailable: /dev/kvm not accessible"

if [[ -n "$run_root" ]]; then
    mkdir -p "$run_root"/{logs,esp,ovmf}
    [[ -n "$esp_dir" ]] || esp_dir="$run_root/esp"
    [[ -n "$log_path" ]] || log_path="$run_root/logs/audit-smp${smp}.log"
    : "${CARGO_TARGET_DIR:=$run_root/target}"
    export CARGO_TARGET_DIR
fi

[[ -n "$log_path" ]] || die "--log or --run-root required"
[[ -n "$esp_dir" ]] || die "--esp or --run-root required"
mkdir -p "$(dirname "$log_path")" "$esp_dir"

release_args=()
[[ "$build_mode" == "release" ]] && release_args+=(--release)

build_disk() {
    local features="$1"
    local cargo_target="${CARGO_TARGET_DIR:-$project_root/target}"

    log "=================================================="
    log "=  VeridianOS Audit Regression KVM Disk Builder   ="
    log "=================================================="
    log "[BUILD] CARGO_TARGET_DIR=$cargo_target"
    log "[BUILD] mode=$build_mode features=$features"

    cargo build -p veridian-bootloader --target x86_64-unknown-uefi "${release_args[@]}"
    cargo build -p veridian-kernel --target x86_64-unknown-none "${release_args[@]}" \
        --features "$features"

    local kernel_elf="$cargo_target/x86_64-unknown-none/${build_mode}/veridian-kernel"
    local kernel_bin="$cargo_target/x86_64-unknown-none/${build_mode}/veridian-kernel.bin"
    local uefi_dir="$cargo_target/x86_64-unknown-uefi/${build_mode}"
    local sysroot objcopy
    sysroot="$(rustc --print sysroot)"
    objcopy="$(find "$sysroot/lib/rustlib" -type f -name 'llvm-objcopy*' | head -n 1)"
    [[ -n "$objcopy" ]] || die "llvm-objcopy not found; rustup component add llvm-tools-preview"
    "$objcopy" -O binary "$kernel_elf" "$kernel_bin"

    mkdir -p "$esp_dir/EFI/BOOT" "$esp_dir/EFI/veridian"
    cp "${uefi_dir}/veridian-bootloader.efi" "$esp_dir/EFI/BOOT/BOOTX64.EFI"
    cp "$kernel_bin" "$esp_dir/EFI/veridian/kernel.bin"

    log "[IMAGE] Staged ESP at $esp_dir:"
    find "$esp_dir" -type f -printf '        %P (%s bytes)\n' | sort
}

find_ovmf_args() {
    local ovmf_vars_runtime
    if [[ -n "$run_root" ]]; then
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-audit.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-audit.XXXXXX.fd)"
    fi

    local code="" vars=""
    for candidate in /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd; do
        [[ -r "$candidate" ]] && code="$candidate" && break
    done
    for candidate in /usr/share/OVMF/OVMF_VARS_4M.fd /usr/share/OVMF/OVMF_VARS.fd; do
        [[ -r "$candidate" ]] && vars="$candidate" && break
    done
    if [[ -n "$code" && -n "$vars" ]]; then
        cp "$vars" "$ovmf_vars_runtime"
        ovmf_args=(-drive "if=pflash,format=raw,readonly=on,file=$code" \
            -drive "if=pflash,format=raw,file=$ovmf_vars_runtime")
        return
    fi
    for candidate in /usr/share/ovmf/OVMF.fd /usr/share/qemu/OVMF.fd target/ovmf/OVMF.fd; do
        if [[ -r "$candidate" ]]; then
            ovmf_args=(-bios "$candidate")
            return
        fi
    done
    die "OVMF firmware not found; install ovmf"
}

if [[ "$skip_build" -eq 0 ]]; then
    build_disk "$kernel_features"
else
    [[ -f "$esp_dir/EFI/veridian/kernel.bin" ]] \
        || die "skip-build but missing $esp_dir/EFI/veridian/kernel.bin"
fi

ovmf_args=()
find_ovmf_args

qemu_args=(
    -accel kvm
    -cpu host,migratable=off
    -machine q35
    -m "${memory_mib}M"
    -smp "$smp"
    -serial stdio
    -no-reboot
    -no-shutdown
    -drive "format=raw,file=fat:rw:$esp_dir"
)
qemu_args+=("${ovmf_args[@]}")
if [[ "$display_none" -eq 1 ]]; then
    qemu_args+=(-display none)
fi

full_cmd="qemu-system-x86_64 ${qemu_args[*]}"
log "[QEMU] Command: $full_cmd"
log "[QEMU] log=$log_path timeout=${timeout_s}s features=$kernel_features smp=$smp"

cmd_side="${log_path%.log}.cmd.txt"
{
    echo "timestamp_start=$(date -Iseconds)"
    echo "features=$kernel_features"
    echo "smp=$smp"
    echo "timeout_s=$timeout_s"
    echo "command=$full_cmd"
} > "$cmd_side"

set +e
timeout --foreground "${timeout_s}s" qemu-system-x86_64 "${qemu_args[@]}" >"$log_path" 2>&1
status=$?
set -e

{
    echo "timestamp_end=$(date -Iseconds)"
    echo "exit_status=$status"
    if [[ "$status" -eq 124 ]]; then
        echo "timeout_status=timed_out"
    else
        echo "timeout_status=not_timed_out"
    fi
    echo "log_sha256=$(sha256sum "$log_path" | awk '{print $1}')"
} >> "$cmd_side"

log "[QEMU] exit=$status log_sha256=$(sha256sum "$log_path" | awk '{print $1}')"
exit "$status"
