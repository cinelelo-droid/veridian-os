#!/usr/bin/env bash
# run-r30-2-tcg.sh — Phase 30.2 TCG leg: the vmm_smoke runner under the
# SVM refusal profile, extended with the A-30-2 SYS_GMEM_MAP_RANGE bulk
# map chain (caller-owned second-level CNode of 4 KiB frames -> one
# tracker interval -> overlap refusal + head/tail/interior unmap), plus
# the A-29-1 door chain from 30.1 (P29-R5/R8 + P30-R4 + P30-R5).
#
# Derived from tools/run-r30-2-tcg.sh (ESP/initramfs staging,
# OVMF pflash, --run-root artifact layout, sidecar conventions): kernel
# features hypervisor-svm + the milestone triple, initramfs stages ONLY
# vmm_smoke.elf, CPU is the pinned TCG profile `qemu64,+svm,+npt` —
# SVM+NP advertised, nrip-save absent (DQ-29-1).
#
# Expected evidence chain (one boot):
#   * init's DRIVER_DOMAINS spec claims vmm_smoke.elf → VM_HOSTING cap
#   * vmm_smoke: vm_create -> SVM, gmem derive, both GMEM_MAPs,
#     vcpu_create (DQ-30-1(b): create now authors the real-mode defaults
#     + EFER.SVME), IOPM/MSRPM intercept programming — all succeed under
#     TCG (bitmap programming is host-side, no guest entry)
#   * SYS_VCPU_RUN -> the run arm's P29-R5 precondition refuses with
#     MissingCapability("nrips") -> SYS_ERR_VM_UNSUPPORTED; kernel log
#     prints `[VM] SYS_VCPU_RUN: nrips`, userspace pins
#     `[VMM] VCPU_RUN refused: nrips`
#   * A-30-2 bulk map: vmm_smoke retypes a radix-10 second-level CNode
#     and fills it with 4 KiB frames until the domain's 4 MiB bootstrap
#     untyped exhausts — the achieved frame count IS the DQ-30-6
#     ceiling evidence (~1020 pages << 32 MiB floor; 128 MiB stays the
#     K-run target). gmem_map_range maps the whole window as one
#     interval; a second identical call must refuse (overlap); head,
#     tail, and interior per-gpa unmaps shrink/split the interval.
#   * SYS_VCPU_REGS door chain on the created-but-refused vcpu: rax
#     write+read-back, set-rip + read-back, nrip read, and the three
#     typed-invalid refusals (unallocated reg / NRIP write / unalloc op)
#     — door ops run BEFORE/INDEPENDENT of any entry.
#   * No `svm_vmrun_stub` executes on TCG — the real exit matrix and
#     door-write-survives-entry are K-pending (AMD nested-KVM box,
#     user-owned).
#
# TCG only — no KVM claims. Timeout-124 is the designed exit.
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

build_mode="release"
memory_mib=256
smp=1
timeout_s=240
repeat_n=1
kernel_features="r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm"
init_features=""
log_path=""
esp_dir=""
run_root="${RUN_ROOT:-}"
skip_build=0
display_none=1
qemu_bin="qemu-system-x86_64"

usage() {
    cat <<'USAGE'
Usage:
  tools/run-r30-2-tcg.sh [options]

Options:
  --features FEATURES   Kernel features (default:
                        r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm)
  --init-features F     init-crate features
  --smp N               QEMU -smp N (default: 1 — TCG cannot do SMP>1)
  --repeat N            Number of boot iterations (default: 1)
  --timeout SECONDS     External timeout per iteration (default: 240)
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
command -v uname >/dev/null || die "uname not found"
command -v lscpu >/dev/null || die "lscpu not found"
command -v uptime >/dev/null || die "uptime not found"

if [[ -n "$run_root" ]]; then
    mkdir -p "$run_root"/{logs,esp,ovmf}
    [[ -n "$esp_dir" ]] || esp_dir="$run_root/esp"
    [[ -n "$log_path" ]] || log_path="$run_root/logs/r30-2-tcg.log"
    : "${CARGO_TARGET_DIR:=$run_root/target}"
    export CARGO_TARGET_DIR
fi

[[ -n "$log_path" ]] || die "--log or --run-root required"
[[ -n "$esp_dir" ]] || die "--esp or --run-root required"
mkdir -p "$(dirname "$log_path")" "$esp_dir"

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
    log "=  VeridianOS R30-2 vmm_smoke TCG Evidence Builder ="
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

    # Initramfs: only vmm_smoke.elf — the DRIVER_DOMAINS spec claims it
    # and installs the VM_HOSTING authority at child slot 32; every
    # other agent stays absent so init falls straight through.
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-r30-2-stage.XXXXXX)"
    else
        mkdir -p "$stage"
    fi

    local tar_entries=()
    with_rustflags "$AGENT_RUSTFLAGS" \
        cargo build -p vmm_smoke --target x86_64-unknown-none --release
    cp "$cargo_target/x86_64-unknown-none/release/vmm_smoke" "$stage/vmm_smoke.elf"
    tar_entries+=(vmm_smoke.elf)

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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-r30-2.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-r30-2.XXXXXX.fd)"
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

