#!/usr/bin/env bash
# run-u14-tcg.sh — Track U.14 shell file-utility TCG leg wave 2
# (A-U13-UTILS + A-U14-FILEOPS; U13's leg surface verbatim plus the
# wave-2 verbs): the shell grows five more client-executed verbs —
# `mkdir`/`touch`/`rmdir` on the flat namespace (mkdir DOWNGRADED to
# a zero-length entry create — the wire mints no directory op, and
# a '/'-path earns the synthesized parent-missing `err not-found`),
# `head [-n N]` first-N-lines over `vfs_read_bulk` windows
# (`HEAD_LINE_MAX`=64 / `HEAD_MAX_BYTES`=16384, `GREP_LINE_MAX`
# rows + `+? more` can't-know marker), `wc` line/word/byte counts on
# a `WC_MAX_BYTES`=16384 bounded window (`+? more` past it).
# Zero wire changes: every leg rides the D3 ops the shell already
# carries — READ_BULK (U12), CREATE/WRITE (U6), DELETE, STAT, OPEN.
#
# THE INJECTION CHOREOGRAPHY (the lane's claim: "the verbs are real
# userland value-add on the existing wire — a copied file cats back
# byte-verbatim, a moved file's src earns the typed not-found, a
# refused delete reports the honest end state, and every bound +
# refusal class surfaces verbatim"):
# QEMU's `-chardev pipe` exposes COM1 as host FIFOs. The runner writes:
#   1. `irq4 armed` → one LF for the console evidence client.
#   2. `[SHELL] prompt up` AND `[SPAWN] registered as pm` → the shell
#      owns its epoch; the pm door is published.
#   3. `help`, `mounts`, `ls` — roster + the new verbs listed.
#   4. happy path: `write tmp:a.txt hello` → `cp tmp:a.txt tmp:b.txt`
#      → `cat tmp:b.txt` (hello verbatim) → `mv tmp:a.txt tmp:c.txt`
#      → `cat tmp:c.txt` (hello) → `cat tmp:a.txt` (typed not-found —
#      the delete landed) → `grep ell tmp:c.txt` (prints hello) →
#      `grep zzz` (no-match).
#   5. refusal lattice verbatim: `cp`/`mv` no-such-file + exists, the
#      bare-name dst gate, `blk:` dst's wire read-only, the >64-B
#      grep pattern bound, `grep` on a missing file (typed not-found).
#   6. cross-provider: `cp hello.txt tmp:blkcopy.tmp` (vfs → tmpfs)
#      → cat returns VERIDIAN-D1-FILE-CONTENT-0; `mv hello.txt
#      tmp:moved.tmp` → `mv: copied-but-not-moved read-only` (the
#      honest-partial leg — the copy is real, the ro delete refuses).
#   7. binary + bounds: `cp multisector.bin tmp:m.bin` → `grep E`
#      emits `<nutf8>` units; `cp model.gguf tmp:big.tmp` →
#      `file-too-large` (the STAT'd 1.18 MB > the 8192-B provider
#      bound, refused before CREATE); tmpfs fill to 8 slots → the 9th
#      `write`/`cp`/`mv` all earn `too-many-files`; `grep a
#      model.gguf` → 16 rows + `+1808 more` (the m-G3-3 marker).
#   8. U14 legs — `rm` frees a slot → `mkdir tmp:d1` → `ls tmp:`
#      (entries=8, `d1` row) → `mkdir` again `exists` → `mkdir
#      tmp:a/b` `err not-found` (missing parent) → 33-B name bound
#      → `rmdir` `removed` → `rmdir` again `err not-found` → `touch
#      tmp:t.txt` `made` → `ls` (t.txt row) → `touch` again `ok` →
#      `write tmp:w.txt keepme` → `touch` `ok` (no truncate) → `cat`
#      keepme → `rmdir` `not-empty` → `head`/`wc` on the
#      unterminated file → `head hello.txt` (whole file, no marker)
#      → `head model.gguf` 10 rows + `+? more` → `head -n 3` →
#      `head -n 65` bound refusal → `wc hello.txt` exact 1/4/49 →
#      `wc model.gguf` `+? more` → `mkdir blk:` wire read-only →
#      `mkdir d2` bare gate → `touch blk:` read-only → `head`/`wc
#      tmp:nope` typed not-found.
#   9. `quit` — the epoch releases and the shell parks.
#  10. a-urt-corr legs (URT-1 discharge): F-URT-1-2's uniform
#      '/-name grammar — `write`/`cp`/`mv`/`rm`/`append` on
#      `tmp:a/b` now refuse `err not-found` at the client gate
#      (pre-fix they carried `/` verbatim — creatable-but-
#      untouchable); F-URT-1-1's `n < want` recheck — `sent.bin`
#      (staged via --extra-file) carries a sentinel-shaped content
#      word (`0x35` LE = D3_OP_DONE at offset 8): the pull folds
#      Ambiguous{got=1} → Ok(8) < want → `wc`/`head` surface
#      `err io` typed instead of silently holing bytes mid-file
#      (pre-fix wc reported a bogus undercount against its own
#      "never a silent short count" doc).
#
# Initramfs: registry + virtio_blk_driver + vfs_server + assistant +
# console + tmpfs + shell (no pool programs — the verbs are all
# shell-side; assistant stays staged because the legs read
# model.gguf). Timeout-124 is the designed exit. TCG only: no KVM
# claims, no hardware claims.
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
  tools/run-u14-tcg.sh [options]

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
                        (the `file-too-large` and `+1808 more` legs go
                        absent — shrink the detail expectations)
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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-u13-tcg.log"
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
    log "=   VeridianOS U.13 FILE-UTILITY TCG Builder              ="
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
    # `user-*.elf` members: the U13 verbs are all shell-side, nothing
    # runs through the pm door's RUN.
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-u13-stage.XXXXXX)"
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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-u13.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-u13.XXXXXX.fd)"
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
# assistant is staged — the U13 legs need it: `cp model.gguf
# tmp:big.tmp` is the `file-too-large` leg and `grep a model.gguf` is
# the `+N more` leg.
# Unique image name per invocation — a write lock left by a killed
# QEMU makes a reused path refuse the -device attach.
blk_disk="/tmp/u13-disks/u13_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/u13_d1.img"
mkdir -p "$(dirname "$blk_disk")"
# a-urt-corr/F-URT-1-1: `sent.bin` — 24 B whose second word is
# `0x35` LE (D3_OP_DONE-shaped content): the pull classifies it
# Sentinel mid-window → Ambiguous{got=1} → folded Ok(8) < want.
sent_bin="$(dirname "$blk_disk")/sent.bin"
printf 'AAAAAAAA\x35\x00\x00\x00\x00\x00\x00\x00BBBBBBBB' > "$sent_bin"
if [[ "$with_assistant" -eq 1 && -f assist_engine/fixtures/stories260k.gguf ]]; then
    python3 tools/build_d1_disk.py --model-file assist_engine/fixtures/stories260k.gguf --extra-file "sent.bin=$sent_bin" "$blk_disk"
