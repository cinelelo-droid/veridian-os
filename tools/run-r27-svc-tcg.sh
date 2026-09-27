#!/usr/bin/env bash
# run-r27-svc-tcg.sh — Phase 27.5 service evidence: the claim-spawned
# vblk domain serving the `blk` block service end-to-end under the
# claim model + emulated IOMMU (QEMU/TCG).
#
# Derived from tools/run-r26-milestone-tcg.sh (same kernel milestone
# triple, domain spawn doors, tcg regression chain, --run-root artifact
# layout, sidecar conventions). The G3 data pattern is replaced by the
# deterministic D1 image (tools/build_d1_disk.py) — the service chain
# needs a real filesystem (VRD1FS) with named files.
#
# What the run exercises on the emulated intel-iommu, in one boot:
#   * the full 26.7 boot spine (manifest freeze → DMAR join →
#     program-confirm → PHASE3 selftest → broker provision)
#   * P26-R8 suppression of the legacy SYS_VIRTIO_BIND spawn
#   * spawn_driver_domain: claim ns=PCI_BDF id=0x1800 GENERIC/0x30 →
#     Authority(DEVICE_DMA)@64 + working VirtioDevice handle@65,
#     read-only DDENV via arg0, the 27.3 service band minted at
#     DOMAIN_SERVICE_* (registry copy@96, service EP@97, provider
#     TCB@98, client EP@99), and the 27.5 sync notifs at 67/68
#   * driver (storage-d1): VBLK_RDI_MATCH → VBLK_DDENV_CORROBORATED →
#     VBLK_DMA_DOMAIN_CREATED → VBLK_ATTACH_GATED → the D1/D2/D3a
#     legs → domain service role on the claim handle: provider thread
#     → own-door session (no-hello / unknown-op / oversized-range ERR
#     legs + the write leg) → `blk` registered via the minted
#     registry EP → VFS_UP pacing → vfs client leg PASS
#   * DQ-27-6 stretch: revoke-under-service — init's svc choreo
#     revokes the claim anchor while the service is live; the driver
#     observes dead caps (handle dead + typed device-io ERR on the
#     door), init re-claims at a fresh generation, and service
#     continuity resumes with a second vfs client leg
#   * vfs_server paced by the choreo (spawned only after `blk` is
#     published — its bounded lookup can't outlast the evidence legs):
#     OP_LOOKUP blk → mount through the provider → OP_REGISTER vfs →
#     the driver's OPEN/READ/CLOSE on multisector.bin
#   * tcg_driver regression (the full 24.6b chain incl. gen-2 re-bind)
#     unchanged — runs concurrently with the service evidence
#   * registry.elf + vfs_server.elf staged unconditionally (the chain
#     requires both)
#
# TCG only — no KVM claims. Timeout-124 is the designed exit for a
# userspace-booted run (the guest idles in init after evidence markers).
#
# QEMU version note: `dma-translation` is a ≥7.x property; QEMU 6.2 has
# no such switch — DMA translation is unconditional under GCMD.TE
# there. The script probes the property list and adds
# dma-translation=on only when the build advertises it (25.11 rule).
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

# Debug kernel builds overflow the BSP stack in install_from_madt
# (PHASE2_STATE.call_once path — wiring.rs cites the S7-BLOCKER), so
# the fixture defaults to release; the driver ELFs are always release
# (dev-profile exceeds the bootstrap-untyped headroom).
build_mode="release"
memory_mib=256
smp=1
timeout_s=360
repeat_n=1
kernel_features="r02b-i1-logical-topology,pci-program,iommu-program-confirm"
init_features=""
virtio_blk=1
with_registry=1
intremap=1
log_path=""
esp_dir=""
run_root="${RUN_ROOT:-}"
skip_build=0
display_none=1
qemu_bin="qemu-system-x86_64"

