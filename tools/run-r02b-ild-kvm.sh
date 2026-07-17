#!/usr/bin/env bash
# R0.2B-ILD historical profile QEMU/KVM runner (exact feature sets, no I.3A/F).
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

build_mode="debug"
memory_mib=256
smp=4
timeout_s=90
profile="i2"
kernel_features=""
log_path=""
esp_dir=""
run_root="${RUN_ROOT:-}"
skip_build=0
display_none=1

usage() {
    cat <<'USAGE'
Usage:
  tools/run-r02b-ild-kvm.sh --profile i2|i1|a1 [options]

Options:
  --profile PROFILE     i2 | i1 | a1 (exact historical feature)
  --smp N               QEMU -smp N (default: 4)
  --timeout SECONDS     External timeout (default: 90)
  --memory MiB          QEMU RAM (default: 256)
  --log PATH            Serial log path
  --esp DIR             Temporary ESP directory
  --run-root DIR        Artifact root
  --skip-build          Reuse ESP
  --release             Release build
  --show-display        Show display
USAGE
}

log() { printf '%s\n' "$*"; }
die() { printf '[ERROR] %s\n' "$*" >&2; exit 1; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        --profile) profile="${2:?}"; shift 2 ;;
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

case "$profile" in
    i2) kernel_features="r02b-i2-bootstrap-slot" ;;
    i1) kernel_features="r02b-i1-logical-topology" ;;
    a1) kernel_features="r02a1-topology-reconcile" ;;
    *) die "invalid profile: $profile" ;;
esac

export PATH="$PATH:$HOME/.cargo/bin"
command -v cargo >/dev/null || die "cargo not found"
command -v qemu-system-x86_64 >/dev/null || die "qemu-system-x86_64 not found"
command -v timeout >/dev/null || die "timeout not found"
command -v tar >/dev/null || die "tar not found"
command -v python3 >/dev/null || die "python3 not found"

[[ -e /dev/kvm ]] || die "HostKvmUnavailable: /dev/kvm not found"
test -r /dev/kvm -a -w /dev/kvm || die "HostKvmUnavailable: /dev/kvm not accessible"

if [[ -n "$run_root" ]]; then
    mkdir -p "$run_root"/{logs,esp,ovmf,disks}
    [[ -n "$esp_dir" ]] || esp_dir="$run_root/esp"
    [[ -n "$log_path" ]] || log_path="$run_root/logs/r02b-ild-${profile}-smp${smp}.log"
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
    log "=  VeridianOS R0.2B-ILD KVM Disk Builder         ="
    log "=================================================="
    log "[BUILD] CARGO_TARGET_DIR=$cargo_target"
    log "[BUILD] mode=$build_mode features=$features profile=$profile"

    cargo build -p veridian-bootloader --target x86_64-unknown-uefi "${release_args[@]}"

    local kernel_args=(build -p veridian-kernel --target x86_64-unknown-none)
    kernel_args+=("${release_args[@]}")
    if [[ -n "$features" ]]; then
        kernel_args+=(--features "$features")
    fi
    cargo "${kernel_args[@]}"

    with_rustflags "-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build -p init --target x86_64-unknown-none "${release_args[@]}"

    with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build -p registry --target x86_64-unknown-none "${release_args[@]}"

    with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build --bin llm_agent --manifest-path llm_agent/Cargo.toml --target x86_64-unknown-none "${release_args[@]}"

    with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build --bin vision_agent --manifest-path vision_agent/Cargo.toml --target x86_64-unknown-none "${release_args[@]}"

    python3 tools/generate_dummy.py

    local target_dir="$cargo_target/x86_64-unknown-none/${build_mode}"
    local uefi_dir="$cargo_target/x86_64-unknown-uefi/${build_mode}"
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-r02b-ild-stage.XXXXXX)"
    else
        mkdir -p "$stage"
    fi

    cp "${target_dir}/llm_agent" "$stage/llm_agent.elf"
    cp "${target_dir}/registry" "$stage/registry.elf"
    cp "${target_dir}/vision_agent" "$stage/vision_agent.elf"
    if [[ -f target/dummy.safetensors ]]; then
        cp target/dummy.safetensors "$stage/dummy.safetensors"
    elif [[ -f "$cargo_target/dummy.safetensors" ]]; then
        cp "$cargo_target/dummy.safetensors" "$stage/dummy.safetensors"
    else
        python3 - <<'PY'
from pathlib import Path
p = Path("target/dummy.safetensors")
if not p.exists():
    raise SystemExit("dummy.safetensors missing")
PY
        cp target/dummy.safetensors "$stage/dummy.safetensors"
    fi
    (cd "$stage" && tar --format=ustar -cf initramfs.tar registry.elf llm_agent.elf vision_agent.elf dummy.safetensors)

    local kernel_elf="${target_dir}/veridian-kernel"
    local kernel_bin="${target_dir}/veridian-kernel.bin"
    local sysroot objcopy
    sysroot="$(rustc --print sysroot)"
    objcopy="$(find "$sysroot/lib/rustlib" -type f -name 'llvm-objcopy*' | head -n 1)"
    [[ -n "$objcopy" ]] || die "llvm-objcopy not found; rustup component add llvm-tools-preview"
    "$objcopy" -O binary "$kernel_elf" "$kernel_bin"

    mkdir -p "$esp_dir/EFI/BOOT" "$esp_dir/EFI/veridian"
    cp "${uefi_dir}/veridian-bootloader.efi" "$esp_dir/EFI/BOOT/BOOTX64.EFI"
    cp "$kernel_bin" "$esp_dir/EFI/veridian/kernel.bin"
    cp "${target_dir}/init" "$esp_dir/EFI/veridian/init.elf"
    cp "$stage/initramfs.tar" "$esp_dir/EFI/veridian/initramfs.tar"

    log "[IMAGE] Staged ESP at $esp_dir:"
    find "$esp_dir" -type f -printf '        %P (%s bytes)\n' | sort
}

find_ovmf_args() {
    local ovmf_vars_runtime
    if [[ -n "$run_root" ]]; then
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-r02b-ild.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-r02b-ild.XXXXXX.fd)"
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
        ovmf_args=(-drive "if=pflash,format=raw,readonly=on,file=$code" -drive "if=pflash,format=raw,file=$ovmf_vars_runtime")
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
    [[ -f "$esp_dir/EFI/veridian/kernel.bin" ]] || die "skip-build but missing kernel.bin"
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
log "[QEMU] log=$log_path timeout=${timeout_s}s features=$kernel_features smp=$smp profile=$profile"

cmd_side="${log_path%.log}.cmd.txt"
{
    echo "timestamp_start=$(date -Iseconds)"
    echo "profile=$profile"
    echo "features=$kernel_features"
    echo "smp=$smp"
    echo "budget_base=100000"
    echo "command=$full_cmd"
} >"$cmd_side"

set +e
timeout --signal=KILL "${timeout_s}s" qemu-system-x86_64 "${qemu_args[@]}" >"$log_path" 2>&1
qemu_status=$?
set -e

{
    echo "timestamp_end=$(date -Iseconds)"
    echo "qemu_exit=$qemu_status"
} >>"$cmd_side"

log "[QEMU] exit=$qemu_status log=$log_path"
exit "$qemu_status"