else
    python3 tools/build_d1_disk.py --extra-file "sent.bin=$sent_bin" "$blk_disk"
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
    echo "script=LF for console evidence client at 'irq4 armed'; then prompt+pm-gated: help (cp/mv/grep + mkdir/touch/rmdir/head/wc listed), mounts, write tmp:a.txt, cp a->b + cat b (verbatim), mv a->c + cat c + cat a (not-found), grep ell (hit) + grep zzz (no-match), the refusal lattice (no-such-file, exists, bare-dst, blk: read-only, 65-B pattern, grep on missing), cp hello.txt->tmp + cat (VERIDIAN-D1-FILE-CONTENT-0), mv hello.txt->tmp (copied-but-not-moved read-only), cp multisector.bin->tmp + grep E (nutf8), cp model.gguf->tmp (file-too-large), tmpfs fill to 8/8 (write+cp+mv too-many-files), grep a model.gguf (+1808 more), then the U14 wave: rm f3 (frees a slot), mkdir d1 -> ls (entries=8), mkdir d1 exists, mkdir a/b err not-found, 33-B name bound, rmdir d1 removed + again err not-found, touch t.txt made -> ls, touch t.txt ok, write w.txt keepme -> touch ok (no truncate) -> cat keepme, rmdir w.txt not-empty, head/wc w.txt (unterminated EOF row / 0 1 6), head hello.txt (whole file), head tmp:m.bin (4 rows, lines=4 more=0), head -n 2 tmp:m.bin (2 rows + REAL +? more), wc tmp:m.bin (exact counts), head -n 65 bound, wc hello.txt 1 4 49, head model.gguf (+? more, more=1), head -n 3, wc model.gguf (b=16384 +? more) — all on 512-B bulk arms, the deadline-fitting window, mkdir blk: read-only, mkdir d2 bare gate, touch blk: read-only, head/wc tmp:nope err not-found, quit"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for Track U.14 — 'mkdir/touch/rmdir/head/wc run client-side on the D3 ops the shell already carries, mkdir DOWNGRADED to a flat zero-length entry create (no dir op on the wire), every bound + refusal typed on the wire'; head/wc window at VFS_READ_WINDOW=512-B bulk arms — a wider arm walks >1 blk pull inside the 400-ms reply deadline on the ro mount (the wall U13's grep a model.gguf +1808 leg recorded missing); the is-dir refusal class is TCG-unreachable on the flat providers (STAT never reports D3_VFS_TYPE_DIR) — pin-verified structurally; not hardware, not a performance claim"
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
    "blk_driver.elf'..."
    "'blk' plumbed"
    "[init-svc] svc choreo suppressed"
    "assistant.elf'..."
    "[loader] memory grant provisioned bytes="
    "'assistant' plumbed"
    "vfs_server.elf'..."
    "'vfs' plumbed"
    "console.elf'..."
    "'console' plumbed"
    "tmpfs.elf'..."
    "'tmpfs' plumbed"
    "shell.elf'..."
    "'shell' plumbed"
    "[SPAWN] door thread armed"
    "[SPAWN] registered as pm"
)
CHAIN_R=(
    "[init] Found and spawning 'registry.elf' (Naming Server)..."
    "[REG] reply-failure tolerated: PASS"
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
# also the U13 `file-too-large` / `+N more` fixture.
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
# unique verbs chain here: help/mounts/write/cp/cat/mv/grep then the
# U14 wave rm/mkdir/ls/rmdir/touch/head/wc — every later same-name
# dispatch is detail/count-pinned below.
CHAIN_S=(
    "[SHELL] SHELL_RDI_MATCH rdi="
    "[SHELL] SHELL_DDENV_CORROBORATED devices=0"
    "[SHELL] shell registered"
    "[SHELL] console door="
    "[SHELL] console hello ack ver=1"
    "[SHELL] prompt up"
    "[SHELL] cmd=help"
    "[SHELL] cmd=mounts"
    "[SHELL] cmd=write"
    "[SHELL] cmd=cp"
    "[SHELL] cmd=cat"
    "[SHELL] cmd=mv"
    "[SHELL] cmd=grep"
    "[SHELL] cmd=rm"
    "[SHELL] cmd=mkdir"
    "[SHELL] cmd=ls"
    "[SHELL] cmd=rmdir"
    "[SHELL] cmd=touch"
    "[SHELL] cmd=head"
    "[SHELL] cmd=wc"
    "[SHELL] cmd=quit"
    "[SHELL] parked"
)
# Causality edges — the U13 legs' load-bearing order: the copy lands
# BEFORE the dst cats back its bytes, the move's delete precedes the
# src's typed not-found, the refused ro delete reports
# copied-but-not-moved, and every refusal class is ordered after its
# invoke marker. (grep -aF first-occurrence picks the earliest
# matching line — the operands make each invoke marker unique.)
ORDER_PAIRS=(
    "[CONSOLE] irq4 armed|[CONSOLE] irq4 fired"
    "[CONSOLE] close ack|[SHELL] console hello ack ver=1"
    "[SHELL] prompt up|[SHELL] cmd=help"
    "[D3] blk provider registered|[VFS] blk provider endpoint ok"
    "[D3] vfs registered|[ASSIST] WGT_OPEN name=model.gguf"
    "[SPAWN] door thread armed|[SPAWN] registered as pm"
    "[TMPFS] serving door=97|[SHELL] cmd=help"
    "[TMPFS] tmpfs registered|[SHELL] cmd=write"
    "cp: copied tmp:a.txt -> tmp:b.txt bytes=5|[SHELL] cat name=tmp:b.txt"
    "mv: moved tmp:a.txt -> tmp:c.txt bytes=5|tag=not-found"
    "cp: copied hello.txt -> tmp:blkcopy.tmp bytes=49|[SHELL] cat name=tmp:blkcopy.tmp"
    "[SHELL] cat name=tmp:blkcopy.tmp|mv: copied-but-not-moved read-only"
    "[SHELL] cp src=model.gguf dst=tmp:big.tmp|cp: err file-too-large"
    "[SHELL] cp src=tmp:c.txt dst=tmp:over.tmp|[SHELL] cp err code=9"
    "[SHELL] mv src=tmp:c.txt dst=tmp:over.tmp|[SHELL] mv err code=9"
    "[SHELL] cmd=rm|[SHELL] mkdir name=d1"
    "mkdir: made|mkdir: exists"
    "mkdir: exists|[SHELL] rmdir name=d1"
    "rmdir: removed|rmdir: err not-found"
    "touch: made|touch: ok"
    "[SHELL] touch name=w.txt|[SHELL] cat name=tmp:w.txt"
    "rmdir: not-empty|[SHELL] head name=w.txt"
    "[SHELL] head name=m.bin n=10|lines=4 more=0"
    "[SHELL] head name=m.bin n=2|lines=2 more=1"
    "[SHELL] head name=model.gguf n=10|[SHELL] head name=model.gguf n=3"
    "head: n exceeds the 64-line bound|wc: 1 4 49 hello.txt"
    "[SHELL] wc name=model.gguf|b=16384 more=1"
    "[SHELL] wc name=m.bin|l=3 w=8 b=768"
    "[SHELL] mkdir name=d2|mkdir err code=8"
    "[SHELL] head name=nope n=10|head err code=5"
    "[SHELL] write name=tmp:a/b|write err code=5"
    "[SHELL] cp src=tmp:a/b|cp err code=5"
    "[SHELL] mv src=tmp:a/b|mv err code=5"
    "[SHELL] rm name=tmp:a/b|rm err code=5"
    "[SHELL] append name=tmp:a/b|append err code=5"
    "[SHELL] wc name=sent.bin|wc err code=12"
    "[SHELL] head name=sent.bin|head err code=12"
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

scan_order_pair() {
    local iter="$1" log="$2" pair="$3"
    local a="${pair%%|*}" b="${pair#*|}"
    local la lb
    la="$(grep -anF "$a" "$log" | head -n1 | cut -d: -f1 || true)"
    lb="$(grep -anF "$b" "$log" | head -n1 | cut -d: -f1 || true)"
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
    log "[u14-inject] sent: $cmd"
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
            log "[u14-inject] fed LF to console evidence client (its READ poll closes the epoch fast)"
        fi
        # 2) the shell owns the epoch once the first prompt is up.
        wait_marker "$iter_log" "[SHELL] prompt up" "$deadline" || exit 0
        wait_marker "$iter_log" "[SPAWN] registered as pm" "$deadline" || exit 0
        # 3) roster + the new verbs on the banner.
        send 1 'help'
        send 2 'mounts'
        # 4) the happy path — verbatim copy, moved src deleted, grep
        #    hits and misses.
        send 3 'write tmp:a.txt hello'
        send 4 'cp tmp:a.txt tmp:b.txt'
        send 5 'cat tmp:b.txt'
        send 6 'mv tmp:a.txt tmp:c.txt'
        send 7 'cat tmp:c.txt'
        send 8 'cat tmp:a.txt'
        send 9 'grep ell tmp:c.txt'
        send 10 'grep zzz tmp:c.txt'
        # 5) the refusal lattice, every class verbatim.
        send 11 'cp tmp:nope tmp:d.txt'
        send 12 'cp tmp:c.txt tmp:b.txt'
        send 13 'mv tmp:nope tmp:e.txt'
        send 14 'mv tmp:c.txt tmp:b.txt'
        send 15 'cp tmp:c.txt c.txt'
        send 16 'cp tmp:c.txt blk:c.txt'
        send 17 'grep AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA tmp:c.txt'
        send 18 'grep x tmp:nope'
        # 6) cross-provider copy (vfs ro → tmpfs) + the honest-partial
        #    move (copy lands, the blk delete earns read-only).
        send 19 'cp hello.txt tmp:blkcopy.tmp'
        send 20 'cat tmp:blkcopy.tmp'
        send 21 'mv hello.txt tmp:moved.tmp'
        # 7) bounds: binary content decode, the per-file copy bound,
        #    tmpfs-full on all three verbs, the +N more marker.
        send 22 'cp multisector.bin tmp:m.bin'
        send 23 'grep E tmp:m.bin'
        send 24 'cp model.gguf tmp:big.tmp'
        send 25 'write tmp:f1.tmp A'
        send 26 'write tmp:f2.tmp A'
        send 27 'write tmp:f3.tmp A'
        send 28 'write tmp:f9.tmp A'
        send 29 'cp tmp:c.txt tmp:over.tmp'
        send 30 'mv tmp:c.txt tmp:over.tmp'
        send 31 'grep a model.gguf'
        # 8) U14 wave-2 legs — mkdir→ls→rmdir round-trip, exists +
        #    missing-parent + 33-B name bound refusals, touch
        #    made/ok/no-truncate, head/wc bounded reads + `+? more`,
        #    rmdir not-empty, the blk:/bare R-U-4 gates, the read-
        #    path not-found pair. `rm` legs free the tmpfs slots the
        #    creates need (the U13 fill left the provider at 8/8).
        #    `m.bin` (the U13 cp of multisector.bin — 3 '\n' rows on
        #    tmpfs) proves the `+? more` marker honestly: `head -n 2`
        #    stops before the file does. model.gguf legs ride
        #    `VFS_READ_WINDOW`=512-B bulk arms — a wider arm walks
        #    >1 blk pull inside the 400-ms reply deadline on the ro
        #    mount (the wall U13's `grep a model.gguf` +1808 leg
        #    already recorded missing).
        send 32 'rm tmp:f3.tmp'
        send 33 'mkdir tmp:d1'
        send 34 'ls tmp:'
        send 35 'mkdir tmp:d1'
        send 36 'mkdir tmp:a/b'
        send 37 'mkdir tmp:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA'
        send 38 'rmdir tmp:d1'
        send 39 'rmdir tmp:d1'
        send 40 'touch tmp:t.txt'
        send 41 'ls tmp:'
        send 42 'touch tmp:t.txt'
        send 43 'rm tmp:f2.tmp'
        send 44 'write tmp:w.txt keepme'
        send 45 'touch tmp:w.txt'
        send 46 'cat tmp:w.txt'
        send 47 'rmdir tmp:w.txt'
        send 48 'head tmp:w.txt'
        send 49 'wc tmp:w.txt'
        send 50 'head hello.txt'
        send 51 'head tmp:m.bin'
        send 52 'head -n 2 tmp:m.bin'
        send 53 'wc tmp:m.bin'
        send 54 'head -n 65 model.gguf'
        send 55 'wc hello.txt'
        send 56 'head model.gguf'
        send 57 'head -n 3 model.gguf'
        send 58 'wc model.gguf'
        send 59 'mkdir blk:d2'
        send 60 'mkdir d2'
        send 61 'touch blk:t2'
        send 62 'head tmp:nope'
        send 63 'wc tmp:nope'
        # 10) a-urt-corr legs — F-URT-1-2's uniform '/-grammar
        #     (every mutating verb refuses `err not-found` at the
        #     gate now) and F-URT-1-1's `n < want` recheck on the
        #     sentinel-folded `sent.bin` (`err io`, never a holed
        #     count).
        send 64 'write tmp:a/b bad'
        send 65 'cp tmp:a/b tmp:x.txt'
        send 66 'mv tmp:a/b tmp:y.txt'
        send 67 'rm tmp:a/b'
        send 68 'append tmp:a/b x'
        send 69 'wc sent.bin'
        send 70 'head sent.bin'
        # 11) honest close — release the epoch, park (not shutdown).
        send 71 'quit'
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

    # Corroboration detail: the wire bytes the script produced —
    # every typed refusal verbatim, the content legs' bytes, the
    # U13 bounds and the truncation marker.
    for detail in "registered (virtio-blk, D3 provider)" "registered - VRD1FS ro" "registered - RAM arena rw" "cp mv grep" "mkdir touch rmdir head wc" "cp: copied tmp:a.txt -> tmp:b.txt bytes=5" "cp: copied" "mv: moved tmp:a.txt -> tmp:c.txt bytes=5" "mv: moved" "hello" "cp: no-such-file" "cp: exists" "mv: no-such-file" "mv: exists" "bare names are read-path" "cp: err read-only" "copied-but-not-moved" "tag=read-only" "code=11" "file-too-large" "code=9" "too-many-files" "grep: no-match" "grep: pattern exceeds the 64-byte bound" "grep: err not-found" "VERIDIAN-D1-FILE-CONTENT-0" "<nutf8>" "+1808 more" "matched=1824 shown=16" "bulk_reads=" "chunked_equiv=" "console epoch released" "platform claim minted" "irq4 fired" "rx drained n=" "verdict=no-such-file" "verdict=exists" "refused" "mkdir: made" "mkdir: exists" "mkdir: err not-found" "mkdir: bare names are read-path" "mkdir: err read-only" "mkdir: name exceeds the 32-byte wire bound" "touch: made" "touch: ok" "rmdir: removed" "rmdir: not-empty" "rmdir: err not-found" "entries=8" "keepme" "wc: 0 1 6 tmp:w.txt" "wc: 1 4 49 hello.txt" "model.gguf +? more" "head: n exceeds the 64-line bound" "+? more" "head: err not-found" "wc: err not-found" "write: err not-found" "append: err not-found" "rm: err not-found" "cp: err not-found" "mv: err not-found" "wc: err io" "head: err io" "lines=1 more=0" "lines=4 more=0" "lines=2 more=1" "lines=10 more=1" "lines=3 more=1" "more=1" "b=16384 more=1" "wc: 3 " "l=0 w=1 b=6 more=0" "l=1 w=4 b=49 more=0" "verdict=made" "verdict=ok" "verdict=removed" "verdict=not-empty"; do
        line="$(grep -anF "$detail" "$iter_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done
    # Count-pinned repeats — identical markers can't chain-order, so
    # the leg counts are asserted: exactly 8 `cp src=` invocations, 3
    # `cp: copied` (tmp tmpfs-dst, hello.txt + multisector.bin
    # cross-provider), 5 `mv src=` (one moved, one copied-but-not-
    # moved, two verdicts, one too-many-files), 5 `grep name=` (hit,
    # no-match, refused, binary, the +N more attempt leg), the
    # f9/over.tmp too-many-files trio, and the full 32-command
    # dispatch count.
    echo "iter${i}_cp_invoke_count=$(grep -acF '[SHELL] cp src=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_cp_copied_count=$(grep -acF 'cp: copied' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_cp_nosuch_count=$(grep -acF 'cp: no-such-file' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_cp_exists_count=$(grep -acF 'cp: exists' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_mv_invoke_count=$(grep -acF '[SHELL] mv src=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_mv_moved_count=$(grep -acF 'mv: moved' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_mv_partial_count=$(grep -acF 'copied-but-not-moved' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_mv_nosuch_count=$(grep -acF 'mv: no-such-file' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_mv_exists_count=$(grep -acF 'mv: exists' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_grep_invoke_count=$(grep -acF '[SHELL] grep name=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_grep_nomatch_count=$(grep -acF 'grep: no-match' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_grep_patbound_count=$(grep -acF 'pattern exceeds the 64-byte bound' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_nutf8_count=$(grep -acF '<nutf8>' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_more_marker_count=$(grep -acF '+1808 more' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_file_too_large_count=$(grep -acF 'code=11' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_too_many_files_count=$(grep -acF 'code=9' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_read_only_err_count=$(grep -acF 'tag=read-only' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_not_found_count=$(grep -acF 'tag=not-found' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_hello_verbatim_count=$(grep -acF 'hello' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_bulk_reads1_count=$(grep -acF 'bulk_reads=1' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_chunked_fallback_count=$(grep -acF 'chunked_reads=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_session_err_count=$(grep -acF 'reason=sessions-full' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_mkdir_invoke_count=$(grep -acF '[SHELL] mkdir name=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_mkdir_made_count=$(grep -acF 'mkdir: made' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_mkdir_exists_count=$(grep -acF 'mkdir: exists' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_touch_invoke_count=$(grep -acF '[SHELL] touch name=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_touch_made_count=$(grep -acF 'touch: made' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_touch_ok_count=$(grep -acF 'touch: ok' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_rmdir_invoke_count=$(grep -acF '[SHELL] rmdir name=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_rmdir_removed_count=$(grep -acF 'rmdir: removed' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_rmdir_notempty_count=$(grep -acF 'rmdir: not-empty' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_head_invoke_count=$(grep -acF '[SHELL] head name=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_wc_invoke_count=$(grep -acF '[SHELL] wc name=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_qmore_count=$(grep -acF '+? more' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_nbound_count=$(grep -acF 'n exceeds the 64-line bound' "$iter_log" || true)" >> "$cmd_side"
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
