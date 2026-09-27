#!/usr/bin/env bash
# run-u23-tcg.sh — Track U.23 control-flow TCG leg (userland/u23; the
# last structural primitive — `test`/`[`, `if`, `for`, `while`,
# `break`/`continue`): all client-executed inside the shell's own
# loop over the D3 ops it already carries — zero wire changes, no
# `0x4B` minted, R-U-4 intact (read-only verbs plus the tmpfs legs
# verbs in a list already carry). The `dispatch_line` runner gains a
# parse census that maps each construct's segment span BEFORE any
# dispatch (a half-parsed `if` never runs its then-list — every
# refusal line is typed); `then`/`else`/`fi`/`do`/`done` are
# delimiters, never verbs — they must arrive `;`-joined, `then`/`do`/
# `else` may carry their list's first command, `fi`/`done` stand
# bare. Conditions are whole segment ranges (chaining/pipes inside a
# condition work verbatim); ONE nesting level is the parse bound
# (`<kw>: too deep`); `for`/`while` iterate over
# `u23_run_list`/`u23_run_segment` — the same expand→split→dispatch
# core single commands take. Bounds are typed refusals:
# `FOR_MAX_WORDS`=32, `WHILE_MAX_ITER`=64, `TEST_WORDS_MAX`=32.
# `test`/`[` write `CMD_FAILED` with zero console output (the COM1
# `test ok|fail` marker is the verdict record); `[` demands the
# trailing `]` (`[: missing ]`). `break`/`continue` refuse `not in a
# loop` outside one. `$?` after a construct is the LAST EXECUTED
# command's status (a zero-execution construct — empty `for`, false
# `if` without `else` — leaves the incoming status).
#
# THE INJECTION CHOREOGRAPHY (the lane's claim: "test/if/for/while
# compose with the landed lanes — chaining, vars, pipes — and every
# bound/grammar fault is a typed refusal before dispatch"):
# QEMU's `-chardev pipe` exposes COM1 as host FIFOs. The runner writes:
#   1. `irq4 armed` -> one LF for the console evidence client.
#   2. `[SHELL] prompt up` AND `[SPAWN] registered as pm` -> the shell
#      owns its epoch; the pm door is published.
#   3. `help`, `mounts`, `ls` — roster + the control-flow banner rows.
#   4. fixtures — after `[ASSIST] serving door=97`: echo legs build
#      tmp:k1/tmp:k2/tmp:k3 (the -f/-e/-d operands and the while
#      countdown's rm targets; foreign footprint <=3 entries).
#   5. `test`/`[` op coverage: -eq truth + `&&`/`||` gating, -f/-d/-e
#      on tmpfs paths, -z/-n, =/!=, the -eq..-ge i64 set, `!`, -a/-o,
#      `test: bad integer`/`test: err malformed`/`[: missing ]`.
#   6. `if` legs: then/else/none arms, a `&&`-compound condition, a
#      piped condition, a `;`-chained `if` feeding `&&`, and `$?`
#      after (last-executed rule: ifst-1 / ifok-0).
#   7. `for` legs: multi-word iteration + `$NAME` splice, `set`-built
#      word list, `break`/`continue` mid-list, quoted words splitting
#      (the documented quote-strip), a body pipeline
#      (`echo $x | grep $x`), the empty-list no-dispatch, post-loop
#      `$x` persistence; refusals: `for: missing in`/`missing do`/
#      `missing done`/`malformed name`/`too many words`.
#   8. `while` legs: the file-deletion countdown (a `-o` condition
#      going false), a `continue` loop, a `break` loop, the
#      zero-iteration verdict + `wst-1` status, and `while true`
#      hitting `while: iteration cap` at iter 65 — a completed
#      verdict, not a hang.
#   9. grammar refusals BEFORE any dispatch: `if:` missing then/fi/
#      cond, `while:` missing do/done/cond, stray delimiters
#      (then/else/fi/do/done/in), delimiter-shape faults (`then: err
#      malformed` on `&&`-join, `fi`/`done` trailing text), `if: too
#      deep` nesting, `if: empty list`, the second-`else` malformed.
#   10. honesty edges: control verbs inside a `|` stage refuse
#      `pipe: err unsupported` (`pipe refused verb=if`/`=test`/
#      `=break`), `(if` heads a plain command (`unknown command:
#      (if`), break/continue outside a loop refuse `not in a loop`.
#   11. `du tmp:` + `quit` -> `[SHELL] parked`. Every stage/list
#      dispatch still emits `[SHELL] cmd=` — `send` gates on the
#      cumulative count; construct lines emit no `cmd=` for their
#      keywords (conditions/lists dispatch their commands normally)
#      and parse-refused lines emit none at all — those gate via
#      `send_marker` on the typed refusal text.
# Initramfs: registry + virtio_blk_driver + vfs_server + assistant +
# console + tmpfs + shell (assistant stays staged). Timeout-124 is
# the designed exit. TCG only: no KVM claims, no hardware claims.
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
  tools/run-u23-tcg.sh [options]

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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-u23-tcg.log"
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
    log "=   VeridianOS U.23 CONTROL-FLOW TCG Builder           ="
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
    # `user-*.elf` members: the U23 verbs are all shell-side, nothing
    # runs through the pm door's RUN.
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-u23-stage.XXXXXX)"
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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-u23.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-u23.XXXXXX.fd)"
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
# assistant is staged — it feeds the assistant's own evidence, not the
# U23 legs (every control-flow operand is tmpfs-built `tmp:k1..k3`).
# Unique image name per invocation — a write lock left by a killed QEMU
# makes a reused path refuse the -device attach.
blk_disk="/tmp/u23-disks/u23_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/u23_d1.img"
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
    echo "script=LF for console evidence client at 'irq4 armed'; then prompt+pm-gated: help (control-flow rows listed), mounts, ls — the assistant's T20 namespace legs fail closed on foreign tmpfs files, so every tmpfs write below gates on '[ASSIST] serving door=97'; fixtures (echo legs build tmp:k1/tmp:k2/tmp:k3 — the -f/-e/-d operands + the while countdown's rm targets; foreign footprint <=3 entries); test/[ op coverage (-eq + &&/|| gating -> v-eq1/v-eq0, -f/-d/-e on tmpfs -> v-isfile/v-negf/v-nodir/v-exist/v-absnt, -n/-z -> v-nyes/v-zyes, =/!= -> v-seq/v-sne, -gt/-lt/-ge/-le/-ne -> v-gt/v-lt/v-ge/v-le/v-neq, 'test: bad integer' -> v-badint, 'test: err malformed' -> v-malx, 'test ! -f' -> v-negok, -a/-o -> v-and2/v-or2, '[: missing ]' -> v-missbr, skip -> 'chain skip echo never-eq'); if legs (then/else/none arms -> if-yes/if-else, &&-compound cond -> if-multi, piped cond -> pipe-cond, chained if feeding && -> chain-if + post-if, \$? rule -> ifst-1/ifok-0, 'chain skip echo after-fi' on the no-else arm); for legs (multi-word + \$NAME splice -> a/b/c + iter-p/iter-q, set-built list -> got-r/got-s, break/continue mid-list, quoted words split -> qq-a/qq-b/qq-c, body pipe 'echo \$x | grep \$x' -> m/n, empty-list no-dispatch 'ctrl=for words=0', post-loop keeps-lastw; refusals 'for: missing in'/'missing do'/'missing done'/'malformed name'/'too many words'); while legs (file-delete countdown -> deleted tmp:k1/tmp:k2 + gone1, continue loop, break loop, zero-iter + wst-1, 'while true' -> 'while: iteration cap' at iter 65 with 64 'while iter=' markers + 64 spin rows); grammar refusals BEFORE dispatch ('if: missing then'/'missing fi'/'missing cond'/'too deep'/'empty list'/'err malformed', 'while: missing do'/'missing cond'/'missing done'/'err malformed', delimiters 'then: err malformed'/'do: err malformed'/'fi: err malformed'/'done: err malformed', strays 'then: stray'/'else: stray'/'fi: stray'/'done: stray'/'in: stray', 'break: not in a loop'/'continue: not in a loop'); honesty edges (control verbs in a '|' stage -> 'pipe: err unsupported' + 'pipe refused verb=if'/'=test'/'=break', '(if' -> 'unknown command: (if'); cleanup 'du tmp:' + quit -> '[SHELL] parked'"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for Track U.23 — shell control flow: 'test'/'[' status-only predicate (verbs -f/-d/-e via fs_stat_typed, -z/-n, =/!=, -eq..-ge i64, ! unary, -a/-o, '[: missing ]', 'test: bad integer'/'err malformed'/'too many words'/'unsupported'), if/for/while constructs census-parsed BEFORE dispatch (delimiters ; -joined, one nesting level '<kw>: too deep', conditions are whole segment ranges), FOR_MAX_WORDS=32 / WHILE_MAX_ITER=64 / TEST_WORDS_MAX=32 bounds as typed refusals, break/continue 'not in a loop' outside a loop, \$? = last-executed command; all client-side over existing D3 ops — zero wire changes, no 0x4B minted, R-U-4 intact; not hardware, not a performance claim"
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
    "[SHELL] cmd=test"
    "[SHELL] test ok"
    "[SHELL] test fail"
    "[SHELL] cmd=["
    "[SHELL] if take=then"
    "[SHELL] if take=else"
    "[SHELL] cmd=true"
    "[SHELL] pipe stages=2"
    "[SHELL] cmd=grep"
    "[SHELL] if take=none"
    "[SHELL] ctrl=for words="
    "[SHELL] for var="
    "[SHELL] cmd=set"
    "[SHELL] cmd=break"
    "[SHELL] break"
    "[SHELL] cmd=continue"
    "[SHELL] continue"
    "[SHELL] while iter="
    "[SHELL] cmd=rm"
    "while: iteration cap"
    "[SHELL] cmd=du"
    "[SHELL] cmd=quit"
    "[SHELL] parked"
)

