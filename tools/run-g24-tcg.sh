#!/usr/bin/env bash
# run-g24-tcg.sh — Track G.24 evidence: `[[tool:vars]]` —
# the assistant gains read access to the session's OWN
# SHELL_VAR table. The shell's U19 var machinery
# (`SHELL_VAR_NAMES`/`SHELL_VAR_VALS`/`SHELL_VAR_NLENS`/
# `SHELL_VAR_VLENS`, `SHELL_VARS_MAX`=16, `u19_list`'s
# `NAME=VAL` rows — insertion order, the dense prefix) is now
# reachable through the tool-dispatch pipeline: the wire
# alphabet's twentieth verb `vars` parses `[[tool:vars]]`
# (bare — the whole live table), `[[tool:vars|N]]` (the FIRST
# N live entries, N ≤ TOOL_VARS_MAX=16 — the SHELL_VARS_MAX
# cap verbatim, derived not duplicated), and
# `[[tool:vars|NAME]]` (the single var by name — the u19 name
# alphabet verbatim) to `ToolCall::Vars`, whose exec rides the
# SAME ConfirmGate arm the observation verbs take:
# `gate.exec_vars(sel)` stages the `NAME=VAL` rows whole
# through the var table's own slot iteration (a row past
# `out`'s room counts into the `+N more` can't-know tail —
# never a mid-row clip) and closes with the `[SHELL]
# vars_rows=` census. A READ verb — `script_gate` classes a
# `vars` line ReadOnly while the `$(`-inner census and the
# depth-0 line census carry `vars` in the exclusion class
# `lookup`/`mem`/`edit`/`script` already own (a tool-tag
# verb, never a shell builtin — `unknown command` inside a
# capture); every arg outside bare/`<n>`/`<name>` — `0`,
# over-cap, non-name, over-long, the `-`-flag shapes — mints
# `refused vars: bad arg` typed at the ARG CENSUS before any
# gate (the table's writes stay REPL-side: `export`/`set`/
# `env`/`unset` are never a tool arm). `TOOL_REPAIR_SNAP`
# (22 = 20 verbs + run + confirm) snaps `var`/`vrs`/`vas`/
# `ars` dist-1 like every verb; `vras`/`vasr`/`avrs` are
# adjacent TRANSPOSITIONS — distance-2 under
# `within_one_edit`, the honest bound, never repaired.
# `NoConfirm` in the ask path refuses `confirm-required` —
# never wire-authenticated.
#
# THE SESSION (one scripted serial run, every marker checked in
# order):
#   boot spine → in-domain legs T14..T21 → `run ask` (sixty-seven
#   legs — t1..t61 the G.11..G.23 set unchanged, then the G.24
#   vars legs on NoConfirm: t62 `[[tool:vars]]` → the
#   console-less exec_vars arm → refused confirm-required;
#   t63 `[[tool:vars|3]]` → exec_vars(Some(Count(3))) → refused
#   confirm-required; t64 `[[tool:vars|X]]` → exec_vars(Some(
#   Name("X"))) → refused confirm-required; t65
#   `[[tool:vars|-z]]` → refused vars: bad arg typed at the arg
#   census (no gate); t66 `[[tool:var]]` → `repaired: var→vars`
#   → same verdict; t67 `[[tool:vras]]` → the honest dist-2
#   bound — NO repair no call; SAVE transcript) → the shell
#   legs on ShellConfirmGate — `export X=1` feeds the var table
#   through the ordinary REPL path → `toolseq [[tool:vars]]`
#   runs UNGATED (a READ verb — no TOOL_CONFIRM) → the staged
#   `NAME=VAL` rows carry `X=1` → `toolseq [[tool:vars|X]]` →
#   the single named row only → `toolseq [[tool:vars|zzz]]` →
#   the name-filter miss stages the typed empty read (zero
#   rows — `vars_rows=0`, never a refusal) → `toolseq
#   [[tool:vars|-z]]` → `refused vars: bad arg` — the gate
#   never proposes → `toolseq [[tool:var]]` → `repaired:
#   var→vars` → the same ungated exec → `toolseq
#   [[tool:vras]]` → the honest dist-2 bound — NO repair, NO
#   call (prose through) → `quit`. TOOL_LIVE may stay prose —
#   the 260k-class model only chats; the scripted emitters are
#   the machinery legs.
#
# The run's verbatim markers + machine census are authored into the
# committed sidecar kernel/logs/solo-integration/g24_vars.cmd.txt.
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
  tools/run-g24-tcg.sh [options]