usage() {
    cat <<'USAGE'
Usage:
  tools/run-r27-svc-tcg.sh [options]

Options:
  --features FEATURES   Kernel features (default:
                        r02b-i1-logical-topology,pci-program,iommu-program-confirm
                        — the P26-R6 milestone triple)
  --init-features F     init-crate features
  --virtio-blk 0|1      Attach virtio-blk-pci device (default: 1)
  --with-registry       Stage registry.elf — runs the Phase-11.4
                        doomed-client reply test (default: ON — the a1
                        wedge fix is merged; a wedge here is a finding)
  --no-registry         Do not stage registry.elf (breaks the service
                        chain — `blk`/`vfs` publish through it)
  --intremap 0|1        Pass intremap=on to intel-iommu (default: 1).
                        With IR enabled the kernel arms the QI ring
                        (M-2). 0 reproduces the IR-absent posture
                        every prior TCG lane ran under.
  --smp N               QEMU -smp N (default: 1 — TCG cannot do SMP>1)
  --repeat N            Number of boot iterations (default: 1)
  --timeout SECONDS     External timeout per iteration (default: 360)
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
        --init-features) init_features="${2:?}"; shift 2 ;;
        --virtio-blk) virtio_blk="${2:?}"; shift 2 ;;
        --with-registry) with_registry=1; shift ;;
        --no-registry) with_registry=0; shift ;;
        --intremap) intremap="${2:?}"; shift 2 ;;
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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/r27-svc-tcg.log"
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
    log "=   VeridianOS R27-5 Service TCG Evidence Builder  ="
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

    # Initramfs: virtio_blk_driver.elf (storage-d1 profile — spawned
    # via DRIVER_DOMAINS; the claim path is the only device-delivery
    # door under P26-R8) + tcg_driver.elf for the 24.6b regression
    # chain + registry.elf (naming server — the service chain needs
    # it; also runs the doomed-client reply test) + vfs_server.elf
    # (the service consumer — spawned by init's svc choreo on `blk`
    # publication). llm/vision/vmm_smoke stay absent.
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-r27-5-stage.XXXXXX)"
    else
        mkdir -p "$stage"
    fi

    local tar_entries=()
    with_rustflags "$AGENT_RUSTFLAGS" \
        cargo build --bin virtio-blk-driver --manifest-path crates/virtio-blk-driver/Cargo.toml --target x86_64-unknown-none --release --features storage-d1
    cp "$cargo_target/x86_64-unknown-none/release/virtio-blk-driver" "$stage/virtio_blk_driver.elf"
    tar_entries+=(virtio_blk_driver.elf)

    with_rustflags "$AGENT_RUSTFLAGS" \
        cargo build -p tcg_driver --target x86_64-unknown-none --release
    cp "$cargo_target/x86_64-unknown-none/release/tcg_driver" "$stage/tcg_driver.elf"
    tar_entries+=(tcg_driver.elf)

    if [[ "$with_registry" -eq 1 ]]; then
        with_rustflags "$AGENT_RUSTFLAGS" \
            cargo build -p registry --target x86_64-unknown-none --release
        cp "$cargo_target/x86_64-unknown-none/release/registry" "$stage/registry.elf"
        tar_entries+=(registry.elf)
    fi

    with_rustflags "$AGENT_RUSTFLAGS" \
        cargo build -p vfs_server --target x86_64-unknown-none --release
    cp "$cargo_target/x86_64-unknown-none/release/vfs_server" "$stage/vfs_server.elf"
    tar_entries+=(vfs_server.elf)

    # wave-a-c4: the tcg/svc/pt choreo threads run inside the bootcheck
    # domain now — stage `bootcheck.elf` so the moved band produces its
    # markers ([init-tcg]/[init-svc]/[init-pt] print from bootcheck's
    # root; init's hooks only record the doorbell mask).
    with_rustflags "$AGENT_RUSTFLAGS" \
        cargo build -p bootcheck --target x86_64-unknown-none --release
    cp "$cargo_target/x86_64-unknown-none/release/bootcheck" "$stage/bootcheck.elf"
    tar_entries+=(bootcheck.elf)

    (cd "$stage" && tar --format=ustar -cf initramfs.tar "${tar_entries[@]}")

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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-r27-5.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-r27-5.XXXXXX.fd)"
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

# intel-iommu device line (25.11 rule): `dma-translation` exists only on
# QEMU ≥7.x — an opt-out for IR-only mode, so setting it on is a no-op
# but passed for explicitness when advertised. On 6.2 the property does
# not exist and DMA translation is unconditional under GCMD.TE;
# intremap is passed explicitly on every build (the QEMU default is
# "auto"→on, not off): =on exercises the IRTA/SIRTP/IRE leg; =off
# keeps the unit IR-absent.
iommu_props=""
if [[ "$intremap" == "1" ]]; then iommu_props="intremap=on"; else iommu_props="intremap=off"; fi
if "$qemu_bin" -device intel-iommu,help 2>&1 | grep -q "dma-translation"; then
    [[ -n "$iommu_props" ]] && iommu_props="dma-translation=on,$iommu_props" || iommu_props="dma-translation=on"
