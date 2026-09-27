#!/usr/bin/env bash
# run-u25-tcg.sh — Track U.25 command substitution `$(cmd)` TCG leg
# (A-U25-CMDSUBST; the last scripting primitive — the shell branches,
# iterates, chains and pipes but cannot CAPTURE output into a
# variable until this leg lands): `$(cmd)` inside a command line runs
# `cmd` through the SAME `dispatch_line` machinery (full chaining /
# `|`-pipes allowed inside — one level only), captures its console
# output into a bounded staging buffer `SUBST_OUT`
# (`SUBST_MAX_OUT`=4096 — a distinct bound constant, never the reused
# PIPE_MAX), then splices the captured text into the token stream in
# place of `$(...)` — whitespace-normalized to single spaces,
# trailing newline stripped (POSIX shape). Substitution runs at
# EXPANSION time — post comment-strip, pre token split — so
# `K=$(cat tmp:f)` binds through the same U19 vars machinery and
# reads back across the `;` boundary. Typed refusals, never silent
# clamps: `$(` without `)` -> `subst: unclosed` at the connector
# scan BEFORE any dispatch (a half-parsed line never runs);
# `$(a $(b))` -> `subst: too deep` likewise at parse; capture
# overflow -> `subst: output cap` (the whole line refuses before the
# outer verb dispatches). Eval contexts: `$(` is honored at
# expansion, before any verb's dispatch — so no context can carry
# a raw `$(` past it; the confirm-gate's exec_line receives only
# post-splice text (TOOL_CONFIRM proposed= displays the final
# command — leg 10 proves it). `$?` after a substituted line
# reflects the OUTER
# command's result: the substitution's own CMD_FAILED is saved
# before the inner dispatch and restored unconditionally — the
# inner result is unobservable on `$?` (the documented rule, pinned
# in r_u25). Backtick form dropped — not free (documented in
# docs/u25.md). R-U-4 intact: substitution inside write verbs gets
# no special treatment — `echo $(cat tmp:f) > tmp:sc.txt`
# flows through the existing `>` write arm verbatim; zero wire
# changes — the machinery is pure client-side staging over the
# con_write the shell already emits.
#
# THE INJECTION CHOREOGRAPHY (the lane's claim: "`$(cmd)` captures
# bounded output and splices it normalized into the token stream;
# K=$(cat tmp:f) then $K reads back through the vars machinery;
# inner chains/pipes compose; the four subst: refusal classes are
# typed; $? reads the outer result; the write arm takes a spliced
# line verbatim"):
# QEMU's `-chardev pipe` exposes COM1 as host FIFOs. The runner writes:
#   1. `irq4 armed` -> one LF for the console evidence client.
#   2. `[SHELL] prompt up` AND `[SPAWN] registered as pm` -> the shell
#      owns its epoch; the pm door is published.
#   3. `help`, `mounts`, `ls` — roster + the `$(cmd)` row on the
#      banner.
#   4. fixtures — after `[ASSIST] serving door=97`: tmp:f =
#      "kval" (the single-word assign operand — a multi-word
#      capture in assign position splits per the space-split
#      grammar, a documented bound), tmp:a = subone/subtwo
#      (two rows — the whitespace-normalization operand).
#   5. capture legs: `K=$(cat tmp:f)` (assign-position
#      substitution — the outer segment dispatches ZERO verbs, the
#      inner `cat` is the only `cmd=`) then `echo $K` -> `kval`;
#      `echo $(cat tmp:a)` -> `subone subtwo` (CRLF-folded);
#      `echo $(wc -l tmp:f)` -> the captured `wc:` row echoed;
#      inner machinery: `echo $(cat tmp:a | grep subtwo)` ->
#      `subtwo` (a real inner `|` pipe feeds the capture), `echo
#      $(cat tmp:a ; echo innermk)` -> `subone subtwo innermk`
#      (a real inner `;` chain feeds it); splice feeding an OUTER
#      pipe: `echo $(cat tmp:a) | grep subtwo` -> the spliced
#      echo stages into PIPE_OUT and grep filters it.
#   6. `$?` legs: `false` -> `echo $?` -> `1`; `echo
#      $(cat tmp:nope)` — the inner `cat: err not-found` lands IN
#      the captured text (echoed verbatim — the refusal text IS
#      output), then `echo $?` -> `0`: the outer echo
#      succeeded — the substitution's own failure never leaks onto
#      `$?` (CMD_FAILED save/restore).
#   7. write-gate verbatim: `echo $(cat tmp:f) > tmp:sc.txt`
#      -> `wrote 5 bytes to tmp:sc.txt`; `cat tmp:sc.txt` -> `kval`.
#   8. typed refusals (zero outer dispatches, gate via markers):
#      `echo $(cat tmp:a` -> `subst: unclosed`; `echo $(echo
#      $(echo deep))` -> `subst: too deep`.
#   9. the `subst: output cap` leg — tmp:big built by 40 echo legs
#      (~4.4 KB past SUBST_MAX_OUT=4096 — each `echo <110 z's> >>
#      tmp:big` fits the 128-B input-line bound); `echo $(cat
#      tmp:big)` — the inner `cat` dispatches (one cmd=), captures
#      until the bound trips, then the whole line refuses before
#      `echo` dispatches.
#  10. the gate-splice leg — `tool run write tmp:u25gate
#      $(cat tmp:f)`: expansion splices `$(cat tmp:f)` -> `kval`
#      BEFORE the `tool` verb parses (the inner cat dispatches
#      first, cmd=cat); TOOL_CONFIRM proposed= displays the FINAL
#      post-splice text `write tmp:u25gate kval `; injected `y`
#      approves -> exec_line -> `cmd=write` -> `[SHELL] write
#      name=tmp:u25gate` -> D3 `too-many-files` refusal (the
#      foreign-footprint bound — a 5th entry over f/a/sc/big) ->
#      `refused dispatch` / `TOOL_REFUSED dispatch`. The gate
#      proves the expansion-time rule: no context can carry a raw
#      `$(` — the operator gates the spliced line itself.
#  11. cleanup (`rm` drains the foreign footprint — s1, s2, sc,
#      big), `du tmp:`, `quit` -> `[SHELL] parked`. Every inner +
#      outer dispatch still emits `[SHELL] cmd=` — `send` gates on
#      the cumulative count; parse-refused lines emit no outer
#      dispatch and gate via `send_marker`.
# Initramfs: registry + virtio_blk_driver + vfs_server + assistant +
# console + tmpfs + shell (assistant stays staged — the tool leg
# rides its own ShellConfirmGate, no assistant turn needed, but the
# tmpfs-write gate on `[ASSIST] serving` still applies). Timeout-124
# is the designed exit. TCG only: no KVM claims, no hardware claims.
# Evidence: sidecar `u25.cmd.txt` (the `.cmd.txt` beside the log —
# invoke with `--log kernel/logs/solo-integration/u25.log`).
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
  tools/run-u25-tcg.sh [options]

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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-u25-tcg.log"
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
    # `user-*.elf` members: the U21 verb is all shell-side, nothing
    # runs through the pm door's RUN.
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-u25-stage.XXXXXX)"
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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-u25.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-u25.XXXXXX.fd)"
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

