#!/usr/bin/env bash
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

build_mode="debug"
memory_mib=256
mode=""
vendor="auto"
probe_timeout_s=75
run_timeout_s=0
accel_backend="kvm"

usage() {
    cat <<'USAGE'
Usage:
  tools/run-qemu-linux-kvm.sh --hypervisor-probe
<<<<<<< HEAD
  tools/run-qemu-linux-kvm.sh --userland-kv-smoke
  tools/run-qemu-linux-kvm.sh --linux-guest-carrier
=======
  tools/run-qemu-linux-kvm.sh --hypervisor-smoke
  tools/run-qemu-linux-kvm.sh --userland-kv-smoke [--accel kvm|tcg]
>>>>>>> origin/solo-integration

Options:
  --memory MiB                  QEMU RAM in MiB (default: 256)
  --release                     Build release artifacts
  --probe-timeout SECONDS       Probe timeout (default: 75)
  --run-timeout SECONDS         Stop final QEMU run after timeout; 0 means no timeout
<<<<<<< HEAD
  --vendor auto|amd|intel       Host virtualization vendor (default: auto-detect
                              from /proc/cpuinfo flags; intel uses the K-Intel
                              launch shape `-cpu host` per kernel/logs/r41-k)
=======
  --accel BACKEND               QEMU backend (default: kvm; tcg only for userland KV smoke)
  --disable-multiprocess        Build init without default multiprocess feature
  --enable-multiprocess         Explicitly enable init experimental-multiprocess feature
>>>>>>> origin/solo-integration
USAGE
}

log() {
    printf '%s\n' "$*"
}

die() {
    printf '[ERROR] %s\n' "$*" >&2
    exit 1
}

require_cmd() {
    command -v "$1" >/dev/null 2>&1 || die "$1 not found"
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --hypervisor-probe)
            [[ -z "$mode" ]] || die "choose only one mode"
            mode="hypervisor-probe"
            shift
            ;;
        --userland-kv-smoke)
            [[ -z "$mode" ]] || die "choose only one mode"
            mode="userland-kv-smoke"
            shift
            ;;
        --linux-guest-carrier)
            [[ -z "$mode" ]] || die "choose only one mode"
            mode="linux-guest-carrier"
            shift
            ;;
        --memory)
            memory_mib="${2:?missing MiB}"
            shift 2
            ;;
        --release)
            build_mode="release"
            shift
            ;;
        --probe-timeout)
            probe_timeout_s="${2:?missing seconds}"
            shift 2
            ;;
        --run-timeout)
            run_timeout_s="${2:?missing seconds}"
            shift 2
            ;;
<<<<<<< HEAD
        --vendor)
            vendor="${2:?missing vendor}"
            case "$vendor" in
                auto|amd|intel) ;;
                *) die "unknown vendor: $vendor (want auto|amd|intel)" ;;
            esac
            shift 2
=======
        --accel)
            accel_backend="${2:?missing backend}"
            shift 2
            ;;
        --disable-multiprocess)
            disable_multiprocess=1
            shift
            ;;
        --enable-multiprocess)
            enable_multiprocess=1
            shift
>>>>>>> origin/solo-integration
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            die "unknown argument: $1"
            ;;
    esac
done

[[ -n "$mode" ]] || die "missing mode"
<<<<<<< HEAD
=======
[[ "$linux_guest_debug" -eq 0 || "$mode" == "linux-guest-smoke" ]] || die "--linux-guest-debug requires --linux-guest-smoke"
[[ "$disable_multiprocess" -eq 0 || "$enable_multiprocess" -eq 0 ]] || die "use either --disable-multiprocess or --enable-multiprocess"
[[ "$accel_backend" == "kvm" || "$accel_backend" == "tcg" ]] || die "unsupported QEMU accelerator: $accel_backend (expected kvm or tcg)"
[[ "$accel_backend" == "kvm" || "$mode" == "userland-kv-smoke" ]] || die "--accel tcg is only supported for --userland-kv-smoke"
if [[ "$mode" == "userland-kv-smoke" ]]; then
    require_cmd git
    git rev-parse --verify HEAD >/dev/null 2>&1 || die "userland KV smoke evidence requires a Git checkout with a commit"
fi
>>>>>>> origin/solo-integration

