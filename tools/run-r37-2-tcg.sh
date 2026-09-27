# run-r37-2-tcg.sh — Phase 37.2 TCG leg: the containment milestone
# (plan row 37.2 — THE milestone) — the forced-fault leg on a
# live-attached domain on the 37.1-landed `[P37-FAULT]` delivered
# chain. Same fixture and claim choreography as 35.3 — the vmm claims
# e1000 00:02.0 (window 40..110) and under `--init-features ptvblk`
# also claims the virtio-blk endpoint 00:03.0 (id 0x1800, base_slot
# 120) ahead of the staged virtio_blk_driver's denied DEVICE_CLAIMED;
# the 35.3 lifecycle arc (`vblk_arc` — drain → attach → quiesce →
# detach) stays byte-identical and the fault arc rides the same gen-2
# claim on its own domain (`pt fault` family).
#
#   * The milestone (ptvblk + intremap=1): on the gen-2 claim —
#     domain mint (`pt fault domain cptr=127`) → `dma_map` ×2 →
#     `pt fault attach=Ok` — arm queue 0 at an IOVA outside every
#     mapped window AND the aperture's named range
#     (`SYS_VIRTIO_SETUP_QUEUE` raw args — `pt fault armed
#     bogus=0x8400000`) → `SYS_VIRTIO_NOTIFY` → QEMU's device
#     DMA-reads → FRCD → the leg's `SYS_DMA_DOMAIN_GETFAULT` (its own
#     drain boundary) → the typed record verbatim (`pt fault recorded
#     reason=… iova=… id=…`) beside the `[P37-FAULT] delivered …`
#     journal + the `drain unit=0 delivered=1` stats → the re-fault
#     cell on the quarantined domain → the gen-2 teardown legs (the
#     A-16-5 gate: `Quarantined` + `containment_confirmed` reclaims
#     verbatim at the domain teardown). The honest floor is a
#     recorded-but-undelivered or unrecorded verdict verbatim — the
#     milestone stays a named gap, never fabricated.
#   * The edge cells (ptvblk, both postures): the same arm *before*
#     attach (`pt fault preattach armed` — the capless device on the
#     blocked domain: the record drains `unresolved` verbatim and the
#     unfaulted domain's GETFAULT reads `u64::MAX` — `pt fault
#     preattach none`); a second doorbell on the quarantined domain
#     (`pt fault refault …` verbatim — the `Quarantined` arm is a
#     no-op and the committed `containment_confirmed` survives — the
#     binding flag fix this lane lands).
#   * intremap=0 (ptvblk): the §5.1 IRTE gate refuses the fault
#     arc's attach verbatim (`pt fault attach refused rc=…f9`) and
#     the leg exits cleanly — zero `pt fault recorded` and zero
#     `[P37-FAULT] delivered` (the capless record stays `unresolved`,
#     never deliverable).
#   * `pt` (both postures): byte-identical 34.3 claim posture — the
#     vblk legs never fire (no DDENV entry) — zero `pt fault` markers
#     and zero `[P37-FAULT]` lines asserted for the whole run (the
#     non-regression pin).
#
# Runner shape (per the 37.2 row): TCG + `qemu64,+svm,+npt` +
# `-machine q35` + `-device intel-iommu,intremap={0,1}` (run both) +
# e1000e at addr=2.0 + virtio-blk-pci at addr=3.0 (iommu_platform) ×
# {pt,ptvblk}. QEMU 6.2 has no `dma-translation` property — only
# intremap is passed. Timeout-124 is the designed exit; TCG only, no
# KVM claims. The shared CARGO_TARGET_DIR hazard (34.3) carries —
# cells run sequentially.
#
# ── 35.3 history (the claim choreography this leg reuses verbatim) ──
# The DQ-35-4(a) drain cell: the vmm's gen-1 vblk claim drives the
# PHASE4-held capless binding LIVE (`SYS_VIRTIO_DMA_MAP` lands the
# claim-authorized window on the held binding + `SYS_VIRTIO_SETUP_QUEUE`
# arms the doorbell surface — `pt vblk live map`/`pt vblk live armed`
# verbatim), never attaches gen-1; the choreo's anchor-revoke drops
# the vblk claim while its binding is live (cap death clears only the
# mint latch — `[init-pt] vblk anchor revoked`, `pt vblk gen1 handle
# dead`); the gen-2 re-claim's attach is then the drain leg:
# `drain_held_binding` on a genuinely live held binding (`[P35-DRAIN]
# bdf=0000:00:03.0 old_did=… new_did=… disarmed=… revoked=… probe=…`)
# → `pt vblk attach=Ok` → `pt vblk quiesce=Ok` (the row-61 hardware
# arm — `Quiesced`+`containment_confirmed` per P35-R2) → `pt vblk
# detach=Ok` — all re-pinned verbatim by this runner (the lifecycle
# arc is untouched, so its milestone still holds).
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

build_mode="release"
memory_mib=256
smp=1
timeout_s=300
repeat_n=1
intremap=1
kernel_features="r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm"
init_features="pt"
log_path=""
esp_dir=""
run_root="${RUN_ROOT:-}"
skip_build=0
display_none=1
qemu_bin="qemu-system-x86_64"

usage() {
    cat <<'USAGE'
Usage:
  tools/run-r37-2-tcg.sh [options]

Options:
  --features FEATURES   Kernel features (default:
                        r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm)
  --init-features F     init-crate features (default: pt; ptvblk arms
                        the vmm's 0x1800 claim + stages vblk driver)
  --intremap 0|1        intel-iommu intremap=on/off posture (default: 1)
  --smp N               QEMU -smp N (default: 1 — TCG cannot do SMP>1)
  --repeat N            Number of boot iterations (default: 1)
  --timeout SECONDS     External timeout per iteration (default: 300)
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
[[ "$intremap" == "0" || "$intremap" == "1" ]] || die "--intremap must be 0 or 1"
[[ "$smp" == "1" ]] || die "TCG fixture is pinned to -smp 1"
case "$init_features" in
    pt|ptvblk) ;;
    *) die "--init-features must be pt or ptvblk" ;;
esac

