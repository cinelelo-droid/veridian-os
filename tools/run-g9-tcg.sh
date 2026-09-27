#!/usr/bin/env bash
# run-g9-tcg.sh — Track G.9 evidence: the assistant's multi-turn
# conversation + persisted history, end-to-end on the U7 userland
# image (manifest/userland.toml — assistant + tmpfs + shell + the
# `ask` program are all declared members).
#
# THE SESSION (one scripted serial run exercises the whole G9 claim
# plus the G-corr-2 per-session namespace, every marker checked in
# order):
#   boot spine → in-domain legs T14..T19 (v2 gates, the 2-turn splice,
#   ctx eviction, SAVE, RESUME, the malformed-transcript refusal —
#   all before `serving door=97`) → `run ask` ×2 (sessions A and B —
#   each a fresh tid: RESUME mints `XSCR_RESUME none`, SAVE writes
#   `assist_history_<its sid>`) → `cat tmp:<A>` → `write tmp:<B>
#   GARBAGE9` (hostile bytes can only ever name B's own file) →
#   `cat tmp:<A>` (A's transcript untouched — last-writer-wins is
#   dead) → `run ask` (the isolation leg: RESUME can never address a
#   foreign file, fresh mint again) → `ask` ×2 (the shell's
#   persistent conversation: own-name RESUME mints `none`, turns
#   ride one sid, each turn SAVEs) → `run ask` (still `none` — the
#   namespace never degrades) → `quit`.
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
timeout_s=1500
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
  tools/run-g9-tcg.sh [options]

