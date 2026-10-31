#!/usr/bin/env bash
# ext-time-e2e — the guest advancing-time e2e leg.
#
# Mission (work order verbatim): a helper in the initramfs reads the
# guest clock twice -> second > first at sane magnitude, proving the
# TSC-deadline tick + timekeeping syscalls + vDSO fallback path -- or
# the run records the verbatim bound where the guest parked.
#
# Vehicle, adapted from tools/run-w3-linux-guest-r2.sh's
# --linux-guest-carrier shape (same staging triple
# {vmm_smoke.elf, bzImage, initramfs.cpio}, same sidecar grammar):
#
#   - the payload pair is the committed Alpine world
#     (kernel/payloads/linux/{bzImage,initramfs.cpio}, BOOT-SPEC §1) --
#     the only payload world with a reached-userspace run on record
#     (w15-init-runs); `--cpio-mode stock` runs a different pair as-is
#     (e.g. the tools/linux-guest buildroot cpio whose /init hook
#     carries the probe via post-build.sh staging);
#   - `--cpio-mode helper-init` (default) recomposes the cpio: the
#     `init` member is replaced by the lane helper
#     (tools/linux-guest/src/time-probe.c, static ELF) and every other
#     member (dev/console 5:1, dev/null 1:3, dev/ttyS0 4:64) is copied
#     verbatim -- the w15-initramfs-console geometry, never re-authored.
#     The committed kernel/payloads/linux/initramfs.cpio is NEVER
#     touched: the recomposed artifact lands in the run root and is
#     committed verbatim under kernel/logs/ext-time-e2e/ as run
#     evidence (sha-paired in the sidecar).
#
# The probe verdict rides CLOCK_MONOTONIC through BOTH delivery paths
# (libc/vDSO and the raw clock_gettime(2) syscall).
#
# Environment precondition (fail-closed probe): /dev/kvm usable and
# vmx|svm in cpuinfo -- this lane runs nested (VMX on Intel, SVM on
# AMD); the vendor is recorded verbatim in every sidecar. QEMU -cpu
# passes the host through, the vmm_smoke leg models the guest CPUID.
#
# Exit: 0 on probe verdict observed; 1 on marker miss / build failure;
# 2 usage; 3 env precondition.
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

build_mode="release"
memory_mib=768
smp=1
timeout_s=600
repeat_n=1
carrier_cpu="host"
cpio_mode="helper-init"
cpio_src="kernel/payloads/linux/initramfs.cpio"
bz_src="kernel/payloads/linux/bzImage"
log_path=""
esp_dir=""
run_root="${RUN_ROOT:-}"
skip_build=0

usage() {
    cat <<'USAGE'
Usage:
  tools/run-ext-time-e2e.sh [options]

Options:
  --cpio-mode helper-init|stock  helper as /init (recomposed cpio) or
                                 the cpio's own /init (recipe-staged
                                 probe hook) (default: helper-init)
  --cpio PATH          source initramfs.cpio (default:
                       kernel/payloads/linux/initramfs.cpio)
  --bz PATH            source bzImage (default:
                       kernel/payloads/linux/bzImage)
  --cpu CPU            QEMU -cpu value (default: host; recorded
                       verbatim in the sidecar)
  --smp N              QEMU -smp N (default: 1)
  --memory MiB         QEMU RAM (default: 768)
  --repeat N           boot iterations (default: 1)
  --timeout SECONDS    external timeout per iteration (default: 600)
  --log PATH           serial log base path (required unless RUN_ROOT)
  --esp DIR            ESP directory (required unless RUN_ROOT)
  --run-root DIR       artifact root; log/esp/ovmf default under it
  --skip-build         reuse already-built ESP contents
  --debug              debug build (default: release)
USAGE
}

