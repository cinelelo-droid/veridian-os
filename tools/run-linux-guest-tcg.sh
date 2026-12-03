#!/usr/bin/env bash
# run-linux-guest-tcg.sh — the Linux-guest carrier on a TCG (or WHPX) host.
#
# WHY THIS EXISTS
# ---------------
# The only runners that stage the Linux-guest carrier triple
# (`{vmm_smoke.elf, bzImage, initramfs.cpio}`) were
# tools/run-w3-linux-guest-r2.sh and tools/run-qemu-linux-kvm.sh -- both
# require Linux + /dev/kvm (nested SVM on the AMD box). On a Windows host
# there is no KVM at all, so the entire staging half of the boot -- the
# bzImage parse, the guest-RAM plan, the GPA map, the entry-state
# authoring -- was unrunnable here, and the only reachable statement was
# the inherited "K-parked on the AMD nested-KVM box".
#
# This runner ports the *staging* half to any host QEMU can accelerate, so
# the furthest reachable stage is measured rather than inherited:
#
#   ESP:
#     EFI/BOOT/BOOTX64.EFI      veridian-bootloader (uefi)
#     EFI/veridian/kernel.bin   veridian-kernel (objcopy -O binary)
#     EFI/veridian/init.elf     init
#     EFI/veridian/initramfs.tar  vmm_smoke.elf + bzImage + initramfs.cpio
#
# Matches init/src/loader.rs:2453-2460, which declares exactly those two
# payload members (bzImage with PayloadSkip::BzSetupSects, initramfs.cpio
# with PayloadSkip::None) for the `vmm_smoke.elf` driver domain.
#
# ACCELERATOR IS A PARAMETER, NOT AN ASSUMPTION
# ---------------------------------------------
#   --accel tcg    the pinned refusal profile: -cpu qemu64,+svm,+npt.
#                  QEMU masks SVM NRIPS here (measured:
#                  "warning: TCG doesn't support requested feature:
#                  CPUID[eax=8000000Ah].EDX.nrip-save [bit 3]"), so the
#                  kernel's nrips gate refuses SYS_VCPU_RUN before entry.
#   --accel whpx   Windows Hypervisor Platform, -cpu max,+svm,+npt,+nrip-save.
#   --accel auto   whpx when QEMU reports it, else tcg.
#
# The serial log is the artifact. The script prints the furthest stage it
# found and never claims entry it did not observe.
#
# Usage:
#   tools/run-linux-guest-tcg.sh [--accel auto|tcg|whpx] [--timeout S]
#                                [--run-root DIR] [--skip-build]
#                                [--features CSV] [--qemu PATH]
set -uo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

accel="auto"
timeout_s=300
run_root="${RUN_ROOT:-target/l4-linuxboot}"
skip_build=0
no_run=0
kernel_features="${KERNEL_FEATURES:-r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor}"
qemu_bin="${QEMU:-}"
# The canonical carrier runner (tools/run-w3-linux-guest-r2.sh:44) uses 512;
# the vmm domain declares a 72-pool (~288 MiB) untyped band that the
# payload window stages out of, so a smaller guest starves staging.
memory_mib=512

usage() { sed -n '2,45p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        --accel)     accel="${2:?missing accel}"; shift 2 ;;
        --timeout)   timeout_s="${2:?missing seconds}"; shift 2 ;;
        --run-root)  run_root="${2:?missing dir}"; shift 2 ;;
        --features)  kernel_features="${2:?missing features}"; shift 2 ;;
        --qemu)      qemu_bin="${2:?missing path}"; shift 2 ;;
        --memory)    memory_mib="${2:?missing MiB}"; shift 2 ;;
        --skip-build) skip_build=1; shift ;;
        --no-run)    no_run=1; shift ;;
        -h|--help)   usage; exit 0 ;;
        *) echo "[ERROR] unknown argument: $1" >&2; exit 2 ;;
    esac
done

log() { printf '%s\n' "$*"; }
die() { printf '[ERROR] %s\n' "$*" >&2; exit 1; }

# --- QEMU discovery (must tolerate a PATH-less install) -----------------
if [[ -z "$qemu_bin" ]]; then
    if command -v qemu-system-x86_64 >/dev/null 2>&1; then
        qemu_bin="$(command -v qemu-system-x86_64)"
    else
        for cand in "/c/Program Files/qemu/qemu-system-x86_64.exe" \
                    "/c/Program Files (x86)/qemu/qemu-system-x86_64.exe"; do
            [[ -x "$cand" ]] && { qemu_bin="$cand"; break; }
        done
    fi
fi
[[ -n "$qemu_bin" && -x "$qemu_bin" ]] || die "qemu-system-x86_64 not found (pass --qemu PATH)"
log "[QEMU] binary: $qemu_bin"

