#!/usr/bin/env bash
# Phase 26-b / R0.8 driver domains — QEMU/TCG evidence runner for the
# 24.8c initial-RDI DDENV delivery (r24-6b variant).
#
# Derived from tools/run-r24-6b-tcg.sh (itself from run-r21-2-tcg.sh):
# TCG accel, serial-stdio log, timeout-124 semantics, --run-root
# artifact layout. Boots the kernel with `r02b-i1-logical-topology`
# (the R0.8 static inventory lives behind it — do NOT ungate to
# default), stages `tcg_driver.elf` into the initramfs so init's
# DRIVER_DOMAINS manifest spawns the domain, and attaches a QEMU
# `isa-serial` at iobase 0x3e8 wired to GSI 5 — the TCG test
# device's declared ISA line. init's choreography thread toggles the
# UART's IER to produce real IOAPIC edges (vector 37 →
# mask-on-arrival → bound-notification delivery).
#
# Delta vs the 24.6b runner: the ordered marker chain gains
# TCG_RDI_MATCH — tcg_driver's `_start` prologue captures the raw rdi
# register at entry (SYS_TCB_CONFIGURE R9 → CpuContext.rdi) and the
# marker proves the two delivery doors agree: initial RDI ==
# thread_arg0() == DDENV_MAP_VADDR. The original r24-6b script is
# untouched — its chain stays the contract other lanes run against.
#
# Marker chain the serial log must carry (driver side) plus the init
# choreography markers; a post-run scan appends per-marker results to
# the .cmd.txt sidecar.
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

# Debug kernel builds overflow the BSP stack in install_from_madt
# (PHASE2_STATE.call_once path — wiring.rs cites the S7-BLOCKER),
# so the fixture defaults to release.
build_mode="release"
memory_mib=256
smp=1
timeout_s=120
repeat_n=1
kernel_features="r02b-i1-logical-topology"
init_features=""
log_path=""
esp_dir=""
run_root="${RUN_ROOT:-}"
skip_build=0
display_none=1

usage() {
    cat <<'USAGE'
Usage:
  tools/run-r26-b-tcg-rdi.sh [options]

Options:
  --features FEATURES   Kernel features (default: r02b-i1-logical-topology)
  --init-features F     init-crate features
  --smp N               QEMU -smp N (default: 1 — TCG cannot do SMP>1)
  --repeat N            Number of boot iterations (default: 1)
  --timeout SECONDS     External timeout per iteration (default: 120)
  --memory MiB          QEMU RAM (default: 256)
  --log PATH            Serial log base path (required unless RUN_ROOT set)
  --esp DIR             Temporary ESP directory (required unless RUN_ROOT set)
  --run-root DIR        Artifact root; defaults log/esp/ovmf under it
  --skip-build          Reuse already-built ESP contents
  --debug               Debug build for kernel/init (default: release —
                        debug kernel overflows the BSP stack in
                        install_from_madt under this profile)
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
        --debug) build_mode="debug"; shift ;;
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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/r26-b-tcg-rdi.log"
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

AGENT_RUSTFLAGS="-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"

build_disk() {
    local features="$1"
    local cargo_target="${CARGO_TARGET_DIR:-$project_root/target}"

    log "=================================================="
    log "=  VeridianOS R26-b TCG RDI Evidence Builder     ="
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

    # Only tcg_driver.elf is staged. registry/llm/vision/vfs are all
    # deliberately absent: the Phase 11.4 registry reply-failure test
    # that runs when registry.elf is present wedges boot on this
    # profile (doomed-client deadline never lands; init spins a
    # 2,000,000-iteration yield loop) — reproduced on the unmodified
    # baseline — and llm/vision/vfs are unrelated to the claim path.
    # init falls through the not-found lines straight to DRIVER_DOMAINS.

    # tcg_driver: always release — the dev-profile ELF exceeds the
    # bootstrap-untyped headroom init's loader retypes pages from
    # (same sizing rule as virtio-blk-driver in run-phase4-virtio.sh).
    with_rustflags "$AGENT_RUSTFLAGS" \
        cargo build -p tcg_driver --target x86_64-unknown-none --release

    local target_dir="$cargo_target/x86_64-unknown-none/${build_mode}"
    local uefi_dir="$cargo_target/x86_64-unknown-uefi/${build_mode}"
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-r26-b-stage.XXXXXX)"
    else
        mkdir -p "$stage"
    fi

    cp "$cargo_target/x86_64-unknown-none/release/tcg_driver" "$stage/tcg_driver.elf"
    # wave-a-c4: the tcg/svc/pt choreo threads run inside the bootcheck
    # domain now — stage `bootcheck.elf` so the moved band produces its
    # markers ([init-tcg]/[init-svc]/[init-pt] print from bootcheck's
    # root; init's hooks only record the doorbell mask).
    with_rustflags "$AGENT_RUSTFLAGS" \
        cargo build -p bootcheck --target x86_64-unknown-none --release
    cp "$cargo_target/x86_64-unknown-none/release/bootcheck" "$stage/bootcheck.elf"

    (cd "$stage" && tar --format=ustar -cf initramfs.tar bootcheck.elf tcg_driver.elf)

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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-r26-b.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-r26-b.XXXXXX.fd)"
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

