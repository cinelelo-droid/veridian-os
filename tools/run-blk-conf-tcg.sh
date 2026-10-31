#!/usr/bin/env bash
# run-blk-conf-tcg.sh — BLK-CONF oracle TCG leg (29.2 v1; 30.5 v2):
# the conformance/blk client ELF runs the D3 wire suite — v1's 10
# pinned cases plus 30.5's additive 11 (content-pinned loads, the
# reconnect/foreign-tid epoch legs, adversarial ops, torn-STORE legs)
# — against the live Ring-3 `blk` provider under emulated IOMMU
# (QEMU/TCG). P30-R7: v2 rows append after `device-io`; no v1 row is
# rewritten. 30.5's foreign-tid leg deliberately draws the door's one
# `reason=busy` marker, so the fail-pattern scan carries a count gate
# (exactly one busy per iteration) instead of a bare absence check.
#
# Derived from tools/run-r28-svc-tcg.sh (same kernel milestone triple,
# domain spawn doors, tcg regression chain, --run-root artifact layout,
# sidecar conventions). What changed for 29.2 (DQ-29-2a / P29-R9):
# the client staged as `vfs_server.elf` is conformance/blk-tcg-client —
# not the vfs server. The claims-free spec still mints the
# DOMAIN_SERVICE_* band and suppresses the agent spawn (P26-R8), so
# zero spec-table change is needed; the init `blk-conf-profile`
# feature suppresses the vblk spec's revoke-under-service choreography
# (the real `vfs` never registers on this profile — DQ-29-3 — so the
# choreo has nothing to pace, and the provider door stays live on the
# fresh claim generation for the whole run).
#
# What the run exercises on the emulated intel-iommu, in one boot:
#   * the full 26.7 boot spine (manifest freeze → DMAR join →
#     program-confirm → PHASE3 selftest → broker provision)
#   * P26-R8 suppression of both legacy spawn doors (vblk + vfs)
#   * spawn_driver_domain on the claims spec (vblk): claim ns=PCI_BDF
#     id=0x1800 GENERIC/0x30 → Authority(DEVICE_DMA)@64 + working
#     VirtioDevice handle@65, read-only DDENV via arg0, the
#     DOMAIN_SERVICE_* band minted at 96..102, sync notifs at 67/68
#   * spawn_driver_domain on the claims-free spec (vfs name →
#     blk-conf client): zero requests → no inventory door, no claim
#     window, no Authority; the zero-entry DDENV at DDENV_MAP_VADDR;
#     the DOMAIN_SERVICE_* mint (the client consumes registry@96 and
#     client-EP@99)
#   * vblk domain legs (D1/D2/D3a + own-door ERR taxonomy + write leg)
#     → `blk` registered → provider door serving (the driver then
#     parks at wait-for-VFS_UP — the choreo is suppressed, so no
#     vfs-lookup FAIL and no mid-run revoke)
#   * the BLK-CONF client's own program order: domain-arm (RDI door +
#     zero-entry DDENV) → `blk` OP_LOOKUP on registry@96 → reply-bound
#     HELLO depositing client-EP@99 → the v2 21-case suite → the
#     `[BLK-CONF]` verdict table + verdict=PASS
#   * tcg_driver regression (the full 24.6b chain incl. gen-2 re-bind)
#     unchanged — runs concurrently with the conformance evidence
#   * registry.elf staged (the client resolves `blk` through it; also
#     runs the doomed-client reply test — a deadline lapse firing
#     IPC_TIMEOUT_FIRED is the post-28.3 expected behavior)
#
# The verdict table is extracted from `[BLK-CONF]` serial markers into
# blk-conf-table.txt and diffed against the freshly pinned
# conformance/blk/expected/native-tcg.txt — the TCG leg proves the
# emulated path only (no hardware claims).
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
# 29.2: the blk-conf profile suppresses the vblk spec's svc choreo
# (no real vfs registers) — the dedicated conf profile is the default.
init_features="blk-conf-profile"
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
  tools/run-blk-conf-tcg.sh [options]

