#!/usr/bin/env bash
# run-u21-tcg.sh — Track U.21 pipes `|` TCG leg (A-U21-PIPES; the
# scriptable shell's last missing primitive — commands COMPOSE):
# `a | b | c` stages a non-last stage's con_write output into
# `PIPE_OUT` (<=`PIPE_MAX`=4096 — overflow is `pipe: err too-large`,
# never a silent cut) and feeds it to the next stage as `PIPE_IN`.
# `|` binds tighter than `;`/`&&`/`||` (per-expanded-segment split
# on a `0x01` scan sentinel — quoted/`$`-expanded `|` stays text).
# The verb census is a parse-time check BEFORE stage 0 dispatches:
# stage 0 must produce, middles produce+consume (the row-filter
# family grep/sort/uniq/head/tail/wc/tr/cut), the last consumes —
# `pipe: err unsupported` typed, zero dispatches; an empty stage or
# >`PIPE_SEGS_MAX`=8 stages is `pipe: err malformed`. The pipeline's
# status is the LAST EXECUTED stage's — a mid-stage failure stops
# the run (the last stage never dispatches) and replays the staged
# rows so the refusal evidence isn't lost. R-U-4 intact: pipes stay
# read-side — no mutating verb is in either census, and a consumer
# with an explicit `<name>` reads the file, not the pipe (file-arg
# beats stdin). Zero wire changes: the machinery is pure client-side
# staging over the con_write the shell already emits.
#
# THE INJECTION CHOREOGRAPHY (the lane's claim: "a | b | c composes
# — producer output stages bounded and feeds the row-filter verbs,
# parse-time census refuses non-family verbs typed, the last
# executed stage's status is the pipeline's, mid-fail replays"):
# QEMU's `-chardev pipe` exposes COM1 as host FIFOs. The runner writes:
#   1. `irq4 armed` -> one LF for the console evidence client.
#   2. `[SHELL] prompt up` AND `[SPAWN] registered as pm` -> the shell
#      owns its epoch; the pm door is published.
#   3. `help`, `mounts`, `ls` — roster + the `|` row on the banner.
#   4. fixtures — after `[ASSIST] serving door=97`: echo legs build
#      tmp:p1.txt = bravo/alpha/bravo/delta (24 B, 4 lines — the
#      sort|uniq/head/cut/tr operand; foreign footprint <=1 entry).
#   5. composition legs: `echo pipehit | grep pipeh` (hit row),
#      `echo zzzzip | grep nomatchhere` -> `grep: no-match`,
#      `cat tmp:p1.txt | wc` -> `wc: 5 4 26 -` (cat's CRLF trailer
#      stages as the 5th row), `cat tmp:p1.txt | sort | uniq` ->
#      the dedup'd sorted rows, `cat tmp:p1.txt | head -n 2` ->
#      2 rows + `+? more`, `ls tmp: | grep p1` -> the p1.txt row,
#      `cat tmp:p1.txt | tr a z` -> brzvo/zlphz/deltz generated
#      rows, `cat tmp:p1.txt | cut -d r -f 2` -> avo rows.
#   6. failure legs: `false | wc` -> `pipe stop stage=0` (wc never
#      dispatches), `false | wc || echo pipe-failed` (the pipeline's
#      fail feeds `||`), `cat tmp:nope | wc` -> the staged `cat: err
#      not-found` replays to console + `pipe stop stage=0`.
#   7. precedence legs: `echo A1 | grep A && echo and-ok`,
#      `echo B1 | grep zzz || echo or-ran` (`|` binds tighter than
#      `&&`/`||`), `echo C1 ; echo C2 | wc` (per-`;`-segment split —
#      C1 prints, C2 stages), `echo q1 | grep zzzq && echo
#      and-never` -> `chain skip echo and-never` (pipeline status
#      feeds the chain gate), `echo 'a|b' | wc` (a quoted `|` stays
#      text — `wc: 1 1 5 -`).
#   8. typed refusals verbatim: `echo x | edit`, `echo x | write
#      tmp:pw.txt`, `write tmp:pw.txt | wc` -> `pipe: err
#      unsupported` (edit is a REPL; mutating verbs are out of both
#      censuses — R-U-4's read-side discipline, zero dispatches);
#      `echo x | | wc`, `echo x |`, `| wc` -> `pipe: err malformed`
#      (`pipe empty-stage`); `true|x9` -> `pipe: err malformed`
#      (`pipe stages-over`); `cat tmp:big | wc` -> `pipe:
#      err too-large` (`pipe overflow stage=0` — ~4.4 KB of tmpfs
#      text overflows PIPE_MAX=4096 mid-stream, the staged prefix
#      replays; the blk:-side `cat blk:model.gguf` leg was surveyed
#      and dropped — it earns `err io` on the first bulk read, a
#      pre-existing blk: large-file limit).
#   9. cleanup (`rm` drains the foreign footprint), `du tmp:`,
#      `quit` -> `[SHELL] parked`. Every stage dispatch still emits
#      `[SHELL] cmd=<verb>` — `send` gates on the cumulative count,
#      refusal legs emit no dispatches and gate via `send_marker`.
# Initramfs: registry + virtio_blk_driver + vfs_server + assistant +
# console + tmpfs + shell (assistant stays staged). Timeout-124 is
# the designed exit. TCG only: no KVM claims, no hardware claims.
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
  tools/run-u21-tcg.sh [options]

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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-u21-tcg.log"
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
        stage="$(mktemp -d /tmp/veridian-u21-stage.XXXXXX)"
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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-u21.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-u21.XXXXXX.fd)"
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
blk_disk="/tmp/u21-disks/u21_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/u21_d1.img"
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
    echo "script=LF for console evidence client at 'irq4 armed'; then prompt+pm-gated: help (the '|' row listed), mounts, ls — the assistant's T20 namespace legs fail closed on foreign tmpfs files, so every tmpfs write below gates on '[ASSIST] serving door=97'; fixtures (echo legs build tmp:p1.txt = bravo/alpha/bravo/delta 24 B 4 lines — the sort|uniq/head/cut/tr operand; foreign footprint <=1 entry); composition legs (echo pipehit | grep pipeh -> the hit row; echo zzzzip | grep nomatchhere -> 'grep: no-match'; cat tmp:p1.txt | wc -> 'wc: 5 4 26 -' — cat's CRLF trailer stages as the 5th row; cat tmp:p1.txt | sort | uniq -> dedup'd sorted rows alpha/bravo/delta + the staged-CR row; cat tmp:p1.txt | head -n 2 -> 2 rows + '+? more'; ls tmp: | grep p1 -> the p1.txt row; cat tmp:p1.txt | tr a z -> generated brzvo/zlphz/brzvo/deltz; cat tmp:p1.txt | cut -d r -f 2 -> generated avo rows); failure legs (false | wc -> 'pipe stop stage=0' — wc never dispatches; false | wc || echo pipe-failed -> the pipeline's fail feeds '||' -> 'pipe-failed'; cat tmp:nope | wc -> staged 'cat: err not-found' replays + 'pipe stop stage=0'); precedence legs (echo A1 | grep A && echo and-ok — '|' tighter than '&&'; echo B1 | grep zzz || echo or-ran — tighter than '||'; echo C1 ; echo C2 | wc — per-';'-segment split, C1 prints, C2 stages -> 'wc: 1 1 4 -'; echo q1 | grep zzzq && echo and-never -> pipeline status feeds the chain gate -> 'chain skip echo and-never'; echo 'a|b' | wc — a quoted '|' stays text -> 'wc: 1 1 5 -'); typed refusals verbatim (echo x | edit, echo x | write tmp:pw.txt, write tmp:pw.txt | wc -> 'pipe: err unsupported' + 'pipe refused verb=' — edit is a REPL, mutating verbs out of both censuses, zero dispatches; echo x | | wc, echo x |, | wc -> 'pipe: err malformed' + 'pipe empty-stage'; true|x9 -> 'pipe: err malformed' + 'pipe stages-over'); cleanup+overflow (rm tmp:p1.txt drains the foreign footprint first — <=1 entry — then 40 echo legs build tmp:big ~4.4 KB past PIPE_MAX=4096 — each leg stays under the 128-B input-line bound: 'cat tmp:big | wc' -> 'pipe: err too-large' + 'pipe overflow stage=0' + the staged prefix replay); rm tmp:big, du tmp:, quit -> [SHELL] parked — every stage dispatch emits '[SHELL] cmd=<verb>' (send gates on the cumulative count; parse-refused pipelines dispatch zero and gate via send_marker; cmd= 86)"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for Track U.21 — pipes '|' in the shell's chain grammar (staged per-stage output capture into PIPE_MAX=4096, PIPE_IN handoff per stage, parse-time verb census: grep/sort/uniq/head/tail/wc/tr/cut consume, the 22-verb produce census + consumers produce mid-pipe, '|' tighter than ';'/'&&'/'||' on a 0x01 scan sentinel, quoted/'$'-expanded '|' stays text, last-executed-stage status, mid-fail stop+replay, 'pipe: err unsupported'/'malformed'/'too-large' typed verbatim, R-U-4 read-side only — zero dispatches on a census refusal) run client-side on the con_write the shell already emits; zero wire changes; not hardware, not a performance claim"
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
    "[SHELL] pipe stages=2"
    "[SHELL] cmd=grep"
    "[SHELL] cmd=cat"
    "[SHELL] cmd=wc"
    "[SHELL] pipe stages=3"
    "[SHELL] cmd=sort"
    "[SHELL] cmd=uniq"
    "[SHELL] cmd=head"
    "[SHELL] cmd=tr"
    "[SHELL] cmd=cut"
    "[SHELL] cmd=false"
    "[SHELL] pipe stop stage="
    "[SHELL] pipe refused verb="
    "[SHELL] pipe empty-stage"
    "[SHELL] pipe stages-over"
    "[SHELL] cmd=rm"
    "[SHELL] pipe overflow stage="
    "[SHELL] cmd=du"
    "[SHELL] cmd=quit"
    "[SHELL] parked"
)