export PATH="$PATH:$HOME/.cargo/bin"
command -v cargo >/dev/null || die "cargo not found"
command -v rustc >/dev/null || die "rustc not found"
command -v "$qemu_bin" >/dev/null || die "qemu-system-x86_64 not found"
command -v timeout >/dev/null || die "timeout not found"
command -v tar >/dev/null || die "tar not found"
command -v uname >/dev/null || die "uname not found"
command -v lscpu >/dev/null || die "lscpu not found"

if [[ "$build_mode" == "release" ]]; then
    release_args=(--release)
else
    release_args=()
fi

if [[ -n "$run_root" ]]; then
    esp_dir="${esp_dir:-$run_root/esp}"
    log_path="${log_path:-$run_root/r37-2-pttcg.log}"
    mkdir -p "$run_root" "$esp_dir"
else
    [[ -n "$log_path" ]] || die "--log PATH required (or set --run-root)"
    [[ -n "$esp_dir" ]] || die "--esp DIR required (or set --run-root)"
    mkdir -p "$esp_dir" "$(dirname "$log_path")"
fi
mkdir -p "$(dirname "$log_path")"

with_rustflags() {
    local flags="$1"; shift
    RUSTFLAGS="$flags" "$@"
}

AGENT_RUSTFLAGS="-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"

build_disk() {
    local features="$1"
    # 34.3 run-hygiene (absorbed 34.4): the shared CARGO_TARGET_DIR is
    # last-writer-wins across feature-variant builds — a parallel cell
    # grid that builds pt and ptvblk concurrently can stage the wrong
    # init.elf into an ESP (observed: pt-built init staged into ptvblk
    # cells → the vmm's third claim never issued → iter chains broke
    # for a non-serial reason). Run cells sequentially, or give each
    # feature variant its own CARGO_TARGET_DIR.
    local cargo_target="${CARGO_TARGET_DIR:-$project_root/target}"

    log "=============================================================="
    log "=  VeridianOS R37-2 pt-profile TCG Evidence Builder            ="
    log "=============================================================="
    log "[BUILD] CARGO_TARGET_DIR=$cargo_target"
    log "[BUILD] mode=$build_mode features=$features init_features=$init_features intremap=$intremap"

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

    # Initramfs: vmm_smoke.elf + e1000_claim_stub.elf — the stub is
    # staged deliberately so its second claim of the e1000 record
    # resolves DEVICE_CLAIMED verbatim. Under ptvblk (DQ-33-5(b)) the
    # virtio_blk_driver.elf is staged as well — the vmm claims 0x1800
    # first, so the driver's identical request resolves DEVICE_CLAIMED
    # and its spawn is denied (blk evidence absent in that profile).
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-r37-2-stage.XXXXXX)"
    else
        mkdir -p "$stage"
    fi

    local tar_entries=()
    with_rustflags "$AGENT_RUSTFLAGS" \
        cargo build -p vmm_smoke --target x86_64-unknown-none --release
    cp "$cargo_target/x86_64-unknown-none/release/vmm_smoke" "$stage/vmm_smoke.elf"
    tar_entries+=(vmm_smoke.elf)
    with_rustflags "$AGENT_RUSTFLAGS" \
        cargo build -p e1000_claim_stub --target x86_64-unknown-none --release
    cp "$cargo_target/x86_64-unknown-none/release/e1000_claim_stub" "$stage/e1000_claim_stub.elf"
    tar_entries+=(e1000_claim_stub.elf)
    if [[ "$init_features" == "ptvblk" ]]; then
        with_rustflags "$AGENT_RUSTFLAGS" \
            cargo build -p virtio-blk-driver --target x86_64-unknown-none --release
        cp "$cargo_target/x86_64-unknown-none/release/virtio-blk-driver" "$stage/virtio_blk_driver.elf"
        tar_entries+=(virtio_blk_driver.elf)
    fi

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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-r37-2.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-r37-2.XXXXXX.fd)"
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
# QEMU ≥7.x — this box is 6.2, so only intremap is passed explicitly on
# every build (the QEMU default is auto — we never rely on it).
if [[ "$intremap" == "1" ]]; then iommu_props="intremap=on"; else iommu_props="intremap=off"; fi
if "$qemu_bin" -device intel-iommu,help 2>&1 | grep -q "dma-translation"; then
    iommu_props="dma-translation=on,$iommu_props"
fi
iommu_device="intel-iommu,${iommu_props}"

# The e1000e NIC at 00:02.0 — pinned explicitly (`addr=2.0`) so the
# DMAR-joined record_id 0x1000 is deterministic across runs. The
# explicit netdev suppresses QEMU's default NIC (which would land at
# this same BDF). The virtio-blk device at 00:03.0 (pinned `addr=3.0`,
# iommu_platform) is present in BOTH profiles — its DMAR scope authors
# the 0x1800 record and the P33-CHAIN probes cover it; under ptvblk the
# vmm additionally claims it.
nic_args=(-netdev "user,id=n0" -device "e1000e,netdev=n0,addr=2.0")
blk_disk="${run_root:-target-r37-2}/disks/test_blk.img"
if [[ ! -f "$blk_disk" ]]; then
    mkdir -p "$(dirname "$blk_disk")"
    dd if=/dev/zero of="$blk_disk" bs=1M count=1 status=none
fi
blk_args=(-drive "file=$blk_disk,if=none,id=testdrv,format=raw" -device "virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on,addr=3.0")

# The pinned TCG profile CPU (DQ-29-1): `qemu64,+svm,+npt` advertises
# SVM and nested paging but NOT nrip-save — the vmm_smoke 29.4 legs run
# before the pt legs and their refusal chain stays the pinned baseline.
qemu_args=(
    -accel tcg
    -cpu "qemu64,+svm,+npt"
    -machine q35
    -m "${memory_mib}M"
    -smp "$smp"
    -serial stdio
    -no-reboot
    -no-shutdown
    -device "$iommu_device"
)
qemu_args+=("${nic_args[@]}")
qemu_args+=("${blk_args[@]}")
qemu_args+=(-drive "format=raw,file=fat:rw:$esp_dir")

ovmf_args=()
find_ovmf_args
qemu_args+=("${ovmf_args[@]}")
if [[ "$display_none" -eq 1 ]]; then
    qemu_args+=(-display none)
fi

full_cmd="$qemu_bin ${qemu_args[*]}"
log "[QEMU] Command: $full_cmd"
log "[QEMU] log=$log_path timeout=${timeout_s}s features=$kernel_features init=$init_features intremap=$intremap smp=$smp repeat=$repeat_n"

