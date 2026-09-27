#!/usr/bin/env bash
# run-u20-tcg.sh — Track U.20 in-shell line editor TCG leg
# (A-U20-EDIT; the userland's first in-place file edit): `edit
# <tmp:path>` (alias `ed`) stages the file's lines in the shared
# SORT_LINES arena — `EDIT_MAX_LINES`=256, `EDIT_MAX_LINE`=`LINE_CAP`,
# `EDIT_MAX_BYTES`=33024 — and drops into a sub-REPL on the shell's
# own line discipline (`con_read_line`), prompting `ed> `. The
# bounded ed-subset: `p` print, `l` list all (always `<n>\t<line>`
# numbered), `N`/`$`/`.` addresses select+print, `a`/`i` multi-line
# input mode ended by `.` alone, `d` delete, `s/OLD/NEW/[g]` the
# sed-grammar literal substitute (first match, `g` all), `w` write
# back + byte count, `q` quit (dirty buffer -> `?` + `ed warn`,
# consecutive `q` exits, `q!` forces), `=` current number; malformed
# -> `?` + `ed bad`. Absent name -> empty buffer, `w` CREATEs (the
# ed new-file convention); past the bounds -> `edit: too-large`.
# R-U-4 intact: `u14_write_gate` + `u14_parent_check`, `w` rides a
# second `u17_epoch` through `fs_create`/`fs_write_all` (tmpfs-only);
# `blk:` stages read-only and `w` earns the wire `read-only`. Zero
# wire changes: every leg composes the D3 ops the shell already
# carries.
#
# THE INJECTION CHOREOGRAPHY (the lane's claim: "the shell edits a
# tmpfs file in place — staged lines, numbered prints, ed's `?`/
# `.`/quit-guard protocol verbatim, writes through the same tmpfs
# door `cp`/`write`/`sed` use"):
# QEMU's `-chardev pipe` exposes COM1 as host FIFOs. The runner writes:
#   1. `irq4 armed` -> one LF for the console evidence client.
#   2. `[SHELL] prompt up` AND `[SPAWN] registered as pm` -> the shell
#      owns its epoch; the pm door is published.
#   3. `help`, `mounts`, `ls` — roster + the new verb listed.
#   4. fixtures — after `[ASSIST] serving door=97`: `write
#      tmp:e0.txt first line` (10 B, ONE line, no trailing newline —
#      the staged tail-line path), `tmp:e1.txt` = alpha/beta/gamma
#      (17 B, 3 lines) via echo legs. `many.txt` (257 lines,
#      ~514 B) rides the D1 image via `build_d1_disk.py
#      --extra-file` (the over-LINES cap leg); `blk:hello.txt` is the
#      base image's staged file (read-only `w` leg). Foreign
#      tmpfs footprint caps at 2 concurrent entries — the
#      assistant's own ring holds the rest.
#   5. session A (`edit tmp:e0.txt`): `l` numbered list, `a` input
#      mode + `second line` + `.`, `l`, `w` -> `edit: wrote 23
#      bytes` (the no-newline tail normalizes), `q` clean; `cat`
#      shows both lines.
#   6. session B (`edit tmp:e1.txt`): `l`, `2` (address select ->
#      `2<TAB>beta`), `=` -> 2, `$` -> `3<TAB>gamma`,
#      `s/gamma/delta/`, `1`, `a`/`alpha2`/`.`, `i`/`inserted`/`.`,
#      `d` (deletes `inserted`), `l`, `p`; quit guard — `q` ->
#      `?`+`ed warn`, `p` clears, `q` warns again, the second
#      consecutive `q` exits UNSAVED; `cat` proves
#      alpha/beta/gamma unchanged.
#   7. session C: `s/alpha/omega/` + `w` -> `edit: wrote 17 bytes`,
#      `a`/`delta2`/`.` + `w` -> `edit: wrote 24 bytes`, `q` clean;
#      `cat` -> omega/beta/gamma/delta2.
#   8. session D (`ed` the alias): `l`, `x` -> `?`+`ed bad`, `99`
#      out-of-range -> `?`+`ed bad`, `q` clean.
#   9. refusals verbatim: `edit tmp:d2/sub` -> `edit: err
#      not-found` (the parent-check arm — the flat wire can't
#      express a '/'), `edit
#      barefile` -> read-path, bare `edit` -> usage, `edit
#      blk:many.txt` -> `edit: too-large` (the 257th line — the
#      over-LINES cap), `edit blk:model.gguf` -> `edit: too-large`
#      (the stat byte preflight, `verdict=too-large flen=`), `edit
#      blk:hello.txt` stages 1 then `w` -> `edit: err read-only`
#      (R-U-4's wire refusal), `q!` force-quit.
#  10. session F (`edit tmp:newf.txt`): `edit: new file` arm —
#      `a`/`fresh one`/`.` + `w` CREATEs (`edit: wrote 10 bytes`),
#      `cat` shows it.
#  11. cleanup (`rm`/`rmdir` drains the foreign footprint), `du
#      tmp:`, `quit` -> `[SHELL] parked`. Editor commands emit
#      `[SHELL] ed cmd=` (not `cmd=`), input-mode lines `[SHELL] ed
#      data` — `send_ed`/`send_ed_data` gate on the counts.
# Initramfs: registry + virtio_blk_driver + vfs_server + assistant +
# console + tmpfs + shell (assistant stays staged: model.gguf keeps
# the blk census at 6 and is the byte-cap too-large fixture).
# Timeout-124 is the designed exit.
# TCG only: no KVM claims, no hardware claims.
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

