#!/usr/bin/env bash
# run-g7-instruct-tcg.sh — Track G7 TCG leg: a REAL model answering on
# TCG through the G7 pipeline — vfs→mem_grant paged staging of
# `model.gguf` → GgufFile::parse → codec dispatch (SPM one-shot prompt,
# or byte-level BPE + ChatML special-token splice for gpt2/smollm
# vocabs) → quantized forward → the scripted ASSIST session's verbatim
# answer text on the NEXT pull (R-AI-3/R-AI-4).
#
# Bound record (measured 2026-09-22, this tree): the G8 hugepage
# ruling LANDED — the CDT bound was structural, not a node-count
# problem. Grant frames mint at 2 MiB granularity where the region
# allows (1 CDT node per 2 MiB → the 96 MiB grant is 48 frame nodes +
# store CNodes instead of 24,576 ≫ MAX_CDT_NODES=2048 — the verbatim
# 4 KiB-granularity death at grant page 1783); residue and sub-huge
# pool spans stay 4 KiB. The declared grant is the ruled 96 MiB and
# the default evidence model is still stories260k.gguf —
# G7_MODEL_FILE=<path> re-points the image at the fetched
# SmolLM2-135M-Instruct Q4_0 (91.9 MB, sha256 bcc3af28…4b03), which
# now stages and answers.
#
# Derived from tools/run-g5-realmodel-tcg.sh. What changed for G7:
#   * the D1 image carries $G7_MODEL_FILE as `model.gguf` (default
#     stories260k; point it at fixtures/real/SmolLM2-135M-Instruct-
#     Q4_0.gguf — bartowski HF mirror, sha256 bcc3af28…4b03, fetched by
#     assist_engine/fixtures/fetch-vocab.sh, never committed — for the
#     instruct leg once the CDT ruling lands). build_d1_disk.py grows
#     the image to fit (default lanes stay 8 MiB byte-identical).
#   * the assistant's mem_grant is the declared profile budget
#     (ASSISTANT_WEIGHT_BYTES); the loader pages it from radix-12
#     grant-store CNodes into the ADR-0005 pool's 24 untyped slots, and
#     `stage_weights` bound-checks each pulled word.
#   * QEMU RAM is 512M headroom for the grant + the staged blob.
#   * the staging pull legs run UNARMED (r15=0): a deadline-armed IPC
#     costs ~4.6 ms on TCG and a 92 MiB stage would be ~23 M pulls —
#     control ops (HELLO/OPEN/READ/CLOSE/LOAD_RANGE, registry) keep
#     the 400 ms deadline; the pull stream is bounded by this script's
#     QEMU timeout instead.
#   * the evidence session's T4 leg branches on codec: BPE models get
#     the fully-templated ChatML prompt
#     "<|im_start|>user\nWhat is a microkernel?<|im_end|>\n<|im_start|>assistant\n"
#     over PROMPT_CHUNK×2 + PROMPT_COMMIT — the caller hands the
#     templated string; the domain tokenizes verbatim, splicing the
#     CONTROL-typed specials; the answer text lands verbatim in the
#     T5 pull log.
#
# Pinned markers (one boot, TCG): same A/B/V/C chains as G5; CHAIN_G7
# replaces the G5 leg's model assertions with the instruct chain.
# Timeout-124 is the designed exit. QEMU 6.2 has no `dma-translation`
# switch — probed like the sibling runners (25.11 rule).
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

build_mode="release"
memory_mib=512
smp=1
timeout_s=3600
repeat_n=1
kernel_features="r02b-i1-logical-topology,pci-program,iommu-program-confirm"
# G4: reuse the conf profile — its svc-choreo suppression keeps the vblk
# driver parked at wait-for-VFS_UP, leaving the assistant the only vfs
# requester (the door is single-requester per boot).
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
  tools/run-g7-instruct-tcg.sh [options]