# Windows QEMU needs Windows-shaped paths on the command line.
winpath() {
    if command -v cygpath >/dev/null 2>&1; then cygpath -m "$1"; else printf '%s' "$1"; fi
}

qemu_accels="$("$qemu_bin" -accel help 2>&1 | tr -d '\r')"
log "[QEMU] accelerators: $(printf '%s' "$qemu_accels" | tail -n +2 | tr '\n' ' ')"
if [[ "$accel" == "auto" ]]; then
    if printf '%s' "$qemu_accels" | grep -qx 'whpx'; then accel="whpx"; else accel="tcg"; fi
fi

case "$accel" in
    tcg)
        accel_args=(-accel tcg)
        cpu_args=(-machine q35 -cpu "qemu64,+svm,+npt")
        ;;
    whpx)
        printf '%s' "$qemu_accels" | grep -qx 'whpx' || die "WHPX not available in this QEMU"
        accel_args=(-accel "whpx,kernel-irqchip=off")
        cpu_args=(-machine q35 -cpu "max,+nx,+xsave,+svm,+npt,+nrip-save")
        ;;
    kvm)
        accel_args=(-accel kvm)
        cpu_args=(-machine q35 -cpu "host,+nx,+xsave,+svm,+npt,+nrip-save")
        ;;
    *) die "unknown --accel: $accel (want auto|tcg|whpx|kvm)" ;;
esac
log "[RUN] accel=$accel features=$kernel_features smp=1 mem=${memory_mib}M timeout=${timeout_s}s"

# --- Payload presence (checked before any build) -----------------------
guest_dir="$project_root/target/linux-guest"
if [[ ! -r "$guest_dir/bzImage" || ! -r "$guest_dir/initramfs.cpio" ]]; then
    mkdir -p "$guest_dir"
    for pair in "bzImage:kernel/payloads/linux/bzImage" \
                "initramfs.cpio:kernel/payloads/linux/initramfs.cpio"; do
        name="${pair%%:*}"; src="${pair#*:}"
        [[ -r "$project_root/$src" ]] || die "payload missing: $src"
        cp "$project_root/$src" "$guest_dir/$name"
    done
fi
log "[PAYLOAD] bzImage        $(stat -c %s "$guest_dir/bzImage") bytes"
log "[PAYLOAD] initramfs.cpio $(stat -c %s "$guest_dir/initramfs.cpio") bytes"

ovmf_code_src=""
for cand in "$project_root/target/ovmf/OVMF_CODE.fd" \
            "/c/Program Files/qemu/share/edk2-x86_64-code.fd"; do
    [[ -r "$cand" ]] && { ovmf_code_src="$cand"; break; }
done
ovmf_vars_src=""
for cand in "$project_root/target/ovmf/OVMF_VARS.fd" \
            "/c/Program Files/qemu/share/edk2-i386-vars.fd"; do
    [[ -r "$cand" ]] && { ovmf_vars_src="$cand"; break; }
done
[[ -n "$ovmf_code_src" ]] || die "OVMF code not found"
[[ -n "$ovmf_vars_src" ]] || die "OVMF vars not found"

esp_dir="$project_root/$run_root/esp"
log_path="$project_root/$run_root/serial-$accel.log"
mkdir -p "$run_root"

# --- Build + stage -----------------------------------------------------
stage_carrier() {
    log "======================================================"
    log "= VeridianOS Linux-guest carrier (TCG/WHPX staging)   ="
    log "======================================================"

    local init_rl="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"
    local vmm_rl="-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"

    log "[BUILD] bootloader (uefi, release)"
    cargo build -p veridian-bootloader --target x86_64-unknown-uefi --release || return 1

    log "[BUILD] kernel (release, features=$kernel_features)"
    cargo build -p veridian-kernel --target x86_64-unknown-none --release \
        --features "$kernel_features" || return 1

    log "[BUILD] init (release)"
    RUSTFLAGS="$init_rl" cargo build -p init --target x86_64-unknown-none --release || return 1

    log "[BUILD] vmm_smoke (release)"
    RUSTFLAGS="$vmm_rl" cargo build -p vmm_smoke --target x86_64-unknown-none --release || return 1

    local tdir="target/x86_64-unknown-none/release"
    local udir="target/x86_64-unknown-uefi/release"
    [[ -f "$udir/veridian-bootloader.efi" ]] || die "bootloader EFI missing"

    # The tar members must be named exactly as init/src/loader.rs declares.
    cp "$tdir/vmm_smoke" target/vmm_smoke.elf || return 1
    cp "$guest_dir/bzImage" target/bzImage || return 1
    cp "$guest_dir/initramfs.cpio" target/initramfs.cpio || return 1
    ( cd target && tar --format=ustar -cf initramfs.tar vmm_smoke.elf bzImage initramfs.cpio ) || return 1

    local sysroot objcopy
    sysroot="$(rustc --print sysroot)"
    objcopy="$(find "$sysroot/lib/rustlib" -type f -name 'llvm-objcopy*' | head -n 1)"
    [[ -n "$objcopy" ]] || die "llvm-objcopy not found (rustup component add llvm-tools-preview)"
    "$objcopy" -O binary "$tdir/veridian-kernel" target/veridian-kernel.bin || return 1

    rm -rf "$esp_dir"
    mkdir -p "$esp_dir/EFI/BOOT" "$esp_dir/EFI/veridian"
    cp "$udir/veridian-bootloader.efi" "$esp_dir/EFI/BOOT/BOOTX64.EFI" || return 1
    cp target/veridian-kernel.bin      "$esp_dir/EFI/veridian/kernel.bin" || return 1
    cp "$tdir/init"                    "$esp_dir/EFI/veridian/init.elf" || return 1
    cp target/initramfs.tar            "$esp_dir/EFI/veridian/initramfs.tar" || return 1

    log "[IMAGE] ESP:"
    find "$esp_dir" -type f -printf '        %P (%s bytes)\n' | sort
    return 0
}