cmd_side="${log_path%.log}.cmd.txt"
cpu_model="$(lscpu 2>/dev/null | sed -n 's/^Model name:[[:space:]]*//p' | head -n 1)"
load_avg="$(uptime 2>/dev/null)"
{
    echo "timestamp_start=$(date -Iseconds)"
    echo "features=$kernel_features"
    echo "init_features=$init_features"
    echo "intremap=$intremap"
    echo "iommu_device=$iommu_device"
    echo "smp=$smp"
    echo "timeout_s=$timeout_s"
    echo "repeat=$repeat_n"
    echo "qemu_version=$("$qemu_bin" --version | head -n 1)"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu qemu64,+svm,+npt, q35, intel-iommu intremap=$intremap, e1000e@00:02.0, virtio-blk-pci@00:03.0 iommu_platform)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG serial-marker evidence for 37.2 (plan row 37.2 — THE milestone: the TCG containment milestone — the forced-fault leg on a live-attached domain on the 37.1-landed [P37-FAULT] delivered chain): the vmm claims e1000 00:02.0 (window 40..110 — 68 per-page IoMem caps + Interrupt + DEVICE_DMA + tagged-inert handle) and under ptvblk also claims the virtio-blk endpoint 00:03.0 (id 0x1800, base=120 — the staged virtio_blk_driver's identical request resolves DEVICE_CLAIMED verbatim, blk evidence absent in that profile); the 35.3 lifecycle arc (vblk_arc — drain → attach → quiesce → detach) stays byte-identical and the fault arc rides the same gen-2 claim on its own domain (pt fault family): mint (pt fault domain cptr=127) → dma_map ×2 → the capless preattach arm + GETFAULT none-verdict → attach=Ok → the bogus-IOVA arm (pt fault armed bogus=0x8400000 — outside every mapped window AND the aperture) → SYS_VIRTIO_NOTIFY → QEMU device DMA-reads → FRCD → SYS_DMA_DOMAIN_GETFAULT (its own drain boundary) → typed record verbatim (pt fault recorded reason=… iova=… id=… beside the [P37-FAULT] delivered journal + drain unit=0 delivered=1 stats) → re-fault cell → gen-2 teardown legs (the A-16-5 gate: Quarantined + containment_confirmed reclaims verbatim). Under intremap=0 the §5.1 IRTE gate refuses 'pt fault attach refused rc=…f9' pre-drain — zero 'pt fault recorded' + zero '[P37-FAULT] delivered' (the capless record stays unresolved). Under pt the vblk legs never fire — zero 'pt fault' markers + zero '[P37-FAULT]' lines asserted for the run (non-regression). The honest floor is a recorded-but-undelivered or unrecorded verdict verbatim — never fabricated. e1000 attach stays 'VirtioDevice entry not found' rc=…f8; cfg/mirror/teardown/GCP-6 chains byte-identical. Interrupt delivery and guest-observation stay K-parked."
} > "$cmd_side"

# Ordered marker chains — per-domain (prints across domains interleave
# freely; only intra-chain ordering is asserted). The kernel's
# [P33-CHAIN]/[P32-MMIO]/[P27-IRQ] verdicts precede spawn; the loader's
# claim lines name the delivered windows; vmm_smoke's pt legs then run
# in script order; the choreo close is ordered on both sides of the
# handshake.
KERNEL_MARKERS=(
    "[IOMMU][VT-d] device scope type=1 bus=0x00 dev=0x02 fn=0"
    "[IOMMU][VT-d] device scope type=1 bus=0x00 dev=0x03 fn=0"
    "[P32-MMIO] probe 0000:00:02.0 bars=0x"
    "[P33-CHAIN] probe 0000:00:02.0 verdict="
    "[P33-CHAIN] probe 0000:00:03.0 verdict="
    "[P27-IRQ] author bdf seg=0 bus=0x00 dev=0x02 fn=0 verdict="
    "[P32-MMIO] author bdf seg=0 bus=0x00 dev=0x02 fn=0 verdict="
    "[P33-CHAIN] author bdf seg=0 bus=0x00 dev=0x02 fn=0 verdict="
    "[P33-CHAIN] author bdf seg=0 bus=0x00 dev=0x03 fn=0 verdict="
)
LOADER_MARKERS=(
    "[loader] Spawning driver domain 'vmm_smoke.elf"
    "[loader] claim delivered gen="
    " base=40 mmio="
    "handle@110"
    "[init-pt] choreo thread started"
)
VMM_MARKERS=(
    "[vmm_smoke] vm_create OK backend=SVM"
)
if [[ "$init_features" == "ptvblk" ]]; then
    # DQ-33-5(b): the vmm's own 0x1800 corroborate line lands FIRST in
    # ddenv_phase (before the e1000's); the attach verdict prints at
    # the end of dma_phase — after the e1000's refused attach.
    VMM_MARKERS+=("[vmm_smoke] pt vblk ddenv corroborated dev=0x1800")
fi
VMM_MARKERS+=("[vmm_smoke] pt ddenv corroborated dev=0x1000")
VMM_MARKERS+=(
    "[vmm_smoke] pt cfg dword0=0x10d38086 vendor=0x8086 device=0x10d3 (e1000 real)"
    "[vmm_smoke] pt cfg command write ok"
    "[vmm_smoke] pt cfg write refused off=0x00 rc="
    "[vmm_smoke] pt cfg read refused off=0x1000 rc="
    "[vmm_smoke] pt cfg shadow built caps="
    "[vmm_smoke] pt iomem vspace map ok phys="
    "[vmm_smoke] pt iomem STATUS=0x"
    "[vmm_smoke] pt gmem_map_iomem refused exec rc="
    "[vmm_smoke] pt gmem_map_iomem refused non-iomem rc="
    "[vmm_smoke] pt gmem_map_iomem foreign-window UNREACHABLE"
    "[vmm_smoke] pt shadow bar0 write verdict=BarProgram"
    "[vmm_smoke] pt mirror bar0 mapped leaves=32"
    "[vmm_smoke] pt gmem_map_iomem refused exclusive rc="
    "[vmm_smoke] pt gmem_map ram gpa=0x8000000 ok"
    "[vmm_smoke] pt gmem_map ram gpa=0x8001000 ok"
    "[vmm_smoke] pt dma domain created cptr=115"
    "[vmm_smoke] pt dma_map iova=gpa ok gpa=0x8000000"
    "[vmm_smoke] pt dma_map iova=gpa ok gpa=0x8001000"
    "[vmm_smoke] pt dma getfault none"
    "[DMA] SYS_DMA_ATTACH_DEVICE: VirtioDevice entry not found"
    "[vmm_smoke] pt attach refused Door rc="
)
if [[ "$init_features" == "ptvblk" ]]; then
    # 35.3 (DQ-35-4(a)): the gen-1 vblk legs now DRIVE the capless
    # held binding live (map + queue arm — the `pt vblk live` family
    # always prints at least one line under ptvblk); the gen-1 attach
    # moves post-RECLAIMED into the drain leg, pinned below.
    VMM_MARKERS+=("[vmm_smoke] pt vblk live")
