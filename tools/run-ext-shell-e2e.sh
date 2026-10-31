#!/usr/bin/env bash
# tools/run-ext-shell-e2e.sh — lane ext-shell-e2e carrier runner: the
# ttyS0 shell-prompt leg's real-run driver (cloned from
# tools/run-w3-linux-guest-r2.sh's --linux-guest-carrier shape, with
# run-qemu-linux-kvm.sh's vendor-autodetect launch folded in).
#
# The leg's question: with the honest LDD buildroot payload staged
# (target/linux-guest/{bzImage,initramfs.cpio} — /init execs /bin/sh on
# /dev/console), does the L2 guest print a shell prompt on ttyS0 and
# answer a host-sent command through the staged wire feed (the w13/w14
# arm — same injection door, zero new doors), or where does it stop?
# Every stop is named verbatim in the sidecar bound block; never
# fabricated.
#
# Environment precondition (fail-closed probe): /dev/kvm usable AND a
# vendor flag in cpuinfo — `svm` selects the AMD launch shape
# (-cpu host,+nx,+xsave,+svm,+npt,+nrip-save per
# run-qemu-linux-kvm.sh's authored AMD arm), `vmx` the Intel shape
# (-cpu host). Neither → exit 3, the leg stays
# authored-run-ready-parked.
#
# Evidence (sha-paired in the sidecars, verbatim logs never regen):
#   kernel/logs/ext-shell-e2e/carrier-release.host-smp1-m768.log
#   kernel/logs/ext-shell-e2e/carrier-release.host-smp1-m768.cmd.txt
#   kernel/logs/solo-integration/ext-shell-e2e.cmd.txt  (lane record)
#
# Does not modify permanent target/esp beyond optional
# CARGO_TARGET_DIR. Exit: 0 on the terminal marker; 1 failures; 2
# usage; 3 env precondition; 124 timeout (bound observed — the sidecar
# records it).
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

build_mode="release"
memory_mib=768
smp=1
timeout_s=300
repeat_n=1
log_path=""
esp_dir=""
run_root="${RUN_ROOT:-}"
skip_build=0
vendor="auto"

usage() {
    cat <<'USAGE'
Usage: tools/run-ext-shell-e2e.sh [options]

  --smp N             QEMU -smp N (default: 1 — the canonical carrier shape)
  --memory MiB        QEMU RAM (default: 768 — the w15 m768 carrier shape)
  --repeat N          Boot iterations (default: 1)
  --timeout SECONDS   External timeout per iteration (default: 300)
  --log PATH          Serial log path (required unless RUN_ROOT set)
  --esp DIR           Temporary ESP directory (required unless RUN_ROOT set)
  --run-root DIR      Artifact root; defaults log/esp/ovmf under it
  --skip-build        Reuse already-built ESP contents
  --debug             Debug build instead of release
  --vendor auto|amd|intel   Host virtualization vendor (default: auto)
USAGE
}

log() { printf '%s\n' "$*"; }
die() { printf '[ERROR] %s\n' "$*" >&2; exit 1; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        --smp) smp="${2:?}"; shift 2 ;;
        --memory) memory_mib="${2:?}"; shift 2 ;;
        --repeat) repeat_n="${2:?}"; shift 2 ;;
        --timeout) timeout_s="${2:?}"; shift 2 ;;
        --log) log_path="${2:?}"; shift 2 ;;
        --esp) esp_dir="${2:?}"; shift 2 ;;
        --run-root) run_root="${2:?}"; shift 2 ;;
        --skip-build) skip_build=1; shift ;;
        --debug) build_mode="debug"; shift ;;
        --vendor) vendor="${2:?}"; shift 2
            case "$vendor" in auto|amd|intel) ;; *) die "unknown vendor: $vendor" ;; esac ;;
        -h|--help) usage; exit 0 ;;
        *) die "unknown argument: $1" ;;
    esac
done

[[ "$repeat_n" =~ ^[0-9]+$ ]] && [[ "$repeat_n" -ge 1 ]] || die "--repeat must be a positive integer"

export PATH="$PATH:$HOME/.cargo/bin"
command -v cargo >/dev/null || die "cargo not found"
command -v qemu-system-x86_64 >/dev/null || die "qemu-system-x86_64 not found"
command -v timeout >/dev/null || die "timeout not found"
command -v tar >/dev/null || die "tar not found"
command -v sha256sum >/dev/null || die "sha256sum not found"
command -v lscpu >/dev/null || die "lscpu not found"
command -v uptime >/dev/null || die "uptime not found"
command -v uname >/dev/null || die "uname not found"

[[ -e /dev/kvm ]] || die "HostKvmUnavailable: /dev/kvm not found"
test -r /dev/kvm -a -w /dev/kvm || die "HostKvmUnavailable: /dev/kvm not accessible"