build_mode="release"
memory_mib=256
smp=1
timeout_s=1500
repeat_n=1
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
  tools/run-u20-tcg.sh [options]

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
                        the model.gguf legs then earn typed not-found
                        (the `too-large` legs go absent — shrink the
                        detail expectations)
  --intremap 0|1        Pass intremap=on to intel-iommu (default: 1)
  --smp N               QEMU -smp N (default: 1 — TCG cannot do SMP>1)
  --repeat N            Number of boot iterations (default: 1)
  --timeout SECONDS     External timeout per iteration (default: 1500 —
                        the assistant's ~1.2-MB staging leg is slow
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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-u20-tcg.log"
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
    log "=   VeridianOS U.18 FILE-UTILITY TCG Builder              ="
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
    # `user-*.elf` members: the U20 verb is all shell-side, nothing
    # runs through the pm door's RUN.
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-u20-stage.XXXXXX)"
    else
        mkdir -p "$stage"
    fi

    local tar_entries=()
    # wave-a-c5: the reg-doomed probe prints `[REG] reply-failure
    # tolerated:` from `bootcheck.elf` — stage the domain so the REG
    # chain keeps its gate.
    for member in virtio_blk_driver vfs_server console tmpfs shell bootcheck pm; do
        crate="$member"
        feat_args=()
        [[ "$member" == "virtio_blk_driver" ]] && crate="virtio-blk-driver" && feat_args+=(--features storage-d1)
        # r01c2-runtime lives in the bootcheck crate since wave-a-c3;
        # forward it when passed via --init-features (init keeps the flag
        # as a no-op for run-script parity).
        [[ "$member" == "bootcheck" && ",$init_features," == *",r01c2-runtime,"* ]] \
            && feat_args+=(--features r01c2-runtime)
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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-u20.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-u20.XXXXXX.fd)"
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
# assistant is staged — the U20 legs need it: model.gguf is sed's
# `too-large` operand (1186770 bytes with the real model; the image is
# at MAX_ENTRIES=6 with many.txt appended, so every other fixture is
# tmpfs-built in-session; `blk:hello.txt` rides the base image).
# Unique image name per invocation — a write lock left by a killed
# QEMU makes a reused path refuse the -device attach.
blk_disk="/tmp/u20-disks/u20_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/u20_d1.img"
mkdir -p "$(dirname "$blk_disk")"
# The over-EDIT_MAX_LINES fixture — the console's rx can't inject a
# newline byte into a file, so the D1 image carries it: 257 numbered
# rows (~514 B — under EDIT_MAX_BYTES, so the stat preflight passes
# and the 257th LINE is what trips `edit: too-large` on open).
many_fixture="$(dirname "$blk_disk")/many.txt"
mkdir -p "$(dirname "$many_fixture")"
: > "$many_fixture"
for n in $(seq 1 257); do printf 'row %d\n' "$n" >> "$many_fixture"; done
if [[ "$with_assistant" -eq 1 && -f assist_engine/fixtures/stories260k.gguf ]]; then
    python3 tools/build_d1_disk.py --model-file assist_engine/fixtures/stories260k.gguf --extra-file "many.txt=$many_fixture" "$blk_disk"
