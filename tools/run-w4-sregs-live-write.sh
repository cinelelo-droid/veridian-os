#!/usr/bin/env bash
# run-w4-sregs-live-write.sh — W4 lane (vcpu-sregs-live-write): the
# SYS_VCPU_SREGS *live-write* evidence leg (A-30-1, row 72) under KVM
# nested-VMX on Intel silicon. Cloned from tools/run-w2-sregs-kvm.sh
# (ESP/initramfs staging, OVMF pflash, --run-root artifact layout,
# assert_chain + panic gate) with the chain extended by the mid-run
# write legs and the runner conventions folded in from
# tools/run-w2-i3b-kvm.sh / run-w3-linux-guest-r2.sh (a `--cpu`
# carrier value — `Icelake-Server-v5` masks CPUID.VMX, so `+vmx` is
# required on top of the W2 `host,+nx,+xsave,+vmx` accommodation;
# `--cpu host` stays available for the env-gate record).
#
# The lane's source-side verdict (pinned in
# kernel/tests/r01a-host/src/r_w4_vcpu_sregs_live_write.rs): the
# live-write leg was ALREADY complete end-to-end — a parked-window
# `SYS_VCPU_SREGS` WRITE lands on the staged `VcpuSregImage` and
# marks the field dirty (`vm::VcpuObject::sreg_write` →
# `vmcs.sregs.set`); the next real entry's resume arm applies only
# the dirty set (`vmxrun::vcpu_run` → `vmx::apply_sregs_to_vmcs`);
# the post-exit `sync_sregs_from_vmcs` folds the effective entered
# state back. A door op can never observe `Entered`: `run()` holds
# the vCPU latch across the whole in-flight span and the door's
# `VcpuNotParked` gate is the typed backstop. Host-side fields are
# unreachable by construction — `SREG_VMCS_FIELDS` spans only
# `VMCS_GUEST_*` encodings.
#
# Evidence produced per boot (evidence class: KVM-Intel) — the W2
# first-entry legs unchanged, PLUS the mid-run leg:
#   * `[vmm_smoke] vcpu_sregs mid-run ds.base write 0x4000->0xc000` —
#     a door write on a parked, previously-entered vCPU (post-HALT,
#     RIP in the blob's zero tail).
#   * Two KICK-consume runs enter nothing — the dirty field rides
#     through them.
#   * `[HYP] vmcs guest sregs: 1 door fields applied` — the resume
#     form of the apply marker (no `(first-entry image)` suffix) on
#     the post-kick entry's `vmresume`.
#   * `[vmm_smoke] post-kick run exit EPT_VIOLATION p0=0xc000` + the
#     `mid-run ds.base write shifted next-entry fault gpa to 0xc000`
#     verdict — the zeros-tail `add [bx+si],al` write fault lands on
#     the NEW base, not the first-entry image's 0x4000.
#
# Environment precondition (fail-closed probe): /dev/kvm usable AND
# `vmx` in cpuinfo — otherwise this is authored-run-ready-parked and
# the script exits 3 before building.
#
# Exit: 0 on chain pass; 1 on failures; 2 usage; 3 env precondition.
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

build_mode="release"
memory_mib=256
smp=4
timeout_s=240
repeat_n=1
kernel_features="r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-vmx"
init_features=""
carrier_cpu="Icelake-Server-v5,+invtsc,+vmx"
log_path=""
esp_dir=""
run_root="${RUN_ROOT:-}"
skip_build=0
display_none=1
qemu_bin="qemu-system-x86_64"

usage() {
    cat <<'USAGE'
Usage:
  tools/run-w4-sregs-live-write.sh [options]

Options:
  --features FEATURES   Kernel features (default:
                        r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-vmx)
  --init-features F     init-crate features
  --cpu CPU             QEMU -cpu value (default: Icelake-Server-v5,+invtsc,+vmx —
                        Icelake-v5 masks CPUID.VMX without +vmx; --cpu host
                        keeps the env-gate record runnable)
  --smp N               QEMU -smp N (default: 4 — stock KVM posture)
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
        --cpu) carrier_cpu="${2:?}"; shift 2 ;;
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