cpu_flags="$(grep -m1 '^flags' /proc/cpuinfo || true)"
if [[ "$vendor" == "auto" ]]; then
    if grep -qw svm <<<"$cpu_flags"; then vendor="amd"
    elif grep -qw vmx <<<"$cpu_flags"; then vendor="intel"
    else die "HostCpuVirtUnavailable: neither svm nor vmx in /proc/cpuinfo flags"
    fi
fi

case "$vendor" in
    amd)
        for flag in svm npt nrip_save; do
            grep -qw "$flag" <<<"$cpu_flags" || die "HostCpuVirtUnavailable: missing cpu flag $flag (SVM run arm gates on it, P29-R5)"
        done
        qemu_cpu_args=(-cpu "host,+nx,+xsave,+svm,+npt,+nrip-save")
        backend_label="nested-SVM-KVM-AMD"
        ;;
    intel)
        grep -qw vmx <<<"$cpu_flags" || die "HostCpuVirtUnavailable: missing cpu flag vmx"
        qemu_cpu_args=(-cpu "host")
        backend_label="nested-VMX-KVM-Intel"
        ;;
esac
log "[KVM] vendor=$vendor backend=$backend_label smp=$smp mem=${memory_mib}M"

if [[ -n "$run_root" ]]; then
    mkdir -p "$run_root"/{logs,esp,ovmf,disks}
    [[ -n "$esp_dir" ]] || esp_dir="$run_root/esp"
    [[ -n "$log_path" ]] || log_path="$run_root/logs/ext-shell-e2e.log"
    : "${CARGO_TARGET_DIR:=$run_root/target}"
    export CARGO_TARGET_DIR
fi

[[ -n "$log_path" ]] || die "--log or --run-root required"
[[ -n "$esp_dir" ]] || die "--esp or --run-root required"
mkdir -p "$(dirname "$log_path")" "$esp_dir"

release_args=()
[[ "$build_mode" == "release" ]] && release_args+=(--release)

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

# ── the carrier staging (run-qemu-linux-kvm.sh's build_guest_carrier_disk
# shape verbatim: vmm_smoke.elf + bzImage + initramfs.cpio tar members,
# kernel features the authored carrier triple) ──
build_guest_carrier_disk() {
    local kernel_features="r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor"
    local guest_dir="target/linux-guest"
    local cargo_target="${CARGO_TARGET_DIR:-$project_root/target}"

    [[ -r "$guest_dir/bzImage" && -r "$guest_dir/initramfs.cpio" ]] || \
        die "linux-guest payload missing under $guest_dir — run tools/linux-guest/build.sh first"

    log "[BUILD] CARGO_TARGET_DIR=$cargo_target mode=$build_mode features=$kernel_features"

    cargo build -p veridian-bootloader --target x86_64-unknown-uefi "${release_args[@]}"

    cargo build -p veridian-kernel --target x86_64-unknown-none \
        --features "$kernel_features" "${release_args[@]}"

    with_rustflags "-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build -p init --target x86_64-unknown-none "${release_args[@]}"

    with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build -p vmm_smoke --target x86_64-unknown-none "${release_args[@]}"

    local target_dir="$cargo_target/x86_64-unknown-none/${build_mode}"
    local uefi_dir="$cargo_target/x86_64-unknown-uefi/${build_mode}"
    cp "${target_dir}/vmm_smoke" target/vmm_smoke.elf
    cp "$guest_dir/bzImage" target/bzImage
    cp "$guest_dir/initramfs.cpio" target/initramfs.cpio
    (cd target && tar --format=ustar -cf initramfs.tar vmm_smoke.elf bzImage initramfs.cpio)

    local kernel_elf="${target_dir}/veridian-kernel"
    local kernel_bin="${target_dir}/veridian-kernel.bin"
    local sysroot objcopy
    sysroot="$(rustc --print sysroot)"
    objcopy="$(find "$sysroot/lib/rustlib" -type f -name 'llvm-objcopy*' | head -n 1)"
    [[ -n "$objcopy" ]] || die "llvm-objcopy not found; run: rustup component add llvm-tools-preview"
    "$objcopy" -O binary "$kernel_elf" "$kernel_bin"

    mkdir -p "$esp_dir/EFI/BOOT" "$esp_dir/EFI/veridian"
    cp "${uefi_dir}/veridian-bootloader.efi" "$esp_dir/EFI/BOOT/BOOTX64.EFI"
    cp "$kernel_bin" "$esp_dir/EFI/veridian/kernel.bin"
    cp "${target_dir}/init" "$esp_dir/EFI/veridian/init.elf"
    cp target/initramfs.tar "$esp_dir/EFI/veridian/initramfs.tar"

    log "[IMAGE] Staged ESP at $esp_dir:"
    find "$esp_dir" -type f -printf '        %P (%s bytes)\n' | sort
}

