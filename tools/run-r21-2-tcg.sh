#!/usr/bin/env bash
# Phase 21.2 / R-21-2 — QEMU/TCG runtime runner (WSL-friendly).
#
# Derived from tools/run-r02bi3ar2-kvm.sh with the accelerator swapped to
# TCG (`-accel tcg -cpu max`) so the -smp fixtures produce class-(b)
# marker evidence per docs/ring0/R0_10_CONCURRENCY_CONTRACT.md §6.
# TCG proves fixture behaviour under an SMP topology; it does NOT prove
# freedom from multi-AP contention races — that stays KVM-gated (row
# XCPU-7, I.3B HOLD).
#
# Builds kernel features into a temporary ESP under RUN_ROOT and boots
# with a serial-stdio log. Fixtures halt cleanly after their markers;
# the harness timeout (exit 124) is expected and recorded per iteration.
#
# Does not modify permanent target/esp, disk.img, or OVMF vars in-place
# beyond optional CARGO_TARGET_DIR (caller should set it under RUN_ROOT).
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

build_mode="debug"
memory_mib=256
smp=4
timeout_s=120
repeat_n=1
kernel_features=""
init_features=""
log_path=""
esp_dir=""
run_root="${RUN_ROOT:-}"
skip_build=0
display_none=1

usage() {
    cat <<'USAGE'
Usage:
  tools/run-r21-2-tcg.sh [options]

Options:
  --features FEATURES   Kernel features (default: none — boot smoke)
  --init-features F     init-crate features (e.g. r01c2-runtime for the
                        userland half of the R0.1C.2 fixture)
  --smp N               QEMU -smp N (default: 4)
  --repeat N            Number of boot iterations (default: 1)
  --timeout SECONDS     External timeout per iteration (default: 120)
  --memory MiB          QEMU RAM (default: 256)
  --log PATH            Serial log base path (required unless RUN_ROOT set)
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
        --init-features) init_features="${2:?}"; shift 2 ;;
        --smp) smp="${2:?}"; shift 2 ;;
        --repeat) repeat_n="${2:?}"; shift 2 ;;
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

[[ "$repeat_n" =~ ^[0-9]+$ ]] && [[ "$repeat_n" -ge 1 ]] || die "--repeat must be a positive integer"

export PATH="$PATH:$HOME/.cargo/bin"
command -v cargo >/dev/null || die "cargo not found"
command -v rustc >/dev/null || die "rustc not found"
command -v timeout >/dev/null || die "timeout not found"
command -v tar >/dev/null || die "tar not found"
command -v python3 >/dev/null || die "python3 not found"
command -v uname >/dev/null || die "uname not found"
command -v lscpu >/dev/null || die "lscpu not found"
command -v uptime >/dev/null || die "uptime not found"

if [[ -n "$run_root" ]]; then
    mkdir -p "$run_root"/{logs,esp,ovmf,disks}
    [[ -n "$esp_dir" ]] || esp_dir="$run_root/esp"
    [[ -n "$log_path" ]] || log_path="$run_root/logs/r21-2-tcg-smp${smp}.log"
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
    log "=  VeridianOS R-21-2 TCG Disk Builder             ="
    log "=================================================="
    log "[BUILD] CARGO_TARGET_DIR=$cargo_target"
    log "[BUILD] mode=$build_mode features=$features init_features=$init_features"

    cargo build -p veridian-bootloader --target x86_64-unknown-uefi "${release_args[@]}"

    local kernel_args=(build -p veridian-kernel --target x86_64-unknown-none)
    kernel_args+=("${release_args[@]}")
    if [[ -n "$features" ]]; then
        kernel_args+=(--features "$features")
    fi
    cargo "${kernel_args[@]}"

    local init_args=(build -p init --target x86_64-unknown-none)
    init_args+=("${release_args[@]}")
    if [[ -n "$init_features" ]]; then
        init_args+=(--features "$init_features")
    fi
    with_rustflags "-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo "${init_args[@]}"

    with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build -p registry --target x86_64-unknown-none "${release_args[@]}"

    # wave-a-c3: the evidence gauntlet + r01c2 role twins moved to the
    # bootcheck domain — stage it and forward r01c2-runtime when the
    # runner passed it as an init feature (init keeps the flag as a
    # no-op for run-script parity).
    local bootcheck_args=()
    if [[ ",$init_features," == *",r01c2-runtime,"* ]]; then
        bootcheck_args+=(--features r01c2-runtime)
    fi
    with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build -p bootcheck --target x86_64-unknown-none "${release_args[@]}" "${bootcheck_args[@]}"

    with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build --bin llm_agent --manifest-path llm_agent/Cargo.toml --target x86_64-unknown-none "${release_args[@]}"

    with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build --bin vision_agent --manifest-path vision_agent/Cargo.toml --target x86_64-unknown-none "${release_args[@]}"

    python3 tools/generate_dummy.py

    local target_dir="$cargo_target/x86_64-unknown-none/${build_mode}"
    local uefi_dir="$cargo_target/x86_64-unknown-uefi/${build_mode}"
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-r21-2-stage.XXXXXX)"
    else
        mkdir -p "$stage"
    fi

    cp "${target_dir}/llm_agent" "$stage/llm_agent.elf"
    cp "${target_dir}/registry" "$stage/registry.elf"
    cp "${target_dir}/vision_agent" "$stage/vision_agent.elf"
    cp "${target_dir}/bootcheck" "$stage/bootcheck.elf"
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
    (cd "$stage" && tar --format=ustar -cf initramfs.tar registry.elf llm_agent.elf vision_agent.elf bootcheck.elf dummy.safetensors)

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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-r21-2.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-r21-2.XXXXXX.fd)"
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
    [[ -f "$esp_dir/EFI/veridian/kernel.bin" ]] || die "skip-build but missing $esp_dir/EFI/veridian/kernel.bin"
