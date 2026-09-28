#!/usr/bin/env bash
# run-u-corr2-tcg.sh — Track U corrective-2: the U-rev-2 majors
# (death-blind doors) TCG evidence run. The review verdict was
# REVISE — three majors, all the same death-blind class the first
# corrective fixed for pool bands:
#
#   M-U2-1  pm door epoch: `bound_tid` cleared only by the owner's
#           own CLOSE — a bound requester that dies bricks every
#           later HELLO on `busy` forever.
#   M-U2-2  D3SessionTable on BOTH vfs+tmpfs: 4 slots freed only by
#           owner D3_OP_CLOSE — killed/exited clients leak →
#           permanent `sessions-full`.
#   M-U2-3  spawned programs unscoped pm clients: RUN/KILL/BUDGET
#           were reachable from any tid.
#
# THE MECHANISMS UNDER TEST (contract amendments):
#   * tid-liveness probe — a scratch retyped TCB per door;
#     `SYS_TCB_BIND_THREAD` on it fails iff the tid→thread table has
#     no entry (PROVEN dead); its priority-apply on a live thread is
#     the same-priority no-op the band-reap probe established.
#   * pm HELLO-vs-bound_tid collision probes first: dead → clear the
#     epoch + journal `pm epoch reclaimed dead-tid` + admit.
#   * sessions-full admission sweeps dead session tids first: dead →
#     release exactly like owner CLOSE (slot + owned fds + stage) +
#     journal `d3 session reaped`; a parked-but-alive holder is a
#     legitimate lease — parking is not death — it is NEVER reaped.
#   * caller-class gate: the registry deposits a badge-1 WRITE-only
#     mint of the looked-up EP into a badged caller (the spawned
#     program's own registry EP is badged — M-U-2a); pm's
#     RUN/KILL/BUDGET take `forbidden` (code 14) from badge != 0.
#
# THE INJECTION CHOREOGRAPHY (legs a–d):
#   1. `irq4 armed` → one LF for the console evidence client.
#   2. prompt + `[SPAWN] registered as pm` → `help`.
#   3. `run pmprobe` — leg (c): badged RUN/KILL/BUDGET → code=14 ×3;
#      exits WITHOUT close → dead bound_tid.
#   4. `ps` — leg (a): shell HELLO collides with the dead epoch →
#      reclaim marker + LIST pull serves (not `busy`).
#   5. `run filereader` — parks ALIVE holding vfs+tmpfs sessions (the
#      designed zombie — the parked lease the sweep must spare).
#   6. `run fsbind` ×3 — each binds vfs+tmpfs then exits unclosed:
#      three dead leases; table = filereader + 3 dead = 4/4.
#   7. `run fsprobe` — leg (b)/(d): HELLO hits sessions-full → sweep
#      reaps the three PROVEN-dead slots (journaled on both
#      providers), filereader's live lease is left standing →
#      fsprobe binds (bound vfs=1 tmpfs=1).
#   8. round 2: fsbind ×3 + fsprobe again — filereader survives TWO
#      sweeps; reclaimed-only-dead is count-pinned (6 reaps/provider,
#      never 8).
#   9. `quit`.
#
# Initramfs: the U.5 fabric (registry + vblk + vfs + console + tmpfs +
# shell) + optional assistant + the pool programs user-hello,
# user-filereader, user-fsbind, user-fsprobe, user-pmprobe, user-echo
# as DATA members (M-U-1a: only the pm door resolves
# `user-<name>.elf`). user-echo (feat/user-elf-args) is the first
# Track-U argv/envp consumer — it prints the pack-delivered argv/envp
# and exits argc, so `run echo a b` attests `[ECHO] argv[0]=echo
# argc=3` + `[ECHO] env[0]=ECHO_V=lit` on the wire under this
# unclaimed-COM1 profile.
# Timeout-124 is the designed exit. TCG only: no KVM, no hardware.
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
  tools/run-u-corr2-tcg.sh [options]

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
                        no corr2 leg needs it; saves ~25min of TCG staging
  --intremap 0|1        Pass intremap=on to intel-iommu (default: 1)
  --smp N               QEMU -smp N (default: 1 — TCG cannot do SMP>1)
  --repeat N            Number of boot iterations (default: 1)
  --timeout SECONDS     External timeout per iteration (default: 1500)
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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-u-corr2-tcg.log"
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
    log "=   VeridianOS U-corr2 death-blind-doors TCG Builder    ="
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

    # Initramfs: the U.5/U.6 fabric + the corr2 evidence programs —
    # `user-*.elf` DATA members under M-U-1a's operand bound (the
    # static loop never spawns them; only the pm door's RUN resolves
    # `user-<name>.elf`).
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-ucorr2-stage.XXXXXX)"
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

    # Pool programs — `run <name>` resolves `user-<name>.elf`
    # door-side (M-U-1a). filereader is the parked-alive leaseholder;
    # fsbind is the dead leaseholder; fsprobe the post-sweep readout;
    # pmprobe the badged gate caller + dead pm-epoch holder; echo is
    # the argv/envp consumer (feat/user-elf-args).
    for member in hello filereader fsbind fsprobe pmprobe echo; do
        with_rustflags "$AGENT_RUSTFLAGS" \
            cargo build -p "$member" --target x86_64-unknown-none --release
        cp "$cargo_target/x86_64-unknown-none/release/$member" "$stage/user-$member.elf"
        tar_entries+=("user-$member.elf")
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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-ucorr2.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-ucorr2.XXXXXX.fd)"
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
        if [[ -f "$candidate" ]]; then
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
# assistant is staged (the G5 leg's image shape); without the
# assistant the plain VRD1FS disk still feeds the fabric.
blk_disk="/tmp/u-corr2-disks/u_corr2_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/u_corr2_d1.img"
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
log "[QEMU] log=$log_path serial_pipe=$serial_base timeout=${timeout_s}s features=$kernel_features smp=$smp repeat=$repeat_n assistant=$with_assistant"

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
    echo "script=LF for console evidence client at 'irq4 armed'; then prompt+pm-gated: help, run pmprobe (forbidden x3 + dies epoch-held), ps (pm epoch reclaimed dead-tid), run filereader (parked-alive leases), run fsbind x3 (dead leases -> 4/4), run fsprobe (sweep -> d3 session reaped x3/provider, admitted), round-2 fsbind x3 + fsprobe (FR survives sweep 2), quit"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for Track U-corr2 — 'a dead pm epoch is reclaimed (never busy-forever); dead D3 sessions are swept (never sessions-full-forever); badged callers get forbidden on RUN/KILL/BUDGET; a parked-alive lease is never reaped' — not hardware, not a performance claim"
} > "$cmd_side"

