#!/usr/bin/env bash
# Phase 26.8 / R0.8 driver domains — QEMU/TCG evidence runner for the
# SECOND PCI device claim domain (multi-PCI-device claiming proof).
#
# Derived from tools/run-r25-11-tcg.sh (itself from
# run-phase4-virtio.sh): TCG accel, serial-stdio log, timeout-124
# semantics, --run-root artifact layout. Boots the kernel with the
# milestone triple `r02b-i1-logical-topology,pci-program,iommu-
# program-confirm` and stages TWO domain ELFs into the initramfs:
#
#   * virtio_blk_driver.elf — the production driver domain (26.2/26.3):
#     claims the DMAR-joined 00:03.0 endpoint record, gets the working
#     VirtioDevice handle via the 26.1 claim<->handoff join, and
#     corroborates its DDENV entry.
#   * e1000_claim_stub.elf — the claim-only stub (this lane): claims
#     the DMAR-joined 00:02.0 endpoint record (QEMU's default NIC,
#     e1000e 8086:10d3), corroborates its DDENV entry, probes the
#     P26-R4 tagged-inert handle (e1000 is not virtio — no
#     VIRTIO_DEVICES entry), and exits.
#
# NIC determinism: the canonical runners leave QEMU's default NIC at
# 00:02.0 (r25-11 readback: `device bdf=0000:00:02.0 vendor=8086
# device=10d3`, DRHD scope `type=1 bus=0x00 dev=0x02 fn=0`). This
# variant pins the same BDF explicitly — `-device e1000e,addr=2.0` —
# so the claimed record_id 0x1000 holds across runs and QEMU versions.
# The DRHD keeps its per-endpoint type-1 scopes (8 incl. dev 2 + dev
# 3), so both claims resolve Covered on scope-exact joins.
#
# The claim on 00:02.0 must NOT disturb the live claim on 00:03.0 —
# distinct BDFs, distinct scopes, distinct generations. The marker
# scan therefore uses three INDEPENDENT ordered chains (kernel DMAR
# scopes, virtio-blk domain, e1000 domain) plus absence checks — the
# two domains' prints interleave freely once both threads run.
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
kernel_features="r02b-i1-logical-topology,pci-program,iommu-program-confirm"
init_features=""
log_path=""
esp_dir=""
run_root="${RUN_ROOT:-}"
skip_build=0
display_none=1

usage() {
    cat <<'USAGE'
Usage:
  tools/run-r26-n-e1000.sh [options]

Options:
  --features FEATURES   Kernel features (default:
                        r02b-i1-logical-topology,pci-program,iommu-program-confirm)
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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/r26-n-e1000.log"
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
    log "=  VeridianOS R26-n e1000-claim TCG Evidence     ="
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

    # Exactly the two domain ELFs this lane needs are staged —
    # registry/llm/vision/vfs are all deliberately absent (the Phase
    # 11.4 registry reply-failure test wedges boot on this profile and
    # none are claim-path); init falls through the not-found lines
    # straight to DRIVER_DOMAINS. Both ELFs are always built release —
    # the dev-profile ELF exceeds the bootstrap-untyped headroom init's
    # loader retypes pages from.

    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-r26-n-stage.XXXXXX)"
    else
        mkdir -p "$stage"
    fi

    with_rustflags "$AGENT_RUSTFLAGS" \
        cargo build --bin virtio-blk-driver --manifest-path crates/virtio-blk-driver/Cargo.toml --target x86_64-unknown-none --release
    cp "$cargo_target/x86_64-unknown-none/release/virtio-blk-driver" "$stage/virtio_blk_driver.elf"
    with_rustflags "$AGENT_RUSTFLAGS" \
        cargo build -p e1000_claim_stub --target x86_64-unknown-none --release
    cp "$cargo_target/x86_64-unknown-none/release/e1000_claim_stub" "$stage/e1000_claim_stub.elf"
    (cd "$stage" && tar --format=ustar -cf initramfs.tar virtio_blk_driver.elf e1000_claim_stub.elf)

    local target_dir="$cargo_target/x86_64-unknown-none/${build_mode}"
    local uefi_dir="$cargo_target/x86_64-unknown-uefi/${build_mode}"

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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-r26-n.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-r26-n.XXXXXX.fd)"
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
command -v "$qemu_bin" >/dev/null || die "qemu-system-x86_64 not found"

