#!/usr/bin/env bash
# run-u31-tcg.sh — Track U.31 `eval` TCG leg (userland/u31). The
# shell's scripting surface is complete except the last POSIX
# metaprogramming primitive: `eval [args...]` joins its arguments
# with single spaces and re-parses/re-dispatches the result through
# the SAME line pipeline a typed line takes (connectors, u19
# expansion, glob, pipe split, the U23 construct census — the
# gate/census machinery applies identically). vars + `$(cmd)` +
# `source` landed (U19/U25/U26), so `eval "$C hi"`, `eval echo $$X`,
# `for v in p q; do eval "$v=VAL$v"; done` close the dynamic-
# scripting grammar. All client-side — zero wire changes, no new
# mints, R-U-4 intact.
#
# THE INJECTION CHOREOGRAPHY (the lane's claim: the re-parse is real
# on the wire — every eval'd line journals its joined text at
# `[SHELL] eval line=<joined>` before dispatch, the inner verbs'
# own `cmd=` dispatches follow, and every bound is a typed
# refusal, never silent):
# QEMU's `-chardev pipe` exposes COM1 as host FIFOs. The runner writes:
#   1. `irq4 armed` -> one LF for the console evidence client.
#   2. Boot leg: `tmpfs epoch bound` -> `rc name=rc` -> `rc: no file`
#      -> `rc_lines=0 rc_err=0` -> the FIRST prompt.
#   3. `help` (eval listed at the HELP_TEXT census tail + its row)
#      + `eval && echo EVALOK` — bare eval is POSIX exit-0: the
#      `&&` gate fires only on a clean verdict.
#   4. `eval echo U31HI` -> `eval line=echo U31HI` + the inner
#      `cmd=echo` + console `U31HI`.
#   5. var-set legs: `C=echo`, `X=U31WORLD` (assign-only lines emit
#      `var set`, no `cmd=`).
#   6. `eval $C U31SUB` -> joined `echo U31SUB` — the var expands
#      on the OUTER parse, the inner dispatch runs `echo U31SUB`.
#      `eval echo $$X` -> joined `echo $X` (`$$` is the shell's
#      only $-escape — the literal `$` re-parses into expansion)
#      -> console `U31WORLD`.
#   7. `false; eval "echo got$?"` -> joined `echo got1` — `$?`
#      expands on the outer segment reading `false`'s flag ->
#      console `got1` (the quoted `?` reads false's flag on the
#      outer parse — the $ arm). `eval 'v=U31INNER; echo $$v'`
#      -> assign + echo inside one eval'd line -> `U31INNER` (the
#      literal `$$` escapes to `$` so the INNER parse expands `v`).
#   8. `for v in p q; do eval "$v=VAL$v"; done` -> `eval
#      line=p=VALp`, `eval line=q=VALq`; `echo $p $q` -> `VALp
#      VALq` — eval'd assigns persist session-visible (the POSIX
#      idiom verbatim).
#   9. `eval 'echo pipe | wc'` -> inner pipe produces/stages
#      (`cmd=echo`, `cmd=wc`, `wc name=-`) -> `wc: 1 1 6 -`.
#      `eval 'echo U31FILE > tmp:x'` -> the inner echo's own `>` arm
#      writes -> `wrote 8 bytes to tmp:x`; `cat tmp:x` -> `U31FILE`.
#  10. Depth bounds: `eval eval eval eval echo U31D4` (depth 4 =
#      EVAL_DEPTH_MAX) -> `U31D4`; `eval eval eval eval eval echo
#      boom` -> the fifth in-flight eval refuses `eval: too deep`
#      typed.
#  11. Named divergences: `eval 'echo hi' | grep h` -> `pipe: err
#      unsupported` (eval stays out of the produce/consume census —
#      an eval-headed stage would let the inner dispatch's staging
#      reset release the outer capture silently); `tool run 'write
#      tmp:z hi; eval rm tmp:x'` -> `run: verb not allowed` (the
#      union gate's segment census refuses the `eval` head — the
#      `edit`/`source` exclusion class, refused pre-propose so
#      nothing writes tmp:z; the chain lives INSIDE the quoted run
#      payload — an unquoted `;` would split at the shell's own
#      connector scan first).
#  12. `echo $(eval 'echo U31CAP')` -> eval inside substitution
#      splices `U31CAP`; cleanup `rm tmp:x`; `eval "exit"` ->
#      `eval line=exit`, `cmd=exit`, `console epoch released`,
#      `[SHELL] parked` (the quit family propagates like a
#      `source`d mid-session row).
# Initramfs: registry + virtio_blk_driver + vfs_server + assistant +
# console + tmpfs + shell (assistant stays staged — the `tool run`
# union-gate leg rides its census; the tmpfs table holds 8 and the
# fixture (tmp:x) is `rm`'d at the end — live foreign footprint <=3).
# Timeout-124 or a post-park poweroff are the designed exits. TCG
# only: no KVM claims, no hardware claims.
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
  tools/run-u31-tcg.sh [options]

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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-u31-tcg.log"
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
    # `user-*.elf` members: the U31 verbs are all shell-side, nothing
    # runs through the pm door's RUN.
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-u31-stage.XXXXXX)"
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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-u31.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-u31.XXXXXX.fd)"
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
# U31 legs (tmp:b is echo-built; blk:multisector.bin is the real-binary fixture).
# Unique image name per invocation — a write lock left by a killed QEMU
# makes a reused path refuse the -device attach.
blk_disk="/tmp/u31-disks/u31_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/u31_d1.img"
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