fi
iommu_device="intel-iommu"
[[ -n "$iommu_props" ]] && iommu_device="intel-iommu,${iommu_props}"

# Block backend: the deterministic D1 image (VRD1FS superblock +
# hello.txt/about.txt/multisector.bin read-only + scratch.bin
# writable) — the service chain's mount/read/write legs need real
# files, not the G3 pattern. QEMU keeps virtio's dma_as on
# address_space_memory unless iommu_platform is explicitly enabled —
# VIRTIO_F_IOMMU_PLATFORM negotiation alone does not route DMA through
# the vIOMMU.
blk_img_args=()
blk_disk=""
if [[ "$virtio_blk" -eq 1 ]]; then
    blk_disk="${run_root:-target-r27-5}/disks/test_blk.img"
    mkdir -p "$(dirname "$blk_disk")"
    python3 tools/build_d1_disk.py "$blk_disk"
    blk_img_args=(-drive "file=$blk_disk,if=none,id=testdrv,format=raw" -device "virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on")
fi

# TCG software emulation (-accel tcg -cpu max), BSP-only — TCG refuses
# to expose invtsc under -smp>1 so the fixture is pinned to -smp 1.
#
# The declared TCG test device (ns=1 id=0, Generic(0x10)) names ISA
# line 5. QEMU has no built-in GSI-5 source, so the fixture attaches
# an isa-serial at 0x3e8/irq=5: init's choreography thread toggles the
# UART IER (THR-empty interrupt is pending at reset) to produce a real
# rising edge on GSI 5 through the machine's IOAPIC — vector 37,
# mask-on-arrival, notification delivery, IRQ_ACK re-arm. The device is
# ISA — it consumes no PCI slot, so the virtio-blk auto-assign keeps
# the claimed 00:03.0 BDF (asserted by the PCI-listing marker).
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
    -chardev "null,id=tcgirq"
    -device "isa-serial,iobase=0x3e8,irq=5,chardev=tcgirq"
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
log "[QEMU] log=$log_path timeout=${timeout_s}s features=$kernel_features smp=$smp repeat=$repeat_n registry=$with_registry"

cmd_side="${log_path%.log}.cmd.txt"
cpu_model="$(lscpu 2>/dev/null | sed -n 's/^Model name:[[:space:]]*//p' | head -n 1)"
load_avg="$(uptime 2>/dev/null)"
{
    echo "timestamp_start=$(date -Iseconds)"
    echo "features=$kernel_features"
    echo "init_features=$init_features"
    echo "virtio_blk=$virtio_blk"
    echo "registry=$with_registry"
    echo "smp=$smp"
    echo "timeout_s=$timeout_s"
    echo "repeat=$repeat_n"
    echo "qemu_version=$("$qemu_bin" --version | head -n 1)"
    echo "iommu_device=$iommu_device"
    echo "disk_sha256=$(if [[ -n "$blk_disk" ]]; then sha256sum "$blk_disk" | awk '{print $1}'; else echo none; fi)"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci iommu_platform=on, isa-serial@0x3e8 irq=5)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for the 27.5 service step (claim-spawned blk service + revoke-under-service stretch + emulated IOMMU); not hardware, not a performance claim"
} > "$cmd_side"