qemu_bin="qemu-system-x86_64"
if [[ "$qemu_bin" == "qemu-system-x86_64" ]]; then
    command -v qemu-system-x86_64 >/dev/null || die "qemu-system-x86_64 not found"
fi

# TCG software emulation (-accel tcg -cpu max), BSP-only — TCG refuses
# to expose invtsc under -smp>1 so the fixture is pinned to -smp 1.
#
# The declared TCG test device (ns=1 id=0, Generic(0x10)) names ISA
# line 5. QEMU has no built-in GSI-5 source, so the fixture attaches
# an isa-serial at 0x3e8/irq=5: init's choreography thread toggles
# the UART IER (THR-empty interrupt is pending at reset) to produce a
# real rising edge on GSI 5 through the machine's IOAPIC — vector 37,
# mask-on-arrival, notification delivery, IRQ_ACK re-arm.
qemu_args=(
    -accel tcg
    -cpu max
    -machine q35
    -m "${memory_mib}M"
    -smp "$smp"
    -serial stdio
    -no-reboot
    -no-shutdown
    -chardev "null,id=tcgirq"
    -device "isa-serial,iobase=0x3e8,irq=5,chardev=tcgirq"
)

ovmf_args=()
find_ovmf_args
qemu_args+=(-drive "format=raw,file=fat:rw:$esp_dir")
qemu_args+=("${ovmf_args[@]}")
if [[ "$display_none" -eq 1 ]]; then
    qemu_args+=(-display none)
fi

full_cmd="$qemu_bin ${qemu_args[*]}"
log "[QEMU] Command: $full_cmd"
log "[QEMU] log=$log_path timeout=${timeout_s}s features=$kernel_features smp=$smp repeat=$repeat_n"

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
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, isa-serial@0x3e8 irq=5)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG serial-marker evidence for the R0.8 claim path incl. 24.8c initial-RDI delivery; not a performance claim"
} > "$cmd_side"

# Serial-marker chain a pass requires, in order. Driver markers are
# [TCG-DRIVER] *, init-choreo markers [init-tcg] *. "choreography
# complete" precedes the driver's trailing gen2 ack prints — the choreo
# thread reports its own last step before the driver finishes.
MARKERS=(
    "TCG-DRIVER] boot arg0="
    "TCG_RDI_MATCH"
    "claim corroborated"
    "iomem mapped"
    "irq bound"
    "irq armed"
    "irq fired gen=1"
    "irq notified"
    "irq acked"
    "handle touched"
    "anchor revoked"
    "caps dead"
    "re-claim gen="
    "gen2 caps live"
    "irq fired gen=2"
    "choreography complete"
    "irq notified gen2"
    "irq acked gen2"
    "TCG-DRIVER] PASS"
)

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

    # Marker scan: every marker present AND in order.
    prev_line=0
    chain_ok=1
    # a-conf-corr/F-CONF-1-9: an empty marker list fails closed; each
    # marker binds the first occurrence AFTER the previous one.
    if [[ "${#MARKERS[@]}" -eq 0 ]]; then
        chain_ok=0
        echo "iter${i}_empty_marker_list" >> "$cmd_side"
    fi
    for m in "${MARKERS[@]}"; do
        line="$(grep -nF "$m" "$iter_log" | awk -F: -v p="$prev_line" '$1>p{print $1;exit}' || true)"
        if [[ -z "$line" ]]; then
            echo "iter${i}_marker_missing=$m" >> "$cmd_side"
            chain_ok=0
            continue
        fi
        if [[ "$line" -le "$prev_line" ]]; then
            echo "iter${i}_marker_out_of_order=$m@$line" >> "$cmd_side"
            chain_ok=0
        fi
        prev_line="$line"
    done
    if grep -qF "TCG-DRIVER] FAIL" "$iter_log"; then
        chain_ok=0
        echo "iter${i}_driver_fail=$(grep -F "TCG-DRIVER] FAIL" "$iter_log" | head -n1)" >> "$cmd_side"
    fi

    {
        echo "iter${i}_exit_status=$status"
        if [[ "$status" -eq 124 ]]; then
            echo "iter${i}_timeout_status=timed_out"
        else
            echo "iter${i}_timeout_status=not_timed_out"
        fi
        if [[ "$chain_ok" -eq 1 ]]; then
            echo "iter${i}_marker_chain=present_in_order"
        else
            echo "iter${i}_marker_chain=broken"
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status marker_chain=$([[ $chain_ok -eq 1 ]] && echo OK || echo BROKEN) log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    if [[ "$status" -ne 0 && "$status" -ne 124 && "$overall_status" -eq 0 ]]; then
        overall_status="$status"
    fi
done

{
    echo "timestamp_end=$(date -Iseconds)"
    echo "exit_status=$overall_status"
} >> "$cmd_side"

log "[DONE] sidecar=$cmd_side"
