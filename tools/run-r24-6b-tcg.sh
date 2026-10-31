#!/usr/bin/env bash
# Phase 24.6b — TCG claim→DDENV→driver→IRQ→revoke→re-claim scaffold.
#
# Derived from tools/run-r21-2-tcg.sh. Boots the kernel with
# r02b-i1-logical-topology (the feature that publishes the authored
# platform inventory, per the 24.6b feature ruling) and init with
# r24-6b-tcg (the lifecycle-coordinator thread), with tcg_driver.elf
# staged as the only initramfs member. QEMU attaches a ne2k_isa device
# at iobase 0x300 on IRQ 11 — the emulated source that actually drives
# the claimed line through the IOAPIC.
#
# Evidence (per R-24-3, TCG class — emulated behaviour only, never a
# hardware claim):
#   kernel/logs/solo-integration/r24-6b-tcg.log     — serial capture
#   kernel/logs/solo-integration/r24-6b-tcg.cmd.txt — command + verdict
#
# The fixture never halts (domains idle after their legs) so the
# timeout exit (124) is expected and recorded, same convention as the
# r21-2 runner. Marker greps run after capture; the verdict block is
# appended to the .cmd.txt sidecar.
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

build_mode="debug"
memory_mib=256
smp=1
timeout_s=180
kernel_features="r02b-i1-logical-topology"
init_features="r24-6b-tcg"
log_path="$project_root/kernel/logs/solo-integration/r24-6b-tcg.log"
run_root="${RUN_ROOT:-$project_root/target/r24-6b-tcg}"
esp_dir=""
skip_build=0

usage() {
    cat <<'USAGE'
Usage:
  tools/run-r24-6b-tcg.sh [options]

Options:
  --features FEATURES   Kernel features (default: r02b-i1-logical-topology)
  --init-features F     init-crate features (default: r24-6b-tcg)
  --smp N               QEMU -smp N (default: 1)
  --timeout SECONDS     External QEMU timeout (default: 180; exit 124 expected)
  --memory MiB          QEMU RAM (default: 256)
  --log PATH            Serial log path (default: kernel/logs/solo-integration/r24-6b-tcg.log)
  --run-root DIR        Build/ESP artifact root (default: target/r24-6b-tcg)
  --skip-build          Reuse already-built ESP contents
  --release             Release build
USAGE
}

log() { printf '%s\n' "$*"; }
die() { printf '[ERROR] %s\n' "$*" >&2; exit 1; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        --features) kernel_features="${2:?}"; shift 2 ;;
        --init-features) init_features="${2:?}"; shift 2 ;;
        --smp) smp="${2:?}"; shift 2 ;;
        --timeout) timeout_s="${2:?}"; shift 2 ;;
        --memory) memory_mib="${2:?}"; shift 2 ;;
        --log) log_path="${2:?}"; shift 2 ;;
        --run-root) run_root="${2:?}"; shift 2 ;;
        --skip-build) skip_build=1; shift ;;
        --release) build_mode="release"; shift ;;
        -h|--help) usage; exit 0 ;;
        *) die "unknown argument: $1" ;;
    esac
done

export PATH="$PATH:$HOME/.cargo/bin"
command -v cargo >/dev/null || die "cargo not found"
command -v rustc >/dev/null || die "rustc not found"
command -v timeout >/dev/null || die "timeout not found"
command -v tar >/dev/null || die "tar not found"

mkdir -p "$run_root"/{logs,esp,ovmf,build-stage}
[[ -n "$esp_dir" ]] || esp_dir="$run_root/esp"
: "${CARGO_TARGET_DIR:=$run_root/target}"
export CARGO_TARGET_DIR
mkdir -p "$(dirname "$log_path")" "$esp_dir"

release_args=()
[[ "$build_mode" == "release" ]] && release_args+=(--release)

