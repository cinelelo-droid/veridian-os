#!/usr/bin/env bash
# ext-ipc-e2e (external lane ext-ipc-e2e) — the component-manifest boot
# harness for the first real native-userspace IPC conversation.
#
# Boots the real kernel under the `component-manifest,bringup-self-tests`
# profile (the ipc_copyout/ipc_timeout fixture lineage, PLAN-PHASE9 9.2
# boot evidence shape verbatim): the initramfs is the CUSTOM pair
# `manifest.vcmf` + the hash-pinned `ext_ipc_e2e` ELF, resolved through
# the production ustar -> collection -> spec -> pin-gate pipeline
# (`[CM] booted 1 component(s)`). The A3 exit reaper prints the
# teardown conservation census (`[A3] process exit: PASS pmm=..
# registries restored`) after the component's SYS_PROCESS_EXIT.
#
# TCG by default: no KVM claims. Timeout-124 is the designed exit (the
# carrier parks after its teardown print). Every `[EXT]`/`[A3]` marker
# lands in the run-root serial log; the sidecar records the exact
# command, host, and artifact hashes.
#
# Does not modify permanent targets beyond optional CARGO_TARGET_DIR.
# Exit: qemu status on success path; 1 on failures; 2 usage.
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

kernel_features="component-manifest,bringup-self-tests"
build_mode="release"
memory_mib=256
smp=1
timeout_s=240
run_root=""
log_path=""
esp_dir=""
accel="tcg"
skip_build=0

usage() {
    cat <<'USAGE'
Usage: tools/run-ext-ipc-e2e.sh [options]

  --run-root DIR      Artifact root (logs/esp/ovmf/target under it)
  --log PATH          Serial log path (required unless --run-root)
  --esp DIR           ESP directory (required unless --run-root)
  --timeout SECONDS   External timeout (default 240; 124 = parked-by-design)
  --memory MiB        QEMU RAM (default 256)
  --smp N             QEMU -smp N (default 1)
  --accel kvm|tcg     QEMU accelerator (default tcg)
  --features F        Kernel features (default component-manifest,bringup-self-tests)
  --skip-build        Reuse already-built artifacts
USAGE
}

log() { printf '%s\n' "$*"; }
die() { printf '[ERROR] %s\n' "$*" >&2; exit 1; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        --run-root) run_root="${2:?}"; shift 2 ;;
        --log) log_path="${2:?}"; shift 2 ;;
        --esp) esp_dir="${2:?}"; shift 2 ;;
        --timeout) timeout_s="${2:?}"; shift 2 ;;
        --memory) memory_mib="${2:?}"; shift 2 ;;
        --smp) smp="${2:?}"; shift 2 ;;
        --accel) accel="${2:?}"; shift 2 ;;
        --features) kernel_features="${2:?}"; shift 2 ;;
        --skip-build) skip_build=1; shift ;;
        -h|--help) usage; exit 0 ;;
        *) die "unknown argument: $1" ;;
    esac
done

case "$accel" in kvm|tcg) ;; *) die "--accel must be kvm or tcg" ;; esac

export PATH="$PATH:$HOME/.cargo/bin"
for tool in cargo rustc qemu-system-x86_64 timeout tar python3 uname lscpu uptime; do
    command -v "$tool" >/dev/null || die "$tool not found"
done
if [[ "$accel" == "kvm" ]]; then
    [[ -e /dev/kvm ]] || die "HostKvmUnavailable: /dev/kvm not found"
    test -r /dev/kvm -a -w /dev/kvm || die "HostKvmUnavailable: /dev/kvm not accessible"
fi

if [[ -n "$run_root" ]]; then
    mkdir -p "$run_root"/{logs,esp,ovmf}
    [[ -n "$esp_dir" ]] || esp_dir="$run_root/esp"
    [[ -n "$log_path" ]] || log_path="$run_root/logs/ext-ipc-e2e.log"
    : "${CARGO_TARGET_DIR:=$run_root/target}"
    export CARGO_TARGET_DIR
fi
[[ -n "$log_path" ]] || die "--log or --run-root required"
[[ -n "$esp_dir" ]] || die "--esp or --run-root required"
mkdir -p "$(dirname "$log_path")" "$esp_dir"

with_rustflags() {
    local flags="$1"; shift
    local had=0 old=""
    if [[ -v RUSTFLAGS ]]; then had=1; old="$RUSTFLAGS"; fi
    export RUSTFLAGS="$flags"
    set +e
    "$@"; local status=$?
    set -e
    if [[ "$had" -eq 1 ]]; then export RUSTFLAGS="$old"; else unset RUSTFLAGS; fi
    return "$status"
}

if [[ "$skip_build" -eq 0 ]]; then
    log "[BUILD] CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$project_root/target}"
    log "[BUILD] mode=$build_mode features=$kernel_features"

    cargo build -p veridian-bootloader --target x86_64-unknown-uefi --release

    cargo build -p veridian-kernel --target x86_64-unknown-none --release \
        --features "$kernel_features"

    with_rustflags "-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build -p init --target x86_64-unknown-none --release

    with_rustflags "-C link-arg=-Text_ipc_e2e/ext_ipc_e2e.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build -p ext_ipc_e2e --target x86_64-unknown-none --release
fi

