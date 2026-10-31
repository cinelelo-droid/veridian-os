#!/usr/bin/env bash
# run-ai-g17-tcg.sh — Track G.17 evidence: the assistant ACTS — the
# sanctioned WRITE side of the `[[tool:..]]` convention. `[[tool:run
# <verb> <args>]]` carries a mutation PROPOSAL parsed by the client —
# never executed off the emission. The client's ConfirmGate presents
# the line; on the SHELL the console prints `assist-run: <line>` +
# `confirm? [y/n] ` and the user's literal `y`/`n` keystroke on the
# bounded con_read_line decides; `user/ask` (a console-less spawn)
# runs the always-closed NoConfirm gate → `refused confirm-required`.
# An Approve re-enters the parser through the gate's own
# `[[tool:confirm:<line>]]` and dispatches the line through the
# shell's own `dispatch_line` — the same chain scan, $-expansion,
# u14_write_gate + u14_parent_check + routed D3_VFS_* arms a typed
# command takes. TOOL_RUN_MAX=2 bounds proposals per turn;
# `run <verb>` outside the mutate family refuses `tool-unsupported`;
# a `confirm:` tag on a raw emission refuses `confirm-required`.
# Zero new wire ops; the assistant domain stays claims-free (R-AI-4).
#
# THE SESSION (one scripted serial run, every marker checked in
# order):
#   boot spine → in-domain legs T14..T21 → `run ask` (twenty-two
#   legs — t1..t18 the G.11/G.15 set unchanged, then the G.17 set on
#   the NoConfirm gate: t19 `run write tmp:askrun` → verdict=no-path
#   + `refused confirm-required`; t20 a forged `confirm:` tag off the
#   emission → `refused confirm-required`; t21 `run kill` →
#   `refused tool-unsupported`; t22 toolrep `run touch tmp:askpad` —
#   two no-path refusals then `refused run-bound` + TOOL_RUN
#   exhausted) → the shell's interactive legs — `tool run write
#   tmp:t1 hello` → the confirm prompt prints → injected `y` →
#   `wrote 5 bytes to tmp:t1` INSIDE the tool window → `cat tmp:t1`
#   reads `hello` back → `tool run rm tmp:t1` → injected `n` →
#   `refused confirm-denied` → `cat` still reads `hello` → `tool
#   confirm:rm tmp:t1` — the forged-tag leg → `refused
#   confirm-required` → `toolrep run touch tmp:pad` → `y`,`y` approve
#   two rounds (`touch: made` twice) → the third emission refuses
#   `run-bound` + TOOL_RUN exhausted → `ls tmp:` names `t1` + `pad`
#   → `tool run kill 3` → `refused tool-unsupported` → `quit`.
#   TOOL_LIVE may stay prose — the 260k-class model only chats; the
#   scripted emitters are the machinery legs (same posture as G11).
#
# The run's verbatim markers + machine census are authored into the
# committed sidecar kernel/logs/solo-integration/ai-g17.cmd.txt.
#
# QEMU's `-chardev pipe` exposes COM1 as host FIFOs; each command
# gates on the next `[SHELL] cmd=` marker or the spawned program's
# exit marker — never wall-clock — and each `y`/`n` gates on the
# nth `TOOL_CONFIRM proposed=` marker, so TCG jitter can't desync
# it. The keystroke rides the SAME serial RX a user's keyboard
# would — the real interactive path, not a scripted bypass.
# Timeout-124 is the designed exit. TCG only.
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

manifest_path="${USERLAND_MANIFEST:-manifest/userland.toml}"
build_mode="release"
memory_mib=256
smp=1
timeout_s=4200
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
  tools/run-ai-g17-tcg.sh [options]