export PATH="$PATH:$HOME/.cargo/bin"
require_cmd cargo
require_cmd rustc
require_cmd tar
require_cmd python3
require_cmd timeout
require_cmd grep
require_cmd sort
require_cmd realpath

if ! command -v qemu-system-x86_64 >/dev/null 2>&1; then
    die "qemu-system-x86_64 not found; run .hoplite/setup.sh to install the pinned Ubuntu Noble QEMU/OVMF versions"
fi

if [[ "$accel_backend" == "kvm" ]]; then
    [[ -e /dev/kvm ]] || die "HostKvmUnavailable: /dev/kvm was not found"

<<<<<<< HEAD
cpu_flags="$(grep -m1 '^flags' /proc/cpuinfo || true)"

# K-Intel launch (r41-k KI-2): vendor autodetect from the host flags —
# `vmx` selects the Intel shape (`-cpu host`, no +svm), `svm` keeps the
# authored AMD shape verbatim. On Intel the nested-VMX carrier gate
# requires kvm_intel's nested parameter to read 1 or Y when present
# (a bare-metal Intel host exposes vmx natively and needs no nested
# bit — the check applies to the nested carrier only).
if [[ "$vendor" == "auto" ]]; then
    if grep -qw svm <<<"$cpu_flags"; then
        vendor=amd
    elif grep -qw vmx <<<"$cpu_flags"; then
        vendor=intel
    else
        die "HostCpuVirtUnavailable: neither svm nor vmx in /proc/cpuinfo flags"
    fi
fi

qemu_cpu_args=()
case "$vendor" in
    amd)
        for flag in svm npt nrip_save; do
            grep -qw "$flag" <<<"$cpu_flags" || die "Missing host CPU flag: $flag"
        done
        qemu_cpu_args=(-cpu "host,+nx,+xsave,+svm,+npt,+nrip-save")
        ;;
    intel)
        grep -qw vmx <<<"$cpu_flags" || die "Missing host CPU flag: vmx"
        qemu_cpu_args=(-cpu host)
        ;;
esac

log "[KVM] /dev/kvm present: true"
log "[KVM] vendor=$vendor"
if [[ -r /proc/modules ]]; then
    log "[KVM] modules:"
    grep -E '^kvm|^kvm_amd|^kvm_intel' /proc/modules || true
fi
if [[ "$vendor" == "amd" && -r /sys/module/kvm_amd/parameters/nested ]]; then
    log "[KVM] kvm_amd nested=$(cat /sys/module/kvm_amd/parameters/nested)"
fi
if [[ "$vendor" == "intel" ]]; then
    if [[ -r /sys/module/kvm_intel/parameters/nested ]]; then
        kvm_intel_nested="$(cat /sys/module/kvm_intel/parameters/nested)"
        log "[KVM] kvm_intel nested=$kvm_intel_nested"
        case "$kvm_intel_nested" in
            1|Y|y) ;;
            *) log "[KVM][WARN] kvm_intel nested=$kvm_intel_nested — the L1 guest will not see vmx; VMX legs degrade" ;;
        esac
    else
        log "[KVM] kvm_intel nested parameter absent — bare-metal posture, nested check n/a"
    fi
fi
log "[KVM] cpu flags:"
if [[ "$vendor" == "amd" ]]; then
    grep -oE 'svm|npt|nrip_save' /proc/cpuinfo | sort -u
else
    grep -oE 'vmx|ept|vpid|unrestricted_guest' /proc/cpuinfo | sort -u
fi
=======
    cpu_flags="$(grep -m1 '^flags' /proc/cpuinfo || true)"
    for flag in svm npt nrip_save; do
        grep -qw "$flag" <<<"$cpu_flags" || die "Missing host CPU flag: $flag"
    done

    log "[KVM] /dev/kvm present: true"
    if [[ -r /proc/modules ]]; then
        log "[KVM] modules:"
        grep -E '^kvm|^kvm_amd' /proc/modules || true
    fi
    if [[ -r /sys/module/kvm_amd/parameters/nested ]]; then
        log "[KVM] kvm_amd nested=$(cat /sys/module/kvm_amd/parameters/nested)"
    fi
    log "[KVM] cpu flags:"
    grep -oE 'svm|npt|nrip_save' /proc/cpuinfo | sort -u
fi
>>>>>>> origin/solo-integration

