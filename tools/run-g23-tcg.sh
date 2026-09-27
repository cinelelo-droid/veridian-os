#!/usr/bin/env bash
# run-g23-tcg.sh — Track G.23 evidence: `[[tool:history]]` —
# the assistant recalls the session's OWN command history. The
# shell's bounded U28 history ring (the `history` builtin —
# eviction-surviving absolute entry numbers, `N line` rows)
# is now reachable through the tool-dispatch pipeline: the wire
# alphabet's nineteenth verb `history` parses `[[tool:history]]`
# (bare — the whole live ring) and `[[tool:history|N]]` (the last
# N entries, N ≤ TOOL_HISTORY_MAX=32 — the ring cap verbatim) to
# `ToolCall::History`, whose exec rides the SAME ConfirmGate arm
# the observation verbs take: `gate.exec_history(n)` stages the
# ring rows `<e> <line>` whole (a row past `out`'s room counts
# into the `+N more` can't-know tail — never a mid-row clip) and
# closes with the `[SHELL] history_rows=` census. A READ verb —
# `script_gate` and the `$(`-substitution census class `history`
# ReadOnly (produce-side); the mutation shapes refuse at the ARG
# CENSUS before any gate: `history|-c` (and every non-digit arg)
# mints `refused history: bad arg` typed — the ring-clear byte
# NEVER reaches a console (`history -c` interactive stays the
# shell REPL's own Mutating class, untouched). `TOOL_REPAIR_SNAP`
# (21 = 19 verbs + run + confirm) snaps `histry`/`hitory` dist-1
# like every verb; `histroy`/`hisotry` are adjacent
# TRANSPOSITIONS — distance-2 under `within_one_edit`, the honest
# bound, never repaired. `NoConfirm` in the ask path refuses
# `confirm-required` — never wire-authenticated.
#
# THE SESSION (one scripted serial run, every marker checked in
# order):
#   boot spine → in-domain legs T14..T21 → `run ask` (sixty-one
#   legs — t1..t56 the G.11..G.22 set unchanged, then the G.23
#   history legs on NoConfirm: t57 `[[tool:history]]` → the
#   console-less exec_history arm → refused confirm-required;
#   t58 `[[tool:history|2]]` → exec_history(Some(2)) → refused
#   confirm-required; t59 `[[tool:history|-c]]` → refused
#   history: bad arg typed at the arg census (no gate); t60
#   `[[tool:histry]]` → `repaired: histry→history` → same
#   console-less verdict; t61 `[[tool:histroy]]` → the honest
#   dist-2 bound — NO repair, no call) → the shell legs on
#   ShellConfirmGate — `echo A1`/`echo A2`/`echo A3` feed the
#   ring through the ordinary REPL path → `toolseq
#   [[tool:history]]` runs UNGATED (a READ verb — no
#   TOOL_CONFIRM) → staged rows carry `echo A1`/`A2`/`A3` in
#   order → `toolseq [[tool:history|2]]` stages the LAST two
#   entries only (the two toolseq lines themselves — no echo
#   row in the window) → `toolseq [[tool:history|-c]]` →
#   `refused history: bad arg` — the gate never proposes →
#   `toolseq [[tool:histry]]` → `repaired: histry→history` →
#   the same ungated exec → `quit`. TOOL_LIVE may stay prose —
#   the 260k-class model only chats; the scripted emitters are
#   the machinery legs.
#
# The run's verbatim markers + machine census are authored into the
# committed sidecar kernel/logs/solo-integration/g23-history.cmd.txt.
#
# QEMU's `-chardev pipe` exposes COM1 as host FIFOs; each command
# gates on the next `[SHELL] cmd=` marker or the spawned program's
# exit marker — never wall-clock. The keystroke rides the SAME
# serial RX a user's keyboard would — the real interactive path,
# not a scripted bypass. Timeout-124 is the designed exit. TCG
# only.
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
  tools/run-g23-tcg.sh [options]

