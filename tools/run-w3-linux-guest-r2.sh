#!/usr/bin/env bash
# W3 lane (w3-linux-guest-r2): the KI-2 re-attempt — the domain-side
# `tools/linux-guest` `/init` form under real VMX (roadmap-41.1 verbatim,
# kernel/logs/r41-k/NOTES.md Intel column). Cloned from
# tools/run-qemu-linux-kvm.sh's --linux-guest-carrier shape with the W2
# runner conventions folded in (tools/run-w2-i3b-kvm.sh): a `--cpu`
# carrier knob recorded verbatim in every cmd.txt sidecar, `--smp`,
# `--repeat`, `--run-root`/`--esp`/`--log` artifact roots, and per-rep
# sidecars carrying backend=nested-VMX-KVM-Intel.
#
# Why the knob exists: W1 parked this leg on finding KV-U-1 — under the
# canonical `-cpu host` carrier the kernel boots ring-0 completely and
# the first ring-3 dispatch never emits (docs/tracku/
# W1_LINUX_GUEST_KVM.md E3/E4). W2's i3b evidence (docs/tracku/
# W2_I3B_KVM_INTEL.md) established that `-cpu Icelake-Server-v5,+invtsc`
# is the closest accommodation that still runs on real vmx silicon here:
# QEMU 6.2 under nested VMX exposes the host's leaf 0x15/0x16 as
# present-but-zeroed, so the named model's QEMU-synthesized leaf table
# routes the kernel to the designed HPET-calibration path. The canonical
# carrier stays runnable via --cpu host for the env-gate record.
#
# Modes:
#   --linux-guest-carrier   (the KI-2 leg; default) — the §3 staging
#                           shape {vmm_smoke.elf, bzImage, initramfs.cpio}
#                           under kernel features
#                           r02b-i1-logical-topology,pci-program,
#                           iommu-program-confirm,hypervisor
#   --hypervisor-probe      the E2 probe (backend/MSR evidence)
#   --userland-kv-smoke     the E3 KV-U-1 litmus (ring-3 dispatch)
#
# Environment precondition (fail-closed probe): /dev/kvm usable AND
# the vendor flag in cpuinfo — otherwise the leg stays
# authored-run-ready-parked and the script exits 3 before building.
# `--vendor auto` (the default) detects svm vs vmx from cpuinfo,
# mirroring tools/run-qemu-linux-kvm.sh; the Intel default cpu model
# applies only on the intel arm, AMD resolves to `-cpu host`.
#
# Payload precondition: target/linux-guest/{bzImage,initramfs.cpio}
# (the Buildroot image from tools/linux-guest/build.sh) must exist.
# LINUX_GUEST_COMMITTED_FALLBACK=1 instead stages the committed
# kernel/payloads/linux pair (Alpine 6.6.14) — a real /init boot, but
# NOT the Buildroot persona: the /init probe gates (pfprobe,
# conprobe, rngprobe, tickprobe) will not run under the Alpine /init.
# Every run records payload_source and the sha256 of the booted
# bzImage/initramfs pair in the .cmd.txt sidecar; a fallback-staged
# pair carries target/linux-guest/.fallback-stamp so a later run that
# reuses it warns loudly instead of passing as the Buildroot persona.
#
# Does not modify permanent target/esp beyond optional CARGO_TARGET_DIR.
# Exit: qemu status on success path; 1 on failures; 2 usage; 3 env
# precondition.
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

build_mode="debug"
memory_mib=512
smp=1
timeout_s=300
probe_timeout_s=120
repeat_n=1
carrier_cpu=""
carrier_cpu_explicit=0
carrier_vendor="auto"
mode="linux-guest-carrier"
log_path=""
esp_dir=""
run_root="${RUN_ROOT:-}"
skip_build=0

# Linux-guest payload provenance, recorded in every .cmd.txt sidecar:
# payload_source is buildroot (the canonical tools/linux-guest/build.sh
# pair in target/linux-guest), committed-fallback-alpine (the
# kernel/payloads/linux pair staged under LINUX_GUEST_COMMITTED_FALLBACK=1),
# or none (non-carrier modes and unresolved payloads). The hashes are
# the sha256 of the bzImage/initramfs pair actually booted.
payload_source="none"
payload_bzimage_sha256=""
payload_initramfs_sha256=""

