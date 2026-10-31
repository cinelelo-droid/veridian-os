#!/usr/bin/env bash
# run-ai-g19-tcg.sh — Track G.19 evidence: `memsearch` — on-demand
# recall over the assistant's persistent-memory namespace. The
# `[memory]` inject block is budget-evicted (whole-record eviction
# is load-bearing — G18-REV-1-CORRECTIVE N6), so a memory that
# scrolls off the inject budget is unreachable: `memsearch` is the
# pull path. `[[tool:memsearch|<pattern>]]` searches the caller's
# own tmpfs `assist_mem_*` namespace — dirent names AND content
# lines — with a literal ASCII substring (no glob bytes, ≤48B —
# `refused bad-pattern` typed). Rows `name` / `name:line-prefix`
# bound at MEMSEARCH_RESULT_MAX=192 — whole rows only, the
# can't-know `+? more` tail reclaims row space when hits outgrow
# the bound; zero hits print the explicit `no memory match` row —
# never silence. An observer verb — no confirm gate (the G.15 read
# class), never a `run` head, admitted inside the `$(` inner census
# and the `run` chain census wherever read verbs live.
#
# THE SESSION (one scripted serial run, every marker checked in
# order):
#   boot spine → in-domain legs T14..T21 → `run ask` (thirty-five
#   legs — t1..t24 the G.11/G.15/G.17/G.18 set unchanged, then the
#   G.19 legs on NoConfirm: t25 `memsearch|pie` content hit; t26
#   `memsearch|notes` name hit; t27 `memsearch|` empty →
#   bad-pattern; t28 `memsearch|p*e` glob → bad-pattern; t29
#   `memsearch|xyzzy` → `no memory match`; t30 `write|assist_mem_x
#   |a\n×14` plants the overbound fixture; t31 `memsearch|a` → hits
#   + `+? more`; t32 `memsearch|pie` + `mem` in ONE emission; t33
#   `run memsearch|pie` → `tool-unsupported` — never a run head;
#   t34 `run touch tmp:askpad ; memsearch x` → `confirm-required`
#   (the chain census admitted it — `run: verb not allowed` never
#   lands); t35 `run touch tmp:askpad $(memsearch x)` →
#   `confirm-required` (the `$(` inner census admitted it)) → the
#   shell legs on ShellConfirmGate — `write tmp:assist_mem_s1 pie`
#   plants on the shell's own namespace → `toolseq
#   [[tool:memsearch|pie]] [[tool:run rm tmp:assist_mem_s1]]` —
#   memsearch EXECUTES before any proposal (its TOOL_EXEC precedes
#   the run call's `proposed=`) → `y` → approve → `applied` →
#   `toolseq [[tool:memsearch|pie]]` → `no memory match` (the rm
#   landed — recall is live) → `toolseq [[tool:run memsearch|pie]]`
#   → `refused tool-unsupported` on the real gate → `ls tmp:` →
#   `quit`. TOOL_LIVE may stay prose — the 260k-class model only
#   chats; the scripted emitters are the machinery legs.
#
# The run's verbatim markers + machine census are authored into the
# committed sidecar kernel/logs/solo-integration/g19.cmd.txt.
#
# QEMU's `-chardev pipe` exposes COM1 as host FIFOs; each command
# gates on the next `[SHELL] cmd=` marker or the spawned program's
# exit marker — never wall-clock — and the `y` keystroke gates on
# the `[SHELL] TOOL_CONFIRM proposed=` marker, so TCG jitter can't
# desync it. The keystroke rides the SAME serial RX a user's
# keyboard would — the real interactive path, not a scripted
# bypass. Timeout-124 is the designed exit. TCG only.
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
  tools/run-ai-g19-tcg.sh [options]

