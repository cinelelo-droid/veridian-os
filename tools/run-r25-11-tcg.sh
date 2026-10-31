#!/usr/bin/env bash
# run-r25-11-tcg.sh — Phase 25.11 / R0.7 Intel VT-d emulated evidence
# runner (QEMU/TCG).
#
# Derived from tools/run-phase4-virtio.sh (virtio-blk + ring-3 driver
# staging, iommu_platform plumbing) and tools/run-r24-6b-tcg.sh (TCG
# accel, release-default build, marker-chain sidecar conventions).
#
# What the run exercises end-to-end on the emulated intel-iommu:
#   * DMAR-driven discovery + per-unit CAP/ECAP cached snapshot
#     (VtdUnitCaps fields serial-logged by probe_unit_caps)
#   * fail-closed root/context programming: RTADDR write → GCMD.SRTP →
#     GSTS.RTPS poll → boot_setup InvalidatePlan (global IOTLB+context,
#     the §5.5 boot exception) → FRCD clear
#   * interrupt remapping: IRTA → GCMD.SIRTP → GSTS.IRTPS → GCMD.IRE →
#     GSTS.IES (ECAP.IR-gated)
#   * GCMD.TE → GSTS.TES (only under iommu-program-confirm; otherwise the
#     dry-run marker proves TE was never requested)
#   * iommu::selftest translation roundtrip: domain → map_iova → SLPT
#     leaf PTE readback (verify_domain_translation-style) → unmap+flush
#     → post-unmap not-present
#   * production drain_faults() pass at program epilogue
#   * pci-program device attach: virtio-blk broker provision, scope-exact
#     unit, context entry + IRTE programming
#   * ring-3 virtio-blk driver: virtio_dma_map (IOVA→HPA SLPT entries),
#     queue arm, doorbell → REAL device DMA through the emulated IOMMU,
#     round-trip data verified by both driver and kernel
#   * revoke_device deterministic fault probe: doorbell the armed queue
#     after unmap+flush → QEMU records FSTS/FRCD → nonzero_fault_snapshot
#     → drain_faults() consumes the record (FRCD read → context
#     quarantine → scoped invalidate → F release → W1C ack)
#
# TCG only — no KVM claims. Timeout-124 is the designed exit for a
# userspace-booted run (the guest idles in init after evidence markers).
#
# QEMU version note: `dma-translation` is a ≥7.x property (opt-out for
# IR-only mode); QEMU 6.2 has no such switch — DMA translation is
# unconditional under GCMD.TE there. The script probes the property list
# and adds dma-translation=on only when the build advertises it.
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

# Debug kernel builds overflow the BSP stack in install_from_madt
# (PHASE2_STATE.call_once path — the 24.6b lane hit this), and the
# virtio driver must be release anyway (bootstrap-untyped headroom).
build_mode="release"
memory_mib=256
smp=1
timeout_s=240
repeat_n=1
kernel_features="pci-program,iommu-program-confirm"
init_features=""
virtio_blk=1
with_virtio_driver=1
log_path=""
esp_dir=""
run_root="${RUN_ROOT:-}"
skip_build=0
display_none=1
qemu_bin="qemu-system-x86_64"

usage() {
    cat <<'USAGE'
Usage:
  tools/run-r25-11-tcg.sh [options]

Options:
  --features FEATURES   Kernel features (default: pci-program,iommu-program-confirm)
  --init-features F     init-crate features
  --virtio-blk 0|1      Attach virtio-blk-pci device (default: 1)
  --no-virtio-driver    Do not build/stage crates/virtio-blk-driver
                        (default: staged — needed for the fault probe)
  --smp N               QEMU -smp N (default: 1 — TCG cannot do SMP>1)
  --repeat N            Number of boot iterations (default: 1)
  --timeout SECONDS     External timeout per iteration (default: 240)
  --memory MiB          QEMU RAM (default: 256)
  --log PATH            Serial log base path (required unless RUN_ROOT set)
  --esp DIR             Temporary ESP directory (required unless RUN_ROOT set)
  --run-root DIR        Artifact root; defaults log/esp/ovmf under it
  --skip-build          Reuse already-built ESP contents
  --debug               Debug build for kernel/init (default: release)
  --show-display        Do not pass -display none
USAGE
}

log() { printf '%s\n' "$*"; }
die() { printf '[ERROR] %s\n' "$*" >&2; exit 1; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        --features) kernel_features="${2:?}"; shift 2 ;;
        --virtio-blk) virtio_blk="${2:?}"; shift 2 ;;
        --no-virtio-driver) with_virtio_driver=0; shift ;;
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
[[ "$smp" == "1" ]] || die "TCG fixture is pinned to -smp 1"