usage() {
    cat <<'USAGE'
Usage:
  tools/run-w3-linux-guest-r2.sh [options]

Options:
  --linux-guest-carrier   KI-2 carrier leg (default)
  --hypervisor-probe      hypervisor probe leg only
  --userland-kv-smoke     userland ring-3 smoke leg only
  --cpu CPU               QEMU -cpu value (default: vendor-resolved —
                        Icelake-Server-v5,+invtsc on intel, the W2
                        named-model accommodation; host on amd; pass an
                        explicit value to override; recorded in cmd.txt
                        verbatim)
  --vendor auto|intel|amd Host backend (default: auto-detect from
                        cpuinfo svm/vmx); AMD requires --cpu host
                        (explicit or vendor-resolved)
  --smp N                 QEMU -smp N (default: 1)
  --memory MiB            QEMU RAM (default: 512 — the 22.8 MB carrier
                        initramfs over 256 MiB fails the agent-memory
                        untyped alloc, W1 E4)
  --repeat N              Number of boot iterations (default: 1)
  --timeout SECONDS       External timeout per iteration (default: 300)
  --probe-timeout SECONDS Probe leg timeout (default: 120)
  --log PATH              Serial log base path (required unless RUN_ROOT set)
  --esp DIR               Temporary ESP directory (required unless RUN_ROOT set)
  --run-root DIR          Artifact root; defaults log/esp/ovmf under it
  --skip-build            Reuse already-built ESP contents
  --release               Release build
USAGE
}

log() { printf '%s\n' "$*"; }
die() { printf '[ERROR] %s\n' "$*" >&2; exit 1; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        --linux-guest-carrier) mode="linux-guest-carrier"; shift ;;
        --hypervisor-probe) mode="hypervisor-probe"; shift ;;
        --userland-kv-smoke) mode="userland-kv-smoke"; shift ;;
        --cpu) carrier_cpu="${2:?}"; carrier_cpu_explicit=1; shift 2 ;;
        --vendor) carrier_vendor="${2:?}"; shift 2 ;;
        --smp) smp="${2:?}"; shift 2 ;;
        --memory) memory_mib="${2:?}"; shift 2 ;;
        --repeat) repeat_n="${2:?}"; shift 2 ;;
        --timeout) timeout_s="${2:?}"; shift 2 ;;
        --probe-timeout) probe_timeout_s="${2:?}"; shift 2 ;;
        --log) log_path="${2:?}"; shift 2 ;;
        --esp) esp_dir="${2:?}"; shift 2 ;;
        --run-root) run_root="${2:?}"; shift 2 ;;
        --skip-build) skip_build=1; shift ;;
        --release) build_mode="release"; shift ;;
        -h|--help) usage; exit 0 ;;
        *) die "unknown argument: $1" ;;
    esac
done

[[ "$repeat_n" =~ ^[0-9]+$ ]] && [[ "$repeat_n" -ge 1 ]] || die "--repeat must be a positive integer"

export PATH="$PATH:$HOME/.cargo/bin"
command -v cargo >/dev/null || die "cargo not found"
command -v rustc >/dev/null || die "rustc not found"
command -v qemu-system-x86_64 >/dev/null || die "qemu-system-x86_64 not found"
command -v timeout >/dev/null || die "timeout not found"
command -v tar >/dev/null || die "tar not found"
command -v python3 >/dev/null || die "python3 not found"
command -v uname >/dev/null || die "uname not found"
command -v lscpu >/dev/null || die "lscpu not found"
command -v uptime >/dev/null || die "uptime not found"
command -v sha256sum >/dev/null || die "sha256sum not found"