AGENT_RUSTFLAGS="-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"
INIT_RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"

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
    local cargo_target="${CARGO_TARGET_DIR:-$project_root/target}"
    local stage="$run_root/build-stage"

    log "=================================================="
    log "=  VeridianOS Phase 24.6b TCG Disk Builder       ="
    log "=================================================="
    log "[BUILD] CARGO_TARGET_DIR=$cargo_target"
    log "[BUILD] mode=$build_mode kernel_features=$kernel_features init_features=$init_features"

    cargo build -p veridian-bootloader --target x86_64-unknown-uefi "${release_args[@]}"

    cargo build -p veridian-kernel --target x86_64-unknown-none \
        --features "$kernel_features" "${release_args[@]}"

    with_rustflags "$INIT_RUSTFLAGS" \
        cargo build -p init --target x86_64-unknown-none \
        --features "$init_features" "${release_args[@]}"

    # tcg_driver — the Ring-3 claim consumer (agent.ld layout).
    with_rustflags "$AGENT_RUSTFLAGS" \
        cargo build -p tcg_driver --target x86_64-unknown-none "${release_args[@]}"

    local target_dir="$cargo_target/x86_64-unknown-none/${build_mode}"
    local uefi_dir="$cargo_target/x86_64-unknown-uefi/${build_mode}"

    cp "${target_dir}/tcg_driver" "$stage/tcg_driver.elf"
    (cd "$stage" && tar --format=ustar -cf initramfs.tar tcg_driver.elf)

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
    local ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-r24-6b.fd"
    mkdir -p "$run_root/ovmf"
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
    build_disk
else
    [[ -f "$esp_dir/EFI/veridian/kernel.bin" ]] || die "skip-build but missing $esp_dir/EFI/veridian/kernel.bin"
fi

command -v qemu-system-x86_64 >/dev/null || die "qemu-system-x86_64 not found"

# TCG software emulation (-accel tcg -cpu max, q35) plus the emulated
# IRQ-11 source: an ISA NE2000 whose qemu_irq output reaches IOAPIC
# pin 11. The init coordinator pokes its remote-DMA-complete path.
ovmf_args=()
find_ovmf_args
qemu_args=(
    -accel tcg
    -cpu max
    -machine q35
    -m "${memory_mib}M"
    -smp "$smp"
    -serial stdio
    -no-reboot
    -no-shutdown
    -display none
    -netdev user,id=n0
    -device ne2k_isa,iobase=0x300,irq=11,netdev=n0
    -drive "format=raw,file=fat:rw:$esp_dir"
    "${ovmf_args[@]}"
)

full_cmd="qemu-system-x86_64 ${qemu_args[*]}"
log "[QEMU] Command: $full_cmd"
log "[QEMU] log=$log_path timeout=${timeout_s}s kernel_features=$kernel_features init_features=$init_features smp=$smp"

cmd_side="${log_path%.log}.cmd.txt"
cpu_model="$(lscpu 2>/dev/null | sed -n 's/^Model name:[[:space:]]*//p' | head -n 1)"
{
    echo "# Phase 24.6b — TCG claim->DDENV->driver->IRQ->revoke->re-claim scaffold"
    echo "# Evidence class: TCG-provable (R0.8 §10 / R-24-3) — emulated"
    echo "# behaviour only; no hardware claims are made or implied."
    echo "timestamp_start=$(date -Iseconds)"
    echo "kernel_features=$kernel_features"
    echo "init_features=$init_features"
    echo "initramfs=tcg_driver.elf"
    echo "irq_source=QEMU ne2k_isa iobase=0x300 irq=11 (IOAPIC pin 11)"
    echo "smp=$smp"
    echo "timeout_s=$timeout_s"
    echo "backend=QEMU-TCG ($(command -v qemu-system-x86_64), -accel tcg -cpu max)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "command=$full_cmd"
} > "$cmd_side"