# ── Ordered marker chains ────────────────────────────────────────────
# Three streams, each internally ordered; between-stream interleave is
# scheduler-owned and intentionally NOT asserted. CHAIN_A is the
# strictly-sequential kernel-boot + init program-order spine (one
# thread: init spawns tcg, starts its choreo thread, then spawns
# virtio-blk). CHAIN_B is the vblk domain leg (driver prints are
# sequential; the PHASE4 revoke tail is the kernel's response to the
# roundtrip verdict syscall). CHAIN_C is the tcg regression — the
# init↔driver notification ping-pong forces this exact order.
CHAIN_A=(
    "[ACPI] probe complete"
    "[R02BI1] DMAR parsed"
    "[R02BI1] topology frozen"
    "[PHASE2] platform manifest frozen"
        "[PHASE2] device broker initialized"
    "[R02A1] OBSERVE_BEFORE_SMP"
    "[PCI] device bdf=0000:00:03.0"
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
    "[init] Initramfs loaded successfully at ring 3!"
    "[init] 'virtio_blk_driver.elf' claimed by a DRIVER_DOMAINS spec"
    "[loader] Spawning driver domain 'tcg_driver.elf"
    "[init-tcg] choreo thread started"
    "[loader] Spawning driver domain 'virtio_blk_driver.elf"
    "[init-svc] choreo thread started"
    "[init] 'vfs_server.elf' spawn deferred to 'blk' publication"
)
CHAIN_A_REGISTRY=(
    "[init] Found and spawning 'registry.elf' (Naming Server)..."
    "[REG] reply-failure tolerated: PASS"
)
# CHAIN_B is the 27.5 service leg: claim-spawned driver → domain
# evidence legs → the domain's own service session (ERR legs + the
# write leg) → `blk` publication → choreo-paced vfs spawn → vfs mount
# through the provider → `vfs` registered → client read PASS → the
# DQ-27-6 revoke-under-service window → gen-2 re-claim → continuity.
# Every link is causally forced: init-svc prints follow the driver's
# D2I signals; driver svc prints follow the choreo's I2D signals.
CHAIN_B=(
    "[VBLK] boot arg0="
    "VBLK_RDI_MATCH"
    "VBLK_DDENV_CORROBORATED"
    "VBLK_DMA_DOMAIN_CREATED"
    "VBLK_ATTACH_GATED"
    "[D1] driver alive"
    "[D1] queue ready"
    "[VBLK] VBLK_IRQ"
    "[D1] blk status ok"
    "[D1] superblock magic VRD1FS"
    "[D1] VFS mount ok"
    "[D1] VFS read"
    "[D2] write+readback: PASS"
    "[D3] multisector stream: PASS"
    "[D3] domain service role on claim handle"
    "[D3] provider thread started"
    "[D3] ERR leg no-hello: PASS"
    "[D3] ERR leg unknown-op: PASS"
    "[D3] ERR leg oversized-range: PASS"
    "[D3] write leg via blk: PASS"
    "[D3] blk provider registered"
    "[init-svc] blk live — spawning vfs_server.elf (paced)"
    "[VFS] alive"
    "[VFS] blk provider endpoint ok"
    "[D3] vfs server: mount ok"
    "[init-svc] vfs registered"
    "[D3] client read via server: PASS"
    "[D3] svc legs done"
    "[init-svc] anchor revoked"
    "[D3] svc revoke window open"
    "[D3] svc probe: claim handle dead"
    "reason=device-io"
    "[D3] svc probe: dead-window door ERR: PASS"
    "[init-svc] re-claim gen="
    "[D3] svc re-claim gen="
    "[D3] svc probe: gen-2 handle live"
    "[D3] svc probe: gen-2 door PASS"
    "[D3] service continuity resumed gen="
    "[init-svc] service continuity confirmed; choreography complete"
)
CHAIN_C=(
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
    "irq bound gen=2"
    "gen2 caps live"
    "irq fired gen=2"
    "choreography complete"
    "irq notified gen2"
    "irq acked gen2"
    "TCG-DRIVER] PASS"
)