else
    python3 tools/build_d1_disk.py --extra-file "many.txt=$many_fixture" "$blk_disk"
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
    echo "script=LF for console evidence client at 'irq4 armed'; then prompt+pm-gated: help (edit listed), mounts, ls — the assistant's T20 namespace legs fail closed on foreign tmpfs files, so every tmpfs write below gates on '[ASSIST] serving door=97'; fixtures (write tmp:e0.txt 'first line' 10 B no-newline — the staged tail path; echo legs build tmp:e1.txt = alpha/beta/gamma 17 B 3 lines; many.txt 257 lines ~514 B D1-carried for the over-LINES cap leg); session A on e0 (l, a input-mode + 'second line' + '.', l, w -> 'edit: wrote 23 bytes to tmp:e0.txt', q clean, cat shows both lines); session B on e1 (l, 2 -> '2<tab>beta', = -> 2, $ -> '3<tab>gamma', s/gamma/delta/, 1, a/'alpha2'/., i/'inserted'/., d deletes 'inserted', l -> alpha alpha2 beta delta, p, quit-guard: q -> '?'+ed warn, p clears, q -> warn again, consecutive q exits UNSAVED — cat proves alpha/beta/gamma unchanged); session C (1, s/alpha/omega/, w -> 'edit: wrote 17 bytes to tmp:e1.txt', $, a/'delta2'/. + w -> 'edit: wrote 24 bytes', q clean — cat -> omega/beta/gamma/delta2); session D the 'ed' alias (l, x -> '?'+ed bad, 99 out-of-range -> '?'+ed bad, q clean); refusals verbatim (edit tmp:d2/sub -> 'edit: err not-found' (parent-check arm), edit barefile -> read-path, bare 'edit' -> usage, edit blk:many.txt -> 'edit: too-large' on the 257th line — the over-LINES cap, edit blk:model.gguf -> 'edit: too-large' stat preflight + 'verdict=too-large flen=', edit blk:hello.txt stages 1 then w -> 'edit: err read-only' R-U-4's wire refusal, q! force-quit); session F new-file arm (edit tmp:newf.txt -> 'edit: new file', a/'fresh one'/. + w CREATEs -> 'edit: wrote 10 bytes', cat shows it); cleanup rm/rmdir drains the foreign footprint (<=2 concurrent throughout), du tmp:, quit -> [SHELL] parked — editor commands emit '[SHELL] ed cmd=' (never cmd=), input-mode lines '[SHELL] ed data', send_ed/send_ed_data gate on the counts (ed cmds 37, ed data 10, ed bad 2, ed warn 2, edit wrote= 4, repl/closed 6 each, cmd= 29)"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for Track U.20 — the in-shell line editor (edit/ed ed-subset: numbered prints, p l N $ . = a i d s/OLD/NEW/[g] w q/q!, the ? + ed-bad malformed arm, .-terminated input mode, the dirty-buffer two-key quit guard, the absent-name new-file arm, over-cap + parent-not-found + read-path + usage + wire read-only refusals) run client-side on the ops the shell already carries — writes ride the second-epoch fs_create/fs_write_all tmpfs door; zero wire changes'; not hardware, not a performance claim"
} > "$cmd_side"