# The pinned TCG profile CPU (DQ-29-1): `qemu64,+svm,+npt` advertises
# SVM and nested paging but NOT nrip-save — exactly the profile that
# drives the run arm's MissingCapability("nrips") refusal. `-cpu max`
# and EPYC models are deliberately NOT used: QEMU 6.2 leaves nrip-save
# off on those too, but the profile pin keeps the probe answer stable.
qemu_args=(
    -accel tcg
    -cpu "qemu64,+svm,+npt"
    -machine q35
    -m "${memory_mib}M"
    -smp "$smp"
    -serial stdio
    -no-reboot
    -no-shutdown
    -drive "format=raw,file=fat:rw:$esp_dir"
)

ovmf_args=()
find_ovmf_args
qemu_args+=("${ovmf_args[@]}")
if [[ "$display_none" -eq 1 ]]; then
    qemu_args+=(-display none)
fi

full_cmd="$qemu_bin ${qemu_args[*]}"
log "[QEMU] Command: $full_cmd"
log "[QEMU] log=$log_path timeout=${timeout_s}s features=$kernel_features smp=$smp repeat=$repeat_n"

cmd_side="${log_path%.log}.cmd.txt"
cpu_model="$(lscpu 2>/dev/null | sed -n 's/^Model name:[[:space:]]*//p' | head -n 1)"
load_avg="$(uptime 2>/dev/null)"
{
    echo "timestamp_start=$(date -Iseconds)"
    echo "features=$kernel_features"
    echo "init_features=$init_features"
    echo "smp=$smp"
    echo "timeout_s=$timeout_s"
    echo "repeat=$repeat_n"
    echo "qemu_version=$("$qemu_bin" --version | head -n 1)"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu qemu64,+svm,+npt, q35 — SVM+NP advertised, nrip-save absent per DQ-29-1)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for 30.2: PASS-by-refusal for VCPU_RUN (P29-R5) + the A-30-2 SYS_GMEM_MAP_RANGE bulk-map chain (window cnode -> one interval -> overlap refusal + unmap splits) + the SYS_VCPU_REGS door chain; achieved window size bounded by the 4 MiB domain untyped (DQ-30-6 honesty row) — K legs K-pending (AMD nested-KVM box, user-owned)"
} > "$cmd_side"

# Ordered marker chain: boot spine -> vmm_smoke lifecycle -> the A-30-2
# bulk-map chain -> the pinned refusal pair -> the A-29-1 door chain on
# the created-but-refused vcpu -> pause/teardown. `[VM] SYS_VCPU_RUN: nrips` is emitted
# by the VmmError::MissingCapability payload (as_str -> "nrips"); the
# door markers are the pinned wire for DQ-30-2's scalars-in/out ops.
CHAIN_A=(
    "[init] Initramfs loaded successfully at ring 3!"
    "[loader] Spawning driver domain 'vmm_smoke.elf"
    "[vmm_smoke] alive tid="
    "[vmm_smoke] vm_create OK backend=SVM"
    "[vmm_smoke] gmem derived"
    "[vmm_smoke] gmem mapped at GPA 0x0 + 0x1000 (0x2000 unmapped)"
    "[vmm_smoke] r30-2 window cnode minted (radix 10)"
    "[vmm_smoke] r30-2 window frames="
    "[vmm_smoke] r30-2 gmem_map_range mapped="
    "[vmm_smoke] r30-2 overlap refused"
    "[vmm_smoke] r30-2 unmap head+tail+interior ok"
    "[vmm_smoke] vcpu created"
    "[vmm_smoke] intercepts armed: io=0xe9/1b-out msr=0xc0010114/rw"
    "[VM] SYS_VCPU_RUN: nrips"
    "[VMM] VCPU_RUN refused: nrips"
    "[vmm_smoke] vcpu_regs rax write+read-back 0xa1a1"
    "[vmm_smoke] vcpu_regs rip write+read-back 0x1000"
    "[vmm_smoke] vcpu_regs nrip read "
    "[vmm_smoke] vcpu_regs unallocated reg refused"
    "[vmm_smoke] vcpu_regs nrip write refused"
    "[vmm_smoke] vcpu_regs unallocated op refused"
    "[vmm_smoke] vcpu paused"
    "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"
)

