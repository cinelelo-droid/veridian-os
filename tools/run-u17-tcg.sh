#!/usr/bin/env bash
# run-u17-tcg.sh — Track U.17 shell file-utility wave-5 TCG leg
# (A-U17-FILEOPS; extends the U14/U15/U16 surface): the wave's
# client-side verbs — `diff <a> <b>` (line-oriented unified-ish
# output: `---` hunks, `< `/`> ` rows, `files differ`/`files
# identical`), `cmp <a> <b>` (first differing byte N + line, EOF-on-
# shorter, or `cmp: identical`), `cut -d C -f N[,M..]` (single-char
# delimiter, ≤8 1-based fields, no ranges — refused verbatim), `tr
# A B < f` / `tr -d SET < f` (literal single-char translate / ≤8-char
# delete set over a 512-B window — `+? more` names the tail),
# `stat` (preexisting typed arm: `name - N bytes type=file` or
# `stat: err not-found`), and `file` (empty|ASCII text|data on a
# ≤64-B magic-free sample). Zero wire changes: every leg rides the
# D3 ops the shell already carries — STAT/OPEN/READ_BULK/SEEK/LS —
# and the staging verbs reuse the idle-between-commands
# SORT_LINES/SORT_LENS .bss block (the shell's 60-slot stage span
# stays at demand 54 after the opt-level=z package pin — the
# vmm_smoke 38.2 precedent).
#
# THE INJECTION CHOREOGRAPHY (the lane's claim: "wave-5 verbs are real
# userland value-add on the existing wire — the diff hunks are real
# staged lines, the cmp offsets are wire-counted bytes, the fields
# are cut on the literal delimiter, tr's window is named-honest, and
# every bound + refusal class surfaces typed"):
# QEMU's `-chardev pipe` exposes COM1 as host FIFOs. The runner writes:
#   1. `irq4 armed` → one LF for the console evidence client.
#   2. `[SHELL] prompt up` AND `[SPAWN] registered as pm` → the shell
#      owns its epoch; the pm door is published.
#   3. `help`, `mounts`, `ls` — roster + the verbs listed.
#   4. fixtures: `cp lines.txt tmp:l1.txt` (identical-copy operand),
#      `echo … >|>> tmp:l2.txt` (a 6-line variant — cherry→date on the
#      last row; the console's rx can't inject a newline byte into a
#      file, but echo's `>>` lands one line per leg), `echo …
#      tmp:csv.txt` (two `:`-delimited rows for cut), `mkdir tmp:d1`
#      (the dir-entry operand). `lines.txt` (6 lines: cherry/apple/banana/
#      apple/apple/cherry = 39 B) comes in the D1 image via
#      `build_d1_disk.py --extra-file` — MAX_ENTRIES=6 pins the image
#      census, so every U17 fixture beyond it is tmpfs-built (foreign
#      footprint ≤4 throughout). NOTE on tmp:d1: the wire's is-dir
#      refusal arm is closed vocabulary — D3_VFS_TYPE_DIR is
#      unreachable on the flat providers — so the dir entry honestly
#      stats as a 0-byte file and every d1 leg exercises the
#      dir-entry-as-empty-file path (still typed; the arm stays as
#      defensive code pinned by r_u17.rs).
#   5. `stat`/`file`: 39 B + not-found; ASCII text (hello.txt), data
#      (scratch.bin/multisector.bin), dir-entry-empty (tmp:d1),
#      not-found — `file tmp:z.txt` lands `empty` once the touch
#      fixture exists.
#   6. `diff`: identical (same operand + the cp'd tmpfs twin), the
#      last-line hunk (l2's `date` vs `cherry` — `< `,`> `,`---`),
#      the all-different drain (csv vs l2), err not-found, too-large
#      (model.gguf ≫ DIFF_MAX_BYTES), dir-entry drain (tmp:d1 →
#      `files differ` on 0-vs-6 staged lines).
#   7. `cmp`: identical (cp'd twin vs blk), differ byte 33 line 6
#      (l2's `d` vs `c` on the last row), err not-found, too-large,
#      dir-entry EOF (`cmp: EOF on d1 byte 1 line 1`) — the
#      EOF-on-empty leg lands once tmp:z.txt exists (empty vs l1:
#      `cmp: EOF on z.txt byte 1 line 1`).
#   8. `cut`: `-d : -f 2` (mmq/vvz) and `-f 1,3` (aa:7/bb:1) on the
#      csv fixture, attached `-d:`/`-f2` forms, then every typed
#      refusal verbatim — ranges not wire-expressible, the 8-field
#      bound, delimiter must be one char, missing `-d` usage,
#      err not-found, dir-entry empty (tmp:d1 → `lines=0`, no rows).
#   9. `tr`: translate `a`→`b` (apple→bpple, banana→bbnbnb), delete
#      `a` (banana→bnn), the literal-single-chars and literal-set
#      refusals, the 8-char `-d` bound, the 512-B window on
#      multisector.bin (+? more), err not-found, dir-entry
#      in=0/out=0 (tmp:d1).
#  10. `touch tmp:z.txt` → `file`/`stat` empty legs + the cmp EOF
#      leg, `cat tmp:l2.txt` content proof, non-regression
#      (`cat hello.txt`, `sort`, `wc`), cleanup (`rm`/`rmdir` →
#      `du tmp:` reads the assistant's own ring only), `quit`.
# Initramfs: registry + virtio_blk_driver + vfs_server + assistant +
# console + tmpfs + shell (assistant stays staged: the model.gguf it
# opens keeps the blk file census at 6 — and is the `diff`/`cmp`
# too-large + `file` data fixture). Timeout-124 is the designed exit.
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
  tools/run-u17-tcg.sh [options]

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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-u17-tcg.log"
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
    log "=   VeridianOS U.17 FILE-UTILITY TCG Builder              ="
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
    # `user-*.elf` members: the U17 verbs are all shell-side, nothing
    # runs through the pm door's RUN.
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-u17-stage.XXXXXX)"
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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-u17.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-u17.XXXXXX.fd)"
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
# assistant is staged — the U17 legs need it: model.gguf is the
# diff/cmp `too-large` operand and a `file` data sample (1186770 bytes
# with the real model; the image is at MAX_ENTRIES=6 with lines.txt
# appended, so every other fixture is tmpfs-built in-session).
# Unique image name per invocation — a write lock left by a killed
# QEMU makes a reused path refuse the -device attach.
blk_disk="/tmp/u17-disks/u17_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/u17_d1.img"
mkdir -p "$(dirname "$blk_disk")"
# The multi-line sort/uniq fixture — the console's rx can't inject a
# newline byte into a file, so the D1 image carries it: 6 lines with
# an adjacent duplicate pair (apple,apple) AND a non-adjacent repeat
# (cherry×2) — the sorted/unsorted leg can't fake either shape.
lines_fixture="$(dirname "$blk_disk")/lines.txt"
mkdir -p "$(dirname "$lines_fixture")"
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
    echo "script=LF for console evidence client at 'irq4 armed'; then prompt+pm-gated: help (diff cmp cut tr file listed), mounts, ls — the assistant's T20 namespace legs fail closed on foreign tmpfs files, so every tmpfs write below gates on '[ASSIST] serving door=97' (verified iter-1/2); fixtures all tmpfs-built (cp lines.txt l1, 6 echo legs build l2 = cherry/apple/banana/apple/apple/date, 2 echo legs build csv.txt = aa:mmq:7 + bb:vvz:1, mkdir d1 — image is at MAX_ENTRIES=6 so the D1 carries only lines.txt), stat legs (lines.txt 39 B, err not-found, z.txt 0 B after touch), file legs (ASCII hello.txt, data scratch.bin/multisector.bin, dir-entry-empty d1, err not-found, empty z.txt), diff legs (identical x2 incl. the cp'd twin, the cherry->date last-line hunk both directions, csv-vs-l2 all-different drain, err not-found, model.gguf too-large, dir-entry drain), cmp legs (identical, differ byte 33 line 6, err not-found, too-large, EOF-on-d1, EOF-on-z.txt byte 1 line 1), cut legs (-f 2 -> b,d; -f 1,3 -> a:7,c:1; attached -d:/-f2; refusals: ranges not wire-expressible, 8-field bound, delimiter must be one char, missing -d usage, err not-found, dir-entry-empty), tr legs (a->b gives bpple/bbnbnb, -d a gives pple/bnn, literal-single-chars refusal, literal-set refusal, 8-char -d bound, 512-B window on multisector.bin +? more, err not-found, dir-entry in=0/out=0), touch z.txt -> file/stat/cmp empty+EOF legs, non-regression (cat hello.txt, sort lines.txt, wc lines.txt), cleanup (rm l1/l2/z + rmdir d1 -> du tmp: reads the assistant's own ring only), quit"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for Track U.17 — the wave-5 file utilities (diff/cmp/cut/tr + file's classifier; stat's typed arm predates the wave and is exercised untouched) run client-side on the D3 ops the shell already carries: real staged-line hunks, wire-counted byte offsets, literal-delimiter fields, a named 512-B tr window, magic-free file typing, every bound + refusal typed on the wire'; not hardware, not a performance claim"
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
    "'shell' plumbed"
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
# also the U17 `too-large` / `data` fixture.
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
    "[SHELL] cmd=cp"
    "[SHELL] cmd=echo"
    "[SHELL] cmd=mkdir"
    "[SHELL] cmd=stat"
    "[SHELL] cmd=file"
    "[SHELL] cmd=diff"
    "[SHELL] cmd=cmp"
    "[SHELL] cmd=cut"
    "[SHELL] rm name="
    "[SHELL] cmd=tr"
    "[SHELL] cmd=touch"
    "[SHELL] cmd=cat"
    "[SHELL] cmd=sort"
    "[SHELL] cmd=wc"
    "[SHELL] cmd=rmdir"
    "[SHELL] cmd=du"
    "[SHELL] cmd=quit"
    "[SHELL] parked"
)