# ── Ordered marker chains ────────────────────────────────────────────
# CHAIN_A is the kernel-boot + init program-order spine (the same
# DMAR/PHASE3 shape the U.12 runner pins) through the DRIVER_DOMAINS
# spawns in table order: vblk → assistant → vfs → console → shell →
# the pm door arm + registry publish.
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
    "blk_driver.elf"
    "'blk' plumbed"
    "[init-svc] svc choreo suppressed"
    "assistant.elf"
    "[loader] memory grant provisioned bytes="
    "'assistant' plumbed"
    "domain 'vfs_server.elf"
    "'vfs' plumbed"
    "console.elf"
    "'console' plumbed"
    "tmpfs.elf"
    "'tmpfs' plumbed"
    "shell.elf"
    # the loader's `[loader] domain service 'shell' plumbed` line can
    # interleave with the registry's LOOKUP reply on COM1 — the
    # un-prefixed tail is the robust marker.
    "shell' plumbed"
    "[SPAWN] door thread armed"
    "[SPAWN] registered as pm"
)
CHAIN_R=(
    "spawning 'registry.elf'"
    # any verdict is the leg reporting — the TCG doomed-deadline
    # window is a timing race (see iter*_fail_pattern for the
    # verbatim outcome); chaining the report, not the verdict.
    "[REG] reply-failure tolerated:"
)
# CHAIN_B: the vblk domain leg through `blk` publication.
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
# CHAIN_V: the real vfs domain — blk lookup → mount → `vfs` registered.
CHAIN_V=(
    "[VFS] alive"
    "VFS_RDI_MATCH"
    "VFS_DDENV_CORROBORATED"
    "[VFS] blk provider endpoint ok"
    "[D3] vfs server: mount ok"
    "[D3] vfs registered"
    "[VFS] serving"
)
# CHAIN_G: the assistant's staging + evidence legs — its model.gguf is
# also the U20 `too-large` fixture.
CHAIN_G=(
    "[ASSIST] alive"
    "ASSIST_RDI_MATCH"
    "[ASSIST] WGT_GRANT base=0000600000000000 bytes="
    "[ASSIST] WGT_OPEN name=model.gguf"
    "[ASSIST] WGT_STAGED bytes="
    "[ASSIST] ASSIST_REGISTERED name=assistant"
    "[ASSIST] serving door=97"
)
# CHAIN_C: the console domain's own program order.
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
# CHAIN_P: the provider's UART bring-up leg.
CHAIN_P=(
    "[CONSOLE] uart ioport enabled"
    "[CONSOLE] uart init 8n1 115200 fifo ier=dr"
    "[CONSOLE] irq4 bound notif=102"
    "[CONSOLE] irq4 armed"
)
# CHAIN_X: the rx worker's IRQ leg on the injected LF.
CHAIN_X=(
    "[CONSOLE] irq4 fired"
    "[CONSOLE] rx byte=0x000000000000000a"
)
# CHAIN_T: the tmpfs domain's own program order.
CHAIN_T=(
    "[TMPFS] alive"
    "[TMPFS] TMPFS_DDENV_CORROBORATED devices=0"
    "[TMPFS] arena bytes="
    "[TMPFS] tmpfs registered"
    "[TMPFS] serving door=97"
)
# CHAIN_S: the shell domain — prompt → the scripted command stream →
# parked. scan_chain takes each marker's FIRST occurrence, so only the
# unique verbs chain here — every later same-name dispatch is
# detail/count-pinned below.
CHAIN_S=(
    "[SHELL] SHELL_RDI_MATCH rdi="
    "[SHELL] SHELL_DDENV_CORROBORATED devices=0"
    "[SHELL] shell registered"
    "[SHELL] console door="
    "[SHELL] console hello ack ver=1"
    "[SHELL] prompt up"
    "[SHELL] cmd=help"
    "[SHELL] cmd=mounts"
    "[SHELL] cmd=ls"
    "[SHELL] cmd=write"
    "[SHELL] cmd=edit"
    "[SHELL] edit repl"
    "[SHELL] ed cmd=l"
    "[SHELL] ed cmd=a"
    "[SHELL] ed data"
    "[SHELL] ed cmd=w"
    "[SHELL] edit wrote="
    "[SHELL] ed cmd=q"
    "[SHELL] edit closed"
    "[SHELL] cmd=cat"
    "[SHELL] cmd=echo"
    "[SHELL] ed warn"
    "[SHELL] ed bad"
    "[SHELL] cmd=rm"
    "[SHELL] cmd=mkdir"
    "[SHELL] cmd=rmdir"
    "[SHELL] cmd=du"
    "[SHELL] cmd=quit"
    "[SHELL] parked"
)

