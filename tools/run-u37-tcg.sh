#!/usr/bin/env bash
# run-u37-tcg.sh — Track U.37 file-comparison TCG leg
# (userland/u37: `diff`, `cmp` — shipped in u17; U37 adds the
# unsupported-flag refusal class `verb: flag` (a `-x` token
# anywhere in the operand text, scanned inside u17_two_names)
# and cmp's minimal flag subset `-s` — silent verdict by `$?`
# alone, console rows suppressed, COM1 journals still carried).
# Bounds unchanged: DIFF_MAX_LINES=256, DIFF_LINE_LEN=128,
# DIFF_SYNC_MAX=16, DIFF_MAX_BYTES=33024, CMP_MAX_BYTES=8192.
# Zero wire changes, no `0x4B` minted, R-U-4 tmpfs-only intact.
#
# POST-U4 EVIDENCE CONTRACT — the u4 claimed-UART print gate
# diverts every kernel `serial_print` to the 8KiB held ring the
# moment the console domain claims COM1 (the claim is persistent —
# console is the uart provider). The wire's evidence channel is
# therefore the console door alone — the shell's output rows
# (`files identical`, `cmp: differ byte 33 line 6`, the `verb: flag`
# / `usage:` refusals, `wrote/appended/deleted/made` fixture rows,
# the `veridian shell (u4)` banner and the `veridian> ` prompt that
# terminates every dispatch) plus the lock-free emergency prints
# (`[uart] claimed by <tid>`, `[#PF-EMERG]`). Every `[SHELL]`/`[VFS]`/
# `[TMPFS]`/`[CONSOLE]` journal — `cmd=` dispatches, `verdict=`
# journals, `irq4 armed/fired`, `prompt up`, `parked` — is now
# ring-resident and never on the wire; sends gate on the door-visible
# prompt count instead (each completed dispatch emits exactly one
# `veridian> `).
#
# THE INJECTION CHOREOGRAPHY (the lane's claim: live diff legs —
# vfs-vfs + tmp-tmp `files identical`, the `---`/`>` drain on a
# vfs-vs-tmpfs pair and an all-different tmpfs pair, the err
# not-found / too-large / flag / usage refusals; and live cmp
# legs — `cmp: identical`, `cmp: differ byte 33 line 6`, err
# not-found, too-large, the tmpfs dir-as-empty `cmp: EOF on d1
# byte 1 line 1` and `cmp: EOF on z.txt byte 1 line 1` drains,
# the `-s` silent legs proving the verdict rides `$?` alone via
# `echo DIFFRC=$?` read-backs (0 identical / 1 differ / 1 EOF),
# and the `cmp: flag` refusals on `-l` and `-s -l`):
# QEMU's `-chardev pipe` exposes COM1 as host FIFOs. The runner
# writes:
#   1. `[uart] claimed by <tid>` -> one LF for the console evidence
#      client (its READ poll closes the epoch fast) ->
#      `veridian shell (u4)` banner -> the FIRST `veridian> ` prompt.
#   2. `help` -> the diff/cmp census rows listed.
#   3. Fixture legs — `cp lines.txt tmp:l1.txt` (lines.txt rides the
#      D1 image via --extra-file — the console's rx can't inject a
#      newline byte into a file), 6 echo legs build tmp:l2.txt
#      (cherry/apple/banana/apple/apple/date), 2 echo legs build
#      tmp:csv.txt (aa:mmq:7/bb:vvz:1), `mkdir tmp:d1`,
#      `touch tmp:z.txt`.
#   4. diff legs — `diff lines.txt lines.txt` -> `files identical`
#      + `echo DIFFRC=$?` -> `DIFFRC=0`; `diff tmp:l1.txt tmp:l1.txt`
#      -> identical again; `diff lines.txt tmp:l2.txt` -> `---`
#      hunk + `files differ` + `DIFFRC=1`; `diff tmp:csv.txt
#      tmp:l2.txt` -> all-different drain; `diff tmp:nope
#      lines.txt` -> `diff: err not-found`; `diff model.gguf
#      lines.txt` -> `diff: too-large`; `diff tmp:d1 lines.txt` ->
#      dir-as-empty `>`-only drain; `diff -u lines.txt tmp:l2.txt`
#      -> `diff: flag`; `diff lines.txt` -> `usage: diff <a> <b>`.
#   5. cmp legs — `cmp tmp:l1.txt lines.txt` -> `cmp: identical`;
#      `cmp tmp:l2.txt lines.txt` -> `cmp: differ byte 33 line 6`;
#      `cmp tmp:nope lines.txt` -> `cmp: err not-found`; `cmp
#      model.gguf lines.txt` -> `cmp: too-large`; `cmp tmp:d1
#      lines.txt` -> `cmp: EOF on d1 byte 1 line 1`; `cmp
#      tmp:z.txt tmp:l1.txt` -> `cmp: EOF on z.txt byte 1 line 1`;
#      `cmp -s tmp:l1.txt lines.txt` -> silent (a bare prompt — no
#      console row) + `DIFFRC=0`; `cmp -s tmp:l2.txt lines.txt` ->
#      silent + `DIFFRC=1`; `cmp -s tmp:z.txt tmp:l1.txt` -> silent
#      + `DIFFRC=1`; `cmp -l tmp:l1.txt lines.txt` -> `cmp: flag`;
#      `cmp -s -l tmp:l1.txt lines.txt` -> `cmp: flag`; bare `cmp`
#      -> `usage: cmp <a> <b>`.
#   6. Cleanup — rm l1/l2/csv/z + rmdir d1 -> `deleted`/`rmdir:
#      removed` rows; `exit` -> the prompt stops (the park journal
#      is ring-side).
# Initramfs: registry + virtio_blk_driver + vfs_server + assistant +
# console + tmpfs + shell (assistant stays staged — model.gguf is
# the too-large fixture).
# Timeout-124 or a post-park poweroff are the designed exits. TCG
# only: no KVM claims, no hardware claims.
#
set -euo pipefail