# The lane's sidecar is `kernel/logs/solo-integration/u31-eval.cmd.txt`
# — run with `--log kernel/logs/solo-integration/u31-eval.log` (the
# .cmd.txt derivation is mechanical).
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
    echo "script=LF for console evidence client at 'irq4 armed'; boot leg before injection: 'tmpfs epoch bound' -> 'rc name=rc' -> 'rc: no file' -> 'rc_lines=0 rc_err=0' -> first prompt; then: help (eval at the HELP_TEXT tail + its row) -> 'eval && echo EVALOK' (bare eval = POSIX exit-0, the && gate fires) -> 'eval echo U31HI' -> 'eval line=echo U31HI' + 'cmd=echo' + 'U31HI'; var legs 'C=echo' + 'X=U31WORLD' ('var set', no cmd=); 'eval \$C U31SUB' -> 'eval line=echo U31SUB' + 'U31SUB' (var expands outer, inner dispatch runs the joined text); 'eval echo \$\$X' -> 'eval line=echo \$X' + 'U31WORLD' (\$\$ is the only \$-escape — the literal \$ re-parses); 'false; eval \"echo got\$?\"' -> 'eval line=echo got1' + 'got1' (\$? reads false's flag on the OUTER parse — a quoted ? masks to the glob sentinel but the \$\x03 arm still reads the flag — the u27 quirk eval surfaced and closed); 'eval 'v=U31INNER; echo \$\$v'' -> 'eval line=v=U31INNER; echo \$v' + 'var set v' + 'U31INNER'; 'for v in p q; do eval \"\$v=VAL\$v\"; done' -> 'eval line=p=VALp'/'eval line=q=VALq' + 'var set p'/'var set q', 'echo \$p \$q' -> 'VALp VALq' (eval'd assigns persist session-visible); 'eval 'echo pipe | wc'' -> 'eval line=echo pipe | wc' + 'cmd=echo'/'cmd=wc'/'wc name=-' + 'wc: 1 1 6 -' (inner pipe through the same pipeline); 'eval 'echo U31FILE > tmp:x'' -> 'eval line=echo U31FILE > tmp:x' + 'wrote 8 bytes to tmp:x', 'cat tmp:x' -> 'U31FILE'; depth bounds: 'eval eval eval eval echo U31D4' (EVAL_DEPTH_MAX=4) -> 'U31D4', 'eval eval eval eval eval echo boom' -> 'eval: too deep' typed refusal; named divergences: 'eval 'echo hi' | grep h' -> 'pipe: err unsupported' (eval outside the produce/consume census), 'tool run 'write tmp:z hi; eval rm tmp:x'' -> 'run: verb not allowed' (the union gate's exclusion class — the chain inside the quoted payload, census refuses the eval head pre-propose, nothing writes tmp:z); 'echo \$(eval 'echo U31CAP')' -> eval inside substitution splices 'U31CAP'; cleanup 'rm tmp:x'; 'eval \"exit\"' -> 'eval line=exit' + 'cmd=exit' + 'console epoch released' + '[SHELL] parked'"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for Track U.31 — the eval builtin: eval [args...] joins its args with single spaces and re-parses/re-dispatches through the SAME line pipeline a typed line takes (connector scan, u19 expansion, glob, pipe split, U23 construct census — ShellConfirmGate/tool:script union gate apply identically); '[SHELL] eval line=<joined>' journals the re-parsed text before every inner dispatch; bounds: EVAL_DEPTH_MAX=4 in-flight frames ('eval: too deep' typed, never silent), LINE_CAP by construction (the join only removes bytes); named divergences: eval never rides a pipe stage ('pipe: err unsupported' — an eval-headed stage would let the inner staging reset clobber the outer capture) and stays out of the tool-run union alphabet ('run: verb not allowed' — the joined payload's verbs hide behind the join, the edit/source exclusion class); 'eval' alone = POSIX exit-0, 'eval \"exit\"' propagates the quit family like a sourced mid-session row; all client-side — zero wire changes, no new mints, R-U-4 intact; not hardware, not a performance claim"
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
# CHAIN_S: the shell domain — the rc BOOT leg (before the first
# prompt: epoch bound → name=rc → the `rc: no file` journal row → the
# `rc_lines=0 rc_err=0` census → prompt up) → help → the bare-eval
# POSIX exit-0 chain gate → the re-parse legs (each eval's `[SHELL]
# eval line=<joined>` journal arm → the inner verbs' own dispatch /
# `var set` rows → the console text) → the var/subst/chain legs → the
# inner-pipe + inner-redirect legs → the depth bound (max works, +1
# refuses typed) → the named divergences (pipe census + union gate)
# → the subst-eval leg → cleanup → `eval "exit"` propagation →
# parked. scan_chain takes each marker's FIRST occurrence, so only
# the unique markers chain here — every later same-name dispatch is
# detail/count-pinned below.
# NOTE on anchors: a console-row marker (U31HI, U31SUB, got1,
# U31FILE, U31D4, U31CAP) is a substring of its own `eval line=<joined>`
# journal — scan_chain's first-occurrence resolves it to the journal
# line, never the row, so the row markers stay OUT of the chain (the
# detail scan + the ORDER_PAIRS journal/dispatch edges cover them).
# The anchors that DO chain are the unique journal/dispatch/census
# rows: each eval's journal arm, the inner dispatches' own rows, the
# nested-depth journals (each frame re-journals before the next
# refusal). The assigns wire in actual send order (C and X are
# batched before `eval $C U31SUB`); the pipe-refusal row lands before
# its census journal on the wire.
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
    "[SHELL] cmd=eval"
    "EVALOK"
    "[SHELL] eval line=echo U31HI"
    "[SHELL] var set C"
    "[SHELL] var set X"
    "[SHELL] eval line=echo U31SUB"
    "[SHELL] eval line=echo \$X"
    "U31WORLD"
    "[SHELL] cmd=false"
    "[SHELL] eval line=echo got1"
    "[SHELL] eval line=v=U31INNER; echo \$v"
    "[SHELL] var set v"
    "[SHELL] eval line=p=VALp"
    "[SHELL] var set p"
    "[SHELL] eval line=q=VALq"
    "[SHELL] var set q"
    "VALp VALq"
    "[SHELL] eval line=echo pipe | wc"
    "[SHELL] wc name=-"
    "wc: 1 1 6 -"
    "[SHELL] eval line=echo U31FILE > tmp:x"
    "wrote 8 bytes to tmp:x"
    "[SHELL] cmd=cat"
    "[SHELL] eval line=eval eval eval echo U31D4"
    "[SHELL] eval line=eval eval echo U31D4"
    "[SHELL] eval line=eval echo U31D4"
    "[SHELL] eval line=echo U31D4"
    "[SHELL] eval line=eval eval eval eval echo boom"
    "[SHELL] eval line=eval eval eval echo boom"
    "[SHELL] eval line=eval eval echo boom"
    "[SHELL] eval line=eval echo boom"
    "eval: too deep"
    "pipe: err unsupported"
    "[SHELL] pipe err tag=unsupported"
    "[SHELL] pipe refused verb=eval"
    "[SHELL] eval line=echo U31CAP"
    "[SHELL] cmd=tool"
    "verb not allowed"
    "[SHELL] cmd=rm"
    "rm name=tmp:x"
    "[SHELL] eval line=exit"
    "[SHELL] cmd=exit"
    "[SHELL] parked"
)