# intel-iommu device line — intremap=off for this lane. On QEMU 6.2
# (this box) HEAD's kernel enables interrupt remapping + the queued-
# invalidation queue when ECAP advertises them; QEMU then IGNORES
# register-based invalidation ("Queued Invalidation enabled, should
# not use register-based invalidation") while parts of the confirm
# profile still use it — deterministic [PHASE3] roundtrip
# HardwareTimeout → broker-provision panic (reproduced on the r25-11
# cmdline shape; pre-existing upstream wedge, recorded in the
# solo-integration sidecar). The r25-11 green evidence itself ran
# IR-absent (UnsafeToEnable). 26.8's claims install no Interrupt caps
# — IR/IRE leg coverage is not part of this lane's contract, and the
# DMAR endpoint scopes the join consumes are identical either way.
iommu_props="intremap=off"
iommu_device="intel-iommu,${iommu_props}"

# Dummy block backend with the G3 data pattern pre-filling the read
# sector the virtio-blk driver verifies.
blk_disk="${run_root:-target-r26-n}/disks/test_blk.img"
mkdir -p "$(dirname "$blk_disk")"
if [[ ! -f "$blk_disk" ]]; then
    dd if=/dev/zero of="$blk_disk" bs=1M count=1 status=none
    printf 'VERIDIAN-G3-DMA:' | dd of="$blk_disk" bs=1 seek=0 conv=notrunc status=none
fi
# QEMU keeps virtio's dma_as on address_space_memory unless the
# device property is explicitly enabled; VIRTIO_F_IOMMU_PLATFORM
# negotiation alone does not route DMA through the vIOMMU.
blk_img_args=(-drive "file=$blk_disk,if=none,id=testdrv,format=raw" -device "virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on")

# The e1000e NIC at 00:02.0 — pinned explicitly (`addr=2.0`) so the
# DMAR-joined record_id 0x1000 is deterministic across runs. The
# explicit netdev suppresses QEMU's default NIC (which the r25-11
# readback already showed landing at this same BDF). Declared before
# the virtio-blk device so auto-assignment still puts blk at 00:03.0.
nic_args=(-netdev "user,id=n0" -device "e1000e,netdev=n0,addr=2.0")

# TCG software emulation (-accel tcg -cpu max), BSP-only — TCG refuses
# to expose invtsc under -smp>1 so the fixture is pinned to -smp 1.
qemu_args=(
    -accel tcg
    -cpu max
    -machine q35
    -m "${memory_mib}M"
    -smp "$smp"
    -serial stdio
    -no-reboot
    -no-shutdown
    -device "$iommu_device"
)
qemu_args+=("${nic_args[@]}")
qemu_args+=("${blk_img_args[@]}")
qemu_args+=(-drive "format=raw,file=fat:rw:$esp_dir")

ovmf_args=()
find_ovmf_args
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
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, e1000e@00:02.0, virtio-blk-pci@00:03.0 iommu_platform=on)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG serial-marker evidence for multi-PCI-device claiming (26.8); not a performance claim"
} > "$cmd_side"