# Causality edges — the U17 legs' load-bearing order: the fixtures
# land before the verbs that stage them, diff's hunk grammar keeps
# `< ` rows ahead of `> ` rows inside each hunk, cmp's identical
# verdict precedes its byte-33 differ, every refusal class is ordered
# after its sibling class, and the touch fixture precedes the empty/
# EOF legs it feeds. (grep -aF
# first-occurrence picks the earliest matching line — the operands
# make each invoke marker unique.)
ORDER_PAIRS=(
    "[CONSOLE] irq4 armed|[CONSOLE] irq4 fired"
    "[CONSOLE] close ack|[SHELL] console hello ack ver=1"
    "[SHELL] prompt up|[SHELL] cmd=help"
    "[D3] blk provider registered|[VFS] blk provider endpoint ok"
    "[D3] vfs registered|[ASSIST] WGT_OPEN name=model.gguf"
    "[SPAWN] door thread armed|[SPAWN] registered as pm"
    "[TMPFS] serving door=97|[SHELL] cmd=help"
    "[TMPFS] tmpfs registered|[SHELL] cmd=cp"
    # fixtures land before first use: the cp'd twin precedes the
    # identical verdict; the last echo append precedes the first
    # differing hunk.
    "cp: copied lines.txt -> tmp:l1.txt|files identical"
    "appended 5 bytes to tmp:l2.txt|files differ"
    # diff's hunk grammar: the identical verdict precedes the first
    # hunk marker; `< ` rows precede `> ` rows inside each hunk.
    "files identical|< cherry"
    "< cherry|> date"
    "< date|> cherry"
    "< aa:mmq:7|< bb:vvz:1"
    # cmp's verdict ladder — identical precedes the byte-33 differ.
    "cmp: identical|cmp: differ byte 33 line 6"
    # every typed refusal class, ordered after its sibling.
    "stat: err not-found|hello.txt: ASCII text"
    "tmp:d1: empty|file: err not-found"
    "diff: err not-found|diff: too-large"
    "diff: too-large|[SHELL] diff name=d1"
    "cmp: err not-found|cmp: too-large"
    "cmp: too-large|cmp: EOF on d1"
    "cut: ranges not wire-expressible|cut: field list exceeds the 8-field bound"
    "cut: delimiter must be one char|usage: cut"
    "cut: err not-found|cut name=d1 lines=0"
    # cut rows — the f2 rows (mmq|vvz) precede the f1,3 rows.
    "mmq|vvz"
    "vvz|aa:7"
    "aa:7|bb:1"
    # the csv slot frees before tr stages; translations precede the
    # deletion's shrunken rows.
    "deleted tmp:csv.txt|bbnbnb"
    "bbnbnb|bnn"
    "tr: literal single chars only - no ranges|tr: literal set only - no ranges/classes"
    "tr: -d set exceeds the 8-char bound|tr: err not-found"
    "tr: err not-found|in=0 out=0 more=0"
    # the touch fixture feeds file/stat/cmp's empty+EOF legs.
    "touch: made|tmp:z.txt: empty"
    "tmp:z.txt: empty|tmp:z.txt - 0 bytes type=file"
    "tmp:z.txt - 0 bytes type=file|cmp: EOF on z.txt"
    # non-regression: the l2 content proof precedes hello.txt's.
    "[SHELL] cat name=tmp:l2.txt|[SHELL] cat name=hello.txt"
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
    log "[u17-inject] sent: $cmd"
    while [[ $(cmd_count "$iter_log") -lt $n && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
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
            log "[u17-inject] fed LF to console evidence client (its READ poll closes the epoch fast)"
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
        # 4) fixtures — all tmpfs-built (the D1 image is at
        #    MAX_ENTRIES=6: lines.txt rides --extra-file and nothing
        #    else fits). l1 is the identical-twin operand; l2's six
        #    echo legs build lines.txt-with-`date` as the last row;
        #    csv's two legs give cut a literal-':' file. The foreign
        #    footprint caps at 4 concurrent entries — the assistant's
        #    own ring holds the other four.
        send 4 'cp lines.txt tmp:l1.txt'
        send 5 'echo cherry > tmp:l2.txt'
        send 6 'echo apple >> tmp:l2.txt'
        send 7 'echo banana >> tmp:l2.txt'
        send 8 'echo apple >> tmp:l2.txt'
        send 9 'echo apple >> tmp:l2.txt'
        send 10 'echo date >> tmp:l2.txt'
        send 11 'echo aa:mmq:7 > tmp:csv.txt'
        send 12 'echo bb:vvz:1 >> tmp:csv.txt'
        send 13 'mkdir tmp:d1'
        # 5) stat / file — stat's typed arm predates the wave (its
        #    `name - N bytes type=file` row is verbatim-grepped by
        #    older runners, so it's exercised untouched); file's
        #    classifier gets ASCII/data/dir-entry-empty/not-found
        #    legs here and the `empty` leg once z.txt exists.
        send 14 'stat lines.txt'
        send 15 'stat tmp:l1.txt'
        send 16 'stat tmp:nope'
        send 17 'file hello.txt'
        send 18 'file scratch.bin'
        send 19 'file tmp:d1'
        send 20 'file tmp:nope'
        # 6) diff — identical (self + cp'd twin), the last-line hunk
        #    both directions, the csv-vs-l2 all-different drain, then
        #    every typed refusal.
        send 21 'diff lines.txt lines.txt'
        send 22 'diff lines.txt tmp:l2.txt'
        send 23 'diff tmp:l2.txt lines.txt'
        send 24 'diff tmp:csv.txt tmp:l2.txt'
        send 25 'diff tmp:nope lines.txt'
        send 26 'diff model.gguf lines.txt'
        send 27 'diff tmp:d1 lines.txt'
        # 7) cmp — identical twin, the byte-33 differ on the last
        #    row, then refusals; the EOF-on-shorter leg lands after
        #    touch creates the empty fixture.
        send 28 'cmp tmp:l1.txt lines.txt'
        send 29 'cmp tmp:l2.txt lines.txt'
        send 30 'cmp tmp:nope lines.txt'
        send 31 'cmp model.gguf lines.txt'
        send 32 'cmp tmp:d1 lines.txt'
        # 8) cut — f2 / f1,3 / attached forms on the csv fixture,
        #    then every typed refusal verbatim.
        send 33 'cut -d : -f 2 tmp:csv.txt'
        send 34 'cut -d : -f 1,3 tmp:csv.txt'
        send 35 'cut -d: -f2 tmp:csv.txt'
        send 36 'cut -d : -f 1-2 tmp:csv.txt'
        send 37 'cut -d : -f 1,2,3,4,5,6,7,8,9 tmp:csv.txt'
        send 38 'cut -d ab -f 1 tmp:csv.txt'
        send 39 'cut -f 2 tmp:csv.txt'
        send 40 'cut -d : -f 2 tmp:nope'
        send 41 'cut -d : -f 2 tmp:d1'
        # the csv slot frees for the touch fixture — footprint
        # drops to 3 (l1, l2, d1).
        send 42 'rm tmp:csv.txt'
        # 9) tr — translate, delete, every bound refusal verbatim,
        #    the 512-B window's `+? more` on multisector.bin, then
        #    the not-found/dir-entry-empty pair.
        send 43 'tr a b < lines.txt'
        send 44 'tr -d a < lines.txt'
        send 45 'tr a-z b < lines.txt'
        send 46 'tr -d a-m < lines.txt'
        send 47 'tr -d abcdefghi < lines.txt'
        send 48 'tr a b < multisector.bin'
        send 49 'tr a b < tmp:nope'
        send 50 'tr a b < tmp:d1'
        # 10) the touch fixture feeds file/stat's empty leg and
        #     cmp's EOF-on-shorter leg; then the l2 content proof.
        send 51 'touch tmp:z.txt'
        send 52 'file tmp:z.txt'
        send 53 'stat tmp:z.txt'
        send 54 'cmp tmp:z.txt tmp:l1.txt'
        send 55 'cat tmp:l2.txt'
        # 11) non-regression + cleanup — the foreign footprint
        #     drains to zero; `du tmp:` reads the assistant's own
        #     ring only.
        send 56 'cat hello.txt'
        send 57 'sort lines.txt'
        send 58 'wc lines.txt'
        send 59 'rm tmp:l1.txt'
        send 60 'rm tmp:l2.txt'
        send 61 'rm tmp:z.txt'
        send 62 'rmdir tmp:d1'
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
    # a-evid-corr (F-EVID-1-8): hits detail-found but never gates
    # overall_status — count them and fold into the verdict below.
    fp_hit=0
    dm_hit=0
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
            fp_hit=$((fp_hit + 1))
        fi
    done

    # Corroboration detail: the wire bytes the script produced —
    # every typed refusal verbatim, the content legs' bytes, the
    # U17 bounds and the coverage marker.
    for detail in "registered (virtio-blk, D3 provider)" "registered - VRD1FS ro" "registered - RAM arena rw" "diff cmp cut tr file" "cp: copied lines.txt -> tmp:l1.txt bytes=39" "wrote 7 bytes to tmp:l2.txt" "appended 5 bytes to tmp:l2.txt" "wrote 9 bytes to tmp:csv.txt" "appended 9 bytes to tmp:csv.txt" "mkdir: made" "lines.txt - 39 bytes type=file" "tmp:l1.txt - 39 bytes type=file" "stat: err not-found" "hello.txt: ASCII text" "scratch.bin: data" "tmp:z.txt: empty" "tmp:d1: empty" "file: err not-found" "files identical" "files differ" "---" "< cherry" "> date" "< date" "> cherry" "< aa:mmq:7" "< bb:vvz:1" "cmp: identical" "cmp: differ byte 33 line 6" "cmp: EOF on z.txt byte 1 line 1" "cmp: too-large" "cmp: err not-found" "cmp: EOF on d1 byte 1 line 1" "diff: too-large" "diff: err not-found" "diff name=d1" "mmq" "vvz" "aa:7" "bb:1" "cut: ranges not wire-expressible" "cut: field list exceeds the 8-field bound" "cut: delimiter must be one char" "usage: cut" "cut: err not-found" "cut name=d1 lines=0" "bpple" "bbnbnb" "bnn" "tr: literal single chars only - no ranges" "tr: literal set only - no ranges/classes" "tr: -d set exceeds the 8-char bound" "tr: err not-found" "in=0 out=0 more=0" "+? more" "touch: made" "deleted tmp:csv.txt" "deleted tmp:l1.txt" "deleted tmp:l2.txt" "deleted tmp:z.txt" "rmdir: removed" "du tag=tmp:" "wc: 6 6 39 lines.txt" "cherry" "apple" "banana" "VERIDIAN-D1-FILE-CONTENT-0" "sort name=lines.txt" "epoch bound" "vfs epoch released" "console epoch released" "platform claim minted" "irq4 fired" "rx drained n=" "refused"; do
        # a-evid-corr: the too-large legs only exist when the assistant
        # model file is staged — under --no-assistant they can never
        # appear, so they are skipped rather than counted as missing.
        if [[ "$with_assistant" -eq 0 ]] && [[ "$detail" == "cmp: too-large" || "$detail" == "diff: too-large" ]]; then
            continue
        fi
        line="$(grep -anF -- "$detail" "$iter_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
            dm_hit=$((dm_hit + 1))
        fi
    done
    # Count-pinned repeats — identical markers can't chain-order, so
    # the leg counts are asserted: 7 diff dispatches, 6 cmp, 9 cut,
    # 8 tr, 4 stat, 5 file, every too-large/not-found refusal, the
    # `+? more` markers (help rows + the tr window + du's tail), and
    # the full 64-command
    # dispatch count.
    echo "iter${i}_diff_invoke_count=$(grep -acF '[SHELL] cmd=diff' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_cmp_invoke_count=$(grep -acF '[SHELL] cmd=cmp' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_cut_invoke_count=$(grep -acF '[SHELL] cmd=cut' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_tr_invoke_count=$(grep -acF '[SHELL] cmd=tr' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_stat_invoke_count=$(grep -acF '[SHELL] cmd=stat' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_file_invoke_count=$(grep -acF '[SHELL] cmd=file' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_identical_count=$(grep -acF 'files identical' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_differ_count=$(grep -acF 'files differ' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_too_large_count=$(grep -acF ': too-large' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_dir_entry_marker_count=$(grep -acF 'name=d1' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_more_marker_count=$(grep -acF '+? more' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_not_found_count=$(grep -acF 'tag=not-found' "$iter_log" || true)" >> "$cmd_side"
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
        # a-evid-corr (F-EVID-1-8): fail_pattern/detail_missing rows now
        # gate overall_status — a recorded failure pattern or a missing
        # corroboration detail trips the run instead of passing beside
        # a clean marker chain.
        if [[ "$fp_hit" -eq 0 ]]; then
            echo "iter${i}_fail_pattern_gate=clean"
        else
            echo "iter${i}_fail_pattern_gate=tripped count=$fp_hit"
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
        if [[ "$dm_hit" -eq 0 ]]; then
            echo "iter${i}_detail_gate=complete"
        else
            echo "iter${i}_detail_gate=tripped count=$dm_hit"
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