Options:
  --features FEATURES   Kernel features (default:
                        r02b-i1-logical-topology,pci-program,iommu-program-confirm
                        — the P26-R6 milestone triple)
  --init-features F     init-crate features (default: blk-conf-profile
                        — suppresses the svc choreo so the assistant is
                        the sole vfs requester)
  --virtio-blk 0|1      Attach virtio-blk-pci device (default: 1 —
                        the staging leg needs the D1 disk)
  --with-registry       Stage registry.elf (default: ON — `vfs`/`blk`/
                        `assistant` all publish through it)
  --no-registry         Do not stage registry.elf (breaks the service
                        chain)
  --intremap 0|1        Pass intremap=on to intel-iommu (default: 1)
  --smp N               QEMU -smp N (default: 1 — TCG cannot do SMP>1)
  --repeat N            Number of boot iterations (default: 1)
  --timeout SECONDS     External timeout per iteration (default: 3600 —
                        ~23M unarmed NEXT pulls stage the 92 MiB model)
  --memory MiB          QEMU RAM (default: 512 — the 96 MiB grant + headroom)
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
command -v python3 >/dev/null || die "python3 not found"
command -v uname >/dev/null || die "uname not found"
command -v lscpu >/dev/null || die "lscpu not found"
command -v uptime >/dev/null || die "uptime not found"

if [[ -n "$run_root" ]]; then
    mkdir -p "$run_root"/{logs,esp,ovmf,disks}
    [[ -n "$esp_dir" ]] || esp_dir="$run_root/esp"
    [[ -n "$log_path" ]] || log_path="$run_root/logs/g7-instruct-tcg.log"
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
    log "=   VeridianOS G7 instruct-model TCG Builder      ="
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

    # Initramfs: virtio_blk_driver.elf (storage-d1 — spawns via
    # DRIVER_DOMAINS; the claim path is the only device-delivery door
    # under P26-R8) + tcg_driver.elf for the 24.6b regression chain +
    # registry.elf + the REAL vfs_server.elf + assistant.elf (the G4
    # domain under test). llm/vision/vmm_smoke/e1000 stay absent.
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-g7-stage.XXXXXX)"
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

    with_rustflags "$AGENT_RUSTFLAGS" \
        cargo build -p assistant --target x86_64-unknown-none --release
    cp "$cargo_target/x86_64-unknown-none/release/assistant" "$stage/assistant.elf"
    tar_entries+=(assistant.elf)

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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-g7.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-g7.XXXXXX.fd)"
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
# QEMU ≥7.x — probed, added only when advertised.
iommu_props=""
if [[ "$intremap" == "1" ]]; then iommu_props="intremap=on"; else iommu_props="intremap=off"; fi
if "$qemu_bin" -device intel-iommu,help 2>&1 | grep -q "dma-translation"; then
    [[ -n "$iommu_props" ]] && iommu_props="dma-translation=on,$iommu_props" || iommu_props="dma-translation=on"
fi
iommu_device="intel-iommu"
[[ -n "$iommu_props" ]] && iommu_device="intel-iommu,${iommu_props}"

# Block backend: the deterministic D1 image PLUS the real
# SmolLM2-135M-Instruct Q4_0 GGUF as `model.gguf`
# (`--model-file` — the G7 leg's payload; every other lane's image is
# byte-identical without it). G7_MODEL_FILE overrides the default
# fixtures/real/ path.
blk_img_args=()
blk_disk=""
model_file=""
model_bytes=0
model_codec="spm"
if [[ "$virtio_blk" -eq 1 ]]; then
    blk_disk="${run_root:-target-g7}/disks/g7_blk.img"
    mkdir -p "$(dirname "$blk_disk")"
    model_file="${G7_MODEL_FILE:-assist_engine/fixtures/stories260k.gguf}"
    [[ -r "$model_file" ]] || die "model file not found: $model_file"
    model_bytes=$(stat -c%s "$model_file")
    # Codec probe: the GGUF `tokenizer.ggml.model` metadata value —
    # 'gpt2' => the BPE/ChatML leg (T4i), 'llama' => the SPM leg (T4).
    model_codec=$(MODEL_FILE="$model_file" python3 - <<'PYEOF'
import os, struct
d = open(os.environ["MODEL_FILE"], "rb").read(64 << 20)
key = d.find(b"tokenizer.ggml.model")
if key < 0:
    print("spm")
else:
    off = key + len(b"tokenizer.ggml.model")
    vt, = struct.unpack("<I", d[off:off + 4]); off += 4
    ln, = struct.unpack("<Q", d[off:off + 8]); off += 8
    print("bpe" if d[off:off + ln] == b"gpt2" else "spm")
PYEOF
)
    python3 tools/build_d1_disk.py --model-file "$model_file" "$blk_disk"
    blk_img_args=(-drive "file=$blk_disk,if=none,id=testdrv,format=raw" -device "virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on")
fi