find_ovmf_args() {
    local ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-ext-shell-e2e.fd"
    mkdir -p "$run_root/ovmf"
    local code="" vars=""
    for candidate in /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd; do
        [[ -r "$candidate" ]] && code="$candidate" && break
    done
    for candidate in /usr/share/OVMF/OVMF_VARS_4M.fd /usr/share/OVMF/OVMF_VARS.fd; do
        [[ -r "$candidate" ]] && vars="$candidate" && break
    done
    [[ -n "$code" && -n "$vars" ]] || die "OVMF firmware not found (install ovmf)"
    cp "$vars" "$ovmf_vars_runtime"
    ovmf_args=(-drive "if=pflash,format=raw,readonly=on,file=$code" \
               -drive "if=pflash,format=raw,file=$ovmf_vars_runtime")
}

if [[ "$skip_build" -eq 0 ]]; then
    build_guest_carrier_disk
else
    [[ -f "$esp_dir/EFI/veridian/kernel.bin" ]] || die "skip-build but missing $esp_dir/EFI/veridian/kernel.bin"
fi

# The terminal marker the run gates on — vmm_smoke's own teardown line.
run_one() {
    local iter_log="$1"; shift
    local qemu_args=("$@")
    local saw_exit=0
    local deadline=$((SECONDS + timeout_s))
    log "[QEMU] Command: qemu-system-x86_64 ${qemu_args[*]}"
    : > "$iter_log"
    set +e
    coproc QEMU_RUN { qemu-system-x86_64 "${qemu_args[@]}" 2>&1; }
    local qemu_pid=$QEMU_RUN_PID
    while true; do
        local line=""
        if IFS= read -r -t 1 line <&"${QEMU_RUN[0]}"; then
            printf '%s\n' "$line" >> "$iter_log"
            if [[ "$line" == *"[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"* ]]; then
                saw_exit=1
                sleep 1
                kill "$qemu_pid" 2>/dev/null
                break
            fi
        else
            if ! kill -0 "$qemu_pid" 2>/dev/null; then break; fi
            if [[ "$SECONDS" -ge "$deadline" ]]; then
                kill "$qemu_pid" 2>/dev/null
                break
            fi
        fi
    done
    wait "$qemu_pid" 2>/dev/null
    set -e
    [[ "$saw_exit" -eq 1 ]]
}

overall_status=0
marker_misses=0
for ((i = 1; i <= repeat_n; i++)); do
    if [[ "$repeat_n" -eq 1 ]]; then iter_log="$log_path"; else iter_log="${log_path%.log}.r${i}.log"; fi
    iter_side="${iter_log%.log}.cmd.txt"
    log "[QEMU] iteration $i/$repeat_n log=$iter_log"

    # Fresh OVMF VARS per rep (stale VARS falls to the UEFI shell).
    find_ovmf_args
    qemu_args=(
        -accel kvm
        "${qemu_cpu_args[@]}"
        -m "${memory_mib}M"
        -smp "$smp"
        -serial stdio
        -no-reboot
        -no-shutdown
        -drive "format=raw,file=fat:rw:$esp_dir"
    )
    qemu_args+=("${ovmf_args[@]}")
    qemu_args+=(-display none)
    full_cmd="qemu-system-x86_64 ${qemu_args[*]}"

    set +e
    run_one "$iter_log" "${qemu_args[@]}"
    iter_rc=$?
    set -e
    [[ "$iter_rc" -eq 0 ]] || marker_misses=$((marker_misses + 1))

    cpu_model="$(lscpu 2>/dev/null | sed -n 's/^Model name:[[:space:]]*//p' | head -n 1)"
    {
        echo "timestamp_start=$(date -Iseconds)"
        echo "mode=linux-guest-carrier"
        echo "features=r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor"
        echo "smp=$smp"
        echo "memory_mib=$memory_mib"
        echo "timeout_s=$timeout_s"
        echo "iteration=$i of $repeat_n"
        echo "backend=$backend_label"
        echo "carrier_cpu=${qemu_cpu_args[*]}"
        echo "host=$(uname -a)"
        echo "cpu_model=$cpu_model"
        echo "load_avg=$(uptime 2>/dev/null)"
        echo "command=$full_cmd"
        if [[ "$iter_rc" -eq 0 ]]; then
            echo "iter${i}_terminal_marker=observed"
        else
            echo "iter${i}_terminal_marker=absent"
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } > "$iter_side"

    log "[QEMU] iteration $i terminal_marker=$([[ $iter_rc" -eq 0 ]] && echo observed || echo absent) sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
done

if [[ "$marker_misses" -gt 0 ]]; then overall_status=1; fi
{
    echo "timestamp_end=$(date -Iseconds)"
    echo "marker_misses=$marker_misses"
    echo "exit_status=$overall_status"
} >> "${log_path%.log}$([[ $repeat_n" -eq 1 ]] && echo '' || echo '.r1').cmd.txt" 2>/dev/null || true

log "[QEMU] overall terminal-marker misses=$marker_misses"
exit "$overall_status"