[[ -e /dev/kvm ]] || die "HostKvmUnavailable: /dev/kvm not found"
test -r /dev/kvm -a -w /dev/kvm || die "HostKvmUnavailable: /dev/kvm not accessible"
# Vendor autodetect (mirrors tools/run-qemu-linux-kvm.sh): `svm`
# selects the AMD shape, `vmx` the Intel shape. Without it an AMD
# host died here with "missing vmx" before building anything, even
# though the kernel SVM run arm exists (kernel/src/vm.rs).
if [[ "$carrier_vendor" == "auto" ]]; then
    if grep -qw svm /proc/cpuinfo; then
        carrier_vendor="amd"
    elif grep -qw vmx /proc/cpuinfo; then
        carrier_vendor="intel"
    else
        echo "[ERROR] HostKvmUnavailable: neither svm nor vmx in /proc/cpuinfo flags" >&2
        exit 3
    fi
fi
# Vendor-resolved cpu default (an explicit --cpu always wins).
if [[ "$carrier_cpu_explicit" -eq 0 ]]; then
    case "$carrier_vendor" in
        amd) carrier_cpu="host" ;;
        *) carrier_cpu="Icelake-Server-v5,+invtsc" ;;
    esac
fi
case "$carrier_vendor" in
    intel) carrier_flag=vmx; carrier_backend=nested-VMX-KVM-Intel ;;
    amd)
        [[ "$carrier_cpu" == host ]] || die "AMD carrier requires --cpu host"
        carrier_flag=svm; carrier_backend=nested-SVM-KVM-AMD ;;
    *) die "--vendor must be intel or amd" ;;
esac
grep -qw "$carrier_flag" /proc/cpuinfo || {
    echo "[ERROR] HostKvmUnavailable: host CPU missing $carrier_flag" >&2
    exit 3
}
if [[ "$carrier_vendor" == intel && -r /sys/module/kvm_intel/parameters/nested ]]; then
    kvm_intel_nested="$(cat /sys/module/kvm_intel/parameters/nested)"
    log "[KVM] kvm_intel nested=$kvm_intel_nested"
    case "$kvm_intel_nested" in
        1|Y|y) ;;
        *) log "[KVM][WARN] kvm_intel nested=$kvm_intel_nested — the L1 guest will not see vmx; VMX legs degrade" ;;
    esac
else
    log "[KVM] kvm_intel nested parameter absent — bare-metal posture, nested check n/a"
fi
if [[ "$carrier_vendor" == amd && -r /sys/module/kvm_amd/parameters/nested ]]; then
    log "[KVM] kvm_amd nested=$(cat /sys/module/kvm_amd/parameters/nested)"
fi
log "[KVM] vendor=$carrier_vendor cpu=$carrier_cpu smp=$smp mem=${memory_mib}M mode=$mode"

if [[ -n "$run_root" ]]; then
    mkdir -p "$run_root"/{logs,esp,ovmf,disks}
    [[ -n "$esp_dir" ]] || esp_dir="$run_root/esp"
    [[ -n "$log_path" ]] || log_path="$run_root/logs/w3-linux-guest-r2.log"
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