export PATH="$PATH:$HOME/.cargo/bin"
command -v cargo >/dev/null || die "cargo not found"
command -v rustc >/dev/null || die "rustc not found"
command -v "$qemu_bin" >/dev/null || die "qemu-system-x86_64 not found"
command -v timeout >/dev/null || die "timeout not found"
command -v tar >/dev/null || die "tar not found"
command -v uname >/dev/null || die "uname not found"
command -v lscpu >/dev/null || die "lscpu not found"
command -v uptime >/dev/null || die "uptime not found"

if [[ -n "$run_root" ]]; then
    mkdir -p "$run_root"/{logs,esp,ovmf,disks}
    [[ -n "$esp_dir" ]] || esp_dir="$run_root/esp"
    [[ -n "$log_path" ]] || log_path="$run_root/logs/r25-11-tcg.log"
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
    log "=  VeridianOS R25-11 VT-d TCG Evidence Builder   ="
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

    # Only virtio_blk_driver.elf is staged — the minimal initramfs rule
    # from the 24.6b lane applies: registry/llm/vision are unrelated to
    # the VT-d path and the Phase-11.4 registry reply test has a known
    # wedge profile; init falls through the not-found lines. The driver
    # ELF is the payload this lane needs (queue arm + doorbell + data).
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-r25-11-stage.XXXXXX)"
    else
        mkdir -p "$stage"
    fi

    local tar_entries=()
    if [[ "$with_virtio_driver" -eq 1 ]]; then
        with_rustflags "$AGENT_RUSTFLAGS" \
            cargo build --bin virtio-blk-driver --manifest-path crates/virtio-blk-driver/Cargo.toml --target x86_64-unknown-none --release
        cp "$cargo_target/x86_64-unknown-none/release/virtio-blk-driver" "$stage/virtio_blk_driver.elf"
        tar_entries+=(virtio_blk_driver.elf)
    fi
    if [[ "${#tar_entries[@]}" -eq 0 ]]; then
        (cd "$stage" && tar --format=ustar -cf initramfs.tar --files-from /dev/null)
    else
        (cd "$stage" && tar --format=ustar -cf initramfs.tar "${tar_entries[@]}")
    fi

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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-r25-11.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-r25-11.XXXXXX.fd)"
    fi

    local code="" vars=""
    for candidate in /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd; do
        [[ -r "$candidate" ]] && code="$candidate" && break
    done
    for candidate in /usr/share/OVMF/OVMF_VARS_4M.fd /usr/share/OVMF_VARS.fd; do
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

# intel-iommu device line. `dma-translation` exists only on QEMU ≥7.x —
# there it is an opt-out for IR-only mode, so setting it on is a no-op
# but we still pass it for explicitness when advertised. On 6.2 the
# property does not exist and DMA translation is unconditional under
# GCMD.TE; intremap=on is passed on every build so the IRTA/SIRTP/IRE
# leg is exercised deterministically.
iommu_props="intremap=on"
if "$qemu_bin" -device intel-iommu,help 2>&1 | grep -q "dma-translation"; then
    iommu_props="dma-translation=on,intremap=on"
fi
iommu_device="intel-iommu,${iommu_props}"

# Dummy block backend with the G3 data pattern pre-filling the read
# sector the driver verifies.
blk_img_args=()
blk_disk=""
if [[ "$virtio_blk" -eq 1 ]]; then
    blk_disk="${run_root:-target-r25-11}/disks/test_blk.img"
    mkdir -p "$(dirname "$blk_disk")"
    if [[ ! -f "$blk_disk" ]]; then
        dd if=/dev/zero of="$blk_disk" bs=1M count=1 status=none
    fi
    if [[ "$with_virtio_driver" -eq 1 ]]; then
        # Deterministic data pattern for the verified round-trip
        # (shared::g3_contract — same as run-phase4-virtio.sh).
        printf 'VERIDIAN-G3-DMA:' | dd of="$blk_disk" bs=1 seek=0 conv=notrunc status=none
    fi
    # QEMU keeps virtio's dma_as on address_space_memory unless the
    # device property is explicitly enabled; VIRTIO_F_IOMMU_PLATFORM
    # negotiation alone does not route DMA through the vIOMMU.
    blk_img_args=(-drive "file=$blk_disk,if=none,id=testdrv,format=raw" -device "virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on")
fi

# TCG software emulation (-accel tcg -cpu max), BSP-only.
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
    -drive "format=raw,file=fat:rw:$esp_dir"
)
qemu_args+=("${blk_img_args[@]}")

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
    echo "virtio_blk=$virtio_blk"
    echo "virtio_driver=$with_virtio_driver"
    echo "smp=$smp"
    echo "timeout_s=$timeout_s"
    echo "repeat=$repeat_n"
    echo "qemu_version=$("$qemu_bin" --version | head -n 1)"
    echo "iommu_device=$iommu_device"
    echo "disk_sha256=$(if [[ -n "$blk_disk" ]]; then sha256sum "$blk_disk" | awk '{print $1}'; else echo none; fi)"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for the R0.7 VT-d path; not hardware, not a performance claim"
} > "$cmd_side"