release_args=()
if [[ "$build_mode" == "release" ]]; then
    release_args+=(--release)
fi

join_features() {
    local old_ifs="$IFS"
    IFS=,
    printf '%s' "$*"
    IFS="$old_ifs"
}

with_rustflags() {
    local flags="$1"
    shift
    local had_rustflags=0
    local old_rustflags=""
    if [[ -v RUSTFLAGS ]]; then
        had_rustflags=1
        old_rustflags="$RUSTFLAGS"
    fi
    export RUSTFLAGS="$flags"
    set +e
    "$@"
    local status=$?
    set -e
    if [[ "$had_rustflags" -eq 1 ]]; then
        export RUSTFLAGS="$old_rustflags"
    else
        unset RUSTFLAGS
    fi
    return "$status"
}

build_disk() {
    local kernel_features="$1"

    log "=================================================="
    log "=       VeridianOS Linux/KVM Disk Builder        ="
    log "=================================================="

    log "[BUILD] Building bootloader (${build_mode})"
    cargo build -p veridian-bootloader --target x86_64-unknown-uefi "${release_args[@]}"

    log "[BUILD] Building kernel (${build_mode})"
    local kernel_args=(build -p veridian-kernel --target x86_64-unknown-none)
    kernel_args+=("${release_args[@]}")
    if [[ -n "$kernel_features" ]]; then
        log "[BUILD] Kernel features: $kernel_features"
        kernel_args+=(--features "$kernel_features")
    fi
    cargo "${kernel_args[@]}"

    log "[BUILD] Building init (${build_mode})"
    # wave-a-c5: the experimental-multiprocess flag folded into the
    # bootcheck domain (unconditional leg) — init builds featureless.
    local init_args=(build -p init --target x86_64-unknown-none)
    init_args+=("${release_args[@]}")
    with_rustflags "-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" cargo "${init_args[@]}"

    log "[BUILD] Building registry (${build_mode})"
    with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" cargo build -p registry --target x86_64-unknown-none "${release_args[@]}"

    log "[BUILD] Building llm_agent (${build_mode})"
    with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" cargo build --bin llm_agent --manifest-path llm_agent/Cargo.toml --target x86_64-unknown-none "${release_args[@]}"

    log "[BUILD] Building vision_agent (${build_mode})"
    with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" cargo build --bin vision_agent --manifest-path vision_agent/Cargo.toml --target x86_64-unknown-none "${release_args[@]}"

    log "[BUILD] Generating aligned dummy.safetensors"
    python3 tools/generate_dummy.py

    local target_dir="target/x86_64-unknown-none/${build_mode}"
    cp "${target_dir}/llm_agent" target/llm_agent.elf
    cp "${target_dir}/registry" target/registry.elf
    cp "${target_dir}/vision_agent" target/vision_agent.elf
    (cd target && tar --format=ustar -cf initramfs.tar registry.elf llm_agent.elf vision_agent.elf dummy.safetensors)

    local kernel_elf="${target_dir}/veridian-kernel"
    local kernel_bin="${target_dir}/veridian-kernel.bin"
    local sysroot objcopy
    sysroot="$(rustc --print sysroot)"
    objcopy="$(find "$sysroot/lib/rustlib" -type f -name 'llvm-objcopy*' | head -n 1)"
    [[ -n "$objcopy" ]] || die "llvm-objcopy not found; run: rustup component add llvm-tools-preview"
    "$objcopy" -O binary "$kernel_elf" "$kernel_bin"

    local esp_dir="target/esp"
    mkdir -p "$esp_dir/EFI/BOOT" "$esp_dir/EFI/veridian"
    cp "target/x86_64-unknown-uefi/${build_mode}/veridian-bootloader.efi" "$esp_dir/EFI/BOOT/BOOTX64.EFI"
    cp "$kernel_bin" "$esp_dir/EFI/veridian/kernel.bin"
    cp "${target_dir}/init" "$esp_dir/EFI/veridian/init.elf"
    cp target/initramfs.tar "$esp_dir/EFI/veridian/initramfs.tar"

    log "[IMAGE] Staged files:"
    find "$esp_dir" -type f -printf '        %P (%s bytes)\n' | sort
}