assert_chain() {
    local name="$1"; shift
    local pos=-1 ok=1
    # conf-r1-corr/R-CONFC-2 (same fix as a-conf-corr/F-CONF-1-9): an empty
    # marker list fails closed (no vacuous attestation), and each marker
    # binds the first occurrence AFTER the previous marker's byte offset —
    # a stale pre-window copy cannot satisfy the chain.
    if [[ "$#" -eq 0 ]]; then
        log "[FAIL] $name: _empty_marker_list"
        return 1
    fi
    for marker in "$@"; do
        local found
        found=$(grep -boF "$marker" "$log_path" 2>/dev/null | awk -F: -v p="$pos" '$1>p{print $1;exit}' || true)
        if [[ -z "$found" ]]; then
            log "[MISS] $name: '$marker'"
            ok=0
            continue
        fi
        pos="$found"
    done
    [[ "$ok" -eq 1 ]] && log "[OK] $name chain complete (${#@} markers in order)"
    return $((1 - ok))
}

failures=0
for iter in $(seq 1 "$repeat_n"); do
    iter_log="$log_path"
    if [[ "$repeat_n" -gt 1 ]]; then
        iter_log="${log_path%.log}-iter${iter}.log"
    fi
    log "[RUN] iteration $iter/$repeat_n -> $iter_log"
    set +e
    timeout "${timeout_s}s" "$qemu_bin" "${qemu_args[@]}" > "$iter_log" 2>&1
    rc=$?
    set -e
    if [[ "$rc" -ne 0 && "$rc" -ne 124 ]]; then
        log "[FAIL] qemu exited rc=$rc (unexpected; 124 is the designed timeout)"
        failures=$((failures + 1))
        continue
    fi
    [[ "$rc" -eq 124 ]] && log "[RUN] timeout hit as designed (guest idles post-evidence)"

    saved_log="$log_path"
    log_path="$iter_log"
    assert_chain "CHAIN_A" "${CHAIN_A[@]}" || failures=$((failures + 1))
    log_path="$saved_log"

    if grep -qF "guest exit matrix observed" "$iter_log"; then
        log "[FAIL] unexpected: a real exit matrix was observed on TCG — impossible without NRIP; treat as a finding"
        failures=$((failures + 1))
    fi
    # Panic gate, scoped to the evidence window: the kernel panic banner
    # may still fire later from init's AI-DAEMON migrator under -smp 1
    # (a pre-existing profile artifact — SYS_TCB_MIGRATE to a nonexistent
    # core is refused by the frozen topology at ~tick 240, after every
    # evidence marker). A panic BEFORE the last chain marker is a real
    # failure; one after is recorded, not hidden.
    last_marker="${CHAIN_A[${#CHAIN_A[@]}-1]}"
    last_pos=$(grep -boF "$last_marker" "$iter_log" | head -n 1 | cut -d: -f1 || echo 0)
    panic_pos=$(grep -boF "KERNEL PANIC" "$iter_log" | head -n 1 | cut -d: -f1 || echo "")
    if [[ -n "$panic_pos" && "$panic_pos" -le "${last_pos:-0}" ]]; then
        log "[FAIL] kernel panic inside the evidence window (byte $panic_pos <= $last_pos)"
        failures=$((failures + 1))
    elif [[ -n "$panic_pos" ]]; then
        log "[NOTE] kernel panic after the evidence window (byte $panic_pos > $last_pos) — the init AI-DAEMON smp-1 migration artifact; recorded, not hidden"
    fi
    if grep -qF "[vmm_smoke] PANIC" "$iter_log"; then
        log "[FAIL] vmm_smoke userspace panic"
        failures=$((failures + 1))
    fi
done

if [[ "$failures" -eq 0 ]]; then
    log "[PASS] r30-2 TCG leg — SYS_GMEM_MAP_RANGE bulk-map chain (window cnode -> interval -> overlap refusal + unmap splits) AND SYS_VCPU_RUN refused MissingCapability(\"nrips\") as pinned AND the SYS_VCPU_REGS door chain ran"
else
    log "[FAIL] r30-2 chain failures: $failures"
    exit 1
fi