fi
VMM_MARKERS+=(
    "[SYSCALL] SYS_INTERRUPT_BIND: Bound IRQ 11 to Notification"
    "[vmm_smoke] pt irq bound line=11 pin=11"
    "[vmm_smoke] pt ioapic injected pin=11 vector=0x50"
    "[vmm_smoke] pt ioapic second notify coalesced"
    "[vmm_smoke] pt ioapic eoi acked pins="
    "[vmm_smoke] pt ioapic re-inject ok"
    "[vmm_smoke] pt teardown plan steps=40"
    "[vmm_smoke] pt teardown run ok"
    "[vmm_smoke] pt teardown order="
    "[vmm_smoke] pt legs done"
    "[vmm_smoke] pt caps dead (cfg+irq+iomem refused)"
)
if [[ "$init_features" == "ptvblk" ]]; then
    # 35.3: the revoked anchor must have actually killed the gen-1
    # handle — the drain cell's posture pin (a LIVE line is an
    # anomaly, absence-checked below).
    VMM_MARKERS+=("[vmm_smoke] pt vblk gen1 handle dead")
fi
VMM_MARKERS+=(
    "[vmm_smoke] pt gen2 caps live gen="
)
if [[ "$init_features" == "ptvblk" ]]; then
    # 35.3: the drain leg — the gen-2 claim's attach (the verdict
    # itself is captured verbatim, never pinned by value).
    VMM_MARKERS+=("[vmm_smoke] pt vblk attach")
    # 37.2: the fault arc's structural legs — the domain mint and the
    # attach attempt always print under ptvblk (the attach's value is
    # the evidence: `pt fault attach=Ok` under armed IR, `pt fault
    # attach refused` under intremap=0 — the generic prefix matches
    # both forms and the milestone's `recorded` verdict is captured
    # verbatim below, never chain-pinned).
    VMM_MARKERS+=(
        "[vmm_smoke] pt fault domain"
        "[vmm_smoke] pt fault attach"
    )
fi
VMM_MARKERS+=(
    "[vmm_smoke] pt leg complete"
)
INITPT_MARKERS=(
    "[init-pt] choreo up"
    "[init-pt] anchor revoked"
)
if [[ "$init_features" == "ptvblk" ]]; then
    # 35.3: the vblk claim's anchor falls in the same sweep (the drain
    # cell's posture — the binding stays live claimless) and the
    # record re-claims gen-2 before RECLAIMED is signalled.
    INITPT_MARKERS+=(
        "[init-pt] vblk anchor revoked"
    )
fi
INITPT_MARKERS+=(
    "[init-pt] re-claim gen="
)
if [[ "$init_features" == "ptvblk" ]]; then
    INITPT_MARKERS+=(
        "[init-pt] vblk re-claim gen="
    )
fi
INITPT_MARKERS+=(
    "[init-pt] choreography complete"
)
# Under pt the stub's identical claim resolves DEVICE_CLAIMED verbatim.
# Under ptvblk the stub spawn precedes that door: the extra
# virtio_blk_driver spawn + the vmm's third claim leave the parent
# untyped watermark-exhausted, so the stub dies at TCB allocation —
# the verbatim outcome is `Failed to allocate TCB` (the e1000's
# double-claim evidence rides the pt runs).
# 34.4 (DQ-34-5(a)): DISPOSITIONED — the exhaustion is a budget
# overflow, not a leak. Every source-1 byte is a live (or properly
# revoked) object; the dominant draw is vmm_smoke's r30-2 window,
# designed to retype 4 KiB frames until the grant exhausts (the
# DQ-30-6 ceiling probe — ~923 frames ≈ 3.78 MiB of the 4 MiB
# bootstrap untyped), and the monotone watermark never rewinds on
# unwind. The ptvblk delta over pt is the denied virtio_blk_driver
# spawn (~46 KiB consumed before its DEVICE_CLAIMED unwind). No
# unique evidence is lost: the stub's DEVICE_CLAIMED runs under `pt`,
# the ptvblk denial is carried by virtio_blk_driver.
STUB_MARKERS=("[loader] Spawning driver domain 'e1000_claim_stub.elf")
if [[ "$init_features" == "ptvblk" ]]; then
    STUB_MARKERS+=("[loader] Failed to allocate TCB")
else
    STUB_MARKERS+=(
        "[loader] device claim failed"
        "DEVICE_CLAIMED"
        "; spawn denied"
    )
fi
# ptvblk (DQ-33-5(b)), init-side order only: the vmm's third claim
# delivers at base=120, then the staged virtio_blk_driver's identical
# request resolves DEVICE_CLAIMED verbatim and its spawn is denied
# (blk evidence absent in this profile). The vmm-side vblk markers
# ride the VMM chain; the attach verdict itself is NOT pinned — it is
# the evidence (attach=Ok under armed IR, fail-closed under
# intremap=0), captured verbatim into the sidecar below.
VBLK_MARKERS=(
    " base=120"
    "[loader] Spawning driver domain 'virtio_blk_driver.elf"
    "[loader] device claim failed"
    "DEVICE_CLAIMED"
    "; spawn denied"
)
# 32.6 — the teardown/kill-switch order pin, re-pinned to the grown
# window set + relocated leg slots. The teardown→re-claim sequence
# crosses the vmm/init domain boundary, so it needs its own chain.
TD_ORDER_MARKERS=(
    "[vmm_smoke] pt teardown plan steps=40"
    "[vmm_smoke] pt teardown run ok"
    "[vmm_smoke] pt teardown order="
    "[vmm_smoke] pt legs done"
    "[init-pt] anchor revoked"
    "[vmm_smoke] pt caps dead (cfg+irq+iomem refused)"
    "[init-pt] re-claim gen="
    "[vmm_smoke] pt gen2 caps live gen="
    "[init-pt] choreography complete"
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
        if [[ "$line" -lt "$prev_line" ]]; then
            echo "  ${name}_marker_out_of_order=$m@$line"
            ok=0
        fi
        prev_line="$line"
    done
    # 0 = chain intact, 1 = broken (shell-truthy return convention).
    return $((1 - ok))
}