log() { printf '%s\n' "$*"; }
die() { printf '[ERROR] %s\n' "$*" >&2; exit 1; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        --cpio-mode) cpio_mode="${2:?missing mode}"; shift 2 ;;
        --cpio) cpio_src="${2:?missing path}"; shift 2 ;;
        --bz) bz_src="${2:?missing path}"; shift 2 ;;
        --cpu) carrier_cpu="${2:?}"; shift 2 ;;
        --smp) smp="${2:?}"; shift 2 ;;
        --memory) memory_mib="${2:?}"; shift 2 ;;
        --repeat) repeat_n="${2:?}"; shift 2 ;;
        --timeout) timeout_s="${2:?}"; shift 2 ;;
        --log) log_path="${2:?}"; shift 2 ;;
        --esp) esp_dir="${2:?}"; shift 2 ;;
        --run-root) run_root="${2:?}"; shift 2 ;;
        --skip-build) skip_build=1; shift ;;
        --debug) build_mode="debug"; shift ;;
        -h|--help) usage; exit 0 ;;
        *) die "unknown argument: $1" ;;
    esac
done

case "$cpio_mode" in helper-init|stock) ;; *) die "--cpio-mode must be helper-init or stock" ;; esac
[[ "$repeat_n" =~ ^[0-9]+$ ]] && [[ "$repeat_n" -ge 1 ]] || die "--repeat must be a positive integer"

for c in cargo rustc qemu-system-x86_64 timeout tar python3 uname lscpu uptime sha256sum; do
    command -v "$c" >/dev/null || die "$c not found"
done

# ── env precondition: nested KVM with the vendor recorded ─────────────
[[ -e /dev/kvm ]] || die "HostKvmUnavailable: /dev/kvm not found"
test -r /dev/kvm -a -w /dev/kvm || die "HostKvmUnavailable: /dev/kvm not accessible"
kvm_vendor="$(grep -Ewo 'svm|vmx' /proc/cpuinfo | sort -u | tr '\n' ' ' | sed 's/ *$//')"
[[ -n "$kvm_vendor" ]] || {
    echo '[ERROR] HostKvmUnavailable: cpuinfo carries neither vmx nor svm' >&2
    exit 3
}
case "$kvm_vendor" in
    *svm*) kvm_vendor_primary="svm" ;;
    *) kvm_vendor_primary="vmx" ;;
esac
if [[ "$kvm_vendor_primary" == "svm" ]]; then
    backend="nested-SVM-KVM-AMD"
    nested_param_file="/sys/module/kvm_amd/parameters/nested"
else
    backend="nested-VMX-KVM-Intel"
    nested_param_file="/sys/module/kvm_intel/parameters/nested"
fi
nested_param="absent"
if [[ -r "$nested_param_file" ]]; then
    nested_param="$(cat "$nested_param_file")"
    case "$nested_param" in
        1|Y|y) ;;
        *) log "[KVM][WARN] nested=$nested_param — the L1 guest will not see $kvm_vendor_primary; VM legs degrade" ;;
    esac
fi
log "[KVM] vendor=$kvm_vendor_primary ($kvm_vendor) nested=$nested_param backend=$backend cpu=$carrier_cpu smp=$smp mem=${memory_mib}M mode=linux-guest-carrier cpio_mode=$cpio_mode"

if [[ -n "$run_root" ]]; then
    mkdir -p "$run_root"/{logs,esp,ovmf}
    [[ -n "$esp_dir" ]] || esp_dir="$run_root/esp"
    [[ -n "$log_path" ]] || log_path="$run_root/logs/ext-time-e2e.log"
    : "${CARGO_TARGET_DIR:=$run_root/target}"
    export CARGO_TARGET_DIR
fi
[[ -n "$log_path" ]] || die "--log or --run-root required"
[[ -n "$esp_dir" ]] || die "--esp or --run-root required"
mkdir -p "$(dirname "$log_path")" "$esp_dir"

release_args=()
[[ "$build_mode" == "release" ]] && release_args+=(--release)

# ── the lane helper: static, host cc (uClibc/glibc alike) ─────────────
helper_bin="${run_root:-target}/time-probe"
mkdir -p "$(dirname "$helper_bin")"
cc_bin="${CC:-cc}"
command -v "$cc_bin" >/dev/null || die "$cc_bin not found"
# Freestanding by necessity (the lane doc names it): no libc, no CRT,
# no stack-clash probe — the helper reads the clock through the vDSO
# entry and raw syscalls alone, so the guest's first user-stack demand
# fault is not on the exec-time stack walk (w15-init-runs #DF class).
"$cc_bin" -static -nostdlib -fno-builtin -fno-stack-clash-protection -no-pie -O2 -Wall \
    -o "$helper_bin" tools/linux-guest/src/time-probe.c