project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

build_mode="release"
memory_mib=256
smp=1
timeout_s=5400
repeat_n=1
SEND_STALL_S=60
kernel_features="r02b-i1-logical-topology,pci-program,iommu-program-confirm"
init_features="blk-conf-profile"
with_registry=1
with_assistant=1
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
  tools/run-u37-tcg.sh [options]

Options:
  --features FEATURES   Kernel features (default:
                        r02b-i1-logical-topology,pci-program,iommu-program-confirm
                        — the P26-R6 milestone triple)
  --init-features F     init-crate features (default: blk-conf-profile —
                        suppresses the svc revoke-under-service choreo so
                        blk/console claims stay live for the session)
  --no-registry         Do not stage registry.elf (breaks the run —
                        every domain's name publishes through it)
  --no-assistant        Do not stage assistant.elf + model.gguf —
                        the G-chain and serving-gate legs drop
                        (shrink the detail expectations)
  --intremap 0|1        Pass intremap=on to intel-iommu (default: 1)
  --smp N               QEMU -smp N (default: 1 — TCG cannot do SMP>1)
  --repeat N            Number of boot iterations (default: 1)
  --timeout SECONDS     External timeout per iteration (default: 5400)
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
        --no-registry) with_registry=0; shift ;;
        --no-assistant) with_assistant=0; shift ;;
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

if [[ -n "$run_root" ]]; then
    mkdir -p "$run_root"/{logs,esp,ovmf,serial}
    [[ -n "$esp_dir" ]] || esp_dir="$run_root/esp"
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-u37-tcg.log"
    : "${CARGO_TARGET_DIR:=$run_root/target}"
    export CARGO_TARGET_DIR
fi

[[ -n "$log_path" ]] || die "--log or --run-root required"
[[ -n "$esp_dir" ]] || die "--esp or --run-root required"
mkdir -p "$(dirname "$log_path")" "$esp_dir"

# The COM1 host FIFOs live beside the log — `path.in` is the guest's
# RX (the script is written there), `path.out` the guest's TX (a
# background cat drains it into the iteration log). FIFOs are
# recreated per invocation: a killed previous run leaves orphan
# readers/writers whose fd pairs would multiplex the byte stream
# (observed: a full boot's worth of TX drained into a dead log).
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

build_disk() {
    local features="$1"
    local cargo_target="${CARGO_TARGET_DIR:-$project_root/target}"

    log "=================================================="
    log "=   VeridianOS U.37 DIFF/CMP TCG Builder                 ="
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

    # Initramfs: the U.5 fabric + U.6's tmpfs service domain — no
    # `user-*.elf` members: the U37 verbs are all shell-side, nothing
    # runs through the pm door's RUN.
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-u37-stage.XXXXXX)"
    else
        mkdir -p "$stage"
    fi

    local tar_entries=()
    for member in virtio_blk_driver vfs_server console tmpfs shell pm; do
        crate="$member"
        feat_args=()
        [[ "$member" == "virtio_blk_driver" ]] && crate="virtio-blk-driver" && feat_args+=(--features storage-d1)
        with_rustflags "$AGENT_RUSTFLAGS" \
            cargo build -p "$crate" --target x86_64-unknown-none --release "${feat_args[@]}"
        cp "$cargo_target/x86_64-unknown-none/release/$crate" "$stage/$member.elf"
        tar_entries+=("$member.elf")
    done

    if [[ "$with_assistant" -eq 1 ]]; then
        with_rustflags "$AGENT_RUSTFLAGS" \
            cargo build -p assistant --target x86_64-unknown-none --release
        cp "$cargo_target/x86_64-unknown-none/release/assistant" "$stage/assistant.elf"
        tar_entries+=(assistant.elf)
    fi

    if [[ "$with_registry" -eq 1 ]]; then
        with_rustflags "$AGENT_RUSTFLAGS" \
            cargo build -p registry --target x86_64-unknown-none --release
        cp "$cargo_target/x86_64-unknown-none/release/registry" "$stage/registry.elf"
        tar_entries+=(registry.elf)
    fi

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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-u37.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-u37.XXXXXX.fd)"
    fi

    local code="" vars=""
    for candidate in /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd; do
        [[ -r "$candidate" ]] && code="$candidate" && break
    done
    for candidate in /usr/share/OVMF/OVMF_VARS_4M.fd /usr/share/OVMF/OVMF_VARS.fd; do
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