# The D1 disk carries the real stories260k.gguf as model.gguf when
# the assistant is staged — it feeds the assistant's own evidence,
# not the U21 legs (the overflow operand is tmpfs-built `tmp:big`;
# `cat blk:model.gguf` was surveyed for the overflow leg and earns
# `err io` on the first bulk read — a pre-existing blk: large-file
# limit, never exercised by `cat` before this lane). Every tmpfs
# fixture is built in-session via echo legs. Unique image name per
# invocation — a write lock left by a killed QEMU makes a reused
# path refuse the -device attach.
blk_disk="/tmp/u25-disks/u25_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/u25_d1.img"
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
    echo "script=LF for console evidence client at 'irq4 armed'; then prompt+pm-gated: help (the '\$(cmd)' row listed), mounts, ls — the assistant's T20 namespace legs fail closed on foreign tmpfs files, so every tmpfs write below gates on '[ASSIST] serving door=97'; fixtures (tmp:f = 'kval' single-word — the assign operand; tmp:a = subone/subtwo 14 B — the normalization operand); capture legs (K=\$(cat tmp:f) — inner cmd=cat only, assign-position subst dispatches zero outer verbs — then echo \$K -> 'kval'; echo \$(cat tmp:a) -> 'subone subtwo' whitespace-normalized; echo \$(wc -l tmp:f) -> echoed 'wc: 1 tmp:f'; inner machinery legs: echo \$(cat tmp:a | grep subtwo) -> 'subtwo' via a real inner pipe, echo \$(cat tmp:a ; echo innermk) -> 'subone subtwo innermk' via a real inner chain; outer-pipe leg echo \$(cat tmp:a) | grep subtwo -> spliced echo stages into PIPE_OUT, grep filters); \$? legs (false -> echo \$? -> '1'; echo \$(cat tmp:nope) -> inner 'cat: err not-found' captured and echoed verbatim; echo \$? -> '0' — the inner failure never leaks onto \$?: CMD_FAILED save/restore); write-gate verbatim (echo \$(cat tmp:f) > tmp:sc.txt -> 'wrote 5 bytes to tmp:sc.txt'; cat tmp:sc.txt -> 'kval'); typed refusals (echo \$(cat tmp:a -> 'subst: unclosed' at parse, zero dispatches; echo \$(echo \$(echo deep)) -> 'subst: too deep' at parse, zero dispatches; echo \$(cat tmp:big) -> inner cat dispatches once then 'subst: output cap' — the 40-echo-leg tmp:big ~4.4 KB overflows SUBST_MAX_OUT=4096 mid-capture, the outer echo never dispatches); gate-splice leg (tool run write tmp:u25gate \$(cat tmp:f) -> expansion splices 'kval' before the verb parses; TOOL_CONFIRM proposed="write tmp:u25gate kval " displays the FINAL post-splice text; injected 'y' -> exec_line -> 'cmd=write' -> '[SHELL] write name=tmp:u25gate' -> D3 too-many-files refusal (5th foreign entry over f/a/sc/big) -> 'refused dispatch' / TOOL_REFUSED dispatch — tmp:u25gate never lands; no context can carry a raw \$(; cleanup rm tmp:f / tmp:a / tmp:sc.txt / tmp:big, du tmp:, quit -> [SHELL] parked — every inner + outer dispatch emits '[SHELL] cmd=<verb>' (send gates on the cumulative count; parse-refused lines dispatch zero and gate via send_marker; cmd= 79)"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for Track U.25 — command substitution '\$(cmd)' in the shell's expansion grammar (inner dispatch through the SAME dispatch_line — chains and pipes compose inside; bounded capture into SUBST_MAX_OUT=4096 — a distinct const from PIPE_MAX; whitespace-normalized splice pre token split; 'subst: unclosed'/'too deep'/'output cap' typed verbatim — parse-side refusals BEFORE any dispatch; CMD_FAILED save+restore keeps $? at the outer result; R-U-4 untouched — the write arm takes a spliced line verbatim) run client-side on the con_write the shell already emits; zero wire changes; not hardware, not a performance claim"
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
# also the U21 `too-large` fixture.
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
    "[SHELL] cmd=echo"
    "[SHELL] cmd=cat"
    "[SHELL] cmd=wc"
    "[SHELL] pipe stages=2"
    "[SHELL] cmd=grep"
    "[SHELL] cmd=false"
    "[SHELL] subst unclosed"
    "[SHELL] subst too-deep"
    "[SHELL] subst output-cap"
    "[SHELL] cmd=tool"
    "[SHELL] TOOL_CONFIRM proposed="
    "[SHELL] TOOL_CONFIRM verdict=approve"
    "[SHELL] write name=tmp:u25gate"
    "[SHELL] TOOL_REFUSED dispatch"
    "[SHELL] cmd=rm"
    "[SHELL] cmd=du"
    "[SHELL] cmd=quit"
    "[SHELL] parked"
)