# linux-guest-carrier (KI-2): the r30-k staging shape — the vmm_smoke
# persona ELF plus the authored linux-guest payload pair
# (target/linux-guest/{bzImage,initramfs.cpio}) riding as tar members.
# The kernel builds with the `hypervisor` feature so the VMM surface
# probes the live vendor backend under `-accel kvm`.
build_guest_carrier_disk() {
    local kernel_features="$1"
    local guest_dir="target/linux-guest"

    [[ -r "$guest_dir/bzImage" && -r "$guest_dir/initramfs.cpio" ]] || \
        die "linux-guest payload missing under $guest_dir — run tools/linux-guest/build.sh first"

    log "=================================================="
    log "=   VeridianOS Linux-guest carrier builder (KI-2) ="
    log "=================================================="

    log "[BUILD] Building bootloader (${build_mode})"
    cargo build -p veridian-bootloader --target x86_64-unknown-uefi "${release_args[@]}"

    log "[BUILD] Building kernel (${build_mode})"
    local kernel_args=(build -p veridian-kernel --target x86_64-unknown-none)
    kernel_args+=("${release_args[@]}")
    if [[ -n "$kernel_features" ]]; then
        log "[BUILD] Kernel features: $kernel_features"
        kernel_args+=(--features "$kernel_features")
    fi
    cargo "${kernel_args[@]}"

    log "[BUILD] Building init (${build_mode})"
    local init_args=(build -p init --target x86_64-unknown-none)
    init_args+=("${release_args[@]}")
    with_rustflags "-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" cargo "${init_args[@]}"

    log "[BUILD] Building vmm_smoke (${build_mode})"
    with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" cargo build -p vmm_smoke --target x86_64-unknown-none "${release_args[@]}"

    local target_dir="target/x86_64-unknown-none/${build_mode}"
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

    local esp_dir="target/esp"
    mkdir -p "$esp_dir/EFI/BOOT" "$esp_dir/EFI/veridian"
    cp "target/x86_64-unknown-uefi/${build_mode}/veridian-bootloader.efi" "$esp_dir/EFI/BOOT/BOOTX64.EFI"
    cp "$kernel_bin" "$esp_dir/EFI/veridian/kernel.bin"
    cp "${target_dir}/init" "$esp_dir/EFI/veridian/init.elf"
    cp target/initramfs.tar "$esp_dir/EFI/veridian/initramfs.tar"

    log "[IMAGE] Staged files:"
    find "$esp_dir" -type f -printf '        %P (%s bytes)\n' | sort
}

find_ovmf_args() {
    local ovmf_vars_runtime="target/ovmf/OVMF_VARS-linux-kvm.fd"
    mkdir -p target/ovmf

    local code=""
    local vars=""
    for candidate in /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd; do
        if [[ -r "$candidate" ]]; then
            code="$candidate"
            break
        fi
    done
    for candidate in /usr/share/OVMF/OVMF_VARS_4M.fd /usr/share/OVMF/OVMF_VARS.fd; do
        if [[ -r "$candidate" ]]; then
            vars="$candidate"
            break
        fi
    done
    if [[ -n "$code" && -n "$vars" ]]; then
        cp "$vars" "$ovmf_vars_runtime"
        ovmf_args=(-drive "if=pflash,format=raw,readonly=on,file=$code" -drive "if=pflash,format=raw,file=$ovmf_vars_runtime")
        return
    fi

    for candidate in /usr/share/ovmf/OVMF.fd /usr/share/qemu/OVMF.fd target/ovmf/OVMF.fd; do
        if [[ -r "$candidate" ]]; then
            ovmf_args=(-bios "$candidate")
            return
        fi
    done

    die "OVMF firmware not found; run .hoplite/setup.sh to install the pinned Ubuntu Noble QEMU/OVMF versions"
}