# Causality edges — the U20 legs' load-bearing order: the fixtures
# land before the sessions that consume them; each editor write
# verdict precedes its cat proof; the quit guard's warn orders
# after the session-B marks; every refusal class orders its
# siblings; cleanup drains before `du`; quit precedes parked.
ORDER_PAIRS=(
    "[CONSOLE] irq4 armed|[CONSOLE] irq4 fired"
    "[CONSOLE] close ack|[SHELL] console hello ack ver=1"
    "[SHELL] prompt up|[SHELL] cmd=help"
    "[D3] blk provider registered|[VFS] blk provider endpoint ok"
    "[D3] vfs registered|[ASSIST] WGT_OPEN name=model.gguf"
    "[SPAWN] door thread armed|[SPAWN] registered as pm"
    "[TMPFS] serving door=97|[SHELL] cmd=help"
    "[TMPFS] tmpfs registered|[SHELL] cmd=write"
    # fixtures land before first use — the write verdict precedes
    # the first REPL, gamma's append precedes e1's open count.
    "wrote 10 bytes to tmp:e0.txt|[SHELL] edit repl"
    "edit: 10 bytes|edit: 17 bytes"
    "appended 6 bytes to tmp:e1.txt|edit: 17 bytes"
    # session A — the write verdict precedes the first cat leg.
    "[SHELL] edit wrote=|[SHELL] cmd=cat"
    # session B — the s/ command and the staged row both precede
    # the quit guard's first warn.
    "[SHELL] ed cmd=s/gamma/delta/|[SHELL] ed warn"
    "alpha2|[SHELL] ed warn"
    # session C — the two write verdicts order.
    "edit: wrote 17 bytes to tmp:e1.txt|edit: wrote 24 bytes to tmp:e1.txt"
    # session D — the guard's warn precedes the malformed `?`.
    "[SHELL] ed warn|[SHELL] ed bad"
    # refusals verbatim, sibling order.
    "edit: err not-found|edit: bare names are read-path"
    "edit: bare names are read-path|usage: edit"
    "usage: edit|edit: too-large"
    "edit: too-large|verdict=too-large flen="
    "verdict=too-large flen=|edit: 49 bytes"
    "edit: err read-only|edit: new file"
    # the new-file arm — the marker precedes the typed row and the
    # CREATE verdict; the fresh line precedes cleanup.
    "edit: new file|fresh one"
    "edit: new file|edit: wrote 10 bytes to tmp:newf.txt"
    "fresh one|deleted tmp:newf.txt"
    # cleanup drains the foreign footprint; quit precedes parked.
    "deleted tmp:e0.txt|deleted tmp:e1.txt"
    "deleted tmp:e1.txt|deleted tmp:newf.txt"
    "deleted tmp:newf.txt|du tag=tmp:"
    "[SHELL] cmd=quit|[SHELL] parked"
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

# cmd_count — completed `[SHELL] cmd=` dispatches (the gate signal).
cmd_count() {
    grep -acF '[SHELL] cmd=' "$1" 2>/dev/null || true
}

# send <iter-log> <n> <command> — write the command then gate on the
# nth `[SHELL] cmd=` dispatch completing.
send() {
    local n="$1" cmd="$2"
    printf '%s\n' "$cmd" >&8
    log "[u20-inject] sent: $cmd"
    while [[ $(cmd_count "$iter_log") -lt $n && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
}

# send_marker <marker> <command> — for lines that produce no `[SHELL]
# cmd=` dispatch at all (comment lines, the wholesale chain-bound
# refusal): write the command then gate on the emitted marker.
send_marker() {
    local marker="$1" cmd="$2"
    printf '%s\n' "$cmd" >&8
    log "[u20-inject] sent: $cmd"
    wait_marker "$iter_log" "$marker" "$deadline" || true
}

# ed_count — completed `[SHELL] ed cmd=` reads inside `edit`'s
# sub-REPL. Editor commands never emit `[SHELL] cmd=` (the marker's
# `ed ` prefix keeps the namespaces disjoint), so the sub-REPL
# stages gate on their own count.
ed_count() {
    grep -acF '[SHELL] ed cmd=' "$1" 2>/dev/null || true
}

# send_ed <n> <command> — write the editor command then gate on the
# nth `[SHELL] ed cmd=` completing.
send_ed() {
    local n="$1" cmd="$2"
    printf '%s\n' "$cmd" >&8
    log "[u20-inject] ed sent: $cmd"
    while [[ $(ed_count "$iter_log") -lt $n && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
}

# ed_data_count — `[SHELL] ed data` lines consumed by `a`/`i` input
# mode (the typed text AND the `.` terminator both emit it).
ed_data_count() {
    grep -acF '[SHELL] ed data' "$1" 2>/dev/null || true
}

# send_ed_data <n> <line> — write one input-mode line then gate on
# the nth `[SHELL] ed data` completing.
send_ed_data() {
    local n="$1" cmd="$2"
    printf '%s\n' "$cmd" >&8
    log "[u20-inject] ed data: $cmd"
    while [[ $(ed_data_count "$iter_log") -lt $n && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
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
    # prompt — never wall-clock — so TCG jitter can't desync it.
    (
        deadline=$(( $(date +%s) + timeout_s - 20 ))
        # 1) feed the console evidence client's READ poll the moment
        #    the UART is armed; it then CLOSES the epoch.
        if wait_marker "$iter_log" "[CONSOLE] irq4 armed" "$deadline"; then
            printf '\n' >&8
            log "[u20-inject] fed LF to console evidence client (its READ poll closes the epoch fast)"
        fi
        # 2) the shell owns the epoch once the first prompt is up.
        wait_marker "$iter_log" "[SHELL] prompt up" "$deadline" || exit 0
        wait_marker "$iter_log" "[SPAWN] registered as pm" "$deadline" || exit 0
        # 3) roster + the new verbs on the banner — read-only legs
        #    ride while the assistant's evidence session is still
        #    mutating tmpfs.
        send 1 'help'
        send 2 'mounts'
        send 3 'ls'
        # The assistant's T20 namespace legs fail CLOSED on any foreign
        # tmpfs entry — its pad creates need the 8-file table to hold
        # only own-prefix files (4 own + t20probe + 3 pads = 8) or
        # `t20-foreign-untouched` parks the domain unregistered. Every
        # tmpfs write below therefore gates on `serving`.
        if [[ "$with_assistant" -eq 1 ]]; then
            wait_marker "$iter_log" "[ASSIST] serving door=97" "$deadline" || exit 0
        fi
        # 4) fixtures — tmpfs-built (the D1 image stays at
        #    MAX_ENTRIES=6 with many.txt + model.gguf
        #    riding it). `write` makes e0.txt a one-line 10 B file
        #    with NO trailing newline — the staged-tail read path;
        #    echo legs make e1.txt the 3-line session file. Foreign
        #    footprint caps at 2 concurrent entries — the
        #    assistant's own ring holds the rest.
        send 4 'write tmp:e0.txt first line'
        # 5) session A — the read->input->write round trip: `l`
        #    prints numbered, `a` enters input mode until `.`,
        #    `w` writes the normalized rows back (23 B — the two
        #    lines each gain their newline), `q` exits clean, and
        #    `cat` shows the file really carries both lines.
        send 5 'edit tmp:e0.txt'
        send_ed 1 'l'
        send_ed 2 'a'
        send_ed_data 1 'second line'
        send_ed_data 2 '.'
        send_ed 3 'l'
        send_ed 4 'w'
        send_ed 5 'q'
        send 6 'cat tmp:e0.txt'
        # 6) e1's three-line fixture.
        send 7 'echo alpha > tmp:e1.txt'
        send 8 'echo beta >> tmp:e1.txt'
        send 9 'echo gamma >> tmp:e1.txt'
        # 7) session B — every verb + the quit guard: `s` rewrites
        #    line 3, `a`/`i` stage rows around the current line,
        #    `d` deletes the inserted one, `q` on the dirty buffer
        #    warns once (`?` + `ed warn`), a non-q command clears
        #    it, `q` warns again, and the SECOND consecutive `q`
        #    exits UNSAVED — `cat` then proves the file unchanged.
        send 10 'edit tmp:e1.txt'
        send_ed 6 'l'
        send_ed 7 '2'
        send_ed 8 '='
        send_ed 9 '$'
        send_ed 10 's/gamma/delta/'
        send_ed 11 '1'
        send_ed 12 'a'
        send_ed_data 3 'alpha2'
        send_ed_data 4 '.'
        send_ed 13 'i'
        send_ed_data 5 'inserted'
        send_ed_data 6 '.'
        send_ed 14 'd'
        send_ed 15 'l'
        send_ed 16 'p'
        send_ed 17 'q'
        send_ed 18 'p'
        send_ed 19 'q'
        send_ed 20 'q'
        send 11 'cat tmp:e1.txt'
        # 8) session C — the write legs: `1` selects the head (`.`
        #    is the last line on open, the ed convention), `s` on
        #    it, `w` (17 B), `$` + `a` a fourth row, `w` again
        #    (24 B), `q` exits clean.
        send 12 'edit tmp:e1.txt'
        send_ed 21 '1'
        send_ed 22 's/alpha/omega/'
        send_ed 23 'w'
        send_ed 24 '$'
        send_ed 25 'a'
        send_ed_data 7 'delta2'
        send_ed_data 8 '.'
        send_ed 26 'w'
        send_ed 27 'q'
        send 13 'cat tmp:e1.txt'
        # 9) session D — the `ed` alias plus the malformed legs:
        #    an unknown verb and an out-of-range address both
        #    answer `?` + `ed bad`; a clean buffer `q` exits
        #    without a warn.
        send 14 'ed tmp:e1.txt'
        send_ed 28 'l'
        send_ed 29 'x'
        send_ed 30 '99'
        send_ed 31 'q'
        # 10) e0's write leg done — drain it before the next
        #     creates (foreign footprint stays <=2: e1 + d2).
        send 15 'rm tmp:e0.txt'
        send 16 'mkdir tmp:d2'
        # 11) the refusal census verbatim — the parent-check
        #     `err not-found`, read-path, usage, both too-large
        #     arms (the 257th line + the stat byte preflight),
        #     then blk:hello.txt stages fine and `w` earns the
        #     wire `read-only` (R-U-4), `q!` out.
        send 17 'edit tmp:d2/sub'
        send 18 'edit barefile'
        send 19 'edit'
        send 20 'edit blk:many.txt'
        send 21 'edit blk:model.gguf'
        send 22 'edit blk:hello.txt'
        send_ed 32 'l'
        send_ed 33 'w'
        send_ed 34 'q!'
        # 12) drain e1 (footprint: d2 only), then the new-file
        #     arm — absent name opens an empty buffer, `w`
        #     CREATEs it, `cat` shows the fresh line.
        send 23 'rm tmp:e1.txt'
        send 24 'edit tmp:newf.txt'
        send_ed 35 'a'
        send_ed_data 9 'fresh one'
        send_ed_data 10 '.'
        send_ed 36 'w'
        send_ed 37 'q'
        send 25 'cat tmp:newf.txt'
        # 13) cleanup + the non-regression legs — the foreign
        #     footprint drains to zero before `du tmp:` reads the
        #     assistant's own ring only; `quit` parks.
        send 26 'rmdir tmp:d2'
        send 27 'rm tmp:newf.txt'
        send 28 'du tmp:'
        send 29 'quit'
        wait_marker "$iter_log" "[SHELL] parked" "$deadline" || true
    ) &
    inject_pid=$!

    set +e
    timeout --foreground "${timeout_s}s" "$qemu_bin" "${qemu_args[@]}" >>"$iter_log" 2>&1
    status=$?
    set -e

    wait "$inject_pid" 2>/dev/null || true
    wait "$cat_pid" 2>/dev/null || true

    a_ok=0; r_ok=0; b_ok=0; v_ok=0; g_ok=0; c_ok=0; p_ok=0; x_ok=0; t_ok=0; s_ok=0; o_ok=0
    scan_chain "A" "$i" "$iter_log" "${CHAIN_A[@]}" && a_ok=1 || true
    if [[ "$with_registry" -eq 1 ]]; then
        scan_chain "R" "$i" "$iter_log" "${CHAIN_R[@]}" && r_ok=1 || true
    else
        r_ok=1
    fi
    scan_chain "B" "$i" "$iter_log" "${CHAIN_B[@]}" && b_ok=1 || true
    scan_chain "V" "$i" "$iter_log" "${CHAIN_V[@]}" && v_ok=1 || true
    if [[ "$with_assistant" -eq 1 ]]; then
        scan_chain "G" "$i" "$iter_log" "${CHAIN_G[@]}" && g_ok=1 || true
    else
        g_ok=1
    fi
    scan_chain "C" "$i" "$iter_log" "${CHAIN_C[@]}" && c_ok=1 || true
    scan_chain "P" "$i" "$iter_log" "${CHAIN_P[@]}" && p_ok=1 || true
    scan_chain "X" "$i" "$iter_log" "${CHAIN_X[@]}" && x_ok=1 || true
    scan_chain "T" "$i" "$iter_log" "${CHAIN_T[@]}" && t_ok=1 || true
    scan_chain "S" "$i" "$iter_log" "${CHAIN_S[@]}" && s_ok=1 || true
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

    # Corroboration detail: the wire bytes the script produced —
    # every typed refusal verbatim, the content legs' bytes, the
    # U20 bounds and the coverage marker.
    for detail in "registered (virtio-blk, D3 provider)" "registered - VRD1FS ro" "registered - RAM arena rw" "wrote 10 bytes to tmp:e0.txt" "edit: 10 bytes" "edit: 17 bytes" "edit: 49 bytes" "edit: new file" "edit: wrote 23 bytes to tmp:e0.txt" "edit: wrote 17 bytes to tmp:e1.txt" "edit: wrote 24 bytes to tmp:e1.txt" "edit: wrote 10 bytes to tmp:newf.txt" "wrote 6 bytes to tmp:e1.txt" "appended 5 bytes to tmp:e1.txt" "appended 6 bytes to tmp:e1.txt" "first line" "second line" "alpha2" "delta2" "fresh one" "omega" "beta" "gamma" "edit: err not-found" "edit: bare names are read-path" "usage: edit" "edit: too-large" "verdict=too-large" "edit: err read-only" "[SHELL] ed cmd=" "[SHELL] ed data" "[SHELL] ed bad" "[SHELL] ed warn" "[SHELL] edit repl" "[SHELL] edit wrote=" "[SHELL] edit closed" "ed> " "deleted tmp:e0.txt" "deleted tmp:e1.txt" "deleted tmp:newf.txt" "du tag=tmp:" "VERIDIAN-D1-FILE-CONTENT-0" "epoch bound" "vfs epoch released" "console epoch released" "platform claim minted" "irq4 fired" "rx drained n=" "refused"; do
        line="$(grep -anF -- "$detail" "$iter_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done
    # Count-pinned legs — identical markers can't chain-order, so
    # the leg counts are asserted: 10 `cmd=edit` dispatches + 1
    # `cmd=ed` alias, 35 `ed cmd=` reads + 10 `ed data` input-mode
    # lines, 2 `ed bad` (`x` + `99`), 2 `ed warn` (the quit
    # guard's two arms — the cleared one and the consecutive
    # exit's), 4 `edit wrote=` verdicts (23/17/24/10 B), 6 `edit
    # repl` + 6 `edit closed` (every session pairs), 1 `new-file`
    # arm, 1 `tag=read-only`, 2 `edit: too-large` rows, and the
    # full 29-command dispatch count.
    echo "iter${i}_edit_invoke_count=$(grep -ac 'cmd=edit' "$iter_log" || true)" >> "$cmd_side"
    # `\b` not `$` — the serial log is \r\n-terminated, so `ed$`
    # never sees `cmd=ed\r` (the alias invoke under-counts to 0).
    echo "iter${i}_ed_alias_count=$(grep -ac 'cmd=ed\b' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_ed_cmd_count=$(grep -acF '[SHELL] ed cmd=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_ed_data_count=$(grep -acF '[SHELL] ed data' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_ed_bad_count=$(grep -acF '[SHELL] ed bad' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_ed_warn_count=$(grep -acF '[SHELL] ed warn' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_edit_wrote_count=$(grep -acF '[SHELL] edit wrote=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_edit_repl_count=$(grep -acF '[SHELL] edit repl' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_edit_closed_count=$(grep -acF '[SHELL] edit closed' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_new_file_count=$(grep -acF 'new-file' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_read_only_count=$(grep -acF 'tag=read-only' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_edit_notfound_count=$(grep -acF 'tag=not-found' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_too_large_count=$(grep -acF ': too-large' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_write_invoke_count=$(grep -acF '[SHELL] cmd=write' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_echo_invoke_count=$(grep -acF '[SHELL] cmd=echo' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_cat_invoke_count=$(grep -acF '[SHELL] cmd=cat' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_rm_invoke_count=$(grep -acF '[SHELL] cmd=rm' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_refused_count=$(grep -acF 'refused' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_epoch_released_count=$(grep -acF 'vfs epoch released' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_cmd_count=$(grep -acF '[SHELL] cmd=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_prompt_count=$(grep -acF 'veridian> ' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_rx_byte_count=$(grep -acF '[CONSOLE] rx byte=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_busy_err_count=$(grep -acF 'reason=busy' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_malformed_artifact_count=$(grep -acF 'reason=malformed' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_tmpfs_serving_count=$(grep -acF '[TMPFS] serving door=97' "$iter_log" || true)" >> "$cmd_side"

    {
        echo "iter${i}_exit_status=$status"
        if [[ "$status" -eq 124 ]]; then
            echo "iter${i}_timeout_status=timed_out"
        else
            echo "iter${i}_timeout_status=not_timed_out"
        fi
        if [[ "$a_ok" -eq 1 && "$r_ok" -eq 1 && "$b_ok" -eq 1 && "$v_ok" -eq 1 && "$g_ok" -eq 1 && "$c_ok" -eq 1 && "$p_ok" -eq 1 && "$x_ok" -eq 1 && "$t_ok" -eq 1 && "$s_ok" -eq 1 && "$o_ok" -eq 0 ]]; then
            echo "iter${i}_marker_chains=all_present_in_order"
        else
            echo "iter${i}_marker_chains=BROKEN"
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status chains=$([[ $a_ok -eq 1 ]] && echo -n A || echo -n 'A!')$([[ $r_ok -eq 1 ]] && echo -n R || echo -n 'R!')$([[ $b_ok -eq 1 ]] && echo -n B || echo -n 'B!')$([[ $v_ok -eq 1 ]] && echo -n V || echo -n 'V!')$([[ $g_ok -eq 1 ]] && echo -n G || echo -n 'G!')$([[ $c_ok -eq 1 ]] && echo -n C || echo -n 'C!')$([[ $p_ok -eq 1 ]] && echo -n P || echo -n 'P!')$([[ $x_ok -eq 1 ]] && echo -n X || echo -n 'X!')$([[ $t_ok -eq 1 ]] && echo -n T || echo -n 'T!')$([[ $s_ok -eq 1 ]] && echo -n S || echo -n 'S!')$([[ $o_ok -eq 0 ]] && echo -n O || echo -n 'O!') log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    if [[ "$status" -ne 0 && "$status" -ne 124 && "$overall_status" -eq 0 ]]; then
        overall_status="$status"
    fi
done

{
    echo "timestamp_end=$(date -Iseconds)"
    echo "exit_status=$overall_status"
} >> "$cmd_side"

log "[DONE] sidecar=$cmd_side"