cargo_target="${CARGO_TARGET_DIR:-$project_root/target}"
target_dir="$cargo_target/x86_64-unknown-none/release"
uefi_dir="$cargo_target/x86_64-unknown-uefi/release"

# kernel.bin for the bootloader's \EFI\veridian\kernel.bin module.
local_objcopy=""
sysroot="$(rustc --print sysroot)"
local_objcopy="$(find "$sysroot/lib/rustlib" -type f -name 'llvm-objcopy*' | head -n 1)"
[[ -n "$local_objcopy" ]] || die "llvm-objcopy not found"
"$local_objcopy" -O binary "$target_dir/veridian-kernel" "$target_dir/veridian-kernel.bin"

# Stage the ESP. The initramfs is the CUSTOM pair: the VCMC container
# and the PINNED ELF bytes from kernel/payloads (sha256-gated at boot —
# staging any other bytes is a guaranteed [CM] rejected).
stage="${run_root:-target-ext-ipc-e2e}/build-stage"
mkdir -p "$stage"
cp "$project_root/kernel/payloads/ext_ipc_e2e/manifest.vcmf" "$stage/manifest.vcmf"
cp "$project_root/kernel/payloads/ext_ipc_e2e/ext_ipc_e2e" "$stage/ext_ipc_e2e"
(cd "$stage" && tar --format=ustar -cf initramfs.tar manifest.vcmf ext_ipc_e2e)

mkdir -p "$esp_dir/EFI/BOOT" "$esp_dir/EFI/veridian"
cp "$uefi_dir/veridian-bootloader.efi" "$esp_dir/EFI/BOOT/BOOTX64.EFI"
cp "$target_dir/veridian-kernel.bin" "$esp_dir/EFI/veridian/kernel.bin"
cp "$target_dir/init" "$esp_dir/EFI/veridian/init.elf"
cp "$stage/initramfs.tar" "$esp_dir/EFI/veridian/initramfs.tar"

# OVMF: 4M code+vars preferred (run-phase4-virtio.sh's discovery verbatim).
ovmf_args=()
ovmf_vars_runtime=""
if [[ -n "$run_root" ]]; then
    ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-ext-ipc-e2e.fd"
    mkdir -p "$run_root/ovmf"
else
    ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-ext-ipc-e2e.XXXXXX.fd)"
fi
code="" vars=""
for candidate in /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd; do
    [[ -r "$candidate" ]] && code="$candidate" && break
done
for candidate in /usr/share/OVMF/OVMF_VARS_4M.fd /usr/share/OVMF/OVMF_VARS.fd; do
    [[ -r "$candidate" ]] && vars="$candidate" && break
done
if [[ -n "$code" && -n "$vars" ]]; then
    cp "$vars" "$ovmf_vars_runtime"
    ovmf_args=(-drive "if=pflash,format=raw,readonly=on,file=$code" -drive "if=pflash,format=raw,file=$ovmf_vars_runtime")
else
    for candidate in /usr/share/ovmf/OVMF.fd /usr/share/qemu/OVMF.fd; do
        [[ -r "$candidate" ]] && ovmf_args=(-bios "$candidate") && break
    done
    [[ ${#ovmf_args[@]} -gt 0 ]] || die "OVMF firmware not found"
fi

if [[ "$accel" == "kvm" ]]; then
    cpu_arg="host,migratable=off"
else
    cpu_arg="max"
fi

qemu_args=(
    -accel "$accel"
    -cpu "$cpu_arg"
    -machine q35
    -m "${memory_mib}M"
    -smp "$smp"
    -serial stdio
    -no-reboot
    -no-shutdown
    -drive "format=raw,file=fat:rw:$esp_dir"
    -display none
)
qemu_args+=("${ovmf_args[@]}")

full_cmd="qemu-system-x86_64 ${qemu_args[*]}"
log "[QEMU] Command: $full_cmd"
log "[QEMU] log=$log_path timeout=${timeout_s}s features=$kernel_features accel=$accel smp=$smp"

cmd_side="${log_path%.log}.cmd.txt"
cpu_model="$(lscpu 2>/dev/null | sed -n 's/^Model name:[[:space:]]*//p' | head -n 1)"
load_avg="$(uptime 2>/dev/null)"
{
    echo "timestamp_start=$(date -Iseconds)"
    echo "features=$kernel_features"
    echo "accel=$accel"
    echo "smp=$smp"
    echo "memory_mib=$memory_mib"
    echo "timeout_s=$timeout_s"
    echo "initramfs_sha256=$(sha256sum "$stage/initramfs.tar" | awk '{print $1}')"
    echo "manifest_sha256=$(sha256sum "$stage/manifest.vcmf" | awk '{print $1}')"
    echo "elf_sha256=$(sha256sum "$stage/ext_ipc_e2e" | awk '{print $1}')"
    echo "kernel_bin_sha256=$(sha256sum "$target_dir/veridian-kernel.bin" | awk '{print $1}')"
    echo "backend=WSL2-${accel^^}"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
} > "$cmd_side"

set +e
timeout "$timeout_s" qemu-system-x86_64 "${qemu_args[@]}" >"$log_path" 2>&1
qemu_status=$?
set -e
log "[QEMU] exit_status=$qemu_status (124 = external timeout kill, parked-by-design)"
echo "exit_status=$qemu_status" >> "$cmd_side"
exit "$qemu_status"