fi

# QEMU selection. Two backends, both software TCG:
#  - windows-wsl: Windows-native qemu-system-x86_64.exe via WSL interop.
#    Matches the r20-2 evidence runs (git-bash host, -bios target/ovmf/OVMF.fd).
#    Much faster than WSL2 Linux TCG for -smp workloads.
#  - linux: /usr/bin/qemu-system-x86_64 with split OVMF pflash.
qemu_bin="qemu-system-x86_64"
qemu_host="linux"
win_qemu="/mnt/c/Program Files/qemu/qemu-system-x86_64.exe"
if [[ -x "$win_qemu" ]] && command -v wslpath >/dev/null \
    && grep -qi microsoft /proc/version 2>/dev/null; then
    qemu_bin="$win_qemu"
    qemu_host="windows-wsl"
fi
if [[ "$qemu_host" == "linux" ]]; then
    command -v qemu-system-x86_64 >/dev/null || die "qemu-system-x86_64 not found"
fi

winpath() { wslpath -w "$1" | tr '\\' '/'; }

# TCG software emulation — matches the r20-2 Windows-side runs
# (-accel tcg -cpu max). No KVM, no host-CPU feature exposure.
qemu_args=(
    -accel tcg
    -cpu max
    -machine q35
    -m "${memory_mib}M"
    -smp "$smp"
    -serial stdio
    -no-reboot
    -no-shutdown
)
if [[ "$qemu_host" == "windows-wsl" ]]; then
    esp_q="$(winpath "$(cd "$esp_dir" && pwd)")"
    ovmf_combined="$project_root/target/ovmf/OVMF.fd"
    [[ -f "$ovmf_combined" ]] || die "target/ovmf/OVMF.fd required for Windows-QEMU mode"
    qemu_args+=(
        -drive "format=raw,file=fat:rw:$esp_q"
        -bios "$(winpath "$ovmf_combined")"
    )
else
    ovmf_args=()
    find_ovmf_args
    qemu_args+=(-drive "format=raw,file=fat:rw:$esp_dir")
    qemu_args+=("${ovmf_args[@]}")
fi
if [[ "$display_none" -eq 1 ]]; then
    qemu_args+=(-display none)
fi

full_cmd="$qemu_bin ${qemu_args[*]}"
log "[QEMU] Command: $full_cmd"
log "[QEMU] log=$log_path timeout=${timeout_s}s features=$kernel_features smp=$smp repeat=$repeat_n"

# Evidence metadata sidecar — same field set as the KVM runner plus the
# TCG-specific note above.
cmd_side="${log_path%.log}.cmd.txt"
cpu_model="$(lscpu 2>/dev/null | sed -n 's/^Model name:[[:space:]]*//p' | head -n 1)"
load_avg="$(uptime 2>/dev/null)"
{
    echo "timestamp_start=$(date -Iseconds)"
    echo "features=$kernel_features"
    echo "init_features=$init_features"
    echo "smp=$smp"
    echo "timeout_s=$timeout_s"
    echo "repeat=$repeat_n"
    echo "backend=QEMU-TCG ($qemu_host: $qemu_bin, -accel tcg -cpu max)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG marker evidence only — not a multi-AP contention claim (XCPU-7 stays KVM-gated under the I.3B HOLD)"
} > "$cmd_side"

overall_status=0
for ((i = 1; i <= repeat_n; i++)); do
    if [[ "$repeat_n" -eq 1 ]]; then
        iter_log="$log_path"
    else
        iter_log="${log_path%.log}.r${i}.log"
    fi
    log "[QEMU] iteration $i/$repeat_n log=$iter_log"

    set +e
    timeout --foreground "${timeout_s}s" "$qemu_bin" "${qemu_args[@]}" >"$iter_log" 2>&1
    status=$?
    set -e

    {
        echo "iter${i}_exit_status=$status"
        if [[ "$status" -eq 124 ]]; then
            echo "iter${i}_timeout_status=timed_out"
        else
            echo "iter${i}_timeout_status=not_timed_out"
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    if [[ "$status" -ne 0 && "$overall_status" -eq 0 ]]; then
        overall_status="$status"
    fi
done

{
    echo "timestamp_end=$(date -Iseconds)"
    echo "exit_status=$overall_status"
    if [[ "$overall_status" -eq 124 ]]; then
        echo "timeout_status=timed_out"
    else
        echo "timeout_status=not_timed_out"
    fi
} >> "$cmd_side"

log "[DONE] sidecar=$cmd_side"