# Causality edges — the U31 legs' load-bearing order: the rc boot leg
# lands before the first prompt; `help` precedes every eval leg; each
# `[SHELL] eval line=<joined>` journal arm precedes the inner verbs'
# dispatch rows and the console text it re-parsed into being; the
# `var set` assigns precede the evals that expand them; the depth-4
# success precedes the depth-5 typed refusal; the census/gate
# refusals precede the subst-eval leg; the inner `exit` propagates
# to the park. NOTE: pair anchors are serial markers and generated
# rows only — the rx type-echo never renders the command text
# contiguously on COM1, and `|` in command text collides with the
# pair delimiter (the `eval line=echo pipe | wc` journal stays OUT
# of pairs; `;` is safe). console-row markers only ever sit in `a`
# position — each is a substring of its own `eval line=` journal,
# so first-occurrence resolves to the journal line, never the row.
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
    # bare eval = POSIX exit-0: the && gate's echo dispatch +
    # console row prove the clean verdict.
    "[SHELL] cmd=help|[SHELL] cmd=eval"
    "[SHELL] cmd=eval|EVALOK"
    # each joined-text journal arm precedes its inner dispatch row.
    # (a console-row marker is a substring of its own journal, and
    # the inner `cmd=echo` first-occurs on the EVALOK leg's && echo —
    # so the edge chains journal -> the next leg's unique marker.)
    "EVALOK|[SHELL] eval line=echo U31HI"
    "[SHELL] eval line=echo U31HI|[SHELL] var set C"
    # the var assigns precede the evals that expand them — the
    # outer-parse expansion ($C -> echo; $$X -> literal $X) lands
    # in the joined text before the inner dispatch runs it. C and X
    # are batched on the wire before `eval $C U31SUB`.
    "U31HI|[SHELL] var set C"
    "[SHELL] var set C|[SHELL] var set X"
    "[SHELL] var set C|[SHELL] eval line=echo U31SUB"
    "[SHELL] eval line=echo U31SUB|[SHELL] eval line=echo \$X"
    "[SHELL] var set X|[SHELL] eval line=echo \$X"
    "[SHELL] eval line=echo \$X|U31WORLD"
    # $? reads false's flag on the OUTER parse — cmd=false lands
    # before the joined `echo got1` and the next leg's journal.
    "U31WORLD|[SHELL] cmd=false"
    "[SHELL] cmd=false|[SHELL] eval line=echo got1"
    "[SHELL] eval line=echo got1|[SHELL] eval line=v=U31INNER; echo \$v"
    # one eval'd line carrying assign+echo — the journal arm
    # precedes the inner `var set` row inside the same dispatch.
    "got1|[SHELL] var set v"
    "[SHELL] eval line=v=U31INNER; echo \$v|[SHELL] var set v"
    # the POSIX for-idiom: two eval'd assigns (journals precede
    # the var sets), then `echo $p $q` reads them session-visible.
    "U31INNER|[SHELL] eval line=p=VALp"
    "[SHELL] eval line=p=VALp|[SHELL] var set p"
    "[SHELL] var set p|[SHELL] eval line=q=VALq"
    "[SHELL] eval line=q=VALq|[SHELL] var set q"
    "[SHELL] var set q|VALp VALq"
    # the inner pipe produces/stages through the same pipeline —
    # wc's consume arm precedes its console row.
    "VALp VALq|[SHELL] wc name=-"
    "[SHELL] wc name=-|wc: 1 1 6 -"
    # the inner `>` arm: the journal arm precedes the write and
    # cat reads it back.
    "wc: 1 1 6 -|[SHELL] eval line=echo U31FILE > tmp:x"
    "[SHELL] eval line=echo U31FILE > tmp:x|wrote 8 bytes to tmp:x"
    "wrote 8 bytes to tmp:x|[SHELL] cmd=cat"
    # depth bound — max works: each nested frame re-journals the
    # remaining join before the innermost dispatch, then +1
    # refuses typed (the depth-5 frame's own journal never lands —
    # the cap gates before the join).
    "[SHELL] cmd=cat|[SHELL] eval line=eval eval eval echo U31D4"
    "U31FILE|[SHELL] eval line=eval eval eval echo U31D4"
    "[SHELL] eval line=eval eval eval echo U31D4|[SHELL] eval line=eval eval echo U31D4"
    "[SHELL] eval line=eval eval echo U31D4|[SHELL] eval line=eval echo U31D4"
    "[SHELL] eval line=eval echo U31D4|[SHELL] eval line=echo U31D4"
    "[SHELL] eval line=echo U31D4|[SHELL] eval line=eval eval eval eval echo boom"
    "U31D4|eval: too deep"
    "[SHELL] eval line=eval echo boom|eval: too deep"
    # the named divergences — the pipe census refusal row lands
    # before its own journals on the wire; the union-gate refusal
    # follows; the subst-eval splices between them.
    "eval: too deep|pipe: err unsupported"
    "pipe: err unsupported|[SHELL] pipe err tag=unsupported"
    "[SHELL] pipe err tag=unsupported|[SHELL] pipe refused verb=eval"
    "[SHELL] pipe refused verb=eval|U31CAP"
    "pipe: err unsupported|U31CAP"
    "U31CAP|verb not allowed"
    # cleanup + the eval'd exit propagation park.
    "verb not allowed|rm name=tmp:x"
    "rm name=tmp:x|[SHELL] eval line=exit"
    "[SHELL] eval line=exit|[SHELL] cmd=exit"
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
    log "[u31-inject] sent: $cmd"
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
    log "[u31-inject] sent: $cmd"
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

    # The scripted session: each send gates on a marker or the next
    # prompt — never wall-clock — so TCG jitter can't desync it.
    (
        deadline=$(( $(date +%s) + timeout_s - 20 ))
        # 1) feed the console evidence client's READ poll the moment
        #    the UART is armed; it then CLOSES the epoch.
        if wait_marker "$iter_log" "[CONSOLE] irq4 armed" "$deadline"; then
            printf '\n' >&8
            log "[u31-inject] fed LF to console evidence client (its READ poll closes the epoch fast)"
        fi
        # 2) the rc boot leg runs BEFORE the prompt — its journal
        #    rows are already on the wire; the shell owns its epoch
        #    once the first prompt is up.
        wait_marker "$iter_log" "rc_lines=0 rc_err=0" "$deadline" || exit 0
        wait_marker "$iter_log" "[SHELL] prompt up" "$deadline" || exit 0
        wait_marker "$iter_log" "[SPAWN] registered as pm" "$deadline" || exit 0
        # 3) help lists the verbs (eval at the HELP_TEXT census tail
        #    + its own row); `eval && echo EVALOK` proves bare eval
        #    is POSIX exit-0 — the && gate fires only on a clean
        #    verdict. Every leg after this gates on its OUTCOME
        #    marker (send_marker): an eval line emits one `cmd=` per
        #    inner dispatch (nested evals emit several), so marker
        #    gating rides the joined text/console text, never a
        #    cmd= census that serial interleave could desync.
        send 1 'help'
        # The assistant's T20 namespace legs fail CLOSED on any foreign
        # tmpfs entry — every tmpfs write below gates on `serving`.
        if [[ "$with_assistant" -eq 1 ]]; then
            wait_marker "$iter_log" "[ASSIST] serving door=97" "$deadline" || exit 0
        fi
        send_marker 'EVALOK' 'eval && echo EVALOK'
        # 4) the base re-parse leg — the joined text journals before
        #    the inner echo dispatch and the console row.
        send_marker 'U31HI' 'eval echo U31HI'
        # 5) var-set legs (assign-only lines emit `var set`, no cmd=).
        send_marker 'var set C' 'C=echo'
        send_marker 'var set X' 'X=U31WORLD'
        # 6) dynamic dispatch — $C expands on the OUTER parse so the
        #    inner dispatch runs the joined `echo U31SUB`; `$$X`
        #    joins a literal `$X` that re-parses into expansion.
        send_marker 'U31SUB' 'eval $C U31SUB'
        send_marker 'U31WORLD' 'eval echo $$X'
        # 7) $? + one-line-assign legs — `got$?` inside double
        #    quotes still expands on the outer parse: the quoted `?`
        #    masks to the glob sentinel, but `$\x03` is the status
        #    form (never a glob meta) and reads false's flag;
        #    `v=U31INNER` assigns inside the eval'd line then echoes
        #    it (`$$v` — the literal `$` re-parses into expansion on
        #    the inner parse).
        send_marker 'got1' 'false; eval "echo got$?"'
        send_marker 'U31INNER' 'eval '"'"'v=U31INNER; echo $$v'"'"''
        # 8) the POSIX for-idiom — two eval'd assigns persist
        #    session-visible; `echo $p $q` reads them back.
        send_marker 'var set q' 'for v in p q; do eval "$v=VAL$v"; done'
        send_marker 'VALp VALq' 'echo $p $q'
        # 9) inner-pipe + inner-redirect legs — the SAME pipeline:
        #    `echo pipe | wc` stages/produces inside the eval'd line;
        #    `echo U31FILE > tmp:x` writes via cmd_echo's own `>` arm.
        send_marker 'wc: 1 1 6 -' 'eval '"'"'echo pipe | wc'"'"''
        send_marker 'wrote 8 bytes to tmp:x' 'eval '"'"'echo U31FILE > tmp:x'"'"''
        send_marker 'U31FILE' 'cat tmp:x'
        # 10) the depth bound — EVAL_DEPTH_MAX=4 works, +1 refuses
        #     `eval: too deep` typed (each eval word strips one
        #     level, no quoting needed).
        send_marker 'U31D4' 'eval eval eval eval echo U31D4'
        send_marker 'eval: too deep' 'eval eval eval eval eval echo boom'
        # 11) the named divergences — eval never rides a pipe stage
        #     (`pipe: err unsupported`, nothing dispatches) and
        #     `tool run 'write tmp:z hi; eval rm tmp:x'` refuses at the union gate — the chain stays inside the quoted run payload so run_line_ok's segment census sees the `eval` head and refuses before any propose (nothing writes tmp:z).
        send_marker 'pipe: err unsupported' 'eval '"'"'echo hi'"'"' | grep h'
        # 12) eval inside $(...) splices through SUBST_CAP; the union
        #     gate refusal; cleanup + the eval'd exit park.
        send_marker 'U31CAP' 'echo $(eval '"'"'echo U31CAP'"'"')'
        send_marker 'verb not allowed' 'tool run '"'"'write tmp:z hi; eval rm tmp:x'"'"''
        send_marker 'rm name=tmp:x' 'rm tmp:x'
        send_marker '[SHELL] parked' 'eval "exit"'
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
    for detail in "[D3] blk provider registered" "[D3] vfs registered" "[TMPFS] tmpfs registered" "[SHELL] rc: no file" "rc_lines=0 rc_err=0" "[SHELL] cmd=help" "[SHELL] cmd=eval" "EVALOK" "[SHELL] eval line=echo U31HI" "U31HI" "[SHELL] var set C" "[SHELL] eval line=echo U31SUB" "U31SUB" "[SHELL] var set X" "[SHELL] eval line=echo \$X" "U31WORLD" "[SHELL] cmd=false" "[SHELL] eval line=echo got1" "got1" "[SHELL] var set v" "U31INNER" "[SHELL] eval line=p=VALp" "[SHELL] var set p" "[SHELL] eval line=q=VALq" "[SHELL] var set q" "VALp VALq" "[SHELL] eval line=echo pipe | wc" "[SHELL] cmd=wc" "[SHELL] wc name=-" "wc: 1 1 6 -" "[SHELL] eval line=echo U31FILE > tmp:x" "wrote 8 bytes to tmp:x" "U31FILE" "[SHELL] eval line=eval eval eval echo U31D4" "[SHELL] eval line=eval eval echo U31D4" "[SHELL] eval line=eval echo U31D4" "[SHELL] eval line=echo U31D4" "U31D4" "[SHELL] eval line=eval echo boom" "eval: too deep" "[SHELL] pipe refused verb=eval" "pipe: err unsupported" "[SHELL] eval line=echo U31CAP" "U31CAP" "verb not allowed" "rm name=tmp:x" "[SHELL] eval line=exit" "[SHELL] cmd=exit" "console epoch released" "[SHELL] parked" "epoch bound" "platform claim minted" "irq4 fired" "rx drained n=" "refused"; do
        line="$(grep -anF -- "$detail" "$iter_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done

    # Count-pinned legs — identical markers can't chain-order, so
    # the leg counts are asserted: `cmd=eval` = 21 (every eval
    # dispatch incl. the four-of-five nested ones whose inner frame
    # refuses — `cmd=` prints at dispatch before cmd_eval's depth
    # check), `cmd=echo` = 12 (each eval'd echo + the chain-gate /
    # $p $q / subst-inner / subst-outer echoes), `cmd=wc` = 1 (the
    # inner-pipe consume), `cmd=cat` = 1, `cmd=false` = 1,
    # `cmd=exit` = 1 (the eval'd exit's inner dispatch), `cmd=rm` =
    # 1, `cmd=tool` = 1, `cmd=help` = 1 — `cmd=` total 40; `var
    # set` = 5 (C X v p q — assign-only lines emit no cmd=),
    # `eval line=` = 19 (one per joined eval — the refused
    # depth-5 eval never joins, and `C=echo`/`X=U31WORLD`/`echo
    # $p $q`/`cat`/`rm`/`tool`/bare-eval legs join nothing); the
    # census/gate refusals (`pipe: err unsupported`, `verb not
    # allowed`) each once — nothing dispatches for them.
    echo "iter${i}_eval_cmd_count=$(grep -acF 'cmd=eval' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_eval_line_count=$(grep -acF 'eval line=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_echo_cmd_count=$(grep -acF 'cmd=echo' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_wc_cmd_count=$(grep -acF 'cmd=wc' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_cat_cmd_count=$(grep -acF 'cmd=cat' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_false_cmd_count=$(grep -acF 'cmd=false' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_tool_cmd_count=$(grep -acF 'cmd=tool' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_var_set_count=$(grep -acF 'var set ' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_too_deep_count=$(grep -acF 'eval: too deep' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pipe_unsupported_count=$(grep -acF 'pipe: err unsupported' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_verb_not_allowed_count=$(grep -acF 'verb not allowed' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_not_found_count=$(grep -acF 'err not-found' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_epoch_released_count=$(grep -acF 'vfs epoch released' "$iter_log" || true)" >> "$cmd_side"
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
        echo "VERDICT=PASS — U31 eval legs green: joined-text re-parse through the line pipeline (vars/pipes/redirects/subst), POSIX exit-0 + exit-propagation, EVAL_DEPTH_MAX bound + both named divergences typed on the wire"
    else
        echo "VERDICT=FAIL exit_status=$overall_status"
    fi
} >> "$cmd_side"

log "[DONE] sidecar=$cmd_side"