log "[HELPER] $helper_bin <- tools/linux-guest/src/time-probe.c (static freestanding, $($cc_bin --version | head -n1))"

# ── payload staging: the pair, then the helper-init recompose ─────────
# The pair stages under the run root (never target/linux-guest -- that
# path is the buildroot recipe's own output dir and a concurrent or
# later recipe build must not be clobbered by carrier staging).
guest_dir="${run_root:-target}/guest-pair"
mkdir -p "$guest_dir"
cp "$bz_src" "$guest_dir/bzImage"
cp "$cpio_src" "$guest_dir/initramfs.cpio.orig"
cp "$cpio_src" "$guest_dir/initramfs.cpio"
cpio_record="$guest_dir/initramfs.cpio.orig"

if [[ "$cpio_mode" == "helper-init" ]]; then
    python3 - "$cpio_record" "$helper_bin" "$guest_dir/initramfs.cpio" <<'PY'
# Recompose a newc cpio: `init` replaced by the helper ELF bytes,
# every other member copied verbatim (headers + names + data), so the
# dev-node geometry w15-initramfs-console pinned survives byte-for-byte.
import sys

src_path, helper_path, dst_path = sys.argv[1], sys.argv[2], sys.argv[3]
data = open(src_path, "rb").read()
helper = open(helper_path, "rb").read()
if not data.startswith(b"070701"):
    raise SystemExit("source cpio is not newc")
if helper[:4] != b"\x7fELF":
    raise SystemExit("helper is not an ELF")

def hdr(namesize, filesize, mode, name):
    h = bytearray(b"070701")
    for value in (0, mode, 0, 0, 1, 0, filesize, 0, 0, 0, 0, namesize, 0):
        h += b"%08X" % value
    h += name.encode() + b"\x00"
    h += b"\x00" * (-(110 + namesize) % 4)
    return bytes(h)

out = bytearray()
off = 0
seen_init = 0
roster = []
while off < len(data):
    if data[off:off + 6] != b"070701":
        raise SystemExit(f"member at {off} lacks 070701 magic")
    namesize = int(data[off + 94:off + 102], 16)
    filesize = int(data[off + 54:off + 62], 16)
    mode = int(data[off + 14:off + 22], 16)
    hstart = off
    off = off + 110 + namesize
    off = (off + 3) & ~3
    body = data[off:off + filesize]
    off += filesize
    off = (off + 3) & ~3
    name = data[hstart + 110:hstart + 110 + namesize - 1].decode()
    roster.append((mode, filesize, name))
    if name == "TRAILER!!!":
        out += data[hstart:off]
        break
    if name == "init":
        seen_init = 1
        out += hdr(namesize, len(helper), mode, name)
        out += helper
        out += b"\x00" * (-len(helper) % 4)
    else:
        out += data[hstart:off]

if not seen_init:
    raise SystemExit("source cpio carries no init member")
open(dst_path, "wb").write(out)
for mode, size, name in roster:
    if name != "init":
        print(f"[RECOMP] keep mode={mode:06o} size={size:8d} {name}")
print(f"[RECOMP] init -> helper size={len(helper)}")
print(f"[RECOMP] dst={dst_path} bytes={len(out)}")
PY
    cpio_record="$guest_dir/initramfs.cpio"
    log "[RECOMP] $guest_dir/initramfs.cpio (init <- helper; members verbatim)"
else
    log "[RECOMP] stock mode: $cpio_record carried verbatim (probe rides the recipe's own /init hook)"
fi

initramfs_sha="$(sha256sum "$cpio_record" | awk '{print $1}')"
bz_sha="$(sha256sum "$guest_dir/bzImage" | awk '{print $1}')"
log "[PAYLOAD] bzImage sha256=$bz_sha initramfs sha256=$initramfs_sha (mode=$cpio_mode)"

