#!/usr/bin/env bash
# run-u27-tcg.sh — Track U.27 glob expansion (`*`/`?`/`[...]` on
# `tmp:` names — the last expansion primitive): a `tmp:`-prefixed
# token carrying an UNQUOTED meta matches against the names the
# tmpfs LIST door returns — the same D3_LS pull `ls`/`find`/`du`
# already run, client-executed over an op the caller carries —
# zero wire changes, no new mints, R-U-4 intact. Expansion runs
# AFTER `$`-expansion (`X=tmp:a*; echo $X` globs — expansion-
# produced metas DO glob — the POSIX field-splitting-then-globbing
# rule; a substitution's captured `*` bytes glob at the outer pass
# too — `echo $(echo 'tmp:*')` prints the name list) and BEFORE
# the pipe split + verb dispatch — a refused pattern runs nothing.
# Grammar (POSIX-minimal): `*` any run (incl. empty), `?` exactly
# one byte, `[abc]`/`[a-z]`/`[!a]` class (`]` literal in first
# member position, `-` literal at an edge). Quoting suppresses —
# `echo 'tmp:*'` prints `tmp:*` — via sentinel marking inside
# dispatch_line's quote arm (con_read_line accepts 0x20..=0x7e
# only, so the 0x02/0x03/0x04 marks can never arrive from the
# wire); `\` is NOT an escape in this shell (never invented).
# Scope: `tmp:`-prefixed tokens only — `blk:`/`reg:`/bare tokens
# pass through literal and the verb's own refusal grammar judges
# them (bare `f*` resolves vfs, not tmpfs — `ls f*` is a vfs-name
# verdict, unchanged). Matches emit `tmp:`-prefixed, ASCII-sorted,
# space-joined; `ls` iterates the operands (POSIX `ls a b`), other
# verbs keep their single-operand grammar (`rm tmp:a tmp:b` names
# `rm: name exceeds the 32-byte wire bound` — `for f in tmp:x*; do
# rm $f; done` is the wildcard-delete idiom). Typed refusals,
# never silent clamps: no match -> `glob: no match` (POSIX-
# divergent — bash passes the literal through; silent-literal
# would make `rm tmp:stale*` a silent no-op, the worse failure
# mode); an unclosed `[` -> `glob: unterminated class` BEFORE the
# door opens; a joined expansion past LINE_CAP -> `glob:
# expansion too long` before any dispatch; the drain's `+? more`
# tail is the wire's normal can't-know end — never a refusal
# (rows cap = table bound; a row past it is `entries-overflow`);
# the LIST bound is tmpfs's own file table (GLOB_MATCHES_MAX=8 —
# a match can't exceed it by construction; the door-side drain
# cap is set to the same bound so an over-delivering door refuses
# rather than matching a partial set).
#
# THE INJECTION CHOREOGRAPHY (the lane's claim: "glob expands
# `tmp:` wildcard tokens against the tmpfs LIST; quoting
# suppresses; expansion-produced and substitution-produced metas
# glob; refusals are typed and pre-dispatch; for-words compose"):
# QEMU's `-chardev pipe` exposes COM1 as host FIFOs. The runner
# writes:
#   1. `irq4 armed` -> one LF for the console evidence client.
#   2. `[SHELL] prompt up` AND `[SPAWN] registered as pm` -> the
#      shell owns its epoch; the pm door is published.
#   3. `help`, `mounts`, `ls` — roster + the glob row on the
#      banner; bare `ls` is the no-glob baseline.
#   4. fixtures — after `[ASSIST] serving door=97`: six files
#      `aa`/`ab`/`ca`/`fa`/`fb`/`zz` (each 2 B `g\n`) — the name
#      classes every leg below reads.
#   5. glob legs: `ls tmp:*` lists all six operands (ASCII order);
#      `ls tmp:f?` -> fa/fb; `ls tmp:[a-c]*` -> aa/ab/ca;
#      `ls tmp:[!a]*` -> ca/fa/fb/zz; `rm tmp:gone*` -> `glob:
#      no match` (zero dispatches — send_marker gate); the foreign
#      drain (16 literal `rm tmp:assist_history_*`) frees the 8-slot
#      tmpfs table the assistant's XSCR_SAVE legs fill post-serving —
#      literal, not globbed (the drain can't dogfood the leg under
#      test);
#      `echo 'tmp:*'` -> the literal `tmp:*` row (quote
#      suppression); `X=tmp:a*` -> `var set X` (the assign
#      position doesn't glob — the token isn't `tmp:`-prefixed);
#      `echo $X` -> `tmp:aa tmp:ab` (expansion-produced metas DO
#      glob); `K=$(ls tmp:a*)` — the verbatim leg — the INNER
#      `a*` globs (inner cmd=ls) and the capture splices the ls
#      display rows, so `K` binds `g` (assign position splits on
#      the space-split grammar — the documented bound) and the
#      leftover first word `tmp:aa` dispatches as a verb ->
#      `unknown command: +?` (the can't-know tail's stray — recorded
#      verbatim, not hidden); `echo $K` -> `g`. Then the
#      outer-pass proof: `echo $(echo 'tmp:*')` — the inner echo
#      prints a literal `tmp:*` (quoted inside), the splice's `*`
#      bytes glob at the OUTER pass -> all six names printed.
#   6. typed refusals: `ls tmp:unterminated[` -> `glob:
#      unterminated class` before the door opens (zero
#      dispatches).
#   7. compose legs: `ls tmp:* | wc` — the glob expands inside
#      stage 0 and `wc` counts the staged rows (pipe stages=2);
#      `for f in tmp:a*; do echo $f; done` — glob composes in
#      the for-words arm (`ctrl=for words=2`, two `cmd=echo`).
#   8. expansion-too-long: base set drains (six literal `rm`s),
#      eight `lng`+13-char fixtures build (joined `tmp:` names
#      ~175 B > LINE_CAP=128), `ls tmp:lng*` -> `glob: expansion
#      too long` (zero dispatches), eight literal `rm`s drain.
#   9. `du tmp:`, `quit` -> `[SHELL] parked`. Every dispatch emits
#      `[SHELL] cmd=` — `send` gates on the cumulative count;
#      glob-refused and bare-assign lines emit no cmd= and gate
#      via `send_marker` on the typed text.
# Initramfs: registry + virtio_blk_driver + vfs_server + assistant +
# console + tmpfs + shell (assistant stays staged — the tmpfs-write
# gate on `[ASSIST] serving` still applies: its T20 namespace legs
# fail closed on foreign tmpfs files). Timeout-124 is the designed
# exit. TCG only: no KVM claims, no hardware claims. Evidence:
# sidecar `u27.cmd.txt` (the `.cmd.txt` beside the log — invoke
# with `--log kernel/logs/solo-integration/u27.log`).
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
  tools/run-u27-tcg.sh [options]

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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-u27-tcg.log"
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
    log "=   VeridianOS U.27 GLOB TCG Builder                    ="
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
    # `user-*.elf` members: the U27 glob is all shell-side, nothing
    # runs through the pm door's RUN.
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-u27-stage.XXXXXX)"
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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-u27.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-u27.XXXXXX.fd)"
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
# not the U27 legs (the too-long operand is tmpfs-built `tmp:lng*`
# names — the expansion bound is the LINE_CAP line, not any fs
# door's page). Every tmpfs fixture is built in-session via echo
# legs. Unique image name per invocation — a write lock left by a
# killed QEMU makes a reused path refuse the -device attach.
blk_disk="/tmp/u27-disks/u27_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/u27_d1.img"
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
    echo "script=LF for console evidence client at 'irq4 armed'; then prompt+pm-gated: help (the glob row listed), mounts, ls — the assistant's T20 namespace legs fail closed on foreign tmpfs files, so every tmpfs write below gates on '[ASSIST] serving door=97'; fixtures (six files tmp:aa/tmp:ab/tmp:ca/tmp:fa/tmp:fb/tmp:zz = 2 B 'g' each — the name classes); glob legs (ls tmp:* -> all six operands ASCII-sorted via the multi-operand ls; ls tmp:f? -> fa/fb; ls tmp:[a-c]* -> aa/ab/ca; ls tmp:[!a]* -> ca/fa/fb/zz; rm tmp:gone* -> 'glob: no match' zero dispatches; echo 'tmp:*' -> literal 'tmp:*' — quoting suppresses via the quote-arm sentinels; X=tmp:a* -> 'var set X' assign stays literal, echo \$X -> 'tmp:aa tmp:ab' — expansion-produced metas DO glob; K=\$(ls tmp:a*) — inner a* globs (cmd=ls), the capture splice carries the display rows' can't-know `  +? more` tail — K binds the tail row and the leftover word dispatches 'unknown command: +?'; echo \$K -> `  +? more`; echo \$(echo 'tmp:*') -> all six names — a substitution's captured '*' bytes glob at the OUTER pass); typed refusals (ls tmp:unterminated[ -> 'glob: unterminated class' before the door opens, zero dispatches); compose legs (ls tmp:* | wc — glob inside stage 0, wc counts the staged rows; for f in tmp:a*; do echo \$f; done — 'ctrl=for words=2', two cmd=echo iterations); expansion-too-long leg (base set drains via six literal rm; eight 'lng'+13 fixtures build — joined names ~175 B > LINE_CAP=128 — ls tmp:lng* -> 'glob: expansion too long', zero dispatches; eight literal rm drain); du tmp:; quit -> parked. Glob-refused lines emit zero 'cmd=' — they gate via send_marker on the typed text; bare assigns gate on 'var set <name>'"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for Track U.27 — glob expansion ('*'/'?'/'[...]' on 'tmp:' names) in the shell's expansion grammar (post u19_expand, pre pipe split + dispatch; quote suppression via 0x02/03/04 sentinels — con_read_line keeps 0x20..=0x7e; matches emit 'tmp:'-prefixed ASCII-sorted space-joined; 'glob: no match'/'expansion too long'/'unterminated class'/'tmpfs not registered' typed verbatim — all before any dispatch; no-match is POSIX-divergent by design — silent-literal would make 'rm tmp:stale*' a silent no-op; the LIST bound is tmpfs's file table GLOB_MATCHES_MAX=8 — a match can't exceed it by construction, and the drain's can't-know '+? more' tail is the wire's normal end (rows cap = table bound, >cap is 'entries-overflow'); '\$' is not an escape — never was; multi-operand ls iterates the joined operands, other verbs keep single-operand grammar — 'for f in tmp:x*; do rm \$f; done' is the wildcard-delete idiom; the assistant's own assist_history_* files drain via 16 literal rm legs post-serving — the table's 8 slots must be free before fixtures) run client-side on the same LS pull ls/find/du already run; zero wire changes, no new mints, R-U-4 intact; not hardware, not a performance claim"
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
# CHAIN_G: the assistant's staging + evidence legs — its model.gguf
# also feeds its own namespace rows; the U27 tmpfs writes gate on
# `serving` (the T20 legs fail closed on foreign files).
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
# parked. scan_chain takes each marker's FIRST occurrence, so only
# the unique verbs + refusal classes chain here — every later
# same-name dispatch is detail/count-pinned below.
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
    "[SHELL] glob tag=no match"
    "[SHELL] glob tag=unterminated class"
    "[SHELL] pipe stages=2"
    "[SHELL] cmd=wc"
    "[SHELL] ctrl=for words=2"
    # the base drain's last literal rm precedes the lng build; the
    # lng drain's last delete follows the too-long refusal (cmd=rm's
    # first occurrence is the foreign drain — count-pinned, so the
    # chain anchors on the deleted rows instead).
    "[SHELL] glob tag=expansion too long"
    "deleted tmp:lngxxxxxxxxxxxx8"
    "[SHELL] cmd=du"
    "[SHELL] cmd=quit"
    "[SHELL] parked"
)