Options:
  --manifest PATH       Composition manifest (default:
                        manifest/userland.toml — G.23 needs the
                        assistant + tmpfs + shell + ask members)
  --features FEATURES   Kernel features (default:
                        r02b-i1-logical-topology,pci-program,iommu-program-confirm)
  --init-features F     init-crate features (default: blk-conf-profile)
  --intremap 0|1        Pass intremap=on to intel-iommu (default: 1)
  --smp N               QEMU -smp N (default: 1 — TCG cannot do SMP>1)
  --repeat N            Number of boot iterations (default: 1)
  --timeout SECONDS     External timeout per iteration (default: 4200 —
                        the assistant's ~150k-word staging leg plus
                        the real model turns on the shell legs)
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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-g23-tcg.log"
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
    log "=   VeridianOS G.23 toolhistory TCG Builder (manifest)  ="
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
        stage="$(mktemp -d /tmp/veridian-g23-stage.XXXXXX)"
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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-g23.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-g23.XXXXXX.fd)"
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
blk_disk="/tmp/g23-disks/g23_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/g23_d1.img"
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
    echo "script=LF for console evidence client at 'irq4 armed'; then prompt+pm-gated: help, run ask (sixty-one legs — t1..t56 the G.11..G.22 set unchanged; the G.23 history legs on NoConfirm: t57 [[tool:history]] bare -> console-less exec_history -> refused confirm-required, t58 [[tool:history|2]] -> exec_history(Some(2)) -> refused confirm-required, t59 [[tool:history|-c]] -> refused history: bad arg typed at the arg census (no gate), t60 [[tool:histry]] repaired: histry->history -> same verdict, t61 [[tool:histroy]] honest dist-2 bound -> NO repair no call; SAVE transcript), echo A1, echo A2, echo A3 (the ring feeds), toolseq [[tool:history]] -> UNGATED (read verb, no TOOL_CONFIRM) -> staged rows carry echo A1/A2/A3 in order + history_rows= census, toolseq [[tool:history|2]] -> last two entries only (the toolseq lines themselves — no echo row), toolseq [[tool:history|-c]] -> refused history: bad arg (gate never proposes), toolseq [[tool:histry]] -> repaired -> same ungated exec, quit"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for Track G.23 — [[tool:history[|N]]]: the shell's U28 command-history ring exposed to the assistant — bare stages the whole live ring, |N (N<=TOOL_HISTORY_MAX=32, the ring cap) the last N; rows stage whole (<e> <line>) with a +N more can't-know tail and the [SHELL] history_rows= census; exec rides ConfirmGate::exec_history like every observation verb — READ class in script_gate and the \$(-substitution census (produce-side), while history|-c and every non-digit arg refuse history: bad arg at the arg census BEFORE any gate (the ring-clear mutation stays REPL-side); histry/hitory snap dist-1, histroy/hisotry are honest dist-2 transpositions — never repaired. Zero new wire ops; R-U-4 intact; NoConfirm refuses confirm-required in the ask path — not hardware, not a performance claim"
} > "$cmd_side"

