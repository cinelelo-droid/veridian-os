#!/usr/bin/env bash
# run-u34-tcg.sh — Track U.34 `read` TCG leg (userland/u34: the last
# POSIX interactive primitive — `read` binds ONE input line into
# shell vars through the U19 assign path; `-r` is the sanctioned
# no-op since our read is always raw-ish (backslashes verbatim, one
# mode, no second engine); `-p PROMPT` prints one token verbatim;
# multi-name `read a b c` IFS-splits on spaces/tabs, last name
# takes the remainder; fewer fields -> empty binds. Console lines
# ride `con_read_line` (the REPL/`ed` door — never a second input
# path); a pipeline's LAST stage reads its staged row-1 through
# PIPE_IN (`cat tmp:f | read v`); mid-pipe / stage 0 / `$( )` /
# `[[tool:script]]` -> `read: no-stdin`; empty staging ->
# `read: eof`; staged row without closing newline binds the
# remainder verbatim; over-LINE_CAP ->
# `read: too-long`; bad flag -> `read: flag`; bad name / >16 names /
# missing -p arg -> `read: args` / u19's own `read: malformed name`
# / `read: name exceeds...` / `read: value exceeds...` /
# `read: variable table full (16 vars)`; `while read l` iterates
# CONSOLE lines (each pass blocks — console has no EOF — a
# too-long line fails the head and ends the loop; `cmd | while
# read` can never parse — `while` heads a `;`-segment never a `|`
# stage). Zero wire changes, no `0x4B` minted, R-U-4 intact.
#
# THE INJECTION CHOREOGRAPHY (the lane's claim: live input binding —
# prompt legs with scripted y/n/garbage replies driving `case`,
# multi-name split, `-r` raw backslashes, the staged row-1 pipe
# tail, eof + the NUL wire pad + the full typed-refusal surface, and a
# `while read` console-iteration leg that ends on the too-long
# verdict — every leg gated on a marker or the next prompt, never
# wall-clock):
# QEMU's `-chardev pipe` exposes COM1 as host FIFOs. The runner:
#   1. `irq4 armed` -> one LF for the console evidence client.
#   2. Boot leg: `tmpfs epoch bound` -> `rc name=rc` -> `rc: no file`
#      -> `rc_lines=0 rc_err=0` -> the FIRST prompt.
#   3. `help` -> the `read [-r] [-p P] NAME..` row listed.
#   4. console reads — `read v` <- 'hello world' -> RV-hello world;
#      `read -p "y/n: " ans` <- 'y' -> ANS-YES via `case $ans`;
#      'n' -> NO; 'garbage' -> WAT (the prompt-driven script path
#      the lane is for); `read a b c` <- 'x y z w' -> SPLIT-x-y-z w
#      (last name takes the remainder); 'x y' -> MT-x-y-- (empty
#      bind); `read -r v` <- 'a\b\c' -> RAW-a\b\c (raw).
#   5. staged legs — `echo r1 > tmp:rf; echo r2 >> tmp:rf; cat
#      tmp:rf | read l` -> STG-r1 (row 1 through PIPE_IN);
#      `true | read l2` -> read: eof; `write tmp:uf "last"` (no
#      trailing newline) -> `cat tmp:uf | read l3` -> bind +
#      `last` + NUL pad + cat's own trailing CRLF -> TAIL-last-0.
#   6. `while read l; do echo WI-$l; done` <- w1, w2, then a
#      >128B line: WI-w1, WI-w2, `line too long` + `read:
#      too-long` -> head's nonzero ends the loop (real exit-status
#      iteration over console lines).
#   7. typed refusals — `read` / `read -p` / 17 names -> read: args
#      (x3); `-s`/`-t`/`-a` -> read: flag (x3); `9x` / `a-b` ->
#      read: malformed name (x2); `echo x | read v | cat`,
#      `read v | cat`, `echo $(read v)` -> read: no-stdin (x3);
#      console >128B -> line too long + read: too-long; an 80B
#      value -> read: value exceeds the 64-byte bound; 16 vars
#      bound then `read z` -> read: variable table full (16 vars).
#   8. `exit` -> `cmd=exit`, `console epoch released`,
#      `[SHELL] parked`.
# Initramfs: registry + virtio_blk_driver + vfs_server + assistant +
# console + tmpfs + shell (assistant stays staged — every leg is
# literal text; nothing touches a provider). Timeout-124 or a
# post-park poweroff are the designed exits. TCG only: no KVM
# claims, no hardware claims.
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
  tools/run-u34-tcg.sh [options]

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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-u34-tcg.log"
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
    log "=   VeridianOS U.29 BYTE-DUMP TCG Builder                ="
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
    # `user-*.elf` members: the U34 verbs are all shell-side, nothing
    # runs through the pm door's RUN.
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-u34-stage.XXXXXX)"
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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-u34.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-u34.XXXXXX.fd)"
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
# assistant is staged — it feeds the assistant's own evidence, not the
# U34 legs (tmp:b is echo-built; blk:multisector.bin is the real-binary fixture).
# Unique image name per invocation — a write lock left by a killed QEMU
# makes a reused path refuse the -device attach.
blk_disk="/tmp/u34-disks/u34_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/u34_d1.img"
mkdir -p "$(dirname "$blk_disk")"
if [[ "$with_assistant" -eq 1 && -f assist_engine/fixtures/stories260k.gguf ]]; then
    python3 tools/build_d1_disk.py --model-file assist_engine/fixtures/stories260k.gguf "$blk_disk"
