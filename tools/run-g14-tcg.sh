#!/usr/bin/env bash
# run-g14-tcg.sh — Track G.14 evidence: assistant memory
# AUTO-INJECTION — the `[memory]` block the shared `assist_turn`
# prepends inside every turn's PROMPT bytes, bounded. G.12 landed
# the `assist_mem_<slug>` write arm; G.14 is the read half: before a
# turn's PROMPT goes on the wire the client runs ONE bounded census
# drain (`mem_drain`, the write arm's own) and renders each found
# `assist_mem_<slug>`'s bytes as `<slug>: <text>` lines under
# `[memory]\n … [/memory]\n` — preamble → memory → history → turn,
# verbatim inside ordinary PROMPT bytes (zero new wire ops, R-AI-4
# unchanged — client-side text assembly, `tool_use` stays honest).
#
# Bounds under test: `MEM_INJECT_FILE_MAX=192` per-file slice with
# the `+? more` trunc mark; `MEM_INJECT_TOTAL_MAX=384` whole-block
# bound (whole lines dropped oldest-first in census order — never
# half-slugs); the prompt bound `≤ASSIST_MAX_PROMPT_BYTES=1024` pays
# `history` first, then memory lines oldest-first —
# `MEM_INJECT_EVICT files=<d> hist=<d>` records both counters.
#
# THE SESSION (one scripted serial run exercises the whole G.14
# claim, every marker checked in order):
#   boot spine → in-domain legs T14..T21 → `run ask` (the G.11/G.12
#   nine legs verbatim — t7's write makes the NEXT prompt carry the
#   block: `[MEM] mem_inject=1 inject_bytes=41` + the slug line in
#   the domain's own SPLICE text) → `ls tmp:` → `tool cat …` → the
#   G.12 write-arm legs verbatim (scratch/third/boot.log/hist/notes
#   overwrite/cat) — every one now printing `[MEM] mem_inject=` →
#   fatten both mem files past 192B via shell `write`/`append`
#   (blocks sum >384B → `tool ls` shows `MEM_INJECT_EVICT files=1`,
#   the OLDEST file's whole line dropped, the survivor ending
#   `+? more`) → build an ~900B `bigfile` → `tool cat tmp:bigfile`
#   (the ~900B `t\n` + the 228B block over the 1024 stage →
#   `MEM_INJECT_EVICT files=2 hist=0` — memory drops only when
#   history can't pay; `mem_inject=0` that turn) → `rm` the oldest
#   mem file → `tool ls` (the block returns, no evict — the drop
#   was cap-forced, not sticky) → `quit`. Non-regression: before
#   t7's write every turn logs `mem_inject=0` and no `[memory]`
#   bytes reach any SPLICE.
#
# QEMU's `-chardev pipe` exposes COM1 as host FIFOs; each command
# gates on the next `[SHELL] cmd=` marker or the spawned program's
# exit marker — never wall-clock — so TCG jitter can't desync it.
# Timeout-124 is the designed exit. TCG only.
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

manifest_path="${USERLAND_MANIFEST:-manifest/userland.toml}"
build_mode="release"
memory_mib=256
smp=1
timeout_s=2400
repeat_n=1
kernel_features="r02b-i1-logical-topology,pci-program,iommu-program-confirm"
init_features="blk-conf-profile"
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
  tools/run-g14-tcg.sh [options]

Options:
  --manifest PATH       Composition manifest (default:
                        manifest/userland.toml — G.14 needs the
                        assistant + tmpfs + shell + ask members)
  --features FEATURES   Kernel features (default:
                        r02b-i1-logical-topology,pci-program,iommu-program-confirm)
  --init-features F     init-crate features (default: blk-conf-profile)
  --intremap 0|1        Pass intremap=on to intel-iommu (default: 1)
  --smp N               QEMU -smp N (default: 1 — TCG cannot do SMP>1)
  --repeat N            Number of boot iterations (default: 1)
  --timeout SECONDS     External timeout per iteration (default: 1500 —
                        the assistant's ~150k-word staging leg is slow
                        under TCG)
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
        --manifest) manifest_path="${2:?}"; shift 2 ;;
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
[[ "$smp" == "1" ]] || die "TCG fixture is pinned to -smp 1"

export PATH="$PATH:$HOME/.cargo/bin"
command -v cargo >/dev/null || die "cargo not found"
command -v rustc >/dev/null || die "rustc not found"
command -v "$qemu_bin" >/dev/null || die "qemu-system-x86_64 not found"
command -v timeout >/dev/null || die "timeout not found"
command -v tar >/dev/null || die "tar not found"
command -v mkfifo >/dev/null || die "mkfifo not found"
command -v python3 >/dev/null || die "python3 not found"
[[ -f "$manifest_path" ]] || die "manifest not found: $manifest_path"

if [[ -n "$run_root" ]]; then
    mkdir -p "$run_root"/{logs,esp,ovmf,serial,disks}
    [[ -n "$esp_dir" ]] || esp_dir="$run_root/esp"
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-g14-tcg.log"
    : "${CARGO_TARGET_DIR:=$run_root/target}"
    export CARGO_TARGET_DIR
fi

[[ -n "$log_path" ]] || die "--log or --run-root required"
[[ -n "$esp_dir" ]] || die "--esp or --run-root required"
mkdir -p "$(dirname "$log_path")" "$esp_dir"

serial_base="${log_path%.log}.com1"
mkdir -p "$(dirname "$serial_base")"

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

# Manifest-driven staging — identical to run-userland-tcg.sh: every
# declared member builds and stages under its declared elf name.
manifest_rows=()
while IFS='|' read -r m_name m_kind m_elf m_package m_run m_features m_optional; do
    manifest_rows+=("$m_name|$m_kind|$m_elf|$m_package|$m_run|$m_features|$m_optional")
done < <(python3 tools/manifest.py members)
[[ "${#manifest_rows[@]}" -gt 0 ]] || die "manifest declared no members: $manifest_path"
log "[MANIFEST] $manifest_path declares ${#manifest_rows[@]} members"
tar_entries=()

build_disk() {
    local features="$1"
    local cargo_target="${CARGO_TARGET_DIR:-$project_root/target}"

    log "=================================================="
    log "=   VeridianOS G.14 mem-inject TCG Builder (manifest)      ="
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

    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-g14-stage.XXXXXX)"
    else
        mkdir -p "$stage"
    fi

    tar_entries=()
    local row m_name m_kind m_elf m_package m_run m_features m_optional
    for row in "${manifest_rows[@]}"; do
        IFS='|' read -r m_name m_kind m_elf m_package m_run m_features m_optional <<< "$row"
        [[ "$m_kind" == "init" ]] && continue
        local feat_args=()
        [[ -n "$m_features" ]] && feat_args+=(--features "$m_features")
        with_rustflags "$AGENT_RUSTFLAGS" \
            cargo build -p "$m_package" --target x86_64-unknown-none --release "${feat_args[@]}"
        cp "$cargo_target/x86_64-unknown-none/release/$m_package" "$stage/$m_elf"
        tar_entries+=("$m_elf")
        log "[BUILD] staged $m_elf <- package $m_package (kind=$m_kind)"
    done

    (cd "$stage" && tar --format=ustar -cf initramfs.tar "${tar_entries[@]}")

    local target_dir="$cargo_target/x86_64-unknown-none/${build_mode}"
    local uefi_dir="$cargo_target/x86_64-unknown-uefi/${build_mode}"

    local kernel_elf="${target_dir}/veridian-kernel"
    local kernel_bin="${target_dir}/veridian-kernel.bin"
    local objcopy
    objcopy="$(command -v llvm-objcopy || command -v objcopy)"
    "$objcopy" -O binary "$kernel_elf" "$kernel_bin"

    mkdir -p "$esp_dir/EFI/BOOT" "$esp_dir/EFI/veridian"
    cp "${uefi_dir}/veridian-bootloader.efi" "$esp_dir/EFI/BOOT/BOOTX64.EFI"
    cp "$kernel_bin" "$esp_dir/EFI/veridian/kernel.bin"
    cp "${target_dir}/init" "$esp_dir/EFI/veridian/init.elf"
    cp "$stage/initramfs.tar" "$esp_dir/EFI/veridian/initramfs.tar"
    log "[BUILD] esp staged: BOOTX64.EFI kernel.bin init.elf initramfs.tar (${#tar_entries[@]} members)"
}