run_qemu_until_probe_complete() {
    local log_path="$1"
    local timeout_s="$2"
    shift 2
    local qemu_args=("$@")
    local saw_probe=0
    local deadline=$((SECONDS + timeout_s))

    log "[QEMU] Command: qemu-system-x86_64 ${qemu_args[*]}"
    mkdir -p "$(dirname "$log_path")"
    : > "$log_path"

    set +e
    coproc QEMU_PROBE { qemu-system-x86_64 "${qemu_args[@]}" 2>&1; }
    local qemu_pid=$QEMU_PROBE_PID
    while true; do
        local line=""
        if IFS= read -r -t 1 line <&"${QEMU_PROBE[0]}"; then
            printf '%s\n' "$line" | tee -a "$log_path"
            if [[ "$line" == *"[HYP] probe complete:"* ]]; then
                saw_probe=1
                kill "$qemu_pid" 2>/dev/null
                break
            fi
        else
            if ! kill -0 "$qemu_pid" 2>/dev/null; then
                break
            fi
            if [[ "$timeout_s" -gt 0 && "$SECONDS" -ge "$deadline" ]]; then
                kill "$qemu_pid" 2>/dev/null
                break
            fi
        fi
    done
    wait "$qemu_pid" 2>/dev/null
    set -e

    [[ "$saw_probe" -eq 1 ]]
}

<<<<<<< HEAD
run_qemu_until_vmm_smoke_complete() {
    local log_path="$1"
    local timeout_s="$2"
    shift 2
    local qemu_args=("$@")
    local saw_exit=0
    local deadline=$((SECONDS + timeout_s))

    log "[QEMU] Command: qemu-system-x86_64 ${qemu_args[*]}"
    mkdir -p "$(dirname "$log_path")"
    : > "$log_path"

    set +e
    coproc QEMU_VMM { qemu-system-x86_64 "${qemu_args[@]}" 2>&1; }
    local qemu_pid=$QEMU_VMM_PID
    while true; do
        local line=""
        if IFS= read -r -t 1 line <&"${QEMU_VMM[0]}"; then
            printf '%s\n' "$line" | tee -a "$log_path"
            if [[ "$line" == *"[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"* ]]; then
                saw_exit=1
                sleep 1
                kill "$qemu_pid" 2>/dev/null
                break
            fi
        else
            if ! kill -0 "$qemu_pid" 2>/dev/null; then
                break
            fi
            if [[ "$timeout_s" -gt 0 && "$SECONDS" -ge "$deadline" ]]; then
                kill "$qemu_pid" 2>/dev/null
                break
            fi
        fi
    done
    wait "$qemu_pid" 2>/dev/null
    set -e

    [[ "$saw_exit" -eq 1 ]]
=======
kv_smoke_qemu_pid=""
kv_smoke_qemu_output_fd=""

cleanup_kv_smoke_qemu() {
    if [[ -n "$kv_smoke_qemu_pid" ]]; then
        kill "$kv_smoke_qemu_pid" 2>/dev/null || true
        wait "$kv_smoke_qemu_pid" 2>/dev/null || true
        kv_smoke_qemu_pid=""
    fi
    if [[ -n "$kv_smoke_qemu_output_fd" ]]; then
        exec {kv_smoke_qemu_output_fd}<&-
        kv_smoke_qemu_output_fd=""
    fi
>>>>>>> origin/solo-integration
}

run_qemu_until_kv_smoke_complete() {
    local log_path="$1"
    local timeout_s="$2"
    shift 2
    local qemu_args=("$@")
    local saw_smoke=0
    local deadline=$((SECONDS + timeout_s))

    local qemu_bin
    qemu_bin="$(command -v qemu-system-x86_64)"
    local qemu_command
    printf -v qemu_command '%q ' "$qemu_bin" "${qemu_args[@]}"
    qemu_command="${qemu_command% }"
    local revision
    revision="$(git rev-parse HEAD)" || die "cannot record repository SHA for QEMU evidence"
    local source_status source_dirty
    source_status="$(git status --porcelain --untracked-files=all)" || die "cannot record source state for QEMU evidence"
    source_dirty=false
    [[ -z "$source_status" ]] || source_dirty=true
    log "[EVIDENCE] sha=$revision"
    log "[EVIDENCE] source_dirty=$source_dirty"
    log "[EVIDENCE] backend=$accel_backend"
    log "[EVIDENCE] mode=$mode profile=$build_mode"
    log "[EVIDENCE] qemu_command=$qemu_command"
    mkdir -p "$(dirname "$log_path")"
    {
        printf '[EVIDENCE] sha=%s\n' "$revision"
        printf '[EVIDENCE] source_dirty=%s\n' "$source_dirty"
        printf '[EVIDENCE] backend=%s\n' "$accel_backend"
        printf '[EVIDENCE] mode=%s profile=%s\n' "$mode" "$build_mode"
        printf '[EVIDENCE] qemu_command=%s\n' "$qemu_command"
    } > "$log_path"

    set +e
    trap cleanup_kv_smoke_qemu EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM
    exec {kv_smoke_qemu_output_fd}< <(exec "$qemu_bin" "${qemu_args[@]}" 2>&1)
    kv_smoke_qemu_pid=$!
    while true; do
        if [[ "$timeout_s" -gt 0 && "$SECONDS" -ge "$deadline" ]]; then
            cleanup_kv_smoke_qemu
            break
        fi
        local line=""
        if IFS= read -r -t 1 line <&"$kv_smoke_qemu_output_fd"; then
            printf '%s\n' "$line" | tee -a "$log_path"
            if [[ "$line" == *"[LLM][KV] static kv cache smoke passed"* ]]; then
                saw_smoke=1
                # Wait a bit to flush logs then kill
                sleep 1
                cleanup_kv_smoke_qemu
                break
            fi
        else
            if ! kill -0 "$kv_smoke_qemu_pid" 2>/dev/null; then
                break
            fi
        fi
    done
    cleanup_kv_smoke_qemu
    trap - EXIT INT TERM
    set -e

    local verdict="FAIL"
    [[ "$saw_smoke" -eq 0 ]] || verdict="PASS"
    printf '[EVIDENCE] marker_verdict=%s\n' "$verdict" | tee -a "$log_path"
    [[ "$saw_smoke" -eq 1 ]]
}

make_qemu_args() {
    local log_path="$1"
    find_ovmf_args
    local cpu_model="host,+nx,+xsave,+svm,+npt,+nrip-save"
    if [[ "$accel_backend" == "tcg" ]]; then
        cpu_model="max"
    fi
    qemu_args=(
        -m "${memory_mib}M"
        -serial stdio
        -no-reboot
        -no-shutdown
        "${ovmf_args[@]}"
        -drive "format=raw,file=fat:rw:${project_root}/target/esp"
        -display none
<<<<<<< HEAD
        -accel kvm
        "${qemu_cpu_args[@]}"
=======
        -accel "$accel_backend"
        -cpu "$cpu_model"
>>>>>>> origin/solo-integration
        -smp 4
        -D "$log_path.qemu"
        -d int,cpu_reset
    )
}

kernel_features=()
case "$mode" in
    userland-kv-smoke)
        # Normal boot without hypervisor features
        ;;
    hypervisor-probe)
        kernel_features+=(hypervisor)
        ;;
    linux-guest-carrier)
        # K-Intel column of the authored TCG carrier triple
        # (run-r30-*/r38-2): topology publishes the authored inventory
        # (VM_HOSTING authority record, ns=2 id=0) the vmm_smoke
        # spec's DDENV request resolves against; `hypervisor` is the
        # vendor-neutral both-backend probe (VMX on Intel silicon).
        kernel_features+=(r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor)
        ;;