Options:
  --manifest PATH       Composition manifest (default:
                        manifest/userland.toml — G.17 needs the
                        assistant + tmpfs + shell + ask members)
  --features FEATURES   Kernel features (default:
                        r02b-i1-logical-topology,pci-program,iommu-program-confirm)
  --init-features F     init-crate features (default: blk-conf-profile)
  --intremap 0|1        Pass intremap=on to intel-iommu (default: 1)
  --smp N               QEMU -smp N (default: 1 — TCG cannot do SMP>1)
  --repeat N            Number of boot iterations (default: 1)
  --timeout SECONDS     External timeout per iteration (default: 4200 —
                        the assistant's ~150k-word staging leg plus
                        seven real model turns on the shell legs)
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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-g17-tcg.log"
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
    log "=   VeridianOS G.17 assistant-mutate TCG Builder (manifest)    ="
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
        stage="$(mktemp -d /tmp/veridian-g17-stage.XXXXXX)"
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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-g17.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-g17.XXXXXX.fd)"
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
blk_disk="/tmp/g17-disks/g17_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/g17_d1.img"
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
    echo "script=LF for console evidence client at 'irq4 armed'; then prompt+pm-gated: help, run ask (twenty-two legs — t1..t18 the G.11/G.15 set; the G.17 NoConfirm legs: t19 run write tmp:askrun -> verdict=no-path + refused confirm-required, t20 forged confirm:rm -> refused confirm-required, t21 run kill -> refused tool-unsupported, t22 toolrep run touch tmp:askpad -> two no-path refusals then refused run-bound + TOOL_RUN exhausted; SAVE transcript), tool run write tmp:t1 hello -> proposed= -> injected 'y' -> wrote 5 bytes to tmp:t1 inside the tool window, cat tmp:t1 -> hello, tool run rm tmp:t1 -> injected 'n' -> refused confirm-denied, cat tmp:t1 -> hello still, tool confirm:rm tmp:t1 (forged tag) -> refused confirm-required, toolrep run touch tmp:pad -> 'y','y' (touch: made x2) then refused run-bound + TOOL_RUN exhausted, ls tmp: names t1+pad, tool run kill 3 -> refused tool-unsupported, quit"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for Track G.17 — the assistant's sanctioned mutation side: [[tool:run <verb> <args>]] proposes, the client's confirm gate presents the line on the console, the user's literal y/n keystroke on the bounded readline decides, an Approve re-parses the gate's own confirm: tag and dispatches through the shell's own dispatch_line (u14_write_gate + u14_parent_check + the routed D3_VFS_* arms — the same doors a typed command takes); the console-less user/ask client refuses confirm-required on the always-closed NoConfirm gate. Zero new wire ops; TOOL_RUN_MAX=2 per turn; tool-unsupported/confirm-required/confirm-denied/run-bound/dispatch are typed — not hardware, not a performance claim"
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
# mailbox legs run before the name publishes.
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
# occurrences (cmd=tool is a strict substring of cmd=toolrep; the
# nth-occurrence G17 chain pins each leg by its own TOOL_EMIT text
# and its TOOL_CONFIRM / TOOL_RUN / TOOL_REFUSED markers).
CHAIN_S=(
    "[SHELL] SHELL_RDI_MATCH rdi="
    "[SHELL] SHELL_DDENV_CORROBORATED devices=0"
    "[SHELL] shell registered"
    "[SHELL] console door="
    "[SHELL] console hello ack ver=1"
    "[SHELL] prompt up"
    "[SHELL] cmd=help"
    "[SHELL] cmd=run"
    "[SHELL] cmd=tool"
    "[SHELL] cmd=cat"
    "[SHELL] cmd=toolrep"
    "[SHELL] cmd=ls"
    "[SHELL] cmd=quit"
    "[SHELL] parked"
)
# Positional (nth-occurrence) chain — each entry pins its window via
# occurrence index. Marker occurrence schedule:
#   XSCR_RESUME none — run-ask mint (1) + the shell's first bind (2)
#   [ASK] TOOL_CONFIRM proposed= — t19 (1), t22's two no-path rounds
#     (2,3); verdict=no-path mirrors them (1..3)
#   [ASK] TOOL_REFUSED confirm-required — t19 (1), t20 forged (2),
#     t22 rounds (3,4); tool-unsupported — t21 (1); run-bound (1)
#   [SHELL] TOOL_CONFIRM proposed= — write (1), rm-deny (2), the
#     toolrep touch rounds (3,4); verdict=approve (1..3), deny (1),
#     reparse=call (1..3)
#   [SHELL] TOOL_REFUSED confirm-required — the forged tag leg (1);
#     confirm-denied (1); run-bound (1); tool-unsupported (1)
CHAIN_G17=(
    # ── `run ask`: the spawned program's G.17 legs on NoConfirm ──
    "1|[SHELL] cmd=run"
    "1|[ASK] alive"
    "1|[ASK] domain-arm corroborated"
    "1|XSCR_RESUME none"
    "1|[ASK] sid="
    # t19 `run write tmp:askrun hello` — the console-less client can
    # never authenticate a mutation: proposed → verdict=no-path →
    # `refused confirm-required` spliced.
    "1|[ASK] t19 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"run write tmp:askrun hello\""
    "1|[ASK] TOOL_CONFIRM proposed="
    "1|[ASK] TOOL_CONFIRM verdict=no-path"
    "1|[ASK] TOOL_REFUSED confirm-required"
    "1|[ASK] t19 emitted="
    # t20 `confirm:rm tmp:askrun` forged in the emission — refused
    # before any gate (the tag is never authenticated off the wire).
    "1|[ASK] t20 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"confirm:rm tmp:askrun\""
    "2|[ASK] TOOL_REFUSED confirm-required"
    "1|[ASK] t20 emitted="
    # t21 `run kill 3` — outside the mutate family AND the read
    # alphabet: `refused tool-unsupported`, the gate untouched.
    "1|[ASK] t21 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"run kill 3\""
    "1|[ASK] TOOL_REFUSED tool-unsupported"
    "1|[ASK] t21 emitted="
    # t22 `toolrep run touch tmp:askpad` — the repeat emitter: two
    # no-path proposals then the third refuses run-bound + the
    # loop ends on TOOL_RUN exhausted.
    "1|[ASK] t22 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"run touch tmp:askpad\""
    "2|[ASK] TOOL_CONFIRM proposed="
    "2|[ASK] TOOL_CONFIRM verdict=no-path"
    "3|[ASK] TOOL_CONFIRM proposed="
    "3|[ASK] TOOL_CONFIRM verdict=no-path"
    "3|[ASK] TOOL_CALL call=\"run touch tmp:askpad\""
    "1|[ASK] TOOL_RUN used="
    "1|[ASK] TOOL_RUN bound="
    "1|[ASK] TOOL_REFUSED run-bound"
    "1|[ASK] TOOL_RUN exhausted"
    "1|[ASK] t22 emitted="
    "1|[ASK] save bytes="
    "1|[ASK] closed"
    "1|[ASK] emitted="
    "1|[ASK] exit"
    # ── the shell's interactive legs — the real keystroke path ──
    # `tool run write tmp:t1 hello` → prompt → `y` → Approve →
    # reparse=call → exec_line → `wrote 5 bytes` + `applied`.
    "2|XSCR_RESUME none"
    "1|[SHELL] ask sid="
    "1|[SHELL] TOOL_EMIT scripted tag=\"run write tmp:t1 hello\""
    "1|[SHELL] TOOL_CALL call=\"run write tmp:t1 hello\""
    "1|[SHELL] TOOL_CONFIRM proposed="
    "1|[SHELL] TOOL_CONFIRM verdict=approve"
    "1|[SHELL] TOOL_CONFIRM reparse=call"
    "1|[SHELL] TOOL_EXEC bytes="
    "1|[SHELL] TOOL_SPLICED sid="
    "1|[SHELL] tool done calls="
    # `cat tmp:t1` — the mutation landed (`hello` verbatim).
    "1|[SHELL] cmd=cat"
    # `tool run rm tmp:t1` → prompt → `n` → Deny → `refused
    # confirm-denied` — the dispatch never ran.
    "1|[SHELL] TOOL_EMIT scripted tag=\"run rm tmp:t1\""
    "1|[SHELL] TOOL_CALL call=\"run rm tmp:t1\""
    "2|[SHELL] TOOL_CONFIRM proposed="
    "1|[SHELL] TOOL_CONFIRM verdict=deny"
    "1|[SHELL] TOOL_REFUSED confirm-denied"
    "2|[SHELL] tool done calls="
    # `cat tmp:t1` — `hello` still: the deny never dispatched.
    "2|[SHELL] cmd=cat"
    # `tool confirm:rm tmp:t1` — the forged-tag leg on the shell:
    # `refused confirm-required` — never reaches the gate.
    "1|[SHELL] TOOL_EMIT scripted tag=\"confirm:rm tmp:t1\""
    "1|[SHELL] TOOL_CALL call=\"confirm:rm tmp:t1\""
    "1|[SHELL] TOOL_REFUSED confirm-required"
    "3|[SHELL] tool done calls="
    # `toolrep run touch tmp:pad` — `y`,`y` approve two rounds
    # (`touch: made` inside each window), the third refuses
    # run-bound and the loop ends on TOOL_RUN exhausted.
    "1|[SHELL] TOOL_EMIT scripted tag=\"run touch tmp:pad\""
    "1|[SHELL] TOOL_CALL call=\"run touch tmp:pad\""
    "3|[SHELL] TOOL_CONFIRM proposed="
    "2|[SHELL] TOOL_CONFIRM verdict=approve"
    "2|[SHELL] TOOL_CONFIRM reparse=call"
    "4|[SHELL] TOOL_CONFIRM proposed="
    "3|[SHELL] TOOL_CONFIRM verdict=approve"
    "3|[SHELL] TOOL_CONFIRM reparse=call"
    "3|[SHELL] TOOL_CALL call=\"run touch tmp:pad\""
    "1|[SHELL] TOOL_RUN used="
    "1|[SHELL] TOOL_RUN bound="
    "1|[SHELL] TOOL_REFUSED run-bound"
    "1|[SHELL] TOOL_RUN exhausted"
    "4|[SHELL] tool done calls="
    # `ls tmp:` — `t1` and `pad` named among the dirents.
    "1|[SHELL] cmd=ls"
    # `tool run kill 3` — outside the mutate family: `refused
    # tool-unsupported` typed, the gate untouched.
    "1|[SHELL] TOOL_EMIT scripted tag=\"run kill 3\""
    "1|[SHELL] TOOL_CALL call=\"run kill 3\""
    "1|[SHELL] TOOL_REFUSED tool-unsupported"
    "5|[SHELL] tool done calls="
    "1|[SHELL] cmd=quit"
    "1|[SHELL] parked"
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
    # The console-less client's confirm-required precedes the shell's
    # first approved keystroke — the no-path leg runs earlier.
    "1|[ASK] TOOL_CONFIRM verdict=no-path|1|[SHELL] TOOL_CONFIRM verdict=approve"
    "1|[ASK] t22 emitted=|1|[SHELL] cmd=tool"
    # Proposed precedes verdict; the approve precedes the exec.
    "1|[SHELL] TOOL_CONFIRM proposed=|1|[SHELL] TOOL_CONFIRM verdict=approve"
    "1|[SHELL] TOOL_CONFIRM verdict=approve|1|[SHELL] TOOL_EXEC bytes="
    "2|[SHELL] TOOL_CONFIRM proposed=|1|[SHELL] TOOL_CONFIRM verdict=deny"
    # The run-bound markers precede the exhausted verdict.
    "1|[SHELL] TOOL_RUN used=|1|[SHELL] TOOL_RUN exhausted"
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
# (repeated run legs emit identical marker text).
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
# marker's nth occurrence (the confirm keystrokes gate on the nth
# `TOOL_CONFIRM proposed=` — each proposal needs its own answer).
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
    : > "$iter_log"
    log "[QEMU] iteration $i/$repeat_n log=$iter_log"

    cat "${serial_base}.out" >> "$iter_log" &
    cat_pid=$!

    # The scripted session: each send gates on a marker or the next
    # prompt — never wall-clock; each `y`/`n` gates on the nth
    # `[SHELL] TOOL_CONFIRM proposed=` marker — the keystroke rides
    # the same serial RX a user's keyboard would.
    (
        deadline=$(( $(date +%s) + timeout_s - 20 ))
        # 1) feed the console evidence client's READ poll the moment
        #    the UART is armed; it then CLOSES the epoch.
        # Garble-tolerant fragment needles: the com1 UART interleaves
        # domains mid-line (run-2's `[ASSIST] serving door=97` landed
        # as `[ASSIST] servu!` under daemon telemetry) — an exact
        # literal gate deadlocks; a distinctive prefix does not.
        if wait_marker "$iter_log" "irq4 ar" "$deadline"; then
            printf '\n' >&8
            log "[inject] fed LF to console evidence client (its READ poll closes the epoch fast)"
        fi
        wait_marker "$iter_log" "[SHELL] prompt" "$deadline" || exit 0
        wait_marker "$iter_log" "registered as pm" "$deadline" || exit 0
        # The assistant registers only after staging + its evidence
        # legs — minutes at TCG cadence. Gate on serving, not spawn.
        wait_marker "$iter_log" "[ASSIST] serv" "$deadline" || exit 0
        # 2) `help` — smoke the shell alive before the runs.
        printf 'help\n' >&8;  log "[inject] sent: help"
        while [[ $(cmd_count "$iter_log") -lt 1 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 3) `run ask` — the spawned program's twenty-two legs:
        #    t1..t18 the G.11/G.15 set unchanged; the G.17 legs on
        #    the always-closed NoConfirm gate: t19 `run write
        #    tmp:askrun` → verdict=no-path → refused
        #    confirm-required; t20 a forged `confirm:` tag → refused
        #    confirm-required (the wire never authenticates); t21
        #    `run kill` → refused tool-unsupported; t22 `toolrep run
        #    touch` → two no-path refusals then refused run-bound +
        #    TOOL_RUN exhausted — the bound closes with zero
        #    keystrokes (NoConfirm never prompts).
        printf 'run ask\n' >&8;  log "[inject] sent: run ask (t1..t22 — the G.17 legs on NoConfirm)"
        while [[ $(cmd_count "$iter_log") -lt 2 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 1 "ASK] exit" "$deadline" || exit 0
        # 4) `tool run write tmp:t1 hello` — the interactive leg:
        #    TOOL_CONFIRM proposed= prints, the injected `y` answers
        #    the bounded readline, verdict=approve → reparse=call →
        #    exec_line dispatches `write` through the shell's own
        #    doors (`wrote 5 bytes to tmp:t1` inside the window),
        #    `applied` splices.
        printf 'tool run write tmp:t1 hello\n' >&8;  log "[inject] sent: tool run write tmp:t1 hello (approve leg)"
        while [[ $(cmd_count "$iter_log") -lt 3 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        if wait_nth_marker "$iter_log" 1 "TOOL_CONFIRM" "$deadline"; then
            printf 'y\n' >&8; log "[inject] sent keystroke: y (approve write tmp:t1)"
        else
            exit 0
        fi
        wait_nth_marker "$iter_log" 1 "tool done calls=" "$deadline" || exit 0
        # 5) `cat tmp:t1` — the mutation landed: `hello` verbatim.
        printf 'cat tmp:t1\n' >&8;  log "[inject] sent: cat tmp:t1 (post-apply verify)"
        while [[ $(cmd_count "$iter_log") -lt 4 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 6) `tool run rm tmp:t1` — the deny leg: `n` answers the
        #    prompt → verdict=deny → `refused confirm-denied`; the
        #    dispatch never ran (cat still reads `hello`).
        printf 'tool run rm tmp:t1\n' >&8;  log "[inject] sent: tool run rm tmp:t1 (deny leg)"
        while [[ $(cmd_count "$iter_log") -lt 5 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        if wait_nth_marker "$iter_log" 2 "TOOL_CONFIRM" "$deadline"; then
            printf 'n\n' >&8; log "[inject] sent keystroke: n (deny rm tmp:t1)"
        else
            exit 0
        fi
        wait_nth_marker "$iter_log" 2 "tool done calls=" "$deadline" || exit 0
        # 7) `cat tmp:t1` — `hello` still present: the deny proof.
        printf 'cat tmp:t1\n' >&8;  log "[inject] sent: cat tmp:t1 (post-deny verify)"
        while [[ $(cmd_count "$iter_log") -lt 6 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 8) `tool confirm:rm tmp:t1` — the forged-tag leg: a
        #    `confirm:` parsed off a raw emission refuses
        #    confirm-required before the gate — the wire never
        #    authenticates a mutation.
        printf 'tool confirm:rm tmp:t1\n' >&8;  log "[inject] sent: tool confirm:rm tmp:t1 (forged-tag leg)"
        while [[ $(cmd_count "$iter_log") -lt 7 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 3 "tool done calls=" "$deadline" || exit 0
        # 9) `toolrep run touch tmp:pad` — the bound leg: `y` and `y`
        #    approve rounds 1-2 (`touch: made` inside each window),
        #    the third emission refuses `run-bound` + TOOL_RUN
        #    exhausted — the gate is never asked a third time.
        printf 'toolrep run touch tmp:pad\n' >&8;  log "[inject] sent: toolrep run touch tmp:pad (bound leg)"
        while [[ $(cmd_count "$iter_log") -lt 8 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        if wait_nth_marker "$iter_log" 3 "TOOL_CONFIRM" "$deadline"; then
            printf 'y\n' >&8; log "[inject] sent keystroke: y (approve touch round 1)"
        else
            exit 0
        fi
        if wait_nth_marker "$iter_log" 4 "TOOL_CONFIRM" "$deadline"; then
            printf 'y\n' >&8; log "[inject] sent keystroke: y (approve touch round 2)"
        else
            exit 0
        fi
        wait_nth_marker "$iter_log" 1 "TOOL_RUN exhausted" "$deadline" || exit 0
        wait_nth_marker "$iter_log" 4 "tool done calls=" "$deadline" || exit 0
        # 10) `ls tmp:` — the landing set: `t1` and `pad` named.
        printf 'ls tmp:\n' >&8;  log "[inject] sent: ls tmp: (t1 + pad named)"
        while [[ $(cmd_count "$iter_log") -lt 9 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 11) `tool run kill 3` — outside the mutate family:
        #     `refused tool-unsupported`, no prompt, no runs cost.
        printf 'tool run kill 3\n' >&8;  log "[inject] sent: tool run kill 3 (unsupported verb)"
        while [[ $(cmd_count "$iter_log") -lt 10 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 5 "tool done calls=" "$deadline" || exit 0
        # 12) honest close — release the epoch, park (not shutdown).
        printf 'quit\n' >&8;  log "[inject] sent: quit"
        wait_marker "$iter_log" "[SHELL] park" "$deadline" || true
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

    a_ok=0; r_ok=0; b_ok=0; v_ok=0; g_ok=0; c_ok=0; p_ok=0; x_ok=0; t_ok=0; s_ok=0; g17_ok=0; o_ok=0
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
    scan_nth_chain "G17" "$i" "$scan_log" "${CHAIN_G17[@]}" && g17_ok=1 || true
    o_ok=0
    for pair in "${ORDER_PAIRS[@]}"; do
        scan_order_pair "$i" "$scan_log" "$pair" || o_ok=1
    done
    [[ "$o_ok" -eq 0 ]] && echo "iter${i}_order_pairs=all_honored" >> "$cmd_side" || true

    # The G.17 cross-checks — the verdict text between a leg's EMIT
    # marker and its next TOOL_SPLICED is the splice's own bytes:
    # `applied` on approvals, `refused <reason>` on every typed
    # refusal, the dispatch's own output line (`wrote 5 bytes`,
    # `touch: made`) inside the same window on Approve legs.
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
    # ── the ask legs (NoConfirm — never a keystroke) ──
    xc "t19 TOOL_EMIT" 1 "refused confirm-required" || xc_fails+=("t19-nopath-required")
    xc "t20 TOOL_EMIT" 1 "refused confirm-required" || xc_fails+=("t20-forge-required")
    xc "t21 TOOL_EMIT" 1 "refused tool-unsupported" || xc_fails+=("t21-unsupported")
    xc "t22 TOOL_EMIT" 1 "refused confirm-required" || xc_fails+=("t22-round1-required")
    xc "[ASK] TOOL_RUN used=" 1 "refused run-bound" || xc_fails+=("t22-run-bound")
    # ── the shell's interactive legs ──
    # approve: the dispatch's own output lands inside the tool window.
    xc 'tag="run write tmp:t1 hello"' 1 "wrote 5 bytes to tmp:t1" || xc_fails+=("write-dispatch-ran")
    xc 'tag="run write tmp:t1 hello"' 1 "applied" || xc_fails+=("write-applied-splice")
    # deny: the typed refusal, no dispatch output.
    xc 'tag="run rm tmp:t1"' 1 "refused confirm-denied" || xc_fails+=("rm-deny-refused")
    # forged confirm: refused before the gate.
    xc 'tag="confirm:rm tmp:t1"' 1 "refused confirm-required" || xc_fails+=("forge-required")
    # toolrep: two approvals (`touch: made` lands inside each round's
    # window — the second approval's window ends at its own splice).
    xc 'tag="run touch tmp:pad"' 1 "touch: made" || xc_fails+=("touch-r1-made")
    xc 'tag="run touch tmp:pad"' 1 "applied" || xc_fails+=("touch-applied-splice")
    xc "[SHELL] TOOL_RUN used=" 1 "refused run-bound" || xc_fails+=("toolrep-run-bound")
    # unsupported verb — refused before the bound, no prompt shown.
    xc 'tag="run kill 3"' 1 "refused tool-unsupported" || xc_fails+=("kill-unsupported")
    # The two `cat tmp:t1` verifications — `hello` present after the
    # approve AND still present after the deny.
    awk '
        /\[SHELL\] cmd=cat/ {catc++; incat=1; next}
        incat && /\[SHELL\] cmd=/ {incat=0}
        incat && catc==1 && index($0,"hello") {found1=1}
        incat && catc==2 && index($0,"hello") {found2=1}
        END {exit !(found1 && found2)}
    ' "$scan_log" || xc_fails+=("cat-hello-present-post-approve-and-deny")
    # `ls tmp:` names the landing set — `t1` (written) + `pad`
    # (touched twice) among the dirents.
    awk '
        /\[SHELL\] cmd=ls/ {inls=1; next}
        inls && /\[SHELL\] cmd=/ {inls=0}
        inls && index($0,"t1") {f1=1}
        inls && index($0,"pad") {f2=1}
        END {exit !(f1 && f2)}
    ' "$scan_log" || xc_fails+=("ls-names-t1-and-pad")
    [[ "${#xc_fails[@]}" -eq 0 ]] && xc_ok=1
    echo "iter${i}_g17_crosscheck=$([[ "$xc_ok" -eq 1 ]] && echo matched || echo "missed:${xc_fails[*]}")" >> "$cmd_side"
    [[ "$xc_ok" -eq 1 ]] || o_ok=1

    # Fail-pattern scan — absence matters as much as presence.
    # `[ASSIST] FAIL reason=` is the in-domain legs' own fatal print;
    # XSCR_*_REFUSED / resume-refused and the G.17 TOOL_REFUSED
    # <reason> legs are the lane's DESIRED typed refusals, never
    # failures.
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
    for detail in "[ASK] sid=" "[ASK] t1 emitted=" "[ASK] t19 emitted=" "[ASK] t20 emitted=" "[ASK] t21 emitted=" "[ASK] t22 emitted=" "[ASK] TOOL_CONFIRM proposed=" "[ASK] TOOL_CONFIRM verdict=no-path" "[ASK] TOOL_REFUSED confirm-required" "[ASK] TOOL_REFUSED tool-unsupported" "[ASK] TOOL_REFUSED run-bound" "[ASK] TOOL_RUN exhausted" "[ASK] save bytes=" "[ASK] emitted=" "[SHELL] TOOL_EMIT scripted tag=" "[SHELL] TOOL_CONFIRM proposed=" "[SHELL] TOOL_CONFIRM verdict=approve" "[SHELL] TOOL_CONFIRM verdict=deny" "[SHELL] TOOL_CONFIRM reparse=call" "[SHELL] TOOL_REFUSED confirm-denied" "[SHELL] TOOL_REFUSED confirm-required" "[SHELL] TOOL_REFUSED run-bound" "[SHELL] TOOL_REFUSED tool-unsupported" "[SHELL] TOOL_RUN exhausted" "[SHELL] tool done calls=" "XSCR_RESUME none" "XSCR_SAVE sid=" "XSCR_AUTO_SAVE sid=" "[TMPFS] serving door=97"; do
        line="$(grep -anF "$detail" "$scan_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done
    # Count-pinned evidence: the tool-convention marker census — how
    # many parsed calls ran, how many refusals, the run bound, the
    # gate verdicts, the splice count, the live-model verdicts.
    echo "iter${i}_ask_tool_call_count=$(grep -acF '[ASK] TOOL_CALL call=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_ask_tool_exec_count=$(grep -acF '[ASK] TOOL_EXEC bytes=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_ask_tool_refused_code_count=$(grep -acF '[ASK] TOOL_REFUSED code=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_ask_tool_spliced_count=$(grep -acF '[ASK] TOOL_SPLICED sid=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_ask_tool_budget_count=$(grep -acF '[ASK] TOOL_BUDGET exhausted' "$scan_log" || true)" >> "$cmd_side"
    # n-G3-3: real lines are `[ASK] tN TOOL_LIVE tag=` — the leg tag
    # breaks the substring, so the census greps the two halves.
    echo "iter${i}_ask_tool_live_count=$(grep -aF '[ASK]' "$scan_log" | grep -acF 'TOOL_LIVE tag=' || true)" >> "$cmd_side"
    echo "iter${i}_shell_tool_call_count=$(grep -acF '[SHELL] TOOL_CALL call=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_tool_exec_count=$(grep -acF '[SHELL] TOOL_EXEC bytes=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_tool_spliced_count=$(grep -acF '[SHELL] TOOL_SPLICED sid=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_tool_budget_count=$(grep -acF '[SHELL] TOOL_BUDGET exhausted' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_tool_live_count=$(grep -acF '[SHELL] TOOL_LIVE tag=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_tool_done_count=$(grep -acF '[SHELL] tool done calls=' "$scan_log" || true)" >> "$cmd_side"
    # The G.17 gate census — the spec's named markers: how many
    # proposals the confirm shown saw, how many approved/denied/
    # no-path, each typed refusal class, the run bound, the re-parse.
    echo "iter${i}_g17_confirm_shown=$(grep -acF 'TOOL_CONFIRM proposed=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g17_confirm_approve=$(grep -acF 'TOOL_CONFIRM verdict=approve' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g17_confirm_deny=$(grep -acF 'TOOL_CONFIRM verdict=deny' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g17_confirm_nopath=$(grep -acF 'TOOL_CONFIRM verdict=no-path' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g17_confirm_reparse=$(grep -acF 'TOOL_CONFIRM reparse=call' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g17_applied=$(grep -acE '^applied$' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g17_refused_required=$(grep -acF 'TOOL_REFUSED confirm-required' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g17_refused_denied=$(grep -acF 'TOOL_REFUSED confirm-denied' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g17_refused_bound=$(grep -acF 'TOOL_REFUSED run-bound' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g17_refused_unsupported=$(grep -acF 'TOOL_REFUSED tool-unsupported' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g17_run_used_marks=$(grep -acF 'TOOL_RUN used=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g17_run_exhausted=$(grep -acF 'TOOL_RUN exhausted' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g17_run_call_count=$(grep -acF 'call="run ' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g17_confirm_call_count=$(grep -acF 'call="confirm:' "$scan_log" || true)" >> "$cmd_side"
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
        if [[ "$a_ok" -eq 1 && "$r_ok" -eq 1 && "$b_ok" -eq 1 && "$v_ok" -eq 1 && "$g_ok" -eq 1 && "$c_ok" -eq 1 && "$p_ok" -eq 1 && "$x_ok" -eq 1 && "$t_ok" -eq 1 && "$s_ok" -eq 1 && "$g17_ok" -eq 1 && "$o_ok" -eq 0 ]]; then
            echo "iter${i}_marker_chains=all_present_in_order"
        else
            echo "iter${i}_marker_chains=BROKEN"
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status chains=$([[ $a_ok -eq 1 ]] && echo -n A || echo -n 'A!')$([[ $r_ok -eq 1 ]] && echo -n R || echo -n 'R!')$([[ $b_ok -eq 1 ]] && echo -n B || echo -n 'B!')$([[ $v_ok -eq 1 ]] && echo -n V || echo -n 'V!')$([[ $g_ok -eq 1 ]] && echo -n G || echo -n 'G!')$([[ $c_ok -eq 1 ]] && echo -n C || echo -n 'C!')$([[ $p_ok -eq 1 ]] && echo -n P || echo -n 'P!')$([[ $x_ok -eq 1 ]] && echo -n X || echo -n 'X!')$([[ $t_ok -eq 1 ]] && echo -n T || echo -n 'T!')$([[ $s_ok -eq 1 ]] && echo -n S || echo -n 'S!')$([[ $g17_ok -eq 1 ]] && echo -n G17 || echo -n 'G17!')$([[ $o_ok -eq 0 ]] && echo -n O || echo -n 'O!') log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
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