find_ovmf_args() {
    local ovmf_vars_runtime
    if [[ -n "$run_root" ]]; then
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-g14.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-g14.XXXXXX.fd)"
    fi
    local code="" vars=""
    for candidate in /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd; do
        [[ -f "$candidate" ]] && code="$candidate" && break
    done
    for candidate in /usr/share/OVMF/OVMF_VARS_4M.fd /usr/share/OVMF_VARS.fd; do
        [[ -f "$candidate" ]] && vars="$candidate" && break
    done
    if [[ -n "$code" && -n "$vars" ]]; then
        cp "$vars" "$ovmf_vars_runtime"
        ovmf_args=(-drive "if=pflash,format=raw,readonly=on,file=$code" -drive "if=pflash,format=raw,file=$ovmf_vars_runtime")
        return
    fi
    for candidate in /usr/share/ovmf/OVMF.fd /usr/share/qemu/OVMF.fd target/ovmf/OVMF.fd; do
        if [[ -f "$candidate" ]]; then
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

iommu_props=""
if [[ "$intremap" == "1" ]]; then iommu_props="intremap=on"; else iommu_props="intremap=off"; fi
if "$qemu_bin" -device intel-iommu,help 2>&1 | grep -q "dma-translation"; then
    [[ -n "$iommu_props" ]] && iommu_props="dma-translation=on,$iommu_props" || iommu_props="dma-translation=on"
fi
iommu_device="intel-iommu"
[[ -n "$iommu_props" ]] && iommu_device="intel-iommu,${iommu_props}"

# The D1 disk carries stories260k.gguf as model.gguf (the staged real
# model the conversation turns decode on).
blk_disk="/tmp/g14-disks/g14_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/g14_d1.img"
mkdir -p "$(dirname "$blk_disk")"
if [[ -f assist_engine/fixtures/stories260k.gguf ]]; then
    python3 tools/build_d1_disk.py --model-file assist_engine/fixtures/stories260k.gguf "$blk_disk"
else
    python3 tools/build_d1_disk.py "$blk_disk"
fi
blk_img_args=(-drive "file=$blk_disk,if=none,id=testdrv,format=raw" -device "virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on")

rm -f "${serial_base}.in" "${serial_base}.out"
mkfifo "${serial_base}.in" "${serial_base}.out"
exec 8<>"${serial_base}.in"

