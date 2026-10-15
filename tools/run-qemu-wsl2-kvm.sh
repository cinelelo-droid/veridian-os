#!/usr/bin/env bash
# run-qemu-wsl2-kvm.sh — Windows-host QEMU/KVM bridge for VeridianOS.
#
# tools/run-qemu.ps1 refuses the SVM LinuxGuestSmoke path on Windows (no KVM,
# and it rejects a silent TCG fallback because TCG cannot provide a safe
# nRIP advance). WSL2 on Windows 11 with AMD nested virtualization exposes
# /dev/kvm inside the distro, so QEMU can run there with
#   -accel kvm -cpu host,migratable=off,+nx,+xsave,+svm,+npt,+nrip-save
# and VeridianOS boots as an L2 guest able to VMRUN its own L3 guest.
# migratable=off is required: with the default migratable=on QEMU filters
# the invariant-TSC CPUID bit (0x8000_0007:EDX[8]) out of -cpu host, and the
# R0.2B-I.3A bootstrap-deadline clock selection then fails closed with
# MissingInvariantTsc -> BSP-only before INIT (APs never receive INIT-SIPI).
# This restores the WS4-CANON-1 canonical env (cpu=host,migratable=off).
#
# This script runs from Git Bash on the Windows host. It expects the ESP to
# be staged already (tools/create-disk.ps1 with the right -KernelFeatures and
# VERIDIAN_LINUX_BZIMAGE / VERIDIAN_LINUX_INITRAMFS env vars when the embedded
# Linux payload is wanted) and only owns the QEMU side. It is deliberately
# additive: tools/run-qemu-linux-kvm.sh remains the native Linux-host path;
# this one adds the WSL2 nested-virt host profile.
#
# Usage (from Git Bash, repo root of your worktree):
#   tools/run-qemu-wsl2-kvm.sh [--distro Ubuntu] [--timeout SECS] \
#       [--memory MiB] [--smp N] [--log PATH] [--com2-socket PATH]
#
# Defaults: distro=Ubuntu, timeout=150s, memory=256M, smp=4,
#   log=kernel/logs/lane04/wsl2-kvm-<timestamp>.serial.txt
#
# --com2-socket PATH adds a second `-serial` backend: the machine's COM2
#   (0x2f8/IRQ3) becomes a unix-socket server at PATH *inside* the WSL
#   distro (server=on,wait=off — QEMU does not wait for a client and
#   guest bytes written while no client is connected are dropped by the
#   chardev). The SVM Linux model bridges the *guest's* COM2 onto this
#   port, so PATH is the interactive ttyS1 transport. Connect a client
#   early — before the guest shell exists — to catch the prompt.
#
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

distro="Ubuntu"
timeout_s=150
memory_mib=256
smp_cpus=4
log_path=""
com2_socket=""

usage() {
    sed -n '2,40p' "${BASH_SOURCE[0]}"
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --distro)  distro="${2:?missing distro}"; shift 2 ;;
        --timeout) timeout_s="${2:?missing seconds}"; shift 2 ;;
        --memory)  memory_mib="${2:?missing MiB}"; shift 2 ;;
        --smp)     smp_cpus="${2:?missing cpu count}"; shift 2 ;;
        --log)     log_path="${2:?missing path}"; shift 2 ;;
        --com2-socket) com2_socket="${2:?missing com2 socket path}"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) echo "[ERROR] unknown argument: $1" >&2; exit 1 ;;
    esac
done

die() { printf '[ERROR] %s\n' "$*" >&2; exit 1; }

[[ -f "target/esp/EFI/BOOT/BOOTX64.EFI" ]] \
    || die "target/esp not staged; run create-disk.ps1 first"
[[ -f "target/esp/EFI/veridian/kernel.bin" ]] \
    || die "kernel.bin missing from target/esp; run create-disk.ps1 first"