# ── build + stage (the w3 carrier builder shape) ──────────────────────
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

kernel_features="r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor"
if [[ "$skip_build" -eq 0 ]]; then
    cargo_target="${CARGO_TARGET_DIR:-$project_root/target}"
    log "[BUILD] CARGO_TARGET_DIR=$cargo_target mode=$build_mode features=$kernel_features"

    cargo build -p veridian-bootloader --target x86_64-unknown-uefi "${release_args[@]}"

    kernel_args=(build -p veridian-kernel --target x86_64-unknown-none --features "$kernel_features")
    kernel_args+=("${release_args[@]}")
    cargo "${kernel_args[@]}"

    log "[BUILD] Building init + vmm_smoke (${build_mode})"
    with_rustflags "-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build -p init --target x86_64-unknown-none "${release_args[@]}"
    with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build -p vmm_smoke --target x86_64-unknown-none "${release_args[@]}"

    target_dir="$cargo_target/x86_64-unknown-none/${build_mode}"
    uefi_dir="$cargo_target/x86_64-unknown-uefi/${build_mode}"
    cp "${target_dir}/vmm_smoke" target/vmm_smoke.elf
    cp "$guest_dir/bzImage" target/bzImage
    cp "$guest_dir/initramfs.cpio" target/initramfs.cpio
    (cd target && tar --format=ustar -cf initramfs.tar vmm_smoke.elf bzImage initramfs.cpio)

    sysroot="$(rustc --print sysroot)"
    objcopy="$(find "$sysroot/lib/rustlib" -type f -name 'llvm-objcopy*' | head -n 1)"
    [[ -n "$objcopy" ]] || die "llvm-objcopy not found; run: rustup component add llvm-tools-preview"
    "$objcopy" -O binary "${target_dir}/veridian-kernel" "${target_dir}/veridian-kernel.bin"

    mkdir -p "$esp_dir/EFI/BOOT" "$esp_dir/EFI/veridian"
    cp "${uefi_dir}/veridian-bootloader.efi" "$esp_dir/EFI/BOOT/BOOTX64.EFI"
    cp "${target_dir}/veridian-kernel.bin" "$esp_dir/EFI/veridian/kernel.bin"
    cp "${target_dir}/init" "$esp_dir/EFI/veridian/init.elf"
    cp target/initramfs.tar "$esp_dir/EFI/veridian/initramfs.tar"

    log "[IMAGE] Staged ESP at $esp_dir:"
    find "$esp_dir" -type f -printf '        %P (%s bytes)\n' | sort
else
    [[ -f "$esp_dir/EFI/veridian/kernel.bin" ]] || die "skip-build but missing $esp_dir/EFI/veridian/kernel.bin"
fi

# ── OVMF: fresh VARS per rep (W1: stale VARS falls to the UEFI shell) ─
ovmf_args=()
find_ovmf_args() {
    local ovmf_vars_runtime
    if [[ -n "$run_root" ]]; then
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-ext-time-e2e.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-ext-time-e2e.XXXXXX.fd)"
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
    for candidate in /usr/share/ovmf/OVMF.fd /usr/share/qemu/OVMF.fd "$project_root/target/ovmf/OVMF.fd"; do
        [[ -r "$candidate" ]] && ovmf_args=(-bios "$candidate") && return
    done
    die "OVMF firmware not found; install ovmf"
}
find_ovmf_args

qemu_args=(
    -accel kvm
    -cpu "$carrier_cpu"
    -m "${memory_mib}M"
    -smp "$smp"
    -serial stdio
    -no-reboot
    -no-shutdown
    -drive "format=raw,file=fat:rw:$esp_dir"
)
qemu_args+=("${ovmf_args[@]}")
qemu_args+=(-display none)

full_cmd="qemu-system-x86_64 ${qemu_args[*]}"
log "[QEMU] Command: $full_cmd"
log "[QEMU] log=$log_path timeout=${timeout_s}s smp=$smp cpu=$carrier_cpu repeat=$repeat_n"

