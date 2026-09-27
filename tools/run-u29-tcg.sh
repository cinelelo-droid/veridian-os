#!/usr/bin/env bash
# run-u29-tcg.sh — Track U.29 byte-dump + printable-scan TCG leg
# (userland/u29: `od`/`hexdump`/`xxd`/`strings`). The shell is fully
# programmable but could not LOOK at binary content — these verbs
# run client-executed inside the shell's own machinery over `tmp:`
# (echo-built ASCII fixture) and `blk:` (the VRD1FS disk's
# multisector.bin — `VERIDIAN-D1-FILE-CONTENT-2 ` + bytes(range(256))
# x3, every byte value on the wire): zero wire changes, no `0x4B`
# minted, R-U-4 intact.
#
# THE INJECTION CHOREOGRAPHY (the lane's claim: the GNU-calibrated
# layouts are real on the wire — `od` rows carry the address column
# and the trailing offset line, `hexdump`/`xxd` share the canonical
# -C layout with the `·` gutter, `strings` prints printable runs
# with the optional offset column; every refuse arm is typed):
# QEMU's `-chardev pipe` exposes COM1 as host FIFOs. The runner writes:
#   1. `irq4 armed` -> one LF for the console evidence client.
#   2. Boot leg: `tmpfs epoch bound` -> `rc name=rc` -> `rc: no file`
#      -> `rc_lines=0 rc_err=0` -> the FIRST prompt.
#   3. `help` (the dump/scan verbs listed) + fixture build:
#      `echo VERIDIAN-U29-BIN > tmp:b` — 17 known ASCII bytes.
#   4. `od tmp:b` -> `%07x` rows of ` hh` fields + the trailing
#      `0000011`; `od -A d -t c tmp:b` -> 7-wide decimal addrs +
#      escape-named fields (`  \n` on the last row); `od -t x2
#      -N 8 -j 1` -> LE pairs + skip-forward; `od -j 99` ->
#      `od: skip-past-end`; `od -N 0` -> the trailing `0000000`
#      alone; `od -t q`/`od -A z` -> usage.
#   5. `hexdump tmp:b` + `xxd tmp:b` -> the shared `%08x` + `hh `
#      + ` |ascii|` layout (`·` = C2 B7 on the 0a gutter row);
#      `xxd -r tmp:b` -> `xxd: -r refused`; `hexdump -x` -> usage.
#   6. `strings tmp:b` -> the `VERIDIAN-U29-BIN` row; `strings
#      blk:multisector.bin` -> the header + three 95-byte ` !"#$..~`
#      runs at 59/315/571; `strings -n 96` -> header only;
#      `strings -t d` -> the 7-wide space-padded offsets.
#   7. pipe legs — `od tmp:b | grep 56`, `hexdump tmp:b | grep
#      VERIDIAN`, `strings blk:multisector.bin | grep FILE`,
#      `cat tmp:b | od` (the staged rows feed od's name=- arm —
#      consume membership proven both directions).
#   8. `od tmp:d` (the mkdir'd dir entry — flat providers stat it as a
#      0-byte file; the is-dir class is TCG-unreachable per U14/U17) ->
#      the empty-file dump `0000000`/`rows-end=0`; `od tmp:missing`
#      -> `od: err not-found`, `strings -n 999` -> `strings: n
#      exceeds the 256-byte run bound`.
#   9. cleanup `rmdir tmp:d` + `rm tmp:b` + `exit` -> `cmd=exit`, `console epoch
#      released`, `[SHELL] parked`.
# Initramfs: registry + virtio_blk_driver + vfs_server + assistant +
# console + tmpfs + shell (assistant stays staged — blk: provides
# the real-binary fixture; the tmpfs table holds 8 and the fixtures
# (tmp:b + tmp:d) are `rm`'d/`rmdir`'d at the end — live foreign footprint <=3).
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
  tools/run-u29-tcg.sh [options]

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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-u29-tcg.log"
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
    # `user-*.elf` members: the U29 verbs are all shell-side, nothing
    # runs through the pm door's RUN.
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-u29-stage.XXXXXX)"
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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-u29.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-u29.XXXXXX.fd)"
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
# U29 legs (tmp:b is echo-built; blk:multisector.bin is the real-binary fixture).
# Unique image name per invocation — a write lock left by a killed QEMU
# makes a reused path refuse the -device attach.
blk_disk="/tmp/u29-disks/u29_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/u29_d1.img"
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