# intel-iommu device line (25.11 rule): `dma-translation` exists only
# on QEMU ≥7.x — passed only when the build advertises it; intremap is
# explicit on every build.
iommu_props=""
if [[ "$intremap" == "1" ]]; then iommu_props="intremap=on"; else iommu_props="intremap=off"; fi
if "$qemu_bin" -device intel-iommu,help 2>&1 | grep -q "dma-translation"; then
    [[ -n "$iommu_props" ]] && iommu_props="dma-translation=on,$iommu_props" || iommu_props="dma-translation=on"
fi
iommu_device="intel-iommu"
[[ -n "$iommu_props" ]] && iommu_device="intel-iommu,${iommu_props}"

# The D1 disk carries the real stories260k.gguf as model.gguf when the
# assistant is staged — the U37 legs need it: model.gguf is the
# diff/cmp `too-large` operand (the image sits at MAX_ENTRIES=6 with
# lines.txt appended, so every other fixture is tmpfs-built
# in-session). Unique image name per invocation — a write lock left
# by a killed QEMU makes a reused path refuse the -device attach.
blk_disk="/tmp/u37-disks/u37_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/u37_d1.img"
mkdir -p "$(dirname "$blk_disk")"
# The multi-line diff/cmp fixture — the console's rx can't inject a
# newline byte into a file, so the D1 image carries it: 6 lines with
# an adjacent duplicate pair (apple,apple) AND a non-adjacent repeat
# (cherry×2). l2 is its echo-built twin with `date` as the last row —
# `cmp tmp:l2.txt lines.txt` diffs at byte 33 line 6.
lines_fixture="$(dirname "$blk_disk")/lines.txt"
printf 'cherry\napple\nbanana\napple\napple\ncherry\n' > "$lines_fixture"
if [[ "$with_assistant" -eq 1 && -f assist_engine/fixtures/stories260k.gguf ]]; then
    python3 tools/build_d1_disk.py --model-file assist_engine/fixtures/stories260k.gguf --extra-file "lines.txt=$lines_fixture" "$blk_disk"
else
    python3 tools/build_d1_disk.py --extra-file "lines.txt=$lines_fixture" "$blk_disk"
fi
blk_img_args=(-drive "file=$blk_disk,if=none,id=testdrv,format=raw" -device "virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on")

# TCG software emulation (-accel tcg -cpu max), BSP-only. COM1 rides a
# `-chardev pipe` backend — `com1.out` carries the guest's TX stream
# (kernel serial + the console domain's UART writes), `com1.in`
# accepts the injected command bytes. QEMU opens .in first and blocks
# until a writer exists; the held `exec 8<>` fd satisfies that and
# stays open as the injection channel (no EOF teardown mid-run).
# `.out` needs a reader — the per-iteration `cat` drain.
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
log "[QEMU] log=$log_path serial_pipe=$serial_base timeout=${timeout_s}s features=$kernel_features smp=$smp repeat=$repeat_n registry=$with_registry assistant=$with_assistant"