export PATH="$PATH:$HOME/.cargo/bin"
command -v cargo >/dev/null || die "cargo not found"
command -v rustc >/dev/null || die "rustc not found"
command -v "$qemu_bin" >/dev/null || die "qemu-system-x86_64 not found"
command -v timeout >/dev/null || die "timeout not found"
command -v tar >/dev/null || die "tar not found"
command -v uname >/dev/null || die "uname not found"
command -v lscpu >/dev/null || die "lscpu not found"
command -v uptime >/dev/null || die "uptime not found"

# K-Intel precondition: the legs exist only on vmx silicon with a usable
# KVM device (nested-VMX KVM counts — the guest runs VMX instructions
# through L0's nVMX emulation). Absent either, the record is
# authored-run-ready-parked, never fabricated.
if [[ ! -c /dev/kvm || ! -r /dev/kvm || ! -w /dev/kvm ]]; then
    log "[PARKED] /dev/kvm unusable — authored run-ready, parked: no KVM device on this host"
    exit 3
fi
if ! grep -qw vmx /proc/cpuinfo; then
    log "[PARKED] no vmx flag in /proc/cpuinfo — authored run-ready, parked: not vmx silicon"
    exit 3
fi

if [[ -n "$run_root" ]]; then
    mkdir -p "$run_root"/{logs,esp,ovmf}
    [[ -n "$esp_dir" ]] || esp_dir="$run_root/esp"
    [[ -n "$log_path" ]] || log_path="$run_root/logs/w4-sregs-live-write.log"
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
    log "=  VeridianOS W4 vcpu-sregs-live-write Evidence Builder (KVM-Intel) ="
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
        stage="$(mktemp -d /tmp/veridian-w2-sregs-stage.XXXXXX)"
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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-w2.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-w2.XXXXXX.fd)"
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

# K-Intel launch block (w3's nested-VMX accommodation): `-accel kvm
# -cpu Icelake-Server-v5,+invtsc,+vmx` — the Icelake-v5 model masks
# CPUID.VMX, so +vmx is required (the env-gate record keeps `--cpu
# host` runnable). Under nested KVM the L0 nVMX emulation carries the
# guest's own VMX instructions. `-machine q35 -smp 4` stays the stock
# KVM posture.
qemu_args=(
    -accel kvm
    -cpu "$carrier_cpu"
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
log "[QEMU] log=$log_path timeout=${timeout_s}s features=$kernel_features smp=$smp cpu=$carrier_cpu repeat=$repeat_n"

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
    echo "carrier_cpu=$carrier_cpu"
    echo "backend=QEMU-KVM nested-VMX ($qemu_bin, -accel kvm -cpu $carrier_cpu, q35 — L0 nVMX carries the guest's VMX instructions)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "nested=$(cat /sys/module/kvm_intel/parameters/nested 2>/dev/null || echo unknown)"
    echo "command=$full_cmd"
    echo "note=KVM-Intel evidence for W4 (vcpu-sregs-live-write): the SYS_VCPU_SREGS live-write leg — a mid-run ds.base rewrite (0x4000->0xc000) on a parked, previously-entered vCPU rides through two KICK-consume runs, the resume arm applies the single dirty field at the post-kick entry ([HYP] vmcs guest sregs: 1 door fields applied), and the zeros-tail fault reads gpa 0xc000 — the mid-run write->next-entry effect on real VMCS"
} > "$cmd_side"