# DQ-34-6(i) — serial-interleave detector. The TCG serial stream is
# byte-interleaved across writers (prints are not line-atomic): a
# domain marker line can absorb a foreign `[TAG]` mid-line. Precedent,
# kept verbatim: kernel/logs/r33-4b/pt-ir1-interleaved/ — a `[CAP]
# retype_into_slot: untyped failure` line spliced inside
# `[vmm_smoke] pt ddenv corroborated …` and broke the content pin on
# `107@`/`irq=11@108`/`dma@109`/`handle@110`. Signature: a line
# starting with a domain writer tag that later carries a kernel tag
# (or the reverse). Same-writer compounds never match — `[IOMMU][VT-d]`
# is adjacent (no space) and `[ INFO]: … [BOOT]` opens with `[ INFO]`,
# which matches neither class.
serial_interleave_suspect() {
    local sig_log="$1"
    grep -qE '^\[[a-z0-9_-]+\][^[]* \[(CAP|SYSCALL|IOMMU|SVM|VMM|DMA|PCI|TEARDOWN|ACPI|PGROUP|MEM|BOOT)\]' "$sig_log" \
        || grep -qE '^\[(CAP|SYSCALL|IOMMU|SVM|VMM|DMA|PCI|TEARDOWN|ACPI|PGROUP|MEM|BOOT)\][^[]* \[[a-z0-9_-]+\]' "$sig_log"
}