esac

features_csv="$(join_features "${kernel_features[@]}")"

if [[ "$mode" == "linux-guest-carrier" ]]; then
    build_guest_carrier_disk "$features_csv"
else
    build_disk "$features_csv"
fi
<<<<<<< HEAD
final_log="target/phase11_7i-${mode}-linux-kvm.log"
=======

build_disk "$features_csv"
final_log="target/phase11_7i-${mode}-linux-${accel_backend}.log"
>>>>>>> origin/solo-integration
make_qemu_args "$final_log"
if [[ "$mode" == "hypervisor-probe" ]]; then
    run_qemu_until_probe_complete "$final_log" "$probe_timeout_s" "${qemu_args[@]}" || die "probe did not reach [HYP] probe complete"
elif [[ "$mode" == "userland-kv-smoke" ]]; then
    run_qemu_until_kv_smoke_complete "$final_log" "$run_timeout_s" "${qemu_args[@]}" || die "userland kv smoke did not complete"
elif [[ "$mode" == "linux-guest-carrier" ]]; then
    carrier_timeout="$run_timeout_s"
    [[ "$carrier_timeout" -gt 0 ]] || carrier_timeout=300
    run_qemu_until_vmm_smoke_complete "$final_log" "$carrier_timeout" "${qemu_args[@]}" || die "vmm_smoke carrier did not reach its exit marker"
fi