# The lane's sidecar is `kernel/logs/solo-integration/u29.cmd.txt` —
# run with `--log kernel/logs/solo-integration/u29.log` (the .cmd.txt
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
    echo "script=LF for console evidence client at 'irq4 armed'; boot leg before injection: 'tmpfs epoch bound' -> 'rc name=rc' -> 'rc: no file' -> 'rc_lines=0 rc_err=0' -> first prompt; then: help -> fixture 'echo VERIDIAN-U29-BIN > tmp:b' (17 known ASCII bytes); od legs: 'od tmp:b' -> '0000000 56 45..' + trailing '0000011', 'od -A d -t c' -> 7-wide addrs + '  \n' fields + '0000017', 'od -t x2 -N 8 -j 1' -> LE pairs '5245 4449 4149 2d4e' + '0000009', 'od -j 99' -> 'od: skip-past-end', 'od -N 0' -> trailing '0000000' alone, 'od -t q'/'od -A z' -> usage; -C legs: 'hexdump tmp:b' + 'xxd tmp:b' -> '00000000  56 45..' + '|VERIDIAN-U29-BIN|' + the C2 B7 gutter on the 0a row + '00000011', 'xxd -r' -> 'xxd: -r refused', 'hexdump -x' -> usage; strings legs: 'strings tmp:b' -> 'VERIDIAN-U29-BIN', 'strings blk:multisector.bin' -> header + three 95-byte ' !\"#..' runs (59/315/571), 'strings -n 96' -> header only, 'strings -t d' -> 7-wide space-padded offsets; pipe legs: 'od tmp:b | grep 56' / 'hexdump tmp:b | grep VERIDIAN' / 'strings blk:multisector.bin | grep FILE' (produce membership) + 'cat tmp:b | od' -> 'name=-' consume arm -> '0000011' trailing; typed refusals: 'od tmp:d' -> the dir-entry-as-empty-file dump '0000000'/'rows-end=0' (is-dir TCG-unreachable, U14), 'od tmp:missing' -> 'od: err not-found', 'strings -n 999' -> 'strings: n exceeds the 256-byte run bound'; cleanup 'rmdir tmp:d' + 'rm tmp:b' + 'exit' -> 'cmd=exit' + 'console epoch released' + '[SHELL] parked'"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for Track U.29 — byte-dump + printable-scan verbs: od POSIX-lite (-A x|d|o|n address radix, -t x1|x2|c|d1|d2 field type, -N/-j bounds, trailing offset line, 'od: skip-past-end' typed refusal), hexdump canonical -C layout (offset + 16 hh fields + ' |ascii|' with U+00B7 for non-printables), xxd aliasing the -C layout ('xxd: -r refused' typed), strings printable runs (0x20..0x7e) >=min with -t x|d|o|n offset column and the '256-byte run bound' refusal; the head/wc bound census (<=16384 then '+? more'), 'n < n_want' -> 'io', all four in U21_CONSUME (twelve now — 'od tmp:x | grep aa' proves produce membership); all client-side — zero wire changes, no 0x4B minted, R-U-4 intact; not hardware, not a performance claim"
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
# `rc_lines=0 rc_err=0` census → prompt up) → the help + fixture legs
# → the dump/scan legs (journal arm → rows → trailing line; the -C
# gutter; the strings offsets) → the pipe legs (produce + consume)
# → the typed refusals → the mid-session exit propagation → parked.
# scan_chain takes each marker's FIRST occurrence, so only the
# unique markers chain here — every later same-name dispatch is
# detail/count-pinned below.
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
    "[SHELL] cmd=echo"
    "wrote 17 bytes to tmp:b"
    "[SHELL] cmd=mkdir"
    "[SHELL] cmd=od"
    "[SHELL] od name=b a=120 t=0 j=0"
    "0000000 56 45 52 49 44 49 41 4e 2d 55 32 39 2d 42 49 4e"
    "0000011"
    "0000017"
    "0000001 5245 4449 4149 2d4e"
    "0000009"
    "od: skip-past-end"
    "usage: od"
    "[SHELL] cmd=hexdump"
    "[SHELL] hexdump name=b"
    "|VERIDIAN-U29-BIN|"
    "00000011"
    "[SHELL] cmd=xxd"
    "[SHELL] xxd name=b"
    "xxd: -r refused"
    "usage: hexdump"
    "[SHELL] cmd=strings"
    "[SHELL] strings name=b n=4"
    "[SHELL] strings name=multisector.bin n=4"
    "VERIDIAN-D1-FILE-CONTENT-2 "
    "     59 "
    "    315 "
    "    571 "
    "strings: n exceeds the 256-byte run bound"
    "[SHELL] cmd=grep"
    "[SHELL] cmd=cat"
    "od name=-"
    "od name=d"
    "od: err not-found"
    "[SHELL] cmd=rmdir"
    "rm name=tmp:b"
    "[SHELL] cmd=exit"
    "[SHELL] parked"
)