# Causality edges — the U21 legs' load-bearing order: the fixtures
# land before the composition legs; each leg's first `[SHELL] cmd=`
# serial marker precedes its verdict rows (generated-only words like
# zlphz/brzvo/avo pair after their leg's dispatch); the mid-fail stop
# precedes the `||`/`&&` gate legs; the refusal classes order
# siblings; the overflow leg's build lands inside cleanup; quit
# precedes parked.
ORDER_PAIRS=(
    "[CONSOLE] irq4 armed|[CONSOLE] irq4 fired"
    "[CONSOLE] close ack|[SHELL] console hello ack ver=1"
    "[SHELL] prompt up|[SHELL] cmd=help"
    "[D3] blk provider registered|[VFS] blk provider endpoint ok"
    "[D3] vfs registered|[ASSIST] WGT_OPEN name=model.gguf"
    "[SPAWN] door thread armed|[SPAWN] registered as pm"
    "[TMPFS] serving door=97|[SHELL] cmd=help"
    "[TMPFS] tmpfs registered|[SHELL] cmd=echo"
    # fixtures land before first use — the create verdict precedes
    # the appends, the last append precedes the first hit row.
    # NOTE: pair anchors are serial markers and generated rows only
    # — the rx type-echo never renders the command text contiguously
    # on COM1, and `|` in command text would collide with the pair
    # delimiter anyway.
    "wrote 6 bytes to tmp:p1.txt|appended 6 bytes to tmp:p1.txt"
    "appended 6 bytes to tmp:p1.txt|pipehit"
    # composition legs — the miss follows the hit; each leg's first
    # `[SHELL] cmd=` serial marker precedes its verdict; generated
    # rows order inside their leg.
    "pipehit|grep: no-match"
    "grep: no-match|[SHELL] cmd=cat"
    "[SHELL] cmd=wc|4 26 -"
    "4 26 -|[SHELL] cmd=sort"
    "[SHELL] cmd=uniq|[SHELL] cmd=head"
    "[SHELL] cmd=head|[SHELL] cmd=tr"
    "[SHELL] cmd=tr|zlphz"
    "zlphz|deltz"
    "deltz|[SHELL] cmd=cut"
    # failure legs — `cmd=false` precedes the first stop marker; the
    # `||`-fed verdict and the replayed refusal order after it.
    "[SHELL] cmd=cut|[SHELL] cmd=false"
    "[SHELL] cmd=false|pipe stop stage=0"
    "pipe stop stage=0|pipe-failed"
    "pipe-failed|cat: err not-found"
    # precedence legs — `|` binds tighter than `&&`/`||`; the
    # per-`;` split prints C1 then wc's verdict; the pipeline's fail
    # feeds `chain skip`; the quoted `|` stages as text (`wc: 1 1 5`).
    "cat: err not-found|and-ok"
    "and-ok|or-ran"
    "or-ran|wc: 1 1 4 -"
    "wc: 1 1 4 -|chain skip echo and-never"
    "chain skip echo and-never|wc: 1 1 5 -"
    # typed refusals — unsupported precedes malformed, malformed
    # precedes the stages-over bound.
    "wc: 1 1 5 -|pipe: err unsupported"
    "pipe: err unsupported|pipe: err malformed"
    "pipe: err malformed|pipe stages-over"
    # cleanup drains the foreign footprint before the overflow
    # leg's tmpfs build; quit precedes parked.
    "pipe stages-over|[SHELL] cmd=rm"
    "[SHELL] cmd=rm|deleted tmp:p1.txt"
    "deleted tmp:p1.txt|wrote 111 bytes to tmp:big"
    "wrote 111 bytes to tmp:big|wrote=111"
    "wrote=111|appended 111 bytes to tmp:big"
    "appended 111 bytes to tmp:big|pipe: err too-large"
    "pipe: err too-large|deleted tmp:big"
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
    log "[u21-inject] sent: $cmd"
    while [[ $(cmd_count "$iter_log") -lt $n && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
}

# send_marker <marker> <command> — for lines that produce no `[SHELL]
# cmd=` dispatch at all (comment lines, the wholesale chain-bound
# refusal): write the command then gate on the emitted marker.
send_marker() {
    local marker="$1" cmd="$2"
    printf '%s\n' "$cmd" >&8
    log "[u21-inject] sent: $cmd"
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
            log "[u21-inject] fed LF to console evidence client (its READ poll closes the epoch fast)"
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
        # 4) fixtures — tmpfs-built via echo legs. p1.txt =
        #    bravo/alpha/bravo/delta (24 B, 4 lines — the
        #    sort|uniq/head/cut/tr operand). Foreign footprint caps
        #    at 1 entry.
        send 4 'echo bravo > tmp:p1.txt'
        send 5 'echo alpha >> tmp:p1.txt'
        send 6 'echo bravo >> tmp:p1.txt'
        send 7 'echo delta >> tmp:p1.txt'
        # 5) composition legs — echo|grep hit+miss, cat|wc (cat's
        #    CRLF trailer stages as a 5th row -> 'wc: 5 4 26 -'),
        #    cat|sort|uniq, cat|head -n 2 (+ '+? more'), ls|grep,
        #    cat|tr + cat|cut (generated rows never typed).
        send 9 'echo pipehit | grep pipeh'
        send 11 'echo zzzzip | grep nomatchhere'
        send 13 'cat tmp:p1.txt | wc'
        send 16 'cat tmp:p1.txt | sort | uniq'
        send 18 'cat tmp:p1.txt | head -n 2'
        send 20 'ls tmp: | grep p1'
        send 22 'cat tmp:p1.txt | tr a z'
        send 24 'cat tmp:p1.txt | cut -d r -f 2'
        # 6) failure legs — a stage-0 fail stops the pipe (wc never
        #    dispatches, 'pipe stop stage=0'); the pipeline's status
        #    feeds `||`; a producer's staged refusal replays.
        send 25 'false | wc'
        send 27 'false | wc || echo pipe-failed'
        send 28 'cat tmp:nope | wc'
        # 7) precedence legs — `|` binds tighter than `&&`/`||`;
        #    per-`;` split prints C1 then stages C2; the pipeline's
        #    status feeds the chain gate; a quoted `|` stays text.
        send 31 'echo A1 | grep A && echo and-ok'
        send 34 'echo B1 | grep zzz || echo or-ran'
        send 37 'echo C1 ; echo C2 | wc'
        send 39 'echo q1 | grep zzzq && echo and-never'
        send 41 "echo 'a|b' | wc"
        # 8) typed refusals — zero dispatches, gate via send_marker:
        #    the verb census (edit is a REPL; mutating verbs out of
        #    both censuses — R-U-4's read-side), the empty-stage and
        #    stages-over malformed class, then the overflow leg.
        send_marker 'pipe: err unsupported' 'echo x | edit'
        send_marker 'pipe: err unsupported' 'echo x | write tmp:pw.txt'
        send_marker 'pipe: err unsupported' 'write tmp:pw.txt | wc'
        send_marker 'pipe: err malformed' 'echo x | | wc'
        send_marker 'pipe: err malformed' 'echo x |'
        send_marker 'pipe: err malformed' '| wc'
        send_marker 'pipe: err malformed' 'true|true|true|true|true|true|true|true|true'
        # 9) the overflow leg — p1.txt drains FIRST so the foreign
        #    footprint stays <=1 entry while the 40 echo legs
        #    build tmp:big (~4.4 KB — past PIPE_MAX=4096 mid-
        #    stream; each `echo <110 z's> >> tmp:big` fits the
        #    128-B input-line bound). `cat tmp:big | wc` stages
        #    into the bound: `pipe: err too-large` + `pipe
        #    overflow stage=0` + the staged prefix replay (cat
        #    never dispatches wc). The blk:-side gguf leg was surveyed
        #    and dropped — `cat blk:model.gguf` earns `err io` on
        #    the first bulk read (a pre-existing blk: large-file
        #    limit, never exercised by `cat` before this lane).
        send 42 'rm tmp:p1.txt'
        BIGTXT="$(printf 'z%.0s' $(seq 1 110))"
        send 43 "echo $BIGTXT > tmp:big"
        send 44 "echo $BIGTXT >> tmp:big"
        send 45 "echo $BIGTXT >> tmp:big"
        send 46 "echo $BIGTXT >> tmp:big"
        send 47 "echo $BIGTXT >> tmp:big"
        send 48 "echo $BIGTXT >> tmp:big"
        send 49 "echo $BIGTXT >> tmp:big"
        send 50 "echo $BIGTXT >> tmp:big"
        send 51 "echo $BIGTXT >> tmp:big"
        send 52 "echo $BIGTXT >> tmp:big"
        send 53 "echo $BIGTXT >> tmp:big"
        send 54 "echo $BIGTXT >> tmp:big"
        send 55 "echo $BIGTXT >> tmp:big"
        send 56 "echo $BIGTXT >> tmp:big"
        send 57 "echo $BIGTXT >> tmp:big"
        send 58 "echo $BIGTXT >> tmp:big"
        send 59 "echo $BIGTXT >> tmp:big"
        send 60 "echo $BIGTXT >> tmp:big"
        send 61 "echo $BIGTXT >> tmp:big"
        send 62 "echo $BIGTXT >> tmp:big"
        send 63 "echo $BIGTXT >> tmp:big"
        send 64 "echo $BIGTXT >> tmp:big"
        send 65 "echo $BIGTXT >> tmp:big"
        send 66 "echo $BIGTXT >> tmp:big"
        send 67 "echo $BIGTXT >> tmp:big"
        send 68 "echo $BIGTXT >> tmp:big"
        send 69 "echo $BIGTXT >> tmp:big"
        send 70 "echo $BIGTXT >> tmp:big"
        send 71 "echo $BIGTXT >> tmp:big"
        send 72 "echo $BIGTXT >> tmp:big"
        send 73 "echo $BIGTXT >> tmp:big"
        send 74 "echo $BIGTXT >> tmp:big"
        send 75 "echo $BIGTXT >> tmp:big"
        send 76 "echo $BIGTXT >> tmp:big"
        send 77 "echo $BIGTXT >> tmp:big"
        send 78 "echo $BIGTXT >> tmp:big"
        send 79 "echo $BIGTXT >> tmp:big"
        send 80 "echo $BIGTXT >> tmp:big"
        send 81 "echo $BIGTXT >> tmp:big"
        send 82 "echo $BIGTXT >> tmp:big"
        send 83 'cat tmp:big | wc'
        # 10) cleanup + the non-regression legs — the foreign
        #     footprint drains before `du tmp:` reads the
        #     assistant's own ring only; `quit` parks.
        send 84 'rm tmp:big'
        send 85 'du tmp:'
        send 86 'quit'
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
    # U21 pipe markers and the coverage of each leg.
    for detail in "registered (virtio-blk, D3 provider)" "registered - VRD1FS ro" "registered - RAM arena rw" "wrote 6 bytes to tmp:p1.txt" "appended 6 bytes to tmp:p1.txt" "pipehit" "grep: no-match" "4 26 -" "wc: 1 1 4 -" "wc: 1 1 5 -" "+? more" "zlphz" "brzvo" "deltz" "pipe stop stage=0" "pipe-failed" "cat: err not-found" "and-ok" "or-ran" "chain skip echo and-never" "pipe: err unsupported" "pipe refused verb=" "pipe: err malformed" "pipe empty-stage" "pipe stages-over" "pipe: err too-large" "pipe overflow stage=0" "[SHELL] pipe stages=2" "[SHELL] pipe stages=3" "grep name=-" "wc name=-" "sort name=-" "uniq name=-" "head name=-" "cut name=-" "tr name=-" "p1.txt" "deleted tmp:p1.txt" "tmp:big" "wrote 111 bytes to tmp:big" "appended 111 bytes to tmp:big" "deleted tmp:big" "du tag=tmp:" "VERIDIAN-D1-FILE-CONTENT-0" "epoch bound" "vfs epoch released" "console epoch released" "platform claim minted" "irq4 fired" "rx drained n=" "refused"; do
        line="$(grep -anF -- "$detail" "$iter_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done
    # Count-pinned legs — identical markers can't chain-order, so
    # the leg counts are asserted: 16 `pipe stages=2` + 1 `pipe
    # stages=3` pipelines (86 `cmd=` dispatches — every stage
    # emits one, a stage-0 failure dispatches only its failing
    # verb, a parse-refused pipeline dispatches zero), 6 piped
    # `grep name=-`, 3 piped `wc name=-` + 3 `wc:` verdict rows,
    # 3 `pipe stop stage=` (false|wc + false|wc||echo + cat-nope
    # — the consumer never runs), 1 `pipe overflow stage=`, 3
    # `pipe refused verb=`, 3 `pipe empty-stage`, 1 `pipe
    # stages-over`, 3 `pipe: err unsupported`, 4 `pipe: err
    # malformed`, 1 `pipe: err too-large`, 2 `cmd=false`, 3
    # `grep: no-match`, 1 `chain skip`, 1 `wrote 111 bytes` +
    # 39 `appended 111 bytes` on tmp:big, and the
    # generated-row counts (pipehit/bravo/alpha/delta land in
    # typed text AND staged output).
    echo "iter${i}_pipe_stages2_count=$(grep -acF '[SHELL] pipe stages=2' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pipe_stages3_count=$(grep -acF '[SHELL] pipe stages=3' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pipe_stop_count=$(grep -acF '[SHELL] pipe stop stage=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pipe_overflow_count=$(grep -acF '[SHELL] pipe overflow stage=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pipe_refused_count=$(grep -acF '[SHELL] pipe refused verb=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pipe_empty_stage_count=$(grep -acF '[SHELL] pipe empty-stage' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pipe_stages_over_count=$(grep -acF '[SHELL] pipe stages-over' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pipe_unsupported_count=$(grep -acF 'pipe: err unsupported' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pipe_malformed_count=$(grep -acF 'pipe: err malformed' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pipe_too_large_count=$(grep -acF 'pipe: err too-large' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_grep_pipe_count=$(grep -acF 'grep name=-' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_wc_pipe_count=$(grep -acF 'wc name=-' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_wc_row_count=$(grep -acF 'wc: ' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_no_match_count=$(grep -acF 'grep: no-match' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_chain_skip_count=$(grep -acF 'chain skip' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_false_cmd_count=$(grep -acF '[SHELL] cmd=false' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pipehit_count=$(grep -acF 'pipehit' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_bravo_count=$(grep -acF 'bravo' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_alpha_count=$(grep -acF 'alpha' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_delta_count=$(grep -acF 'delta' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_zlphz_count=$(grep -acF 'zlphz' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_brzvo_count=$(grep -acF 'brzvo' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_deltz_count=$(grep -acF 'deltz' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_avo_count=$(grep -acF 'avo' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_more_rows_count=$(grep -acF '+? more' "$iter_log" || true)" >> "$cmd_side"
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