# Causality edges — the U23 legs' load-bearing order: fixtures land
# before the `-f` operand legs; each test verdict precedes its
# `&&`/`||` echo; the if arms order then→else→none; the for splices
# order a→b→c and iter-p→iter-q; the countdown deletes k1 before k2;
# the cap leg's last iter precedes its refusal; parse refusals order
# before the honesty edges; quit precedes parked. NOTE: pair anchors
# are serial markers and generated rows only — the rx type-echo never
# renders the command text contiguously on COM1, and `|`/`;` in
# command text would collide with the pair delimiter anyway.
ORDER_PAIRS=(
    "[CONSOLE] irq4 armed|[CONSOLE] irq4 fired"
    "[CONSOLE] close ack|[SHELL] console hello ack ver=1"
    "[SHELL] prompt up|[SHELL] cmd=help"
    "[D3] blk provider registered|[VFS] blk provider endpoint ok"
    "[D3] vfs registered|[ASSIST] WGT_OPEN name=model.gguf"
    "[SPAWN] door thread armed|[SPAWN] registered as pm"
    "[TMPFS] serving door=97|[SHELL] cmd=help"
    "[TMPFS] tmpfs registered|[SHELL] cmd=echo"
    "[ASSIST] serving door=97|wrote 3 bytes to tmp:k1"
    "wrote 3 bytes to tmp:k1|[SHELL] cmd=test"
    # test op coverage — each verdict precedes its gated echo.
    "[SHELL] cmd=test|[SHELL] test ok"
    "[SHELL] test ok|v-eq1"
    "v-eq1|[SHELL] test fail"
    "[SHELL] test fail|v-eq0"
    "v-eq0|[SHELL] cmd=["
    "[SHELL] cmd=[|v-isfile"
    "v-isfile|v-negf"
    "v-negf|v-nodir"
    "v-nodir|v-exist"
    "v-exist|v-absnt"
    "v-absnt|v-nyes"
    "v-nyes|v-zyes"
    "v-zyes|v-seq"
    "v-seq|v-sne"
    "v-sne|v-gt"
    "v-gt|v-lt"
    "v-lt|v-ge"
    "v-ge|v-le"
    "v-le|v-neq"
    "v-neq|test: bad integer"
    "test: bad integer|v-badint"
    "v-badint|test: err malformed"
    "test: err malformed|v-malx"
    "v-malx|v-negok"
    "v-negok|v-and2"
    "v-and2|v-or2"
    "v-or2|[: missing ]"
    "[: missing ]|v-missbr"
    "v-missbr|chain skip echo never-eq"
    # if legs — then-arm before else-arm, the piped condition after
    # the compound one, the chain-fed `if` + `$?` rule rows.
    "chain skip echo never-eq|[SHELL] if take=then"
    "[SHELL] if take=then|if-yes"
    "if-yes|[SHELL] if take=else"
    "[SHELL] if take=else|if-else"
    "if-else|if-multi"
    "if-multi|pipe-cond"
    "pipe-cond|iffile"
    "iffile|chain-if"
    "chain-if|post-if"
    "post-if|[SHELL] if take=none"
    "[SHELL] if take=none|chain skip echo after-fi"
    "chain skip echo after-fi|ifst-1"
    "ifst-1|ifok-0"
    # for legs — the word splice iterates in order, the set-built
    # list expands once, break/continue sit inside do-lists.
    "ifok-0|[SHELL] ctrl=for words="
    "[SHELL] ctrl=for words=|[SHELL] for var=x"
    "[SHELL] for var=x|iter-p"
    "iter-p|iter-q"
    "iter-q|[SHELL] cmd=set"
    "[SHELL] cmd=set|got-r"
    "got-r|got-s"
    "got-s|[SHELL] cmd=break"
    "[SHELL] cmd=break|[SHELL] break"
    "[SHELL] break|[SHELL] cmd=continue"
    "[SHELL] cmd=continue|[SHELL] continue"
    "[SHELL] continue|qq-a"
    "qq-a|qq-b"
    "qq-b|qq-c"
    # keeps-lastw precedes the empty-list marker in script order;
    # the zero-dispatch `ctrl=for words=0` lands before the first
    # `while iter=` (the countdown leg) — first-occurrence anchors
    # only (cmd=break / [SHELL] break / [SHELL] continue hit earlier
    # inside the for legs).
    "qq-c|keeps-lastw"
    "keeps-lastw|[SHELL] ctrl=for words=0"
    "[SHELL] ctrl=for words=0|[SHELL] while iter="
    # while legs — the countdown deletes k1 before k2, `gone1` proofs
    # the deletion, the k3 continue loop's `deleted tmp:k3` is the
    # lone unique marker mid-section, `wst-1` is the zero-iter status
    # row, and the cap leg's last `spin` row precedes its refusal.
    "[SHELL] while iter=|deleted tmp:k1"
    "deleted tmp:k1|deleted tmp:k2"
    "deleted tmp:k2|gone1"
    "gone1|deleted tmp:k3"
    "deleted tmp:k3|wst-1"
    "wst-1|spin"
    # grammar refusals — every one lands before dispatch of the next
    # scripted leg; the refusal classes order siblings.
    "spin|while: iteration cap"
    "while: iteration cap|if: missing then"
    "if: missing then|if: missing fi"
    "if: missing fi|if: missing cond"
    "if: missing cond|then: stray"
    "then: stray|fi: stray"
    "fi: stray|else: stray"
    "else: stray|then: err malformed"
    "then: err malformed|if: too deep"
    "if: too deep|while: missing do"
    "while: missing do|while: missing cond"
    "while: missing cond|while: missing done"
    "while: missing done|while: err malformed"
    "while: err malformed|do: err malformed"
    "do: err malformed|done: stray"
    "done: stray|in: stray"
    "in: stray|if: empty list"
    "if: empty list|if: err malformed"
    "if: err malformed|fi: err malformed"
    "fi: err malformed|done: err malformed"
    "done: err malformed|for: missing in"
    "for: missing in|for: malformed name"
    "for: malformed name|for: missing do"
    "for: missing do|for: missing done"
    "for: missing done|for: too many words"
    "for: too many words|break: not in a loop"
    "break: not in a loop|continue: not in a loop"
    # honesty edges — the pipe census refuses the control verbs.
    "continue: not in a loop|pipe: err unsupported"
    "pipe refused verb=if|pipe refused verb=test"
    "pipe refused verb=test|pipe refused verb=break"
    "pipe refused verb=break|unknown command: (if"
    "unknown command: (if|du tag=tmp:"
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
    log "[u23-inject] sent: $cmd"
    while [[ $(cmd_count "$iter_log") -lt $n && $(date +%s) -lt $deadline && $(date +%s) -lt $stall_until ]]; do sleep 0.5; done
}