# CHAIN_A: kernel-boot + init program-order spine through the
# spawn/registry arms — the same compositional spine every lane
# walks.
CHAIN_A=(
    "[KRNL] VERIDIAN_RDI_MATCH"
    "[KRNL] VERIDIAN_DDENV_CORROBORATED"
    "[KRNL] alive"
    "[KRNL] kinit done"
    "[KRNL] init spawned"
    "[KRNL] park init"
    "[INIT] INIT_RDI_MATCH"
    "[INIT] INIT_DDENV_CORROBORATED"
    "[INIT] alive"
    "[INIT] initfs staged"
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
# occurrences. G.23's shell legs: three `echo` sends feed the U28
# ring through the ordinary REPL, then four `toolseq` emissions
# walk the recall arm (bare, |2 tail, |-c refusal, histry snap),
# and `quit` parks.
CHAIN_S=(
    "[SHELL] SHELL_RDI_MATCH rdi="
    "[SHELL] SHELL_DDENV_CORROBORATED devices=0"
    "[SHELL] shell registered"
    "[SHELL] console door="
    "[SHELL] console hello ack ver=1"
    "[SHELL] prompt up"
    "[SHELL] cmd=help"
    "[SHELL] cmd=run"
    "[SHELL] cmd=echo"
    "[SHELL] cmd=toolseq"
    "[SHELL] cmd=quit"
    "[SHELL] parked"
)
# Positional (nth-occurrence) chain — each entry pins its window via
# occurrence index. Marker occurrence schedule:
#   XSCR_RESUME none — run-ask mint (1) + the shell's first bind (2)
#   [ASK] TOOL_CALL call="history" — t57 (1), t60 repaired (2)
#   [ASK] TOOL_CALL call="history|2" — t58 (1)
#   [ASK] TOOL_CALL call="history|-c" — t59 (1)
#   [ASK] TOOL_REPAIR histry->history — t60 (1)
#   [ASK] TOOL_REFUSED confirm-required — the G.11..G.22 ladder's
#     own count (…) then t57 (+1), t58 (+1), t60 (+1)
#   [ASK] TOOL_REFUSED history: bad arg — t59 (1)
#   [SHELL] TOOL_CALL call="history" — the bare leg (1), the
#     repaired leg (2); call="history|2" (1); call="history|-c" (1)
#   [SHELL] history_rows= — the bare leg's whole-ring census (1),
#     the |2 leg's tail census (2), the repaired leg's whole-ring
#     census (3)
#   [SHELL] TOOL_REFUSED history: bad arg — the |-c leg (1)
#   [SHELL] TOOL_REPAIR histry->history — the snap leg (1)
#   [SHELL] TOOL_SPLICED — the four toolseq legs (1..4)
CHAIN_G23=(
    # ── `run ask`: the spawned program's G.11..G.22+G.23 legs on NoConfirm ──
    "1|[SHELL] cmd=run"
    "1|[ASK] alive"
    "1|[ASK] domain-arm corroborated"
    "1|XSCR_RESUME none"
    "1|[ASK] sid="
    # The G.11..G.21 set ends at t35 — the repair legs follow, and
    # G.22's script legs close at t56.
    "1|[ASK] t35 emitted="
    "1|[ASK] t48 emitted="
    "1|[ASK] t56 emitted="
    # ── the G.23 history legs on NoConfirm ──
    # t57 — `history` bare: the whole live ring would stage — the
    # console-less exec_history arm types `refused confirm-required`
    # (NoConfirm owns no console door — honest posture, never a
    # dispatched read).
    "1|[ASK] t57 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"history\""
    "1|[ASK] t57 emitted="
    # t58 — `history|2` → exec_history(Some(2)) → same verdict.
    "1|[ASK] t58 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"history|2\""
    "1|[ASK] t58 emitted="
    # t59 — `history|-c` → the ARG CENSUS types `refused history:
    # bad arg` BEFORE the gate — no proposal is minted.
    "1|[ASK] t59 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"history|-c\""
    "1|[ASK] TOOL_REFUSED history: bad arg"
    "1|[ASK] t59 emitted="
    # t60 — `histry`→`history` snap: repaired first, then the
    # console-less exec verdict (repair mints zero authority).
    "1|[ASK] t60 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_REPAIR histry->history"
    "2|[ASK] TOOL_CALL call=\"history\""
    "1|[ASK] t60 emitted="
    # t61 — `histroy` transposition — the honest dist-2 bound:
    # NO repair mark, NO call row (Prose through, never a mint).
    "1|[ASK] t61 TOOL_EMIT scripted tag="
    "1|[ASK] t61 emitted="
    "1|[ASK] save bytes="
    "1|[ASK] closed"
    "1|[ASK] emitted="
    "1|[ASK] exit"
    # ── the shell's history legs — the real keystroke path ──
    # `echo A1`/`echo A2`/`echo A3` — three ordinary REPL lines feed
    # the U28 ring (each `[SHELL] cmd=echo` recorded BEFORE its
    # dispatch — the record point precedes the verb).
    "2|XSCR_RESUME none"
    "1|[SHELL] ask sid="
    "1|[SHELL] cmd=echo"
    "2|[SHELL] cmd=echo"
    "3|[SHELL] cmd=echo"
    # `toolseq [[tool:history]]` — a READ verb: UNGATED (no
    # TOOL_CONFIRM in the window); the staged rows carry the three
    # echo lines in entry order; `history_rows=` closes the census.
    "1|[SHELL] cmd=toolseq"
    "1|[SHELL] TOOL_EMIT scripted seq="
    "1|[SHELL] TOOL_CALL call=\"history\""
    "1|[SHELL] TOOL_EXEC bytes="
    "1|[SHELL] history_rows="
    "1|[SHELL] TOOL_SPLICED sid="
    "1|[SHELL] tool done calls="
    # `toolseq [[tool:history|2]]` — the bounded tail: two rows
    # only (the two toolseq lines), `history_rows=2`.
    "2|[SHELL] cmd=toolseq"
    "2|[SHELL] TOOL_EMIT scripted seq="
    "1|[SHELL] TOOL_CALL call=\"history|2\""
    "2|[SHELL] TOOL_EXEC bytes="
    "2|[SHELL] history_rows="
    "2|[SHELL] TOOL_SPLICED sid="
    "2|[SHELL] tool done calls="
    # `toolseq [[tool:history|-c]]` — `refused history: bad arg`
    # typed at the arg census — NO gate, NO exec, NO rows census.
    "3|[SHELL] cmd=toolseq"
    "3|[SHELL] TOOL_EMIT scripted seq="
    "1|[SHELL] TOOL_CALL call=\"history|-c\""
    "1|[SHELL] TOOL_REFUSED history: bad arg"
    "3|[SHELL] TOOL_SPLICED sid="
    "3|[SHELL] tool done calls="
    # `toolseq [[tool:histry]]` — dist-1 snap: `repaired:
    # histry→history` discloses, then the same ungated exec.
    "4|[SHELL] cmd=toolseq"
    "4|[SHELL] TOOL_EMIT scripted seq="
    "1|[SHELL] TOOL_REPAIR histry->history"
    "2|[SHELL] TOOL_CALL call=\"history\""
    "3|[SHELL] TOOL_EXEC bytes="
    "3|[SHELL] history_rows="
    "4|[SHELL] TOOL_SPLICED sid="
    "4|[SHELL] tool done calls="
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
    # The G.23 legs start only after the G.22 set closed.
    "1|[ASK] t56 emitted=|1|[ASK] t57 TOOL_EMIT scripted tag="
    # Repair order is the invariant: the snap disclosure lands
    # BEFORE the repaired call's own row — the typed bad-arg
    # refusal needs no gate marker at all.
    "1|[ASK] TOOL_REPAIR histry->history|2|[ASK] TOOL_CALL call=\"history\""
    # ask's session closes before the shell legs begin.
    "1|[ASK] exit|1|[SHELL] cmd=echo"
    # The ring feeds in order — A1's dispatch precedes A2's precedes
    # A3's precedes the recall call.
    "1|[SHELL] cmd=echo|2|[SHELL] cmd=echo"
    "2|[SHELL] cmd=echo|3|[SHELL] cmd=echo"
    "3|[SHELL] cmd=echo|1|[SHELL] cmd=toolseq"
    # The read verbs: NO TOOL_CONFIRM before their exec — the
    # TOOL_CALL directly precedes TOOL_EXEC, the rows census closes
    # the leg, the splice lands after.
    "1|[SHELL] TOOL_CALL call=\"history\"|1|[SHELL] TOOL_EXEC bytes="
    "1|[SHELL] TOOL_EXEC bytes=|1|[SHELL] history_rows="
    "1|[SHELL] history_rows=|1|[SHELL] TOOL_SPLICED sid="
    "1|[SHELL] TOOL_CALL call=\"history|2\"|2|[SHELL] history_rows="
    # The |-c refusal: call BEFORE refusal — and no exec between
    # them (the arg census types it before the gate).
    "1|[SHELL] TOOL_CALL call=\"history|-c\"|1|[SHELL] TOOL_REFUSED history: bad arg"
    # The snap leg: the REPAIR mark precedes the repaired call.
    "1|[SHELL] TOOL_REPAIR histry->history|2|[SHELL] TOOL_CALL call=\"history\""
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
    # `a` may itself carry `|` (the history tail-form tags).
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
# marker's nth occurrence (the splice/done markers repeat per leg —
# each send gates on its own nth).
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
    # prompt — never wall-clock. No confirm keystrokes this lane —
    # `history` is a READ verb; the one typed refusal arrives on
    # its own.
    (
        deadline=$(( $(date +%s) + timeout_s - 20 ))
        # 1) feed the console evidence client's READ poll the moment
        #    the UART is armed; it then CLOSES the epoch.
        # Garble-tolerant fragment needles: the com1 UART interleaves
        # domains mid-line — an exact literal gate deadlocks; a
        # distinctive prefix does not.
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
        # 3) `run ask` — the spawned program's sixty-one legs:
        #    t1..t56 the G.11..G.22 set unchanged; the G.23 history
        #    legs on NoConfirm: t57 bare -> console-less
        #    confirm-required, t58 |2 -> same, t59 |-c -> refused
        #    history: bad arg at the arg census, t60 histry snap ->
        #    same verdict, t61 histroy -> honest dist-2, no call.
        printf 'run ask\n' >&8;  log "[inject] sent: run ask (t1..t61 — the G.23 history legs on NoConfirm)"
        while [[ $(cmd_count "$iter_log") -lt 2 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 1 "ASK] exit" "$deadline" || exit 0
        # 4) `echo A1` / `echo A2` / `echo A3` — three ordinary REPL
        #    lines feed the U28 ring (each records BEFORE dispatch).
        printf 'echo A1\n' >&8;  log "[inject] sent: echo A1 (ring feed)"
        while [[ $(cmd_count "$iter_log") -lt 3 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'echo A2\n' >&8;  log "[inject] sent: echo A2 (ring feed)"
        while [[ $(cmd_count "$iter_log") -lt 4 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'echo A3\n' >&8;  log "[inject] sent: echo A3 (ring feed)"
        while [[ $(cmd_count "$iter_log") -lt 5 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 5) `toolseq [[tool:history]]` — the READ verb runs UNGATED:
        #    staged rows carry `echo A1`/`A2`/`A3` in entry order;
        #    `history_rows=` closes the census.
        printf 'toolseq [[tool:history]]\n' >&8;  log "[inject] sent: toolseq history bare (ungated read)"
        while [[ $(cmd_count "$iter_log") -lt 6 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 1 "tool done calls=" "$deadline" || exit 0
        # 6) `toolseq [[tool:history|2]]` — the LAST two entries only:
        #    the two toolseq lines — no echo row in the window.
        printf 'toolseq [[tool:history|2]]\n' >&8;  log "[inject] sent: toolseq history|2 (bounded tail)"
        while [[ $(cmd_count "$iter_log") -lt 7 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 2 "tool done calls=" "$deadline" || exit 0
        # 7) `toolseq [[tool:history|-c]]` — `refused history: bad
        #    arg` at the arg census: NO gate, NO exec, NO rows.
        printf 'toolseq [[tool:history|-c]]\n' >&8;  log "[inject] sent: toolseq history|-c (typed refusal)"
        while [[ $(cmd_count "$iter_log") -lt 8 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 3 "tool done calls=" "$deadline" || exit 0
        # 8) `toolseq [[tool:histry]]` — the dist-1 snap repairs to
        #    `history`, then the same ungated exec stages the ring.
        printf 'toolseq [[tool:histry]]\n' >&8;  log "[inject] sent: toolseq histry (snap repair)"
        while [[ $(cmd_count "$iter_log") -lt 9 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 4 "tool done calls=" "$deadline" || exit 0
        # 9) honest close — release the epoch, park (not shutdown).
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

    a_ok=0; r_ok=0; b_ok=0; v_ok=0; g_ok=0; c_ok=0; p_ok=0; x_ok=0; t_ok=0; s_ok=0; g23_ok=0; o_ok=0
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
    scan_nth_chain "G23" "$i" "$scan_log" "${CHAIN_G23[@]}" && g23_ok=1 || true
    o_ok=0
    for pair in "${ORDER_PAIRS[@]}"; do
        scan_order_pair "$i" "$scan_log" "$pair" || o_ok=1
    done
    if [[ "$o_ok" -eq 0 ]]; then
        echo "iter${i}_order_pairs=all_honored" >> "$cmd_side"
    else
        echo "iter${i}_order_pairs=broken" >> "$cmd_side"
    fi

    # The G.23 cross-checks — the verdict text between a leg's EMIT
    # marker and its next TOOL_SPLICED is the splice's own bytes:
    # the staged `<e> <line>` ring rows, every typed
    # `refused <reason>`, the `repaired:` disclosures, and the
    # census admissions (a gated `confirm-required` with NO
    # `verb not allowed` — the census admitted the read verb).
    xc() { # <emit-substr> <nth> <want> — find <want> inside the
        # window from the nth EMIT match to the next TOOL_SPLICED.
        awk -v emit="$1" -v nth="$2" -v want="$3" '
            index($0, emit) {seen++; if (seen==nth) {cap=1; if (match($0, /^\[[A-Z]+\]/)) dom=substr($0, 1, RLENGTH); else badwin=1}}
            cap && index($0, dom " TOOL_SPLICED") {cap=0}
            cap && index($0, want) {found=1}
            END {exit !(found && !badwin)}
        ' "$scan_log"
    }
    # xn <emit-substr> <nth> <want> — <want> must be ABSENT inside
    # the window (the refused/bound leg never reaches the exec).
    xn() {
        awk -v emit="$1" -v nth="$2" -v want="$3" '
            index($0, emit) {seen++; if (seen==nth) {cap=1; if (match($0, /^\[[A-Z]+\]/)) dom=substr($0, 1, RLENGTH); else badwin=1}}
            cap && index($0, dom " TOOL_SPLICED") {cap=0}
            cap && index($0, want) {found=1}
            END {exit !(seen>=nth && !found && !badwin)}
        ' "$scan_log"
    }
    xc_ok=0; xc_fails=()
    # ── the ask repair legs (NoConfirm — never a keystroke) ──
    # t36/t37/t38 unchanged (fold/snap/gate-order probes).
    xc "t36 TOOL_EMIT" 1 "repaired: LS→ls" || xc_fails+=("t36-fold-disclosure")
    xc "t37 TOOL_EMIT" 1 "repaired: memseach→memsearch" || xc_fails+=("t37-snap-disclosure")
    xc "t38 TOOL_EMIT" 1 "repaired: rum→run" || xc_fails+=("t38-snap-disclosure")
    # t39/t40 unchanged — no repair, no call.
    xn "t39 TOOL_EMIT" 1 "repaired:" || xc_fails+=("t39-repaired-anyway")
    xn "t40 TOOL_EMIT" 1 "repaired:" || xc_fails+=("t40-repaired-anyway")
    # ── the ask script legs' census kept verbatim (t49..t56) ──
    xc "t49 TOOL_EMIT" 1 'call="script|ls tmp:"' || xc_fails+=("t49-script-call")
    xc "t49 TOOL_EMIT" 1 "refused confirm-required" || xc_fails+=("t49-confirm-required")
    xc "t51 TOOL_EMIT" 1 "refused script: nested-tool" || xc_fails+=("t51-nested-tool")
    xc "t52 TOOL_EMIT" 1 "refused script: interactive" || xc_fails+=("t52-interactive")
    xc "t53 TOOL_EMIT" 1 "refused script: lines" || xc_fails+=("t53-lines-bound")
    xc "t54 TOOL_EMIT" 1 "repaired: scropt→script" || xc_fails+=("t54-snap-disclosure")
    xc "t56 TOOL_EMIT" 1 "refused confirm-required" || xc_fails+=("t56-confirm-required")
    # ── the ask history legs (NoConfirm — never a keystroke) ──
    # t57: bare `history` → the console-less exec_history arm →
    # `refused confirm-required` (NoConfirm owns no console door).
    xc "t57 TOOL_EMIT" 1 'call="history"' || xc_fails+=("t57-history-call")
    xc "t57 TOOL_EMIT" 1 "refused confirm-required" || xc_fails+=("t57-confirm-required")
    xn "t57 TOOL_EMIT" 1 "TOOL_CONFIRM proposed=" || xc_fails+=("t57-proposed-anyway")
    # t58: `history|2` → exec_history(Some(2)) → the same verdict.
    xc "t58 TOOL_EMIT" 1 'call="history|2"' || xc_fails+=("t58-history-tail-call")
    xc "t58 TOOL_EMIT" 1 "refused confirm-required" || xc_fails+=("t58-confirm-required")
    # t59: `history|-c` → `refused history: bad arg` typed at the
    # ARG census — no gate marker anywhere in the window.
    xc "t59 TOOL_EMIT" 1 'call="history|-c"' || xc_fails+=("t59-history-clear-call")
    xc "t59 TOOL_EMIT" 1 "refused history: bad arg" || xc_fails+=("t59-bad-arg")
    xn "t59 TOOL_EMIT" 1 "TOOL_CONFIRM proposed=" || xc_fails+=("t59-proposed-anyway")
    xn "t59 TOOL_EMIT" 1 "TOOL_EXEC" || xc_fails+=("t59-exec-anyway")
    # t60: `histry`→`history` — the disclosure names the rewrite,
    # then the console-less verdict (repair mints zero authority).
    xc "t60 TOOL_EMIT" 1 "repaired: histry→history" || xc_fails+=("t60-snap-disclosure")
    xc "t60 TOOL_EMIT" 1 'call="history"' || xc_fails+=("t60-history-call")
    xc "t60 TOOL_EMIT" 1 "refused confirm-required" || xc_fails+=("t60-confirm-required")
    # t61: `histroy` — the honest dist-2 bound: NO repair
    # disclosure, NO TOOL_REPAIR mark, NO call row.
    xn "t61 TOOL_EMIT" 1 "repaired:" || xc_fails+=("t61-repaired-anyway")
    xn "t61 TOOL_EMIT" 1 "TOOL_REPAIR" || xc_fails+=("t61-repair-mark")
    xn "t61 TOOL_EMIT" 1 "TOOL_CALL" || xc_fails+=("t61-call-anyway")
    # ── the shell's history legs — the ring feed + the read arm ──
    # bare `history`: UNGATED — TOOL_CALL, TOOL_EXEC, the staged
    # rows carry `echo A1`/`A2`/`A3` in order + `history_rows=`,
    # and NO TOOL_CONFIRM anywhere in the window.
    xc 'seq="[[tool:history]]"' 1 "TOOL_EXEC bytes=" || xc_fails+=("shell-hist-exec")
    xc 'seq="[[tool:history]]"' 1 "history_rows=" || xc_fails+=("shell-hist-census")
    xc 'seq="[[tool:history]]"' 1 "echo A1" || xc_fails+=("shell-hist-a1")
    xc 'seq="[[tool:history]]"' 1 "echo A3" || xc_fails+=("shell-hist-a3")
    xn 'seq="[[tool:history]]"' 1 "TOOL_CONFIRM" || xc_fails+=("shell-hist-proposed-anyway")
    xn 'seq="[[tool:history]]"' 1 "refused" || xc_fails+=("shell-hist-refused-anyway")
    # `history|2`: the LAST two entries — the toolseq lines, never
    # an echo row.
    xc 'seq="[[tool:history|2]]"' 1 "TOOL_EXEC bytes=" || xc_fails+=("shell-tail-exec")
    xc 'seq="[[tool:history|2]]"' 1 "toolseq [[tool:history]]" || xc_fails+=("shell-tail-lastrow")
    xn 'seq="[[tool:history|2]]"' 1 "echo A1" || xc_fails+=("shell-tail-echo-anyway")
    xn 'seq="[[tool:history|2]]"' 1 "TOOL_CONFIRM" || xc_fails+=("shell-tail-proposed-anyway")
    # `history|-c`: `refused history: bad arg` typed at the arg
    # census — NO gate proposal, NO exec, NO rows census.
    xc 'seq="[[tool:history|-c]]"' 1 "refused history: bad arg" || xc_fails+=("shell-clear-refused")
    xn 'seq="[[tool:history|-c]]"' 1 "TOOL_CONFIRM proposed=" || xc_fails+=("shell-clear-proposed-anyway")
    xn 'seq="[[tool:history|-c]]"' 1 "TOOL_EXEC" || xc_fails+=("shell-clear-exec-anyway")
    xn 'seq="[[tool:history|-c]]"' 1 "history_rows=" || xc_fails+=("shell-clear-rows-anyway")
    # `histry`: the dist-1 snap discloses `repaired: histry→history`
    # then the same ungated exec stages the ring.
    xc 'seq="[[tool:histry]]"' 1 "repaired: histry→history" || xc_fails+=("shell-snap-disclosure")
    xc 'seq="[[tool:histry]]"' 1 "TOOL_EXEC bytes=" || xc_fails+=("shell-snap-exec")
    xc 'seq="[[tool:histry]]"' 1 "history_rows=" || xc_fails+=("shell-snap-census")
    [[ "${#xc_fails[@]}" -eq 0 ]] && xc_ok=1
    echo "iter${i}_g23_crosscheck=$([[ "$xc_ok" -eq 1 ]] && echo matched || echo "missed:${xc_fails[*]}")" >> "$cmd_side"
    [[ "$xc_ok" -eq 1 ]] || o_ok=1

    # Fail-pattern scan — absence matters as much as presence.
    # `[ASSIST] FAIL reason=` is the in-domain legs' own fatal print;
    # XSCR_*_REFUSED / resume-refused and the TOOL_REFUSED <reason>
    # legs are the lane's DESIRED typed refusals, never failures.
    for failpat in "[ASSIST] FAIL" "[SHELL] FAIL" "[ASK] FAIL" "PANIC" "panic" "unhandled" "MISMATCH" "ddenv-not-claims-free" "reason=assistant-absent" "reason=prompt-refused" "reason=pull-stale" "reason=hello-refused" "WGT_FAIL" "WGT_REFUSED" "door dead" "pool-exhausted" "not-a-domain-spawn" "spawn denied" "verb not allowed"; do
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

    # Corroboration detail: the wire bytes the recall produced.
    for detail in "[ASK] sid=" "[ASK] t1 emitted=" "[ASK] t48 emitted=" "[ASK] t56 emitted=" "[ASK] t57 emitted=" "[ASK] t58 emitted=" "[ASK] t59 emitted=" "[ASK] t60 emitted=" "[ASK] t61 emitted=" "[ASK] TOOL_CALL call=\"history" "[ASK] TOOL_REFUSED confirm-required" "[ASK] TOOL_REFUSED history: bad arg" "[ASK] TOOL_REPAIR histry->history" "[ASK] save bytes=" "[ASK] emitted=" "[SHELL] TOOL_EMIT scripted seq=" "[SHELL] TOOL_CALL call=\"history" "[SHELL] TOOL_EXEC bytes=" "[SHELL] TOOL_REPAIR histry->history" "[SHELL] TOOL_REFUSED history: bad arg" "[SHELL] history_rows=" "[SHELL] TOOL_SPLICED sid=" "[SHELL] tool done calls=" "XSCR_RESUME none" "XSCR_SAVE sid=" "[TMPFS] serving door=97"; do
        line="$(grep -anF "$detail" "$scan_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done
    # Count-pinned evidence: the tool-convention marker census — how
    # many parsed calls ran, how many refusals, the gate verdicts,
    # the splice count, and the G.23 recall census (call shapes per
    # direction, the rows census, the typed bad-arg refusals, the
    # snap count).
    echo "iter${i}_ask_tool_call_count=$(grep -acF '[ASK] TOOL_CALL call=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_ask_tool_exec_count=$(grep -acF '[ASK] TOOL_EXEC bytes=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_ask_tool_refused_code_count=$(grep -acF '[ASK] TOOL_REFUSED code=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_ask_tool_spliced_count=$(grep -acF '[ASK] TOOL_SPLICED sid=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_tool_call_count=$(grep -acF '[SHELL] TOOL_CALL call=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_tool_exec_count=$(grep -acF '[SHELL] TOOL_EXEC bytes=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_tool_spliced_count=$(grep -acF '[SHELL] TOOL_SPLICED sid=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_tool_done_count=$(grep -acF '[SHELL] tool done calls=' "$scan_log" || true)" >> "$cmd_side"
    # The gate census — still pinned: proposals seen, verdicts
    # reached, each typed refusal class. G.23 adds ZERO proposals —
    # the read verb never gates.
    echo "iter${i}_g23_confirm_shown=$(grep -acF 'TOOL_CONFIRM proposed=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g23_confirm_approve=$(grep -acF 'TOOL_CONFIRM verdict=approve' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g23_confirm_deny=$(grep -acF 'TOOL_CONFIRM verdict=deny' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g23_confirm_nopath=$(grep -acF 'TOOL_CONFIRM verdict=no-path' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g23_refused_required=$(grep -acF 'TOOL_REFUSED confirm-required' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g23_refused_denied=$(grep -acF 'TOOL_REFUSED confirm-denied' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g23_refused_bound=$(grep -acF 'TOOL_REFUSED run-bound' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g23_refused_unsupported=$(grep -acF 'TOOL_REFUSED tool-unsupported' "$scan_log" || true)" >> "$cmd_side"
    # The recall census — the lane's own marker classes: parsed
    # history calls per direction and per arg shape, the staged
    # rows census rows, the typed bad-arg refusals, the snap count.
    echo "iter${i}_g23_ask_history_calls=$(grep -acF '[ASK] TOOL_CALL call="history' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g23_shell_history_calls=$(grep -acF '[SHELL] TOOL_CALL call="history' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g23_history_bare_calls=$(grep -acF 'call="history"' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g23_history_tail_calls=$(grep -acF 'call="history|2"' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g23_history_clear_calls=$(grep -acF 'call="history|-c"' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g23_history_rows=$(grep -acF 'history_rows=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g23_refused_bad_arg=$(grep -acF 'TOOL_REFUSED history: bad arg' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g23_repair_snap=$(grep -acF 'repaired: histry→history' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g23_repair_mark=$(grep -acF 'TOOL_REPAIR histry->history' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g23_echo_feed=$(grep -acF '[SHELL] cmd=echo' "$scan_log" || true)" >> "$cmd_side"
    # The repair census — the ladder's own marker classes still
    # pinned under the new member.
    echo "iter${i}_g23_repair_marks=$(grep -acF 'TOOL_REPAIR ' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g23_repair_fold=$(grep -acF 'repaired: LS→ls' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g23_repair_snapall=$(grep -acF 'repaired: memseach→memsearch' "$scan_log" || true)" >> "$cmd_side"
    # The G.22 script census rides along unchanged — its legs still
    # run (the set grows, never shrinks).
    echo "iter${i}_g23_ask_script_calls=$(grep -acF '[ASK] TOOL_CALL call="script|' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g23_refused_script_lines=$(grep -acF 'refused script: lines' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g23_ask_t61_count=$(grep -acF '[ASK] t61 emitted=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_ask_exit_count=$(grep -acF '[ASK] exit' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_ask_save_count=$(grep -acF '[ASK] save bytes=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_xscr_resume_none_count=$(grep -acF 'XSCR_RESUME none' "$scan_log" || true)" >> "$cmd_side"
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
        if [[ "$a_ok" -eq 1 && "$r_ok" -eq 1 && "$b_ok" -eq 1 && "$v_ok" -eq 1 && "$g_ok" -eq 1 && "$c_ok" -eq 1 && "$p_ok" -eq 1 && "$x_ok" -eq 1 && "$t_ok" -eq 1 && "$s_ok" -eq 1 && "$g23_ok" -eq 1 && "$o_ok" -eq 0 ]]; then
            echo "iter${i}_marker_chains=all_present_in_order"
        else
            echo "iter${i}_marker_chains=BROKEN"
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status chains=$([[ $a_ok -eq 1 ]] && echo -n A || echo -n 'A!')$([[ $r_ok -eq 1 ]] && echo -n R || echo -n 'R!')$([[ $b_ok -eq 1 ]] && echo -n B || echo -n 'B!')$([[ $v_ok -eq 1 ]] && echo -n V || echo -n 'V!')$([[ $g_ok -eq 1 ]] && echo -n G || echo -n 'G!')$([[ $c_ok -eq 1 ]] && echo -n C || echo -n 'C!')$([[ $p_ok -eq 1 ]] && echo -n P || echo -n 'P!')$([[ $x_ok -eq 1 ]] && echo -n X || echo -n 'X!')$([[ $t_ok -eq 1 ]] && echo -n T || echo -n 'T!')$([[ $s_ok -eq 1 ]] && echo -n S || echo -n 'S!')$([[ $g23_ok -eq 1 ]] && echo -n G23 || echo -n 'G23!')$([[ $o_ok -eq 0 ]] && echo -n O || echo -n 'O!') log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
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