overall_status=0
for ((i = 1; i <= repeat_n; i++)); do
    if [[ "$repeat_n" -eq 1 ]]; then
        iter_log="$log_path"
    else
        iter_log="${log_path%.log}.r${i}.log"
    fi
    # DQ-34-6(i) — serial-interleave convention: a chain break whose
    # log carries the interleave signature is a RETRIABLE
    # infrastructure artifact, not evidence — re-run that iteration
    # exactly once. The broken attempt's log and `iter{i}_*` sidecar
    # rows stay verbatim (a flake is kept, never laundered); the retry
    # lands under `iter{i}r_*` keys and `…r{i}.retry.log`. A retry
    # that also breaks stands as evidence.
    for attempt in 0 1; do
    key="iter${i}"
    if [[ "$attempt" -eq 1 ]]; then
        key="iter${i}r"
        iter_log="${iter_log%.log}.retry.log"
    fi
    log "[QEMU] iteration $i/$repeat_n log=$iter_log"

    set +e
    timeout --foreground "${timeout_s}s" "$qemu_bin" "${qemu_args[@]}" >"$iter_log" 2>&1
    status=$?
    set -e

    chain_ok=1
    {
        echo "${key}_exit_status=$status"
        if [[ "$status" -eq 124 ]]; then
            echo "${key}_timeout_status=timed_out"
        else
            echo "${key}_timeout_status=not_timed_out"
        fi
    } >> "$cmd_side"

    chains=(KERNEL LOADER VMM INITPT STUB TD_ORDER)
    if [[ "$init_features" == "ptvblk" ]]; then
        chains+=(VBLK)
    fi
    for chain in "${chains[@]}"; do
        eval "markers=(\"\${${chain}_MARKERS[@]}\")"
        if ! out="$(check_chain "$chain" "$iter_log" "${markers[@]}")"; then
            chain_ok=0
        fi
        if [[ -n "$out" ]]; then
            printf '%s\n' "$out" | sed "s/^  /${key}_/" >> "$cmd_side"
        fi
    done

    # The DDENV corroborate line's slot-map content — checked on the
    # vmm's own line (multi-write lines can split on interleave, so the
    # window echo is content-pinned, not chain-pinned). 33.3 shape:
    # 68 per-page IoMem caps (slots 40..107) + irq + dma + handle.
    ddenv_line="$(grep -F 'pt ddenv corroborated dev=0x1000' "$iter_log" | head -n1)"
    if [[ -z "$ddenv_line" ]]; then
        chain_ok=0
        echo "${key}_VMM_ddenv_line=missing" >> "$cmd_side"
    else
        for tok in "mmio=68" "40@" "107@" "irq=11@108" "dma@109" "handle@110"; do
            case "$ddenv_line" in
                *"$tok"*) ;;
                *)
                    chain_ok=0
                    echo "${key}_VMM_ddenv_line_missing_tok=$tok" >> "$cmd_side"
                    ;;
            esac
        done
        echo "${key}_VMM_ddenv_verbatim=${ddenv_line%$'\r'}" >> "$cmd_side"
    fi

    # 33.4 marker 1 — the P33-CHAIN verdicts verbatim (probe line per
    # endpoint on the real q35 topology).
    for bdf in "00:02.0" "00:03.0"; do
        vline="$(grep -F "[P33-CHAIN] probe 0000:${bdf} verdict=" "$iter_log" | head -n1)"
        echo "${key}_P33CHAIN_${bdf}_verdict=${vline:-missing}" | tr -d '\r' >> "$cmd_side"
    done

    # 33.4 marker 4 — the attach verdicts verbatim (the kernel's
    # refusal line + the vmm's own print).
    for pat in "SYS_DMA_ATTACH_DEVICE:" "pt vblk attach" "pt vblk detach" "pt attach refused"; do
        while IFS= read -r l; do
            echo "${key}_attach_verbatim=${l%$'\r'}" >> "$cmd_side"
        done < <(grep -F "$pat" "$iter_log" || true)
    done
    if [[ "$init_features" == "ptvblk" ]]; then
        # The vblk driver's denied spawn, verbatim.
        grep -nF "virtio_blk_driver" "$iter_log" | head -5 | while IFS= read -r l; do
            echo "${key}_vblk_driver_verbatim=${l%$'\r'}" >> "$cmd_side"
        done
        grep -nF "device claim failed" "$iter_log" | while IFS= read -r l; do
            echo "${key}_claim_denied_verbatim=${l%$'\r'}" >> "$cmd_side"
        done
    fi

    # 35.3 — the drain/quiesce lifecycle progression on the vblk leg,
    # in evidence form: every kernel line that can move the 00:03.0
    # binding (IRTE program/clear, context program/clear, re-point
    # attempts) plus the 35.1+35.2 drain arms ([P35-DRAIN] /
    # [P35-PROBE] / [P35-DRAIN-FAIL] journals, the [P34-RELEASE] idle
    # delegate, and the [P35-QUIESCE] verdict) is captured verbatim
    # with its serial-line number so the order is readable straight
    # off the sidecar. The vmm's own live-drive / arc verdicts ride
    # the `vblk_verbatim` capture — the milestone is the door's own
    # verdict, recorded whatever it returns, not pinned.
    for pat in "[P35-DRAIN]" \
        "[P35-PROBE]" \
        "[P35-DRAIN-FAIL]" \
        "[P35-QUIESCE]" \
        "[P34-RELEASE]" \
        "IRTE programmed+IEC bdf=0000:00:03.0" \
        "IRTE cleared+IEC bdf=0000:00:03.0" \
        "context cleared bdf=0000:00:03.0" \
        "context programmed bdf=0000:00:03.0" \
        "re-point bdf=0000:00:03.0"; do
        while IFS= read -r l; do
            echo "${key}_p35_evidence=${l%$'\r'}" >> "$cmd_side"
        done < <(grep -nF "$pat" "$iter_log" || true)
    done
    for pat in "pt vblk live" "pt vblk gen1 handle" "pt vblk gen2" \
        "[init-pt] vblk"; do
        while IFS= read -r l; do
            echo "${key}_vblk_verbatim=${l%$'\r'}" >> "$cmd_side"
        done < <(grep -nF "$pat" "$iter_log" || true)
    done

    # 37.2 — the containment-milestone evidence: every kernel
    # [P37-FAULT] journal line (the delivered chain, the lifecycle
    # commit, the quarantine verdict, the door-boundary stats, and the
    # unresolved/marked arms verbatim) plus the vmm's own `pt fault`
    # leg lines — all captured with serial-line numbers so the order
    # reads straight off the sidecar. The verdict itself is never
    # pinned by value.
    for pat in "[P37-FAULT]"; do
        while IFS= read -r l; do
            echo "${key}_p37_evidence=${l%$'\r'}" >> "$cmd_side"
        done < <(grep -nF "$pat" "$iter_log" || true)
    done
    for pat in "pt fault"; do
        while IFS= read -r l; do
            echo "${key}_fault_verbatim=${l%$'\r'}" >> "$cmd_side"
        done < <(grep -nF "$pat" "$iter_log" || true)
    done
    p34_releases="$(grep -cF '[P34-RELEASE]' "$iter_log" || true)"
    p35_drains="$(grep -cF '[P35-DRAIN]' "$iter_log" || true)"
    p35_quiesce="$(grep -cF '[P35-QUIESCE]' "$iter_log" || true)"
    p34_irte_clear="$(grep -cF 'IRTE cleared+IEC bdf=0000:00:03.0' "$iter_log" || true)"
    p34_ctx_clear="$(grep -cF 'context cleared bdf=0000:00:03.0' "$iter_log" || true)"
    p34_repoint="$(grep -cF 're-point bdf=0000:00:03.0' "$iter_log" || true)"
    p34_sever_fx=$((p34_irte_clear + p34_ctx_clear + p34_repoint))
    echo "${key}_p34_release_count=$p34_releases" >> "$cmd_side"
    echo "${key}_p35_drain_count=$p35_drains" >> "$cmd_side"
    echo "${key}_p35_quiesce_count=$p35_quiesce" >> "$cmd_side"
    # 37.2 — the containment-milestone counts. `delivered` counts the
    # resolved-record journal lines only (the drain stats line also
    # carries a `delivered=` field — pinned separately, never folded
    # in); `pt fault` counts every leg line (zero under `pt` is the
    # non-regression pin); `[P37-FAULT]` counts the whole journal
    # (zero under `pt` — the boot posture never faults).
    p37_delivered="$(grep -cF '[P37-FAULT] delivered' "$iter_log" || true)"
    p37_any="$(grep -cF '[P37-FAULT]' "$iter_log" || true)"
    p37_recorded="$(grep -cF 'pt fault recorded reason=' "$iter_log" || true)"
    pt_fault_lines="$(grep -cF 'pt fault' "$iter_log" || true)"
    echo "${key}_p37_delivered_count=$p37_delivered" >> "$cmd_side"
    echo "${key}_p37_journal_count=$p37_any" >> "$cmd_side"
    echo "${key}_p37_recorded_count=$p37_recorded" >> "$cmd_side"
    echo "${key}_pt_fault_line_count=$pt_fault_lines" >> "$cmd_side"
    if [[ "$init_features" == "pt" ]]; then
        # The live-binding non-sever pin: no drain/release arm may
        # fire under `pt` — the vmm never claims 00:03.0, so no
        # claim-authorized door call exists for it; the PHASE4 boot
        # binding keeps driving domain 2 byte-identical. 37.2 rides
        # the same pin: the fault arc lives inside the vblk legs, so
        # `pt fault` markers and the whole `[P37-FAULT]` journal stay
        # at zero for the whole run (the non-regression claim).
        if [[ "$p34_releases" != "0" || "$p35_drains" != "0" \
            || "$p35_quiesce" != "0" || "$p34_sever_fx" != "0" \
            || "$pt_fault_lines" != "0" || "$p37_any" != "0" ]]; then
            chain_ok=0
            echo "${key}_p35_lifecycle_under_pt=unexpected releases=$p34_releases drains=$p35_drains quiesce=$p35_quiesce sever_fx=$p34_sever_fx pt_fault=$pt_fault_lines p37=$p37_any" >> "$cmd_side"
        fi
    elif [[ "$intremap" == "0" ]]; then
        # Side-effect-free refusal (ptvblk + IR off): the §5.1 IRTE
        # gate refuses before issuance — no drain, no release, no
        # unprogram, no re-point on 00:03.0 may appear; the live-held
        # binding the gen-1 legs planted stays byte-identical on the
        # LIFECYCLE arc. 37.2 deliberately changes the device posture
        # inside the FAULT arc though — its preattach arm rings the
        # doorbell while the device still sits on the live held
        # binding (the refused attach never repointed it), so the
        # capless record's drain runs the containment primitive on
        # did 1 (`context cleared … did=None` + the `unresolved`
        # journal) — that sever is the cell's own evidence, so the
        # zero-sever pin r35 carried does NOT carry over. What stays
        # pinned: zero P35-DRAIN/P35-QUIESCE/P34-RELEASE (the lifecycle
        # arms still refuse pre-drain), zero `[P37-FAULT] delivered`
        # (a capless record can never resolve to a live domain) and
        # zero `pt fault recorded` (the milestone arm is never
        # reached).
        if [[ "$p34_releases" != "0" || "$p35_drains" != "0" \
            || "$p35_quiesce" != "0" \
            || "$p37_delivered" != "0" || "$p37_recorded" != "0" ]]; then
            chain_ok=0
            echo "${key}_p35_side_effect_under_ir0=unexpected releases=$p34_releases drains=$p35_drains quiesce=$p35_quiesce sever_fx=$p34_sever_fx delivered=$p37_delivered recorded=$p37_recorded" >> "$cmd_side"
        fi
        frefused0_ln="$(grep -nF 'pt fault attach refused' "$iter_log" | head -n1 | cut -d: -f1 || true)"
        fattach0_ln="$(grep -nF 'pt fault attach=Ok' "$iter_log" | head -n1 | cut -d: -f1 || true)"
        if [[ -n "$frefused0_ln" ]]; then
            echo "${key}_p37_verdict=attach_refused refused_at=${frefused0_ln}" >> "$cmd_side"
        elif [[ -n "$fattach0_ln" ]]; then
            chain_ok=0
            echo "${key}_p37_verdict=attach_ok_under_ir0=anomaly attach_at=${fattach0_ln}" >> "$cmd_side"
        else
            echo "${key}_p37_verdict=no_attach_line" >> "$cmd_side"
        fi
    else
        # ptvblk + intremap=1 — THE milestone cell. The door's verdict
        # is recorded verbatim; only internal consistency is pinned —
        # an `attach=Ok` with no preceding drain/release journal would
        # mean the door attached over the live held binding without
        # draining it, and a committed attach with no detach line
        # breaks pt_leg's contract (the leg always prints one).
        attach_ln="$(grep -nF 'pt vblk attach=Ok' "$iter_log" | head -n1 | cut -d: -f1 || true)"
        refused_ln="$(grep -nF 'pt vblk attach refused' "$iter_log" | head -n1 | cut -d: -f1 || true)"
        drain_ln="$(grep -nF '[P35-DRAIN]' "$iter_log" | head -n1 | cut -d: -f1 || true)"
        release_ln="$(grep -nF '[P34-RELEASE]' "$iter_log" | head -n1 | cut -d: -f1 || true)"
        quiesce_ln="$(grep -nF 'pt vblk quiesce=Ok' "$iter_log" | head -n1 | cut -d: -f1 || true)"
        detach_ln="$(grep -nF 'pt vblk detach' "$iter_log" | head -n1 | cut -d: -f1 || true)"
        journal_ln="${drain_ln:-${release_ln:-none}}"
        if [[ -n "$attach_ln" ]]; then
            {
                echo "${key}_p35_verdict=attach_ok drain_at=${drain_ln:-none} release_at=${release_ln:-none} attach_at=${attach_ln} quiesce_at=${quiesce_ln:-none} detach_at=${detach_ln:-none}"
            } >> "$cmd_side"
            if [[ "$journal_ln" == "none" || "$journal_ln" -gt "$attach_ln" ]]; then
                chain_ok=0
                echo "${key}_p35_attach_without_prior_drain=anomaly" >> "$cmd_side"
            fi
            if [[ -z "$quiesce_ln" || "$quiesce_ln" -lt "$attach_ln" \
                || "$quiesce_ln" -gt "${detach_ln:-$quiesce_ln}" ]]; then
                chain_ok=0
                echo "${key}_p35_quiesce_order=anomaly quiesce_at=${quiesce_ln:-none} attach_at=${attach_ln} detach_at=${detach_ln:-none}" >> "$cmd_side"
            fi
            if [[ -z "$detach_ln" || "$detach_ln" -lt "$attach_ln" ]]; then
                chain_ok=0
                echo "${key}_p35_detach_missing_after_attach=anomaly" >> "$cmd_side"
            fi
        elif [[ -n "$refused_ln" ]]; then
            echo "${key}_p35_verdict=attach_refused drain_at=${drain_ln:-none} release_at=${release_ln:-none} refused_at=${refused_ln}" >> "$cmd_side"
        else
            echo "${key}_p35_verdict=no_attach_line" >> "$cmd_side"
        fi

        # 37.2 — THE containment milestone. The forced-fault leg's
        # verdict is recorded verbatim; only internal consistency is
        # pinned — a `pt fault recorded` line with no preceding
        # `pt fault attach=Ok` or no preceding `[P37-FAULT] delivered`
        # journal is impossible (the typed record only exists because
        # the delivered arm put it in the domain's log), and a
        # delivered journal that never reached the leg's GETFAULT is
        # equally impossible. An attach=Ok with no `recorded` line is
        # the honest floor — the named gap, recorded, never
        # fabricated.
        fattach_ln="$(grep -nF 'pt fault attach=Ok' "$iter_log" | head -n1 | cut -d: -f1 || true)"
        frefused_ln="$(grep -nF 'pt fault attach refused' "$iter_log" | head -n1 | cut -d: -f1 || true)"
        delivered_ln="$(grep -nF '[P37-FAULT] delivered' "$iter_log" | head -n1 | cut -d: -f1 || true)"
        armed_ln="$(grep -nF 'pt fault armed bogus=' "$iter_log" | head -n1 | cut -d: -f1 || true)"
        recorded_ln="$(grep -nF 'pt fault recorded reason=' "$iter_log" | head -n1 | cut -d: -f1 || true)"
        if [[ -n "$recorded_ln" ]]; then
            {
                echo "${key}_p37_verdict=recorded attach_at=${fattach_ln:-none} delivered_at=${delivered_ln:-none} armed_at=${armed_ln:-none} recorded_at=${recorded_ln}"
            } >> "$cmd_side"
            if [[ -z "$fattach_ln" || -z "$delivered_ln" \
                || "$delivered_ln" -lt "$fattach_ln" \
                || "$recorded_ln" -lt "$delivered_ln" ]]; then
                chain_ok=0
                echo "${key}_p37_recorded_without_chain=anomaly attach_at=${fattach_ln:-none} delivered_at=${delivered_ln:-none} recorded_at=${recorded_ln}" >> "$cmd_side"
            fi
        elif [[ -n "$fattach_ln" ]]; then
            echo "${key}_p37_verdict=floor attach_ok no_fault_record delivered_at=${delivered_ln:-none} armed_at=${armed_ln:-none}" >> "$cmd_side"
        elif [[ -n "$frefused_ln" ]]; then
            echo "${key}_p37_verdict=attach_refused refused_at=${frefused_ln}" >> "$cmd_side"
        else
            echo "${key}_p37_verdict=no_attach_line" >> "$cmd_side"
        fi
        if [[ -n "$delivered_ln" && -z "$recorded_ln" ]]; then
            chain_ok=0
            echo "${key}_p37_delivered_without_getfault=anomaly delivered_at=${delivered_ln}" >> "$cmd_side"
        fi
    fi

    # 32.6 / 33.4 — the observed teardown order, exact-pinned to the
    # grown window + relocated slots: DMA unmaps of the two RAM pages →
    # the 32 IoMem mirror leaves → RAM leaves → frame frees at the new
    # leg slots 116/117/118 (0x74/0x75/0x76). The quiesce control leg
    # precedes them (unwitnessed); attach refused → no detach; anchor
    # init-owned → no revoke leg.
    order_line="$(grep -F 'pt teardown order=' "$iter_log" | head -n1)"
    order_line="${order_line%$'\r'}" # serial stream is CRLF
    want_iomem=""
    for ((p = 0; p < 32; p++)); do
        want_iomem+=$(printf ",I@0x%x" $((0x8004000 + p * 0x1000)))
    done
    want_order="[vmm_smoke] pt teardown order=D@0x8000000,D@0x8001000${want_iomem},R@0x8000000,R@0x8001000,F@0x74,F@0x75,F@0x76"
    if [[ "$order_line" != "$want_order" ]]; then
        chain_ok=0
        echo "${key}_teardown_order_unexpected=${order_line:-missing}" >> "$cmd_side"
    fi

    # 32.6 / GCP-6 — the re-claim succeeded with no RevokeIndeterminate
    # surfaced: each claim retry drains pending_reclaim via one extra
    # CNODE_REVOKE on the (always empty) PT_DRAIN_SLOT, and the kernel
    # prints `target slot is empty` per attempt. Exactly one such line
    # exists — the choreo's standing post-revoke drain — so the claim
    # that printed `re-claim gen=N` went through first-attempt. Under
    # ptvblk the two denied spawn unwinds emit more empty-slot revokes —
    # the standing drain is still present, the pin is `>= 1`.
    drains="$(grep -cF 'SYS_CNODE_REVOKE: target slot is empty' "$iter_log")"
    if [[ "$init_features" == "ptvblk" ]]; then
        if [[ "$drains" -lt 1 ]]; then
            chain_ok=0
            echo "${key}_reclaim_drain_lines=$drains" >> "$cmd_side"
        fi
    elif [[ "$drains" != "1" ]]; then
        chain_ok=0
        echo "${key}_reclaim_drain_lines=$drains" >> "$cmd_side"
    fi

    # Absence checks: no FAILED/NOT-refused/panic noise on the pt leg —
    # any of these breaks the run's evidence claim.
    for bad in \
        "[vmm_smoke] pt FAIL" \
        "[vmm_smoke] pt cfg dword0" \
        "NOT refused" \
        "NOT coalesced" \
        "NOT acked" \
        "cap death INCOMPLETE" \
        "gen2 BAD" \
        "attach COMMITTED (unexpected)" \
        "[init-pt] re-claim FAILED" \
        "pt vblk gen1 handle LIVE post-revoke" \
        "[init-pt] vblk re-claim FAILED" \
        "pt vblk gen2 domain refused" \
        "PANIC"; do
        # dword0 is asserted by the VMM chain; a UNEXPECTED suffix is the
        # failure form — handled below.
        if [[ "$bad" == "[vmm_smoke] pt cfg dword0" ]]; then
            if grep -qF "pt cfg dword0" "$iter_log" && ! grep -qF "dword0=0x10d38086" "$iter_log"; then
                chain_ok=0
                echo "${key}_unexpected_marker=wrong devid dword" >> "$cmd_side"
            fi
            continue
        fi
        if grep -qF "$bad" "$iter_log"; then
            chain_ok=0
            echo "${key}_unexpected_marker=$(grep -nF "$bad" "$iter_log" | head -n1)" >> "$cmd_side"
        fi
    done

    {
        if [[ "$chain_ok" -eq 1 ]]; then
            echo "${key}_marker_chains=present_in_order"
        else
            echo "${key}_marker_chains=broken"
        fi
        echo "${key}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status marker_chains=$([[ $chain_ok -eq 1 ]] && echo OK || echo BROKEN) log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    if [[ "$status" -ne 0 && "$status" -ne 124 && "$overall_status" -eq 0 ]]; then
        overall_status="$status"
    fi
    # DQ-34-6(i): retry once iff the chain break carries the
    # serial-interleave signature — a break without it is evidence.
    if [[ "$attempt" -eq 0 && "$chain_ok" -eq 0 ]] \
        && serial_interleave_suspect "$iter_log"; then
        echo "${key}_serial_interleave_retry=1" >> "$cmd_side"
        log "[QEMU] iteration $i broke on a serial interleave — DQ-34-6(i): one re-run; the flake's log + sidecar rows stay verbatim"
        continue
    fi
    break
    done
done

{
    echo "timestamp_end=$(date -Iseconds)"
    echo "exit_status=$overall_status"
} >> "$cmd_side"

log "[DONE] sidecar=$cmd_side"