# ── Ordered marker chains ────────────────────────────────────────────
# CHAIN_A: kernel-boot + init program-order spine through the
# DRIVER_DOMAINS spawns in table order: vblk → assistant → vfs →
# console → tmpfs → shell → the pm door arm + registry publish.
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
# CHAIN_A minus the assistant markers — used when --no-assistant
# skips staging (the spine is unchanged: vfs still follows blk).
CHAIN_A_NOASSIST=(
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
# CHAIN_G: the assistant's staging + registration (scanned only when
# staged — no corr2 leg uses the service).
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
# CHAIN_M: pmprobe — the badged gate caller + dead pm epoch (legs a+c):
# HELLO binds (epoch ops stay open to the badged class), RUN/KILL/
# BUDGET each earn the typed `forbidden` code 14, then it exits
# WITHOUT close — its tid dies holding the pm epoch. The shell's `ps`
# follows: HELLO-vs-dead-bound_tid probes → reclaim marker → admitted
# (LIST rows serve — `busy` would have been the M-U2-1 brick).
CHAIN_M=(
    "[PMPROBE] alive"
    "[PMPROBE] lookup pm="
    "[PMPROBE] hello class=118"
    "[PMPROBE] run class=119 code=14"
    "[PMPROBE] kill class=119 code=14"
    "[PMPROBE] budget class=119 code=14"
    "[PMPROBE] exiting epoch-held"
    "[SPAWN] pm epoch reclaimed dead-tid"
    "processes (pm door LIST):"
)
# CHAIN_F: filereader — binds vfs+tmpfs and PARKS ALIVE holding both
# sessions (the parked leaseholder every sweep must spare — parking
# is not death).
CHAIN_F=(
    "[FR] alive"
    "[FR] domain-arm corroborated"
    "[FR] bound vfs=1 tmpfs=1"
    "[FR] parking epochs-held vfs+tmpfs"
)
# CHAIN_E: the sweep evidence — three dead fsbind leases sit beside
# filereader's live one (4/4); fsprobe's HELLO triggers the sweep:
# exactly three `d3 session reaped` per provider (never four —
# filereader's slot is alive, not reapable), then fsprobe binds.
CHAIN_E=(
    "[FSBIND] bound vfs=1 tmpfs=1"
    "[FSBIND] exiting epochs-held"
    "[VFS] d3 session reaped"
    "[TMPFS] d3 session reaped"
    "[FSPROBE] bound vfs=1 tmpfs=1"
)
# CHAIN_S: the shell domain — prompt → the scripted command stream →
# parked. First-occurrence chaining: cmd=help / cmd=run (first run =
# pmprobe) / cmd=ps / cmd=quit.
CHAIN_S=(
    "[SHELL] SHELL_RDI_MATCH rdi="
    "[SHELL] SHELL_DDENV_CORROBORATED devices=0"
    "[SHELL] shell registered"
    "[SHELL] console door="
    "[SHELL] console hello ack ver=1"
    "[SHELL] prompt up"
    "[SHELL] cmd=help"
    "[SHELL] cmd=run"
    "[SHELL] cmd=ps"
    "[SHELL] cmd=quit"
    "[SHELL] parked"
)
# CHAIN_Q: user-echo — the first argv/envp consumer
# (feat/user-elf-args). `export ECHO_V=lit` stages one envp slot;
# `run echo a b` prints the pack-delivered argv/envp and exits argc
# (the bye-7 readback convention — the shell's `wait pid=N exited
# code=3` verdict carries the child's own argv count on the wire,
# pid-bound to its `spawned echo pid=N state=live` ACK). `run echo`
# alone re-proves the argc=1 boundary. The `[ECHO]` program prints
# are held-ring evidence on the console-claimed COM1 profile
# (a-wave4-corr's allowed_io_ranges claim re-derivation), the same
# class as every [BYE]/[PMPROBE] marker — the chain asserts the
# wire-visible half.
CHAIN_Q=(
    "spawned echo pid="
    "exited code=3"
    "spawned echo pid="
    "exited code=1"
)
# Causality edges across the streams.
ORDER_PAIRS=(
    "[CONSOLE] irq4 armed|[CONSOLE] irq4 fired"
    "[CONSOLE] close ack|[SHELL] console hello ack ver=1"
    "[SHELL] prompt up|[SHELL] cmd=help"
    "[D3] blk provider registered|[VFS] blk provider endpoint ok"
    "[SPAWN] door thread armed|[SPAWN] registered as pm"
    "[TMPFS] serving door=97|[SHELL] cmd=help"
    "[SHELL] cmd=run|[PMPROBE] alive"
    "[PMPROBE] exiting epoch-held|[SHELL] cmd=ps"
    "[SHELL] cmd=ps|[SPAWN] pm epoch reclaimed dead-tid"
    "[SPAWN] pm epoch reclaimed dead-tid|[FR] alive"
    "[FR] parking epochs-held vfs+tmpfs|[FSBIND] alive"
    "[FSBIND] exiting epochs-held|[FSPROBE] alive"
    "[VFS] d3 session reaped|[FSPROBE] bound vfs=1 tmpfs=1"
    "[TMPFS] d3 session reaped|[FSPROBE] bound vfs=1 tmpfs=1"
    "exited code=1|[SHELL] cmd=quit"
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

# wait_count <log> <marker> <n> <deadline-epoch> — poll-gate on the
# marker's nth occurrence (identical markers can't chain-order).
wait_count() {
    local log="$1" marker="$2" n="$3" deadline="$4"
    while [[ $(date +%s) -lt $deadline ]]; do
        local c
        c="$(grep -acF "$marker" "$log" 2>/dev/null || true)"
        [[ "$c" -ge "$n" ]] && return 0
        sleep 0.5
    done
    return 1
}

# cmd_count — completed `[SHELL] cmd=` dispatches (the gate signal).
cmd_count() {
    grep -acF '[SHELL] cmd=' "$1" 2>/dev/null || true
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
            log "[u-corr2-inject] fed LF to console evidence client (its READ poll closes the epoch fast)"
        fi
        # 2) the shell owns its epoch once the first prompt is up;
        #    `pm` must also be published before `run` can bind it.
        wait_marker "$iter_log" "[SHELL] prompt up" "$deadline" || exit 0
        wait_marker "$iter_log" "[SPAWN] registered as pm" "$deadline" || exit 0
        # 3) `help` — the baseline surface check.
        printf 'help\n' >&8;  log "[u-corr2-inject] sent: help"
        while [[ $(cmd_count "$iter_log") -lt 1 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 4) leg (c): `run pmprobe` — the badged spawned program HELLOs
        #    pm (allowed: epoch ops stay open), then RUN/KILL/BUDGET
        #    each earn `forbidden` (code 14), then it exits holding
        #    the epoch. Gates on its exit marker so the dead bound_tid
        #    is in place before `ps`.
        printf 'run pmprobe\n' >&8;  log "[u-corr2-inject] sent: run pmprobe (badged gate caller)"
        while [[ $(cmd_count "$iter_log") -lt 2 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_marker "$iter_log" "[PMPROBE] exiting epoch-held" "$deadline" || exit 0
        # 5) leg (a): `ps` — the shell's HELLO collides with pmprobe's
        #    dead epoch → reclaim marker → admitted → LIST pull rows.
        printf 'ps\n' >&8;  log "[u-corr2-inject] sent: ps (reclaims pmprobe's dead epoch)"
        while [[ $(cmd_count "$iter_log") -lt 3 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 6) `run filereader` — the parked-ALIVE leaseholder: binds
        #    vfs+tmpfs and parks holding both — leg (d)'s lease that
        #    must survive every sweep.
        printf 'run filereader\n' >&8;  log "[u-corr2-inject] sent: run filereader (parked-alive lease)"
        while [[ $(cmd_count "$iter_log") -lt 4 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_marker "$iter_log" "[FR] parking epochs-held vfs+tmpfs" "$deadline" || exit 0
        # 7) leg (b): `run fsbind` ×3 — each HELLOs vfs+tmpfs and exits
        #    unclosed: three dead leases beside filereader's live one
        #    (4/4 on both tables). Each run reaps the prior dead band
        #    first (pool bound 4 post-U11 — sequential by design; the
        #    pool never binds here).
        printf 'run fsbind\n' >&8;  log "[u-corr2-inject] sent: run fsbind #1"
        while [[ $(cmd_count "$iter_log") -lt 5 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_count "$iter_log" "[FSBIND] exiting epochs-held" 1 "$deadline" || exit 0
        printf 'run fsbind\n' >&8;  log "[u-corr2-inject] sent: run fsbind #2"
        while [[ $(cmd_count "$iter_log") -lt 6 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_count "$iter_log" "[FSBIND] exiting epochs-held" 2 "$deadline" || exit 0
        printf 'run fsbind\n' >&8;  log "[u-corr2-inject] sent: run fsbind #3 (table now FR + 3 dead = 4/4)"
        while [[ $(cmd_count "$iter_log") -lt 7 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_count "$iter_log" "[FSBIND] exiting epochs-held" 3 "$deadline" || exit 0
        # 8) legs (b)+(d): `run fsprobe` — HELLO sees sessions-full →
        #    sweep → exactly 3 reaps per provider (filereader's live
        #    lease stands) → fsprobe admitted.
        printf 'run fsprobe\n' >&8;  log "[u-corr2-inject] sent: run fsprobe (post-sweep admission)"
        while [[ $(cmd_count "$iter_log") -lt 8 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_marker "$iter_log" "[FSPROBE] done" "$deadline" || exit 0
        # 9) leg (d) again: refill 3 slots with dead fsbind leases,
        #    sweep #2 — filereader survives a second sweep.
        printf 'run fsbind\n' >&8;  log "[u-corr2-inject] sent: run fsbind #4 (round 2)"
        while [[ $(cmd_count "$iter_log") -lt 9 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_count "$iter_log" "[FSBIND] exiting epochs-held" 4 "$deadline" || exit 0
        printf 'run fsbind\n' >&8;  log "[u-corr2-inject] sent: run fsbind #5"
        while [[ $(cmd_count "$iter_log") -lt 10 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_count "$iter_log" "[FSBIND] exiting epochs-held" 5 "$deadline" || exit 0
        printf 'run fsbind\n' >&8;  log "[u-corr2-inject] sent: run fsbind #6 (4/4 again)"
        while [[ $(cmd_count "$iter_log") -lt 11 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_count "$iter_log" "[FSBIND] exiting epochs-held" 6 "$deadline" || exit 0
        printf 'run fsprobe\n' >&8;  log "[u-corr2-inject] sent: run fsprobe #2 (sweep 2; FR survives twice)"
        while [[ $(cmd_count "$iter_log") -lt 12 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_count "$iter_log" "[FSPROBE] done" 2 "$deadline" || exit 0
        # 9b) feat/user-elf-args: the argv/envp consumer. `export
        #    ECHO_V=lit` arms one envp slot so the child's
        #    `[ECHO] env[0]=…` line proves envp delivery, not just
        #    argv; `run echo a b` exits argc=3 — the exit-readback
        #    convention (the wait verdict carries it on the wire even
        #    on claimed-COM1 profiles). `run echo` alone then proves
        #    the argc=1 boundary and keeps the u10 runner coverage
        #    needle (`printf 'run echo\n'`) honest.
        printf 'export ECHO_V=lit\n' >&8;  log "[u-corr2-inject] sent: export ECHO_V=lit (envp stage)"
        while [[ $(cmd_count "$iter_log") -lt 13 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'run echo a b\n' >&8;  log "[u-corr2-inject] sent: run echo a b (argv/envp consumer)"
        while [[ $(cmd_count "$iter_log") -lt 14 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_marker "$iter_log" "exited code=3" "$deadline" || exit 0
        printf 'run echo\n' >&8;  log "[u-corr2-inject] sent: run echo (argc=1 boundary)"
        while [[ $(cmd_count "$iter_log") -lt 15 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_marker "$iter_log" "exited code=1" "$deadline" || exit 0
        # 10) honest close — release the epoch, park (not shutdown).
        printf 'quit\n' >&8;  log "[u-corr2-inject] sent: quit"
        wait_marker "$iter_log" "[SHELL] parked" "$deadline" || true
    ) &
    inject_pid=$!

    set +e
    timeout --foreground "${timeout_s}s" "$qemu_bin" "${qemu_args[@]}" >>"$iter_log" 2>&1
    status=$?
    set -e

    wait "$inject_pid" 2>/dev/null || true
    wait "$cat_pid" 2>/dev/null || true

    a_ok=0; r_ok=0; b_ok=0; v_ok=0; g_ok=0; c_ok=0; p_ok=0; x_ok=0; t_ok=0; m_ok=0; f_ok=0; e_ok=0; s_ok=0; q_ok=0; o_ok=0
    if [[ "$with_assistant" -eq 1 ]]; then
        scan_chain "A" "$i" "$iter_log" "${CHAIN_A[@]}" && a_ok=1 || true
    else
        scan_chain "A" "$i" "$iter_log" "${CHAIN_A_NOASSIST[@]}" && a_ok=1 || true
    fi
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
    scan_chain "M" "$i" "$iter_log" "${CHAIN_M[@]}" && m_ok=1 || true
    scan_chain "F" "$i" "$iter_log" "${CHAIN_F[@]}" && f_ok=1 || true
    scan_chain "E" "$i" "$iter_log" "${CHAIN_E[@]}" && e_ok=1 || true
    scan_chain "S" "$i" "$iter_log" "${CHAIN_S[@]}" && s_ok=1 || true
    scan_chain "Q" "$i" "$iter_log" "${CHAIN_Q[@]}" && q_ok=1 || true
    o_ok=0
    for pair in "${ORDER_PAIRS[@]}"; do
        scan_order_pair "$i" "$iter_log" "$pair" || o_ok=1
    done
    [[ "$o_ok" -eq 0 ]] && echo "iter${i}_order_pairs=all_honored" >> "$cmd_side" || true

    # Fail-pattern scan — absence matters as much as marker presence.
    # `reason=busy` is deliberately NOT a failure (epoch HELLOs retry
    # on busy by contract); `[PMPROBE] code=14` and the sweep's
    # `d3 session reaped` are the lane's own typed evidence.
    for failpat in "FAIL" "PANIC" "panic" "unhandled" "MISMATCH" "VBLK_LEGACY_MODE" "VFS_LEGACY_MODE" "VBLK_RDI_MISMATCH" "VFS_RDI_MISMATCH" "VFS_DDENV_FAIL" "SHELL_RDI_MISMATCH" "SHELL_DDENV_FAIL" "HELLO_RDI_MISMATCH" "PMPROBE_RDI_MISMATCH" "FSBIND_RDI_MISMATCH" "FSPROBE_RDI_MISMATCH" "not-a-domain-spawn" "spawn denied" "spawn deferred" "claim failed" "VBLK_DMA_DOMAIN_CREATE_FAILED" "VBLK_DDENV_FAIL" "reason=no-hello" "reason=no-session" "reason=malformed" "reason=fault" "reason=blk-lookup" "reason=blk-hello" "reason=mount" "reason=vfs-register" "WGT_REFUSED" "WGT_FAIL" "WGT_SKIP" "RDI_MISMATCH" "ddenv-not-claims-free" "reason=provider-absent" "reason=bind-refused" "reason=hello-refused" "reason=pm-absent" "ioport-enable" "irq4-bind" "irq4-ack" "rx-wait" "console-register" "shell-register" "console-absent" "console-hello" "door NOT armed" "door dead" "serving unregistered" "pm: door absent" "reason=sessions-full"; do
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

    # Corroboration detail: the wire bytes the script produced.
    for detail in "registered (virtio-blk, D3 provider)" "registered - VRD1FS ro" "registered - RAM arena rw" "[SHELL] ls ns=vfs" "[SHELL] ls ns=tmpfs" "[ECHO] argv[0]=echo argc=3" "[ECHO] env[0]=ECHO_V=lit" "[PMPROBE] run class=119 code=14" "[PMPROBE] kill class=119 code=14" "[PMPROBE] budget class=119 code=14" "pm epoch reclaimed dead-tid" "processes (pm door LIST):" "[FR] bound vfs=1 tmpfs=1" "epochs-held" "[FSBIND] bound vfs=1 tmpfs=1" "[FSBIND] exiting epochs-held" "[FSPROBE] bound vfs=1 tmpfs=1" "[VFS] d3 session reaped" "[TMPFS] d3 session reaped" "console epoch released" "platform claim minted" "irq4 fired" "rx drained n="; do
        line="$(grep -anF "$detail" "$iter_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done
    # Count-pinned evidence: the gate's forbidden replies (exactly 3),
    # the epoch reclaim (exactly 1), the sweep reaps (exactly 3 per
    # provider per round = 6 each — NEVER 8: filereader's live lease
    # survives both sweeps), fsbind exits (6), fsprobe admissions (2).
    echo "iter${i}_forbidden_count=$(grep -acF 'code=14' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pm_reclaim_count=$(grep -acF 'pm epoch reclaimed dead-tid' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_vfs_reap_count=$(grep -acF '[VFS] d3 session reaped' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_tmpfs_reap_count=$(grep -acF '[TMPFS] d3 session reaped' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_fsbind_exit_count=$(grep -acF '[FSBIND] exiting epochs-held' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_fsprobe_bound_count=$(grep -acF '[FSPROBE] bound vfs=1 tmpfs=1' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_fsprobe_done_count=$(grep -acF '[FSPROBE] done' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_fr_parked_count=$(grep -acF 'epochs-held vfs+tmpfs' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_sessions_full_count=$(grep -acF 'reason=sessions-full' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_spawned_run_count=$(grep -acF '[SPAWN] run ' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_band_reap_count=$(grep -acF '[SPAWN] reaped band' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_busy_err_count=$(grep -acF 'reason=busy' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pm_list_count=$(grep -acF 'processes (pm door LIST):' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_cmd_count=$(grep -acF '[SHELL] cmd=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_prompt_count=$(grep -acF 'veridian> ' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_rx_byte_count=$(grep -acF '[CONSOLE] rx byte=' "$iter_log" || true)" >> "$cmd_side"

    {
        echo "iter${i}_exit_status=$status"
        if [[ "$status" -eq 124 ]]; then
            echo "iter${i}_timeout_status=timed_out"
        else
            echo "iter${i}_timeout_status=not_timed_out"
        fi
        if [[ "$a_ok" -eq 1 && "$r_ok" -eq 1 && "$b_ok" -eq 1 && "$v_ok" -eq 1 && "$g_ok" -eq 1 && "$c_ok" -eq 1 && "$p_ok" -eq 1 && "$x_ok" -eq 1 && "$t_ok" -eq 1 && "$m_ok" -eq 1 && "$f_ok" -eq 1 && "$e_ok" -eq 1 && "$s_ok" -eq 1 && "$q_ok" -eq 1 && "$o_ok" -eq 0 ]]; then
            echo "iter${i}_marker_chains=all_present_in_order"
        else
            echo "iter${i}_marker_chains=BROKEN"
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status chains=$([[ $a_ok -eq 1 ]] && echo -n A || echo -n 'A!')$([[ $r_ok -eq 1 ]] && echo -n R || echo -n 'R!')$([[ $b_ok -eq 1 ]] && echo -n B || echo -n 'B!')$([[ $v_ok -eq 1 ]] && echo -n V || echo -n 'V!')$([[ $g_ok -eq 1 ]] && echo -n G || echo -n 'G!')$([[ $c_ok -eq 1 ]] && echo -n C || echo -n 'C!')$([[ $p_ok -eq 1 ]] && echo -n P || echo -n 'P!')$([[ $x_ok -eq 1 ]] && echo -n X || echo -n 'X!')$([[ $t_ok -eq 1 ]] && echo -n T || echo -n 'T!')$([[ $m_ok -eq 1 ]] && echo -n M || echo -n 'M!')$([[ $f_ok -eq 1 ]] && echo -n F || echo -n 'F!')$([[ $e_ok -eq 1 ]] && echo -n E || echo -n 'E!')$([[ $s_ok -eq 1 ]] && echo -n S || echo -n 'S!')$([[ $o_ok -eq 0 ]] && echo -n O || echo -n 'O!') log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    if [[ "$status" -ne 0 && "$status" -ne 124 && "$overall_status" -eq 0 ]]; then
        overall_status="$status"
    fi
done

{
    echo "timestamp_end=$(date -Iseconds)"
    echo "exit_status=$overall_status"
} >> "$cmd_side"

log "[DONE] sidecar=$cmd_side"
exit "$overall_status"