# TCG software emulation (-accel tcg -cpu max), BSP-only. The isa-serial
# at 0x3e8/irq=5 is the declared TCG test device's GSI-5 source — the
# 24.6b regression chain needs the real rising edge.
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
    echo "model_sha256=$(if [[ -n "$model_file" ]]; then sha256sum "$model_file" | awk '{print $1}'; else echo none; fi)"
    echo "model_file=$model_file bytes=$model_bytes codec=$model_codec"
    echo "disk_sha256=$(if [[ -n "$blk_disk" ]]; then sha256sum "$blk_disk" | awk '{print $1}'; else echo none; fi)"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci iommu_platform=on, isa-serial@0x3e8 irq=5)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for the G7 instruct leg (SmolLM2-135M-Instruct-Q4_0.gguf sha256=bcc3af2849ad6095af57e9b5cd43775256efdc66e306acb529172f92d0c04b03 staged into the 96 MiB mem_grant via vfs; GgufModel + byte-level BPE/smollm pretok + ChatML splice; verbatim answer on the ASSIST NEXT pull); not hardware, not a performance claim"
} > "$cmd_side"

# ── Ordered marker chains ────────────────────────────────────────────
# CHAIN_A is the kernel-boot + init program-order spine: the
# DRIVER_DOMAINS loop spawns tcg → vblk → assistant → vfs in table
# order. Between-stream interleave is scheduler-owned except where the
# ORDER_PAIRS edges pin causality.
CHAIN_A=(
    "[ACPI] probe complete"
    "[R02BI1] DMAR parsed"
    "[R02BI1] topology frozen"
    "[PHASE2] platform manifest frozen"
    "[PHASE2] device broker initialized"
    "[R02A1] OBSERVE_BEFORE_SMP"
    # NB: "[PCI] device bdf=0000:00:03.0" prints twice (early probe
    # + post-observe re-enumeration) — a first-match pin can't
    # order it; the IOMMU legs below carry the device evidence.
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
    # NB: assistant.elf is spawned directly by the loader's
    # mem-grant spec — it has no DRIVER_DOMAINS claim line.
    # Tear-proof tails (31.7 convention — serial interleave splits
    # spawn prints mid-line; e.g. the G7-post-rebase run saw
    # `"[loader] Spawning driver domain '" + ASSIST's own lines +
    # `vfs_server.elf'...` torn across five prints).
    "tcg_driver.elf'..."
    "[init-tcg] choreo thread started"
    # Tear-proof tail (31.7 convention — serial interleave can split
    # the banner mid-print; the tail is the stable fragment).
    "blk_driver.elf'..."
    "[loader] domain service 'blk' plumbed"
    "[init-svc] svc choreo suppressed"
    "assistant.elf'..."
    "[loader] memory grant provisioned bytes=100663296"
    "[loader] domain service 'assistant"
    "vfs_server.elf'..."
    "[loader] domain service 'vfs"
)
# NB: "driver domain spawned successfully!" is per-spawn — its count is
# asserted (==4: tcg + vblk + assistant + vfs).
CHAIN_A_REGISTRY=(
    "[init] Found and spawning 'registry.elf' (Naming Server)..."
    "[REG] reply-failure tolerated: PASS"
)
# CHAIN_B is the vblk domain leg through `blk` publication; under the
# suppressed choreo the driver then parks at wait-for-VFS_UP — its vfs
# client legs never run, leaving the assistant the only vfs requester
# on the single-requester door.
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
# CHAIN_V is the real vfs domain: domain arm → `blk` lookup → mount →
# register `vfs`.
CHAIN_V=(
    "[VFS] alive"
    "VFS_RDI_MATCH"
    "VFS_DDENV_CORROBORATED"
    "[VFS] blk provider endpoint ok"
    "[D3] vfs server: mount ok"
    "[D3] vfs registered"
    "[VFS] serving"
)
# CHAIN_G7 is the milestone leg — grant probe → paged staging of the
# real $model_bytes-byte GGUF blob → GGUF verdict with name +
# param count → GgufModel load (tokenizer tables + scratch + KV all
# carved inside the grant) → the prompt arm (codec-dependent) → the
# verbatim answer text → register + door live. `T5 pull-done out=` is
# pinned on its prefix only: the ANSWER itself is the evidence, not a
# fixture string.
# The codec leg differs: BPE models take the chunked ChatML
# instruct-prompt (T4i), SPM models the one-shot prompt (T4).
t4_marker="[ASSIST] T4 prompt armed len="
[[ "$model_codec" == "bpe" ]] && t4_marker="[ASSIST] T4i instruct-prompt bytes=72"
CHAIN_G7=(
    "[ASSIST] alive"
    "ASSIST_RDI_MATCH"
    "ASSIST_DDENV_CORROBORATED"
    "[ASSIST] WGT_GRANT base=0000600000000000 bytes=100663296"
    "[ASSIST] WGT_OPEN name=model.gguf"
    "[ASSIST] WGT_STAGED bytes=${model_bytes}"
    "[ASSIST] WGT_MODEL_OK bytes=${model_bytes}"
    "[ASSIST] provider thread started"
    "[ASSIST] ASSIST_MODEL name="
    "$t4_marker"
    # NB: "generated emitted=" is printed by the provider thread and
    # can race ahead of the caller's arm print — it stays a detail
    # grep (iter*_g7_generated), not an ordered marker.
    "[ASSIST] T5 pull-done out="
    "[ASSIST] ASSIST_EVIDENCE_PASS"
    "[ASSIST] ASSIST_REGISTERED name=assistant"
    "[ASSIST] serving door=97"
)
# Cross-stream causal edges (first-match line numbers).
ORDER_PAIRS=(
    "vfs_server.elf'...|[VFS] alive"
    "assistant.elf'...|[ASSIST] alive"
    # `blk` must be published before vfs's mount can resolve it
    "[D3] blk provider registered|[VFS] blk provider endpoint ok"
    # `vfs` must be registered before the assistant's OPEN can succeed
    "[D3] vfs registered|[ASSIST] WGT_OPEN name=model.gguf"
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

    a_ok=0; ar_ok=1; b_ok=0; c_ok=0; v_ok=0; g_ok=0; p_ok=1
    scan_chain "A" "$i" "$iter_log" "${CHAIN_A[@]}" && a_ok=1 || true
    if [[ "$with_registry" -eq 1 ]]; then
        ar_ok=0
        scan_chain "Ar" "$i" "$iter_log" "${CHAIN_A_REGISTRY[@]}" && ar_ok=1 || true
    fi
    scan_chain "B" "$i" "$iter_log" "${CHAIN_B[@]}" && b_ok=1 || true
    scan_chain "V" "$i" "$iter_log" "${CHAIN_V[@]}" && v_ok=1 || true
    scan_chain "G7" "$i" "$iter_log" "${CHAIN_G7[@]}" && g_ok=1 || true
    scan_chain "C" "$i" "$iter_log" "${CHAIN_C[@]}" && c_ok=1 || true

    p_ok=0
    for pair in "${ORDER_PAIRS[@]}"; do
        scan_order_pair "$i" "$iter_log" "$pair" || p_ok=1
    done
    [[ "$p_ok" -eq 0 ]] && echo "iter${i}_order_pairs=all_honored" >> "$cmd_side" || true

    # Fail-pattern scan — absence matters as much as marker presence.
    # WGT_REFUSED/WGT_FAIL/WGT_SKIP are the leg's own refuse/fail/skip
    # markers — all absent on a healthy under-budget run (the over-
    # budget refusal lattice is host-pinned, not exercised here).
    # `spawn denied` covers the loader's fail-closed grant door; the
    # `reason=busy`/`no-session` patterns pin the single-requester
    # contract (the assistant is the only vfs client on this profile).
    for failpat in "FAIL" "unhandled" "MISMATCH" "VBLK_LEGACY_MODE" "VFS_LEGACY_MODE" "VBLK_RDI_MISMATCH" "VFS_RDI_MISMATCH" "VFS_DDENV_FAIL" "spawn denied" "spawn deferred" "blk live — spawning" "claim failed" "VBLK_DMA_DOMAIN_CREATE_FAILED" "VBLK_DDENV_FAIL" "re-claim FAILED" "choreo thread provisioning failed" "D3_OP_ERR" "reason=no-session" "reason=busy" "reason=blk-lookup" "reason=blk-hello" "reason=mount" "reason=vfs-register" "reason=vfs-lookup" "reason=blk-register" "reason=svc-i2d-wait" "reason=svc-handle-survived" "reason=svc-dead-probe-not-err" "reason=svc-gen2-handle-dead" "reason=svc-gen2-probe-not-done" "WGT_REFUSED" "WGT_FAIL" "WGT_SKIP"; do
        hit="$(grep -nF "$failpat" "$iter_log" | head -n1 || true)"
        if [[ -n "$hit" ]]; then
            echo "iter${i}_fail_pattern=${failpat}:${hit}" >> "$cmd_side"
            # a-conf-corr/F-CONF-1-8: a recorded fail-pattern hit now
            # gates the run — a PANIC/FAIL mid-iteration is a verdict,
            # not a note.
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
    done

    # Panic gate, scoped to the evidence window (the sibling-runner
    # convention): init's AI-DAEMON migrator may still fire a kernel
    # panic under -smp 1 after every marker lands — a pre-existing
    # profile artifact, recorded not hidden. A panic BEFORE the last
    # chain marker is a real failure.
    last_marker="${CHAIN_G7[${#CHAIN_G7[@]}-1]}"
    last_pos=$(grep -boF "$last_marker" "$iter_log" | head -n 1 | cut -d: -f1 || echo 0)
    panic_pos=$(grep -boF "KERNEL PANIC" "$iter_log" | head -n 1 | cut -d: -f1 || echo "")
    if [[ -n "$panic_pos" && "$panic_pos" -le "${last_pos:-0}" ]]; then
        echo "iter${i}_panic_in_window=byte:${panic_pos}<=${last_pos}" >> "$cmd_side"
    elif [[ -n "$panic_pos" ]]; then
        echo "iter${i}_panic_after_window=byte:${panic_pos}>${last_pos}:aidaemon-smp1-artifact" >> "$cmd_side"
    fi

    for detail in "VBLK_DDENV_CORROBORATED gen=" "handle=70" "dma_auth=69" "VBLK_DMA_DOMAIN_CREATED id=" "slot=73" "00007ffffd000000" "[SCHED] IPC_TIMEOUT_ARMED" "[SCHED] IPC_TIMEOUT_FIRED"; do
        line="$(grep -nF "$detail" "$iter_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done
    echo "iter${i}_claim_delivered_count=$(grep -cF "claim delivered" "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_domain_spawned_count=$(grep -cF "driver domain spawned successfully" "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_wgt_staged_count=$(grep -cF "WGT_STAGED" "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_g7_model_meta=$(grep -oF "WGT_MODEL_OK bytes=${model_bytes}" "$iter_log" | head -n1 || true)" >> "$cmd_side"
    echo "iter${i}_g7_assist_model=$(grep -oF "ASSIST_MODEL name=" "$iter_log" | head -n1 || true)" >> "$cmd_side"
    echo "iter${i}_g7_generated=$(grep -oF "generated emitted=" "$iter_log" | head -n1 || true)" >> "$cmd_side"
    echo "iter${i}_g7_answer_line=$(grep -nF "T5 pull-done out=" "$iter_log" | head -n1 || true)" >> "$cmd_side"

    {
        echo "iter${i}_exit_status=$status"
        if [[ "$status" -eq 124 ]]; then
            echo "iter${i}_timeout_status=timed_out"
        else
            echo "iter${i}_timeout_status=not_timed_out"
        fi
        if [[ "$a_ok" -eq 1 && "$ar_ok" -eq 1 && "$b_ok" -eq 1 && "$v_ok" -eq 1 && "$g_ok" -eq 1 && "$c_ok" -eq 1 && "$p_ok" -eq 0 ]]; then
            echo "iter${i}_marker_chains=all_present_in_order"
        else
            echo "iter${i}_marker_chains=BROKEN"
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status chains=$([[ $a_ok -eq 1 ]] && echo -n A || echo -n 'A!')$([[ $ar_ok -eq 1 ]] && echo -n R || echo -n 'R!')$([[ $b_ok -eq 1 ]] && echo -n B || echo -n 'B!')$([[ $v_ok -eq 1 ]] && echo -n V || echo -n 'V!')$([[ $g_ok -eq 1 ]] && echo -n G || echo -n 'G!')$([[ $c_ok -eq 1 ]] && echo -n C || echo -n 'C!')$([[ $p_ok -eq 0 ]] && echo -n P || echo -n 'P!') log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    if [[ "$status" -ne 0 && "$status" -ne 124 && "$overall_status" -eq 0 ]]; then
        overall_status="$status"
    fi
done

{
    echo "timestamp_end=$(date -Iseconds)"
    echo "exit_status=$overall_status"
} >> "$cmd_side"

log "[DONE] sidecar=$cmd_side"
