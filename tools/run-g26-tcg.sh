#!/usr/bin/env bash
# run-g26-tcg.sh — Track G.26 evidence: `[[tool:search|<scope>|
# <needle>]]` — the assistant gains read access to tmpfs FILE
# CONTENT (the gap between `cat`'s one-file window and
# `memsearch`'s `assist_mem_*` namespace). The
# `grep`/`memsearch` window-scan machinery (`read_window`'s
# TOOL_WIN_MAX pull + per-line `windows(pat.len())` literal
# substring, 1-based line numbers) already owns the matching
# engine — no second matcher. The wire alphabet's twenty-first
# verb `search` parses `[[tool:search|tmp:<name>|<needle>]]`
# (one file) and `[[tool:search|tmp:|<needle>]]` (the bounded
# dirent walk — ≤ `SEARCH_MAX_FILES`=8, tmpfs's own slot cap)
# to `ToolCall::Search`, whose exec rides `exec()`'s own
# fallthrough like `grep`/`memsearch` — a DOOR verb: real
# tmpfs reads on BOTH `NoConfirm` and `ShellConfirmGate`,
# never a proposal, never behind the gate. Rows print
# `tmp:<name>:<line>:<leading ≤ SEARCH_LINE_MAX=48 bytes>`
# whole inside `SEARCH_RESULT_MAX`=384 (`SEARCH_MAX_MATCHES`=
# TOOL_ROW_MAX=16); suppressed hits count `+N more`, unprobed
# tails are `+? more` can't-know, `no match` is the explicit
# empty row. A READ verb — `script_gate` classes a `search`
# line ReadOnly while the `$(`-inner census and the depth-0
# line census carry `search` in the exclusion class
# `lookup`/`mem`/`edit`/`script`/`vars` already own (a
# tool-tag verb, never a shell builtin — `unknown command`
# inside a capture); an empty/over-cap/glob/non-printable
# needle mints `refused bad-pattern` typed at the pattern
# census BEFORE any scan (the memsearch gate verbatim —
# regex/glob is the documented bound); a scope outside `tmp:`
# mints `refused ns` typed (the `edit` R-U-4 refusal
# verbatim). `TOOL_REPAIR_SNAP` (23 = 21 verbs + run +
# confirm) snaps `seach`/`serch`/`sarch`/`searc` dist-1 like
# every verb; `serach`/`seacrh`/`saerch` are adjacent
# TRANSPOSITIONS — distance-2 under `within_one_edit`, the
# honest bound, never repaired.
#
# THE SESSION (one scripted serial run, every marker checked in
# order):
#   boot spine → in-domain legs T14..T21 → `run ask` (seventy-
#   eight legs — t1..t67 the G.11..G.24 set unchanged, then the
#   G.26 search legs on NoConfirm: t68 `[[tool:search|tmp:
#   assist_mem_notes|pie]]` → the REAL exec → hit row
#   `tmp:assist_mem_notes:1:beep likes pie`; t69 `search|tmp:|
#   pie` → the bounded walk; t70 `likes pie` → the space
#   needle; t71 `xyzzy` → `no match`; t72 `blk:x` → `refused
#   ns`; t73 `p*e` → `refused bad-pattern`; t74 `seach` →
#   `repaired: seach→search` → the same ungated exec; t75
#   `serach` → honest dist-2 (NO repair no call); t76 the seq
#   leg `search|tmp:|pie`+`mem` → one `t\n` turn; t77 `run … ;
#   search …` → `refused run: verb not allowed`; t78 `run …
#   $(search …)` → same refusal; SAVE transcript) → the shell
#   legs on ShellConfirmGate — `echo beep likes pie >
#   tmp:g26note` + `echo second pie line >> tmp:g26note` feed
#   the fixture through the ordinary REPL write path → `toolseq
#   [[tool:search|tmp:g26note|pie]]` runs UNGATED (a READ verb
#   — no TOOL_CONFIRM) → the two hit rows → `toolseq
#   [[tool:search|tmp:|pie]]` → the bounded walk → `toolseq
#   [[tool:search|tmp:g26note|likes pie]]` → the space needle →
#   `toolseq '[[tool:search|tmp:g26note|xyzzy]]'` → `no match` →
#   `toolseq '[[tool:search|blk:x|pie]]'` → `refused ns` →
#   `toolseq '[[tool:search|tmp:g26note|p*e]]'` → `refused
#   bad-pattern` → `toolseq '[[tool:seach|tmp:g26note|pie]]'` →
#   `repaired: seach→search` → the same ungated exec → `toolseq
#   [[tool:serach|tmp:|pie]]` → the honest dist-2 bound — NO
#   repair, NO call (prose through) → `quit`. TOOL_LIVE may
#   stay prose — the 260k-class model only chats; the scripted
#   emitters are the machinery legs.
#
# The run's verbatim markers + machine census are authored into the
# committed sidecar kernel/logs/solo-integration/g26_search.cmd.txt.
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
  tools/run-g26-tcg.sh [options]