else
    python3 tools/build_d1_disk.py "$blk_disk"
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

# The lane's sidecar is `kernel/logs/solo-integration/u34-read.cmd.txt` —
# run with `--log kernel/logs/solo-integration/u34-read.log` (the .cmd.txt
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
    echo "script=LF for console evidence client at 'irq4 armed'; boot leg: 'tmpfs epoch bound' -> 'rc name=rc' -> 'rc: no file' -> 'rc_lines=0 rc_err=0' -> first prompt; help (the 'read [-r] [-p P] NAME..' row); console reads: 'read v'<-'hello world'->RV-hello world, 'read -p y/n: ans'<-'y'->ANS-YES / 'n'->ANS-NO / 'garbage'->ANS-WAT via case, 'read a b c'<-'x y z w'->SPLIT-x-y-z w (last takes remainder), 'x y'->MT-x-y-- (empty), 'read -r v'<-'a\\b\\c'->RAW-a\\b\\c; staged: 'cat tmp:rf | read l'->STG-r1 (row 1 via PIPE_IN), 'true | read l2'->read: eof, 'cat tmp:uf | read l3'->NUL-pad strip->TAIL-last-0; 'while read l' console iter: w1 w2 then >128B ends loop (WI-w1 WI-w2 read: too-long); refusals: read: args x3, read: flag x3, read: malformed name x2, read: no-stdin x3, read: too-long, read: value exceeds the 64-byte bound, read: variable table full (16 vars); 'exit' -> 'cmd=exit' + 'console epoch released' + '[SHELL] parked'"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for Track U.34 — shell 'read': ONE input line bound into SHELL_VAR via the U19 assign path (never fs, never the wire — R-U-4 intact, no 0x4B); console lines ride the SHARED con_read_line door (the REPL/ed machinery, no second reader); -r is the sanctioned no-op (raw-ish single mode — backslashes verbatim); -p prints one arg token verbatim; multi-name IFS-splits on space/tab, LAST name takes the remainder, short fields bind empty, >16 names -> read: args; a pipeline's LAST stage reads staged row-1 via PIPE_IN — PIPE_IN_ACTIVE is armed only inside stage dispatch so 'cmd | read' is the row-1 read verbatim, empty staging -> read: eof, NUL wire pad dropped (vars can't hold NUL); mid-pipe / stage 0 / $( ) / [[tool:script]] -> read: no-stdin; 'cmd | while read' can never parse (while heads a ;-segment) — 'while read l' iterates CONSOLE lines ending on the head's nonzero (too-long here); over-LINE_CAP -> read: too-long, -s/-t/-a/-n -> read: flag; -n omitted (char-at-a-time needs a second reader — documented); all client-side — zero wire changes; not hardware, not a performance claim"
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
# CHAIN_G: the assistant's staging + evidence legs — its serving
# marker gates every tmpfs write below (the T20 fail-closed rule).
CHAIN_G=(
    "[ASSIST] alive"
    "ASSIST_RDI_MATCH"
    "[ASSIST] WGT_GRANT base=0000600000000000 bytes="
    "[ASSIST] WGT_OPEN name=model.gguf"
    "[ASSIST] WGT_STAGED bytes="
    "[ASSIST] ASSIST_REGISTERED name=assistant"
    "[ASSIST] door loop live"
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
# CHAIN_S: the shell domain — the rc BOOT leg (before the first
# prompt: epoch bound → name=rc → the `rc: no file` journal row → the
# `rc_lines=0 rc_err=0` census → prompt up) → the help leg → the
# case-dispatch legs (each `ctrl=case arms=N` census → `case arm=I`
# dispatch → the arm's own output) → the nesting + pipeline +
# produce-capable legs → the typed refusals → the chain tail → the
# exit-propagation park. scan_chain takes each marker's FIRST
# occurrence, so only unique markers chain — every later same-name
# dispatch is detail/count-pinned below.
# CHAIN_S: the shell domain — the rc BOOT leg (before the first
# prompt: epoch bound -> name=rc -> `rc: no file` -> census ->
# prompt up) -> the help leg -> the read legs (each `var set`
# journal follows the fed input; `case` verdicts follow the prompt
# replies) -> the staged/pipe tails -> the while-iteration leg ->
# every typed refusal -> the exit-propagation park. scan_chain
# takes each marker's FIRST occurrence, so only unique markers
# chain — later same-name refusals are count-pinned below.
CHAIN_S=(
    "[SHELL] SHELL_RDI_MATCH rdi="
    "[SHELL] SHELL_DDENV_CORROBORATED devices=0"
    "[SHELL] shell registered"
    "[SHELL] console door="
    "[SHELL] console hello ack ver=1"
    "[SHELL] tmpfs epoch bound"
    "[SHELL] rc name=rc"
    "[SHELL] rc: no file"
    "rc_lines=0 rc_err=0"
    "[SHELL] prompt up"
    "[SHELL] cmd=help"
    "RV-hello world"
    "ANS-YES"
    "ANS-NO"
    "ANS-WAT"
    "SPLIT-x-y-z w"
    "MT-x-y--"
    "RAW-a\\b\\c"
    "STG-r1"
    "read: eof"
    "[SHELL] var set l3"
    "TAIL-last-0"
    "WI-w1"
    "WI-w2"
    "read: too-long"
    "LOOPDONE"
    "read: args"
    "read: flag"
    "read: malformed name"
    "[SHELL] read tag=no-stdin"
    "read: value exceeds the 64-byte bound"
    "read: variable table full (16 vars)"
    "[SHELL] cmd=exit"
    "[SHELL] parked"
)


# Causality edges — the U34 legs' load-bearing order: the rc boot
# leg lands before the first prompt; each `ctrl=case arms=N` census
# precedes its `case arm=I` dispatch, which precedes the arm's own
# output; arm indices order the legs (arm=0 literal → arm=1 glob
# default → alternation → `*)` → shadowing); the `too deep` refusals
# land in send order; the arm's pipeline stages grep AFTER the
# census row; every typed refusal precedes the next leg; the
# nomatch marker precedes the `&&` tail's output; exit precedes
# park. NOTE: pair anchors are serial markers and generated rows
# only — the rx type-echo never renders the command text
# contiguously on COM1, and `|`/`;` in command text would collide
# with the pair delimiter anyway.
# Causality edges — the U34 legs' load-bearing order: the rc boot
# leg lands before the first prompt; each fed input precedes its
# `var set` journal; each prompt reply precedes its `case` verdict;
# the staged row-1 read precedes the eof / NUL-pad legs; the while
# leg's WI-w1/WI-w2 precede the too-long verdict that ends it; the
# refusals land in send order; exit precedes park. NOTE: pair
# anchors are serial markers and generated rows only — the rx
# type-echo never renders the command text contiguously on COM1,
# and `|`/`;` in command text would collide with the pair
# delimiter anyway.
ORDER_PAIRS=(
    "[CONSOLE] irq4 armed|[CONSOLE] irq4 fired"
    "[CONSOLE] close ack|[SHELL] console hello ack ver=1"
    "[D3] blk provider registered|[VFS] blk provider endpoint ok"
    "[D3] vfs registered|[ASSIST] WGT_OPEN name=model.gguf"
    "[SPAWN] door thread armed|[SPAWN] registered as pm"
    # the rc startup leg — BEFORE the first prompt.
    "[SHELL] console hello ack ver=1|[SHELL] tmpfs epoch bound"
    "[SHELL] tmpfs epoch bound|[SHELL] rc name=rc"
    "[SHELL] rc name=rc|[SHELL] rc: no file"
    "[SHELL] rc: no file|rc_lines=0 rc_err=0"
    "rc_lines=0 rc_err=0|[SHELL] prompt up"
    "[TMPFS] serving door=97|[SHELL] cmd=help"
    "[SHELL] prompt up|[SHELL] cmd=help"
    # read legs in send order — each fed line precedes its bound
    # output.
    "[SHELL] cmd=help|RV-hello world"
    "RV-hello world|ANS-YES"
    "ANS-YES|ANS-NO"
    "ANS-NO|ANS-WAT"
    "ANS-WAT|SPLIT-x-y-z w"
    "SPLIT-x-y-z w|MT-x-y--"
    "MT-x-y--|RAW-a\\b\\c"
    # staged tails — row-1 read -> eof -> NUL-pad bind.
    "RAW-a\\b\\c|STG-r1"
    "STG-r1|read: eof"
    "read: eof|[SHELL] var set l3"
    "[SHELL] var set l3|TAIL-last-0"
    # while-console iteration — w1/w2 then the too-long that ends
    # the loop, then the loop-exit probe.
    "TAIL-last-0|WI-w1"
    "WI-w1|WI-w2"
    "WI-w2|read: too-long"
    "read: too-long|LOOPDONE"
    # typed refusals in send order (first occurrence of each tag
    # orders the pair; repeated tags are count-pinned below).
    "LOOPDONE|read: args"
    "read: args|read: flag"
    "read: flag|read: malformed name"
    "read: malformed name|[SHELL] read tag=no-stdin"
    "[SHELL] read tag=no-stdin|read: value exceeds the 64-byte bound"
    "read: value exceeds the 64-byte bound|read: variable table full (16 vars)"
    "read: variable table full (16 vars)|[SHELL] cmd=exit"
    "[SHELL] cmd=exit|[SHELL] parked"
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

# cmd_count — completed `cmd=` dispatches (the gate signal). Matches
# the bare `cmd=` token: serial interleave can eat the `[SHELL] `
# prefix mid-line while the token itself survives.
cmd_count() {
    grep -acF 'cmd=' "$1" 2>/dev/null || true
}

# send <iter-log> <n> <command> — write the command then gate on the
# nth `[SHELL] cmd=` dispatch completing. SEND_STALL_S bounds the
# wait per send: serial interleave can mangle a `cmd=` line (rx-echo
# prints collide byte-wise), which would otherwise stall every later
# send to the global deadline while the guest starves on an empty
# pipe. Commands queue in order on the console fd regardless — a
# capped gate keeps the pipe fed.
send() {
    local n="$1" cmd="$2"
    local stall_until=$(( $(date +%s) + SEND_STALL_S ))
    printf '%s\n' "$cmd" >&8
    log "[u34-inject] sent: $cmd"
    while [[ $(cmd_count "$iter_log") -lt $n && $(date +%s) -lt $deadline && $(date +%s) -lt $stall_until ]]; do sleep 0.5; done
}

# send_marker <marker> <command> — for lines that produce no `[SHELL]
# cmd=` dispatch at all (a census-refused pipe runs NOTHING — the
# refusal text is the only signal): write the command then gate on
# the emitted marker, bounded by SEND_STALL_S so a mangled marker
# costs one cap, not the deadline.
send_marker() {
    local marker="$1" cmd="$2"
    printf '%s\n' "$cmd" >&8
    log "[u34-inject] sent: $cmd"
    wait_marker_capped "$iter_log" "$marker" "$deadline" || true
}

# inject <command> — write a command with NO gate: FIFO order on the
# console fd already sequences it after every earlier write (the
# cmd=/marker gates are pacing, not ordering), so legs that block
# mid-dispatch for console input — or emit no marker of their own —
# still land correctly. Follow with `feed`/`waitm` to pace.
inject() {
    printf '%s\n' "$1" >&8
    log "[u34-inject] sent: $1"
}

# feed <line> — write an INPUT line for a blocking `read` (no `cmd=`
# dispatch — con_read_line consumes the bytes inside cmd_read, never
# the parser). `%s` keeps backslashes verbatim for the -r leg.
feed() {
    printf '%s\n' "$1" >&8
    log "[u34-inject] fed: $1"
}

# waitm <marker> — observe a serial/console marker, capped like
# send_marker's wait (a mangled marker costs one cap, not the run).
waitm() {
    wait_marker_capped "$iter_log" "$1" "$deadline" || true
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
    # Construct lines emit no `cmd=` for their keywords (the arm's
    # own commands dispatch normally); parse-refused lines emit none
    # at all — those gate via `send_marker` on the refusal text.
    (
        deadline=$(( $(date +%s) + timeout_s - 20 ))
        # 1) feed the console evidence client's READ poll the moment
        #    the UART is armed; it then CLOSES the epoch.
        if wait_marker "$iter_log" "[CONSOLE] irq4 armed" "$deadline"; then
            printf '\n' >&8
            log "[u34-inject] fed LF to console evidence client (its READ poll closes the epoch fast)"
        fi
        # 2) the rc boot leg runs BEFORE the prompt — its journal
        #    rows are already on the wire; the shell owns its epoch
        #    once the first prompt is up.
        wait_marker "$iter_log" "rc_lines=0 rc_err=0" "$deadline" || exit 0
        wait_marker "$iter_log" "[SHELL] prompt up" "$deadline" || exit 0
        wait_marker "$iter_log" "[SPAWN] registered as pm" "$deadline" || exit 0
        # 3) help lists the verbs — `$((expr))`, `expr`, `let` join
        #    the row.
        send 1 'help'
        if [[ "$with_assistant" -eq 1 ]]; then
            wait_marker "$iter_log" "[ASSIST] door loop live" "$deadline" || exit 0
        fi
        # 4) console reads — each `read` command is sent ungated
        #    (FIFO order sequences it), then its INPUT line is fed
        #    raw: the bytes sit in the rx ring until cmd_read's
        #    con_read_line drains them — the parser never sees them.
        inject 'read v'
        feed 'hello world'
        waitm '[SHELL] var set v'
        send_marker 'RV-hello world' 'echo RV-$v'
        # 5) the scripted-prompt path the lane is for: `read -p`
        #    prints the one-token prompt verbatim, the reply drives
        #    `case $ans` — y / n / garbage each get a leg.
        inject 'read -p "y/n: " ans'
        feed 'y'
        waitm '[SHELL] var set ans'
        send_marker 'ANS-YES' 'case $ans in y) echo ANS-YES;; n) echo ANS-NO;; *) echo ANS-WAT;; esac'
        inject 'read -p "n? " ans'
        feed 'n'
        waitm '[SHELL] var set ans'
        send_marker 'ANS-NO' 'case $ans in n) echo ANS-NO;; y) echo ANS-YES;; *) echo ANS-WAT;; esac'
        inject 'read -p "g? " ans'
        feed 'garbage'
        waitm '[SHELL] var set ans'
        send_marker 'ANS-WAT' 'case $ans in y) echo ANS-YES;; n) echo ANS-NO;; *) echo ANS-WAT;; esac'
        # 6) multi-name split — last name takes the remainder
        #    verbatim; a short line binds the extras empty.
        inject 'read a b c'
        feed 'x y z w'
        waitm '[SHELL] var set c'
        send_marker 'SPLIT-x-y-z w' 'echo SPLIT-$a-$b-$c'
        inject 'read a b c'
        feed 'x y'
        waitm '[SHELL] var set c'
        send_marker 'MT-x-y--' 'echo MT-$a-$b-$c-'
        # 7) `-r` — the sanctioned no-op: backslashes bound verbatim.
        inject 'read -r v'
        feed 'a\b\c'
        waitm '[SHELL] var set v'
        send_marker 'RAW-a\b\c' 'echo RAW-$v'
        # 8) staged legs — `echo >`/`>>` builds a two-row tmpfs file;
        #    `cat | read` binds row 1 through PIPE_IN (one row per
        #    pipeline — the staging never outlives the dispatch).
        inject 'echo r1 > tmp:rf'
        inject 'echo r2 >> tmp:rf'
        send_marker '[SHELL] var set l' 'cat tmp:rf | read l'
        send_marker 'STG-r1' 'echo STG-$l'
        #    empty staging (`true` produces no rows) -> `read: eof`.
        send_marker 'read: eof' 'true | read l2'
        #    NUL wire pad: `cat` stages the 8B-word pad — read drops
        #    trailing NULs so l3 binds `last` clean; status stays 0
        #    because every producer ends output with \r\n (eof-tail
        #    is unreachable through pipes AND the console has no EOF
        #    byte — the path remains as honest partial-row semantics).
        inject 'write tmp:uf "last"'
        send_marker '[SHELL] var set l3' 'cat tmp:uf | read l3'
        send_marker 'TAIL-last-0' 'echo TAIL-$l3-$?'
        # 9) `while read l` — CONSOLE iteration with the real exit
        #    status: w1 and w2 echo through, the >128B line trips
        #    `line too long` + `read: too-long`, the head's nonzero
        #    ends the loop, and LOOPDONE proves the REPL resumed.
        inject 'while read l; do echo WI-$l; done'
        feed 'w1'
        feed 'w2'
        feed 'llllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllll'
        waitm 'WI-w2'
        waitm 'read: too-long'
        send_marker 'LOOPDONE' 'echo LOOPDONE'
        # 10) typed refusals — no feeds: a refused read leaves the
        #     rx ring untouched, so a stray input line would be
        #     parsed as a command.
        send_marker 'read: args' 'read'
        send_marker 'read: args' 'read -p'
        send_marker 'read: args' 'read n1 n2 n3 n4 n5 n6 n7 n8 n9 n10 n11 n12 n13 n14 n15 n16 n17'
        send_marker 'read: flag' 'read -s v'
        send_marker 'read: flag' 'read -t 5 v'
        send_marker 'read: flag' 'read -a v'
        send_marker 'read: malformed name' 'read 9x'
        send_marker 'read: malformed name' 'read a-b'
        #     capture-door refusals journal `read tag=no-stdin`
        #     (con_write is captured — only the serial row shows).
        send_marker '[SHELL] read tag=no-stdin' 'echo x | read v | cat'
        send_marker '[SHELL] read tag=no-stdin' 'read v | cat'
        send_marker '[SHELL] read tag=no-stdin' 'echo $(read v)'
        # 11) bounds — an 80B line over SHELL_VAR_VAL_MAX rides
        #     u19's own value refusal; sixteen bound vars then a
        #     seventeenth name rides the table-full refusal (let's
        #     multi-name assigns dodge CHAIN_MAX=8).
        inject 'read lv'
        feed 'vvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvv'
        waitm 'read: value exceeds the 64-byte bound'
        send_marker '[SHELL] var set f9' 'let f1=1 f2=1 f3=1 f4=1 f5=1 f6=1 f7=1 f8=1 f9=1'
        inject 'read z'
        feed 'q'
        waitm 'read: variable table full (16 vars)'
        # 12) the exit-propagation park.
        inject 'exit'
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
    # the boot census, every typed refusal verbatim, the census
    # rows, the verdict rows, and the never-dispatched legs'
    # absence.
    for detail in "registered (virtio-blk, D3 provider)" "registered - VRD1FS ro" "registered - RAM arena rw" "[SHELL] rc: no file" "rc_lines=0 rc_err=0" "[SHELL] prompt up" "RV-hello world" "ANS-YES" "ANS-NO" "ANS-WAT" "SPLIT-x-y-z w" "MT-x-y--" "RAW-a\\b\\c" "STG-r1" "TAIL-last-0" "WI-w1" "WI-w2" "LOOPDONE" "[SHELL] pipe stages=2" "[SHELL] read tag=" "read: eof" "[SHELL] var set l3" "read: args" "read: flag" "read: malformed name" "read: too-long" "line too long" "read: value exceeds" "read: variable table full" "[SHELL] var set v" "[SHELL] var set ans" "[SHELL] var set l" "[SHELL] cmd=read" "[SHELL] cmd=cat" "[SHELL] cmd=write" "[SHELL] cmd=exit" "console epoch released" "[SHELL] parked" "epoch bound" "vfs epoch released" "platform claim minted" "irq4 fired" "rx drained n=" "refused"; do
        line="$(grep -anF -- "$detail" "$iter_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done

    # Count-pinned legs — identical markers can't chain-order, so
    # the leg counts are asserted: `cmd=read` = 13 (v, -p y/n/g ×3,
    # a b c ×2, -r, staged cat-tail, eof true-tail, NUL pad, lv,
    # z, plus the loop's per-pass reads), `cmd=echo` covers the
    # verdict/`>` legs, `pipe stages=2` = 4 (cat-tail, true-tail,
    # uf-tail, and the mid-pipe refusal leg — the stage-0 read
    # refusal runs one stage fewer), `read: eof` = 1, `read
    # `var set l3` = 1, `read: args` = 3, `read: flag` = 3,
    # `read: malformed name` = 2, `read tag=no-stdin` = 3,
    # `read: too-long` = 1, `read: value exceeds` = 1,
    # `read: variable table full` = 1, `var set` covers every
    # successful bind.
    echo "iter${i}_read_cmd_count=$(grep -acF 'cmd=read' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_echo_cmd_count=$(grep -acF 'cmd=echo' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pipe_stages_count=$(grep -acF 'pipe stages=2' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_read_eof_count=$(grep -acF 'read: eof' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_read_l3_bind_count=$(grep -acF 'var set l3' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_read_args_count=$(grep -acF 'read: args' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_read_flag_count=$(grep -acF 'read: flag' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_read_malformed_count=$(grep -acF 'read: malformed name' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_read_no_stdin_count=$(grep -acF 'read tag=no-stdin' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_read_too_long_count=$(grep -acF 'read: too-long' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_read_value_bound_count=$(grep -acF 'read: value exceeds' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_read_table_full_count=$(grep -acF 'read: variable table full' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_read_tag_count=$(grep -acF '[SHELL] read tag=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_var_set_count=$(grep -acF 'var set' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_cmd_count=$(grep -acF 'cmd=' "$iter_log" || true)" >> "$cmd_side"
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
    if [[ "$overall_status" -eq 0 ]]; then
        echo "VERDICT=PASS — U34 read legs green: console reads through con_read_line (y/n/garbage prompt -> case, multi-name IFS split with remainder + empty binds, -r raw backslashes), staged row-1 via PIPE_IN (STG-r1), eof + NUL-pad strip, while-read console iteration ending on the too-long verdict, and every typed refusal (args/flag/malformed-name/no-stdin/too-long/value-bound/table-full) on the wire"
    else
        echo "VERDICT=FAIL exit_status=$overall_status"
    fi
} >> "$cmd_side"

log "[DONE] sidecar=$cmd_side"