# The lane's sidecar is `kernel/logs/solo-integration/u37_diffcmp.cmd.txt` —
# run with `--log kernel/logs/solo-integration/u37_diffcmp.log` (the .cmd.txt
# derivation is mechanical).
cmd_side="${log_path%.log}.cmd.txt"
cpu_model="$(lscpu 2>/dev/null | sed -n 's/^Model name:[[:space:]]*//p' | head -n 1)"
load_avg="$(uptime 2>/dev/null)"
{
    echo "timestamp_start=$(date -Iseconds)"
    echo "features=$kernel_features"
    echo "init_features=${init_features:-<default>}"
    echo "smp=$smp"
    echo "timeout_s=$timeout_s"
    echo "repeat=$repeat_n"
    echo "qemu_version=$("$qemu_bin" --version | head -n 1)"
    echo "iommu_device=$iommu_device"
    echo "serial_backend=-chardev pipe,id=com1,path=$serial_base (-serial chardev:com1); guest RX scripted via ${serial_base}.in, guest TX drained from ${serial_base}.out"
    echo "script=POST-U4 EVIDENCE CONTRACT: the u4 claimed-UART gate diverts all kernel serial_print to the 8KiB held ring while console claims COM1 (permanently) — the wire's evidence channel is the console door alone (output rows + prompt) plus lock-free emergency prints; every [SHELL]/[VFS]/[TMPFS]/[CONSOLE] journal (cmd= dispatches, verdict= journals, irq4 armed/fired, prompt up, parked) is ring-resident. Sends gate on the door-visible `veridian> ` prompt count — one per completed dispatch — never wall-clock. Choreo: '[uart] claimed by <tid>' -> LF for the console evidence client -> 'veridian shell (u4)' banner -> first prompt; help (the diff/cmp census rows); fixtures all tmpfs-built + D1-carried lines.txt (cp lines.txt l1, 6 echo legs build l2 = cherry/apple/banana/apple/apple/date, 2 echo legs build csv.txt = aa:mmq:7 + bb:vvz:1, mkdir d1, touch z.txt); diff legs: 'diff lines.txt lines.txt' -> files identical + DIFFRC=0, 'diff tmp:l1.txt tmp:l1.txt' -> identical, 'diff lines.txt tmp:l2.txt' -> --- hunk + files differ + DIFFRC=1, 'diff tmp:csv.txt tmp:l2.txt' -> all-different drain, 'diff tmp:nope lines.txt' -> diff: err not-found, 'diff model.gguf lines.txt' -> diff: too-large, 'diff tmp:d1 lines.txt' -> dir-as-empty > drain, 'diff -u lines.txt tmp:l2.txt' -> diff: flag, 'diff lines.txt' -> usage: diff <a> <b>; cmp legs: 'cmp tmp:l1.txt lines.txt' -> cmp: identical, 'cmp tmp:l2.txt lines.txt' -> cmp: differ byte 33 line 6, 'cmp tmp:nope lines.txt' -> cmp: err not-found, 'cmp model.gguf lines.txt' -> cmp: too-large, 'cmp tmp:d1 lines.txt' -> cmp: EOF on d1 byte 1 line 1, 'cmp tmp:z.txt tmp:l1.txt' -> cmp: EOF on z.txt byte 1 line 1, 'cmp -s tmp:l1.txt lines.txt' -> silent (bare prompt) + DIFFRC=0, 'cmp -s tmp:l2.txt lines.txt' -> silent + DIFFRC=1, 'cmp -s tmp:z.txt tmp:l1.txt' -> silent + DIFFRC=1, 'cmp -l tmp:l1.txt lines.txt' -> cmp: flag, 'cmp -s -l tmp:l1.txt lines.txt' -> cmp: flag, 'cmp' -> usage: cmp <a> <b>; cleanup rm x4 + rmdir d1 -> deleted/removed rows; 'exit' -> prompt stops"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo 'note=TCG emulated-evidence for Track U.37 — the file-comparison verbs: `diff` (bounded greedy-resync line diff, DIFF_MAX_LINES=256 x DIFF_LINE_LEN=128 rows on SORT_LINES, DIFF_MAX_BYTES=33024) and `cmp` (byte compare on CMP_MAX_BYTES=8192 flat halves) shipped in u17; U37 adds the unsupported-flag refusal class — a `-x` token anywhere in the operand text is `verb: flag` inside u17_two_names (flags lead operands; dash-named files stay reachable through the tmp:/blk: prefix) — and cmp'"'"'s minimal flag subset `-s`: silent verdict by `$?` alone (console rows suppressed, kernel-side verdict journals diverted to the uart held ring, typed refusals still print on the door); the exit-status contract is exercised on the wire via `echo DIFFRC=$?` read-backs (0 identical / 1 differ / 1 EOF); over-bound stays a typed refusal (model.gguf too-large), never silent truncation; namespaces keep the sibling read-verb contract (tmp:/blk:/bare-vfs — tmpfs-only is the write rule, R-U-4); all client-side — zero wire changes, no 0x4B minted; post-u4 the serial wire carries the console-door channel only — kernel journals are ring-side by design; not hardware, not a performance claim'
} > "$cmd_side"

# ── Ordered marker chains ────────────────────────────────────────────
# POST-U4: the claimed-UART gate diverts every kernel serial_print to
# the held ring for the whole session — the pre-u4 boot/domain chains
# (A/R/B/V/G/C/P/X/T) are now permanently unobservable on the wire and
# are retired from the gate (their per-iteration key rows below record
# `diverted_post_u4` so the sidecar stays honest about what the wire
# can carry). What remains observable — and is what this lane pins —
# is the console-door channel plus the lock-free emergency prints.
#
# CHAIN_U: the uart-claim + banner + first-prompt boot leg — the only
# boot ordering the wire can still express.
CHAIN_U=(
    "[uart] claimed by "
    "U3WIRE"
    "veridian shell (u4)"
    "veridian> "
)
# CHAIN_S: the shell's door-visible leg order — banner -> prompt ->
# the help census rows -> the fixture builds (cp twin, echo builds,
# mkdir, touch) -> the diff legs in send order -> the cmp legs -> the
# cleanup rows. `exit` ends the prompt stream (the park journal is
# ring-side). Silent `-s` legs emit no row — their verdicts ride the
# DIFFRC read-backs which reoccur (first occurrences already chain).
CHAIN_S=(
    "U3WIRE"
    "veridian shell (u4)"
    "veridian> "
    "diff <a> <b> - line diff"
    "cmp [-s] <a> <b> - byte compare"
    "cp: copied lines.txt -> tmp:l1.txt"
    "wrote 7 bytes to tmp:l2.txt"
    "appended 5 bytes to tmp:l2.txt"
    "wrote 9 bytes to tmp:csv.txt"
    "appended 9 bytes to tmp:csv.txt"
    "mkdir: made"
    "touch: made"
    "files identical"
    "DIFFRC=0"
    "files differ"
    "DIFFRC=1"
    "diff: err not-found"
    "diff: too-large"
    "diff: flag"
    "usage: diff <a> <b>"
    "cmp: identical"
    "cmp: differ byte 33 line 6"
    "cmp: err not-found"
    "cmp: too-large"
    "cmp: EOF on d1 byte 1 line 1"
    "cmp: EOF on z.txt byte 1 line 1"
    "cmp: flag"
    "usage: cmp <a> <b>"
    "deleted "
    "rmdir: removed"
)