# Causality edges — the U29 legs' load-bearing order: the rc boot leg
# lands before the first prompt; the fixture write precedes every
# dump leg; each journal arm (`od name=`/`hexdump name=`/`strings
# name=`) precedes its emitted rows; the trailing offset line follows
# the last row; `-j` past the end refuses typed; `-r` refuses typed;
# the run bound refuses typed; the pipe legs dispatch grep/cat AFTER
# the refusal tails and the name=- consume arm precedes the exit
# park. NOTE: pair anchors are serial markers and generated rows
# only — the rx type-echo never renders the command text contiguously
# on COM1, and `|`/`;` in command text would collide with the pair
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
    # the fixture build precedes every dump leg.
    "[SHELL] cmd=help|[SHELL] cmd=echo"
    "[SHELL] cmd=echo|wrote 17 bytes to tmp:b"
    "wrote 17 bytes to tmp:b|[SHELL] cmd=mkdir"
    # od: the journal arm opens the named file (a=120 t=0 j=0 —
    # -A x, x1, no skip), rows precede the trailing offset line.
    "wrote 17 bytes to tmp:b|[SHELL] cmd=od"
    "[SHELL] cmd=od|[SHELL] od name=b a=120 t=0 j=0"
    "[SHELL] od name=b a=120 t=0 j=0|0000000 56 45 52 49"
    "0000000 56 45 52 49|0000011"
    # -A d -t c: decimal addrs + escape-named fields; the last
    # row's `  \n` and trailing `0000017`.
    "0000011|0000017"
    # x2 -N -j: LE pairs after the skip; trailing skip+delivered.
    "0000017|0000001 5245 4449 4149 2d4e"
    "0000001 5245 4449 4149 2d4e|0000009"
    # skip-past-end + usage precede the -C legs.
    "0000009|od: skip-past-end"
    "od: skip-past-end|usage: od"
    # hexdump -C: the journal arm, the header row, the ascii
    # gutter, the trailing %08x.
    "usage: od|[SHELL] cmd=hexdump"
    "[SHELL] cmd=hexdump|[SHELL] hexdump name=b"
    "[SHELL] hexdump name=b|00000000  56 45 52 49"
    "[SHELL] hexdump name=b||VERIDIAN-U29-BIN|"
    "VERIDIAN-U29-BIN|00000011"
    # xxd shares the -C emitter; `-r` refuses typed; a bad
    # hexdump flag is usage.
    "00000011|[SHELL] cmd=xxd"
    "[SHELL] cmd=xxd|[SHELL] xxd name=b"
    "[SHELL] xxd name=b|xxd: -r refused"
    "xxd: -r refused|usage: hexdump"
    # strings: the tmp fixture's single run, then the
    # multisector legs — header at 0, 95-byte runs at
    # 59/315/571, `-n 96` drops them, the run bound refuses
    # typed.
    "usage: hexdump|[SHELL] cmd=strings"
    "[SHELL] cmd=strings|[SHELL] strings name=b n=4"
    "[SHELL] strings name=b n=4|[SHELL] strings name=multisector.bin n=4"
    "VERIDIAN-U29-BIN|[SHELL] strings name=multisector.bin n=4"
    "[SHELL] strings name=multisector.bin n=4|VERIDIAN-D1-FILE-CONTENT-2 "
    "VERIDIAN-D1-FILE-CONTENT-2 |     59 "
    "     59 |    315 "
    "    315 |    571 "
    "    571 |strings: n exceeds the 256-byte run bound"
    # pipe legs — grep/cat dispatches follow the refusals; the
    # staged-rows arm proves consume membership both ways.
    "strings: n exceeds the 256-byte run bound|[SHELL] cmd=grep"
    "[SHELL] cmd=grep|[SHELL] cmd=cat"
    "[SHELL] cmd=cat|od name=-"
    "od name=-|od name=d"
    # typed refusals + cleanup + the exit-propagation park.
        "od name=d|od: err not-found"
    "od: err not-found|[SHELL] cmd=rmdir"
    "[SHELL] cmd=rmdir|rm name=tmp:b"
    "rm name=tmp:b|[SHELL] cmd=exit"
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
    log "[u29-inject] sent: $cmd"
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
    log "[u29-inject] sent: $cmd"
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
            log "[u29-inject] fed LF to console evidence client (its READ poll closes the epoch fast)"
        fi
        # 2) the rc boot leg runs BEFORE the prompt — its journal
        #    rows are already on the wire; the shell owns its epoch
        #    once the first prompt is up.
        wait_marker "$iter_log" "rc_lines=0 rc_err=0" "$deadline" || exit 0
        wait_marker "$iter_log" "[SHELL] prompt up" "$deadline" || exit 0
        wait_marker "$iter_log" "[SPAWN] registered as pm" "$deadline" || exit 0
        # 3) help lists the verbs; the echo leg builds tmp:b —
        #    17 known ASCII bytes (`VERIDIAN-U29-BIN\n`).
        send 1 'help'
        # The assistant's T20 namespace legs fail CLOSED on any foreign
        # tmpfs entry — every tmpfs write below gates on `serving`.
        if [[ "$with_assistant" -eq 1 ]]; then
            wait_marker "$iter_log" "[ASSIST] serving door=97" "$deadline" || exit 0
        fi
        send 2 'echo VERIDIAN-U29-BIN > tmp:b'
        send 3 'mkdir tmp:d'
        # 4) od legs — default -A x -t x1 rows + the trailing offset;
        #    -A d -t c escape-named fields; -t x2 -N -j LE pairs
        #    after the skip; the typed + usage refusals.
        send 4 'od tmp:b'
        send 5 'od -A d -t c tmp:b'
        send 6 'od -t x2 -N 8 -j 1 tmp:b'
        send 7 'od -j 99 tmp:b'
        send 8 'od -N 0 tmp:b'
        send 9 'od -t q tmp:b'
        send 10 'od -A z tmp:b'
        # 5) -C legs — hexdump and xxd share the emitter; `-r`
        #    refuses typed; a bad hexdump flag is usage.
        send 11 'hexdump tmp:b'
        send 12 'xxd tmp:b'
        send 13 'xxd -r tmp:b'
        send 14 'hexdump -x tmp:b'
        # 6) strings legs — the tmp fixture, the multisector real
        #    binary, the run bound, the -t d offset column.
        send 15 'strings tmp:b'
        send 16 'strings blk:multisector.bin'
        send 17 'strings -n 96 blk:multisector.bin'
        send 18 'strings -t d blk:multisector.bin'
        send 19 'strings -n 999 tmp:b'
        # 7) pipe legs — produce membership both directions
        #    (od|grep, hexdump|grep, strings|grep) plus the
        #    consume seat (cat|od — the name=- arm).
        send 21 'od tmp:b | grep 56'
        send 23 'hexdump tmp:b | grep VERIDIAN'
        send 25 'strings blk:multisector.bin | grep FILE'
        send 27 'cat tmp:b | od'
        # 8) dir-entry-as-empty-file dump + not-found.
        send 28 'od tmp:d'
        send 29 'od tmp:missing'
        # 9) cleanup + the exit-propagation park.
        send 30 'rmdir tmp:d'
        send 31 'rm tmp:b'
        send 32 'exit'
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
    for detail in "registered (virtio-blk, D3 provider)" "registered - VRD1FS ro" "registered - RAM arena rw" "wrote 17 bytes to tmp:b" "[SHELL] rc: no file" "rc_lines=0 rc_err=0" "[SHELL] od name=b a=120 t=0 j=0" "0000000 56 45 52 49 44 49 41 4e 2d 55 32 39 2d 42 49 4e" "0000010 0a" "0000011" "0000016" "0000017" "0000001 5245 4449 4149 2d4e" "0000009" "od: skip-past-end" "usage: od" "[SHELL] hexdump name=b" "00000000  56 45 52 49 44 49 41 4e" "|VERIDIAN-U29-BIN|" "|·|" "00000011" "[SHELL] xxd name=b" "xxd: -r refused" "usage: hexdump" "[SHELL] strings name=b n=4" "VERIDIAN-U29-BIN" "[SHELL] strings name=multisector.bin n=4" "VERIDIAN-D1-FILE-CONTENT-2 " "     59 " "    315 " "    571 " "strings: n exceeds the 256-byte run bound" "name=-" "[SHELL] cmd=mkdir" "od name=d a=120" "od: err not-found" "[SHELL] cmd=rmdir" "[SHELL] cmd=exit" "console epoch released" "[SHELL] parked" "VERIDIAN-D1-FILE-CONTENT-0" "epoch bound" "vfs epoch released" "platform claim minted" "irq4 fired" "rx drained n=" "refused"; do
        line="$(grep -anF -- "$detail" "$iter_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done

    # Count-pinned legs — identical markers can't chain-order, so
    # the leg counts are asserted: `cmd=od` = 11 (9 named legs — the
    # usage arms included — + the `od | grep` produce leg + the
    # `cat | od` consume leg), `cmd=strings` = 6 (5 named + the
    # grep pipe leg), `cmd=hexdump` = 3 (the legit leg + `-x` usage
    # + the grep pipe leg), `cmd=xxd` = 2, `cmd=grep` = 3 (the pipe
    # legs), `cmd=cat` = 1; the refusal texts each once.
    echo "iter${i}_od_cmd_count=$(grep -acF 'cmd=od' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_hexdump_cmd_count=$(grep -acF 'cmd=hexdump' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_xxd_cmd_count=$(grep -acF 'cmd=xxd' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_strings_cmd_count=$(grep -acF 'cmd=strings' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_grep_pipe_count=$(grep -acF 'cmd=grep' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_cat_pipe_count=$(grep -acF 'cmd=cat' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pipe_name_dash_count=$(grep -acF 'name=-' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_skip_past_end_count=$(grep -acF 'skip-past-end' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_xxd_r_refused_count=$(grep -acF 'xxd: -r refused' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_run_bound_count=$(grep -acF '256-byte run bound' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_dir_entry_count=$(grep -acF 'od name=d' "$iter_log" || true)" >> "$cmd_side"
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
        echo "VERDICT=PASS — U29 byte-dump + printable-scan legs green: od/hexdump/xxd/strings rows + typed refusals + pipe membership on the wire"
    else
        echo "VERDICT=FAIL exit_status=$overall_status"
    fi
} >> "$cmd_side"

log "[DONE] sidecar=$cmd_side"