build_disk() {
    local features="$1"
    local cargo_target="${CARGO_TARGET_DIR:-$project_root/target}"

    log "=================================================="
    log "=       VeridianOS Linux/KVM Disk Builder        ="
    log "=================================================="
    log "[BUILD] CARGO_TARGET_DIR=$cargo_target"
    log "[BUILD] mode=$build_mode features=$features"

    cargo build -p veridian-bootloader --target x86_64-unknown-uefi "${release_args[@]}"

    local kernel_args=(build -p veridian-kernel --target x86_64-unknown-none)
    kernel_args+=("${release_args[@]}")
    if [[ -n "$features" ]]; then
        log "[BUILD] Kernel features: $features"
        kernel_args+=(--features "$features")
    fi
    cargo "${kernel_args[@]}"

    log "[BUILD] Building init (${build_mode})"
    with_rustflags "-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build -p init --target x86_64-unknown-none "${release_args[@]}"

    log "[BUILD] Building registry (${build_mode})"
    with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build -p registry --target x86_64-unknown-none "${release_args[@]}"

    log "[BUILD] Building llm_agent (${build_mode})"
    with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build --bin llm_agent --manifest-path llm_agent/Cargo.toml --target x86_64-unknown-none "${release_args[@]}"

    log "[BUILD] Building vision_agent (${build_mode})"
    with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build --bin vision_agent --manifest-path vision_agent/Cargo.toml --target x86_64-unknown-none "${release_args[@]}"

    log "[BUILD] Generating aligned dummy.safetensors"
    python3 tools/generate_dummy.py

    local target_dir="$cargo_target/x86_64-unknown-none/${build_mode}"
    local uefi_dir="$cargo_target/x86_64-unknown-uefi/${build_mode}"
    cp "${target_dir}/llm_agent" "$project_root/target/llm_agent.elf"
    cp "${target_dir}/registry" "$project_root/target/registry.elf"
    cp "${target_dir}/vision_agent" "$project_root/target/vision_agent.elf"
    (cd "$project_root/target" && tar --format=ustar -cf initramfs.tar registry.elf llm_agent.elf vision_agent.elf dummy.safetensors)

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
    cp "$project_root/target/initramfs.tar" "$esp_dir/EFI/veridian/initramfs.tar"

    log "[IMAGE] Staged ESP at $esp_dir:"
    find "$esp_dir" -type f -printf '        %P (%s bytes)\n' | sort
}

# Classify the payload pair already present in target/linux-guest and
# refresh the provenance globals. A .fallback-stamp written at fallback
# staging time marks the pair as the committed Alpine fallback, not the
# Buildroot persona; a stamp whose hashes no longer match means the pair
# was rebuilt (e.g. via tools/linux-guest/build.sh) over the stamp.
classify_linux_guest_payload() {
    local guest_dir="$1"
    local stamp="$guest_dir/.fallback-stamp"
    payload_bzimage_sha256="$(sha256sum "$guest_dir/bzImage" | awk '{print $1}')"
    payload_initramfs_sha256="$(sha256sum "$guest_dir/initramfs.cpio" | awk '{print $1}')"
    if [[ -f "$stamp" ]]; then
        local stamped_bzimage stamped_initramfs
        stamped_bzimage="$(sed -n 's/^bzImage_sha256=//p' "$stamp" | head -n 1)"
        stamped_initramfs="$(sed -n 's/^initramfs_sha256=//p' "$stamp" | head -n 1)"
        if [[ -n "$stamped_bzimage" && "$stamped_bzimage" == "$payload_bzimage_sha256" && "$stamped_initramfs" == "$payload_initramfs_sha256" ]]; then
            payload_source="committed-fallback-alpine"
            log "[LINUX][WARN] reusing previously staged committed-fallback Alpine payload in $guest_dir (payload_source=committed-fallback-alpine) — NOT the Buildroot 7.1.13 image; the /init probe gates (pfprobe/conprobe/rngprobe/tickprobe) will not run under the Alpine /init; remove $guest_dir and run tools/linux-guest/build.sh for the canonical Buildroot persona"
            printf '[LINUX][WARN] reusing previously staged committed-fallback Alpine payload in %s (payload_source=committed-fallback-alpine) — NOT the Buildroot 7.1.13 image\n' "$guest_dir" >&2
        elif [[ -n "$stamped_bzimage" || -n "$stamped_initramfs" ]]; then
            payload_source="buildroot"
            log "[LINUX][WARN] stale fallback stamp $stamp: payload hashes differ from the stamped committed-fallback pair; classifying as payload_source=buildroot (remove the stamp to silence this warning)"
            printf '[LINUX][WARN] stale fallback stamp %s: payload hashes differ from the stamped committed-fallback pair; classifying as payload_source=buildroot\n' "$stamp" >&2
        else
            payload_source="committed-fallback-alpine"
            log "[LINUX][WARN] reusing payload in $guest_dir marked by fallback stamp $stamp without recorded hashes (payload_source=committed-fallback-alpine) — NOT the Buildroot 7.1.13 image; remove $guest_dir and run tools/linux-guest/build.sh for the canonical Buildroot persona"
            printf '[LINUX][WARN] reusing payload in %s marked by fallback stamp %s without recorded hashes (payload_source=committed-fallback-alpine) — NOT the Buildroot 7.1.13 image\n' "$guest_dir" "$stamp" >&2
        fi
    else
        payload_source="buildroot"
    fi
}