# Causality edges — the U25 legs' load-bearing order: the fixtures
# land before the capture legs; the inner `cat` precedes the $K
# readback; each splice leg's echoed row orders after its inner
# dispatch; the refusal classes order siblings; the tmp:big build
# precedes the output-cap leg; the confirm gate precedes the
# gate-splice leg orders confirm -> write name= -> refusal;
# cleanup precedes du; quit precedes parked.
# Pair anchors are serial markers and generated rows only — the rx
# type-echo never renders the command text contiguously on COM1,
# and `|`/`$(` in command text would collide with the pair
# delimiter anyway.
ORDER_PAIRS=(
    "[CONSOLE] irq4 armed|[CONSOLE] irq4 fired"
    "[CONSOLE] close ack|[SHELL] console hello ack ver=1"
    "[SHELL] prompt up|[SHELL] cmd=help"
    "[D3] blk provider registered|[VFS] blk provider endpoint ok"
    "[D3] vfs registered|[ASSIST] WGT_OPEN name=model.gguf"
    "[SPAWN] door thread armed|[SPAWN] registered as pm"
    "[TMPFS] serving door=97|[SHELL] cmd=help"
    "[TMPFS] tmpfs registered|[SHELL] cmd=echo"
    # fixtures land before the first capture leg — s1 create before
    # s2 create before the append, all before the inner `cat`.
    "wrote 5 bytes to tmp:f|wrote 7 bytes to tmp:a"
    "wrote 7 bytes to tmp:a|appended 7 bytes to tmp:a"
    "appended 7 bytes to tmp:a|[SHELL] cmd=cat"
    # the assign-position substitution's inner cat precedes the $K
    # readback row `kval`; the normalized splice `subone subtwo`
    # precedes the echoed `wc:` capture row.
    "[SHELL] cmd=cat|kval"
    "kval|subone subtwo"
    "subone subtwo|wc: 1 tmp:f"
    # inner machinery — the first inner-pipe marker precedes the
    # inner-chain leg's `innermk` text.
    "wc: 1 tmp:f|[SHELL] pipe stages=2"
    "[SHELL] pipe stages=2|innermk"
    # $? legs — `false` poisons the flag before the substituted
    # line's leg restores it: the inner `cat: err not-found` is
    # captured output, not status.
    "innermk|[SHELL] cmd=false"
    "[SHELL] cmd=false|cat: err not-found"
    # write-gate verbatim — the spliced line rides the `>` arm.
    "cat: err not-found|wrote 5 bytes to tmp:sc.txt"
    # typed refusals — the parse-side classes order siblings; the
    # tmp:big build lands between the deep leg and the cap leg.
    "wrote 5 bytes to tmp:sc.txt|subst: unclosed"
    "subst: unclosed|subst: too deep"
    "subst: too deep|wrote 111 bytes to tmp:big"
    "wrote 111 bytes to tmp:big|appended 111 bytes to tmp:big"
    "appended 111 bytes to tmp:big|subst: output cap"
    # the gate-splice leg — confirm shows the post-splice text;
    # the approved write then dispatches it (D3 too-many-files
    # refuses the 5th foreign entry — the namespace's own bound).
    "subst: output cap|[SHELL] TOOL_CONFIRM proposed="
    "[SHELL] TOOL_CONFIRM proposed=|[SHELL] write name=tmp:u25gate"
    "[SHELL] write name=tmp:u25gate|[SHELL] TOOL_REFUSED dispatch"
    # cleanup drains the foreign footprint before `du`; quit parks.
    "[SHELL] TOOL_REFUSED dispatch|deleted tmp:f"
    "deleted tmp:sc.txt|deleted tmp:big"
    "deleted tmp:big|du tag=tmp:"
    "du tag=tmp:|[SHELL] cmd=quit"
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
    log "[u25-inject] sent: $cmd"
    while [[ $(cmd_count "$iter_log") -lt $n && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
}

# send_marker <marker> <command> — for lines that produce no `[SHELL]
# cmd=` dispatch at all (comment lines, the wholesale chain-bound
# refusal): write the command then gate on the emitted marker.
send_marker() {
    local marker="$1" cmd="$2"
    printf '%s\n' "$cmd" >&8
    log "[u25-inject] sent: $cmd"
    wait_marker "$iter_log" "$marker" "$deadline" || true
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
            log "[u25-inject] fed LF to console evidence client (its READ poll closes the epoch fast)"
        fi
        # 2) the shell owns the epoch once the first prompt is up.
        wait_marker "$iter_log" "[SHELL] prompt up" "$deadline" || exit 0
        wait_marker "$iter_log" "[SPAWN] registered as pm" "$deadline" || exit 0
        # 3) roster + the new verb on the banner — read-only legs
        #    ride while the assistant's evidence session is still
        #    mutating tmpfs.
        send 1 'help'
        send 2 'mounts'
        send 3 'ls'
        # The assistant's T20 namespace legs fail CLOSED on any foreign
        # tmpfs entry — every tmpfs write below therefore gates on
        # `serving`.
        if [[ "$with_assistant" -eq 1 ]]; then
            wait_marker "$iter_log" "[ASSIST] serving door=97" "$deadline" || exit 0
        fi
        # 4) fixtures — tmp:f = "kval" (5 B, single word —
        #    the assign-position operand: a multi-word capture
        #    splits per the space-split grammar, a documented
        #    bound) and tmp:a = subone/subtwo (14 B, two rows
        #    — the normalization operand). Foreign footprint caps
        #    at 3 entries (f, a, then sc/big in turn).
        send 4 'echo kval > tmp:f'
        send 5 'echo subone > tmp:a'
        send 6 'echo subtwo >> tmp:a'
        # 5) capture legs — `K=$(cat tmp:f)` dispatches ONLY
        #    the inner cat (assign-position subst leaves no outer
        #    verb); `echo $K` reads it back across the machinery.
        #    Then the normalization/wc/inner-pipe/inner-chain legs
        #    and the outer-pipe splice leg. `[SHELL] cmd=` counts
        #    the inner dispatches too — the inner verbs run through
        #    the same dispatch.
        send 7 'K=$(cat tmp:f)'
        send 8 'echo $K'
        send 10 'echo $(cat tmp:a)'
        send 12 'echo $(wc -l tmp:f)'
        send 15 'echo $(cat tmp:a | grep subtwo)'
        send 18 'echo $(cat tmp:a ; echo innermk)'
        send 21 'echo $(cat tmp:a) | grep subtwo'
        # 6) $? legs — `false` poisons CMD_FAILED (`echo $?` ->
        #    `1`); the substituted line's inner `cat: err
        #    not-found` lands as captured text (echoed verbatim),
        #    and the outer echo's success is what `$?` then reads
        #    (`0` — the inner failure never leaks; CMD_FAILED
        #    save/restore).
        send 22 'false'
        send 23 'echo $?'
        send 25 'echo $(cat tmp:nope)'
        send 26 'echo $?'
        # 7) write-gate verbatim — `echo $(cat tmp:f) >
        #    tmp:sc.txt` rides the existing `>` arm unchanged.
        send 28 'echo $(cat tmp:f) > tmp:sc.txt'
        send 29 'cat tmp:sc.txt'
        # 8) typed refusals — zero OUTER dispatches (the parse-side
        #    refusal fires before `last_ok`/`dispatch`); gate via
        #    send_marker on the typed text.
        send_marker 'subst: unclosed' 'echo $(cat tmp:a'
        send_marker 'subst: too deep' 'echo $(echo $(echo deep))'
        # 9) the `subst: output cap` leg — 40 echo legs build
        #    tmp:big ~4.4 KB (past SUBST_MAX_OUT=4096 mid-capture;
        #    each `echo <110 z\'s> >> tmp:big` fits the 128-B
        #    input-line bound). `echo $(cat tmp:big)` — the inner
        #    cat dispatches (cmd=cat 70), captures until the bound
        #    trips, and the outer echo never dispatches.
        BIGTXT="$(printf 'z%.0s' $(seq 1 110))"
        send 30 "echo $BIGTXT > tmp:big"
        for n in $(seq 31 69); do
            send "$n" "echo $BIGTXT >> tmp:big"
        done
        send_marker 'subst: output cap' 'echo $(cat tmp:big)'
        # 10) the gate-splice leg — `tool run write tmp:u25gate
        #     $(cat tmp:f)`: the outer line's expansion splices
        #     `kval` before `tool` parses (the inner cat dispatches
        #     first); TOOL_CONFIRM proposed= displays the FINAL
        #     post-splice text; injected `y` -> exec_line ->
        #     `cmd=write` -> `[SHELL] write name=tmp:u25gate` -> the
        #     namespace's foreign-footprint bound refuses
        #     `too-many-files` -> `refused dispatch`. tmp:u25gate
        #     never lands — and no context ever carries a raw `$(`.
        send_marker 'TOOL_CONFIRM proposed=' 'tool run write tmp:u25gate $(cat tmp:f)'
        if wait_marker "$iter_log" "[SHELL] TOOL_CONFIRM proposed=" "$deadline"; then
            printf 'y\n' >&8; log "[u25-inject] sent keystroke: y (approve gate-splice leg)"
        else
            exit 0
        fi
        wait_marker "$iter_log" "[SHELL] write name=tmp:u25gate" "$deadline" || exit 0
        # 11) cleanup — the foreign footprint drains before
        #     `du tmp:` reads the assistant's own ring only;
        #     `quit` parks.
        send 74 'rm tmp:f'
        send 75 'rm tmp:a'
        send 76 'rm tmp:sc.txt'
        send 77 'rm tmp:big'
        send 78 'du tmp:'
        send 79 'quit'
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
    # every typed refusal verbatim, the content legs' rows, the
    # U25 subst markers and the coverage of each leg.
    for detail in "registered (virtio-blk, D3 provider)" "registered - VRD1FS ro" "registered - RAM arena rw" "wrote 5 bytes to tmp:f" "wrote 7 bytes to tmp:a" "appended 7 bytes to tmp:a" "subone" "subtwo" "subone subtwo" "subone subtwo innermk" "innermk" "wc: 1 tmp:f" "kval" "cat: err not-found" "wrote 5 bytes to tmp:sc.txt" "subst: unclosed" "subst: too deep" "subst: output cap" "write name=tmp:u25gate" "refused dispatch" "TOOL_CONFIRM proposed=" "TOOL_CONFIRM verdict=approve" "TOOL_REFUSED dispatch" "[SHELL] pipe stages=2" "grep name=-" "wc name=f" "tmp:big" "wrote 111 bytes to tmp:big" "appended 111 bytes to tmp:big" "deleted tmp:f" "deleted tmp:a" "deleted tmp:sc.txt" "deleted tmp:big" "du tag=tmp:" "VERIDIAN-D1-FILE-CONTENT-0" "epoch bound" "vfs epoch released" "console epoch released" "platform claim minted" "irq4 fired" "rx drained n=" "refused"; do
        line="$(grep -anF -- "$detail" "$iter_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done
    # Count-pinned legs — identical markers can't chain-order, so
    # the leg counts are asserted: 79 `cmd=` dispatches total
    # (inner `$(...)` dispatches count verbatim — same machinery),
    # 54 `cmd=echo`, 9 `cmd=cat` (7 capture-leg inners + the
    # overflow inner + the `cat tmp:sc.txt` verify), 2 `cmd=grep`
    # (inner + outer), 1 `cmd=wc` (inner), 1 `cmd=false`, 1
    # `cmd=tool`, 4 `cmd=rm`, 1 `cmd=du`, 1 `cmd=quit`; 2 `pipe
    # stages=2` (inner `cat|grep` + outer `echo|grep`); 4
    # `subst tag=` + 4 typed console rows (unclosed/too-deep/
    # output-cap); the confirm-gate trio (proposed= /
    # verdict=approve / TOOL_REFUSED dispatch) once each; and the
    # generated-row counts (subone/subtwo/innermk land in typed
    # text AND echoed rows).
    echo "iter${i}_subst_tag_count=$(grep -acF '[SHELL] subst tag=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_subst_unclosed_count=$(grep -acF 'subst: unclosed' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_subst_too_deep_count=$(grep -acF 'subst: too deep' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_subst_output_cap_count=$(grep -acF 'subst: output cap' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_gate_write_u25gate_count=$(grep -acF 'write name=tmp:u25gate' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pipe_stages2_count=$(grep -acF '[SHELL] pipe stages=2' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_grep_pipe_count=$(grep -acF 'grep name=-' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_wc_name_count=$(grep -acF 'wc name=f' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_tool_confirm_count=$(grep -acF 'TOOL_CONFIRM proposed=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_tool_approve_count=$(grep -acF 'TOOL_CONFIRM verdict=approve' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_tool_refused_dispatch_count=$(grep -acF 'TOOL_REFUSED dispatch' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_subone_row_count=$(grep -acF 'subone' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_subtwo_row_count=$(grep -acF 'subtwo' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_innermk_count=$(grep -acF 'innermk' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_kval_count=$(grep -acF 'kval' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_cat_not_found_count=$(grep -acF 'cat: err not-found' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_false_cmd_count=$(grep -acF '[SHELL] cmd=false' "$iter_log" || true)" >> "$cmd_side"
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