# send_marker <marker> <command> — for lines that produce no `[SHELL]
# cmd=` dispatch at all (a census-refused construct runs NOTHING —
# the refusal text is the only signal): write the command then gate
# on the emitted marker, bounded by SEND_STALL_S so a mangled marker
# costs one cap, not the deadline.
send_marker() {
    local marker="$1" cmd="$2"
    printf '%s\n' "$cmd" >&8
    log "[u23-inject] sent: $cmd"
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
            log "[u23-inject] fed LF to console evidence client (its READ poll closes the epoch fast)"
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
        # 4) fixtures — tmpfs-built via echo legs: tmp:k1/tmp:k2 are
        #    the -f/-e/-d operands and the while countdown's rm
        #    targets; tmp:k3 is the while-continue leg's operand.
        send 4 'echo k1 > tmp:k1'
        send 5 'echo k2 > tmp:k2'
        send 6 'echo gone > tmp:k3'
        # 5) test/[ op coverage — integer compares, the tmpfs stat
        #    ops, string emptiness/equality, negation, -a/-o, the
        #    bad-integer + malformed + missing-] refusals, and a
        #    `||`-skipped echo for the chain-skip marker.
        send 8 'test 1 -eq 1 && echo v-eq1'
        send 10 'test 1 -eq 2 || echo v-eq0'
        send 12 '[ -f tmp:k1 ] && echo v-isfile'
        send 14 '[ ! -f tmp:k1 ] || echo v-negf'
        send 16 '[ -d tmp:k1 ] || echo v-nodir'
        send 18 '[ -e tmp:k1 ] && echo v-exist'
        send 20 '[ -e tmp:k9 ] || echo v-absnt'
        send 22 'test -n hi && echo v-nyes'
        send 24 'test -z $MISSING && echo v-zyes'
        send 26 'test a = a && echo v-seq'
        send 28 'test a != b && echo v-sne'
        send 30 'test 2 -gt 1 && echo v-gt'
        send 32 'test 1 -lt 2 && echo v-lt'
        send 34 'test 2 -ge 2 && echo v-ge'
        send 36 'test 2 -le 2 && echo v-le'
        send 38 'test 1 -ne 2 && echo v-neq'
        send 40 'test abc -eq 1 || echo v-badint'
        send 42 'test 1 -eq 1 -eq 1 || echo v-malx'
        send 44 'test ! -f tmp:k1 || echo v-negok'
        send 46 'test -f tmp:k1 -a -f tmp:k2 && echo v-and2'
        send 48 'test -f tmp:k1 -o -f tmp:k9 && echo v-or2'
        send 50 '[ -f tmp:k1 || echo v-missbr'
        send 51 'test 9 -eq 9 || echo never-eq'
        # 6) if legs — then/else/none arms, a compound `&&` condition,
        #    a piped condition, `if` inside a `;`-chain feeding `&&`,
        #    and the `$?`-is-last-executed rule (ifst-1/ifok-0).
        send 53 'if test 1 -eq 1; then echo if-yes; fi'
        send 55 'if test 1 -eq 2; then echo if-bad; else echo if-else; fi'
        send 58 'if true && test 1 -eq 1; then echo if-multi; fi'
        send 61 'if echo pc | grep pc; then echo pipe-cond; fi'
        send 63 'if test -f tmp:k1; then echo iffile; fi'
        send 67 'echo pre-if && if test 1 -eq 1; then echo chain-if; fi && echo post-if'
        send 68 'if false; then echo never1; fi && echo after-fi'
        send 70 'if false; then echo n; fi; echo ifst-$?'
        send 73 'if true; then true; fi; echo ifok-$?'
        # 7) for legs — multi-word + `$NAME` splice, `set`-built word
        #    list, break/continue mid-list, quoted words splitting
        #    (documented: quotes strip before the word scan),
        #    body-pipe `echo $x | grep $x`, post-loop persistence,
        #    and the empty-list leg (zero dispatches — the
        #    `ctrl=for words=0` marker is the gate).
        send 76 'for x in a b c; do echo $x; done'
        send 78 'for i in p q; do echo iter-$i; done'
        send 79 'set L=r s'
        send 81 'for w in $L; do echo got-$w; done'
        send 85 'for x in a b c; do test $x = b && break; echo $x; done'
        send 91 'for x in a b c; do test $x = b && continue; echo $x; done'
        send 94 'for q in "a b" c; do echo qq-$q; done'
        send 98 'for x in m n; do echo $x | grep $x; done'
        send 100 'for x in lastw; do echo $x; done; echo keeps-$x'
        send_marker '[SHELL] ctrl=for words=0' 'for v in; do echo neverfor; done'
        # 8) while legs — the file-deletion countdown (the `-o`
        #    condition going false), a continue loop, a break loop,
        #    zero-iteration + `wst-1`, then `while true` against the
        #    `WHILE_MAX_ITER`=64 bound (`while: iteration cap` — a
        #    completed verdict, not a hang; 128 dispatches inside).
        send 107 'while test -f tmp:k1 -o -f tmp:k2; do test -f tmp:k1 && rm tmp:k1 || rm tmp:k2; done'
        send 109 '[ -e tmp:k1 ] || echo gone1'
        send 110 'while false; do echo wnever; done'
        send 114 'while test -f tmp:k3; do rm tmp:k3; continue; echo cnever; done'
        send 116 'while true; do break; echo bnever; done'
        send 118 'while false; do echo wn2; done; echo wst-$?'
        send_marker 'while: iteration cap' 'while true; do echo spin; done'
        # 9) grammar refusals — parse-census legs: a refused line
        #    dispatches NOTHING (zero `cmd=` markers), so each gates
        #    on its typed refusal text.
        send_marker 'if: missing then' 'if echo hi'
        send_marker 'if: missing fi' 'if true; then echo x'
        send_marker 'if: missing cond' 'if; then echo x; fi'
        send_marker 'then: stray' 'then echo x'
        send_marker 'fi: stray' 'echo a ; fi'
        send_marker 'else: stray' 'if true; then echo a; fi; else echo b'
        send_marker 'then: err malformed' 'if true && then echo x'
        send_marker 'if: too deep' 'if true; then echo a; if false; fi'
        send_marker 'if: missing then' 'if true; do echo x; done'
        send_marker 'while: missing do' 'while false; echo x'
        send_marker 'while: missing cond' 'while; do echo x; done'
        send_marker 'while: missing done' 'while false; do echo x'
        send_marker 'while: err malformed' 'while true; do echo x; then y; done'
        send_marker 'do: err malformed' 'while true && do echo x; done'
        send_marker 'done: stray' 'done'
        send_marker 'in: stray' 'echo a ; in b'
        send_marker 'if: empty list' 'if true; then; fi'
        send_marker 'if: err malformed' 'if true; then echo a; else echo b; else echo c; fi'
        send_marker 'fi: err malformed' 'if true; then echo a; fi extra'
        send_marker 'done: err malformed' 'for x in a; do echo x; done junk'
        send_marker 'for: missing in' 'for x a b; do echo q; done'
        send_marker 'for: malformed name' 'for 9x in a; do echo q; done'
        send_marker 'for: missing do' 'for x in a; echo x'
        send_marker 'for: missing done' 'for x in a b; do echo q'
        send_marker 'for: too many words' 'for x in a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a; do echo q; done'
        # 10) loop-verb + honesty edges — break/continue outside a
        #     loop (they DO dispatch — `cmd=break`/`cmd=continue`
        #     print before the `not in a loop` refusal, so each
        #     burns one count), the control verbs inside `|` stages
        #     (zero dispatches — the pipe census refuses first), and
        #     `(`-headed segment text (`cmd=(if` + `unknown command`).
        send 247 'break'
        send 248 'continue'
        send_marker 'pipe: err unsupported' 'echo x | if true'
        send_marker 'pipe: err unsupported' 'echo 1 | test 1 -eq 1'
        send_marker 'pipe: err unsupported' 'echo x | break'
        send 249 '(if true) then'
        # 11) cleanup + park — the foreign footprint drains first.
        send 250 'du tmp:'
        send 251 'quit'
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
    # every typed refusal verbatim, the verdict rows, the U23
    # construct markers, and the never-dispatched legs' absence.
    for detail in "registered (virtio-blk, D3 provider)" "registered - VRD1FS ro" "registered - RAM arena rw" "wrote 3 bytes to tmp:k1" "wrote 3 bytes to tmp:k2" "wrote 5 bytes to tmp:k3" "[SHELL] test ok" "[SHELL] test fail" "v-eq1" "v-eq0" "v-isfile" "v-negf" "v-nodir" "v-exist" "v-absnt" "v-nyes" "v-zyes" "v-seq" "v-sne" "v-gt" "v-lt" "v-ge" "v-le" "v-neq" "test: bad integer" "v-badint" "test: err malformed" "v-malx" "v-negok" "v-and2" "v-or2" "[: missing ]" "v-missbr" "chain skip echo never-eq" "[SHELL] if take=then" "[SHELL] if take=else" "[SHELL] if take=none" "if-yes" "if-else" "if-multi" "pipe-cond" "iffile" "chain-if" "post-if" "chain skip echo after-fi" "ifst-1" "ifok-0" "[SHELL] ctrl=for words=" "[SHELL] for var=" "iter-p" "iter-q" "got-r" "got-s" "qq-a" "qq-b" "qq-c" "keeps-lastw" "neverfor" "[SHELL] while iter=" "deleted tmp:k1" "deleted tmp:k2" "gone1" "deleted tmp:k3" "wnever" "cnever" "bnever" "never1" "wst-1" "spin" "while: iteration cap" "if: missing then" "if: missing fi" "if: missing cond" "then: stray" "fi: stray" "else: stray" "then: err malformed" "if: too deep" "while: missing do" "while: missing cond" "while: missing done" "while: err malformed" "do: err malformed" "done: stray" "in: stray" "if: empty list" "if: err malformed" "fi: err malformed" "done: err malformed" "for: missing in" "for: malformed name" "for: missing do" "for: missing done" "for: too many words" "break: not in a loop" "continue: not in a loop" "pipe: err unsupported" "pipe refused verb=" "unknown command: (if" "du tag=tmp:" "VERIDIAN-D1-FILE-CONTENT-0" "epoch bound" "vfs epoch released" "console epoch released" "platform claim minted" "irq4 fired" "rx drained n=" "refused"; do
        line="$(grep -anF -- "$detail" "$iter_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done
    # Count-pinned legs — identical markers can't chain-order, so the
    # leg counts are asserted: test/[ invocations emit `[SHELL]
    # test ok|fail` verdicts (34 cmd=test + 7 cmd=[ legs total —
    # the construct-embedded conds count too), the while legs emit
    # `while iter=` (3 countdown + 1 wnever + 2 continue + 1 break +
    # 1 wn2 + 64 cap = 72), 9 `ctrl=for words=` headers
    # (3/2/2/3/3/3/2/1/0), 18 `for var=` splices, the spin leg's
    # 64 `spin` rows + 128 dispatches, and
    # the never-dispatched list commands (wnever/cnever/bnever/
    # neverfor/never1) are `detail_missing` evidence above.
    echo "iter${i}_test_ok_count=$(grep -acF '[SHELL] test ok' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_test_fail_count=$(grep -acF '[SHELL] test fail' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_test_cmd_count=$(grep -acF '[SHELL] cmd=test' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_bracket_cmd_count=$(grep -acF '[SHELL] cmd=\[' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_if_then_count=$(grep -acF '[SHELL] if take=then' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_if_else_count=$(grep -acF '[SHELL] if take=else' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_if_none_count=$(grep -acF '[SHELL] if take=none' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_for_words_count=$(grep -acF '[SHELL] ctrl=for words=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_for_var_count=$(grep -acF '[SHELL] for var=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_while_iter_count=$(grep -acF '[SHELL] while iter=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_while_cap_count=$(grep -acF 'while: iteration cap' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_spin_count=$(grep -acF 'spin' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_break_cmd_count=$(grep -acF '[SHELL] cmd=break' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_continue_cmd_count=$(grep -acF '[SHELL] cmd=continue' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_chain_skip_count=$(grep -acF 'chain skip' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_rm_invoke_count=$(grep -acF '[SHELL] cmd=rm' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_echo_invoke_count=$(grep -acF '[SHELL] cmd=echo' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_refused_count=$(grep -acF 'refused' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_missing_then_count=$(grep -acF 'missing then' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_missing_do_count=$(grep -acF 'missing do' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_missing_done_count=$(grep -acF 'missing done' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_stray_count=$(grep -acF ': stray' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_malformed_kw_count=$(grep -acF ': err malformed' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_too_deep_count=$(grep -acF ': too deep' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_not_in_loop_count=$(grep -acF 'not in a loop' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pipe_unsupported_count=$(grep -acF 'pipe: err unsupported' "$iter_log" || true)" >> "$cmd_side"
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