if [[ "$skip_build" -eq 0 ]]; then
    stage_carrier || die "build/stage failed"
else
    [[ -f "$esp_dir/EFI/veridian/kernel.bin" ]] || die "--skip-build but ESP is not staged"
    log "[BUILD] skipped (reusing $esp_dir)"
fi

if [[ "$no_run" -eq 1 ]]; then
    log "[STAGE] --no-run: ESP staged at $esp_dir; not launching QEMU"
    exit 0
fi

# --- Fresh writable VARS per run (stale VARS falls to the UEFI shell) --
cp "$ovmf_vars_src" "$run_root/OVMF_VARS.fd" || die "cannot seed OVMF VARS"

# --- Run --------------------------------------------------------------
qemu_args=(
    -m "${memory_mib}M"
    -smp 1
    -no-reboot -no-shutdown
    -display none
    -serial "file:$(winpath "$log_path")"
    -drive "if=pflash,format=raw,readonly=on,file=$(winpath "$ovmf_code_src")"
    -drive "if=pflash,format=raw,file=$(winpath "$run_root/OVMF_VARS.fd")"
    -drive "format=raw,file=fat:rw:$(winpath "$esp_dir")"
)
qemu_args+=("${accel_args[@]}" "${cpu_args[@]}")

log "[QEMU] command:"
log "  \"$qemu_bin\" $(printf '%q ' "${qemu_args[@]}")"
log "[QEMU] serial -> $log_path"

: > "$log_path"
set +e
timeout "${timeout_s}s" "$qemu_bin" "${qemu_args[@]}" > "$run_root/qemu-$accel.stdout" 2>&1
rc=$?
set -e
log "[QEMU] exit rc=$rc (124 = the designed timeout; the guest idles post-evidence)"

[[ -s "$log_path" ]] || die "serial log is empty: $log_path"
log "[SERIAL] $(wc -c < "$log_path") bytes, $(wc -l < "$log_path") lines"

# --- Furthest-stage census --------------------------------------------
# Ordered from the outside in. The highest line found is the claim.
stages=(
    "bootloader|\[BOOT\] VeridianOS Bootloader"
    "kernel-boot|\[KERN\] VeridianOS boot"
    "hyp-probe|\[SVM\]|\[HYP\]|\[VMX\]"
    "vmm-spawn|vmm_smoke"
    "w4-consumer|w4 consumer: payload window live"
    "w4-bzimage|w4 bzImage: protocol="
    "w4-plan|w4 plan: ram="
    "w4-entry|w4 enter |w4 exit "
    "vcpu-run-refused|w4 vcpu_run FAILED"
    "linux-version|Linux version"
    "init-reached|guest: /init reached"
)
furthest="none"
for entry in "${stages[@]}"; do
    label="${entry%%|*}"; pat="${entry#*|}"
    if grep -qE "$pat" "$log_path" 2>/dev/null; then furthest="$label"; fi
done

log ""
log "=== FURTHEST OBSERVED STAGE: $furthest ==="
for entry in "${stages[@]}"; do
    label="${entry%%|*}"; pat="${entry#*|}"
    if grep -qE "$pat" "$log_path" 2>/dev/null; then
        log "  [present] $label"
    else
        log "  [absent ] $label"
    fi
done

log ""
log "--- decisive lines ---"
grep -nE "SVM\]|\[HYP\]|\[VMX\]|w4 |MissingCapability|FAILED|Linux version|/init reached|PANIC" "$log_path" 2>/dev/null | tail -n 40
exit 0