# Resolve the worktree ESP dir to the WSL-side mount path (drvfs /mnt/<drv>).
win_root="$(cd target/esp && pwd -W 2>/dev/null || pwd)"
esp_wsl="$(wsl -d "$distro" -- wslpath -u "$win_root" 2>/dev/null | tr -d '\r')"
[[ -n "$esp_wsl" ]] || die "could not map $win_root into WSL distro $distro"

# --- WSL2 KVM preflight ----------------------------------------------------
wsl -d "$distro" -- bash -c '
    set -e
    [[ -e /dev/kvm ]] || { echo "HostKvmUnavailable: /dev/kvm missing in WSL2"; exit 1; }
    flags="$(grep -m1 "^flags" /proc/cpuinfo || true)"
    for f in svm npt nrip_save; do
        grep -qw "$f" <<<"$flags" || { echo "Missing CPU flag in WSL2: $f"; exit 1; }
    done
    command -v qemu-system-x86_64 >/dev/null \
        || { echo "qemu-system-x86_64 not installed in WSL2"; exit 1; }
    [[ -r /usr/share/OVMF/OVMF_CODE_4M.fd ]] \
        || { echo "OVMF_CODE_4M.fd missing in WSL2 (apt install ovmf)"; exit 1; }
    echo "[WSL2] KVM ok; kvm_amd nested=$(cat /sys/module/kvm_amd/parameters/nested 2>/dev/null || echo "?")"
' || die "WSL2 KVM preflight failed"

# --- Stage ESP + OVMF VARS inside WSL (tmpfs, avoids drvfs quirks) ---------
wsl -d "$distro" -- bash -c "
    set -e
    rm -rf /tmp/veridian-wsl-run
    mkdir -p /tmp/veridian-wsl-run
    cp -r '$esp_wsl' /tmp/veridian-wsl-run/esp
    cp /usr/share/OVMF/OVMF_VARS_4M.fd /tmp/veridian-wsl-run/OVMF_VARS.fd
"

if [[ -z "$log_path" ]]; then
    mkdir -p kernel/logs/lane04
    log_path="kernel/logs/lane04/wsl2-kvm-$(date +%Y%m%d-%H%M%S).serial.txt"
fi
mkdir -p "$(dirname "$log_path")"

echo "[QEMU-WSL2] accel=kvm cpu=host,migratable=off,+nx,+xsave,+svm,+npt,+nrip-save mem=${memory_mib}M smp=${smp_cpus} timeout=${timeout_s}s"
echo "[QEMU-WSL2] serial -> $log_path"

# Second -serial backend → the machine's COM2 (0x2f8/IRQ3). The SVM
# Linux model bridges guest ttyS1 onto it; unix-socket server so a
# scripted client can attach/detach without QEMU lifecycle coupling.
com2_args=""
if [[ -n "$com2_socket" ]]; then
    echo "[QEMU-WSL2] com2 -> unix:$com2_socket (server,nowait)"
    com2_args="-serial unix:${com2_socket},server=on,wait=off"
fi

set +e
wsl -d "$distro" -- bash -c "
    timeout --foreground ${timeout_s}s qemu-system-x86_64 \
        -m ${memory_mib}M \
        -serial stdio \
        ${com2_args} \
        -no-reboot -no-shutdown \
        -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
        -drive if=pflash,format=raw,file=/tmp/veridian-wsl-run/OVMF_VARS.fd \
        -drive format=raw,file=fat:rw:/tmp/veridian-wsl-run/esp \
        -display none \
        -accel kvm \
        -cpu host,migratable=off,+nx,+xsave,+svm,+npt,+nrip-save \
        -smp ${smp_cpus} \
        -D /tmp/veridian-wsl-run/qemu-debug.log \
        -d int,cpu_reset
" 2>&1 | tee "$log_path"
set -e

wsl -d "$distro" -- bash -c 'pkill -f "qemu-system-x86_64.*veridian-wsl-run" 2>/dev/null; true' || true

echo "[QEMU-WSL2] done; log: $log_path"