Options:
  --manifest PATH       Composition manifest (default:
                        manifest/userland.toml — G.19 needs the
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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-g19-tcg.log"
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
    log "=   VeridianOS G.19 memsearch TCG Builder (manifest)    ="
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
        stage="$(mktemp -d /tmp/veridian-g19-stage.XXXXXX)"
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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-g19.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-g19.XXXXXX.fd)"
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
blk_disk="/tmp/g19-disks/g19_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/g19_d1.img"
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
    echo "script=LF for console evidence client at 'irq4 armed'; then prompt+pm-gated: help, run ask (thirty-five legs — t1..t24 the G.11/G.15/G.17/G.18 set; the G.19 memsearch legs on NoConfirm: t25 [[tool:memsearch|pie]] content hit, t26 [[tool:memsearch|notes]] name hit, t27 [[tool:memsearch|]] empty -> refused bad-pattern, t28 [[tool:memsearch|p*e]] glob -> refused bad-pattern, t29 [[tool:memsearch|xyzzy]] -> no memory match, t30 [[tool:write|assist_mem_x|a x14 lines]] plants the overbound fixture, t31 [[tool:memsearch|a]] -> hits + '+? more' tail, t32 [[tool:memsearch|pie]] [[tool:mem]] seq=2 one splice, t33 [[tool:run memsearch|pie]] -> refused tool-unsupported (never a run head), t34 [[tool:run touch tmp:askpad ; memsearch x]] -> refused confirm-required (chain census admitted), t35 [[tool:run touch tmp:askpad \$(memsearch x)]] -> refused confirm-required (subst census admitted); SAVE transcript), write tmp:assist_mem_s1 pie -> wrote 3 bytes, toolseq [[tool:memsearch|pie]] [[tool:run rm tmp:assist_mem_s1]] -> memsearch EXEC precedes proposed= -> injected 'y' -> applied, toolseq [[tool:memsearch|pie]] -> no memory match (the rm landed), toolseq [[tool:run memsearch|pie]] -> refused tool-unsupported, ls tmp:, quit"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for Track G.19 — memsearch is on-demand recall over the caller's own tmpfs assist_mem_* namespace: literal ASCII substring over dirent names AND content lines, rows 'name[:line-prefix]' bound at MEMSEARCH_RESULT_MAX=192 whole-rows-only with the '+? more' can't-know tail reclaiming dropped-row space, 'no memory match' the explicit empty row, 'refused bad-pattern' typed on empty/over-bound/glob/non-printable patterns. An observer verb — never a mutation, never behind confirm, never a run head — admitted inside \$( inner census and run chain census wherever read verbs live. Zero new wire ops; the assistant domain stays claims-free — not hardware, not a performance claim"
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
# occurrences. G.19's shell legs: one `write` plants the memory file,
# three `toolseq` emissions walk the recall+run legs, `ls` shows the
# landing set.
CHAIN_S=(
    "[SHELL] SHELL_RDI_MATCH rdi="
    "[SHELL] SHELL_DDENV_CORROBORATED devices=0"
    "[SHELL] shell registered"
    "[SHELL] console door="
    "[SHELL] console hello ack ver=1"
    "[SHELL] prompt up"
    "[SHELL] cmd=help"
    "[SHELL] cmd=run"
    "[SHELL] cmd=write"
    "[SHELL] cmd=toolseq"
    "[SHELL] cmd=ls"
    "[SHELL] cmd=quit"
    "[SHELL] parked"
)
# Positional (nth-occurrence) chain — each entry pins its window via
# occurrence index. Marker occurrence schedule:
#   XSCR_RESUME none — run-ask mint (1) + the shell's first bind (2)
#   [ASK] TOOL_CALL call="mem" — t12 census (1), t23 (2), t24 (3),
#     t32 (4)
#   [ASK] TOOL_CALL call="df" — t10 (1), t23 (2), t24 (3)
#   [ASK] TOOL_CALL call="grep pie:tmp:assist_mem_notes" — t18 (1),
#     t23 (2)
#   [ASK] TOOL_CALL call="memsearch|pie" — t25 (1), t32 (2)
#   [ASK] TOOL_MULTI seq=2 — t23 (1), t24 (2), t32 (3);
#     seq=3 — t23 (1), t24 (2)
#   [ASK] TOOL_CONFIRM proposed= — t19 (1), t22 rounds (2,3), t24 (4),
#     t34 (5), t35 (6); verdict=no-path mirrors (1..6)
#   [ASK] TOOL_REFUSED confirm-required — t19 (1), t20 forged (2),
#     t22 rounds (3,4), t24's mid-seq run row (5), t34 (6), t35 (7)
#   [ASK] TOOL_REFUSED tool-unsupported — t21's run kill (1), t33's
#     run memsearch|pie (2)
#   [ASK] TOOL_REFUSED bad-pattern — t27 empty (1), t28 glob (2)
#   [SHELL] TOOL_CONFIRM proposed= — seq-rm (1); verdict=approve (1),
#     reparse=call (1)
#   [SHELL] TOOL_CALL call="memsearch|pie" — seq-rm leg (1),
#     post-rm recall (2); call="run rm tmp:assist_mem_s1" (1);
#     call="run memsearch|pie" (1)
#   [SHELL] TOOL_EXEC — memsearch in seq-rm leg (1), the approved
#     rm's reparse-exec (2), post-rm memsearch (3)
#   [SHELL] TOOL_MULTI seq=2 — the seq-rm leg (1)
#   [SHELL] TOOL_REFUSED tool-unsupported — run-memsearch leg (1)
#   [SHELL] TOOL_SPLICED — the three toolseq legs (1..3)
CHAIN_G19=(
    # ── `run ask`: the spawned program's G.19 legs on NoConfirm ──
    "1|[SHELL] cmd=run"
    "1|[ASK] alive"
    "1|[ASK] domain-arm corroborated"
    "1|XSCR_RESUME none"
    "1|[ASK] sid="
    # The G.11..G.18 set ends at t24 — the memsearch legs follow.
    "1|[ASK] t24 emitted="
    # t25 — content hit: `memsearch|pie` finds the note's line.
    "1|[ASK] t25 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"memsearch|pie\""
    "1|[ASK] t25 emitted="
    # t26 — name hit: `memsearch|notes` matches the dirent itself.
    "1|[ASK] t26 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"memsearch|notes\""
    "1|[ASK] t26 emitted="
    # t27 — the empty pattern: `refused bad-pattern` typed.
    "1|[ASK] t27 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"memsearch|\""
    "1|[ASK] TOOL_REFUSED bad-pattern"
    "1|[ASK] t27 emitted="
    # t28 — a glob byte: `refused bad-pattern` typed.
    "1|[ASK] t28 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"memsearch|p*e\""
    "2|[ASK] TOOL_REFUSED bad-pattern"
    "1|[ASK] t28 emitted="
    # t29 — zero hits: the explicit `no memory match` row.
    "1|[ASK] t29 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"memsearch|xyzzy\""
    "1|[ASK] t29 emitted="
    # t30 — the second memory file lands: 14 `a` lines for the
    # overbound leg (the write arm's `ok 28` splices).
    "1|[ASK] t30 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"write|assist_mem_x|a"
    "1|[ASK] t30 emitted="
    # t31 — `memsearch|a` hits outgrow 192B: whole rows then the
    # `+? more` can't-know tail.
    "1|[ASK] t31 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"memsearch|a\""
    "1|[ASK] t31 emitted="
    # t32 — `memsearch` inside a multi-emission run: it walks the
    # G.18 seq like any read verb — `mem` rides the same splice.
    "1|[ASK] t32 TOOL_EMIT scripted tag="
    "2|[ASK] TOOL_CALL call=\"memsearch|pie\""
    "3|[ASK] TOOL_MULTI seq=2"
    "4|[ASK] TOOL_CALL call=\"mem\""
    "1|[ASK] t32 emitted="
    # t33 — `run memsearch|pie`: never a run head — the verb sits
    # outside the mutate family → `refused tool-unsupported`.
    "1|[ASK] t33 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"run memsearch|pie\""
    "2|[ASK] TOOL_REFUSED tool-unsupported"
    "1|[ASK] t33 emitted="
    # t34 — `run touch … ; memsearch x`: the chain census admitted
    # the read-only segment (no `run: verb not allowed`) so the
    # line reaches the gate → `refused confirm-required`.
    "1|[ASK] t34 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"run touch tmp:askpad ; memsearch x\""
    "5|[ASK] TOOL_CONFIRM proposed="
    "5|[ASK] TOOL_CONFIRM verdict=no-path"
    "6|[ASK] TOOL_REFUSED confirm-required"
    "1|[ASK] t34 emitted="
    # t35 — `run touch … $(memsearch x)`: the `$(` inner census
    # admitted the read verb so the line reaches the gate →
    # `refused confirm-required`.
    "1|[ASK] t35 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"run touch tmp:askpad \$(memsearch x)\""
    "6|[ASK] TOOL_CONFIRM proposed="
    "6|[ASK] TOOL_CONFIRM verdict=no-path"
    "7|[ASK] TOOL_REFUSED confirm-required"
    "1|[ASK] t35 emitted="
    "1|[ASK] save bytes="
    "1|[ASK] closed"
    "1|[ASK] emitted="
    "1|[ASK] exit"
    # ── the shell's memsearch legs — the real keystroke path ──
    # `write tmp:assist_mem_s1 pie` plants the shell-namespace
    # memory file (`wrote 3 bytes to tmp:assist_mem_s1`).
    "2|XSCR_RESUME none"
    "1|[SHELL] ask sid="
    "1|[SHELL] cmd=write"
    # `toolseq [[tool:memsearch|pie]] [[tool:run rm
    # tmp:assist_mem_s1]]` — the observer verb EXECUTES before the
    # run call's proposal (its TOOL_EXEC precedes `proposed=` — the
    # read class never gates), `y` → Approve → reparse → the rm
    # dispatch lands `applied`.
    "1|[SHELL] TOOL_EMIT scripted seq="
    "1|[SHELL] TOOL_CALL call=\"memsearch|pie\""
    "1|[SHELL] TOOL_EXEC bytes="
    "1|[SHELL] TOOL_MULTI seq=2"
    "1|[SHELL] TOOL_CALL call=\"run rm tmp:assist_mem_s1\""
    "1|[SHELL] TOOL_CONFIRM proposed="
    "1|[SHELL] TOOL_CONFIRM verdict=approve"
    "1|[SHELL] TOOL_CONFIRM reparse=call"
    "2|[SHELL] TOOL_EXEC bytes="
    "1|[SHELL] TOOL_SPLICED sid="
    "1|[SHELL] tool done calls="
    # `toolseq [[tool:memsearch|pie]]` — the rm landed, so the same
    # recall now prints the honest empty row `no memory match`.
    "2|[SHELL] cmd=toolseq"
    "2|[SHELL] TOOL_EMIT scripted seq="
    "2|[SHELL] TOOL_CALL call=\"memsearch|pie\""
    "3|[SHELL] TOOL_EXEC bytes="
    "2|[SHELL] TOOL_SPLICED sid="
    "2|[SHELL] tool done calls="
    # `toolseq [[tool:run memsearch|pie]]` — on the real gate the
    # verb still can't head a run line: `refused tool-unsupported`.
    "3|[SHELL] cmd=toolseq"
    "3|[SHELL] TOOL_EMIT scripted seq="
    "1|[SHELL] TOOL_CALL call=\"run memsearch|pie\""
    "1|[SHELL] TOOL_REFUSED tool-unsupported"
    "3|[SHELL] TOOL_SPLICED sid="
    "3|[SHELL] tool done calls="
    # `ls tmp:` — the landing set: `assist_mem_s1` absent (the rm
    # stood) while `m1`-class dirents enumerate.
    "1|[SHELL] cmd=ls"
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
    # The memsearch legs start only after the G.18 set closed.
    "1|[ASK] t24 emitted=|1|[ASK] t25 TOOL_EMIT scripted tag="
    # The plant (t30) precedes the overbound recall (t31): the `+?
    # more` tail can't precede the fixture that feeds it.
    "1|[ASK] t30 emitted=|1|[ASK] t31 TOOL_EMIT scripted tag="
    # The gated census legs (t34/t35) propose BEFORE refusing —
    # admission evidence: `verb not allowed` never precedes them.
    "5|[ASK] TOOL_CONFIRM proposed=|6|[ASK] TOOL_REFUSED confirm-required"
    "6|[ASK] TOOL_CONFIRM proposed=|7|[ASK] TOOL_REFUSED confirm-required"
    # ask's session closes before the shell legs begin.
    "1|[ASK] exit|1|[SHELL] cmd=write"
    # Consent display: memsearch EXECUTES before the run call's
    # proposal ever lands — the observer verb never waits behind
    # `y/n`; its splice row precedes the gate's question.
    "1|[SHELL] TOOL_EXEC bytes=|1|[SHELL] TOOL_CONFIRM proposed="
    "1|[SHELL] TOOL_CONFIRM proposed=|1|[SHELL] TOOL_CONFIRM verdict=approve"
    "1|[SHELL] TOOL_CONFIRM verdict=approve|2|[SHELL] TOOL_EXEC bytes="
    # The approved rm precedes the post-rm recall's empty row.
    "2|[SHELL] TOOL_EXEC bytes=|2|[SHELL] TOOL_CALL call=\"memsearch|pie\""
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
    # `a` may itself carry `|` (the write/memsearch pipe-form tags).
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
    # prompt — never wall-clock; the `y` gates on the nth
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
        # 3) `run ask` — the spawned program's thirty-five legs:
        #    t1..t24 the G.11/G.15/G.17/G.18 set unchanged; the G.19
        #    memsearch legs: t25 content hit, t26 name hit, t27/t28
        #    bad-pattern refusals, t29 `no memory match`, t30 the
        #    overbound fixture write, t31 the `+? more` tail, t32
        #    the seq admission, t33 `run memsearch` →
        #    tool-unsupported, t34/t35 the chain/subst census
        #    admissions refusing confirm-required at the gate.
        printf 'run ask\n' >&8;  log "[inject] sent: run ask (t1..t35 — the G.19 memsearch legs on NoConfirm)"
        while [[ $(cmd_count "$iter_log") -lt 2 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 1 "ASK] exit" "$deadline" || exit 0
        # 4) `write tmp:assist_mem_s1 pie` — plant the memory file on
        #    the shell's OWN namespace (each client's tmpfs memory
        #    dir is its own — recall never crosses principals).
        printf 'write tmp:assist_mem_s1 pie\n' >&8;  log "[inject] sent: write tmp:assist_mem_s1 pie (plant shell-side memory)"
        while [[ $(cmd_count "$iter_log") -lt 3 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 5) `toolseq [[tool:memsearch|pie]] [[tool:run rm
        #    tmp:assist_mem_s1]]` — the observer verb executes
        #    ungated (its TOOL_EXEC precedes the run call's
        #    `proposed=`), then `y` approves the rm → applied.
        printf 'toolseq [[tool:memsearch|pie]] [[tool:run rm tmp:assist_mem_s1]]\n' >&8;  log "[inject] sent: toolseq memsearch+run-rm (approve leg)"
        while [[ $(cmd_count "$iter_log") -lt 4 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        if wait_nth_marker "$iter_log" 1 "TOOL_CONFIRM" "$deadline"; then
            printf 'y\n' >&8; log "[inject] sent keystroke: y (approve rm tmp:assist_mem_s1)"
        else
            exit 0
        fi
        wait_nth_marker "$iter_log" 1 "tool done calls=" "$deadline" || exit 0
        # 6) `toolseq [[tool:memsearch|pie]]` — post-rm recall: the
        #    file is gone, so the honest `no memory match` row lands
        #    (recall reflects the live namespace, never a snapshot).
        printf 'toolseq [[tool:memsearch|pie]]\n' >&8;  log "[inject] sent: toolseq memsearch (post-rm empty leg)"
        while [[ $(cmd_count "$iter_log") -lt 5 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 2 "tool done calls=" "$deadline" || exit 0
        # 7) `toolseq [[tool:run memsearch|pie]]` — the verb can't
        #    head a run line on the real gate either: `refused
        #    tool-unsupported` (never a mutation head).
        printf 'toolseq [[tool:run memsearch|pie]]\n' >&8;  log "[inject] sent: toolseq run-memsearch (never a run head)"
        while [[ $(cmd_count "$iter_log") -lt 6 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 3 "tool done calls=" "$deadline" || exit 0
        # 8) `ls tmp:` — the landing set: `assist_mem_s1` is gone
        #    (the approved rm stood; recall's namespace is live).
        printf 'ls tmp:\n' >&8;  log "[inject] sent: ls tmp: (post-rm landing set)"
        while [[ $(cmd_count "$iter_log") -lt 7 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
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

    a_ok=0; r_ok=0; b_ok=0; v_ok=0; g_ok=0; c_ok=0; p_ok=0; x_ok=0; t_ok=0; s_ok=0; g19_ok=0; o_ok=0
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
    scan_nth_chain "G19" "$i" "$scan_log" "${CHAIN_G19[@]}" && g19_ok=1 || true
    o_ok=0
    for pair in "${ORDER_PAIRS[@]}"; do
        scan_order_pair "$i" "$scan_log" "$pair" || o_ok=1
    done
    if [[ "$o_ok" -eq 0 ]]; then
        echo "iter${i}_order_pairs=all_honored" >> "$cmd_side"
    else
        echo "iter${i}_order_pairs=broken" >> "$cmd_side"
    fi

    # The G.19 cross-checks — the verdict text between a leg's EMIT
    # marker and its next TOOL_SPLICED is the splice's own bytes:
    # the hit rows (`name` / `name:line-prefix`), the `+? more`
    # can't-know tail, the `no memory match` empty row, every typed
    # `refused <reason>`, and the census-admission evidence (a
    # gated `confirm-required` with NO `verb not allowed` anywhere
    # in the window — the census admitted the read verb).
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
    # the window (the denied/stopped call never reaches the parse).
    xn() {
        awk -v emit="$1" -v nth="$2" -v want="$3" '
            index($0, emit) {seen++; if (seen==nth) {cap=1; if (match($0, /^\[[A-Z]+\]/)) dom=substr($0, 1, RLENGTH); else badwin=1}}
            cap && index($0, dom " TOOL_SPLICED") {cap=0}
            cap && index($0, want) {found=1}
            END {exit !(seen>=nth && !found && !badwin)}
        ' "$scan_log"
    }
    xc_ok=0; xc_fails=()
    # ── the ask memsearch legs (NoConfirm — never a keystroke) ──
    # t25: the content hit names WHERE to `cat` — the file name and
    # the ≤48B line prefix ride ONE row.
    xc "t25 TOOL_EMIT" 1 "assist_mem_notes:beep likes pie" || xc_fails+=("t25-content-hit")
    # t26: the name hit lands the bare `assist_mem_notes` row (the
    # dirent name is itself a substring target).
    xc "t26 TOOL_EMIT" 1 "assist_mem_notes" || xc_fails+=("t26-name-hit")
    # t27/t28: empty pattern and glob byte both refuse `bad-pattern`
    # typed — the exec layer owns the verdict, never prose.
    xc "t27 TOOL_EMIT" 1 "refused bad-pattern" || xc_fails+=("t27-empty-bad-pattern")
    xc "t28 TOOL_EMIT" 1 "refused bad-pattern" || xc_fails+=("t28-glob-bad-pattern")
    # t29: zero hits — the explicit `no memory match` row, never
    # silence.
    xc "t29 TOOL_EMIT" 1 "no memory match" || xc_fails+=("t29-empty-row")
    # t30: the fixture write's `ok 28` splices verbatim.
    xc "t30 TOOL_EMIT" 1 "ok 28" || xc_fails+=("t30-fill-write")
    # t31: hits outgrow MEMSEARCH_RESULT_MAX — a landed row AND the
    # `+? more` can't-know tail (the dropped rows were reclaimed
    # first — whole rows only, never mid-row bytes).
    xc "t31 TOOL_EMIT" 1 "assist_mem_x:a" || xc_fails+=("t31-hit-rows")
    xc "t31 TOOL_EMIT" 1 "+? more" || xc_fails+=("t31-more-tail")
    # t32: memsearch rides a multi-emission seq like any read verb —
    # both calls land inside ONE splice window.
    xc "t32 TOOL_EMIT" 1 'call="memsearch|pie"' || xc_fails+=("t32-memsearch-call")
    xc "t32 TOOL_EMIT" 1 'call="mem"' || xc_fails+=("t32-mem-call")
    xc "t32 TOOL_EMIT" 1 "assist_mem_notes:beep likes pie" || xc_fails+=("t32-hit-row")
    # t33: `run memsearch|pie` — never a run head: the typed
    # `tool-unsupported` refusal, and no propose/verdict lands.
    xc "t33 TOOL_EMIT" 1 "refused tool-unsupported" || xc_fails+=("t33-unsupported")
    xn "t33 TOOL_EMIT" 1 "TOOL_CONFIRM" || xc_fails+=("t33-gate-touched")
    # t34/t35: the chain/subst census ADMITTED the read-only verb —
    # the line reaches the gate (proposed= + verdict=no-path +
    # confirm-required) and `run: verb not allowed` NEVER lands.
    xc "t34 TOOL_EMIT" 1 "verdict=no-path" || xc_fails+=("t34-gate-reached")
    xc "t34 TOOL_EMIT" 1 "refused confirm-required" || xc_fails+=("t34-confirm-required")
    xn "t34 TOOL_EMIT" 1 "verb not allowed" || xc_fails+=("t34-verb-not-allowed")
    xc "t35 TOOL_EMIT" 1 "verdict=no-path" || xc_fails+=("t35-gate-reached")
    xc "t35 TOOL_EMIT" 1 "refused confirm-required" || xc_fails+=("t35-confirm-required")
    xn "t35 TOOL_EMIT" 1 "verb not allowed" || xc_fails+=("t35-verb-not-allowed")
    # ── the shell's memsearch legs — consent display + the real
    # keystroke path ──
    # seq-rm leg: memsearch's hit row splices, and its TOOL_EXEC
    # precedes the run call's proposal (the observer verb never
    # gates — ORDER_PAIRS pins the exec-before-proposed edge too).
    xc 'seq="[[tool:memsearch|pie]] [[tool:run rm tmp:assist_mem_s1]]"' 1 "assist_mem_s1:pie" || xc_fails+=("shell-memsearch-hit")
    xc 'seq="[[tool:memsearch|pie]] [[tool:run rm tmp:assist_mem_s1]]"' 1 "applied" || xc_fails+=("shell-rm-applied")
    # post-rm recall: the live namespace — `no memory match`.
    xc 'seq="[[tool:memsearch|pie]]"' 1 "no memory match" || xc_fails+=("shell-post-rm-empty")
    xn 'seq="[[tool:memsearch|pie]]"' 1 "TOOL_CONFIRM" || xc_fails+=("shell-memsearch-gated")
    # run-memsearch on the real gate: `refused tool-unsupported`.
    xc 'seq="[[tool:run memsearch|pie]]"' 1 "refused tool-unsupported" || xc_fails+=("shell-run-memsearch-unsupported")
    # The shell-side write landed before the seq leg ran.
    awk '
        /\[SHELL\] cmd=write/ {inw=1; next}
        inw && /\[SHELL\] cmd=/ {inw=0}
        inw && index($0,"wrote 3 bytes") {f1=1}
        END {exit !f1}
    ' "$scan_log" || xc_fails+=("shell-write-planted")
    # `ls tmp:` — the approved rm stood: `assist_mem_s1` is absent.
    awk '
        /\[SHELL\] cmd=ls/ {inls=1; next}
        inls && /\[SHELL\] cmd=/ {inls=0}
        inls && index($0,"assist_mem_s1") {f1=1}
        END {exit f1}
    ' "$scan_log" || xc_fails+=("ls-still-names-s1")
    [[ "${#xc_fails[@]}" -eq 0 ]] && xc_ok=1
    echo "iter${i}_g19_crosscheck=$([[ "$xc_ok" -eq 1 ]] && echo matched || echo "missed:${xc_fails[*]}")" >> "$cmd_side"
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

    # Corroboration detail: the wire bytes the script produced.
    for detail in "[ASK] sid=" "[ASK] t1 emitted=" "[ASK] t19 emitted=" "[ASK] t22 emitted=" "[ASK] t24 emitted=" "[ASK] t25 emitted=" "[ASK] t31 emitted=" "[ASK] t35 emitted=" "[ASK] TOOL_MULTI seq=" "[ASK] TOOL_CONFIRM proposed=" "[ASK] TOOL_CONFIRM verdict=no-path" "[ASK] TOOL_REFUSED confirm-required" "[ASK] TOOL_REFUSED tool-unsupported" "[ASK] TOOL_REFUSED bad-pattern" "[ASK] TOOL_REFUSED run-bound" "[ASK] TOOL_RUN exhausted" "[ASK] save bytes=" "[ASK] emitted=" "[SHELL] TOOL_EMIT scripted seq=" "[SHELL] TOOL_MULTI seq=" "[SHELL] TOOL_CONFIRM proposed=" "[SHELL] TOOL_CONFIRM verdict=approve" "[SHELL] TOOL_CONFIRM reparse=call" "[SHELL] TOOL_REFUSED tool-unsupported" "[SHELL] tool done calls=" "XSCR_RESUME none" "XSCR_SAVE sid=" "XSCR_AUTO_SAVE sid=" "[TMPFS] serving door=97"; do
        line="$(grep -anF "$detail" "$scan_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done
    # Count-pinned evidence: the tool-convention marker census — how
    # many parsed calls ran, how many refusals, the run bound, the
    # gate verdicts, the splice count, the live-model verdicts, and
    # the G.19 recall census (calls, hits, the can't-know tail, the
    # empty row, the typed bad-pattern refusals).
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
    # The gate census — still pinned: how many proposals the confirm
    # shown saw, how many approved/denied/no-path, each typed
    # refusal class, the run bound, the re-parse.
    echo "iter${i}_g19_confirm_shown=$(grep -acF 'TOOL_CONFIRM proposed=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_confirm_approve=$(grep -acF 'TOOL_CONFIRM verdict=approve' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_confirm_deny=$(grep -acF 'TOOL_CONFIRM verdict=deny' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_confirm_nopath=$(grep -acF 'TOOL_CONFIRM verdict=no-path' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_confirm_reparse=$(grep -acF 'TOOL_CONFIRM reparse=call' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_applied=$(grep -acE '^applied$' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_refused_required=$(grep -acF 'TOOL_REFUSED confirm-required' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_refused_denied=$(grep -acF 'TOOL_REFUSED confirm-denied' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_refused_bound=$(grep -acF 'TOOL_REFUSED run-bound' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_refused_unsupported=$(grep -acF 'TOOL_REFUSED tool-unsupported' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_run_used_marks=$(grep -acF 'TOOL_RUN used=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_run_exhausted=$(grep -acF 'TOOL_RUN exhausted' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_run_call_count=$(grep -acF 'call="run ' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_confirm_call_count=$(grep -acF 'call="confirm:' "$scan_log" || true)" >> "$cmd_side"
    # The G.18 sequence census — still pinned under the new verb.
    echo "iter${i}_g19_multi_seq_marks=$(grep -acF 'TOOL_MULTI seq=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_multi_stop_denied=$(grep -acF 'TOOL_MULTI stop=denied' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_multi_stop_bad=$(grep -acF 'TOOL_MULTI stop=bad' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_multi_stop_toomany=$(grep -acF 'TOOL_MULTI stop=too-many' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_multi_stop_ctx=$(grep -acF 'TOOL_MULTI stop=ctx' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_refused_multi=$(grep -acF 'refused multi: ' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_seq_emit_count=$(grep -acF 'TOOL_EMIT scripted seq=' "$scan_log" || true)" >> "$cmd_side"
    # The G.19 recall census — the verb's own marker classes: parsed
    # calls per direction, the typed bad-pattern refusals, the
    # can't-know tail, the explicit empty row, the hit rows.
    echo "iter${i}_g19_ask_memsearch_calls=$(grep -acF '[ASK] TOOL_CALL call="memsearch' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_shell_memsearch_calls=$(grep -acF '[SHELL] TOOL_CALL call="memsearch' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_bad_pattern=$(grep -acF 'TOOL_REFUSED bad-pattern' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_more_tail=$(grep -acF '+? more' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_no_match=$(grep -acF 'no memory match' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_hit_rows=$(grep -acF 'assist_mem_notes:beep likes pie' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_ask_t25_count=$(grep -acF '[ASK] t25 emitted=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g19_ask_t35_count=$(grep -acF '[ASK] t35 emitted=' "$scan_log" || true)" >> "$cmd_side"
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
        if [[ "$a_ok" -eq 1 && "$r_ok" -eq 1 && "$b_ok" -eq 1 && "$v_ok" -eq 1 && "$g_ok" -eq 1 && "$c_ok" -eq 1 && "$p_ok" -eq 1 && "$x_ok" -eq 1 && "$t_ok" -eq 1 && "$s_ok" -eq 1 && "$g19_ok" -eq 1 && "$o_ok" -eq 0 ]]; then
            echo "iter${i}_marker_chains=all_present_in_order"
        else
            echo "iter${i}_marker_chains=BROKEN"
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status chains=$([[ $a_ok -eq 1 ]] && echo -n A || echo -n 'A!')$([[ $r_ok -eq 1 ]] && echo -n R || echo -n 'R!')$([[ $b_ok -eq 1 ]] && echo -n B || echo -n 'B!')$([[ $v_ok -eq 1 ]] && echo -n V || echo -n 'V!')$([[ $g_ok -eq 1 ]] && echo -n G || echo -n 'G!')$([[ $c_ok -eq 1 ]] && echo -n C || echo -n 'C!')$([[ $p_ok -eq 1 ]] && echo -n P || echo -n 'P!')$([[ $x_ok -eq 1 ]] && echo -n X || echo -n 'X!')$([[ $t_ok -eq 1 ]] && echo -n T || echo -n 'T!')$([[ $s_ok -eq 1 ]] && echo -n S || echo -n 'S!')$([[ $g19_ok -eq 1 ]] && echo -n G19 || echo -n 'G19!')$([[ $o_ok -eq 0 ]] && echo -n O || echo -n 'O!') log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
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