# Assert every marker present AND in order; append findings to the
# sidecar. Returns 0 on a clean chain.
scan_chain() {
    local name="$1" iter="$2" log="$3"; shift 3
    local prev_line=0 chain_ok=1 m line
    # a-conf-corr/F-CONF-1-9: an empty marker list fails closed (no
    # vacuous attestation); each marker binds the first occurrence
    # AFTER the previous marker's line — a stale pre-window copy
    # cannot satisfy the chain.
    if [[ "$#" -eq 0 ]]; then
        echo "iter${iter}_chain${name}_empty_marker_list" >> "$cmd_side"
        return 1
    fi
    for m in "$@"; do
        line="$(grep -nF "$m" "$log" | awk -F: -v p="$prev_line" '$1>p{print $1;exit}' || true)"
        if [[ -z "$line" ]]; then
            echo "iter${iter}_chain${name}_marker_missing=$m" >> "$cmd_side"
            chain_ok=0
            continue
        fi
        if [[ "$line" -le "$prev_line" ]]; then
            echo "iter${iter}_chain${name}_marker_out_of_order=$m@$line" >> "$cmd_side"
            chain_ok=0
        fi
        prev_line="$line"
    done
    if [[ "$chain_ok" -eq 1 ]]; then
        echo "iter${iter}_chain${name}=present_in_order" >> "$cmd_side"
        return 0
    fi
    echo "iter${iter}_chain${name}=broken" >> "$cmd_side"
    return 1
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

    a_ok=0; ar_ok=1; b_ok=0; c_ok=0
    scan_chain "A" "$i" "$iter_log" "${CHAIN_A[@]}" && a_ok=1 || true
    if [[ "$with_registry" -eq 1 ]]; then
        ar_ok=0
        scan_chain "Ar" "$i" "$iter_log" "${CHAIN_A_REGISTRY[@]}" && ar_ok=1 || true
    fi
    scan_chain "B" "$i" "$iter_log" "${CHAIN_B[@]}" && b_ok=1 || true
    scan_chain "C" "$i" "$iter_log" "${CHAIN_C[@]}" && c_ok=1 || true

    # Fail-pattern scan — absence matters as much as marker presence.
    # VBLK_LEGACY_MODE under this profile means the domain claim never
    # installed (the whole point of the run); RDI_MISMATCH is a
    # spawn-contract breach; D3_OP_ERR is the wire ERR word — the
    # typed ERR legs prove it arrives ONLY where the leg expects it
    # (the driver FAILs out otherwise). The post-exit [#GP] after
    # TCG-DRIVER PASS is the documented process_exit signature, not a
    # failure.
    for failpat in "FAIL" "PANIC" "panic" "unhandled" "MISMATCH" "VBLK_LEGACY_MODE" "VBLK_RDI_MISMATCH" "spawn denied" "claim failed" "VBLK_DMA_DOMAIN_CREATE_FAILED" "VBLK_DDENV_FAIL" "re-claim FAILED" "choreo thread provisioning failed" "D3_OP_ERR" "reason=blk-register" "reason=vfs-lookup" "reason=svc-i2d-wait" "reason=svc-handle-survived" "reason=svc-dead-probe-not-err" "reason=svc-gen2-handle-dead" "reason=svc-gen2-probe-not-done"; do
        hit="$(grep -nF "$failpat" "$iter_log" | head -n1 || true)"
        if [[ -n "$hit" ]]; then
            echo "iter${i}_fail_pattern=${failpat}:${hit}" >> "$cmd_side"
            # a-conf-corr/F-CONF-1-8: a recorded fail-pattern hit now
            # gates the run — a PANIC/FAIL mid-iteration is a verdict,
            # not a note.
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
    done

    # Slot-level corroboration detail (informational): the spec window
    # must be Authority(DEVICE_DMA)@64 + working handle@65, the
    # driver-created DmaDomain lands at handle+1 (66), the service
    # band is minted at 96..99, the sync notifs at 67/68, and the
    # typed ERR reasons name each rejection leg.
    for detail in "VBLK_DDENV_CORROBORATED gen=" "handle=65" "dma_auth=64" "VBLK_DMA_DOMAIN_CREATED id=" "slot=69" "reason=no-hello" "reason=unknown-op" "reason=oversized-range" "reason=device-io" "[init-svc] re-claim gen="; do
        line="$(grep -nF "$detail" "$iter_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done

    {
        echo "iter${i}_exit_status=$status"
        if [[ "$status" -eq 124 ]]; then
            echo "iter${i}_timeout_status=timed_out"
        else
            echo "iter${i}_timeout_status=not_timed_out"
        fi
        if [[ "$a_ok" -eq 1 && "$ar_ok" -eq 1 && "$b_ok" -eq 1 && "$c_ok" -eq 1 ]]; then
            echo "iter${i}_marker_chains=all_present_in_order"
        else
            echo "iter${i}_marker_chains=BROKEN"
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status chains=$([[ $a_ok -eq 1 ]] && echo -n A || echo -n 'A!')$([[ $ar_ok -eq 1 ]] && echo -n R || echo -n 'R!')$([[ $b_ok -eq 1 ]] && echo -n B || echo -n 'B!')$([[ $c_ok -eq 1 ]] && echo -n C || echo -n 'C!') log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    if [[ "$status" -ne 0 && "$status" -ne 124 && "$overall_status" -eq 0 ]]; then
        overall_status="$status"
    fi
done

{
    echo "timestamp_end=$(date -Iseconds)"
    echo "exit_status=$overall_status"
} >> "$cmd_side"

log "[DONE] sidecar=$cmd_side"