# linux-guest-carrier (KI-2): the r30-k staging shape — the vmm_smoke
# persona ELF plus the authored linux-guest payload pair
# (target/linux-guest/{bzImage,initramfs.cpio}) riding as tar members.
# The kernel builds with the `hypervisor` feature so the VMM surface
# probes the live vendor backend under `-accel kvm`.
build_guest_carrier_disk() {
    local features="$1"
    local vmm_args=()
    if [[ -n "${VMM_SMOKE_FEATURES:-}" ]]; then
        vmm_args=(--features "$VMM_SMOKE_FEATURES")
        log "[BUILD] VMM_SMOKE_FEATURES=$VMM_SMOKE_FEATURES"
    fi
    local cargo_target="${CARGO_TARGET_DIR:-$project_root/target}"
    local guest_dir="$project_root/target/linux-guest"

    if [[ ! -r "$guest_dir/bzImage" || ! -r "$guest_dir/initramfs.cpio" ]]; then
        if [[ "${LINUX_GUEST_COMMITTED_FALLBACK:-0}" == "1" ]]; then
            local committed_dir="$project_root/kernel/payloads/linux"
            [[ -r "$committed_dir/bzImage" && -r "$committed_dir/initramfs.cpio" ]] || \
                die "committed fallback payload missing under $committed_dir"
            mkdir -p "$guest_dir"
            cp "$committed_dir/bzImage" "$guest_dir/bzImage"
            cp "$committed_dir/initramfs.cpio" "$guest_dir/initramfs.cpio"
            payload_source="committed-fallback-alpine"
            payload_bzimage_sha256="$(sha256sum "$guest_dir/bzImage" | awk '{print $1}')"
            payload_initramfs_sha256="$(sha256sum "$guest_dir/initramfs.cpio" | awk '{print $1}')"
            {
                echo "payload_source=$payload_source"
                echo "source_dir=$committed_dir"
                echo "bzImage_sha256=$payload_bzimage_sha256"
                echo "initramfs_sha256=$payload_initramfs_sha256"
                echo "staged_at=$(date -Iseconds)"
            } > "$guest_dir/.fallback-stamp"
            log "[LINUX] LINUX_GUEST_COMMITTED_FALLBACK=1: staged committed Alpine payload (kernel/payloads/linux) into $guest_dir — NOT the Buildroot 7.1.13 image; the /init probe gates (pfprobe/conprobe/rngprobe/tickprobe) will not run under the Alpine /init"
            sha256sum "$guest_dir/bzImage" "$guest_dir/initramfs.cpio"
        else
            die "linux-guest payload missing under $guest_dir — run tools/linux-guest/build.sh first (or set LINUX_GUEST_COMMITTED_FALLBACK=1 to stage the committed kernel/payloads/linux pair)"
        fi
    else
        classify_linux_guest_payload "$guest_dir"
    fi

    log "=================================================="
    log "=   VeridianOS Linux-guest carrier builder (KI-2) ="
    log "=================================================="
    log "[BUILD] CARGO_TARGET_DIR=$cargo_target"
    log "[BUILD] mode=$build_mode features=$features"

    cargo build -p veridian-bootloader --target x86_64-unknown-uefi "${release_args[@]}"

    local kernel_args=(build -p veridian-kernel --target x86_64-unknown-none)
    kernel_args+=("${release_args[@]}")
    if [[ -n "$features" ]]; then
        log "[BUILD] Kernel features: $features"
        kernel_args+=(--features "$features")
    fi
    cargo "${kernel_args[@]}"

    log "[BUILD] Building init (${build_mode})"
    with_rustflags "-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build -p init --target x86_64-unknown-none "${release_args[@]}"

    log "[BUILD] Building vmm_smoke (${build_mode})"
    with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build -p vmm_smoke --target x86_64-unknown-none "${release_args[@]}" "${vmm_args[@]}"

    local target_dir="$cargo_target/x86_64-unknown-none/${build_mode}"
    local uefi_dir="$cargo_target/x86_64-unknown-uefi/${build_mode}"
    cp "${target_dir}/vmm_smoke" "$project_root/target/vmm_smoke.elf"
    cp "$guest_dir/bzImage" "$project_root/target/bzImage"
    cp "$guest_dir/initramfs.cpio" "$project_root/target/initramfs.cpio"
    (cd "$project_root/target" && tar --format=ustar -cf initramfs.tar vmm_smoke.elf bzImage initramfs.cpio)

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
    cp "$project_root/target/initramfs.tar" "$esp_dir/EFI/veridian/initramfs.tar"

    log "[IMAGE] Staged ESP at $esp_dir:"
    find "$esp_dir" -type f -printf '        %P (%s bytes)\n' | sort
}