Options:
  --features FEATURES   Kernel features (default:
                        r02b-i1-logical-topology,pci-program,iommu-program-confirm
                        — the P26-R6 milestone triple)
  --init-features F     init-crate features (default: blk-conf-profile
                        — the 29.2 dedicated conf profile)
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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/r29-2-blk-conf-tcg.log"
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
    log "=   VeridianOS R29-2 BLK-CONF TCG Builder           ="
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
    # chain + registry.elf (naming server — the client resolves `blk`
    # through it; also runs the doomed-client reply test) +
    # vfs_server.elf — the 29.2 swap (DQ-29-2a): the file under that
    # name is the blk-conf-tcg-client binary, claimed by the
    # claims-free vfs spec (zero spec-table change). llm/vision/
    # vmm_smoke stay absent.
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-r28-5-stage.XXXXXX)"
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

    # 29.2 (DQ-29-2a): stage the BLK-CONF client AS vfs_server.elf —
    # it rides the claims-free vfs spec (P29-R9); the real vfs binary
    # is absent by design on this profile.
    with_rustflags "$AGENT_RUSTFLAGS" \
        cargo build --manifest-path conformance/blk-tcg-client/Cargo.toml --target x86_64-unknown-none --release
    cp "$cargo_target/x86_64-unknown-none/release/blk-conf-tcg-client" "$stage/vfs_server.elf"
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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-r29-2.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-r29-2.XXXXXX.fd)"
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
    blk_disk="${run_root:-target-r29-2}/disks/test_blk.img"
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
    echo "note=TCG emulated-evidence for the 29.2 BLK-CONF oracle leg (conformance client staged as vfs_server.elf on the claims-free spec, reply-bound door wire, svc choreo suppressed); not hardware, not a performance claim"
} > "$cmd_side"