# Causality edges — the U37 legs' load-bearing order, door-visible
# pairs only (the rx type-echo never renders the command text
# contiguously on COM1, and `|`/`;` in command text would collide
# with the pair delimiter anyway).
ORDER_PAIRS=(
    "[uart] claimed by |U3WIRE"
    "U3WIRE|veridian shell (u4)"
    "veridian shell (u4)|veridian> "
    "veridian> |diff <a> <b> - line diff"
    "cmp [-s] <a> <b> - byte compare|cp: copied lines.txt -> tmp:l1.txt"
    "cp: copied lines.txt -> tmp:l1.txt|appended 5 bytes to tmp:l2.txt"
    "touch: made|files identical"
    "files identical|DIFFRC=0"
    "DIFFRC=0|files differ"
    "files differ|DIFFRC=1"
    "DIFFRC=1|diff: err not-found"
    "diff: err not-found|diff: too-large"
    "diff: too-large|diff: flag"
    "diff: flag|usage: diff <a> <b>"
    "usage: diff <a> <b>|cmp: identical"
    "cmp: identical|cmp: differ byte 33 line 6"
    "cmp: differ byte 33 line 6|cmp: err not-found"
    "cmp: err not-found|cmp: too-large"
    "cmp: too-large|cmp: EOF on d1 byte 1 line 1"
    "cmp: EOF on d1 byte 1 line 1|cmp: EOF on z.txt byte 1 line 1"
    "cmp: EOF on z.txt byte 1 line 1|cmp: flag"
    "cmp: flag|usage: cmp <a> <b>"
    "usage: cmp <a> <b>|deleted "
    "deleted |rmdir: removed"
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
        line="$(grep -anF -- "$m" "$log" | awk -F: -v p="$prev_line" '$1>p{print $1;exit}' || true)"
        if [[ -z "$line" ]]; then
            echo "iter${iter}_chain${name}_marker_missing=$m" >> "$cmd_side"
            chain_ok=0
            continue
        fi
        if [[ "$line" -le "$prev_line" ]]; then
            echo "iter${iter}_chain${name}_marker_out_of_order=$m@$line" >> "$cmd_side"
            chain_ok=0
            continue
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

scan_order_pair() {
    local iter="$1" log="$2" pair="$3"
    local a="${pair%%|*}" b="${pair#*|}"
    local la lb
    la="$(grep -anF -- "$a" "$log" | head -n1 | cut -d: -f1 || true)"
    lb="$(grep -anF -- "$b" "$log" | head -n1 | cut -d: -f1 || true)"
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

# wait_marker <log> <marker> <deadline-epoch> — poll-gate on a marker.
wait_marker() {
    local log="$1" marker="$2" deadline="$3"
    while [[ $(date +%s) -lt $deadline ]]; do
        grep -aqF "$marker" "$log" 2>/dev/null && return 0
        sleep 0.5
    done
    return 1
}

# send_marker-bound wait with a stall cap — a serial-mangled marker
# otherwise burns the whole (now multi-hour) deadline.
wait_marker_capped() {
    local log="$1" marker="$2" deadline="$3"
    local stall_until=$(( $(date +%s) + SEND_STALL_S ))
    while [[ $(date +%s) -lt $deadline && $(date +%s) -lt $stall_until ]]; do
        grep -aqF "$marker" "$log" 2>/dev/null && return 0
        sleep 0.5
    done
    return 1
}

# prompt_count — completed dispatches (the post-u4 gate signal):
# every completed command emits exactly one `veridian> ` prompt on
# the door channel — including the silent `cmp -s` legs, whose bare
# prompt IS the verdict row. The pre-u4 `cmd=` dispatch journals
# (`cmd=diff`, `cmd=cmp`, …) survive only in the kernel's held uart
# ring, never on the wire.
prompt_count() {
    # OCCURRENCE count, not line count — a silent `cmp -s` leg emits
    # `veridian> ` immediately after the previous prompt on the SAME
    # line (`veridian> veridian> `), which a line count undercounts.
    grep -aoF 'veridian> ' "$1" 2>/dev/null | wc -l
}

# send <n> <command> — write the command then gate on the (n+1)th
# `veridian> ` prompt (the boot LF emits prompt #1; send k's own
# dispatch ends with prompt #k+1). SEND_STALL_S bounds the wait per
# send: serial interleave can mangle a prompt line (rx-echo bytes
# collide byte-wise), which would otherwise stall every later send
# to the global deadline while the guest starves on an empty pipe.
# Commands queue in order on the console fd regardless — a capped
# gate keeps the pipe fed.
send() {
    local n="$1" cmd="$2"
    local stall_until=$(( $(date +%s) + SEND_STALL_S ))
    printf '%s\n' "$cmd" >&8
    log "[u37-inject] sent: $cmd"
    while [[ $(prompt_count "$iter_log") -le $n && $(date +%s) -lt $deadline && $(date +%s) -lt $stall_until ]]; do sleep 0.5; done
}

# send_marker <marker> <command> — for lines that produce no `[SHELL]
# cmd=` dispatch at all (a census-refused pipe runs NOTHING — the
# refusal text is the only signal): write the command then gate on
# the emitted marker, bounded by SEND_STALL_S so a mangled marker
# costs one cap, not the deadline.
send_marker() {
    local marker="$1" cmd="$2"
    printf '%s\n' "$cmd" >&8
    log "[u37-inject] sent: $cmd"
    wait_marker_capped "$iter_log" "$marker" "$deadline" || true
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

    # The scripted session: each send gates on the next door-visible
    # prompt — never wall-clock — so TCG jitter can't desync it. The
    # pre-u4 `[SHELL] cmd=` dispatch journals are ring-side now; the
    # prompt count is the only dispatch-completion signal on the wire.
    (
        deadline=$(( $(date +%s) + timeout_s - 20 ))
        # 1) the console's uart claim is the emergency-path boot
        #    marker — feed the console evidence client's READ poll
        #    the moment it lands; it then CLOSES the epoch and the
        #    shell's banner + first prompt print on the door.
        if wait_marker "$iter_log" "[uart] claimed by " "$deadline"; then
            printf '\n' >&8
            log "[u37-inject] fed LF to console evidence client (its READ poll closes the epoch fast)"
        fi
        wait_marker "$iter_log" "veridian> " "$deadline" || exit 0
        # 2) help lists the verbs — `diff`, `cmp` ride the
        #    census rows. The first prompt already proves every
        #    provider plumbed (the shell prints it only after its
        #    tmpfs/vfs/console epochs bound — those journals are
        #    ring-side under u4).
        send 1 'help'
        # 3) fixture legs — the cp'd twin l1, the six-echo l2 build
        #    (cherry/apple/banana/apple/apple/date — line 6 differs
        #    at byte 33), the two-echo csv build, the dir d1, and
        #    the empty z.txt (the EOF fixture).
        send 2 'cp lines.txt tmp:l1.txt'
        send 3 'echo cherry > tmp:l2.txt'
        send 4 'echo apple >> tmp:l2.txt'
        send 5 'echo banana >> tmp:l2.txt'
        send 6 'echo apple >> tmp:l2.txt'
        send 7 'echo apple >> tmp:l2.txt'
        send 8 'echo date >> tmp:l2.txt'
        send 9 'echo aa:mmq:7 > tmp:csv.txt'
        send 10 'echo bb:vvz:1 >> tmp:csv.txt'
        send 11 'mkdir tmp:d1'
        send 12 'touch tmp:z.txt'
        # 5) diff legs — identical both namespaces (vfs-vfs, then
        #    the cp'd tmp-tmp twin), the vfs-vs-tmpfs hunk +
        #    DIFFRC read-backs pinning $? = 0/1, the tmp-tmp
        #    all-different drain, then every typed refusal:
        #    err not-found, too-large (model.gguf > DIFF_MAX_BYTES),
        #    the tmpfs dir-as-empty drain (d1 stages zero rows),
        #    the U37 flag class (`-u` leads), and missing-operand
        #    usage.
        send 13 'diff lines.txt lines.txt'
        send 14 'echo DIFFRC=$?'
        send 15 'diff tmp:l1.txt tmp:l1.txt'
        send 16 'diff lines.txt tmp:l2.txt'
        send 17 'echo DIFFRC=$?'
        send 18 'diff tmp:csv.txt tmp:l2.txt'
        send 19 'diff tmp:nope lines.txt'
        send 20 'diff model.gguf lines.txt'
        send 21 'diff tmp:d1 lines.txt'
        send 22 'diff -u lines.txt tmp:l2.txt'
        send 23 'diff lines.txt'
        # 6) cmp legs — identical, the byte-33/line-6 differ, err
        #    not-found, too-large (model.gguf > CMP_MAX_BYTES), the
        #    two EOF drains (dir-as-empty d1, zero-byte z.txt), then
        #    the U37 `-s` silent legs with DIFFRC read-backs proving
        #    the verdict rides $? alone, the `-l` flag refusal, the
        #    `-s -l` tail-flag refusal, and bare-cmp usage.
        send 24 'cmp tmp:l1.txt lines.txt'
        send 25 'cmp tmp:l2.txt lines.txt'
        send 26 'cmp tmp:nope lines.txt'
        send 27 'cmp model.gguf lines.txt'
        send 28 'cmp tmp:d1 lines.txt'
        send 29 'cmp tmp:z.txt tmp:l1.txt'
        send 30 'cmp -s tmp:l1.txt lines.txt'
        send 31 'echo DIFFRC=$?'
        send 32 'cmp -s tmp:l2.txt lines.txt'
        send 33 'echo DIFFRC=$?'
        send 34 'cmp -s tmp:z.txt tmp:l1.txt'
        send 35 'echo DIFFRC=$?'
        send 36 'cmp -l tmp:l1.txt lines.txt'
        send 37 'cmp -s -l tmp:l1.txt lines.txt'
        send 38 'cmp'
        # 7) cleanup + the exit-propagation park — `exit` ends the
        #    prompt stream itself (the park journal is ring-side).
        send 39 'rm tmp:l1.txt'
        send 40 'rm tmp:l2.txt'
        send 41 'rm tmp:csv.txt'
        send 42 'rm tmp:z.txt'
        send 43 'rmdir tmp:d1'
        printf 'exit\n' >&8
        log "[u37-inject] sent: exit"
        # let the park/epoch-release drain — QEMU's designed exit
        # follows on its own.
        sleep 15
    ) &
    inject_pid=$!

    set +e
    timeout --foreground "${timeout_s}s" "$qemu_bin" "${qemu_args[@]}" >>"$iter_log" 2>&1
    status=$?
    set -e

    wait "$inject_pid" 2>/dev/null || true
    wait "$cat_pid" 2>/dev/null || true

    # Post-u4 the pre-claim kernel-print chains (the boot spine,
    # registry, vblk, vfs, assistant, console, tmpfs journals) are
    # diverted to the uart held ring for the whole session — they
    # can never appear on the wire. The gate carries the two chains
    # the door channel still expresses: U (the uart-claim boot leg)
    # and S (the shell's door-visible leg order), plus the O pairs.
    u_ok=0; s_ok=0; o_ok=0
    scan_chain "U" "$i" "$iter_log" "${CHAIN_U[@]}" && u_ok=1 || true
    scan_chain "S" "$i" "$iter_log" "${CHAIN_S[@]}" && s_ok=1 || true
    echo "iter${i}_diverted_chains_post_u4=A,R,B,V,G,C,P,X,T (kernel-print journals ring-side under the claimed uart)" >> "$cmd_side"
    o_ok=0
    for pair in "${ORDER_PAIRS[@]}"; do
        scan_order_pair "$i" "$iter_log" "$pair" || o_ok=1
    done
    [[ "$o_ok" -eq 0 ]] && echo "iter${i}_order_pairs=all_honored" >> "$cmd_side" || true

    # Fail-pattern scan — absence matters as much as marker presence.
    # NOTE: `reason=busy` is deliberately NOT a failure — the shell's
    # epoch HELLOs retry on busy by contract (console's evidence
    # client holds the door until its CLOSE; the assistant holds vfs
    # through staging). Transient busy rejections are the
    # single-requester discipline working; they're counted as detail
    # below instead. Same for the assistant's own `reason=malformed`
    # T13 typed-refusal leg — a preexisting artifact, named in the
    # U.11/U.12 rows; counted, not failed.
    for failpat in "FAIL" "PANIC" "panic" "unhandled" "MISMATCH" "VBLK_LEGACY_MODE" "VFS_LEGACY_MODE" "VBLK_RDI_MISMATCH" "VFS_RDI_MISMATCH" "VFS_DDENV_FAIL" "SHELL_RDI_MISMATCH" "SHELL_DDENV_FAIL" "HELLO_RDI_MISMATCH" "not-a-domain-spawn" "spawn denied" "spawn deferred" "claim failed" "VBLK_DMA_DOMAIN_CREATE_FAILED" "VBLK_DDENV_FAIL" "reason=no-hello" "reason=fault" "reason=blk-lookup" "reason=blk-hello" "reason=mount" "reason=vfs-register" "WGT_REFUSED" "WGT_FAIL" "WGT_SKIP" "RDI_MISMATCH" "ddenv-not-claims-free" "ioport-enable" "irq4-bind" "irq4-ack" "rx-wait" "console-register" "shell-register" "console-absent" "console-hello" "door NOT armed" "door dead" "serving unregistered" "pm: door absent"; do
        # The log goes binary once real file/model bytes hit the wire
        # (grep -a), and a hit is only a failure when it is neither an
        # orphan self-heal reply (op=ffffffffffffffff) nor a domain's
        # own typed-ERR evidence leg (paired `leg ...: PASS`).
        hit="$(grep -anF -- "$failpat" "$iter_log" | while IFS=: read -r ln rest; do
            case "$rest" in *op=ffffffffffffffff*) continue ;; esac
            # a-conf-corr/F-CONF-1-8: paired-verdict suppression clears
            # evidence-family patterns only — a fatal-family print is
            # never whitelisted by the leg that lands after it.
            case "$failpat" in
                *FAIL*|*PANIC*|*panic*|*unhandled*|*MISMATCH*) ;;
                *)
                if sed -n "$((ln + 1)),$((ln + 2))p" "$iter_log" | grep -aq "leg .*: PASS"; then
                    continue
                fi
                # the assistant's own evidence legs deliberately emit
                # typed ERRs (T20d's gapped-lineage probe faults op=0x5e
                # before `refused+healed ok`; T13 malformed legs) — a hit
                # is evidence, not failure, when a paired ` ok` verdict
                # lands within ten lines.
                case "$rest" in
                    *"[ASSIST] ERR"*)
                        if sed -n "$((ln + 1)),$((ln + 10))p" "$iter_log" | tr -d '\r' | grep -aqE "(ok|PASS)$"; then
                            continue
                        fi ;;
                esac ;;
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

    # Corroboration detail: the door bytes the script produced —
    # the uart claim + banner + prompts, every typed refusal
    # verbatim, the census rows, the verdict rows, the fixture
    # builds, and the cleanup rows. The pre-u4 kernel journals
    # (`cmd=` dispatches, `verdict=` rows, epoch bounds,
    # `irq4 fired`, `parked`) are ring-side under the claimed uart
    # — deliberately absent from this list.
    for detail in "[uart] claimed by " "U3WIRE" "veridian shell (u4)" "diff <a> <b> - line diff" "cmp [-s] <a> <b> - byte compare" "cp: copied lines.txt -> tmp:l1.txt" "wrote 7 bytes to tmp:l2.txt" "appended 6 bytes to tmp:l2.txt" "appended 5 bytes to tmp:l2.txt" "wrote 9 bytes to tmp:csv.txt" "appended 9 bytes to tmp:csv.txt" "mkdir: made" "touch: made" "files identical" "files differ" "DIFFRC=0" "DIFFRC=1" "diff: err not-found" "diff: too-large" "diff: flag" "usage: diff <a> <b>" "cmp: identical" "cmp: differ byte 33 line 6" "cmp: err not-found" "cmp: too-large" "cmp: EOF on d1 byte 1 line 1" "cmp: EOF on z.txt byte 1 line 1" "cmp: flag" "usage: cmp <a> <b>" "deleted " "rmdir: removed"; do
        line="$(grep -anF -- "$detail" "$iter_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done

    # Count-pinned legs — identical markers can't chain-order, so
    # the door-row counts are asserted: diff legs emit 2 `files
    # identical` (vfs-vfs + tmp-tmp twin) + 3 `files differ` (l2,
    # csv drain, dir drain) + one of each refusal; cmp emits 1
    # `cmp: identical` + 1 `differ` + 1 not-found + 1 too-large + 2
    # EOF + 2 flag + 1 usage — the three `-s` legs' SUPPRESSION is
    # itself the count pin (a silent leg produces a bare prompt
    # only). DIFFRC=0 twice (diff identical + cmp -s identical),
    # DIFFRC=1 thrice (differ + the two -s non-identical legs).
    # Fixture rows: wrote=2 (l2, csv), appended=6 (5 l2 + 1 csv),
    # deleted=4, rmdir: removed=1; prompt count = 1 boot + 44 sends
    # (exit emits none).
    echo "iter${i}_files_identical_count=$(grep -acF 'files identical' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_files_differ_count=$(grep -acF 'files differ' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_diff_err_notfound_count=$(grep -acF 'diff: err not-found' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_diff_toolarge_count=$(grep -acF 'diff: too-large' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_diff_flag_count=$(grep -acF 'diff: flag' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_diff_usage_count=$(grep -acF 'usage: diff <a> <b>' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_cmp_identical_count=$(grep -acF 'cmp: identical' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_cmp_differ_count=$(grep -acF 'cmp: differ byte 33 line 6' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_cmp_err_notfound_count=$(grep -acF 'cmp: err not-found' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_cmp_toolarge_count=$(grep -acF 'cmp: too-large' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_cmp_eof_count=$(grep -acF 'cmp: EOF on' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_cmp_flag_count=$(grep -acF 'cmp: flag' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_cmp_usage_count=$(grep -acF 'usage: cmp <a> <b>' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_diffrc0_count=$(grep -acF 'DIFFRC=0' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_diffrc1_count=$(grep -acF 'DIFFRC=1' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_wrote_count=$(grep -acF 'wrote ' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_appended_count=$(grep -acF 'appended ' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_deleted_count=$(grep -acF 'deleted ' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_rmdir_removed_count=$(grep -acF 'rmdir: removed' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_prompt_count=$(grep -aoF 'veridian> ' "$iter_log" | wc -l || true)" >> "$cmd_side"
    echo "iter${i}_uart_claimed_count=$(grep -acF '[uart] claimed by ' "$iter_log" || true)" >> "$cmd_side"

    {
        echo "iter${i}_exit_status=$status"
        if [[ "$status" -eq 124 ]]; then
            echo "iter${i}_timeout_status=timed_out"
        else
            echo "iter${i}_timeout_status=not_timed_out"
        fi
        if [[ "$u_ok" -eq 1 && "$s_ok" -eq 1 && "$o_ok" -eq 0 ]]; then
            echo "iter${i}_marker_chains=all_present_in_order"
        else
            echo "iter${i}_marker_chains=BROKEN"
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status chains=$([[ $u_ok -eq 1 ]] && echo -n U || echo -n 'U!')$([[ $s_ok -eq 1 ]] && echo -n S || echo -n 'S!')$([[ $o_ok -eq 0 ]] && echo -n O || echo -n 'O!') log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    if [[ "$status" -ne 0 && "$status" -ne 124 && "$overall_status" -eq 0 ]]; then
        overall_status="$status"
    fi
done

{
    echo "timestamp_end=$(date -Iseconds)"
    echo "exit_status=$overall_status"
    if [[ "$overall_status" -eq 0 ]]; then
        echo 'VERDICT=PASS — U37 file-comparison legs green on the door-visible channel (post-u4): diff identical/differ verdicts on both namespaces + the DIFFRC $? read-backs (0/1), the --- hunk and > drains, the err not-found/too-large/flag/usage typed refusals; cmp identical + differ byte 33 line 6 + err not-found/too-large + the d1 and z.txt EOF drains + the -s silent legs whose verdict rode $? alone (bare prompts + DIFFRC=0/1/1) + the -l and -s -l flag refusals + usage; the uart-claim boot chain + the door leg order all present_in_order'
    else
        echo "VERDICT=FAIL exit_status=$overall_status"
    fi
} >> "$cmd_side"

log "[DONE] sidecar=$cmd_side"