Options:
  --manifest PATH       Composition manifest (default:
                        manifest/userland.toml — G.26 needs the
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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-g26-tcg.log"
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
    log "=   VeridianOS G.26 toolvars TCG Builder (manifest)  ="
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
        stage="$(mktemp -d /tmp/veridian-g26-stage.XXXXXX)"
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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-g26.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-g26.XXXXXX.fd)"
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
blk_disk="/tmp/g26-disks/g26_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/g26_d1.img"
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
    echo "script=LF for console evidence client at the U3WIRE wire banner (post-U-4: the [CONSOLE]/[SHELL]/[ASK] SYS_PRINT marker channel is UART_HELD-ring-held once the console claims COM1 — every send gates on the console-wire 'veridian>' prompt count + the 'domains' 'live assistant' row instead); then prompt-gated: help, run ask (seventy-eight legs — t1..t67 the G.11..G.24 set unchanged; the G.26 search legs on NoConfirm: t68 [[tool:search|tmp:assist_mem_notes|pie]] -> REAL exec -> tmp:assist_mem_notes:1:beep likes pie, t69 [[tool:search|tmp:|pie]] -> bounded dirent walk, t70 [[tool:search|tmp:assist_mem_notes|likes pie]] -> the space needle verbatim, t71 [[tool:search|tmp:assist_mem_notes|xyzzy]] -> no match, t72 [[tool:search|blk:x|pie]] -> refused ns typed (scope census), t73 [[tool:search|tmp:assist_mem_notes|p*e]] -> refused bad-pattern typed (pattern census), t74 [[tool:seach|tmp:|pie]] repaired: seach->search -> same ungated exec, t75 [[tool:serach|tmp:|pie]] honest dist-2 bound -> NO repair no call, t76 seq [[tool:search|tmp:|pie]] [[tool:mem]] -> one spliced t\n turn, t77 [[tool:run touch tmp:askpad ; search tmp: pie]] -> refused run: verb not allowed (depth-0 exclusion), t78 [[tool:run touch tmp:askpad \$(search tmp: pie)]] -> same (subst exclusion); SAVE transcript), echo beep likes pie > tmp:g26note, echo second pie line >> tmp:g26note (the fixture feeds through the ordinary REPL write path), toolseq '[[tool:search|tmp:g26note|pie]]' -> UNGATED (read verb, no TOOL_CONFIRM) -> two hit rows tmp:g26note:1/2, toolseq '[[tool:search|tmp:|pie]]' -> the bounded walk, toolseq '[[tool:search|tmp:g26note|likes pie]]' -> the space needle, toolseq '[[tool:search|tmp:g26note|xyzzy]]' -> no match (a miss, never a refusal), toolseq '[[tool:search|blk:x|pie]]' -> refused ns (gate never proposes), toolseq '[[tool:search|tmp:g26note|p*e]]' -> refused bad-pattern (glob bytes unsupported — the documented bound), toolseq '[[tool:seach|tmp:g26note|pie]]' -> repaired -> same ungated exec, toolseq '[[tool:serach|tmp:|pie]]' -> honest dist-2 no-repair no call, quit"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for Track G.26 — [[tool:search|<scope>|<needle>]]: read-only literal-substring search over tmpfs FILE CONTENT — tmp:<name> scans one file's leading TOOL_WIN_MAX window, bare tmp: walks the provider's own dirent census bounded at SEARCH_MAX_FILES=8 (tmpfs's slot cap — derived not duplicated); rows print tmp:<name>:<line>:<leading <=SEARCH_LINE_MAX=48 bytes> whole inside SEARCH_RESULT_MAX=384 with SEARCH_MAX_MATCHES=TOOL_ROW_MAX=16, suppressed hits count +N more, unprobed tails are +? more can't-know, no match is the explicit empty row; exec rides exec()'s own fallthrough like grep/memsearch — a DOOR verb ungated on BOTH postures (never a proposal, never confirm-required) — ReadOnly in script_gate while the \$(-inner and depth-0 censuses keep search in the tool-tag exclusion class (never a dispatchable builtin), an empty/over-cap/glob/non-printable needle refuses bad-pattern at the pattern census BEFORE any scan (regex/glob is the documented bound), and a scope outside tmp: refuses ns (the edit R-U-4 boundary verbatim); seach/serch/sarch/searc snap dist-1, serach/seacrh/saerch are honest dist-2 transpositions — never repaired. Zero new wire ops; R-U-4 intact; the recall executes real tmpfs reads even on the console-less ask path — not hardware, not a performance claim"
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
# occurrences. G.26's shell legs: two `echo` REPL writes feed the
# `tmp:g26note` fixture, then eight `toolseq` emissions walk the
# search arm (single-file, walk, space-needle, miss, ns refusal,
# bad-pattern refusal, seach snap, serach honest bound), and `quit`
# parks.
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
#   [ASK] TOOL_CALL call="search|tmp:assist_mem_notes|pie" — t68 (1)
#   [ASK] TOOL_CALL call="search|tmp:|pie" — t69 (1), t74 repaired (2)
#   [ASK] TOOL_CALL call="search|tmp:assist_mem_notes|likes pie" —
#     t70 (1)
#   [ASK] TOOL_CALL call="search|tmp:assist_mem_notes|xyzzy" — t71 (1)
#   [ASK] TOOL_CALL call="search|blk:x|pie" — t72 (1)
#   [ASK] TOOL_CALL call="search|tmp:assist_mem_notes|p*e" — t73 (1)
#   [ASK] TOOL_REPAIR seach->search — t74 (1)
#   [ASK] TOOL_REFUSED ns — t72 (1)
#   [ASK] TOOL_REFUSED bad-pattern — t73 (1)
#   [ASK] TOOL_MULTI seq=2 — t76 (1)
#   [ASK] TOOL_REFUSED run: verb not allowed — t77 (1), t78 (2)
#   [SHELL] cmd=echo — the fixture write (1), the fixture append (2)
#   [SHELL] TOOL_CALL call="search|tmp:g26note|pie" — the file leg
#     (1), the repaired leg (2); call="search|tmp:|pie" (1);
#     call="search|tmp:g26note|likes pie" (1);
#     call="search|tmp:g26note|xyzzy" (1); call="search|blk:x|pie"
#     (1); call="search|tmp:g26note|p*e" (1)
#   [SHELL] TOOL_EXEC bytes= — file hit (1), walk (2), space-needle
#     (3), miss (4), repaired (5)
#   [SHELL] TOOL_REFUSED ns — the blk:x leg (1)
#   [SHELL] TOOL_REFUSED bad-pattern — the p*e leg (1)
#   [SHELL] TOOL_REPAIR seach->search — the snap leg (1)
#   [SHELL] TOOL_SPLICED — the eight toolseq legs (1..8)
CHAIN_G26=(
    # ── `run ask`: the spawned program's G.11..G.24+G.26 legs on NoConfirm ──
    "1|[SHELL] cmd=run"
    "1|[ASK] alive"
    "1|[ASK] domain-arm corroborated"
    "1|XSCR_RESUME none"
    "1|[ASK] sid="
    # The G.11..G.21 set ends at t35 — the repair legs follow, and
    # G.22's script legs close at t56; G.23's history legs at t61;
    # G.24's vars legs at t67.
    "1|[ASK] t35 emitted="
    "1|[ASK] t48 emitted="
    "1|[ASK] t56 emitted="
    "1|[ASK] t61 emitted="
    "1|[ASK] t67 emitted="
    # ── the G.26 search legs on NoConfirm — a DOOR verb: the exec
    # runs REAL tmpfs reads even console-less (never a confirm-
    # required; the planted `assist_mem_notes` fixture answers) ──
    # t68 — `search|tmp:assist_mem_notes|pie`: the single-file
    # leg — the real hit row `tmp:assist_mem_notes:1:beep likes
    # pie` lands (t7's write is the fixture).
    "1|[ASK] t68 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"search|tmp:assist_mem_notes|pie\""
    "1|[ASK] TOOL_EXEC bytes="
    "1|[ASK] t68 emitted="
    # t69 — `search|tmp:|pie`: the bounded dirent walk — every
    # collected tmpfs file's window scanned (≤ SEARCH_MAX_FILES).
    "1|[ASK] t69 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"search|tmp:|pie\""
    "1|[ASK] t69 emitted="
    # t70 — `search|tmp:assist_mem_notes|likes pie`: the needle's
    # space rides the pipe shape verbatim.
    "1|[ASK] t70 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"search|tmp:assist_mem_notes|likes pie\""
    "1|[ASK] t70 emitted="
    # t71 — `xyzzy` miss: the explicit `no match` empty row —
    # a miss rows nothing, never a refusal.
    "1|[ASK] t71 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"search|tmp:assist_mem_notes|xyzzy\""
    "1|[ASK] t71 emitted="
    # t72 — `search|blk:x|pie`: the scope census's R-U-4 boundary
    # types `refused ns` — a non-tmpfs scope is never probed.
    "1|[ASK] t72 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"search|blk:x|pie\""
    "1|[ASK] TOOL_REFUSED ns"
    "1|[ASK] t72 emitted="
    # t73 — `search|…|p*e`: the `*?[` glob byte types `refused
    # bad-pattern` at the pattern census BEFORE any scan.
    "1|[ASK] t73 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"search|tmp:assist_mem_notes|p*e\""
    "1|[ASK] TOOL_REFUSED bad-pattern"
    "1|[ASK] t73 emitted="
    # t74 — `seach`→`search` snap: repaired first, then the same
    # ungated exec (repair mints zero authority).
    "1|[ASK] t74 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_REPAIR seach->search"
    "2|[ASK] TOOL_CALL call=\"search|tmp:|pie\""
    "1|[ASK] t74 emitted="
    # t75 — `serach` transposition — the honest dist-2 bound:
    # NO repair mark, NO call row (Prose through, never a mint).
    "1|[ASK] t75 TOOL_EMIT scripted tag="
    "1|[ASK] t75 emitted="
    # t76 — the seq leg: `search|tmp:|pie` + `mem` in ONE
    # emission — TOOL_MULTI seq=2 threads both results.
    "1|[ASK] t76 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_MULTI seq=2"
    "1|[ASK] t76 emitted="
    # t77 — `run … ; search …`: a `search` segment at depth-0
    # types `refused run: verb not allowed` — the dispatchability
    # exclusion BEFORE any gate consult.
    "1|[ASK] t77 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"run touch tmp:askpad ; search tmp: pie\""
    "1|[ASK] TOOL_REFUSED run: verb not allowed"
    "1|[ASK] t77 emitted="
    # t78 — `run … $(search …)`: a `search` inner head inside
    # `$(…)` types the same refusal — the subst census's own
    # exclusion.
    "1|[ASK] t78 TOOL_EMIT scripted tag="
    "1|[ASK] TOOL_CALL call=\"run touch tmp:askpad \$(search tmp: pie)\""
    "1|[ASK] TOOL_REFUSED run: verb not allowed"
    "1|[ASK] t78 emitted="
    "1|[ASK] save bytes="
    "1|[ASK] closed"
    "1|[ASK] emitted="
    "1|[ASK] exit"
    # ── the shell's search legs — the real keystroke path ──
    # `echo beep likes pie > tmp:g26note` + `echo second pie
    # line >> tmp:g26note` — ordinary REPL writes feed the tmpfs
    # fixture the walk/single-file legs read.
    "2|XSCR_RESUME none"
    "1|[SHELL] ask sid="
    "1|[SHELL] cmd=echo"
    "2|[SHELL] cmd=echo"
    # `toolseq '[[tool:search|tmp:g26note|pie]]'` — a READ verb:
    # UNGATED (no TOOL_CONFIRM in the window); the staged rows
    # carry `tmp:g26note:1:` + `tmp:g26note:2:`.
    "1|[SHELL] cmd=toolseq"
    "1|[SHELL] TOOL_EMIT scripted seq="
    "1|[SHELL] TOOL_CALL call=\"search|tmp:g26note|pie\""
    "1|[SHELL] TOOL_EXEC bytes="
    "1|[SHELL] TOOL_SPLICED sid="
    "1|[SHELL] tool done calls="
    # `toolseq '[[tool:search|tmp:|pie]]'` — the bounded walk: the
    # same fixture rows land inside the whole-tmpfs census.
    "2|[SHELL] cmd=toolseq"
    "2|[SHELL] TOOL_EMIT scripted seq="
    "1|[SHELL] TOOL_CALL call=\"search|tmp:|pie\""
    "2|[SHELL] TOOL_EXEC bytes="
    "2|[SHELL] TOOL_SPLICED sid="
    "2|[SHELL] tool done calls="
    # `toolseq '[[tool:search|tmp:g26note|likes pie]]'` — the space
    # needle verbatim.
    "3|[SHELL] cmd=toolseq"
    "3|[SHELL] TOOL_EMIT scripted seq="
    "1|[SHELL] TOOL_CALL call=\"search|tmp:g26note|likes pie\""
    "3|[SHELL] TOOL_EXEC bytes="
    "3|[SHELL] TOOL_SPLICED sid="
    "3|[SHELL] tool done calls="
    # `toolseq '[[tool:search|tmp:g26note|xyzzy]]'` — the miss
    # stages the typed empty read: `no match`, never a refusal.
    "4|[SHELL] cmd=toolseq"
    "4|[SHELL] TOOL_EMIT scripted seq="
    "1|[SHELL] TOOL_CALL call=\"search|tmp:g26note|xyzzy\""
    "4|[SHELL] TOOL_EXEC bytes="
    "4|[SHELL] TOOL_SPLICED sid="
    "4|[SHELL] tool done calls="
    # `toolseq '[[tool:search|blk:x|pie]]'` — `refused ns` typed at
    # the scope census — NO exec rides it.
    "5|[SHELL] cmd=toolseq"
    "5|[SHELL] TOOL_EMIT scripted seq="
    "1|[SHELL] TOOL_CALL call=\"search|blk:x|pie\""
    "1|[SHELL] TOOL_REFUSED ns"
    "5|[SHELL] TOOL_SPLICED sid="
    "5|[SHELL] tool done calls="
    # `toolseq '[[tool:search|tmp:g26note|p*e]]'` — `refused
    # bad-pattern` typed at the pattern census — NO gate, NO exec.
    "6|[SHELL] cmd=toolseq"
    "6|[SHELL] TOOL_EMIT scripted seq="
    "1|[SHELL] TOOL_CALL call=\"search|tmp:g26note|p*e\""
    "1|[SHELL] TOOL_REFUSED bad-pattern"
    "6|[SHELL] TOOL_SPLICED sid="
    "6|[SHELL] tool done calls="
    # `toolseq '[[tool:seach|tmp:g26note|pie]]'` — dist-1 snap:
    # `repaired: seach→search` discloses, then the same ungated
    # exec.
    "7|[SHELL] cmd=toolseq"
    "7|[SHELL] TOOL_EMIT scripted seq="
    "1|[SHELL] TOOL_REPAIR seach->search"
    "2|[SHELL] TOOL_CALL call=\"search|tmp:g26note|pie\""
    "5|[SHELL] TOOL_EXEC bytes="
    "7|[SHELL] TOOL_SPLICED sid="
    "7|[SHELL] tool done calls="
    # `toolseq '[[tool:serach|tmp:|pie]]'` — the honest dist-2
    # bound: NO repair mark, NO call, NO splice (a prose round —
    # the tag mints nothing, `tool done calls=0`).
    "8|[SHELL] cmd=toolseq"
    "8|[SHELL] TOOL_EMIT scripted seq="
    "8|[SHELL] tool done calls="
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
    # The G.26 legs start only after the G.24 set closed.
    "1|[ASK] t67 emitted=|1|[ASK] t68 TOOL_EMIT scripted tag="
    # Repair order is the invariant: the snap disclosure lands
    # BEFORE the repaired call's own row — the typed refusals
    # need no gate marker at all.
    "1|[ASK] TOOL_REPAIR seach->search|2|[ASK] TOOL_CALL call=\"search|tmp:|pie\""
    # ask's session closes before the shell legs begin.
    "1|[ASK] exit|1|[SHELL] cmd=echo"
    # The fixture feeds before the read — both `echo` dispatches
    # precede the first search call.
    "2|[SHELL] cmd=echo|1|[SHELL] cmd=toolseq"
    # The read verbs: NO TOOL_CONFIRM before their exec — the
    # TOOL_CALL directly precedes TOOL_EXEC, the splice closes
    # the leg.
    "1|[SHELL] TOOL_CALL call=\"search|tmp:g26note|pie\"|1|[SHELL] TOOL_EXEC bytes="
    "1|[SHELL] TOOL_EXEC bytes=|1|[SHELL] TOOL_SPLICED sid="
    "1|[SHELL] TOOL_CALL call=\"search|tmp:|pie\"|2|[SHELL] TOOL_EXEC bytes="
    # The ns refusal: call BEFORE refusal — and no exec between
    # them (the scope census types it before any probe).
    "1|[SHELL] TOOL_CALL call=\"search|blk:x|pie\"|1|[SHELL] TOOL_REFUSED ns"
    # The bad-pattern refusal: the glob byte types it at the
    # pattern census.
    "1|[SHELL] TOOL_CALL call=\"search|tmp:g26note|p*e\"|1|[SHELL] TOOL_REFUSED bad-pattern"
    # The snap leg: the REPAIR mark precedes the repaired call.
    "1|[SHELL] TOOL_REPAIR seach->search|2|[SHELL] TOOL_CALL call=\"search|tmp:g26note|pie\""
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

# n-U-2 (U-4): once the console domain's ioport range covers COM1
# the kernel's locked `serial_print` channel diverts to the
# UART_HELD ring — every `[TAG]` marker (`[SHELL] cmd=`, `[ASK]`,
# `irq4`, `[SPAWN]`, `[ASSIST] serv`) is wire-invisible for the
# rest of the session by design (the unclaimed arm is the byte-
# identical evidence path of record; the claimed arm holds for the
# panic dump). The CONSOLE epoch still carries the wire: the
# U3WIRE banner, the `veridian> ` prompt at each re-prompt, the
# RX echo of every sent byte, and the tool-seq RESULT rows (the
# shell's sink con_writes them). Every send gate below rides that
# wire — prompt count for dispatch, `live assistant` (the
# `domains` registry-probe row) for assistant readiness, and the
# row/refusal text itself as the leg evidence.
prompt_count() {
    grep -acF 'veridian>' "$1" 2>/dev/null || true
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
        #    the wire banner lands; it then CLOSES the epoch.
        #    (`irq4 armed` rides SYS_PRINT → held post-claim — U3WIRE
        #    is the console's own wire byte.)
        if wait_marker "$iter_log" "U3WIRE" "$deadline"; then
            printf '\n' >&8
            log "[inject] fed LF to console evidence client (its READ poll closes the epoch fast)"
        fi
        # 2) the boot spine completes before the first prompt — the
        #    `veridian> ` bytes are the wire-visible gate.
        while [[ $(prompt_count "$iter_log") -lt 1 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 3) `help` — smoke the shell alive before the runs.
        printf 'help\n' >&8;  log "[inject] sent: help"
        while [[ $(prompt_count "$iter_log") -lt 2 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 4) `domains` — the assistant registers only after staging +
        #    its evidence legs, minutes at TCG cadence. `[ASSIST]
        #    serv` is held post-claim; the registry-probe row
        #    `live assistant` is the wire-visible readiness
        #    gate.
        printf 'domains\n' >&8;  log "[inject] sent: domains (assistant readiness probe)"
        wait_marker "$iter_log" "live assistant" "$deadline" || exit 0
        while [[ $(prompt_count "$iter_log") -lt 3 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # `live` outruns door registration at TCG cadence — probe
        # with a cheap read verb (`toolseq '[[tool:vars]]'`) until
        # the reply stops being `ask: assistant not registered`.
        probe_base=$(grep -acF 'assistant not registered' "$iter_log" 2>/dev/null || true)
        while [[ $(date +%s) -lt $deadline ]]; do
            printf "toolseq '[[tool:vars]]'\n" >&8
            log "[inject] probe: toolseq '[[tool:vars]]' (assistant door readiness)"
            sleep 45
            # A new not-registered row since the last probe → still
            # staging; keep polling. Anything else means the door
            # served and real legs may start.
            if [[ $(grep -acF 'assistant not registered' "$iter_log" 2>/dev/null || true) -le $probe_base ]]; then
                if grep -acF "toolseq '[[tool:vars]]'" "$iter_log" >/dev/null && [[ $(prompt_count "$iter_log") -ge 3 ]]; then
                    break
                fi
            fi
            probe_base=$(grep -acF 'assistant not registered' "$iter_log" 2>/dev/null || true)
        done
        # 5) `run ask` — the spawned program's seventy-eight legs:
        #    t1..t67 the G.11..G.24 set unchanged; the G.26 search
        #    legs on NoConfirm: t68 file hit, t69 walk, t70 space
        #    needle, t71 no match, t72 refused ns, t73 refused
        #    bad-pattern, t74 seach snap, t75 serach honest dist-2,
        #    t76 seq leg, t77 run;search refused, t78 $(search)
        #    refused. (The ask markers ride SYS_PRINT → held; the
        #    leg verdicts live in the host pins — the prompt's return
        #    is the wire leg evidence.)
        printf 'run ask\n' >&8;  log "[inject] sent: run ask (t1..t78 — the G.26 search legs on NoConfirm)"
        while [[ $(prompt_count "$iter_log") -lt 4 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 6) `echo beep likes pie > tmp:g26note` — an ordinary REPL
        #    write feeds the tmpfs fixture the search legs read.
        printf 'echo beep likes pie > tmp:g26note\n' >&8;  log "[inject] sent: echo beep likes pie > tmp:g26note (fixture feed)"
        while [[ $(prompt_count "$iter_log") -lt 5 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 7) `echo second pie line >> tmp:g26note` — a second line,
        #    so the hit leg prints two rows.
        printf 'echo second pie line >> tmp:g26note\n' >&8;  log "[inject] sent: echo second pie line >> tmp:g26note (fixture append)"
        while [[ $(prompt_count "$iter_log") -lt 6 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 8) `toolseq '[[tool:search|tmp:g26note|pie]]'` — the READ
        #    verb runs UNGATED: the staged rows carry
        #    `tmp:g26note:1:` + `tmp:g26note:2:` on the console wire.
        printf "toolseq \'[[tool:search|tmp:g26note|pie]]\'\n" >&8;  log "[inject] sent: toolseq search file (ungated read)"
        while [[ $(prompt_count "$iter_log") -lt 7 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 1 "tool search|tmp:g26note|pie ok" "$deadline" || exit 0
        # 9) `toolseq '[[tool:search|tmp:|pie]]'` — the bounded dirent
        #    walk: the same fixture rows land inside the whole-
        #    tmpfs census.
        printf "toolseq \'[[tool:search|tmp:|pie]]\'\n" >&8;  log "[inject] sent: toolseq search walk (bounded dirent census)"
        while [[ $(prompt_count "$iter_log") -lt 8 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 10) `toolseq '[[tool:search|tmp:g26note|likes pie]]'` — the
        #     needle's space rides the pipe shape verbatim.
        printf "toolseq \'[[tool:search|tmp:g26note|likes pie]]\'\n" >&8;  log "[inject] sent: toolseq search space-needle"
        while [[ $(prompt_count "$iter_log") -lt 9 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 11) `toolseq '[[tool:search|tmp:g26note|xyzzy]]'` — the miss
        #     stages the typed empty read: `no match`, never a
        #     refusal.
        printf "toolseq \'[[tool:search|tmp:g26note|xyzzy]]\'\n" >&8;  log "[inject] sent: toolseq search miss (no match)"
        while [[ $(prompt_count "$iter_log") -lt 10 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 1 "tool search|tmp:g26note|xyzzy ok" "$deadline" || exit 0
        # 12) `toolseq '[[tool:search|blk:x|pie]]'` — `refused ns`
        #     typed at the scope census: NO probe, NO exec.
        printf "toolseq \'[[tool:search|blk:x|pie]]\'\n" >&8;  log "[inject] sent: toolseq search blk:x (typed ns refusal)"
        while [[ $(prompt_count "$iter_log") -lt 11 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 1 "tool search|blk:x|pie refused" "$deadline" || exit 0
        # 13) `toolseq '[[tool:search|tmp:g26note|p*e]]'` — `refused
        #     bad-pattern` at the pattern census: NO gate, NO exec.
        printf "toolseq \'[[tool:search|tmp:g26note|p*e]]\'\n" >&8;  log "[inject] sent: toolseq search glob needle (typed bad-pattern refusal)"
        while [[ $(prompt_count "$iter_log") -lt 12 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 1 "tool search|tmp:g26note|p*e refused" "$deadline" || exit 0
        # 14) `toolseq '[[tool:seach|tmp:g26note|pie]]'` — the dist-1
        #     snap repairs to `search`, then the same ungated exec —
        #     the `repaired:` disclosure row lands on the wire.
        printf "toolseq \'[[tool:seach|tmp:g26note|pie]]\'\n" >&8;  log "[inject] sent: toolseq seach (snap repair)"
        while [[ $(prompt_count "$iter_log") -lt 13 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_nth_marker "$iter_log" 1 "repaired: seach→search" "$deadline" || exit 0
        # 15) `toolseq '[[tool:serach|tmp:|pie]]'` — the honest dist-2
        #     bound: NO repair mark, NO call (the tag rides through
        #     as prose — never a minted verb).
        printf "toolseq \'[[tool:serach|tmp:|pie]]\'\n" >&8;  log "[inject] sent: toolseq serach (honest dist-2 bound)"
        while [[ $(prompt_count "$iter_log") -lt 14 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 16) honest close — release the epoch, park (not shutdown).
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

    a_ok=0; r_ok=0; b_ok=0; v_ok=0; g_ok=0; c_ok=0; p_ok=0; x_ok=0; t_ok=0; s_ok=0; g26_ok=0; o_ok=0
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
    scan_nth_chain "G26" "$i" "$scan_log" "${CHAIN_G26[@]}" && g26_ok=1 || true
    o_ok=0
    for pair in "${ORDER_PAIRS[@]}"; do
        scan_order_pair "$i" "$scan_log" "$pair" || o_ok=1
    done
    if [[ "$o_ok" -eq 0 ]]; then
        echo "iter${i}_order_pairs=all_honored" >> "$cmd_side"
    else
        echo "iter${i}_order_pairs=broken" >> "$cmd_side"
    fi

    # The G.26 cross-checks — the verdict text between a leg's EMIT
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
    # ── the ask vars legs unchanged (t62..t67 — the set grows,
    # never shrinks) ──
    xc "t62 TOOL_EMIT" 1 'call="vars"' || xc_fails+=("t62-vars-call")
    xc "t62 TOOL_EMIT" 1 "refused confirm-required" || xc_fails+=("t62-confirm-required")
    xc "t65 TOOL_EMIT" 1 "refused vars: bad arg" || xc_fails+=("t65-bad-arg")
    xc "t66 TOOL_EMIT" 1 "repaired: var→vars" || xc_fails+=("t66-snap-disclosure")
    xn "t67 TOOL_EMIT" 1 "TOOL_CALL" || xc_fails+=("t67-call-anyway")
    # ── the ask search legs (NoConfirm — a DOOR verb: the exec
    # runs REAL tmpfs reads console-less, never a gate) ──
    # t68: `search|tmp:assist_mem_notes|pie` → the real exec →
    # the hit row `tmp:assist_mem_notes:1:beep likes pie` lands;
    # NO confirm-required anywhere in the window.
    xc "t68 TOOL_EMIT" 1 'call="search|tmp:assist_mem_notes|pie"' || xc_fails+=("t68-search-call")
    xc "t68 TOOL_EMIT" 1 "TOOL_EXEC" || xc_fails+=("t68-exec")
    xc "t68 TOOL_EMIT" 1 "tmp:assist_mem_notes:1:beep likes pie" || xc_fails+=("t68-hit-row")
    xn "t68 TOOL_EMIT" 1 "confirm-required" || xc_fails+=("t68-gated-anyway")
    xn "t68 TOOL_EMIT" 1 "TOOL_CONFIRM proposed=" || xc_fails+=("t68-proposed-anyway")
    # t69: `search|tmp:|pie` → the bounded walk — the same row
    # lands inside the whole-tmpfs census.
    xc "t69 TOOL_EMIT" 1 'call="search|tmp:|pie"' || xc_fails+=("t69-walk-call")
    xc "t69 TOOL_EMIT" 1 "TOOL_EXEC" || xc_fails+=("t69-exec")
    xc "t69 TOOL_EMIT" 1 "tmp:assist_mem_notes:1:beep likes pie" || xc_fails+=("t69-hit-row")
    xn "t69 TOOL_EMIT" 1 "refused" || xc_fails+=("t69-refused-anyway")
    # t70: `search|tmp:assist_mem_notes|likes pie` → the space
    # needle verbatim.
    xc "t70 TOOL_EMIT" 1 'call="search|tmp:assist_mem_notes|likes pie"' || xc_fails+=("t70-space-call")
    xc "t70 TOOL_EMIT" 1 "tmp:assist_mem_notes:1:beep likes pie" || xc_fails+=("t70-hit-row")
    # t71: `xyzzy` miss → the explicit `no match` empty row —
    # a miss rows nothing, never a refusal.
    xc "t71 TOOL_EMIT" 1 'call="search|tmp:assist_mem_notes|xyzzy"' || xc_fails+=("t71-miss-call")
    xc "t71 TOOL_EMIT" 1 "no match" || xc_fails+=("t71-no-match")
    xn "t71 TOOL_EMIT" 1 "refused" || xc_fails+=("t71-refused-anyway")
    # t72: `search|blk:x|pie` → `refused ns` at the scope census —
    # NO exec, NO probe.
    xc "t72 TOOL_EMIT" 1 'call="search|blk:x|pie"' || xc_fails+=("t72-ns-call")
    xc "t72 TOOL_EMIT" 1 "refused ns" || xc_fails+=("t72-ns")
    xn "t72 TOOL_EMIT" 1 "TOOL_EXEC" || xc_fails+=("t72-exec-anyway")
    # t73: `p*e` glob → `refused bad-pattern` at the pattern
    # census BEFORE any scan.
    xc "t73 TOOL_EMIT" 1 'call="search|tmp:assist_mem_notes|p*e"' || xc_fails+=("t73-glob-call")
    xc "t73 TOOL_EMIT" 1 "refused bad-pattern" || xc_fails+=("t73-bad-pattern")
    xn "t73 TOOL_EMIT" 1 "TOOL_EXEC" || xc_fails+=("t73-exec-anyway")
    # t74: `seach`→`search` — the disclosure names the rewrite,
    # then the ungated exec's walk rows.
    xc "t74 TOOL_EMIT" 1 "repaired: seach→search" || xc_fails+=("t74-snap-disclosure")
    xc "t74 TOOL_EMIT" 1 'call="search|tmp:|pie"' || xc_fails+=("t74-search-call")
    xc "t74 TOOL_EMIT" 1 "TOOL_EXEC" || xc_fails+=("t74-exec")
    # t75: `serach` — the honest dist-2 bound: NO repair
    # disclosure, NO TOOL_REPAIR mark, NO call row.
    xn "t75 TOOL_EMIT" 1 "repaired:" || xc_fails+=("t75-repaired-anyway")
    xn "t75 TOOL_EMIT" 1 "TOOL_REPAIR" || xc_fails+=("t75-repair-mark")
    xn "t75 TOOL_EMIT" 1 "TOOL_CALL" || xc_fails+=("t75-call-anyway")
    # t76: the seq leg — `search|tmp:|pie` + `mem` in ONE
    # emission: seq=2, both results spliced (the walk's hit row
    # lands ahead of the memsearch census).
    xc "t76 TOOL_EMIT" 1 "TOOL_MULTI seq=2" || xc_fails+=("t76-multi")
    xc "t76 TOOL_EMIT" 1 'call="search|tmp:|pie"' || xc_fails+=("t76-search-call")
    xc "t76 TOOL_EMIT" 1 'call="mem"' || xc_fails+=("t76-mem-call")
    xc "t76 TOOL_EMIT" 1 "tmp:assist_mem_notes:1:beep likes pie" || xc_fails+=("t76-hit-row")
    # t77: `run … ; search …` — a `search` segment at depth-0
    # types `refused run: verb not allowed` — the dispatchability
    # exclusion BEFORE any gate consult.
    xc "t77 TOOL_EMIT" 1 'call="run touch tmp:askpad ; search tmp: pie"' || xc_fails+=("t77-run-call")
    xc "t77 TOOL_EMIT" 1 "refused run: verb not allowed" || xc_fails+=("t77-verb-not-allowed")
    xn "t77 TOOL_EMIT" 1 "TOOL_CONFIRM proposed=" || xc_fails+=("t77-proposed-anyway")
    # t78: `run … $(search …)` — a `search` inner head inside
    # `$(…)` types the same refusal — the subst census's own
    # exclusion.
    xc "t78 TOOL_EMIT" 1 "refused run: verb not allowed" || xc_fails+=("t78-verb-not-allowed")
    xn "t78 TOOL_EMIT" 1 "TOOL_CONFIRM proposed=" || xc_fails+=("t78-proposed-anyway")
    # ── the shell's search legs — the fixture feed + the read arm ──
    # `search|tmp:g26note|pie`: UNGATED — TOOL_CALL, TOOL_EXEC,
    # the staged rows carry `tmp:g26note:1:` + `tmp:g26note:2:`,
    # and NO TOOL_CONFIRM anywhere in the window.
    xc 'seq="[[tool:search|tmp:g26note|pie]]"' 1 "TOOL_EXEC bytes=" || xc_fails+=("shell-file-exec")
    xc 'seq="[[tool:search|tmp:g26note|pie]]"' 1 "tmp:g26note:1:beep likes pie" || xc_fails+=("shell-file-row1")
    xc 'seq="[[tool:search|tmp:g26note|pie]]"' 1 "tmp:g26note:2:second pie line" || xc_fails+=("shell-file-row2")
    xn 'seq="[[tool:search|tmp:g26note|pie]]"' 1 "TOOL_CONFIRM" || xc_fails+=("shell-file-proposed-anyway")
    xn 'seq="[[tool:search|tmp:g26note|pie]]"' 1 "refused" || xc_fails+=("shell-file-refused-anyway")
    # `search|tmp:|pie`: the bounded walk — the fixture rows land
    # inside the whole-tmpfs census.
    xc 'seq="[[tool:search|tmp:|pie]]"' 1 "TOOL_EXEC bytes=" || xc_fails+=("shell-walk-exec")
    xc 'seq="[[tool:search|tmp:|pie]]"' 1 "tmp:g26note:1:beep likes pie" || xc_fails+=("shell-walk-row1")
    xn 'seq="[[tool:search|tmp:|pie]]"' 1 "TOOL_CONFIRM" || xc_fails+=("shell-walk-proposed-anyway")
    xn 'seq="[[tool:search|tmp:|pie]]"' 1 "refused" || xc_fails+=("shell-walk-refused-anyway")
    # `search|tmp:g26note|likes pie`: the space needle verbatim —
    # line 1 only.
    xc 'seq="[[tool:search|tmp:g26note|likes pie]]"' 1 "TOOL_EXEC bytes=" || xc_fails+=("shell-space-exec")
    xc 'seq="[[tool:search|tmp:g26note|likes pie]]"' 1 "tmp:g26note:1:beep likes pie" || xc_fails+=("shell-space-row1")
    xn 'seq="[[tool:search|tmp:g26note|likes pie]]"' 1 "tmp:g26note:2:" || xc_fails+=("shell-space-row2-anyway")
    xn 'seq="[[tool:search|tmp:g26note|likes pie]]"' 1 "refused" || xc_fails+=("shell-space-refused-anyway")
    # `search|tmp:g26note|xyzzy`: the miss — the typed empty read:
    # `no match`, never a refusal.
    xc 'seq="[[tool:search|tmp:g26note|xyzzy]]"' 1 "TOOL_EXEC bytes=" || xc_fails+=("shell-miss-exec")
    xc 'seq="[[tool:search|tmp:g26note|xyzzy]]"' 1 "no match" || xc_fails+=("shell-miss-no-match")
    xn 'seq="[[tool:search|tmp:g26note|xyzzy]]"' 1 "tmp:g26note:" || xc_fails+=("shell-miss-row-anyway")
    xn 'seq="[[tool:search|tmp:g26note|xyzzy]]"' 1 "refused" || xc_fails+=("shell-miss-refused-anyway")
    # `search|blk:x|pie`: `refused ns` typed at the scope census —
    # NO exec, NO probe.
    xc 'seq="[[tool:search|blk:x|pie]]"' 1 "refused ns" || xc_fails+=("shell-ns-refused")
    xn 'seq="[[tool:search|blk:x|pie]]"' 1 "TOOL_CONFIRM proposed=" || xc_fails+=("shell-ns-proposed-anyway")
    xn 'seq="[[tool:search|blk:x|pie]]"' 1 "TOOL_EXEC" || xc_fails+=("shell-ns-exec-anyway")
    # `search|tmp:g26note|p*e`: `refused bad-pattern` at the
    # pattern census — NO gate, NO exec.
    xc 'seq="[[tool:search|tmp:g26note|p*e]]"' 1 "refused bad-pattern" || xc_fails+=("shell-glob-refused")
    xn 'seq="[[tool:search|tmp:g26note|p*e]]"' 1 "TOOL_CONFIRM proposed=" || xc_fails+=("shell-glob-proposed-anyway")
    xn 'seq="[[tool:search|tmp:g26note|p*e]]"' 1 "TOOL_EXEC" || xc_fails+=("shell-glob-exec-anyway")
    # `seach`: the dist-1 snap discloses `repaired: seach→search`
    # then the same ungated exec stages the hit rows.
    xc 'seq="[[tool:seach|tmp:g26note|pie]]"' 1 "repaired: seach→search" || xc_fails+=("shell-snap-disclosure")
    xc 'seq="[[tool:seach|tmp:g26note|pie]]"' 1 "TOOL_EXEC bytes=" || xc_fails+=("shell-snap-exec")
    xc 'seq="[[tool:seach|tmp:g26note|pie]]"' 1 "tmp:g26note:1:beep likes pie" || xc_fails+=("shell-snap-row1")
    # `serach`: the honest dist-2 bound — NO repair disclosure,
    # NO TOOL_CALL, NO TOOL_EXEC (prose through).
    xn 'seq="[[tool:serach|tmp:|pie]]"' 1 "repaired:" || xc_fails+=("shell-serach-repaired-anyway")
    xn 'seq="[[tool:serach|tmp:|pie]]"' 1 "TOOL_CALL" || xc_fails+=("shell-serach-call-anyway")
    xn 'seq="[[tool:serach|tmp:|pie]]"' 1 "TOOL_EXEC" || xc_fails+=("shell-serach-exec-anyway")
    [[ "${#xc_fails[@]}" -eq 0 ]] && xc_ok=1
    echo "iter${i}_g26_crosscheck=$([[ "$xc_ok" -eq 1 ]] && echo matched || echo "missed:${xc_fails[*]}")" >> "$cmd_side"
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
    for detail in "[ASK] sid=" "[ASK] t1 emitted=" "[ASK] t48 emitted=" "[ASK] t56 emitted=" "[ASK] t61 emitted=" "[ASK] t67 emitted=" "[ASK] t68 emitted=" "[ASK] t72 emitted=" "[ASK] t73 emitted=" "[ASK] t74 emitted=" "[ASK] t75 emitted=" "[ASK] t78 emitted=" "[ASK] TOOL_CALL call=\"search" "[ASK] TOOL_EXEC bytes=" "[ASK] TOOL_REFUSED ns" "[ASK] TOOL_REFUSED bad-pattern" "[ASK] TOOL_REFUSED run: verb not allowed" "[ASK] TOOL_REPAIR seach->search" "[ASK] TOOL_MULTI seq=" "[ASK] save bytes=" "[ASK] emitted=" "[SHELL] cmd=echo" "[SHELL] TOOL_EMIT scripted seq=" "[SHELL] TOOL_CALL call=\"search" "[SHELL] TOOL_EXEC bytes=" "[SHELL] TOOL_REPAIR seach->search" "[SHELL] TOOL_REFUSED ns" "[SHELL] TOOL_REFUSED bad-pattern" "tmp:g26note:1:beep likes pie" "tmp:g26note:2:second pie line" "[SHELL] TOOL_SPLICED sid=" "[SHELL] tool done calls=" "XSCR_RESUME none" "XSCR_SAVE sid=" "[TMPFS] serving door=97"; do
        line="$(grep -anF "$detail" "$scan_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done
    # Count-pinned evidence: the tool-convention marker census — how
    # many parsed calls ran, how many refusals, the gate verdicts,
    # the splice count, and the G.26 recall census (call shapes per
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
    # reached, each typed refusal class. G.26 adds ZERO proposals —
    # the read verb never gates.
    echo "iter${i}_g26_confirm_shown=$(grep -acF 'TOOL_CONFIRM proposed=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_confirm_approve=$(grep -acF 'TOOL_CONFIRM verdict=approve' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_confirm_deny=$(grep -acF 'TOOL_CONFIRM verdict=deny' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_confirm_nopath=$(grep -acF 'TOOL_CONFIRM verdict=no-path' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_refused_required=$(grep -acF 'TOOL_REFUSED confirm-required' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_refused_denied=$(grep -acF 'TOOL_REFUSED confirm-denied' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_refused_bound=$(grep -acF 'TOOL_REFUSED run-bound' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_refused_unsupported=$(grep -acF 'TOOL_REFUSED tool-unsupported' "$scan_log" || true)" >> "$cmd_side"
    # The history census rides along unchanged — the G.23 legs
    # still run in the ask set (the set grows, never shrinks).
    echo "iter${i}_g26_ask_history_calls=$(grep -acF '[ASK] TOOL_CALL call="history' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_history_rows=$(grep -acF 'history_rows=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_refused_history_bad_arg=$(grep -acF 'TOOL_REFUSED history: bad arg' "$scan_log" || true)" >> "$cmd_side"
    # The vars census rides along unchanged — the G.24 legs still
    # run in the ask set (the set grows, never shrinks).
    echo "iter${i}_g26_ask_vars_calls=$(grep -acF '[ASK] TOOL_CALL call="vars' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_vars_rows=$(grep -acF 'vars_rows=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_refused_vars_bad_arg=$(grep -acF 'TOOL_REFUSED vars: bad arg' "$scan_log" || true)" >> "$cmd_side"
    # The tmpfs-read census — the lane's own marker classes:
    # parsed search calls per direction and per scope/needle
    # shape, the typed ns/bad-pattern/verb-not-allowed refusals,
    # the snap count, the multi-seq leg, the fixture feed.
    echo "iter${i}_g26_ask_search_calls=$(grep -acF '[ASK] TOOL_CALL call="search' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_shell_search_calls=$(grep -acF '[SHELL] TOOL_CALL call="search' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_search_file_calls=$(grep -acF 'call="search|tmp:g26note|pie"' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_search_walk_calls=$(grep -acF 'call="search|tmp:|pie"' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_search_space_calls=$(grep -acF 'call="search|tmp:g26note|likes pie"' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_search_miss_calls=$(grep -acF 'call="search|tmp:g26note|xyzzy"' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_search_ns_calls=$(grep -acF 'call="search|blk:x|pie"' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_search_glob_calls=$(grep -acF 'call="search|tmp:g26note|p*e"' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_hit_rows=$(grep -acF 'tmp:g26note:1:beep likes pie' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_no_match=$(grep -acF 'no match' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_refused_ns=$(grep -acF 'TOOL_REFUSED ns' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_refused_bad_pattern=$(grep -acF 'TOOL_REFUSED bad-pattern' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_refused_verb_not_allowed=$(grep -acF 'TOOL_REFUSED run: verb not allowed' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_repair_snap=$(grep -acF 'repaired: seach→search' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_repair_mark=$(grep -acF 'TOOL_REPAIR seach->search' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_multi_seq2=$(grep -acF 'TOOL_MULTI seq=2' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_echo_feed=$(grep -acF '[SHELL] cmd=echo' "$scan_log" || true)" >> "$cmd_side"
    # The wire census (post-U-4): SYS_PRINT rows are UART_HELD, so
    # the console-wire `tool <call> ok|refused` acks + the
    # `repaired:` disclosure + the send echoes are the evidence
    # that actually lands — count them separately, honestly.
    echo "iter${i}_wire_ack_file=$(grep -acF 'tool search|tmp:g26note|pie ok' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_wire_ack_walk=$(grep -acF 'tool search|tmp:|pie ok' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_wire_ack_space=$(grep -acF 'tool search|tmp:g26note|likes pie ok' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_wire_ack_miss=$(grep -acF 'tool search|tmp:g26note|xyzzy ok' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_wire_ack_ns=$(grep -acF 'tool search|blk:x|pie refused' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_wire_ack_glob=$(grep -acF 'tool search|tmp:g26note|p*e refused' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_wire_ack_serach=$(grep -acF 'tool serach|tmp:|pie' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_wire_repaired=$(grep -acF 'repaired: seach→search' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_wire_echo_fixture=$(grep -acF 'wrote 15 bytes to tmp:g26note' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_wire_echo_append=$(grep -acF 'appended 16 bytes to tmp:g26note' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_wire_ask_spawn=$(grep -acF 'spawned ask pid=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_wire_live_assistant=$(grep -acF 'live assistant' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_wire_not_registered=$(grep -acF 'assistant not registered' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_wire_prompts=$(grep -acF 'veridian>' "$scan_log" || true)" >> "$cmd_side"
    # The repair census — the ladder's own marker classes still
    # pinned under the new member.
    echo "iter${i}_g26_repair_marks=$(grep -acF 'TOOL_REPAIR ' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_repair_fold=$(grep -acF 'repaired: LS→ls' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_repair_snapall=$(grep -acF 'repaired: memseach→memsearch' "$scan_log" || true)" >> "$cmd_side"
    # The G.22 script census rides along unchanged — its legs still
    # run (the set grows, never shrinks).
    echo "iter${i}_g26_ask_script_calls=$(grep -acF '[ASK] TOOL_CALL call="script|' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_refused_script_lines=$(grep -acF 'refused script: lines' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_ask_t61_count=$(grep -acF '[ASK] t61 emitted=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_g26_ask_t67_count=$(grep -acF '[ASK] t67 emitted=' "$scan_log" || true)" >> "$cmd_side"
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
        if [[ "$a_ok" -eq 1 && "$r_ok" -eq 1 && "$b_ok" -eq 1 && "$v_ok" -eq 1 && "$g_ok" -eq 1 && "$c_ok" -eq 1 && "$p_ok" -eq 1 && "$x_ok" -eq 1 && "$t_ok" -eq 1 && "$s_ok" -eq 1 && "$g26_ok" -eq 1 && "$o_ok" -eq 0 ]]; then
            echo "iter${i}_marker_chains=all_present_in_order"
        else
            echo "iter${i}_marker_chains=BROKEN"
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status chains=$([[ $a_ok -eq 1 ]] && echo -n A || echo -n 'A!')$([[ $r_ok -eq 1 ]] && echo -n R || echo -n 'R!')$([[ $b_ok -eq 1 ]] && echo -n B || echo -n 'B!')$([[ $v_ok -eq 1 ]] && echo -n V || echo -n 'V!')$([[ $g_ok -eq 1 ]] && echo -n G || echo -n 'G!')$([[ $c_ok -eq 1 ]] && echo -n C || echo -n 'C!')$([[ $p_ok -eq 1 ]] && echo -n P || echo -n 'P!')$([[ $x_ok -eq 1 ]] && echo -n X || echo -n 'X!')$([[ $t_ok -eq 1 ]] && echo -n T || echo -n 'T!')$([[ $s_ok -eq 1 ]] && echo -n S || echo -n 'S!')$([[ $g26_ok -eq 1 ]] && echo -n G26 || echo -n 'G26!')$([[ $o_ok -eq 0 ]] && echo -n O || echo -n 'O!') log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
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