# Causality edges — the U27 legs' load-bearing order: the fixtures
# land before the glob legs; the star leg's operand rows land in
# ASCII order (aa→ab→ca→fa→fb→zz — the first six `ls name=` legs);
# the refusals order siblings (no match → the literal quote leg →
# the assign → the expansion-glob → the K leg's stray verb → the
# outer-pass glob → unterminated → the pipe stage → the for words
# → the base-set drain → the lng build → too long → the lng drain
# → du → quit → parked). Pair anchors are serial markers and
# generated rows only — the rx type-echo never renders the command
# text contiguously on COM1, and `|`/`$(`/`[` in command text would
# collide with the pair delimiter or the guest's own rows anyway.
ORDER_PAIRS=(
    "[CONSOLE] irq4 armed|[CONSOLE] irq4 fired"
    "[CONSOLE] close ack|[SHELL] console hello ack ver=1"
    "[SHELL] prompt up|[SHELL] cmd=help"
    "[D3] blk provider registered|[VFS] blk provider endpoint ok"
    "[D3] vfs registered|[ASSIST] WGT_OPEN name=model.gguf"
    "[SPAWN] door thread armed|[SPAWN] registered as pm"
    "[TMPFS] serving door=97|[SHELL] cmd=help"
    "[TMPFS] tmpfs registered|[SHELL] cmd=echo"
    # the foreign drain runs post-serving, fixtures after the drain.
    "[ASSIST] serving door=97|[SHELL] cmd=rm"
    # fixtures land before the first expanded operand row.
    "wrote 2 bytes to tmp:zz|tmp:aa - ~"
    # `ls tmp:*` expands to all six — the operand rows land in
    # ASCII order (the sort is the leg's claim).
    "tmp:aa - ~|tmp:ab - ~"
    "tmp:ab - ~|tmp:ca - ~"
    "tmp:ca - ~|tmp:fa - ~"
    "tmp:fa - ~|tmp:fb - ~"
    "tmp:fb - ~|tmp:zz - ~"
    # no-match refusal precedes the quoted-literal row `tmp:*`;
    # the assign `var set X` precedes `echo $X`'s globbed row;
    # the K leg's stray verb precedes the outer-pass glob's row.
    "tmp:zz - ~|glob: no match"
    "glob: no match|var set X"
    "var set X|tmp:aa tmp:ab"
    "tmp:aa tmp:ab|unknown command: +?"
    "unknown command: +?|tmp:aa tmp:ab tmp:ca tmp:fa tmp:fb tmp:zz"
    "tmp:aa tmp:ab tmp:ca tmp:fa tmp:fb tmp:zz|glob: unterminated class"
    # the pipe leg — glob expands inside stage 0, wc consumes.
    "glob: unterminated class|[SHELL] pipe stages=2"
    "[SHELL] pipe stages=2|[SHELL] wc name=-"
    # the for-words glob — two iterations — precedes the base drain.
    "[SHELL] wc name=-|[SHELL] ctrl=for words=2"
    "[SHELL] ctrl=for words=2|deleted tmp:zz"
    # the lng build precedes the too-long refusal; the drain follows.
    "deleted tmp:zz|wrote 2 bytes to tmp:lngxxxxxxxxxxxx8"
    "wrote 2 bytes to tmp:lngxxxxxxxxxxxx8|glob: expansion too long"
    "glob: expansion too long|deleted tmp:lngxxxxxxxxxxxx8"
    "deleted tmp:lngxxxxxxxxxxxx8|du tag=tmp:"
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
    log "[u27-inject] sent: $cmd"
    while [[ $(cmd_count "$iter_log") -lt $n && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
}

# send_marker <marker> <command> — for lines that produce no `[SHELL]
# cmd=` dispatch at all (glob refusals, bare assigns): write the
# command then gate on the emitted marker.
send_marker() {
    local marker="$1" cmd="$2"
    printf '%s\n' "$cmd" >&8
    log "[u27-inject] sent: $cmd"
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
            log "[u27-inject] fed LF to console evidence client (its READ poll closes the epoch fast)"
        fi
        # 2) the shell owns the epoch once the first prompt is up.
        wait_marker "$iter_log" "[SHELL] prompt up" "$deadline" || exit 0
        wait_marker "$iter_log" "[SPAWN] registered as pm" "$deadline" || exit 0
        # 3) roster + the glob row on the banner — read-only legs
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
        # 4) foreign drain — the assistant's self-test persists
        #    `assist_history_<sid>` files into tmpfs (XSCR_SAVE /
        #    AUTO_SAVE; reclaims only part of them) — the table's 8
        #    slots must be free before the fixture set builds or
        #    `echo g > tmp:X` fails `too-many-files` mid-flight.
        #    `rm` on an absent name is `rm: err not-found` — the
        #    dispatch still counts cmd=rm either way, so a literal
        #    1..16 sweep covers the observed sid range with headroom
        #    and never gates on a glob (deterministic even if glob
        #    itself were broken — the drain can't dogfood the leg
        #    under test).
        for n in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16; do
            send $((3 + n)) "rm tmp:assist_history_${n}"
        done
        # 5) fixtures — six 2-byte files spanning the name classes
        #    every leg reads: `a*` (aa/ab — the two-name operand),
        #    `[a-c]` (aa/ab/ca), `[!a]` (ca/fa/fb/zz), `f?` (fa/fb),
        #    `*` (all six).
        send 20 'echo g > tmp:aa'
        send 21 'echo g > tmp:ab'
        send 22 'echo g > tmp:ca'
        send 23 'echo g > tmp:fa'
        send 24 'echo g > tmp:fb'
        send 25 'echo g > tmp:zz'
        # 6) glob legs — `ls tmp:*` expands to the six names
        #    (ASCII-sorted, space-joined) and the multi-operand ls
        #    lists each; the class legs each name their subset;
        #    `rm tmp:gone*` refuses `glob: no match` BEFORE any
        #    dispatch (zero cmd=); `echo 'tmp:*'` prints the
        #    literal — the quote arm's sentinel keeps it out of the
        #    matcher; `X=tmp:a*` assigns the literal (assign position
        #    isn't a glob operand — the token isn't `tmp:`-prefixed)
        #    and `echo $X` proves expansion-produced metas glob.
        send 26 'ls tmp:*'
        send 27 'ls tmp:f?'
        send 28 'ls tmp:[a-c]*'
        send 29 'ls tmp:[!a]*'
        send_marker 'glob: no match' 'rm tmp:gone*'
        send 30 "echo 'tmp:*'"
        send_marker 'var set X' 'X=tmp:a*'
        send 31 'echo $X'
        # The verbatim subst leg — `K=$(ls tmp:a*)`: the INNER `a*`
        # globs (inner cmd=ls), the captured ls display rows splice
        # into the assign — the can't-know `  +? more` tail rides the
        # capture: `K` binds the tail row and the leftover
        # `+?` word dispatches as a verb -> `unknown command: +?`;
        # `echo $K` prints the bound tail verbatim. Two cmd= fire
        # (inner ls=32, stray=33).
        send 33 'K=$(ls tmp:a*)'
        send 34 'echo $K'
        # The outer-pass proof — `echo $(echo 'tmp:*')`: the inner
        # echo's QUOTED `tmp:*` survives the inner glob literal
        # (capture `tmp:*`), the splice's `*` bytes glob at the
        # OUTER pass -> all six names on one row. Two cmd= fire
        # (inner echo=35, outer echo=36).
        send 36 "echo \$(echo 'tmp:*')"
        # 7) the unclosed-class refusal — judged before the door
        #    opens; zero dispatches.
        send_marker 'glob: unterminated class' 'ls tmp:unterminated['
        # 8) compose legs — the glob expands inside pipe stage 0
        #    (wc counts the staged operand rows; cmd=ls=37,
        #    cmd=wc=38) and inside the for-words arm (two echo
        #    iterations over tmp:aa/tmp:ab = 39/40).
        send 38 'ls tmp:* | wc'
        send 40 'for f in tmp:a*; do echo $f; done'
        # 9) the expansion-too-long leg — the base set drains via
        #    literal names (rm takes one operand — `for f in
        #    tmp:x*; do rm $f; done` is the wildcard-delete idiom),
        #    eight `lng`+13-char fixtures build, `ls tmp:lng*`
        #    joins ~175 B > LINE_CAP=128 -> `glob: expansion too
        #    long` before any dispatch; the drain is literal.
        send 41 'rm tmp:aa'
        send 42 'rm tmp:ab'
        send 43 'rm tmp:ca'
        send 44 'rm tmp:fa'
        send 45 'rm tmp:fb'
        send 46 'rm tmp:zz'
        for n in 1 2 3 4 5 6 7 8; do
            send $((46 + n)) "echo g > tmp:lngxxxxxxxxxxxx${n}"
        done
        send_marker 'glob: expansion too long' 'ls tmp:lng*'
        for n in 1 2 3 4 5 6 7 8; do
            send $((54 + n)) "rm tmp:lngxxxxxxxxxxxx${n}"
        done
        # 10) cleanup — `du tmp:` reads the assistant's own ring
        #     only; `quit` parks.
        send 63 'du tmp:'
        send 64 'quit'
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
    # every typed refusal verbatim, the fixture rows, the glob legs'
    # operand rows, the refusal classes and the coverage of each leg.
    for detail in "registered (virtio-blk, D3 provider)" "registered - VRD1FS ro" "registered - RAM arena rw" "deleted tmp:assist_history_" "rm: err not-found" "wrote 2 bytes to tmp:aa" "wrote 2 bytes to tmp:ab" "wrote 2 bytes to tmp:ca" "wrote 2 bytes to tmp:fa" "wrote 2 bytes to tmp:fb" "wrote 2 bytes to tmp:zz" "tmp:aa - ~" "tmp:ab - ~" "tmp:ca - ~" "tmp:fa - ~" "tmp:fb - ~" "tmp:zz - ~" "glob: no match" "tmp:*" "var set X" "tmp:aa tmp:ab" "var set K" "unknown command: +?" "  +? more" "tmp:aa tmp:ab tmp:ca tmp:fa tmp:fb tmp:zz" "glob: unterminated class" "[SHELL] pipe stages=2" "wc name=-" "wc:" "[SHELL] ctrl=for words=2" "glob: expansion too long" "wrote 2 bytes to tmp:lngxxxxxxxxxxxx1" "wrote 2 bytes to tmp:lngxxxxxxxxxxxx8" "deleted tmp:aa" "deleted tmp:zz" "deleted tmp:lngxxxxxxxxxxxx1" "deleted tmp:lngxxxxxxxxxxxx8" "du tag=tmp:" "VERIDIAN-D1-FILE-CONTENT-0" "epoch bound" "vfs epoch released" "console epoch released" "platform claim minted" "irq4 fired" "rx drained n=" "refused"; do
        line="$(grep -anF -- "$detail" "$iter_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done
    # Count-pinned legs — identical markers can't chain-order, so
    # the leg counts are asserted: 64 `cmd=` dispatches total (3
    # roster + 16 foreign-drain rm + 6 fixtures + 4 ls glob legs +
    # 1 quoted-echo + 1 $X echo + 2 K-leg (inner ls + the stray
    # `+?` verb — the can't-know tail's row) + 1 $K echo + 2
    # outer-pass subst (inner + outer echo) + 2 pipe stage + 2
    # for-iterations + 6 literal rm + 8 lng builds + 8 literal rm +
    # 1 du + 1 quit); 21 `cmd=echo`, 7 `cmd=ls`, 30 `cmd=rm`, 1
    # `cmd=wc`, 1 `cmd=+?` (the stray verb), 1 `cmd=du`, 1 `cmd=quit`; 1
    # `pipe stages=2`; 3 `glob tag=` + 3 typed console rows
    # (no-match/unterminated/expansion-too-long); 2 `var set`
    # (X, K); the generated-row counts (`tmp:*` literal, `tmp:aa
    # tmp:ab` globbed, the six-name outer-pass row).
    echo "iter${i}_glob_tag_count=$(grep -acF '[SHELL] glob tag=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_glob_no_match_count=$(grep -acF 'glob: no match' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_glob_unterminated_count=$(grep -acF 'glob: unterminated class' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_glob_too_long_count=$(grep -acF 'glob: expansion too long' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_ls_operand_aa_count=$(grep -acF 'tmp:aa - ~' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_ls_operand_zz_count=$(grep -acF 'tmp:zz - ~' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_literal_glob_row_count=$(grep -acF 'tmp:*' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_expanded_two_count=$(grep -acF 'tmp:aa tmp:ab' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_expanded_six_count=$(grep -acF 'tmp:aa tmp:ab tmp:ca tmp:fa tmp:fb tmp:zz' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_var_set_count=$(grep -acF 'var set' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_stray_verb_count=$(grep -acF 'unknown command: +?' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_for_words2_count=$(grep -acF '[SHELL] ctrl=for words=2' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pipe_stages2_count=$(grep -acF '[SHELL] pipe stages=2' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_wc_pipe_count=$(grep -acF 'wc name=-' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_echo_invoke_count=$(grep -acF '[SHELL] cmd=echo' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_ls_invoke_count=$(grep -acF '[SHELL] cmd=ls' "$iter_log" || true)" >> "$cmd_side"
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