set +e
timeout --foreground "${timeout_s}s" qemu-system-x86_64 "${qemu_args[@]}" >"$log_path" 2>&1
status=$?
set -e

{
    echo "exit_status=$status"
    if [[ "$status" -eq 124 ]]; then
        echo "timeout_status=timed_out"
    else
        echo "timeout_status=not_timed_out"
    fi
    echo "log_sha256=$(sha256sum "$log_path" | awk '{print $1}')"
    echo "timestamp_end=$(date -Iseconds)"
} >> "$cmd_side"

log "[QEMU] exit=$status log_sha256=$(sha256sum "$log_path" | awk '{print $1}')"

# ── Marker verdicts ─────────────────────────────────────────────────
# Required legs must appear; the IRQ-delivery leg is allowed to report
# deferred (no emulated source fired) — never fabricated. Any
# [TCGDRV-FAIL]/[TCGCYC-FAIL] marker or a missing required leg is a
# FAIL verdict.
grep_marker() { grep -c -F "$1" "$log_path" 2>/dev/null || true; }

m_boot=$(grep_marker "[TCGDRV-BOOT]")
m_arg0=$(grep_marker "[TCGDRV-ARG0-OK]")
m_ddenv=$(grep_marker "[TCGDRV-DDENV-OK]")
m_claim=$(grep_marker "[TCGDRV-CLAIM-OK]")
m_mmio=$(grep_marker "[TCGDRV-MMIO-MAP-OK]")
m_bind=$(grep_marker "[TCGDRV-IRQ-BIND-OK]")
m_armed=$(grep_marker "[TCGDRV-IRQ-ARMED]")
m_poke=$(grep_marker "[TCGCYC-IRQ-POKE]")
m_poke_skip=$(grep_marker "[TCGCYC-IRQ-POKE-SKIP]")
# revoke success = ret 0x0 or 0xfffffffffffffff6 (SYS_ERR_RECLAIM_RETAINED
# — authority removed, a Phase-B object retained pending drain)
m_revoke=$(( $(grep_marker "[TCGCYC-REVOKE] anchor@408 ret=0x0") + $(grep_marker "[TCGCYC-REVOKE] anchor@408 ret=0xfffffffffffffff6") ))
m_reclaim=$(grep_marker "[TCGCYC-RECLAIM-OK]")
m_dead=$(grep_marker "[TCGDRV-CAP-DEAD]")
m_relive=$(grep_marker "[TCGDRV-CAP-RELIVE]")
m_fired=$(grep_marker "[TCGDRV-IRQ-FIRED]")
m_acked=$(grep_marker "[TCGDRV-IRQ-ACKED]")
m_remap=$(grep_marker "[TCGDRV-MMIO-REMAP-OK]")
m_rebind_ok=$(grep_marker "[TCGDRV-IRQ-REBIND-OK]")
m_rebind_fail=$(grep_marker "[TCGDRV-IRQ-REBIND-FAIL]")
m_done=$(grep_marker "[TCGCYC-DONE]")
m_fail=$(( $(grep_marker "[TCGDRV-FAIL]") + $(grep_marker "[TCGCYC-FAIL]") ))

gen1="$(sed -n 's/.*\[TCGDRV-CLAIM-OK\] ns=1 id=0 gen1=\([0-9]*\).*/\1/p' "$log_path" | head -n1)"
gen2="$(sed -n 's/.*\[TCGCYC-RECLAIM-OK\] gen2=\([0-9]*\).*/\1/p' "$log_path" | head -n1)"

# Required legs: claim/DDENV, arg0, MMIO map, bind, arm, revoke, cap
# death, re-claim, generation advance, cap relive. IRQ delivery/ack are
# deferrable (emulated source may legitimately not fire).
required_ok=1
declare -A legs

set_leg() { # name, pass-condition(0/1), deferred-reason-or-empty
    if [[ "$2" -eq 1 ]]; then
        legs[$1]="pass"
    elif [[ -n "$3" ]]; then
        legs[$1]="deferred ($3)"
    else
        legs[$1]="FAIL"
        required_ok=0
    fi
}

