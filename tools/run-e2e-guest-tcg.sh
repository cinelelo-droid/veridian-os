#!/usr/bin/env bash
# e2e-guest-path: the Linux-guest carrier on a QEMU-TCG SVM host.
#
# Same staging shape as `tools/run-qemu-linux-kvm.sh --linux-guest-carrier`
# (vmm_smoke persona + the authored bzImage/initramfs.cpio pair as tar
# members), but the L1 runs under `-accel tcg` with an SVM+NPT CPU model
# so the Linux leg is exercised on a host without /dev/kvm. The guest's
# instructions are TCG-translated (the SVM world switch is QEMU's
# emulation), so the evidence is a real guest log produced by the real
# VeridianOS kernel + vmm_smoke device models -- only the silicon is
# emulated.
#
# Usage: tools/run-e2e-guest-tcg.sh [--debug] [--timeout S] [--memory MiB]
#        [--log PATH] [--no-build] [--input-file PATH]
#
# --input-file: bytes typed into the L1 serial after the guest banner
# (the host console is multiplexed: vmm_smoke forwards COM1 RX bytes
# it receives to the guest UART receive path).
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

build_mode=release
timeout_s=900
memory_mib=512
log_path="target/e2e-guest-tcg.log"
do_build=1
input_file=""
cpu_model="${E2E_TCG_CPU:-max,+svm,+npt,+nrip-save}"
# NRIP-save is not emulated by stock QEMU TCG (TCG_SVM_FEATURES), and
# the SVM run arm refuses entry without it (P29-R5). E2E_QEMU names a
# QEMU build carrying the NRIP-save patch (kernel/logs/e2e-guest-path/
# qemu-tcg-nrips.patch); stock QEMU reproduces the pinned refusal.
qemu_bin="${E2E_QEMU:-qemu-system-x86_64}"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --debug) build_mode=debug; shift ;;
        --timeout) timeout_s="${2:?}"; shift 2 ;;
        --memory) memory_mib="${2:?}"; shift 2 ;;
        --log) log_path="${2:?}"; shift 2 ;;
        --no-build) do_build=0; shift ;;
        --input-file) input_file="${2:?}"; shift 2 ;;
        *) echo "unknown arg: $1" >&2; exit 2 ;;
    esac
done

release_args=()
[[ "$build_mode" == release ]] && release_args+=(--release)
features="r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm"
user_flags="-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"
init_flags="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"

guest_dir="target/linux-guest"
if [[ ! -r "$guest_dir/bzImage" || ! -r "$guest_dir/initramfs.cpio" ]]; then
    mkdir -p "$guest_dir"
    cp kernel/payloads/linux/bzImage kernel/payloads/linux/initramfs.cpio "$guest_dir/"
fi

target_dir="target/x86_64-unknown-none/${build_mode}"
if [[ "$do_build" -eq 1 ]]; then
    cargo build -p veridian-bootloader --target x86_64-unknown-uefi "${release_args[@]}"
    cargo build -p veridian-kernel --target x86_64-unknown-none "${release_args[@]}" --features "$features"
    RUSTFLAGS="$init_flags" cargo build -p init --target x86_64-unknown-none "${release_args[@]}"
    RUSTFLAGS="$user_flags" cargo build -p vmm_smoke --target x86_64-unknown-none "${release_args[@]}"
fi

cp "${target_dir}/vmm_smoke" target/vmm_smoke.elf
cp "$guest_dir/bzImage" target/bzImage
cp "$guest_dir/initramfs.cpio" target/initramfs.cpio
(cd target && tar --format=ustar -cf initramfs.tar vmm_smoke.elf bzImage initramfs.cpio)

sysroot="$(rustc --print sysroot)"
objcopy="$(find "$sysroot/lib/rustlib" -type f -name 'llvm-objcopy*' | head -n 1)"
"$objcopy" -O binary "${target_dir}/veridian-kernel" "${target_dir}/veridian-kernel.bin"

esp_dir="target/esp-e2e"
rm -rf "$esp_dir"
mkdir -p "$esp_dir/EFI/BOOT" "$esp_dir/EFI/veridian"
cp "target/x86_64-unknown-uefi/${build_mode}/veridian-bootloader.efi" "$esp_dir/EFI/BOOT/BOOTX64.EFI"
cp "${target_dir}/veridian-kernel.bin" "$esp_dir/EFI/veridian/kernel.bin"
cp "${target_dir}/init" "$esp_dir/EFI/veridian/init.elf"
cp target/initramfs.tar "$esp_dir/EFI/veridian/initramfs.tar"

mkdir -p target/ovmf "$(dirname "$log_path")"
cp /usr/share/OVMF/OVMF_VARS_4M.fd target/ovmf/OVMF_VARS-e2e.fd

qemu_args=(
    -m "${memory_mib}M" -smp 1 -no-reboot -no-shutdown -display none
    -drive "if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd"
    -drive "if=pflash,format=raw,file=target/ovmf/OVMF_VARS-e2e.fd"
    -drive "format=raw,file=fat:rw:${project_root}/${esp_dir}"
    -accel tcg -cpu "$cpu_model"
    -serial stdio
)
# E2E_QEMU_EXTRA: extra QEMU arguments (e.g. a monitor socket), split on spaces.
if [[ -n "${E2E_QEMU_EXTRA:-}" ]]; then
    read -r -a qemu_extra <<<"$E2E_QEMU_EXTRA"
    qemu_args+=("${qemu_extra[@]}")
fi
echo "[e2e] $qemu_bin ${qemu_args[*]}" | tee "$log_path"

run_qemu() {
    if [[ -n "$input_file" ]]; then
        # Feed typed input once the guest init banner is on the wire.
        (
            while ! grep -q "VeridianOS Linux guest init reached\|/ # \|~ # " "$log_path" 2>/dev/null; do
                sleep 2
            done
            sleep 5
            cat "$input_file"
            sleep "$timeout_s"
        ) | timeout "$timeout_s" "$qemu_bin" "${qemu_args[@]}" 2>&1
    else
        timeout "$timeout_s" "$qemu_bin" "${qemu_args[@]}" </dev/null 2>&1
    fi
}

set +e
run_qemu | while IFS= read -r line; do
    printf '%s\n' "$line" >> "$log_path"
    if [[ "$line" == *"[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"* ]]; then
        pkill -f "OVMF_VARS-e2e.fd" 2>/dev/null
    fi
done
set -e
echo "[e2e] log: $log_path ($(wc -l < "$log_path") lines)"