# Three INDEPENDENT ordered chains — the two domains' prints interleave
# freely once both threads run, so no cross-domain ordering is asserted.
#   DMAR   : kernel-side scope authorship for both claimed BDFs.
#   VBLK   : production domain — RDI door + DDENV corroboration.
#   E1000  : stub domain — RDI door + DDENV corroboration + the P26-R4
#            tagged-inert handle probe + CLAIM_OK.
# Spawn-marker text stops short of the closing quote — concurrent
# domain prints interleave mid-line on the serial port (init's spawn
# banner is three print() calls), splitting the quoted ELF name.
DMAR_MARKERS=(
    "[IOMMU][VT-d] device scope type=1 bus=0x00 dev=0x02 fn=0"
    "[IOMMU][VT-d] device scope type=1 bus=0x00 dev=0x03 fn=0"
    "[PHASE3] iommu roundtrip PASS"
    "[PHASE4] broker provisioned virtio-blk"
)
VBLK_MARKERS=(
    "Spawning driver domain 'virtio_blk_driver.elf"
    "VBLK_RDI_MATCH"
    "VBLK_DDENV_CORROBORATED gen="
)
E1000_MARKERS=(
    "Spawning driver domain 'e1000_claim_stub.elf"
    "E1000] boot arg0="
    "E1000_RDI_MATCH"
    "E1000_DDENV_CORROBORATED gen="
    "E1000_HANDLE_PROBE inert"
    "E1000_CLAIM_OK gen="
)

check_chain() {
    local name="$1"; shift
    local log_file="$1"; shift
    local prev_line=0 ok=1
    # a-conf-corr/F-CONF-1-9: an empty marker list fails closed (no
    # vacuous attestation); each marker binds the first occurrence
    # AFTER the previous marker's line — a stale pre-window copy
    # cannot satisfy the chain.
    if [[ "$#" -eq 0 ]]; then
        echo "  ${name}_empty_marker_list"
        return 1
    fi
    for m in "$@"; do
        local line
        line="$(grep -nF "$m" "$log_file" | awk -F: -v p="$prev_line" '$1>p{print $1;exit}' || true)"
        if [[ -z "$line" ]]; then
            echo "  ${name}_marker_missing=$m" 
            ok=0
            continue
        fi
        if [[ "$line" -le "$prev_line" ]]; then
            echo "  ${name}_marker_out_of_order=$m@$line"
            ok=0
        fi
        prev_line="$line"
    done
    # 0 = chain intact, 1 = broken (shell-truthy return convention).
    return $((1 - ok))
}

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

    chain_ok=1
    {
        echo "iter${i}_exit_status=$status"
        if [[ "$status" -eq 124 ]]; then
            echo "iter${i}_timeout_status=timed_out"
        else
            echo "iter${i}_timeout_status=not_timed_out"
        fi
    } >> "$cmd_side"

    for chain in DMAR VBLK E1000; do
        eval "markers=(\"\${${chain}_MARKERS[@]}\")"
        if ! out="$(check_chain "$chain" "$iter_log" "${markers[@]}")"; then
            chain_ok=0
        fi
        if [[ -n "$out" ]]; then
            printf '%s\n' "$out" | sed "s/^  /iter${i}_/" >> "$cmd_side"
        fi
    done

    # Absence checks: no claim denial, no stub failure, and the
    # virtio-blk claim must NOT be disturbed — its corroboration is
    # asserted by the VBLK chain above; a second [loader] claim-failed
    # or a panic/FAIL on either domain breaks the run.
    for bad in \
        "[loader] device claim failed" \
        "E1000_CLAIM_FAIL" \
        "E1000_HANDLE_UNEXPECTED" \
        "VBLK] FAIL" \
        "VBLK_RDI_MISMATCH" \
        "VBLK_DDENV_FAIL"; do
        if grep -qF "$bad" "$iter_log"; then
            chain_ok=0
            echo "iter${i}_unexpected_marker=$(grep -nF "$bad" "$iter_log" | head -n1)" >> "$cmd_side"
        fi
    done

    {
        if [[ "$chain_ok" -eq 1 ]]; then
            echo "iter${i}_marker_chains=present_in_order"
        else
            echo "iter${i}_marker_chains=broken"
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status marker_chains=$([[ $chain_ok -eq 1 ]] && echo OK || echo BROKEN) log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    if [[ "$status" -ne 0 && "$status" -ne 124 && "$overall_status" -eq 0 ]]; then
        overall_status="$status"
    fi
done

{
    echo "timestamp_end=$(date -Iseconds)"
    echo "exit_status=$overall_status"
} >> "$cmd_side"

log "[DONE] sidecar=$cmd_side"