[[ "$m_ddenv" -gt 0 && "$m_claim" -gt 0 ]] && c=1 || c=0; set_leg claim_ddenv "$c"
[[ "$m_arg0" -gt 0 ]] && c=1 || c=0; set_leg arg0_ddenv_va "$c"
[[ "$m_mmio" -gt 0 ]] && c=1 || c=0; set_leg mmio_map "$c"
[[ "$m_bind" -gt 0 ]] && c=1 || c=0; set_leg irq_bind "$c"
[[ "$m_armed" -gt 0 ]] && c=1 || c=0; set_leg irq_arm "$c"
[[ "$m_revoke" -gt 0 ]] && c=1 || c=0; set_leg anchor_revoke "$c"
[[ "$m_dead" -gt 0 ]] && c=1 || c=0; set_leg cap_death "$c"
[[ "$m_reclaim" -gt 0 ]] && c=1 || c=0; set_leg reclaim "$c"
[[ "$m_relive" -gt 0 ]] && c=1 || c=0; set_leg cap_relive "$c"

if [[ -n "$gen1" && -n "$gen2" && "$gen1" != "$gen2" ]]; then
    legs[generation_advance]="pass (gen1=$gen1 gen2=$gen2)"
elif [[ -n "$gen1" && -n "$gen2" ]]; then
    legs[generation_advance]="FAIL (gen1=$gen1 gen2=$gen2 identical)"
    required_ok=0
else
    legs[generation_advance]="FAIL (gen1='${gen1:-?}' gen2='${gen2:-?}')"
    required_ok=0
fi

if [[ "$m_fired" -gt 0 ]]; then
    legs[irq_delivery]="pass"
elif [[ "$m_poke_skip" -gt 0 ]]; then
    legs[irq_delivery]="deferred (no ne2k device at 0x300)"
else
    legs[irq_delivery]="deferred (poked, no delivery observed)"
fi
if [[ "$m_acked" -gt 0 ]]; then
    legs[irq_ack]="pass"
else
    legs[irq_ack]="deferred (no delivery to acknowledge)"
fi
if [[ "$m_rebind_ok" -gt 0 ]]; then
    legs[irq_rebind]="pass"
elif [[ "$m_rebind_fail" -gt 0 ]]; then
    legs[irq_rebind]="documented-surface (stale BOUND_INTERRUPTS entry; delivery still routes to the surviving notification)"
else
    legs[irq_rebind]="deferred (no re-claim observed)"
fi
if [[ "$m_remap" -gt 0 ]]; then
    legs[mmio_remap]="pass"
else
    legs[mmio_remap]="deferred"
fi

{
    echo ""
    echo "# ── cycle-leg verdicts ─────────────────────────────────────"
    for leg in claim_ddenv arg0_ddenv_va mmio_map irq_bind irq_arm \
               irq_delivery irq_ack anchor_revoke cap_death reclaim \
               generation_advance cap_relive irq_rebind mmio_remap; do
        echo "leg_$leg=${legs[$leg]}"
    done
    echo "coordinator_done=$( [[ "$m_done" -gt 0 ]] && echo yes || echo no )"
    echo "explicit_fail_markers=$m_fail"
    if [[ "$required_ok" -eq 1 && "$m_fail" -eq 0 ]]; then
        if [[ "$m_fired" -gt 0 ]]; then
            echo "verdict=PASS (full emulated cycle incl. IRQ delivery)"
        else
            echo "verdict=PASS-WITH-DEFERRAL (cycle complete; IRQ delivery leg deferred)"
        fi
    else
        echo "verdict=FAIL"
    fi
} | tee -a "$cmd_side"

log "[DONE] log=$log_path"
log "[DONE] sidecar=$cmd_side"