Options:
  --manifest PATH       Composition manifest (default:
                        manifest/userland.toml — G.24 needs the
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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-g24-tcg.log"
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
    log "=   VeridianOS G.24 toolvars TCG Builder (manifest)  ="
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
        stage="$(mktemp -d /tmp/veridian-g24-stage.XXXXXX)"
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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-g24.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-g24.XXXXXX.fd)"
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
blk_disk="/tmp/g24-disks/g24_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/g24_d1.img"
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
    echo "script=LF for console evidence client at 'irq4 armed'; then prompt+pm-gated: help, run ask (sixty-seven legs — t1..t61 the G.11..G.23 set unchanged; the G.24 vars legs on NoConfirm: t62 [[tool:vars]] bare -> console-less exec_vars -> refused confirm-required, t63 [[tool:vars|3]] -> exec_vars(Some(Count(3))) -> refused confirm-required, t64 [[tool:vars|X]] -> exec_vars(Some(Name(X))) -> refused confirm-required, t65 [[tool:vars|-z]] -> refused vars: bad arg typed at the arg census (no gate), t66 [[tool:var]] repaired: var->vars -> same verdict, t67 [[tool:vras]] honest dist-2 bound -> NO repair no call; SAVE transcript), export X=1 (the table feeds), toolseq [[tool:vars]] -> UNGATED (read verb, no TOOL_CONFIRM) -> staged NAME=VAL rows carry X=1 + vars_rows= census, toolseq [[tool:vars|X]] -> the single named row, toolseq [[tool:vars|zzz]] -> the empty read (vars_rows=0 — a miss, never a refusal), toolseq [[tool:vars|-z]] -> refused vars: bad arg (gate never proposes), toolseq [[tool:var]] -> repaired -> same ungated exec, toolseq [[tool:vras]] -> honest dist-2 no-repair no call, quit"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for Track G.24 — [[tool:vars[|N|NAME]]]: the shell's U19 SHELL_VAR table exposed to the assistant — bare stages the whole live table, |N (N<=TOOL_VARS_MAX=16, the SHELL_VARS_MAX cap verbatim) the FIRST N live entries, |NAME the single var by name (a miss stages the empty read — zero rows, never a refusal); rows stage whole (NAME=VAL, insertion order, the dense prefix) with a +N more can't-know tail and the [SHELL] vars_rows= census; exec rides ConfirmGate::exec_vars like every observation verb — ReadOnly in script_gate while the \$(-inner and depth-0 censuses keep vars in the tool-tag exclusion class (never a dispatchable builtin), and vars|-z plus every non-count/non-name arg refuse vars: bad arg at the arg census BEFORE any gate (the table's writes stay REPL-side); var/vrs/vas/ars snap dist-1, vras/vasr/avrs are honest dist-2 transpositions — never repaired. Zero new wire ops; R-U-4 intact; NoConfirm refuses confirm-required in the ask path — not hardware, not a performance claim"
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
# occurrences. G.24's shell legs: `export X=1` feeds the U19 var
# table through the ordinary REPL, then six `toolseq` emissions
# walk the table-read arm (bare, |X name, |zzz miss, |-z refusal,
# var snap, vras honest bound), and `quit` parks.
CHAIN_S=(
    "[SHELL] SHELL_RDI_MATCH rdi="
    "[SHELL] SHELL_DDENV_CORROBORATED devices=0"
    "[SHELL] shell registered"
    "[SHELL] console door="
    "[SHELL] console hello ack ver=1"
    "[SHELL] prompt up"
    "[SHELL] cmd=help"
    "[SHELL] cmd=run"
    "[SHELL] cmd=export"
    "[SHELL] cmd=toolseq"
    "[SHELL] cmd=quit"
    "[SHELL] parked"
)
# Positional (nth-occurrence) chain — each entry pins its window via
# occurrence index. Marker occurrence schedule:
#   XSCR_RESUME none — run-ask mint (1) + the shell's first bind (2)
#   [ASK] TOOL_CALL call="vars" — t62 (1), t66 repaired (2)
#   [ASK] TOOL_CALL call="vars|3" — t63 (1)
#   [ASK] TOOL_CALL call="vars|X" — t64 (1)
#   [ASK] TOOL_CALL call="vars|-z" — t65 (1)
#   [ASK] TOOL_REPAIR var->vars — t66 (1)
#   [ASK] TOOL_REFUSED confirm-required — the G.11..G.23 ladder's
#     own count (…) then t62 (+1), t63 (+1), t64 (+1), t66 (+1)
#   [ASK] TOOL_REFUSED vars: bad arg — t65 (1)
#   [SHELL] TOOL_CALL call="vars" — the bare leg (1), the
#     repaired leg (2); call="vars|X" (1); call="vars|zzz" (1);
#     call="vars|-z" (1)
#   [SHELL] vars_rows= — the bare leg's whole-table census (1),
#     the |X leg's named census (2), the |zzz miss's empty census
#     (3), the repaired leg's whole-table census (4)
#   [SHELL] TOOL_EXEC bytes= — bare (1), |X (2), |zzz empty (3),
#     repaired (4)
#   [SHELL] TOOL_REFUSED vars: bad arg — the |-z leg (1)
#   [SHELL] TOOL_REPAIR var->vars — the snap leg (1)
#   [SHELL] TOOL_SPLICED — the six toolseq legs (1..6)
CHAIN_G24=(
    # ── `run ask`: the spawned program's G.11..G.23+G.24 legs on NoConfirm ──
    "1|[SHELL] cmd=run"
    "1|[ASK] alive"
    "1|[ASK] domain-arm corroborated"
    "1|XSCR_RESUME none"
    "1|[ASK] sid="
    # The G.11..G.21 set ends at t35 — the repair legs follow, and
    # G.22's script legs close at t56; G.23's history legs at t61.
    "1|[ASK] t35 emitted="
    "1|[ASK] t48 emitted="
    "1|[ASK] t56 emitted="
    "1|[ASK] t61 emitted="
    # ── the G.24 vars legs on NoConfirm ──
    # t62 — `vars` bare: the whole live table would stage — the
    # console-less exec_vars arm types `refused confirm-required`
    # (NoConfirm owns no console door — honest posture, never a
    # dispatched read).
    "1|[ASK] t62 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"vars\""
    "1|[ASK] t62 emitted="
    # t63 — `vars|3` → exec_vars(Some(Count(3))) → same verdict.
    "1|[ASK] t63 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"vars|3\""
    "1|[ASK] t63 emitted="
    # t64 — `vars|X` → exec_vars(Some(Name("X"))) → same verdict.
    "1|[ASK] t64 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"vars|X\""
    "1|[ASK] t64 emitted="
    # t65 — `vars|-z` → the ARG CENSUS types `refused vars:
    # bad arg` BEFORE the gate — no proposal is minted.
    "1|[ASK] t65 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"vars|-z\""
    "1|[ASK] TOOL_REFUSED vars: bad arg"
    "1|[ASK] t65 emitted="
    # t66 — `var`→`vars` snap: repaired first, then the
    # console-less exec verdict (repair mints zero authority).
    "1|[ASK] t66 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_REPAIR var->vars"
    "2|[ASK] TOOL_CALL call=\"vars\""
    "1|[ASK] t66 emitted="
    # t67 — `vras` transposition — the honest dist-2 bound:
    # NO repair mark, NO call row (Prose through, never a mint).
    "1|[ASK] t67 TOOL_EMIT scripted tag="
    "1|[ASK] t67 emitted="
    "1|[ASK] save bytes="
    "1|[ASK] closed"
    "1|[ASK] emitted="
    "1|[ASK] exit"
    # ── the shell's vars legs — the real keystroke path ──
    # `export X=1` — an ordinary REPL line feeds the U19 var
    # table (the dense prefix's first live slot).
    "2|XSCR_RESUME none"
    "1|[SHELL] ask sid="
    "1|[SHELL] cmd=export"
    # `toolseq [[tool:vars]]` — a READ verb: UNGATED (no
    # TOOL_CONFIRM in the window); the staged rows carry `X=1`;
    # `vars_rows=` closes the census.
    "1|[SHELL] cmd=toolseq"
    "1|[SHELL] TOOL_EMIT scripted seq="
    "1|[SHELL] TOOL_CALL call=\"vars\""
    "1|[SHELL] TOOL_EXEC bytes="
    "1|[SHELL] vars_rows="
    "1|[SHELL] TOOL_SPLICED sid="
    "1|[SHELL] tool done calls="
    # `toolseq [[tool:vars|X]]` — the name filter: the single
    # `X=1` row only, `vars_rows=1`.
    "2|[SHELL] cmd=toolseq"
    "2|[SHELL] TOOL_EMIT scripted seq="
    "1|[SHELL] TOOL_CALL call=\"vars|X\""
    "2|[SHELL] TOOL_EXEC bytes="
    "2|[SHELL] vars_rows="
    "2|[SHELL] TOOL_SPLICED sid="
    "2|[SHELL] tool done calls="
    # `toolseq [[tool:vars|zzz]]` — the name-filter miss stages
    # the typed empty read: `vars_rows=0`, never a refusal.
    "3|[SHELL] cmd=toolseq"
    "3|[SHELL] TOOL_EMIT scripted seq="
    "1|[SHELL] TOOL_CALL call=\"vars|zzz\""
    "3|[SHELL] TOOL_EXEC bytes="
    "3|[SHELL] vars_rows="
    "3|[SHELL] TOOL_SPLICED sid="
    "3|[SHELL] tool done calls="
    # `toolseq [[tool:vars|-z]]` — `refused vars: bad arg`
    # typed at the arg census — NO gate, NO exec, NO rows census.
    "4|[SHELL] cmd=toolseq"
    "4|[SHELL] TOOL_EMIT scripted seq="
    "1|[SHELL] TOOL_CALL call=\"vars|-z\""
    "1|[SHELL] TOOL_REFUSED vars: bad arg"
    "4|[SHELL] TOOL_SPLICED sid="
    "4|[SHELL] tool done calls="
    # `toolseq [[tool:var]]` — dist-1 snap: `repaired:
    # var→vars` discloses, then the same ungated exec.
    "5|[SHELL] cmd=toolseq"
    "5|[SHELL] TOOL_EMIT scripted seq="
    "1|[SHELL] TOOL_REPAIR var->vars"
    "2|[SHELL] TOOL_CALL call=\"vars\""
    "4|[SHELL] TOOL_EXEC bytes="
    "4|[SHELL] vars_rows="
    "5|[SHELL] TOOL_SPLICED sid="
    "5|[SHELL] tool done calls="
    # `toolseq [[tool:vras]]` — the honest dist-2 bound: NO
    # repair mark, NO call, NO splice (a prose round — the tag
    # mints nothing, `tool done calls=0`).
    "6|[SHELL] cmd=toolseq"
    "6|[SHELL] TOOL_EMIT scripted seq="
    "6|[SHELL] tool done calls="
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
    # The G.24 legs start only after the G.23 set closed.
    "1|[ASK] t61 emitted=|1|[ASK] t62 TOOL_EMIT scripted tag="
    # Repair order is the invariant: the snap disclosure lands
    # BEFORE the repaired call's own row — the typed bad-arg
    # refusal needs no gate marker at all.
    "1|[ASK] TOOL_REPAIR var->vars|2|[ASK] TOOL_CALL call=\"vars\""
    # ask's session closes before the shell legs begin.
    "1|[ASK] exit|1|[SHELL] cmd=export"
    # The table feeds before the read — `export X=1`'s dispatch
    # precedes the vars call.
    "1|[SHELL] cmd=export|1|[SHELL] cmd=toolseq"
    # The read verbs: NO TOOL_CONFIRM before their exec — the
    # TOOL_CALL directly precedes TOOL_EXEC, the rows census closes
    # the leg, the splice lands after.
    "1|[SHELL] TOOL_CALL call=\"vars\"|1|[SHELL] TOOL_EXEC bytes="
    "1|[SHELL] TOOL_EXEC bytes=|1|[SHELL] vars_rows="
    "1|[SHELL] vars_rows=|1|[SHELL] TOOL_SPLICED sid="
    "1|[SHELL] TOOL_CALL call=\"vars|X\"|2|[SHELL] vars_rows="
    # The |-z refusal: call BEFORE refusal — and no exec between
    # them (the arg census types it before the gate).
    "1|[SHELL] TOOL_CALL call=\"vars|-z\"|1|[SHELL] TOOL_REFUSED vars: bad arg"
    # The snap leg: the REPAIR mark precedes the repaired call.
    "1|[SHELL] TOOL_REPAIR var->vars|2|[SHELL] TOOL_CALL call=\"vars\""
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
        # 3) `run ask` — the spawned program's sixty-seven legs:
        #    t1..t61 the G.11..G.23 set unchanged; the G.24 vars
        #    legs on NoConfirm: t62 bare -> console-less
        #    confirm-required, t63 |3 -> same, t64 |X -> same,
        #    t65 |-z -> refused vars: bad arg at the arg census,
        #    t66 var snap -> same verdict, t67 vras -> honest
        #    dist-2, no call.
        printf 'run ask\n' >&8;  log "[inject] sent: run ask (t1..t67 — the G.24 vars legs on NoConfirm)"
        while [[ $(cmd_count "$iter_log") -lt 2 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 1 "ASK] exit" "$deadline" || exit 0
        # 4) `export X=1` — an ordinary REPL line feeds the U19
        #    var table (the dense prefix's first live slot).
        printf 'export X=1\n' >&8;  log "[inject] sent: export X=1 (table feed)"
        while [[ $(cmd_count "$iter_log") -lt 3 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 5) `toolseq [[tool:vars]]` — the READ verb runs UNGATED:
        #    the staged `NAME=VAL` rows carry `X=1`; `vars_rows=`
        #    closes the census.
        printf 'toolseq [[tool:vars]]\n' >&8;  log "[inject] sent: toolseq vars bare (ungated read)"
        while [[ $(cmd_count "$iter_log") -lt 4 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 1 "tool done calls=" "$deadline" || exit 0
        # 6) `toolseq [[tool:vars|X]]` — the name filter: the single
        #    `X=1` row only, `vars_rows=1`.
        printf 'toolseq [[tool:vars|X]]\n' >&8;  log "[inject] sent: toolseq vars|X (named filter)"
        while [[ $(cmd_count "$iter_log") -lt 5 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 2 "tool done calls=" "$deadline" || exit 0
        # 7) `toolseq [[tool:vars|zzz]]` — the name-filter miss
        #    stages the typed empty read: `vars_rows=0`, never a
        #    refusal.
        printf 'toolseq [[tool:vars|zzz]]\n' >&8;  log "[inject] sent: toolseq vars|zzz (empty read)"
        while [[ $(cmd_count "$iter_log") -lt 6 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 3 "tool done calls=" "$deadline" || exit 0
        # 8) `toolseq [[tool:vars|-z]]` — `refused vars: bad
        #    arg` at the arg census: NO gate, NO exec, NO rows.
        printf 'toolseq [[tool:vars|-z]]\n' >&8;  log "[inject] sent: toolseq vars|-z (typed refusal)"
        while [[ $(cmd_count "$iter_log") -lt 7 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 4 "tool done calls=" "$deadline" || exit 0
        # 9) `toolseq [[tool:var]]` — the dist-1 snap repairs to
        #    `vars`, then the same ungated exec stages the table.
        printf 'toolseq [[tool:var]]\n' >&8;  log "[inject] sent: toolseq var (snap repair)"
        while [[ $(cmd_count "$iter_log") -lt 8 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 5 "tool done calls=" "$deadline" || exit 0
        # 10) `toolseq [[tool:vras]]` — the honest dist-2 bound:
        #     NO repair mark, NO call (the tag rides through as
        #     prose — never a minted verb).
        printf 'toolseq [[tool:vras]]\n' >&8;  log "[inject] sent: toolseq vras (honest dist-2 bound)"
        while [[ $(cmd_count "$iter_log") -lt 9 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 6 "tool done calls=" "$deadline" || exit 0
        # 11) honest close — release the epoch, park (not shutdown).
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

    a_ok=0; r_ok=0; b_ok=0; v_ok=0; g_ok=0; c_ok=0; p_ok=0; x_ok=0; t_ok=0; s_ok=0; g24_ok=0; o_ok=0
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
    scan_nth_chain "G24" "$i" "$scan_log" "${CHAIN_G24[@]}" && g24_ok=1 || true
    o_ok=0
    for pair in "${ORDER_PAIRS[@]}"; do
        scan_order_pair "$i" "$scan_log" "$pair" || o_ok=1
    done
    if [[ "$o_ok" -eq 0 ]]; then
        echo "iter${i}_order_pairs=all_honored" >> "$cmd_side"
    else
        echo "iter${i}_order_pairs=broken" >> "$cmd_side"
    fi

    # The G.24 cross-checks — the verdict text between a leg's EMIT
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
    # ── the ask history legs unchanged (t57..t61 — the set
    # grows, never shrinks) ──
    xc "t57 TOOL_EMIT" 1 'call="history"' || xc_fails+=("t57-history-call")
    xc "t57 TOOL_EMIT" 1 "refused confirm-required" || xc_fails+=("t57-confirm-required")
    xc "t59 TOOL_EMIT" 1 "refused history: bad arg" || xc_fails+=("t59-bad-arg")
    xc "t60 TOOL_EMIT" 1 "repaired: histry→history" || xc_fails+=("t60-snap-disclosure")
    xn "t61 TOOL_EMIT" 1 "TOOL_CALL" || xc_fails+=("t61-call-anyway")
    # ── the ask vars legs (NoConfirm — never a keystroke) ──
    # t62: bare `vars` → the console-less exec_vars arm →
    # `refused confirm-required` (NoConfirm owns no console door).
    xc "t62 TOOL_EMIT" 1 'call="vars"' || xc_fails+=("t62-vars-call")
    xc "t62 TOOL_EMIT" 1 "refused confirm-required" || xc_fails+=("t62-confirm-required")
    xn "t62 TOOL_EMIT" 1 "TOOL_CONFIRM proposed=" || xc_fails+=("t62-proposed-anyway")
    # t63: `vars|3` → exec_vars(Some(Count(3))) → the same verdict.
    xc "t63 TOOL_EMIT" 1 'call="vars|3"' || xc_fails+=("t63-vars-count-call")
    xc "t63 TOOL_EMIT" 1 "refused confirm-required" || xc_fails+=("t63-confirm-required")
    # t64: `vars|X` → exec_vars(Some(Name("X"))) → the same verdict.
    xc "t64 TOOL_EMIT" 1 'call="vars|X"' || xc_fails+=("t64-vars-name-call")
    xc "t64 TOOL_EMIT" 1 "refused confirm-required" || xc_fails+=("t64-confirm-required")
    # t65: `vars|-z` → `refused vars: bad arg` typed at the
    # ARG census — no gate marker anywhere in the window.
    xc "t65 TOOL_EMIT" 1 'call="vars|-z"' || xc_fails+=("t65-vars-flag-call")
    xc "t65 TOOL_EMIT" 1 "refused vars: bad arg" || xc_fails+=("t65-bad-arg")
    xn "t65 TOOL_EMIT" 1 "TOOL_CONFIRM proposed=" || xc_fails+=("t65-proposed-anyway")
    xn "t65 TOOL_EMIT" 1 "TOOL_EXEC" || xc_fails+=("t65-exec-anyway")
    # t66: `var`→`vars` — the disclosure names the rewrite,
    # then the console-less verdict (repair mints zero authority).
    xc "t66 TOOL_EMIT" 1 "repaired: var→vars" || xc_fails+=("t66-snap-disclosure")
    xc "t66 TOOL_EMIT" 1 'call="vars"' || xc_fails+=("t66-vars-call")
    xc "t66 TOOL_EMIT" 1 "refused confirm-required" || xc_fails+=("t66-confirm-required")
    # t67: `vras` — the honest dist-2 bound: NO repair
    # disclosure, NO TOOL_REPAIR mark, NO call row.
    xn "t67 TOOL_EMIT" 1 "repaired:" || xc_fails+=("t67-repaired-anyway")
    xn "t67 TOOL_EMIT" 1 "TOOL_REPAIR" || xc_fails+=("t67-repair-mark")
    xn "t67 TOOL_EMIT" 1 "TOOL_CALL" || xc_fails+=("t67-call-anyway")
    # ── the shell's vars legs — the table feed + the read arm ──
    # bare `vars`: UNGATED — TOOL_CALL, TOOL_EXEC, the staged
    # `NAME=VAL` rows carry `X=1` + `vars_rows=`, and NO
    # TOOL_CONFIRM anywhere in the window.
    xc 'seq="[[tool:vars]]"' 1 "TOOL_EXEC bytes=" || xc_fails+=("shell-vars-exec")
    xc 'seq="[[tool:vars]]"' 1 "vars_rows=" || xc_fails+=("shell-vars-census")
    xc 'seq="[[tool:vars]]"' 1 "X=1" || xc_fails+=("shell-vars-x1")
    xn 'seq="[[tool:vars]]"' 1 "TOOL_CONFIRM" || xc_fails+=("shell-vars-proposed-anyway")
    xn 'seq="[[tool:vars]]"' 1 "refused" || xc_fails+=("shell-vars-refused-anyway")
    # `vars|X`: the name filter — the single `X=1` row,
    # `vars_rows=1`; a zzz row never stages.
    xc 'seq="[[tool:vars|X]]"' 1 "TOOL_EXEC bytes=" || xc_fails+=("shell-name-exec")
    xc 'seq="[[tool:vars|X]]"' 1 "X=1" || xc_fails+=("shell-name-x1")
    xc 'seq="[[tool:vars|X]]"' 1 "vars_rows=1" || xc_fails+=("shell-name-census")
    xn 'seq="[[tool:vars|X]]"' 1 "zzz=" || xc_fails+=("shell-name-zzz-anyway")
    xn 'seq="[[tool:vars|X]]"' 1 "TOOL_CONFIRM" || xc_fails+=("shell-name-proposed-anyway")
    # `vars|zzz`: the name-filter miss — the typed empty read:
    # `vars_rows=0`, `X=1` absent, never a refusal.
    xc 'seq="[[tool:vars|zzz]]"' 1 "TOOL_EXEC bytes=" || xc_fails+=("shell-miss-exec")
    xc 'seq="[[tool:vars|zzz]]"' 1 "vars_rows=0" || xc_fails+=("shell-miss-census")
    xn 'seq="[[tool:vars|zzz]]"' 1 "X=1" || xc_fails+=("shell-miss-x1-anyway")
    xn 'seq="[[tool:vars|zzz]]"' 1 "refused" || xc_fails+=("shell-miss-refused-anyway")
    # `vars|-z`: `refused vars: bad arg` typed at the arg
    # census — NO gate proposal, NO exec, NO rows census.
    xc 'seq="[[tool:vars|-z]]"' 1 "refused vars: bad arg" || xc_fails+=("shell-flag-refused")
    xn 'seq="[[tool:vars|-z]]"' 1 "TOOL_CONFIRM proposed=" || xc_fails+=("shell-flag-proposed-anyway")
    xn 'seq="[[tool:vars|-z]]"' 1 "TOOL_EXEC" || xc_fails+=("shell-flag-exec-anyway")
    xn 'seq="[[tool:vars|-z]]"' 1 "vars_rows=" || xc_fails+=("shell-flag-rows-anyway")
    # `var`: the dist-1 snap discloses `repaired: var→vars`
    # then the same ungated exec stages the table.
    xc 'seq="[[tool:var]]"' 1 "repaired: var→vars" || xc_fails+=("shell-snap-disclosure")
    xc 'seq="[[tool:var]]"' 1 "TOOL_EXEC bytes=" || xc_fails+=("shell-snap-exec")
    xc 'seq="[[tool:var]]"' 1 "vars_rows=" || xc_fails+=("shell-snap-census")
    # `vras`: the honest dist-2 bound — NO repair disclosure,
    # NO TOOL_CALL, NO TOOL_EXEC (prose through).
    xn 'seq="[[tool:vras]]"' 1 "repaired:" || xc_fails+=("shell-vras-repaired-anyway")
    xn 'seq="[[tool:vras]]"' 1 "TOOL_CALL" || xc_fails+=("shell-vras-call-anyway")
    xn 'seq="[[tool:vras]]"' 1 "TOOL_EXEC" || xc_fails+=("shell-vras-exec-anyway")
    [[ "${#xc_fails[@]}" -eq 0 ]] && xc_ok=1
    echo "iter${i}_g24_crosscheck=$([[ "$xc_ok" -eq 1 ]] && echo matched || echo "missed:${xc_fails[*]}")" >> "$cmd_side"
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
    for detail in "[ASK] sid=" "[ASK] t1 emitted=" "[ASK] t48 emitted=" "[ASK] t56 emitted=" "[ASK] t61 emitted=" "[ASK] t62 emitted=" "[ASK] t63 emitted=" "[ASK] t64 emitted=" "[ASK] t65 emitted=" "[ASK] t66 emitted=" "[ASK] t67 emitted=" "[ASK] TOOL_CALL call=\"vars" "[ASK] TOOL_REFUSED confirm-required" "[ASK] TOOL_REFUSED vars: bad arg" "[ASK] TOOL_REPAIR var->vars" "[ASK] save bytes=" "[ASK] emitted=" "[SHELL] cmd=export" "[SHELL] TOOL_EMIT scripted seq=" "[SHELL] TOOL_CALL call=\"vars" "[SHELL] TOOL_EXEC bytes=" "[SHELL] TOOL_REPAIR var->vars" "[SHELL] TOOL_REFUSED vars: bad arg" "[SHELL] vars_rows=" "[SHELL] TOOL_SPLICED sid=" "[SHELL] tool done calls=" "XSCR_RESUME none" "XSCR_SAVE sid=" "[TMPFS] serving door=97"; do
        line="$(grep -anF "$detail" "$scan_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done
    # Count-pinned evidence: the tool-convention marker census — how
    # many parsed calls ran, how many refusals, the gate verdicts,
    # the splice count, and the G.24 recall census (call shapes per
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
    # reached, each typed refusal class. G.24 adds ZERO proposals —
    # the read verb never gates.
    echo "iter${i}_g24_confirm_shown=$(grep -acF 'TOOL_CONFIRM proposed=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_confirm_approve=$(grep -acF 'TOOL_CONFIRM verdict=approve' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_confirm_deny=$(grep -acF 'TOOL_CONFIRM verdict=deny' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_confirm_nopath=$(grep -acF 'TOOL_CONFIRM verdict=no-path' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_refused_required=$(grep -acF 'TOOL_REFUSED confirm-required' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_refused_denied=$(grep -acF 'TOOL_REFUSED confirm-denied' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_refused_bound=$(grep -acF 'TOOL_REFUSED run-bound' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_refused_unsupported=$(grep -acF 'TOOL_REFUSED tool-unsupported' "$scan_log" || true)" >> "$cmd_side"
    # The history census rides along unchanged — the G.23 legs
    # still run in the ask set (the set grows, never shrinks).
    echo "iter${i}_g24_ask_history_calls=$(grep -acF '[ASK] TOOL_CALL call="history' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_history_rows=$(grep -acF 'history_rows=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_refused_history_bad_arg=$(grep -acF 'TOOL_REFUSED history: bad arg' "$scan_log" || true)" >> "$cmd_side"
    # The table-read census — the lane's own marker classes:
    # parsed vars calls per direction and per arg shape, the
    # staged rows census rows, the typed bad-arg refusals, the
    # snap count, the table feed.
    echo "iter${i}_g24_ask_vars_calls=$(grep -acF '[ASK] TOOL_CALL call="vars' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_shell_vars_calls=$(grep -acF '[SHELL] TOOL_CALL call="vars' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_vars_bare_calls=$(grep -acF 'call="vars"' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_vars_count_calls=$(grep -acF 'call="vars|3"' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_vars_name_calls=$(grep -acF 'call="vars|X"' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_vars_miss_calls=$(grep -acF 'call="vars|zzz"' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_vars_flag_calls=$(grep -acF 'call="vars|-z"' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_vars_rows=$(grep -acF 'vars_rows=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_refused_bad_arg=$(grep -acF 'TOOL_REFUSED vars: bad arg' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_repair_snap=$(grep -acF 'repaired: var→vars' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_repair_mark=$(grep -acF 'TOOL_REPAIR var->vars' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_export_feed=$(grep -acF '[SHELL] cmd=export' "$scan_log" || true)" >> "$cmd_side"
    # The repair census — the ladder's own marker classes still
    # pinned under the new member.
    echo "iter${i}_g24_repair_marks=$(grep -acF 'TOOL_REPAIR ' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_repair_fold=$(grep -acF 'repaired: LS→ls' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_repair_snapall=$(grep -acF 'repaired: memseach→memsearch' "$scan_log" || true)" >> "$cmd_side"
    # The G.22 script census rides along unchanged — its legs still
    # run (the set grows, never shrinks).
    echo "iter${i}_g24_ask_script_calls=$(grep -acF '[ASK] TOOL_CALL call="script|' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_refused_script_lines=$(grep -acF 'refused script: lines' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_ask_t61_count=$(grep -acF '[ASK] t61 emitted=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g24_ask_t67_count=$(grep -acF '[ASK] t67 emitted=' "$scan_log" || true)" >> "$cmd_side"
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
        if [[ "$a_ok" -eq 1 && "$r_ok" -eq 1 && "$b_ok" -eq 1 && "$v_ok" -eq 1 && "$g_ok" -eq 1 && "$c_ok" -eq 1 && "$p_ok" -eq 1 && "$x_ok" -eq 1 && "$t_ok" -eq 1 && "$s_ok" -eq 1 && "$g24_ok" -eq 1 && "$o_ok" -eq 0 ]]; then
            echo "iter${i}_marker_chains=all_present_in_order"
        else
            echo "iter${i}_marker_chains=BROKEN"
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status chains=$([[ $a_ok -eq 1 ]] && echo -n A || echo -n 'A!')$([[ $r_ok -eq 1 ]] && echo -n R || echo -n 'R!')$([[ $b_ok -eq 1 ]] && echo -n B || echo -n 'B!')$([[ $v_ok -eq 1 ]] && echo -n V || echo -n 'V!')$([[ $g_ok -eq 1 ]] && echo -n G || echo -n 'G!')$([[ $c_ok -eq 1 ]] && echo -n C || echo -n 'C!')$([[ $p_ok -eq 1 ]] && echo -n P || echo -n 'P!')$([[ $x_ok -eq 1 ]] && echo -n X || echo -n 'X!')$([[ $t_ok -eq 1 ]] && echo -n T || echo -n 'T!')$([[ $s_ok -eq 1 ]] && echo -n S || echo -n 'S!')$([[ $g24_ok -eq 1 ]] && echo -n G24 || echo -n 'G24!')$([[ $o_ok -eq 0 ]] && echo -n O || echo -n 'O!') log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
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