assert_chain() {
    local name="$1"; shift
    local pos=-1 ok=1
    # conf-r1-corr/R-CONFC-2: an empty marker list fails closed, and each
    # marker binds the first occurrence AFTER the previous marker's byte
    # offset — a stale pre-window copy cannot satisfy the chain.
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

# Ordered marker chains. The boot spine + vmm lifecycle are common; the
# sregs door legs sit between the intercept arming and the run loop —
# the door's authored program lands on the first entry's VMCS.
SPINE=(
    "[init] Initramfs loaded successfully at ring 3!"
    "[loader] Spawning driver domain 'vmm_smoke.elf"
    "[vmm_smoke] alive tid="
    "[VM] SYS_VM_CREATE: backend kind=1"
    "[vmm_smoke] gmem derived"
    "[vmm_smoke] gmem mapped at GPA 0x0 + 0x1000 (0x2000 unmapped)"
    "[vmm_smoke] r30-2 window cnode minted (radix 10)"
    "[vmm_smoke] r30-2 window frames="
    "[vmm_smoke] r30-2 gmem_map_range mapped="
    "[vmm_smoke] r30-2 overlap refused"
    "[vmm_smoke] r30-2 unmap head+tail+interior ok"
    "[vmm_smoke] vcpu created"
    "[vmm_smoke] intercepts armed: io=0xe9/1b-out msr=0xc0010114/rw"
)

# The A-30-1 door legs: the create-image AR read, the authored writes'
# read-backs, the typed refusals — all before the first entry.
DOOR_LEGS=(
    "[vmm_smoke] vcpu_sregs cs.ar="
    "[vmm_smoke] vcpu_sregs ds.base=0x4000"
    "[vmm_smoke] vcpu_sregs gdtr.base=0x1200"
    "[vmm_smoke] vcpu_sregs gdtr.limit=0x17"
    "[vmm_smoke] vcpu_sregs idtr.base=0x1400"
    "[vmm_smoke] vcpu_sregs idtr.limit=0x7ff"
    "[vmm_smoke] vcpu_sregs ss.base=0x8000"
    "[vmm_smoke] vcpu_sregs cr3=0x0"
    "[vmm_smoke] vcpu_sregs es.ar="
    "[vmm_smoke] vcpu_sregs ldtr.ar="
    "[vmm_smoke] vcpu_sregs unallocated sreg refused"
    "[vmm_smoke] vcpu_sregs row-71 id refused"
    "[vmm_smoke] vcpu_sregs unallocated op refused"
)

# The exec leg: vmlaunch marker chain + the apply marker (the door's
# authored-field count), then the traversal — the EPT violation lands
# on the door-steered GPA 0x6000 (DS base 0x4000 + blob's 0x2000),
# keyed by vmm_smoke's exit names through the 41.2 decode — then the
# shifted-gpa marker and the synced post-exit reads, the W4 mid-run
# write, the kick legs' generic consume (no entry — the dirty field
# survives), the resume-side apply marker (single dirty field), the
# post-kick fault on the NEW base, and §9 teardown of a live VMCS.
CHAIN_EXEC=(
    "${SPINE[@]}"
    "${DOOR_LEGS[@]}"
    "[HYP] CPUID VMX: supported, revision="
    "[HYP] VMX controls prepared:"
    "[HYP] VMXON ok at phys"
    "[HYP] VMCS controls ok"
    "[HYP] VMCS host state ok"
    "[HYP] VMCS guest state ok"
    "[HYP] vmcs guest sregs: 7 door fields applied (first-entry image)"
    "[HYP] VM-entry vmlaunch phys="
    "[HYP] VM-exit reason="
    "[vmm_smoke] vcpu_run[0] exit=CPUID"
    "[vmm_smoke] vcpu_run[1] exit=IO"
    "[vmm_smoke] vcpu_run[2] exit=MSR"
    "[vmm_smoke] vcpu_run[3] exit=MSR"
    "[vmm_smoke] vcpu_run[4] exit=EPT_VIOLATION p0=0x6000"
    "[vmm_smoke] vcpu_run[5] exit=HALT"
    "[vmm_smoke] guest exit matrix observed (K-class)"
    "[vmm_smoke] door-authored ds.base shifted paging-violation gpa to 0x6000"
    "[vmm_smoke] vcpu_sregs post ds.base=0x4000"
    "[vmm_smoke] vcpu_sregs post cs.ar="
    "[vmm_smoke] vcpu_sregs post cr0="
    "[vmm_smoke] vcpu_sregs post ldtr.ar="
    "[vmm_smoke] vcpu_sregs mid-run ds.base write 0x4000->0xc000"
    "[vmm_smoke] vcpu_regs rax write FAILED VM_UNSUPPORTED"
    "[vmm_smoke] vm_inject_interrupt accepted vector=0x40"
    "[vmm_smoke] vcpu paused (ever_entered=true)"
    "[vmm_smoke] vcpu_kick accepted"
    "[vmm_smoke] kicked run reports KICK (class 16)"
    "[vmm_smoke] double vcpu_kick coalesced"
    "[vmm_smoke] latched kick reports KICK once"
    "[HYP] vmcs guest sregs: 1 door fields applied"
    "[HYP] VM-entry vmresume phys="
    "[vmm_smoke] post-kick run exit EPT_VIOLATION p0=0xc000"
    "[vmm_smoke] mid-run ds.base write shifted next-entry fault gpa to 0xc000"
    "[vmm_smoke] gmem_unmap GPA 0x0 ok"
    "[vmm_smoke] gmem_unmap GPA 0x1000 ok"
    "[vmm_smoke] gmem_unmap re-unmap refused"
    "[vmm_smoke] window cnode revoked"
    "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"
    "[TEARDOWN] vCPU 1 freed ever_entered=true"
    "[TEARDOWN] Vm 1 freed run_cpu_mask=0x1"
    "[TEARDOWN] GuestMemory 1 flush_cpu_mask=0x1"
    "[TEARDOWN] GuestMemory 1 quarantined: VMX EPT flush (INVEPT) is host-gated in A4"
    "[A3] process exit: thread"
)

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
    assert_chain "CHAIN_EXEC" "${CHAIN_EXEC[@]}" || failures=$((failures + 1))
    log_path="$saved_log"

    # Panic gate scoped to the evidence window — same shape as the TCG
    # runners: a KERNEL PANIC before the last chain marker is a real
    # failure; one after is recorded, not hidden.
    last_marker="${CHAIN_EXEC[${#CHAIN_EXEC[@]}-1]}"
    last_pos=$(grep -boF "$last_marker" "$iter_log" | head -n 1 | cut -d: -f1 || echo 0)
    panic_pos=$(grep -boF "KERNEL PANIC" "$iter_log" | head -n 1 | cut -d: -f1 || echo "")
    if [[ -n "$panic_pos" && "$panic_pos" -le "${last_pos:-0}" ]]; then
        log "[FAIL] kernel panic inside the evidence window (byte $panic_pos <= $last_pos)"
        failures=$((failures + 1))
    elif [[ -n "$panic_pos" ]]; then
        log "[NOTE] kernel panic after the evidence window (byte $panic_pos > $last_pos); recorded, not hidden"
    fi
    if grep -qF "[vmm_smoke] PANIC" "$iter_log"; then
        log "[FAIL] vmm_smoke userspace panic"
        failures=$((failures + 1))
    fi
done

if [[ "$failures" -eq 0 ]]; then
    log "[PASS] w4-sregs-live-write exec leg — SYS_VCPU_SREGS live-write evidence: mid-run ds.base write 0x4000->0xc000 rode the KICK-consume runs and applied at the post-kick entry's vmresume (1 door field applied), shifting the zeros-tail fault to EPT_VIOLATION p0=0xc000; W2 first-entry legs unchanged on KVM nested-VMX"
else
    log "[FAIL] w4-sregs-live-write chain failures: $failures"
    exit 1
fi