# ── the run: stream serial verbatim, stop at the probe verdict ────────
run_one() {
    local iter_log="$1"
    shift
    local saw_marker=0
    # The leg's own terminal marker (w3 convention): the probe verdict
    # is an in-log grep, and letting the leg run to its teardown keeps
    # the census tail (park bound, w15 done:) in the same verbatim log.
    local marker="[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"
    local budget="$timeout_s"
    local deadline=$((SECONDS + budget))

    : > "$iter_log"
    set +e
    coproc QEMU_EXT { qemu-system-x86_64 "$@" 2>&1; }
    local qemu_pid=$QEMU_EXT_PID
    while true; do
        local line=""
        if IFS= read -r -t 1 line <&"${QEMU_EXT[0]}"; then
            printf '%s\n' "$line" >> "$iter_log"
            if [[ "$line" == *"$marker"* ]]; then
                saw_marker=1
                sleep 1
                kill "$qemu_pid" 2>/dev/null
                break
            fi
        else
            if ! kill -0 "$qemu_pid" 2>/dev/null; then
                break
            fi
            if [[ "$SECONDS" -ge "$deadline" ]]; then
                kill "$qemu_pid" 2>/dev/null
                break
            fi
        fi
    done
    wait "$qemu_pid" 2>/dev/null
    set -e
    if grep -q "\[TIME-PROBE\] done" "$iter_log"; then
        return 0
    fi
    return 1
}

overall_status=0
marker_misses=0
for ((i = 1; i <= repeat_n; i++)); do
    if [[ "$repeat_n" -eq 1 ]]; then
        iter_log="$log_path"
    else
        iter_log="${log_path%.log}.r${i}.log"
    fi
    iter_side="${iter_log%.log}.cmd.txt"
    log "[QEMU] iteration $i/$repeat_n log=$iter_log"

    find_ovmf_args

    set +e
    run_one "$iter_log" "${qemu_args[@]}"
    iter_rc=$?
    set -e
    [[ "$iter_rc" -eq 0 ]] || marker_misses=$((marker_misses + 1))

    set +e
    cpu_model="$(lscpu 2>/dev/null | sed -n 's/^Model name:[[:space:]]*//p' | head -n 1)"
    {
        echo "timestamp_start=$(date -Iseconds)"
        echo "mode=linux-guest-carrier"
        echo "lane=ext-time-e2e"
        echo "cpio_mode=$cpio_mode"
        echo "features=$kernel_features"
        echo "smp=$smp"
        echo "memory_mib=$memory_mib"
        echo "timeout_s=$timeout_s"
        echo "iteration=$i of $repeat_n"
        echo "backend=$backend"
        echo "kvm_vendor=$kvm_vendor_primary"
        echo "kvm_nested=$nested_param"
        echo "carrier_cpu=$carrier_cpu"
        echo "host=$(uname -a)"
        echo "cpu_model=$cpu_model"
        echo "load_avg=$(uptime 2>/dev/null)"
        echo "command=$full_cmd"
        echo "helper_sha256=$(sha256sum "$helper_bin" | awk '{print $1}')"
        echo "initramfs_sha256=$initramfs_sha"
        echo "bzimage_sha256=$bz_sha"
        if [[ "$iter_rc" -eq 0 ]]; then
            echo "iter${i}_probe_verdict=observed"
        else
            echo "iter${i}_probe_verdict=absent"
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } > "$iter_side"
    set -e

    log "[QEMU] iteration $i probe_verdict=$([[ $iter_rc -eq 0 ]] && echo observed || echo absent) log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
done

if [[ "$marker_misses" -gt 0 ]]; then
    overall_status=1
fi
{
    echo "timestamp_end=$(date -Iseconds)"
    echo "marker_misses=$marker_misses"
    echo "exit_status=$overall_status"
} >> "${log_path%.log}$([[ "$repeat_n" -eq 1 ]] && echo '' || echo '.r1').cmd.txt" 2>/dev/null || true

log "[QEMU] overall probe-verdict misses=$marker_misses"
exit "$overall_status"