# Ordered serial-marker chain. CONFIRM = TE asserted + selftest +
# virtio attach + driver DMA + induced fault + drain. DRY = discovery +
# blocked programming without TE (program-dry profile).
CONFIRM_MARKERS=(
    "[IOMMU] program start confirm_te=true"
    "[IOMMU][VT-d] caps segment=0"
    "[IOMMU][VT-d] prepared Root table segment=0"
    "[IOMMU][VT-d] program start unit=0"
    "[IOMMU][VT-d] cap="
    "[IOMMU][VT-d] root table address written"
    "[IOMMU][VT-d] root table pointer accepted"
    "[IOMMU][VT-d] context+iotlb invalidation ok"
    "[IOMMU][VT-d] faults cleared"
    "[IOMMU][VT-d] translation enable requested"
    "[IOMMU][VT-d] translation enabled"
    "[IOMMU] program complete dry_run=false te_enabled_units=1"
    "[PHASE3] iommu self-test start"
    "[PHASE3] iommu roundtrip map ok"
    "[PHASE3] iommu roundtrip readback ok"
    "[PHASE3] iommu roundtrip unmap+flush ok"
    "[PHASE3] iommu roundtrip post-unmap fail-closed ok"
    "[PHASE3] iommu roundtrip PASS"
    "[PHASE3] iommu fault-path PASS"
    "[IOMMU] drain pass post-program"
    "[PHASE4] broker provisioned virtio-blk"
    "[PHASE4] single round-trip PASS"
    "[PHASE4] revoke unmap+flush complete"
    "[PHASE4] iommu fault verified reason=dma-to-unmapped-iova"
    "[IOMMU] drain pass post-revoke"
    "[PHASE4] clean shutdown / revocation PASS"
)
DRY_MARKERS=(
    "[IOMMU] program start confirm_te=false"
    "[IOMMU][VT-d] caps segment=0"
    "[IOMMU][VT-d] prepared Root table segment=0"
    "[IOMMU][VT-d] program start unit=0"
    "[IOMMU][VT-d] cap="
    "[IOMMU][VT-d] dry-run complete, TE not enabled"
    "[IOMMU] program complete dry_run=true"
    "[IOMMU] drain pass post-program"
)
SMOKE_MARKERS=(
    "[IOMMU] smoke start"
    "[IOMMU] DMAR found phys="
    "[IOMMU][VT-d] DRHD segment=0"
    "[IOMMU][VT-d] prepared Root table segment=0"
    "[IOMMU] backend=IntelVtd units=1"
    "[IOMMU] default policy=blocked"
    "[IOMMU] smoke read-only complete"
)

MARKERS=()
if [[ ",${kernel_features}," == *",iommu-program-confirm,"* ]]; then
    MARKERS=("${CONFIRM_MARKERS[@]}")
elif [[ ",${kernel_features}," == *",iommu-program,"* ]]; then
    MARKERS=("${DRY_MARKERS[@]}")
elif [[ ",${kernel_features}," == *",iommu-smoke,"* ]]; then
    MARKERS=("${SMOKE_MARKERS[@]}")
fi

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

    # Marker scan: every marker present AND in order (24.6b convention —
    # scan results land in the sidecar; exit status stays the raw run's).
    prev_line=0
    chain_ok=1
    # a-conf-corr/F-CONF-1-9: an empty marker list fails closed; each
    # marker binds the first occurrence AFTER the previous one.
    if [[ "${#MARKERS[@]}" -eq 0 ]]; then
        chain_ok=0
        echo "iter${i}_empty_marker_list" >> "$cmd_side"
    fi
    for m in "${MARKERS[@]}"; do
        line="$(grep -nF "$m" "$iter_log" | awk -F: -v p="$prev_line" '$1>p{print $1;exit}')"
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
    for failpat in "FAIL" "panic" "unhandled"; do
        hit="$(grep -nF "$failpat" "$iter_log" | head -n1 || true)"
        if [[ -n "$hit" ]]; then
            echo "iter${i}_fail_pattern=${failpat}:${hit}" >> "$cmd_side"
            # a-conf-corr/F-CONF-1-8: a recorded fail-pattern hit now
            # gates the run — a PANIC/FAIL mid-iteration is a verdict,
            # not a note.
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
    done

    {
        echo "iter${i}_exit_status=$status"
        if [[ "$status" -eq 124 ]]; then
            echo "iter${i}_timeout_status=timed_out"
        else
            echo "iter${i}_timeout_status=not_timed_out"
        fi
        if [[ "${#MARKERS[@]}" -gt 0 ]]; then
            if [[ "$chain_ok" -eq 1 ]]; then
                echo "iter${i}_marker_chain=present_in_order"
            else
                echo "iter${i}_marker_chain=broken"
            fi
        else
            echo "iter${i}_marker_chain=not_applicable"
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