find_ovmf_args() {
    local ovmf_vars_runtime
    if [[ -n "$run_root" ]]; then
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-w3lgr2.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-w3lgr2.XXXXXX.fd)"
    fi

    local code="" vars=""
    for candidate in /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd; do
        [[ -r "$candidate" ]] && code="$candidate" && break
    done
    for candidate in /usr/share/OVMF/OVMF_VARS_4M.fd /usr/share/OVMF/OVMF_VARS.fd; do
        [[ -r "$candidate" ]] && vars="$candidate" && break
    done
    if [[ -n "$code" && -n "$vars" ]]; then
        # W1 finding verbatim: reusing a mutated OVMF_VARS across
        # differing machine types drops OVMF to the UEFI shell — every
        # rep copies fresh VARS.
        cp "$vars" "$ovmf_vars_runtime"
        ovmf_args=(-drive "if=pflash,format=raw,readonly=on,file=$code" -drive "if=pflash,format=raw,file=$ovmf_vars_runtime")
        return
    fi
    for candidate in /usr/share/ovmf/OVMF.fd /usr/share/qemu/OVMF.fd "$project_root/target/ovmf/OVMF.fd"; do
        [[ -r "$candidate" ]] && ovmf_args=(-bios "$candidate") && return
    done
    die "OVMF firmware not found; install ovmf"
}

# Per-iteration runner: streams serial to the rep log; stops early on the
# mode's terminal marker, else runs the full timeout window. Exit-status
# and the timeout/terminal-marker facts land in the rep's cmd.txt.
run_one() {
    local iter_log="$1"
    shift
    local saw_marker=0
    local marker=""
    case "$mode" in
        hypervisor-probe) marker="[HYP] probe complete:" ;;
        userland-kv-smoke) marker="[LLM][KV] static kv cache smoke passed" ;;
        linux-guest-carrier) marker="[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT" ;;
    esac
    local budget="$timeout_s"
    [[ "$mode" == "hypervisor-probe" ]] && budget="$probe_timeout_s"
    local deadline=$((SECONDS + budget))
    iteration_started=$(date -Iseconds)

    : > "$iter_log"
    set +e
    coproc QEMU_W3 { exec qemu-system-x86_64 "$@" 2>&1; }
    local qemu_pid=$QEMU_W3_PID
    while true; do
        # A continuously readable serial stream still owes the wall bound.
        if [[ "$SECONDS" -ge "$deadline" ]]; then
            kill "$qemu_pid" 2>/dev/null
            break
        fi
        local line=""
        if IFS= read -r -t 1 line <&"${QEMU_W3[0]}"; then
            printf '%s\n' "$line" >> "$iter_log"
            if [[ -n "$marker" && "$line" == *"$marker"* ]]; then
                saw_marker=1
                sleep 1
                kill "$qemu_pid" 2>/dev/null
                break
            fi
        else
            if ! kill -0 "$qemu_pid" 2>/dev/null; then
                break
            fi
            if [[ "$SECONDS" -ge "$deadline" ]]; then
                kill "$qemu_pid" 2>/dev/null
                break
            fi
        fi
    done
    wait "$qemu_pid" 2>/dev/null
    local status=$?
    # A killed QEMU reports 143/137; the marker + the serial are the
    # evidence — record both, return the marker verdict.
    if [[ "$saw_marker" -eq 1 ]]; then
        return 0
    fi
    return 1
}