qemu_args=(
    -accel tcg
    -cpu max
    -machine q35
    -m "${memory_mib}M"
    -smp "$smp"
    -chardev "pipe,id=com1,path=$serial_base"
    -serial chardev:com1
    -monitor none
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
log "[QEMU] log=$log_path serial_pipe=$serial_base timeout=${timeout_s}s features=$kernel_features smp=$smp repeat=$repeat_n manifest=$manifest_path"

cmd_side="${log_path%.log}.cmd.txt"
cpu_model="$(lscpu 2>/dev/null | sed -n 's/^Model name:[[:space:]]*//p' | head -n 1)"
load_avg="$(uptime 2>/dev/null)"
{
    echo "timestamp_start=$(date -Iseconds)"
    echo "manifest=$manifest_path"
    echo "features=$kernel_features"
    echo "init_features=${init_features:-<default>}"
    echo "smp=$smp"
    echo "timeout_s=$timeout_s"
    echo "repeat=$repeat_n"
    echo "qemu_version=$("$qemu_bin" --version | head -n 1)"
    echo "iommu_device=$iommu_device"
    echo "serial_backend=-chardev pipe,id=com1,path=$serial_base (-serial chardev:com1); guest RX scripted via ${serial_base}.in, guest TX drained from ${serial_base}.out"
    echo "script=LF for console evidence client at 'irq4 armed'; then prompt+pm-gated: help, run ask (nine G.11/G.12 legs verbatim; [MEM] mem_inject=0 until t7's write -> mem_inject=1 on the very next prompt, slug line in SPLICE), ls tmp:, tool cat tmp:assist_mem_notes, tool write|assist_mem_scratch, tool write|assist_mem_third (refused mem-bound), tool write|boot.log (refused bad-name), tool write|assist_history_9 (refused bad-name), tool write|assist_mem_notes (overwrite ok), tool cat (verbatim) — every leg logging [MEM] mem_inject=; write/append x3 fatten notes+scratch past MEM_INJECT_FILE_MAX=192 each, tool ls tmp: (block >MEM_INJECT_TOTAL_MAX=384 -> MEM_INJECT_EVICT files=1, oldest dropped, survivor +? more), write/append x8 -> ~900B bigfile, tool cat tmp:bigfile (~900B t\\n + 228B block >1024 -> MEM_INJECT_EVICT files=2 hist=0, mem_inject=0), rm tmp:assist_mem_notes, tool ls tmp: (block returns, no evict), quit"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for Track G.14 — assistant memory AUTO-INJECTION: every turn's PROMPT bytes prepend a bounded [memory]\\n<slug>: <text>…[/memory]\\n block (census order, MEM_INJECT_FILE_MAX=192 slice with +? more, MEM_INJECT_TOTAL_MAX=384 whole-line bound, history pays the 1024 stage before memory drops oldest-first, MEM_INJECT_EVICT files=N hist=N) — zero new wire ops, R-AI-4 unchanged, tool_use stays honest; G.11/G.12 legs re-run verbatim — not hardware, not a performance claim"
} > "$cmd_side"

# ── Ordered marker chains ────────────────────────────────────────────
# CHAIN_A: kernel-boot + init program-order spine through the
# DRIVER_DOMAINS spawns in table order.
CHAIN_A=(
    "[ACPI] probe complete"
    "[R02BI1] DMAR parsed"
    "[R02BI1] topology frozen"
    "[PCI] device bdf=0000:00:03.0"
    "[PHASE2] platform manifest frozen"
    "[PHASE2] device broker initialized"
    "[R02A1] OBSERVE_BEFORE_SMP"
    "[IOMMU] program start confirm_te=true"
    "[IOMMU][VT-d] prepared Root table segment=0"
    "[IOMMU][VT-d] program start unit=0"
    "[IOMMU][VT-d] root table address written"
    "[IOMMU][VT-d] root table pointer accepted"
    "[IOMMU][VT-d] context+iotlb invalidation ok"
    "[IOMMU][VT-d] faults cleared"
    "[IOMMU][VT-d] translation enable requested"
    "[IOMMU][VT-d] translation enabled"
    "[IOMMU] program complete dry_run=false te_enabled_units=1"
    "[PHASE3] iommu self-test start"
    "[PHASE3] iommu roundtrip PASS"
    "[PHASE3] iommu fault-path PASS"
    "[IOMMU] drain pass post-program"
    "[PHASE4] broker provisioned virtio-blk"
    "[init] Initramfs loaded successfully at ring 3!"
    "blk_driver.elf'..."
    "'blk' plumbed"
    "assistant.elf'..."
    "[loader] memory grant provisioned bytes="
    "'assistant' plumbed"
    "vfs_server.elf'..."
    "'vfs' plumbed"
    "console.elf"
    "'console' plumbed"
    "tmpfs.elf'..."
    "'tmpfs' plumbed"
    "shell.elf'..."
    "'shell' plumbed"
    "[SPAWN] door thread armed"
    "[SPAWN] registered as pm"
)
CHAIN_R=(
    "[init] Found and spawning 'registry.elf' (Naming Server)..."
    "[REG] reply-failure tolerated: PASS"
)
CHAIN_B=(
    "[VBLK] boot arg0="
    "VBLK_RDI_MATCH"
    "VBLK_DDENV_CORROBORATED"
    "VBLK_DMA_DOMAIN_CREATED"
    "[D1] driver alive"
    "[D1] queue ready"
    "[D1] blk status ok"
    "[D1] superblock magic VRD1FS"
    "[D1] VFS mount ok"
    "[D3] blk provider registered"
)
CHAIN_V=(
    "[VFS] alive"
    "VFS_RDI_MATCH"
    "VFS_DDENV_CORROBORATED"
    "[VFS] blk provider endpoint ok"
    "[D3] vfs server: mount ok"
    "[D3] vfs registered"
    "[VFS] serving"
)
# CHAIN_G: the assistant's staging + v2 evidence legs — the in-domain
# mailbox legs run before the name publishes: the wire gates, the
# 2-turn splice, ctx eviction, SAVE, RESUME, the hostile-transcript
# refusal. `XSCR_SAVE` (the T17 explicit save) precedes
# `XSCR_RESUME` (the T18 restored mint); T19's refused resume lands
# inside that same window — the leg names name it.
CHAIN_G=(
    "[ASSIST] alive"
    "ASSIST_RDI_MATCH"
    "[ASSIST] WGT_GRANT base=0000600000000000 bytes="
    "[ASSIST] WGT_OPEN name=model.gguf"
    "[ASSIST] WGT_STAGED bytes="
    "[ASSIST] T14 bounds hist_bytes="
    "[ASSIST] T14a save-on-v1-epoch refused ok"
    "[ASSIST] T14b hello-flags-discipline ok"
    "[ASSIST] T14c op-band-extended ok"
    "[ASSIST] T15 hello-v2 sid="
    "SPLICE turns=1"
    "SPLICE turns=2"
    "HIST_EVICT reason=ctx"
    "[ASSIST] T16 ctx-evict legs done"
    "XSCR_SAVE sid="
    "[ASSIST] T17 save bytes="
    "XSCR_AUTO_SAVE sid="
    "XSCR_RESUME turns="
    "[ASSIST] T18 resume ok"
    "XSCR_RESUME_REFUSED cause=malformed"
    "[ASSIST] T19 malformed-transcript refused ok"
    # T20 (M-G3-1): the namespace bound — fill to MAX_HISTORY_FILES,
    # then bound+1 persist reclaims the oldest own file; a foreign
    # CREATE still lands at bound+1; a foreign-deleted lineage
    # refuses typed and the retry heals; foreign pads survive a
    # reclaim under a full tmpfs.
    "XSCR_SAVE sid=1537"
    "XSCR_RECLAIM file=assist_history_769"
    "XSCR_SAVE sid=1793"
    "[ASSIST] T20c foreign-create ok"
    "XSCR_SAVE_REFUSED cause=lineage-gap"
    "XSCR_SAVE sid=2049"
    "[ASSIST] T20d lineage-gap refused+healed ok"
    "XSCR_RECLAIM file=assist_history_1281"
    "XSCR_SAVE sid=2305"
    "[ASSIST] T20e foreign-untouched ok"
    "[ASSIST] T20 namespace-bound ok"
    # T21 (m-G3-5): a well-formed forged ASCR on the lineage name —
    # the provenance witness refuses it typed.
    "XSCR_RESUME_REFUSED cause=forgery"
    "[ASSIST] T21 forged-transcript refused ok"
    "XSCR_RECLAIM file=assist_history_1537"
    "XSCR_SAVE sid=2561"
    "[ASSIST] ASSIST_EVIDENCE_PASS"
    "[ASSIST] ASSIST_REGISTERED name=assistant"
    "[ASSIST] serving door=97"
)
CHAIN_C=(
    "[CONSOLE] CONSOLE_RDI_MATCH rdi="
    "[CONSOLE] CONSOLE_DDENV_CORROBORATED devices=0"
    "[CONSOLE] provider thread started"
    "[CONSOLE] rx thread started"
    "[CONSOLE] provider ready"
    "[CONSOLE] console registered"
    "[CONSOLE] hello ack ver=1"
    "[CONSOLE] write ack bytes=8"
    "[CONSOLE] flush ack"
    "[CONSOLE] read byte=0x000000000000000a"
    "[CONSOLE] close ack"
    "[CONSOLE] serving door=97"
)
CHAIN_P=(
    "[CONSOLE] uart ioport enabled"
    "[CONSOLE] uart init 8n1 115200 fifo ier=dr"
    "[CONSOLE] irq4 bound notif=102"
    "[CONSOLE] irq4 armed"
)
CHAIN_X=(
    "[CONSOLE] irq4 fired"
    "[CONSOLE] rx byte=0x000000000000000a"
)
CHAIN_T=(
    "[TMPFS] alive"
    "[TMPFS] TMPFS_DDENV_CORROBORATED devices=0"
    "[TMPFS] arena bytes="
    "[TMPFS] tmpfs registered"
    "[TMPFS] serving door=97"
)
# CHAIN_S: the shell's scripted session — the dispatch markers' first
# occurrences (cmd=tool is a strict substring of cmd=toolrep; the nth-
# occurrence G11 chain pins the tool legs by their TOOL_EMIT text,
# which carries the scripted tag verbatim and is unique per command).
CHAIN_S=(
    "[SHELL] SHELL_RDI_MATCH rdi="
    "[SHELL] SHELL_DDENV_CORROBORATED devices=0"
    "[SHELL] shell registered"
    "[SHELL] console door="
    "[SHELL] console hello ack ver=1"
    "[SHELL] prompt up"
    "[SHELL] cmd=help"
    "[SHELL] cmd=run"
    "[SHELL] cmd=ls"
    "[SHELL] cmd=tool"
    "[SHELL] cmd=write"
    "[SHELL] cmd=append"
    "[SHELL] cmd=rm"
    "[SHELL] cmd=quit"
    "[SHELL] parked"
)
# Positional (nth-occurrence) chain — the G.11 leg repeats marker
# text across the run-ask legs and the shell-side scripted emits, so
# each entry pins its window via occurrence index (m-G2-2).
#
# Marker occurrence schedule:
#   XSCR_RESUME turns=/REFUSED — in-domain T18/T19 only (1 each)
#   XSCR_RESUME none — run-ask mint (1) + shell's first bind (2)
#   [ASK] TOOL_* — t3 once, t4 once, t5 ×4 + budget, t6 live-only
#   [SHELL] TOOL_* — the G.14 leg set: cat-recall (1 call), write
#     scratch (ok), write third (refused mem-bound), write boot.log
#     and write assist_history_9 (both refused bad-name), write
#     notes overwrite (ok), cat overwrite-verify (1 call)
#   [SHELL] ask sid= — one per `tool` verb touching a fresh sid (7)
CHAIN_G14=(
    # ── `run ask`: the spawned program's nine legs ──
    "1|[SHELL] cmd=run"
    "1|[ASK] alive"
    "1|[ASK] domain-arm corroborated"
    "1|XSCR_RESUME none"
    "1|[ASK] sid="
    # G.14: every turn's compose prints [MEM] — the run's first
    # turn has NO mem files → inject=0 (the non-regression leg).
    "1|[MEM] mem_inject=0"
    "1|[ASK] t1 emitted="
    "1|[ASK] t1 TOOL_LIVE tag="
    "1|[ASK] t2 emitted="
    "1|[ASK] t2 TOOL_LIVE tag="
    # t3 machinery — scripted tag → exec → result → splice → pull
    "1|[ASK] t3 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"ls tmp:\""
    "1|[ASK] TOOL_EXEC bytes="
    "1|[ASK] TOOL_RESULT bytes="
    "1|[ASK] TOOL_SPLICED sid="
    "1|[ASK] t3 emitted="
    # t4 refusal-into-transcript — `refused code=5` is the tool result
    "1|[ASK] t4 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_REFUSED code="
    "1|[ASK] t4 emitted="
    # t5 the named bound — the repeat emitter consumes TOOL_BUDGET
    "1|[ASK] t5 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_BUDGET used="
    "1|[ASK] TOOL_BUDGET exhausted"
    "1|[ASK] t5 emitted="
    # t6 the live model — honest verdict, parsed or prose
    "1|[ASK] t6 emitted="
    "1|[ASK] t6 TOOL_LIVE tag="
    # ── G.14: the write arm on ask's own tmpfs door ──
    # t7 `write|assist_mem_notes|beep likes pie` → `ok 14` spliced
    "1|[ASK] t7 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"write|assist_mem_notes|beep likes pie\""
    # t7's `t\n` splice turn is the FIRST prompt carrying the
    # block: 9+`notes: beep likes pie`21+1+10 = 41B injected;
    # the block's own bytes land in the domain's SPLICE text.
    "1|[MEM] mem_inject=1 inject_bytes=41"
    "1|[memory]"
    "1|[ASK] t7 emitted="
    # t8 `ls tmp:` surfaces the new dirent (cross-checked below) —
    # `call="ls tmp:"` occurrences at ASK: t3 + t5×4 + t8 = 6
    "1|[ASK] t8 TOOL_EMIT scripted tag="
    "6|[ASK] TOOL_CALL call=\"ls tmp:\""
    "1|[ASK] t8 emitted="
    # t9 `cat tmp:assist_mem_notes` — the same-session recall
    "1|[ASK] t9 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"cat tmp:assist_mem_notes\""
    "1|[ASK] t9 emitted="
    "1|[ASK] save bytes="
    "1|[ASK] closed"
    "1|[ASK] emitted="
    "1|[ASK] exit"
    # ── `ls tmp:` — the shell's own listing names the mem file ──
    "1|[SHELL] cmd=ls"
    # ── `tool cat tmp:assist_mem_notes` — a SECOND session recalls
    # the bytes ask wrote (the shell's sid, not ask's) ──
    "2|XSCR_RESUME none"
    "1|[SHELL] ask sid="
    "1|[SHELL] TOOL_EMIT scripted tag=\"cat tmp:assist_mem_notes\""
    "1|[SHELL] TOOL_CALL call=\"cat tmp:assist_mem_notes\""
    "1|[SHELL] TOOL_EXEC bytes="
    "1|[SHELL] TOOL_RESULT bytes="
    "1|[SHELL] TOOL_SPLICED sid="
    "1|[SHELL] ask save bytes="
    "1|[SHELL] tool done calls="
    # ── `tool write|assist_mem_scratch|…` — second mem file, ok ──
    "2|[SHELL] cmd=tool"
    "2|[SHELL] ask sid="
    "1|[SHELL] TOOL_EMIT scripted tag=\"write|assist_mem_scratch|pie twice\""
    "1|[SHELL] TOOL_CALL call=\"write|assist_mem_scratch|pie twice\""
    "2|[SHELL] TOOL_EXEC bytes="
    # the `t\n` turn renders both lines: 9+21+1+18+1+10 = 60B —
    # printed on the compose before the SPLICE fires.
    "1|[MEM] mem_inject=1 inject_bytes=60"
    "2|[SHELL] TOOL_SPLICED sid="
    "2|[SHELL] ask save bytes="
    "2|[SHELL] tool done calls="
    # ── `tool write|assist_mem_third|…` — the dedicated bound binds ──
    "3|[SHELL] cmd=tool"
    "3|[SHELL] ask sid="
    "1|[SHELL] TOOL_EMIT scripted tag=\"write|assist_mem_third|boom\""
    "1|[SHELL] TOOL_CALL call=\"write|assist_mem_third|boom\""
    "1|[SHELL] TOOL_REFUSED mem-bound"
    "3|[SHELL] TOOL_SPLICED sid="
    "3|[SHELL] ask save bytes="
    "3|[SHELL] tool done calls="
    # ── `tool write|boot.log|x` — a foreign name never executes ──
    "4|[SHELL] cmd=tool"
    "4|[SHELL] ask sid="
    "1|[SHELL] TOOL_EMIT scripted tag=\"write|boot.log|x\""
    "1|[SHELL] TOOL_CALL call=\"write|boot.log|x\""
    "1|[SHELL] TOOL_REFUSED bad-name"
    "4|[SHELL] TOOL_SPLICED sid="
    "4|[SHELL] ask save bytes="
    "4|[SHELL] tool done calls="
    # ── `tool write|assist_history_9|x` — a transcript name refuses ──
    "5|[SHELL] cmd=tool"
    "5|[SHELL] ask sid="
    "1|[SHELL] TOOL_EMIT scripted tag=\"write|assist_history_9|x\""
    "1|[SHELL] TOOL_CALL call=\"write|assist_history_9|x\""
    "2|[SHELL] TOOL_REFUSED bad-name"
    "5|[SHELL] TOOL_SPLICED sid="
    "5|[SHELL] ask save bytes="
    "5|[SHELL] tool done calls="
    # ── `tool write|assist_mem_notes|…` — re-write overwrites its
    # own slot inside the bound (never a new file) ──
    "6|[SHELL] cmd=tool"
    "6|[SHELL] ask sid="
    "1|[SHELL] TOOL_EMIT scripted tag=\"write|assist_mem_notes|pie was good\""
    "1|[SHELL] TOOL_CALL call=\"write|assist_mem_notes|pie was good\""
    "3|[SHELL] TOOL_EXEC bytes="
    "6|[SHELL] TOOL_SPLICED sid="
    "6|[SHELL] ask save bytes="
    "6|[SHELL] tool done calls="
    # ── `tool cat tmp:assist_mem_notes` — overwritten bytes verbatim ──
    "7|[SHELL] cmd=tool"
    "7|[SHELL] ask sid="
    "2|[SHELL] TOOL_EMIT scripted tag=\"cat tmp:assist_mem_notes\""
    "2|[SHELL] TOOL_CALL call=\"cat tmp:assist_mem_notes\""
    "4|[SHELL] TOOL_EXEC bytes="
    "7|[SHELL] TOOL_SPLICED sid="
    "7|[SHELL] ask save bytes="
    "7|[SHELL] tool done calls="
    # ── G.14 legs: the fatten + bound probes. `write`/`append` ──
    # verbs are the shell's own tmpfs surface (the same door the
    # write arm opens): the two mem files fatten past 192B each.
    "1|[SHELL] cmd=write"
    "1|[SHELL] write name=tmp:assist_mem_notes bytes="
    "1|[SHELL] cmd=append"
    "1|[SHELL] append name=tmp:assist_mem_notes bytes="
    "2|[SHELL] cmd=append"
    "2|[SHELL] append name=tmp:assist_mem_notes bytes="
    "2|[SHELL] cmd=write"
    "1|[SHELL] write name=tmp:assist_mem_scratch bytes="
    "3|[SHELL] cmd=append"
    "1|[SHELL] append name=tmp:assist_mem_scratch bytes="
    "4|[SHELL] cmd=append"
    "2|[SHELL] append name=tmp:assist_mem_scratch bytes="
    # ── the >384 probe: `tool ls` — the block's own bound drops
    # the oldest WHOLE line (notes); scratch survives with its
    # trunc mark — EVICT files=1 on BOTH assist_turns of the cmd ──
    "8|[SHELL] cmd=tool"
    "8|[SHELL] ask sid="
    "1|[MEM] MEM_INJECT_EVICT files=1"
    "8|[SHELL] tool done calls="
    # ── bigfile ~895B via write+8 appends (cmd=append ordinal is
    # 12 by cmd26 — four fatten appends precede it) ──
    "3|[SHELL] cmd=write"
    "1|[SHELL] write name=tmp:bigfile bytes="
    "12|[SHELL] cmd=append"
    "8|[SHELL] append name=tmp:bigfile bytes="
    # ── the 1024-stage probe: `tool cat tmp:bigfile` — the ~900B
    # `t\n` turn + 228B block overflow: history can't pay (hist=0),
    # memory drops entirely — EVICT files=2, mem_inject=0 that turn ──
    "9|[SHELL] cmd=tool"
    "9|[SHELL] ask sid="
    "1|[MEM] MEM_INJECT_EVICT files=2"
    "9|[SHELL] tool done calls="
    # ── `rm` the oldest mem file → the block returns (recovery:
    # cap-forced drop, not sticky) ──
    "1|[SHELL] cmd=rm"
    "1|[SHELL] rm name=tmp:assist_mem_notes"
    "10|[SHELL] cmd=tool"
    "10|[SHELL] ask sid="
    "2|[MEM] mem_inject=1 inject_bytes=228"
    "10|[SHELL] tool done calls="
    "1|[SHELL] cmd=quit"
)

# Causality edges across the streams — `na|a|nb|b`: the na-th
# occurrence of a precedes the nb-th occurrence of b (m-G2-2).
ORDER_PAIRS=(
    "1|[CONSOLE] irq4 armed|1|[CONSOLE] irq4 fired"
    "1|[CONSOLE] close ack|1|[SHELL] console hello ack ver=1"
    "1|[SHELL] prompt up|1|[SHELL] cmd=help"
    "1|[D3] blk provider registered|1|[VFS] blk provider endpoint ok"
    "1|[D3] vfs registered|1|[ASSIST] WGT_OPEN name=model.gguf"
    "1|[SPAWN] door thread armed|1|[SPAWN] registered as pm"
    "1|[TMPFS] serving door=97|1|[SHELL] cmd=help"
    "1|[SHELL] cmd=run|1|[ASK] alive"
    "1|[ASK] exit|1|[SHELL] cmd=ls"
    "1|[ASK] TOOL_REFUSED code=|2|[ASK] TOOL_SPLICED sid="
    "1|[ASK] TOOL_CALL call=\"write|assist_mem_notes|beep likes pie\"|1|[SHELL] TOOL_REFUSED mem-bound"
    # ── G.14 causality: the write flips the NEXT prompt's block ──
    "1|[ASK] TOOL_CALL call=\"write|assist_mem_notes|beep likes pie\"|1|[MEM] mem_inject=1"
    "1|[ASK] TOOL_CALL call=\"write|assist_mem_notes|beep likes pie\"|1|[memory]"
    # the fatten writes precede the first whole-line drop ──
    "4|[SHELL] cmd=append|1|[MEM] MEM_INJECT_EVICT files=1"
    # the bigfile appends precede the stage-overflow drop ──
    "8|[SHELL] append name=tmp:bigfile bytes=|1|[MEM] MEM_INJECT_EVICT files=2"
    # rm frees the slot → the block returns on the next tool leg ──
    "1|[SHELL] cmd=rm|2|[MEM] mem_inject=1 inject_bytes=228"
    "1|[SHELL] TOOL_REFUSED bad-name|3|[SHELL] TOOL_EXEC bytes="
    "1|[SHELL] cmd=quit|1|[SHELL] parked"
)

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
        line="$(grep -anF "$m" "$log" | awk -F: -v p="$prev_line" '$1>p{print $1;exit}' || true)"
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

# scan_nth_chain <name> <iter> <log> <nth|marker ...> — like
# scan_chain but each entry names WHICH occurrence of its marker
# (repeated run legs all emit identical marker text).
scan_nth_chain() {
    local name="$1" iter="$2" log="$3"; shift 3
    local prev_line=0 chain_ok=1 entry nth m line
    # a-conf-corr/F-CONF-1-9: an empty entry list fails closed (no
    # vacuous attestation); the nth occurrence binds AFTER the
    # previous marker's line — a stale pre-window copy cannot
    # satisfy the chain.
    if [[ "$#" -eq 0 ]]; then
        echo "iter${iter}_chain${name}_empty_marker_list" >> "$cmd_side"
        return 1
    fi
    for entry in "$@"; do
        nth="${entry%%|*}"
        m="${entry#*|}"
        line="$(grep -anF "$m" "$log" | awk -F: -v p="$prev_line" -v n="$nth" '$1>p{c++; if (c==n) {print $1; exit}}' || true)"
        if [[ -z "$line" ]]; then
            echo "iter${iter}_chain${name}_marker_missing=${nth}x $m" >> "$cmd_side"
            chain_ok=0
            continue
        fi
        if [[ "$line" -le "$prev_line" ]]; then
            echo "iter${iter}_chain${name}_marker_out_of_order=${nth}x $m@$line" >> "$cmd_side"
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

# scan_order_pair <iter> <log> <na|a|nb|b> — the na-th occurrence of
# marker a must precede the nb-th occurrence of marker b
# (occurrence-exact: a first-occurrence gate can bind a stale
# pre-window marker and miss the real one).
scan_order_pair() {
    local iter="$1" log="$2" pair="$3"
    local rest a b na nb
    # `na|a|nb|b` — split na first, then b and nb from the END so
    # `a` may itself carry `|` (the write arm's pipe-form tag).
    na="${pair%%|*}"; rest="${pair#*|}"
    b="${rest##*|}"; rest="${rest%|*}"
    nb="${rest##*|}"; a="${rest%|*}"
    local la lb
    la="$(grep -anF "$a" "$log" | sed -n "${na}p" | cut -d: -f1 || true)"
    lb="$(grep -anF "$b" "$log" | sed -n "${nb}p" | cut -d: -f1 || true)"
    if [[ -z "$la" || -z "$lb" ]]; then
        echo "iter${iter}_order_pair_unresolved=${na}x ${a} -> ${nb}x ${b} (a@${la:-missing} b@${lb:-missing})" >> "$cmd_side"
        return 1
    fi
    if [[ "$la" -lt "$lb" ]]; then
        echo "iter${iter}_order_pair_ok=${na}x ${a}@${la} -> ${nb}x ${b}@${lb}" >> "$cmd_side"
        return 0
    fi
    echo "iter${iter}_order_pair_violated=${na}x ${a}@${la} -> ${nb}x ${b}@${lb}" >> "$cmd_side"
    return 1
}

wait_marker() {
    local log="$1" marker="$2" deadline="$3"
    while [[ $(date +%s) -lt $deadline ]]; do
        grep -aqF "$marker" "$log" 2>/dev/null && return 0
        sleep 0.5
    done
    return 1
}

# wait_nth_marker <log> <nth> <marker> <deadline> — wait for the
# marker's nth occurrence (run legs emit identical text; the caller
# pins WHICH run it gates on).
wait_nth_marker() {
    local log="$1" nth="$2" marker="$3" deadline="$4"
    while [[ $(date +%s) -lt $deadline ]]; do
        [[ $(grep -acF "$marker" "$log" 2>/dev/null || true) -ge $nth ]] && return 0
        sleep 0.5
    done
    return 1
}

cmd_count() {
    grep -acF '[SHELL] cmd=' "$1" 2>/dev/null || true
}

overall_status=0
for ((i = 1; i <= repeat_n; i++)); do
    if [[ "$repeat_n" -eq 1 ]]; then
        iter_log="$log_path"
    else
        iter_log="${log_path%.log}.r${i}.log"
    fi
    # G14_SKIP_QEMU=1 resumes the marker accounting against an
    # existing iteration log (QEMU's designed timeout-124 already
    # produced it) — no truncation, no inject subshell, no launch.
    if [[ "${G14_SKIP_QEMU:-0}" != 1 ]]; then
    : > "$iter_log"
    log "[QEMU] iteration $i/$repeat_n log=$iter_log"

    cat "${serial_base}.out" >> "$iter_log" &
    cat_pid=$!

    # The scripted session: each send gates on a marker or the next
    # prompt — never wall-clock.
    (
        deadline=$(( $(date +%s) + timeout_s - 20 ))
        # 1) feed the console evidence client's READ poll the moment
        #    the UART is armed; it then CLOSES the epoch.
        if wait_marker "$iter_log" "[CONSOLE] irq4 armed" "$deadline"; then
            printf '\n' >&8
            log "[inject] fed LF to console evidence client (its READ poll closes the epoch fast)"
        fi
        wait_marker "$iter_log" "[SHELL] prompt up" "$deadline" || exit 0
        wait_marker "$iter_log" "[SPAWN] registered as pm" "$deadline" || exit 0
        # The assistant registers only after staging + its evidence
        # legs — minutes at TCG cadence. Gate on serving, not spawn.
        wait_marker "$iter_log" "[ASSIST] serving door=97" "$deadline" || exit 0
        # 2) `help` — smoke the shell alive before the runs.
        printf 'help\n' >&8;  log "[inject] sent: help"
        while [[ $(cmd_count "$iter_log") -lt 1 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 3) `run ask` — the spawned program's nine legs: t1..t6 the
        #    G.11 set plus t7 `write|assist_mem_notes|beep likes pie`
        #    (CREATE+WRITE on ask's own tmpfs door → `ok 14` spliced),
        #    t8 `ls tmp:` surfaces the new dirent, t9 `cat` reads the
        #    bytes back verbatim — the same-session recall.
        printf 'run ask\n' >&8;  log "[inject] sent: run ask (t1..t9 — G.11 legs + the write arm)"
        while [[ $(cmd_count "$iter_log") -lt 2 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 1 "[ASK] exit" "$deadline" || exit 0
        # 4) `ls tmp:` — the shell's own listing of tmpfs; the mem
        #    file must name itself here (cross-checked below).
        printf 'ls tmp:\n' >&8;  log "[inject] sent: ls tmp: (mem file named)"
        while [[ $(cmd_count "$iter_log") -lt 3 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 5) `tool cat tmp:assist_mem_notes` — a SECOND session (the
        #    shell's own sid) recalls the bytes ask wrote.
        printf 'tool cat tmp:assist_mem_notes\n' >&8;  log "[inject] sent: tool cat tmp:assist_mem_notes (second-session recall)"
        while [[ $(cmd_count "$iter_log") -lt 4 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 1 "[SHELL] tool done calls=" "$deadline" || exit 0
        # 6) `tool write|assist_mem_scratch|pie twice` — the second
        #    mem file lands inside the dedicated bound (mem count → 2).
        printf 'tool write|assist_mem_scratch|pie twice\n' >&8;  log "[inject] sent: tool write assist_mem_scratch (2nd mem file)"
        while [[ $(cmd_count "$iter_log") -lt 5 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 2 "[SHELL] tool done calls=" "$deadline" || exit 0
        # 7) `tool write|assist_mem_third|boom` — a THIRD new mem name
        #    past MEM_FILES_MAX=2 → `refused mem-bound`, never executed.
        printf 'tool write|assist_mem_third|boom\n' >&8;  log "[inject] sent: tool write assist_mem_third (mem-bound refusal)"
        while [[ $(cmd_count "$iter_log") -lt 6 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 3 "[SHELL] tool done calls=" "$deadline" || exit 0
        # 8) `tool write|boot.log|x` — a foreign name → refused
        #    bad-name, never executed.
        printf 'tool write|boot.log|x\n' >&8;  log "[inject] sent: tool write boot.log (foreign-name refusal)"
        while [[ $(cmd_count "$iter_log") -lt 7 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 4 "[SHELL] tool done calls=" "$deadline" || exit 0
        # 9) `tool write|assist_history_9|x` — a transcript's name is
        #    just as foreign → refused bad-name.
        printf 'tool write|assist_history_9|x\n' >&8;  log "[inject] sent: tool write assist_history_9 (transcript-name refusal)"
        while [[ $(cmd_count "$iter_log") -lt 8 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 5 "[SHELL] tool done calls=" "$deadline" || exit 0
        # 10) `tool write|assist_mem_notes|pie was good` — re-write of
        #     an EXISTING slot: overwrite allowed inside the bound.
        printf 'tool write|assist_mem_notes|pie was good\n' >&8;  log "[inject] sent: tool write assist_mem_notes (overwrite ok)"
        while [[ $(cmd_count "$iter_log") -lt 9 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 6 "[SHELL] tool done calls=" "$deadline" || exit 0
        # 11) `tool cat tmp:assist_mem_notes` — the overwritten bytes
        #     read back verbatim.
        printf 'tool cat tmp:assist_mem_notes\n' >&8;  log "[inject] sent: tool cat tmp:assist_mem_notes (overwrite verify)"
        while [[ $(cmd_count "$iter_log") -lt 10 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 7 "[SHELL] tool done calls=" "$deadline" || exit 0
        # ── G.14 legs ────────────────────────────────────────────
        # 11-13) fatten `assist_mem_notes` past FILE_MAX=192 (write
        #     ~95B + append ~95B + append ~30B → ~220B). LINE_CAP=128
        #     bounds each command's text — three ops per file.
        printf 'write tmp:assist_mem_notes notes-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n' >&8
        log "[inject] sent: write notes fat1 (~95B)"
        while [[ $(cmd_count "$iter_log") -lt 11 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 1 "[SHELL] write name=tmp:assist_mem_notes bytes=" "$deadline" || exit 0
        printf 'append tmp:assist_mem_notes bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n' >&8
        log "[inject] sent: append notes fat2 (~95B)"
        while [[ $(cmd_count "$iter_log") -lt 12 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 1 "[SHELL] append name=tmp:assist_mem_notes bytes=" "$deadline" || exit 0
        printf 'append tmp:assist_mem_notes cccccccccccccccccccccccccccccc\n' >&8
        log "[inject] sent: append notes fat3 (~30B)"
        while [[ $(cmd_count "$iter_log") -lt 13 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 2 "[SHELL] append name=tmp:assist_mem_notes bytes=" "$deadline" || exit 0
        # 14-16) fatten `assist_mem_scratch` the same way (~220B).
        printf 'write tmp:assist_mem_scratch scr-dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd\n' >&8
        log "[inject] sent: write scratch fat1 (~95B)"
        while [[ $(cmd_count "$iter_log") -lt 14 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 1 "[SHELL] write name=tmp:assist_mem_scratch bytes=" "$deadline" || exit 0
        printf 'append tmp:assist_mem_scratch eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee\n' >&8
        log "[inject] sent: append scratch fat2 (~95B)"
        while [[ $(cmd_count "$iter_log") -lt 15 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 1 "[SHELL] append name=tmp:assist_mem_scratch bytes=" "$deadline" || exit 0
        printf 'append tmp:assist_mem_scratch ffffffffffffffffffffffffffffff\n' >&8
        log "[inject] sent: append scratch fat3 (~30B)"
        while [[ $(cmd_count "$iter_log") -lt 16 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 2 "[SHELL] append name=tmp:assist_mem_scratch bytes=" "$deadline" || exit 0
        # 17) `tool ls tmp:` — the >384 probe: both lines sum 435B >
        #     MEM_INJECT_TOTAL_MAX → the OLDEST line (notes, census
        #     order) drops whole; scratch survives ending `+? more`.
        printf 'tool ls tmp:\n' >&8;  log "[inject] sent: tool ls tmp: (over-cap probe — files=1)"
        while [[ $(cmd_count "$iter_log") -lt 17 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 8 "[SHELL] tool done calls=" "$deadline" || exit 0
        # 18-26) build `bigfile` ~895B (write ~95B + 8 appends ~100B).
        printf 'write tmp:bigfile B-gggggggggggggggggggggggggggggggggggggggggggggggggggggggggggggggggggggggggggggggggg\n' >&8
        log "[inject] sent: write bigfile (~95B)"
        while [[ $(cmd_count "$iter_log") -lt 18 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 1 "[SHELL] write name=tmp:bigfile bytes=" "$deadline" || exit 0
        for n in 1 2 3 4 5 6 7 8; do
            printf 'append tmp:bigfile hhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhh\n' >&8
            log "[inject] sent: append bigfile #$n (~100B)"
            while [[ $(cmd_count "$iter_log") -lt $((18 + n)) && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
            # bigfile write=cmd18, its appends are cmds 19-26.
            wait_nth_marker "$iter_log" "$n" "[SHELL] append name=tmp:bigfile bytes=" "$deadline" || exit 0
        done
        # 27) `tool cat tmp:bigfile` — the ~900B `t\n` + the 228B
        #     block over the 1024 stage: history can't pay (empty —
        #     hist=0) → memory drops entirely (files=2, inject=0).
        printf 'tool cat tmp:bigfile\n' >&8;  log "[inject] sent: tool cat tmp:bigfile (prompt-overflow probe — files=2)"
        while [[ $(cmd_count "$iter_log") -lt 27 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 9 "[SHELL] tool done calls=" "$deadline" || exit 0
        # 28) `rm` the oldest mem file — frees the slot; the bound
        #     now fits the one survivor.
        printf 'rm tmp:assist_mem_notes\n' >&8;  log "[inject] sent: rm tmp:assist_mem_notes (free the oldest slot)"
        while [[ $(cmd_count "$iter_log") -lt 28 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 1 "[SHELL] rm name=tmp:assist_mem_notes" "$deadline" || exit 0
        # 29) `tool ls tmp:` — recovery: one file under both bounds →
        #     the block returns whole, no evict.
        printf 'tool ls tmp:\n' >&8;  log "[inject] sent: tool ls tmp: (recovery — block returns)"
        while [[ $(cmd_count "$iter_log") -lt 29 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 10 "[SHELL] tool done calls=" "$deadline" || exit 0
        # 30) honest close — release the epoch, park (not shutdown).
        printf 'quit\n' >&8;  log "[inject] sent: quit"
        wait_marker "$iter_log" "[SHELL] parked" "$deadline" || true
    ) &
    inject_pid=$!

    set +e
    timeout --foreground "${timeout_s}s" "$qemu_bin" "${qemu_args[@]}" >>"$iter_log" 2>&1
    status=$?
    set -e

    wait "$inject_pid" 2>/dev/null || true
    wait "$cat_pid" 2>/dev/null || true
    else
        status=124
    fi

    # Deinterleaved scan view (n-U-2) — same reconstruction as the U7
    # runner: splice mid-line inserts onto their own lines, join
    # interrupted fragments to their continuations.
    scan_log="${iter_log%.log}.scan.log"
    awk '
      {
        line = $0
        ins = ""
        while (match(line, /\[[A-Za-z0-9_-]+\][^\[]*$/) && RSTART > 1 && substr(line, 1, RSTART - 1) !~ /^(\[[A-Za-z0-9_-]+\] *)+$/) {
          ins = substr(line, RSTART) "\n" ins
          line = substr(line, 1, RSTART - 1)
        }
        if (ins != "") {
          pending = pending line
          if (pending ~ /[ \t]$/) { print pending; pending = "" }
          printf "%s", ins
          next
        }
        if (pending != "") {
          if (line ~ /^\[/) { print line; next }
          print pending line
          pending = ""
          next
        }
        print line
      }
      END { if (pending != "") printf "%s\n", pending }
    ' "$iter_log" > "$scan_log"

    a_ok=0; r_ok=0; b_ok=0; v_ok=0; g_ok=0; c_ok=0; p_ok=0; x_ok=0; t_ok=0; s_ok=0; g14_ok=0; o_ok=0
    scan_chain "A" "$i" "$scan_log" "${CHAIN_A[@]}" && a_ok=1 || true
    scan_chain "R" "$i" "$scan_log" "${CHAIN_R[@]}" && r_ok=1 || true
    scan_chain "B" "$i" "$scan_log" "${CHAIN_B[@]}" && b_ok=1 || true
    scan_chain "V" "$i" "$scan_log" "${CHAIN_V[@]}" && v_ok=1 || true
    scan_chain "G" "$i" "$scan_log" "${CHAIN_G[@]}" && g_ok=1 || true
    scan_chain "C" "$i" "$scan_log" "${CHAIN_C[@]}" && c_ok=1 || true
    scan_chain "P" "$i" "$scan_log" "${CHAIN_P[@]}" && p_ok=1 || true
    scan_chain "X" "$i" "$scan_log" "${CHAIN_X[@]}" && x_ok=1 || true
    scan_chain "T" "$i" "$scan_log" "${CHAIN_T[@]}" && t_ok=1 || true
    scan_chain "S" "$i" "$scan_log" "${CHAIN_S[@]}" && s_ok=1 || true
    scan_nth_chain "G14" "$i" "$scan_log" "${CHAIN_G14[@]}" && g14_ok=1 || true
    o_ok=0
    for pair in "${ORDER_PAIRS[@]}"; do
        scan_order_pair "$i" "$scan_log" "$pair" || o_ok=1
    done
    [[ "$o_ok" -eq 0 ]] && echo "iter${i}_order_pairs=all_honored" >> "$cmd_side" || true

    # The G.14 cross-checks (the milestone's "the write landed, the
    # read side recalls it"): raw tool-result text between a leg's
    # TOOL_CALL and its TOOL_SPLICED must carry the exact bytes —
    # `ok 14` on the write, `assist_mem_notes` in the ls rows, the
    # written text on every cat, `refused <reason>` on every bound.
    xc() { # <emit-substr> <nth> <want> — find <want> inside the
        # window from the nth EMIT match to the next TOOL_SPLICED.
        awk -v emit="$1" -v nth="$2" -v want="$3" '
            index($0, emit) {seen++; if (seen==nth) {cap=1; if (match($0, /^\[[A-Z]+\]/)) dom=substr($0, 1, RLENGTH); else badwin=1}}
            cap && index($0, dom " TOOL_SPLICED") {cap=0}
            cap && index($0, want) {found=1}
            END {exit !(found && !badwin)}
        ' "$scan_log"
    }
    xc_ok=0; xc_fails=()
    xc "t7 TOOL_EMIT" 1 "ok 14" || xc_fails+=("t7-write-ok14")
    xc "t8 TOOL_EMIT" 1 "assist_mem_notes" || xc_fails+=("t8-ls-names-mem")
    xc "t9 TOOL_EMIT" 1 "beep likes pie" || xc_fails+=("t9-cat-verbatim")
    xc 'tag="cat tmp:assist_mem_notes"' 1 "beep likes pie" || xc_fails+=("shell-cat-recall")
    xc 'tag="write|assist_mem_scratch|pie twice"' 1 "ok 9" || xc_fails+=("scratch-write-ok")
    xc 'tag="write|assist_mem_third|boom"' 1 "refused mem-bound" || xc_fails+=("third-mem-bound")
    xc 'tag="write|boot.log|x"' 1 "refused bad-name" || xc_fails+=("bootlog-bad-name")
    xc 'tag="write|assist_history_9|x"' 1 "refused bad-name" || xc_fails+=("histname-bad-name")
    xc 'tag="write|assist_mem_notes|pie was good"' 1 "ok 12" || xc_fails+=("overwrite-ok")
    xc 'tag="cat tmp:assist_mem_notes"' 2 "pie was good" || xc_fails+=("overwrite-cat-verbatim")
    # The shell's own `ls tmp:` must name the mem file too.
    awk '
        /\[SHELL\] cmd=ls/ {inls=1}
        /\[SHELL\] cmd=tool/ {inls=0}
        inls && index($0, "assist_mem_notes") {found=1}
        END {exit !found}
    ' "$scan_log" || xc_fails+=("shell-ls-names-mem")

    # ── G.14 window checks — `xwin <nth> <want>` finds <want> in
    # the window from the nth `[SHELL] cmd=tool` dispatch marker to
    # the next `[SHELL] cmd=` line (the whole tool command: both
    # assist_turns — pre-call prompt + the `t\n` splice — print
    # their [MEM] lines inside it); `xabs` asserts absence;
    # `xrun` checks the cmd=run window (the spawned ask program).
    # Every `[SHELL] cmd=` line re-arms: a `cmd=tool` occurrence
    # opens the window iff it is the nth one, any other verb closes
    # it (cmd=tool would substring-match cmd=toolrep — unused here).
    xwin() {
        awk -v nth="$1" -v want="$2" '
            index($0, "[SHELL] cmd=") {
                if (index($0, "cmd=tool")) { seen++; cap=(seen==nth) }
                else { cap=0 }
                next
            }
            cap && index($0, want) { found=1 }
            END { exit !found }
        ' "$scan_log"
    }
    xabs() {
        awk -v nth="$1" -v want="$2" '
            index($0, "[SHELL] cmd=") {
                if (index($0, "cmd=tool")) { seen++; cap=(seen==nth) }
                else { cap=0 }
                next
            }
            cap && index($0, want) { found=1 }
            END { exit (found ? 1 : 0) }
        ' "$scan_log"
    }
    xrun() {
        awk -v want="$1" '
            index($0, "[SHELL] cmd=run") { cap=1; next }
            index($0, "[SHELL] cmd=") { cap=0 }
            cap && index($0, want) { found=1 }
            END { exit !found }
        ' "$scan_log"
    }
    # write → next-prompt: t7's write flips injection ON mid-run —
    # the run window carries mem_inject=0 turns (pre-write, the
    # non-regression leg), the first mem_inject=1 (t7's `t\n`
    # splice), and the block's own bytes verbatim inside the
    # domain's SPLICE text (`[memory]` … slug … `[/memory]`).
    xrun "mem_inject=0"                     || xc_fails+=("g14-nonreg-mem0")
    xrun "mem_inject=1 inject_bytes=41"     || xc_fails+=("g14-write-next-prompt")
    xrun "[memory]"                         || xc_fails+=("g14-block-open")
    xrun "notes: beep likes pie"            || xc_fails+=("g14-slug-line-verbatim")
    xrun "[/memory]"                        || xc_fails+=("g14-block-close")
    # tool#1 (cat recall): block rides the SECOND session's turns too.
    xwin 1 "mem_inject=1 inject_bytes=41"   || xc_fails+=("g14-cat-block")
    # tool#2 (scratch write): its `t\n` turn renders BOTH lines —
    # 9+21+1+18+1+10 = 60B total under the cap.
    xwin 2 "scratch: pie twice"             || xc_fails+=("g14-two-line-block")
    xwin 2 "inject_bytes=60"                || xc_fails+=("g14-total-60")
    # tool#8 (the >384 probe): the whole-line drop — block → 228B
    # (scratch only, +? more); EVICT files=1 hist=0 on both turns.
    xwin 8 "MEM_INJECT_EVICT files=1"       || xc_fails+=("g14-total-cap-evict")
    xwin 8 "hist=0"                         || xc_fails+=("g14-cap-hist0")
    xwin 8 "inject_bytes=228"               || xc_fails+=("g14-survivor-228")
    xwin 8 "scratch: "                      || xc_fails+=("g14-survivor-line")
    xwin 8 "+? more"                        || xc_fails+=("g14-trunc-mark")
    xwin 8 "[/memory]"                      || xc_fails+=("g14-evict-block-closes")
    # tool#9 (the 1024-stage probe): the ~900B `t\n` turn drops
    # BOTH files — files=2 hist=0, mem_inject=0. (files=2 can ONLY
    # come from the splice turn — turn1 is 15B, ~250B total — so the
    # marker itself proves the `t\n` turn composes+injects too; the
    # turn1 pair is serial loss, not an absent turn.)
    xwin 9 "MEM_INJECT_EVICT files=2"       || xc_fails+=("g14-prompt-overflow-evict")
    xwin 9 "mem_inject=0"                   || xc_fails+=("g14-overflow-no-block")
    # tool#10 (post-rm recovery): one file under both bounds — the
    # block returns, no evict in-window.
    xwin 10 "mem_inject=1 inject_bytes=228" || xc_fails+=("g14-recovery-block")
    xwin 10 "scratch: "                     || xc_fails+=("g14-recovery-slug")
    xabs 10 "MEM_INJECT_EVICT"              || xc_fails+=("g14-recovery-no-evict")

    [[ "${#xc_fails[@]}" -eq 0 ]] && xc_ok=1
    echo "iter${i}_mem_crosscheck=$([[ "$xc_ok" -eq 1 ]] && echo matched || echo "missed:${xc_fails[*]}")" >> "$cmd_side"
    [[ "$xc_ok" -eq 1 ]] || o_ok=1

    # Fail-pattern scan — absence matters as much as presence.
    # `[ASSIST] FAIL reason=` is the in-domain legs' own fatal print;
    # XSCR_*_REFUSED / resume-refused are the lane's DESIRED typed
    # refusals, never failures.
    for failpat in "[ASSIST] FAIL" "[SHELL] FAIL" "[ASK] FAIL" "[MEM] MEM_FAIL" "[MEM] MEM_SKIP" "PANIC" "panic" "unhandled" "MISMATCH" "ddenv-not-claims-free" "reason=assistant-absent" "reason=prompt-refused" "reason=pull-stale" "reason=hello-refused" "WGT_FAIL" "WGT_REFUSED" "door dead" "pool-exhausted" "not-a-domain-spawn" "spawn denied"; do
        hit="$(grep -anF "$failpat" "$iter_log" | while IFS=: read -r ln rest; do
            case "$rest" in *op=ffffffffffffffff*) continue ;; esac
            # a-conf-corr/F-CONF-1-8: a paired `leg ...: PASS` clears
            # evidence-family patterns only — a fatal-family print is
            # never whitelisted by the leg that lands after it.
            case "$failpat" in
                *FAIL*|*PANIC*|*panic*|*unhandled*|*MISMATCH*) ;;
                *) if sed -n "$((ln + 1)),$((ln + 2))p" "$iter_log" | grep -aq "leg .*: PASS"; then
                    continue
                fi ;;
            esac
            echo "$ln:$rest"
            break
        done | head -n1 || true)"
        if [[ -n "$hit" ]]; then
            echo "iter${i}_fail_pattern=${failpat}:${hit}" >> "$cmd_side"
            # a-conf-corr/F-CONF-1-8: a recorded fail-pattern hit now
            # gates the run — a PANIC/FAIL mid-iteration is a verdict,
            # not a note.
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
    done

    # Corroboration detail: the wire bytes the script produced.
    for detail in "[ASK] sid=" "[ASK] t1 emitted=" "[ASK] t2 emitted=" "[ASK] t7 emitted=" "[ASK] t9 emitted=" "[ASK] TOOL_CALL call=" "[ASK] TOOL_EXEC bytes=" "[ASK] TOOL_RESULT bytes=" "[ASK] TOOL_SPLICED sid=" "[ASK] TOOL_REFUSED code=" "[ASK] TOOL_BUDGET exhausted" "[ASK] t1 TOOL_LIVE tag=" "[ASK] save bytes=" "[ASK] emitted=" "[SHELL] TOOL_EMIT scripted tag=" "[SHELL] TOOL_CALL call=" "[SHELL] TOOL_REFUSED code=" "[SHELL] TOOL_REFUSED mem-bound" "[SHELL] TOOL_REFUSED bad-name" "[SHELL] TOOL_LIVE tag=" "[SHELL] tool done calls=" "XSCR_RESUME none" "XSCR_SAVE sid=" "XSCR_AUTO_SAVE sid=" "[TMPFS] serving door=97"; do
        line="$(grep -anF "$detail" "$scan_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done
    # Count-pinned evidence: the tool-convention marker census — how
    # many parsed calls ran, how many refusals, the budget bound, the
    # splice count, the live-model verdicts.
    echo "iter${i}_ask_tool_call_count=$(grep -acF '[ASK] TOOL_CALL call=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_ask_tool_exec_count=$(grep -acF '[ASK] TOOL_EXEC bytes=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_ask_tool_refused_count=$(grep -acF '[ASK] TOOL_REFUSED code=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_ask_tool_spliced_count=$(grep -acF '[ASK] TOOL_SPLICED sid=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_ask_tool_budget_count=$(grep -acF '[ASK] TOOL_BUDGET exhausted' "$scan_log" || true)" >> "$cmd_side"
    # n-G3-3: real lines are `[ASK] tN TOOL_LIVE tag=` — the leg tag
    # breaks the substring, so the census greps the two halves.
    echo "iter${i}_ask_tool_live_count=$(grep -aF '[ASK]' "$scan_log" | grep -acF 'TOOL_LIVE tag=' || true)" >> "$cmd_side"
    echo "iter${i}_shell_tool_call_count=$(grep -acF '[SHELL] TOOL_CALL call=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_tool_exec_count=$(grep -acF '[SHELL] TOOL_EXEC bytes=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_tool_refused_count=$(grep -acF '[SHELL] TOOL_REFUSED code=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_tool_spliced_count=$(grep -acF '[SHELL] TOOL_SPLICED sid=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_tool_budget_count=$(grep -acF '[SHELL] TOOL_BUDGET exhausted' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_tool_live_count=$(grep -acF '[SHELL] TOOL_LIVE tag=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_tool_done_count=$(grep -acF '[SHELL] tool done calls=' "$scan_log" || true)" >> "$cmd_side"
    # The write arm's census: `write|` calls per client, the named
    # refusal classes, and the ok-verbatim splice count.
    echo "iter${i}_mem_write_call_count=$(grep -acF 'call="write|' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_mem_refused_membound_count=$(grep -acF 'TOOL_REFUSED mem-bound' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_mem_refused_badname_count=$(grep -acF 'TOOL_REFUSED bad-name' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_mem_dirent_seen_count=$(grep -acF 'assist_mem_notes' "$scan_log" || true)" >> "$cmd_side"
    # The injection census: turns that injected vs didn't, the
    # inject-bytes markers, the evict tallies by class, the honest
    # skip/fail arms (zero on a healthy run), the block's close
    # marker inside SPLICE text.
    echo "iter${i}_mem_inject0_count=$(grep -acF 'mem_inject=0' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_mem_inject1_count=$(grep -acF 'mem_inject=1' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_mem_inject_bytes_count=$(grep -acF 'inject_bytes=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_mem_evict_count=$(grep -acF 'MEM_INJECT_EVICT' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_mem_evict_files2_count=$(grep -acF 'MEM_INJECT_EVICT files=2' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_mem_skip_count=$(grep -acF 'MEM_SKIP' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_mem_block_close_count=$(grep -acF '[/memory]' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_ask_exit_count=$(grep -acF '[ASK] exit' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_ask_save_count=$(grep -acF '[ASK] save bytes=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_xscr_resume_none_count=$(grep -acF 'XSCR_RESUME none' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_xscr_save_count=$(grep -acF 'XSCR_SAVE sid=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_ask_save_count=$(grep -acF '[SHELL] ask save bytes=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_cmd_count=$(grep -acF '[SHELL] cmd=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_manifest_member_count=${#manifest_rows[@]}" >> "$cmd_side"
    echo "iter${i}_tar_member_count=${#tar_entries[@]}" >> "$cmd_side"

    {
        echo "iter${i}_exit_status=$status"
        if [[ "$status" -eq 124 ]]; then
            echo "iter${i}_timeout_status=timed_out"
        else
            echo "iter${i}_timeout_status=not_timed_out"
        fi
        if [[ "$a_ok" -eq 1 && "$r_ok" -eq 1 && "$b_ok" -eq 1 && "$v_ok" -eq 1 && "$g_ok" -eq 1 && "$c_ok" -eq 1 && "$p_ok" -eq 1 && "$x_ok" -eq 1 && "$t_ok" -eq 1 && "$s_ok" -eq 1 && "$g14_ok" -eq 1 && "$o_ok" -eq 0 ]]; then
            echo "iter${i}_marker_chains=all_present_in_order"
        else
            echo "iter${i}_marker_chains=BROKEN"
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status chains=$([[ $a_ok -eq 1 ]] && echo -n A || echo -n 'A!')$([[ $r_ok -eq 1 ]] && echo -n R || echo -n 'R!')$([[ $b_ok -eq 1 ]] && echo -n B || echo -n 'B!')$([[ $v_ok -eq 1 ]] && echo -n V || echo -n 'V!')$([[ $g_ok -eq 1 ]] && echo -n G || echo -n 'G!')$([[ $c_ok -eq 1 ]] && echo -n C || echo -n 'C!')$([[ $p_ok -eq 1 ]] && echo -n P || echo -n 'P!')$([[ $x_ok -eq 1 ]] && echo -n X || echo -n 'X!')$([[ $t_ok -eq 1 ]] && echo -n T || echo -n 'T!')$([[ $s_ok -eq 1 ]] && echo -n S || echo -n 'S!')$([[ $g14_ok -eq 1 ]] && echo -n G14 || echo -n 'G14!')$([[ $o_ok -eq 0 ]] && echo -n O || echo -n 'O!') log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    if [[ "$status" -ne 0 && "$status" -ne 124 && "$overall_status" -eq 0 ]]; then
        overall_status="$status"
    fi
done

{
    echo "timestamp_end=$(date -Iseconds)"
    echo "exit_status=$overall_status"
} >> "$cmd_side"

log "[DONE] sidecar=$cmd_side"
exit "$overall_status"