# ── Ordered marker chains ────────────────────────────────────────────
# Four streams, each internally ordered; between-stream interleave is
# scheduler-owned and NOT asserted except where causality forces it —
# the ORDER_PAIRS table below records the cross-stream edges the plan's
# ordered chain names (blk registered before vfs's lookup resolves;
# vfs registered before the client leg can pass; the domain spawn
# before its first serial line). CHAIN_A is the strictly-sequential
# kernel-boot + init program-order spine (one thread: init validates
# the initramfs, then the DRIVER_DOMAINS loop spawns tcg → vblk → vfs
# in table order). CHAIN_B is the vblk domain leg. CHAIN_V is the vfs
# domain's program order. CHAIN_C is the tcg regression — the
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
    "[init] 'vfs_server.elf' claimed by a DRIVER_DOMAINS spec"
    "[loader] Spawning driver domain 'tcg_driver.elf"
    "[init-tcg] choreo thread started"
    # Tear-proof tail for the same reason as "'vfs" below: TCG
    # interleaved the driver's boot-arg print mid-marker (observed at
    # 31.7 iter 2 — "domain '<TCG-DRIVER> boot arg0=…\n
    # virtio_blk_driver.elf'..."), so the marker is the line's tail;
    # the '[init] claimed' line ends `' claimed`, never `'...`.
    "blk_driver.elf'..."
    "[loader] domain service 'blk' plumbed"
    "[init-svc] svc choreo suppressed"
    "[loader] Spawning driver domain 'vfs_server.elf"
    # Prefix-tolerant on purpose: the client's spawn window is noisy
    # (tcg cleanup + SYSCALL warns) and serial tearing split this line
    # mid-print on a green run — "[loader] domain service 'vfs" is the
    # tear-proof head of the single emit.
    "[loader] domain service 'vfs"
)
# NB: "[loader] driver domain spawned successfully!" is per-spawn —
# a first-match chain scan can't name the vfs instance. Its count is
# asserted instead (==3: tcg + vblk + vfs, all spawned).
CHAIN_A_REGISTRY=(
    "[init] Found and spawning 'registry.elf' (Naming Server)..."
    "[REG] reply-failure tolerated: PASS"
)
# CHAIN_B is the vblk domain leg: claim-spawned driver → domain
# evidence legs → the domain's own service session (ERR legs + the
# write leg) → `blk` publication. Under the conf profile the svc
# choreo is suppressed (no real vfs ever registers — DQ-29-3), so the
# chain ends at registration: the driver then parks at
# wait-for-VFS_UP and the provider door keeps serving on the fresh
# claim generation — the BLK-CONF client's traffic is CHAIN_CONF.
CHAIN_B=(
    "[VBLK] boot arg0="
    "VBLK_RDI_MATCH"
    "VBLK_DDENV_CORROBORATED"
    "VBLK_DMA_DOMAIN_CREATED"
    "VBLK_ATTACH_GATED"
    "[D1] driver alive"
    "[D1] queue ready"
    "[VBLK] VBLK_IRQ_ABSENT"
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
)
# CHAIN_CONF is the milestone leg — the BLK-CONF client's own program
# order: alive → domain arm (entry-RDI door + zero-entry DDENV
# corroborate) → `blk` resolved through the minted registry EP (the
# cap-deposit reply) → the verdict line. The per-case verdicts are
# asserted by the pinned-table diff, not the chain scan.
CHAIN_CONF=(
    "[BLK-CONF] alive"
    "[BLK-CONF] domain-arm"
    "[BLK-CONF] blk provider endpoint ok"
    "[BLK-CONF] verdict="
)
# Cross-stream causal edges. Each pair is asserted earlier-later by
# log line number (first match), appended to the sidecar.
ORDER_PAIRS=(
    # the domain's spawn print precedes its thread's first line
    "[loader] Spawning driver domain 'vfs_server.elf|[BLK-CONF] alive"
    # `blk` must be published before the OP_LOOKUP can deposit the door
    "[D3] blk provider registered|[BLK-CONF] blk provider endpoint ok"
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

EXPECTED_TABLE="$project_root/conformance/blk/expected/native-tcg.txt"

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

# Assert marker $a appears strictly before marker $b (first-match line
# numbers) — the cross-stream causality the per-chain scans can't see.
scan_order_pair() {
    local iter="$1" log="$2" pair="$3"
    local a="${pair%%|*}" b="${pair#*|}"
    local la lb
    la="$(grep -nF "$a" "$log" | head -n1 | cut -d: -f1 || true)"
    lb="$(grep -nF "$b" "$log" | head -n1 | cut -d: -f1 || true)"
    if [[ -z "$la" || -z "$lb" ]]; then
        echo "iter${iter}_order_pair_unresolved=${a} -> ${b} (a@${la:-missing} b@${lb:-missing})" >> "$cmd_side"
        return 1
    fi
    if [[ "$la" -lt "$lb" ]]; then
        echo "iter${iter}_order_pair_ok=${a}@${la} -> ${b}@${lb}" >> "$cmd_side"
        return 0
    fi
    echo "iter${iter}_order_pair_violated=${a}@${la} -> ${b}@${lb}" >> "$cmd_side"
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

    a_ok=0; ar_ok=1; b_ok=0; c_ok=0; v_ok=0; p_ok=1
    scan_chain "A" "$i" "$iter_log" "${CHAIN_A[@]}" && a_ok=1 || true
    if [[ "$with_registry" -eq 1 ]]; then
        ar_ok=0
        scan_chain "Ar" "$i" "$iter_log" "${CHAIN_A_REGISTRY[@]}" && ar_ok=1 || true
    fi
    scan_chain "B" "$i" "$iter_log" "${CHAIN_B[@]}" && b_ok=1 || true
    scan_chain "CONF" "$i" "$iter_log" "${CHAIN_CONF[@]}" && v_ok=1 || true
    scan_chain "C" "$i" "$iter_log" "${CHAIN_C[@]}" && c_ok=1 || true

    # The oracle's own evidence: extract every `[BLK-CONF]` line (the
    # kernel's serial prefix is stripped by `.*`) and diff the verdict
    # stream against the freshly pinned native table (29.2 — DQ-29-3:
    # the merged provider's `fresh_provider: true` shape is pinned
    # here, not on the roadmap branch).
    table_out=""
    if [[ "$repeat_n" -eq 1 ]]; then
        table_out="$run_root/blk-conf-table.txt"
    else
        table_out="$run_root/blk-conf-table.r${i}.txt"
    fi
    if [[ -n "$run_root" ]]; then
        sed -n 's/.*\[BLK-CONF\] //p' "$iter_log" | tr -d '\r' > "$table_out"
        if [[ -f "$EXPECTED_TABLE" ]]; then
            if diff -u "$EXPECTED_TABLE" "$table_out" > "$run_root/blk-conf-table.r${i}.diff" 2>&1; then
                echo "iter${i}_blkconf_table=pinned_match" >> "$cmd_side"
            else
                echo "iter${i}_blkconf_table=DIVERGED (see $run_root/blk-conf-table.r${i}.diff)" >> "$cmd_side"
                v_ok=0
            fi
        else
            echo "iter${i}_blkconf_table=unpinned" >> "$cmd_side"
        fi
        if grep -Fxq 'verdict=PASS' "$table_out"; then
            echo "iter${i}_blkconf_verdict=PASS" >> "$cmd_side"
        else
            echo "iter${i}_blkconf_verdict=NOT_PASS" >> "$cmd_side"
            v_ok=0
        fi
    fi
    p_ok=0
    for pair in "${ORDER_PAIRS[@]}"; do
        scan_order_pair "$i" "$iter_log" "$pair" || p_ok=1
    done
    [[ "$p_ok" -eq 0 ]] && echo "iter${i}_order_pairs=all_honored" >> "$cmd_side" || true

    # Fail-pattern scan — absence matters as much as marker presence.
    # VBLK_LEGACY_MODE/VFS_LEGACY_MODE under this profile mean a domain
    # spawn never installed the arm (the whole point of the run);
    # RDI_MISMATCH is a spawn-contract breach; D3_OP_ERR is the wire
    # ERR word — the typed ERR legs prove it arrives ONLY where the
    # leg expects it (the driver FAILs out otherwise). `spawn denied`,
    # `mbx`, `mailbox`, `bridge` are the 28.4/28.5 absence proof: under the
    # claims-free spec the vfs path has no inventory door to deny and
    # no mailbox/bridge transport exists to print.
    # `reason=no-session` would mean the DQ-28-9a single-requester
    # binding fired — every requester here is pinned singleton. The
    # 30.5 exception: `reason=busy` is EXPECTED exactly twice — the
    # 30.5 foreign-tid HELLO leg and the 31.7 foreign-tid CLOSE leg
    # (A-31-BLK v1.1's busy teardown refusal) — so it moved out of
    # this list into a count gate below. The post-exit [#GP] after TCG-DRIVER
    # PASS is the documented process_exit signature, not a failure; an
    # IPC_TIMEOUT_FIRED is the post-28.3 armed-deadline lapse —
    # expected, not a wedge.
    for failpat in "FAIL" "PANIC" "panic" "unhandled" "MISMATCH" "VBLK_LEGACY_MODE" "VFS_LEGACY_MODE" "VBLK_RDI_MISMATCH" "VFS_RDI_MISMATCH" "VFS_DDENV_FAIL" "spawn denied" "spawn deferred" "blk live — spawning" "claim failed" "VBLK_DMA_DOMAIN_CREATE_FAILED" "VBLK_DDENV_FAIL" "re-claim FAILED" "choreo thread provisioning failed" "D3_OP_ERR" "mbx" "mailbox" "bridge" "reason=no-session" "reason=blk-lookup" "reason=blk-hello" "reason=mount" "reason=vfs-register" "reason=vfs-lookup" "reason=blk-register" "reason=svc-i2d-wait" "reason=svc-handle-survived" "reason=svc-dead-probe-not-err" "reason=svc-gen2-handle-dead" "reason=svc-gen2-probe-not-done"; do
        hit="$(grep -nF "$failpat" "$iter_log" | head -n1 || true)"
        if [[ -n "$hit" ]]; then
            echo "iter${i}_fail_pattern=${failpat}:${hit}" >> "$cmd_side"
            # a-conf-corr/F-CONF-1-8: a recorded fail-pattern hit now
            # gates the run — a PANIC/FAIL mid-iteration is a verdict,
            # not a note.
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
    done

    # Slot-level corroboration detail (informational): the claim spec's
    # window must be Authority(DEVICE_DMA)@64 + working handle@65, the
    # driver-created DmaDomain lands at DOMAIN_DMA_EVIDENCE_SLOT=69,
    # the service band is minted at 96..102, the sync notifs at 67/68,
    # and the typed ERR reasons name each rejection leg. The claims-free
    # spec mints NO claim window — `claim delivered` fires exactly
    # twice (tcg gen=1 + vblk gen=2; the choreo's re-claim prints via
    # init-svc, not this marker). vfs's RDI door carries the uniform
    # DDENV_MAP_VADDR; the client leg runs twice (gen-1 + gen-2
    # continuity). The 28.3 lapse evidence rides along: armed/fired
    # IPC deadline markers are the post-fix wire signature.
    for detail in "VBLK_DDENV_CORROBORATED gen=" "handle=65" "dma_auth=64" "VBLK_DMA_DOMAIN_CREATED id=" "slot=69" "00007ffffd000000" "client_ep=" "reason=no-hello" "reason=unknown-op" "reason=oversized-range" "reason=device-io" "[init-svc] re-claim gen=" "[SCHED] IPC_TIMEOUT_ARMED" "[SCHED] IPC_TIMEOUT_FIRED"; do
        line="$(grep -nF "$detail" "$iter_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done
    echo "iter${i}_claim_delivered_count=$(grep -cF "claim delivered" "$iter_log" || true)" >> "$cmd_side"
    busy_n="$(grep -cF 'reason=busy' "$iter_log" || true)"
    if [[ "$busy_n" -eq 2 ]]; then
        echo "iter${i}_busy_gate=exactly_twice" >> "$cmd_side"
    else
        echo "iter${i}_busy_gate=UNEXPECTED count=$busy_n" >> "$cmd_side"
    fi
    echo "iter${i}_blkconf_pass_count=$(grep -cF 'verdict=PASS' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_domain_spawned_count=$(grep -cF "driver domain spawned successfully" "$iter_log" || true)" >> "$cmd_side"

    {
        echo "iter${i}_exit_status=$status"
        if [[ "$status" -eq 124 ]]; then
            echo "iter${i}_timeout_status=timed_out"
        else
            echo "iter${i}_timeout_status=not_timed_out"
        fi
        if [[ "$a_ok" -eq 1 && "$ar_ok" -eq 1 && "$b_ok" -eq 1 && "$v_ok" -eq 1 && "$c_ok" -eq 1 && "$p_ok" -eq 0 ]]; then
            echo "iter${i}_marker_chains=all_present_in_order"
        else
            echo "iter${i}_marker_chains=BROKEN"
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status chains=$([[ $a_ok -eq 1 ]] && echo -n A || echo -n 'A!')$([[ $ar_ok -eq 1 ]] && echo -n R || echo -n 'R!')$([[ $b_ok -eq 1 ]] && echo -n B || echo -n 'B!')$([[ $v_ok -eq 1 ]] && echo -n V || echo -n 'V!')$([[ $c_ok -eq 1 ]] && echo -n C || echo -n 'C!')$([[ $p_ok -eq 0 ]] && echo -n P || echo -n 'P!') log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    if [[ "$status" -ne 0 && "$status" -ne 124 && "$overall_status" -eq 0 ]]; then
        overall_status="$status"
    fi
done

{
    echo "timestamp_end=$(date -Iseconds)"
    echo "exit_status=$overall_status"
} >> "$cmd_side"

log "[DONE] sidecar=$cmd_side"