Options:
  --manifest PATH       Composition manifest (default:
                        manifest/userland.toml — G9 needs the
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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-g9-tcg.log"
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
    log "=   VeridianOS G.9 multi-turn TCG Builder (manifest)     ="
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
        stage="$(mktemp -d /tmp/veridian-g9-stage.XXXXXX)"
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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-g9.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-g9.XXXXXX.fd)"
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
blk_disk="/tmp/g9-disks/g9_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/g9_d1.img"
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
    echo "script=LF for console evidence client at 'irq4 armed'; then prompt+pm-gated: help, run ask (session A — fresh mint: XSCR_RESUME none, 2 turns, SAVE assist_history_<sidA>), run ask (session B — same, own file only), cat tmp:<sidA> (A's transcript on tmpfs), write tmp:<sidB> GARBAGE9 (hostile write names B's file only), cat tmp:<sidA> (A untouched — no last-writer-wins), run ask (session C — isolation leg: RESUME none with foreign transcripts persisted+corrupted), ask <p1> + ask <p2> (shell persistent v2 conversation — own-name RESUME none, turns continue, each turn SAVEs), run ask (session D — still none: the namespace never degrades), quit"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for Track G.9 — 'multi-turn conversation + persisted history': the 2-turn splice chain, ctx-bound eviction, SAVE/RESUME on tmpfs through the normal D3 write path, and the typed refusal on a hostile transcript — not hardware, not a performance claim"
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
# occurrences (cmd=run covers the first `run ask`; cmd=ask the first
# shell-side mint).
CHAIN_S=(
    "[SHELL] SHELL_RDI_MATCH rdi="
    "[SHELL] SHELL_DDENV_CORROBORATED devices=0"
    "[SHELL] shell registered"
    "[SHELL] console door="
    "[SHELL] console hello ack ver=1"
    "[SHELL] prompt up"
    "[SHELL] cmd=help"
    "[SHELL] cmd=run"
    "[SHELL] cmd=cat"
    "[SHELL] cmd=write"
    "[SHELL] cmd=ask"
    "[SHELL] cmd=quit"
    "[SHELL] parked"
)
# Positional (nth-occurrence) chains — the run-ask and shell-ask legs
# repeat the same marker text, so each chain pins its window via
# occurrence index (m-G2-2: occurrence-exact gates — no first-
# occurrence straddling a hostile window).
#
# Marker occurrence schedule under the per-session transcript
# namespace (G-corr-2): a spawned `run ask` is a fresh tid with no
# persisted lineage, so its RESUME always mints `XSCR_RESUME none` —
# a foreign session's `assist_history_<sid>` file is unaddressable
# on the wire. `XSCR_RESUME turns=` occurs only at the in-domain T18
# resume; `XSCR_RESUME_REFUSED` only at the in-domain T19 hostile
# plant (the mailbox principal's own file, garbage over the shared
# tmpfs door).
#
#   XSCR_RESUME turns=  — T18 only (1)
#   XSCR_RESUME none    — run#1,#2,#3,#4 + shell mint (5)
#   XSCR_RESUME_REFUSED — T19 only (1)
#   [ASK] alive/sid/t1/t2/save/closed/exit — one per run (4)
#   [SHELL] ask resumed sid= — once (mint); ask sid= — per ask (2)
CHAIN_G9=(
    "1|[SHELL] cmd=run"
    "1|[ASK] alive"
    "1|XSCR_RESUME none"
    "1|[ASK] sid="
    "1|[ASK] t1 emitted="
    "1|[ASK] t2 emitted="
    "1|[ASK] save bytes="
    "1|[ASK] closed"
    "1|[ASK] exit"
    "2|[SHELL] cmd=run"
    "2|[ASK] alive"
    "2|XSCR_RESUME none"
    "2|[ASK] sid="
    "2|[ASK] t1 emitted="
    "2|[ASK] t2 emitted="
    "2|[ASK] save bytes="
    "2|[ASK] closed"
    "2|[ASK] exit"
    "1|[SHELL] cmd=cat"
    "1|[SHELL] cmd=write"
    "2|[SHELL] cmd=cat"
    "3|[SHELL] cmd=run"
    "3|[ASK] alive"
    "3|XSCR_RESUME none"
    "3|[ASK] sid="
    "3|[ASK] t1 emitted="
    "3|[ASK] t2 emitted="
    "3|[ASK] save bytes="
    "3|[ASK] closed"
    "3|[ASK] exit"
    "1|[SHELL] cmd=ask"
    "4|XSCR_RESUME none"
    "1|[SHELL] ask resumed sid="
    "1|[SHELL] ask sid="
    "1|[SHELL] ask save bytes="
    "1|[SHELL] ask done bytes="
    "2|[SHELL] cmd=ask"
    "2|[SHELL] ask sid="
    "2|[SHELL] ask save bytes="
    "2|[SHELL] ask done bytes="
    "4|[SHELL] cmd=run"
    "4|[ASK] alive"
    "5|XSCR_RESUME none"
    "4|[ASK] sid="
    "4|[ASK] t1 emitted="
    "4|[ASK] t2 emitted="
    "4|[ASK] save bytes="
    "4|[ASK] closed"
    "4|[ASK] exit"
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
    "1|[ASK] exit|1|[SHELL] cmd=cat"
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
    na="${pair%%|*}"; rest="${pair#*|}"
    a="${rest%%|*}"; rest="${rest#*|}"
    nb="${rest%%|*}"; b="${rest#*|}"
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

# xscr_file_nth <log> <nth> — the transcript file name on the nth
# `XSCR_SAVE sid=` marker (` file=assist_history_<sid>`); empty when
# the occurrence hasn't landed.
xscr_file_nth() {
    grep -aoE 'XSCR_SAVE sid=[0-9]+ turns=[0-9]+ bytes=[0-9]+ file=assist_history_[0-9]+' "$1" 2>/dev/null \
        | sed -n "${2}p" | grep -oE 'assist_history_[0-9]+' || true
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
        # 3) `run ask` (session A) — a spawned tid has no persisted
        #    lineage: RESUME mints `XSCR_RESUME none`; turns 1+2 decode
        #    on the v2 splice; SAVE writes `assist_history_<sidA>`;
        #    CLOSE auto-persists the same name; exit reaps the band.
        printf 'run ask\n' >&8;  log "[inject] sent: run ask (session A — fresh mint, no lineage)"
        while [[ $(cmd_count "$iter_log") -lt 2 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 1 "[ASK] exit" "$deadline" || exit 0
        # 4) `run ask` (session B) — A's transcript is persisted but
        #    B's RESUME can only name B's own file: `none` again —
        #    last-writer-wins is dead on this wire.
        printf 'run ask\n' >&8;  log "[inject] sent: run ask (session B — cannot name A's file)"
        while [[ $(cmd_count "$iter_log") -lt 3 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 2 "[ASK] exit" "$deadline" || exit 0
        # Resolve A's and B's transcript names from the SAVE markers:
        # the last two XSCR_SAVE occurrences are run#1's and run#2's
        # (the boot legs' save count varies — T18 autosaves only).
        nsaves=$(grep -ac 'XSCR_SAVE sid=' "$iter_log" || true)
        file_a="$(xscr_file_nth "$iter_log" $((nsaves - 1)))"; file_a="${file_a:-assist_history_0}"
        file_b="$(xscr_file_nth "$iter_log" "$nsaves")"; file_b="${file_b:-assist_history_0}"
        log "[inject] resolved transcripts: A=$file_a B=$file_b"
        # 5) `cat tmp:<A>` — A's transcript lives under A's sid
        #    name on the shared tmpfs (ASCR header + packed turns).
        printf 'cat tmp:%s\n' "$file_a" >&8;  log "[inject] sent: cat tmp:$file_a (A's transcript)"
        while [[ $(cmd_count "$iter_log") -lt 4 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 6) `write tmp:<B> GARBAGE9` — hostile bytes into B's own
        #    transcript name over the provider's write path. Under
        #    namespacing this can only ever touch B's file.
        printf 'write tmp:%s GARBAGE9\n' "$file_b" >&8;  log "[inject] sent: write tmp:$file_b GARBAGE9 (hostile write to B's file)"
        while [[ $(cmd_count "$iter_log") -lt 5 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 7) `cat tmp:<A>` again — A's file is untouched: corrupting
        #    B's name is not a last-writer-wins.
        printf 'cat tmp:%s\n' "$file_a" >&8;  log "[inject] sent: cat tmp:$file_a (A's file intact after B's corruption)"
        while [[ $(cmd_count "$iter_log") -lt 6 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 8) `run ask` (session C) — the isolation leg: RESUME can
        #    never address A's or B's files — `none` mints fresh even
        #    with two transcripts persisted and one corrupted.
        printf 'run ask\n' >&8;  log "[inject] sent: run ask (session C — isolation leg: RESUME none with foreign files persisted)"
        while [[ $(cmd_count "$iter_log") -lt 7 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 3 "[ASK] exit" "$deadline" || exit 0
        # 9) `ask <p1>` — the shell's first mint re-HELLOs with RESUME:
        #    the shell's own lineage is empty (`none`), it mints and
        #    its SAVE writes `assist_history_<shellSid>` — the
        #    garbage file is left behind, unreachable by any RESUME.
        printf 'ask a robot named Beep lived in Veridian\n' >&8;  log "[inject] sent: ask (shell mint — own-name resume, none)"
        while [[ $(cmd_count "$iter_log") -lt 8 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 1 "[SHELL] ask done bytes=" "$deadline" || exit 0
        # 10) `ask <p2>` — same live sid: the second turn rides the
        #     first's context (the SPLICE marker carries both).
        printf 'ask the robot'\''s name was\n' >&8;  log "[inject] sent: ask (same sid — second turn)"
        while [[ $(cmd_count "$iter_log") -lt 9 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 2 "[SHELL] ask done bytes=" "$deadline" || exit 0
        # 11) `run ask` (session D) — even with four transcripts now
        #     persisted under four sids, a fresh tid still gets
        #     `none`: no name on this wire reaches another session's
        #     file.
        printf 'run ask\n' >&8;  log "[inject] sent: run ask (session D — still none; namespace never degrades to LWW)"
        while [[ $(cmd_count "$iter_log") -lt 10 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 4 "[ASK] exit" "$deadline" || exit 0
        # 12) honest close — release the epoch, park (not shutdown).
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

    a_ok=0; r_ok=0; b_ok=0; v_ok=0; g_ok=0; c_ok=0; p_ok=0; x_ok=0; t_ok=0; s_ok=0; g9_ok=0; o_ok=0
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
    scan_nth_chain "G9" "$i" "$scan_log" "${CHAIN_G9[@]}" && g9_ok=1 || true
    o_ok=0
    for pair in "${ORDER_PAIRS[@]}"; do
        scan_order_pair "$i" "$scan_log" "$pair" || o_ok=1
    done
    [[ "$o_ok" -eq 0 ]] && echo "iter${i}_order_pairs=all_honored" >> "$cmd_side" || true

    # Fail-pattern scan — absence matters as much as presence.
    # `[ASSIST] FAIL reason=` is the in-domain legs' own fatal print;
    # XSCR_*_REFUSED / resume-refused are the lane's DESIRED typed
    # refusals, never failures.
    for failpat in "[ASSIST] FAIL" "[SHELL] FAIL" "[ASK] FAIL" "PANIC" "panic" "unhandled" "MISMATCH" "ddenv-not-claims-free" "reason=assistant-absent" "reason=prompt-refused" "reason=pull-stale" "reason=hello-refused" "WGT_FAIL" "WGT_REFUSED" "door dead" "pool-exhausted" "not-a-domain-spawn" "spawn denied"; do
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
    for detail in "[ASK] sid=" "[ASK] t1 emitted=" "[ASK] t2 emitted=" "[ASK] save bytes=" "[ASK] resume-refused" "[SHELL] ask sid=" "[SHELL] ask resumed sid=" "[SHELL] ask save bytes=" "[SHELL] ask done bytes=" "XSCR_RESUME turns=" "XSCR_RESUME none" "XSCR_RESUME_REFUSED cause=malformed" "XSCR_SAVE sid=" "XSCR_AUTO_SAVE sid=" "HIST_EVICT reason=" "SPLICE turns=" "[SHELL] write name=tmp:assist_history_" "[SHELL] cat name=tmp:assist_history_" "[TMPFS] serving door=97"; do
        line="$(grep -anF "$detail" "$scan_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done
    # Count-pinned evidence: three `run ask` exits, the resumed mints,
    # the refusals, the shell conversation's turns and saves.
    echo "iter${i}_ask_exit_count=$(grep -acF '[ASK] exit' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_ask_t1_count=$(grep -acF '[ASK] t1 emitted=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_ask_save_count=$(grep -acF '[ASK] save bytes=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_ask_resume_refused_count=$(grep -acF '[ASK] resume-refused' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_xscr_resume_ok_count=$(grep -acF 'XSCR_RESUME turns=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_xscr_resume_none_count=$(grep -acF 'XSCR_RESUME none' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_xscr_refused_count=$(grep -acF 'XSCR_RESUME_REFUSED cause=malformed' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_xscr_save_count=$(grep -acF 'XSCR_SAVE sid=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_xscr_autosave_count=$(grep -acF 'XSCR_AUTO_SAVE sid=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_hist_evict_count=$(grep -acF 'HIST_EVICT reason=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_splice_turns_count=$(grep -acF 'SPLICE turns=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_ask_sid_count=$(grep -acF '[SHELL] ask sid=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_ask_resumed_count=$(grep -acF '[SHELL] ask resumed sid=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_ask_save_count=$(grep -acF '[SHELL] ask save bytes=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_ask_done_count=$(grep -acF '[SHELL] ask done bytes=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_spawned_run_count=$(grep -acF '[SPAWN] run ' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_cmd_count=$(grep -acF '[SHELL] cmd=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_prompt_count=$(grep -acF 'veridian> ' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_rx_byte_count=$(grep -acF '[CONSOLE] rx byte=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_manifest_member_count=${#manifest_rows[@]}" >> "$cmd_side"
    echo "iter${i}_tar_member_count=${#tar_entries[@]}" >> "$cmd_side"

    {
        echo "iter${i}_exit_status=$status"
        if [[ "$status" -eq 124 ]]; then
            echo "iter${i}_timeout_status=timed_out"
        else
            echo "iter${i}_timeout_status=not_timed_out"
        fi
        if [[ "$a_ok" -eq 1 && "$r_ok" -eq 1 && "$b_ok" -eq 1 && "$v_ok" -eq 1 && "$g_ok" -eq 1 && "$c_ok" -eq 1 && "$p_ok" -eq 1 && "$x_ok" -eq 1 && "$t_ok" -eq 1 && "$s_ok" -eq 1 && "$g9_ok" -eq 1 && "$o_ok" -eq 0 ]]; then
            echo "iter${i}_marker_chains=all_present_in_order"
        else
            echo "iter${i}_marker_chains=BROKEN"
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status chains=$([[ $a_ok -eq 1 ]] && echo -n A || echo -n 'A!')$([[ $r_ok -eq 1 ]] && echo -n R || echo -n 'R!')$([[ $b_ok -eq 1 ]] && echo -n B || echo -n 'B!')$([[ $v_ok -eq 1 ]] && echo -n V || echo -n 'V!')$([[ $g_ok -eq 1 ]] && echo -n G || echo -n 'G!')$([[ $c_ok -eq 1 ]] && echo -n C || echo -n 'C!')$([[ $p_ok -eq 1 ]] && echo -n P || echo -n 'P!')$([[ $x_ok -eq 1 ]] && echo -n X || echo -n 'X!')$([[ $t_ok -eq 1 ]] && echo -n T || echo -n 'T!')$([[ $s_ok -eq 1 ]] && echo -n S || echo -n 'S!')$([[ $g9_ok -eq 1 ]] && echo -n G9 || echo -n 'G9!')$([[ $o_ok -eq 0 ]] && echo -n O || echo -n 'O!') log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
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