kernel_features=""
case "$mode" in
    userland-kv-smoke)
        kernel_features=""
        ;;
    hypervisor-probe)
        kernel_features="hypervisor"
        ;;
    linux-guest-carrier)
        # The authored carrier triple verbatim (W1): topology publishes
        # the inventory (VM_HOSTING authority record, ns=2 id=0) the
        # vmm_smoke spec's DDENV request resolves against; `hypervisor`
        # is the vendor-neutral both-backend probe.
        kernel_features="r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor"
        ;;
esac

if [[ -n "${KERNEL_EXTRA_FEATURES:-}" ]]; then
    kernel_features="${kernel_features:+$kernel_features,}$KERNEL_EXTRA_FEATURES"
fi

if [[ "$skip_build" -eq 0 ]]; then
    if [[ "$mode" == "linux-guest-carrier" ]]; then
        build_guest_carrier_disk "$kernel_features"
    else
        build_disk "$kernel_features"
    fi
else
    [[ -f "$esp_dir/EFI/veridian/kernel.bin" ]] || die "skip-build but missing $esp_dir/EFI/veridian/kernel.bin"
    if [[ "$mode" == "linux-guest-carrier" && -r "$project_root/target/linux-guest/bzImage" && -r "$project_root/target/linux-guest/initramfs.cpio" ]]; then
        classify_linux_guest_payload "$project_root/target/linux-guest"
    fi
fi

ovmf_args=()
find_ovmf_args

# The carrier value is taken verbatim from --cpu and recorded in cmd.txt.
qemu_args=(
    -accel kvm
    -cpu "$carrier_cpu"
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
log "[QEMU] Command: $full_cmd"
log "[QEMU] log=$log_path timeout=${timeout_s}s features=$kernel_features smp=$smp cpu=$carrier_cpu repeat=$repeat_n"

overall_status=0
marker_misses=0
for ((i = 1; i <= repeat_n; i++)); do
    if [[ "$repeat_n" -eq 1 ]]; then
        iter_log="$log_path"
    else
        iter_log="${log_path%.log}.r${i}.log"
    fi
    iter_side="${iter_log%.log}.cmd.txt"
    log "[QEMU] iteration $i/$repeat_n log=$iter_log"

    # Fresh OVMF VARS per rep (W1: stale VARS falls to the UEFI shell).
    find_ovmf_args

    if run_one "$iter_log" "${qemu_args[@]}"; then iter_rc=0; else iter_rc=1; fi
    set -e
    [[ "$iter_rc" -eq 0 ]] || marker_misses=$((marker_misses + 1))

    cpu_model="$(lscpu 2>/dev/null | sed -n 's/^Model name:[[:space:]]*//p' | head -n 1)"
    {
        echo "timestamp_start=$iteration_started"
        echo "mode=$mode"
        echo "features=$kernel_features"
        echo "smp=$smp"
        echo "memory_mib=$memory_mib"
        echo "timeout_s=$timeout_s"
        echo "iteration=$i of $repeat_n"
        echo "backend=$carrier_backend"
        echo "carrier_cpu=$carrier_cpu"
        echo "payload_source=$payload_source"
        echo "bzImage_sha256=$payload_bzimage_sha256"
        echo "initramfs_sha256=$payload_initramfs_sha256"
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

    log "[QEMU] iteration $i terminal_marker=$([[ $iter_rc -eq 0 ]] && echo observed || echo absent) sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
done

if [[ "$marker_misses" -gt 0 ]]; then
    overall_status=1
fi
{
    echo "timestamp_end=$(date -Iseconds)"
    echo "marker_misses=$marker_misses"
    echo "exit_status=$overall_status"
} >> "${log_path%.log}$([[ $repeat_n -eq 1 ]] && echo '' || echo '.r1').cmd.txt" 2>/dev/null || true

log "[QEMU] overall terminal-marker misses=$marker_misses"
exit "$overall_status"
