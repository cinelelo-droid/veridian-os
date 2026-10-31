#!/usr/bin/env bash
# run-u24-tcg.sh — Track U.24 TCG leg: the Phase-8 demand-paging
# validation (A-U24-P8ARM) carrying the SAME fault-forward race
# U.22 fixed in Phase-5 — closed here with the identical arm-badge
# shape. The leg's ordering was `tcb_start` -> `print` -> `recv_word`:
# a kernel fault-forward only delivers to an ARMED receiver — on
# SendResult::Blocked (no thread blocked on the handler endpoint)
# the forward is popped and the faulting TCB parks `Faulted`
# (F-IPC-1-7). The child's #PF could therefore fire while the parent
# was still inside the busy-contended door-print between tcb_start
# and recv_word — the forward dropped, the child parked Faulted, and
# init's blocking recv_word waited forever (the U.22 wedge, verbatim:
# `Test thread started` -> `Reading` -> `#PF-EMERG` -> silence).
#
# THE FIX UNDER TEST: the parent posts an arm badge
# `sys_signal(CPTR_P8_NOTIFICATION, 0x1)` BEFORE `tcb_start`
# (notification bits latch until consumed), and
# `demand_test_thread_entry` sys_waits that badge + yield_now()s once
# before its faulting read — the child's wait->yield->door-print path
# can no longer outrun the parent's tcb_start->recv_word boundary.
# CPTR_P8_NOTIFICATION is the leg's own notification object (retyped
# before the mint), the badge is a payload bit on it — zero wire
# changes (`shared/` byte-identical). The sibling window at 3100
# (P8_INIT_IMAGE_FRAME_BASE) is minted + revoked exactly as before.
#
# THE CLAIM THIS RUNNER PROVES: the Phase-8 leg runs end-to-end to
# its verbatim verdict under the armed ordering — the `[init] Test
# thread started. Waiting for Page Fault...` print (now posted before
# the badge + tcb_start) deterministically precedes the child's
# `[init-demand-test] Reading...`, the fault -> frame -> resume ->
# success roundtrip lands in order, and `[init-tx] sender online`
# prints strictly post-everything (ANY validation's `false` parks
# init in `loop { yield_now() }` and the marker never lands). The
# Phase-5 sibling leg (U.22's own arm-badge fix) must still pass in
# the same boot, and the scripted `run fetch` post-revoke proof on
# pool band-0 (3760..3792, minted over the freed 3700..3768 tail)
# closes the session.
#
# THE INJECTION CHOREOGRAPHY (marker/cmd-gated, never wall-clock):
#   1. `[CONSOLE] irq4 armed` -> one LF for the console evidence
#      client (its READ poll closes the epoch fast).
#   2. `[SHELL] prompt up` AND `[SPAWN] registered as pm` -> the
#      shell owns its epoch; the pm door is published.
#   3. `[init-tx] sender online` — the strict post-everything gate:
#      `sender_loop` calls validate_demand_paging() then
#      validate_vm_pager_exception_ipc() then Phases 1/2/console —
#      ANY failure parks init in `loop { yield_now() }`, so
#      `sender online` only prints once every validation returned
#      true AND Phase-5's cleanup ran (tcb_delete, the three
#      cnode_revokes, revoke_init_image_frames over 3700..3768).
#      Gating the `run` on it — not on the Phase-5 success line —
#      keeps the scripted spawn provably post-revoke (a `run`
#      injected mid-window would legitimately take the typed
#      refusal — the honest bound this runner documents).
#   4. `run fetch` -> `[SPAWN] run fetch -> band 0` -> `[FETCH] alive`
#      -> `[FETCH] exit` — band-0 minted over the freed window tail.
#   5. `ps` -> `spawn bands used=` row -> `quit` -> `[SHELL] parked`
#      -> QEMU killed by serial-path match (designed early exit —
#      the evidence is complete at parked; the external timeout is
#      the runaway bound only).
# Initramfs: registry + virtio_blk_driver + vfs_server + console +
# tmpfs + shell + fetch (assistant unstaged by default — its ~1.2-MB
# model leg is irrelevant to the leg under test; --assistant opts it
# back in). The D1 image is the base VRD1FS set (hello.txt is
# fetch's operand).
# TCG only: no KVM claims, no hardware claims.
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

build_mode="release"
memory_mib=256
smp=1
timeout_s=1200
repeat_n=1
kernel_features="r02b-i1-logical-topology,pci-program,iommu-program-confirm"
init_features="blk-conf-profile"
with_registry=1
with_assistant=0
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
  tools/run-u24-tcg.sh [options]

Options:
  --features FEATURES   Kernel features (default:
                        r02b-i1-logical-topology,pci-program,iommu-program-confirm
                        — the P26-R6 milestone triple)
  --init-features F     init-crate features (default: blk-conf-profile —
                        suppresses the svc revoke-under-service choreo so
                        blk/console claims stay live for the session)
  --no-registry         Do not stage registry.elf (breaks the run —
                        every domain's name publishes through it)
  --assistant           Also stage assistant.elf + model.gguf (default:
                        off — the u24 leg's surface doesn't touch it;
                        staging adds ~10 min of TCG model work)
  --intremap 0|1        Pass intremap=on to intel-iommu (default: 1)
  --smp N               QEMU -smp N (default: 1 — TCG cannot do SMP>1)
  --repeat N            Number of boot iterations (default: 1)
  --timeout SECONDS     External timeout per iteration (default: 1200)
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
        --assistant) with_assistant=1; shift ;;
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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/u24-tcg.log"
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
    log "=   VeridianOS U.24 P8-ARM Phase-8 TCG Builder              ="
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

    # Initramfs: the U.5 fabric + U.6's tmpfs service domain + the
    # `fetch` program staged as `user-fetch.elf` — the pm door's RUN
    # resolves `user-<name>.elf` only (M-U-1a program-manifest bound);
    # the scripted `run fetch` is the post-revoke band-0 mint proof.
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-u24-stage.XXXXXX)"
    else
        mkdir -p "$stage"
    fi

    local tar_entries=()
    # wave-a-c3: the bootcheck domain owns the in-image evidence gauntlet
    # (`[init-tx] sender online` et al. now print from `bootcheck.elf`) —
    # stage it so the chain keeps its gate. Tar order is irrelevant: init's
    # DRIVER_DOMAINS loop walks the table, whose bootcheck spec sits last.
    for member in virtio_blk_driver vfs_server console tmpfs shell fetch bootcheck pm; do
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
        local member_name="$member.elf"
        [[ "$member" == "fetch" ]] && member_name="user-fetch.elf"
        cp "$cargo_target/x86_64-unknown-none/release/$crate" "$stage/$member_name"
        tar_entries+=("$member_name")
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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-u24.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-u24.XXXXXX.fd)"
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

# The base VRD1FS D1 image — hello.txt is fetch's operand; no model
# or extra fixtures (assistant unstaged by default). Unique image
# name per invocation — a write lock left by a killed QEMU makes a
# reused path refuse the -device attach.
blk_disk="/tmp/u24-disks/u24_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/u24_d1.img"
mkdir -p "$(dirname "$blk_disk")"
python3 tools/build_d1_disk.py "$blk_disk"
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
    echo "script=LF for console evidence client at 'irq4 armed'; then prompt+pm-gated; then the '[init-tx] sender online' gate — sender_loop's strict post-everything marker: the ARMED Phase-8 demand-paging leg (arm badge 0x1 on CPTR_P8_NOTIFICATION posted before tcb_start, child waits+yields before the faulting read; transient init-image window minted at P8_INIT_IMAGE_FRAME_BASE=3100) + Phase-5 vm-pager exception-IPC + Phases 1/2/console must all have returned true or init parks in loop { yield_now() } and the marker never lands; then 'run fetch' -> '[SPAWN] run fetch -> band 0' -> '[FETCH] alive' -> '[FETCH] exit' — pool band-0 (3760..3792) minted over the revoked Phase-5 window's tail 3760..3768; 'ps' reads 'spawn bands used='; 'quit' -> '[SHELL] parked' -> QEMU killed by serial-path match (designed early exit — evidence complete at parked; timeout is the runaway bound only)"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for Track U.24 — the Phase-8 demand-paging leg carrying the same latent fault-forward race U.22 fixed in Phase-5 (tcb_start -> print -> recv_word ordering: an unarmed receiver drops the #PF forward, F-IPC-1-7, and init wedges on recv_word): closed with the identical arm-badge shape — sys_signal(CPTR_P8_NOTIFICATION,0x1) posted BEFORE tcb_start + the child sys_waits the badge and yield_now()s once before its faulting read — no wire changes, TCG-only, not hardware, not a performance claim"
} > "$cmd_side"

# ── Ordered marker chains ────────────────────────────────────────────
# CHAIN_A is the kernel-boot + init program-order spine through the
# DRIVER_DOMAINS spawns in table order: vblk → (assistant, if staged)
# → vfs → console → shell → the pm door arm + registry publish.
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
    "blk' plumbed"
    "[init-svc] svc choreo suppressed"
)
if [[ "$with_assistant" -eq 1 ]]; then
    CHAIN_A+=("assistant.elf" "[loader] memory grant provisioned bytes=" "assistant' plumbed")
fi
CHAIN_A+=(
    "domain 'vfs_server.elf"
    "vfs' plumbed"
    "console.elf"
    "console' plumbed"
    "tmpfs.elf"
    "tmpfs' plumbed"
    "shell.elf"
    # `domain service '<name>' plumbed` is three serial writes
    # (prefix, name, tail) — COM1 interleave can split at either
    # boundary (observed: `domain service '`|`vfs' plumbed`), so the
    # `name' plumbed` tail substring is the marker family throughout.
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
# CHAIN_G: the assistant's staging + evidence legs — only chained when
# --assistant staged it.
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
# CHAIN_P5: THE LEG — the ARMED Phase-8 demand-paging leg (sibling
# window at 3100, arm badge posted pre-tcb_start) runs first: the
# parent's `Test thread started` print is now emitted BEFORE the
# badge post + tcb_start, so it deterministically precedes the
# child's `Reading` print (the child's sys_wait consumes the latched
# badge then yields once — its faulting read can no longer fire into
# an unarmed recv_word). Then the revived Phase-5 leg mints the
# transient window at 3700..3768, drives the fault → pager-endpoint →
# resume roundtrip, and revokes the window in cleanup; `[init] ---
# Phase 1` prints only after the validator returned true, and
# `[init-tx] sender online` only after every later validation did —
# a parked init breaks the chain honestly at whichever marker never
# lands.
CHAIN_P5=(
    "[init] --- Phase 8: Demand Paging & VM Pager ---"
    "[init] Test thread started. Waiting for Page Fault..."
    "[init-demand-test] Reading from unmapped address 0x5000_0000..."
    "[init] ✓ Received Page Fault (#PF) at address:"
    "[init] Frame mapped successfully. Resuming test thread..."
    "[init] Waiting for test thread success signal..."
    "[init-demand-test] Magic value verified! Signaling success..."
    "[init] ✓ Demand Paging validation successful!"
    "[init] --- Phase 5: VM Pager & Exception IPC ---"
    "[init] Test thread started. Waiting for Page Fault via Exception IPC..."
    "[init-pager-test] Reading from unmapped address 0x5000_0000..."
    "[init] ✓ Received VM Pager Exception IPC Page Fault!"
    "[init] Frame mapped successfully. Resuming test thread via tcb_fault_reply..."
    "[init-pager-test] Magic value verified! Signaling success..."
    "[init] ✓ VM Pager Exception IPC validation successful!"
    "[init] --- Phase 1: User-Space PS/2 Keyboard Driver ---"
    "[init-tx] sender online"
)
# CHAIN_S: the shell domain — prompt → the scripted command stream →
# parked. scan_chain takes each marker's FIRST occurrence, so only the
# unique verbs chain here.
CHAIN_S=(
    "[SHELL] SHELL_RDI_MATCH rdi="
    "[SHELL] SHELL_DDENV_CORROBORATED devices=0"
    "[SHELL] shell registered"
    "[SHELL] console door="
    "[SHELL] console hello ack ver=1"
    "[SHELL] prompt up"
    "[SHELL] cmd=run"
    "[SHELL] cmd=ps"
    "[SHELL] cmd=quit"
    "[SHELL] parked"
)
# CHAIN_D1: the post-revoke proof — `run fetch` mints pool band-0
# (cnode 3760, tcb 3761, anchor 3762, stage 3763..3791 — overlapping
# the revoked window's 3760..3768 tail), fetch runs its vfs read path
# and exits, then `ps` reports the band table row.
CHAIN_D1=(
    "[SHELL] cmd=run"
    # init's pm-door print lands before the shell's `spawned` reply —
    # the door mints the band before it ACKs, and fetch's own first
    # print can beat the reply's console delivery (`spawned fetch
    # pid=` stays a detail marker, never a chain position).
    "[SPAWN] run fetch -> band 0"
    "[FETCH] alive"
    "[FETCH] exit"
    "[SHELL] cmd=ps"
    "spawn bands used="
)

# Causality edges — the u24 legs' load-bearing order: the revived
# leg's own verdict precedes its Phase-1 successor banner (which is
# itself strictly post-revoke), the post-revoke `run fetch` band-0
# mint precedes fetch's alive/exit, and quit precedes parked.
ORDER_PAIRS=(
    "[CONSOLE] irq4 armed|[CONSOLE] irq4 fired"
    "[CONSOLE] close ack|[SHELL] console hello ack ver=1"
    "[SHELL] prompt up|[SHELL] cmd=run"
    "[D3] blk provider registered|[VFS] blk provider endpoint ok"
    "[SPAWN] door thread armed|[SPAWN] registered as pm"
    "[TMPFS] serving door=97|[SHELL] cmd=run"
    # THE U.24 pair — under the arm badge the parent's start print
    # (emitted before badge post + tcb_start) ALWAYS precedes the
    # child's Reading print; pre-fix this ordering was a scheduling
    # lottery (the child could win and fire its #PF into the unarmed
    # recv_word -> F-IPC-1-7 drop -> wedge).
    "[init] Test thread started. Waiting for Page Fault...|[init-demand-test] Reading from unmapped address 0x5000_0000..."
    # demand-paging's window (3100) freed before the vm-pager leg mints.
    "[init] ✓ Demand Paging validation successful!|[init] --- Phase 5: VM Pager & Exception IPC ---"
    # THE pair — the revived leg's verdict precedes the band-0 mint
    # over its freed window tail (revoke precedes spawn by
    # construction: `sender online` gates the injection).
    "[init] ✓ VM Pager Exception IPC validation successful!|[SPAWN] run fetch -> band 0"
    "[init] ✓ VM Pager Exception IPC validation successful!|[init] --- Phase 1: User-Space PS/2 Keyboard Driver ---"
    "[init] --- Phase 1: User-Space PS/2 Keyboard Driver ---|[init-tx] sender online"
    "[SPAWN] run fetch -> band 0|[FETCH] alive"
    "[FETCH] alive|[FETCH] exit"
    "[FETCH] exit|[SHELL] cmd=ps"
    "spawn bands used=|[SHELL] cmd=quit"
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
    log "[u24-inject] sent: $cmd"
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
            log "[u24-inject] fed LF to console evidence client (its READ poll closes the epoch fast)"
        fi
        # 2) the shell owns the epoch once the first prompt is up.
        wait_marker "$iter_log" "[SHELL] prompt up" "$deadline" || exit 0
        wait_marker "$iter_log" "[SPAWN] registered as pm" "$deadline" || exit 0
        # 3) THE gate — `[init-tx] sender online` prints only after
        #    every sender_loop validation returned true, including
        #    Phase-5 AND its cleanup revokes. A dead leg (the U8..U19
        #    shape) parks init before it and this wait simply
        #    expires: timeout + broken chains — never a fake pass.
        wait_marker "$iter_log" "[init-tx] sender online" "$deadline" || exit 0
        # 4) the post-revoke proof: band-0 mints over the freed
        #    window tail — a leak takes the typed refusal instead.
        send 1 'run fetch'
        wait_marker "$iter_log" "[FETCH] exit" "$deadline" || true
        # 5) the band table readout, then park — evidence complete.
        send 2 'ps'
        send 3 'quit'
        wait_marker "$iter_log" "[SHELL] parked" "$deadline" || true
        # Designed early exit: kill QEMU by its unique serial-path
        # match — the full session would idle to the outer timeout
        # with nothing left to prove.
        sleep 2
        pkill -f "path=$serial_base" 2>/dev/null || true
    ) &
    inject_pid=$!

    set +e
    timeout --foreground "${timeout_s}s" "$qemu_bin" "${qemu_args[@]}" >>"$iter_log" 2>&1
    status=$?
    set -e

    wait "$inject_pid" 2>/dev/null || true
    wait "$cat_pid" 2>/dev/null || true

    a_ok=0; r_ok=0; b_ok=0; v_ok=0; g_ok=0; c_ok=0; p_ok=0; x_ok=0; t_ok=0; s_ok=0; p5_ok=0; d1_ok=0; o_ok=0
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
    scan_chain "P5" "$i" "$iter_log" "${CHAIN_P5[@]}" && p5_ok=1 || true
    scan_chain "S" "$i" "$iter_log" "${CHAIN_S[@]}" && s_ok=1 || true
    scan_chain "D1" "$i" "$iter_log" "${CHAIN_D1[@]}" && d1_ok=1 || true
    o_ok=0
    for pair in "${ORDER_PAIRS[@]}"; do
        scan_order_pair "$i" "$iter_log" "$pair" || o_ok=1
    done
    [[ "$o_ok" -eq 0 ]] && echo "iter${i}_order_pairs=all_honored" >> "$cmd_side" || true

    # Fail-pattern scan — absence matters as much as marker presence.
    # `VM Pager: failed` is the U8..U19 death signature and is a hard
    # failure here. `reason=busy` is deliberately NOT a failure — the
    # shell's epoch HELLOs retry on busy by contract. Same for the
    # assistant's own typed-ERR evidence legs when --assistant is on.
    # `reason=no-hello` stays out of the fail set — a client probing
    # the door before its epoch's HELLO is the u20-passing-log's own
    # transient, not a defect.
    for failpat in "FAIL" "PANIC" "panic" "unhandled" "MISMATCH" "VM Pager: failed" "VM Pager: expected" "VM Pager: unexpected" "VM Pager: received incorrect" "demand paging: failed" "demand paging: expected" "demand paging: unexpected" "demand paging: received incorrect" "demand paging: fault message recv error" "demand paging: failed to arm" "Magic value mismatch" "VBLK_LEGACY_MODE" "VFS_LEGACY_MODE" "VBLK_RDI_MISMATCH" "VFS_RDI_MISMATCH" "VFS_DDENV_FAIL" "SHELL_RDI_MISMATCH" "SHELL_DDENV_FAIL" "HELLO_RDI_MISMATCH" "not-a-domain-spawn" "spawn denied" "spawn deferred" "claim failed" "VBLK_DMA_DOMAIN_CREATE_FAILED" "VBLK_DDENV_FAIL" "reason=fault" "reason=blk-lookup" "reason=blk-hello" "reason=mount" "reason=vfs-register" "WGT_REFUSED" "WGT_FAIL" "WGT_SKIP" "RDI_MISMATCH" "ddenv-not-claims-free" "ioport-enable" "irq4-bind" "irq4-ack" "rx-wait" "console-register" "shell-register" "console-absent" "console-hello" "door NOT armed" "door dead" "serving unregistered" "pm: door absent" "run fetch:"; do
        # The log goes binary once real file bytes hit the wire
        # (grep -a), and a hit is only a failure when it is neither
        # an orphan self-heal reply (op=ffffffffffffffff) nor a
        # domain's own typed-ERR evidence leg (paired `leg ...: PASS`).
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

    # Corroboration detail — the legs' verbatim anatomy: the armed
    # Phase-8 leg's badge->start->fault->frame->resume->success
    # roundtrip on the 3100 window, the sibling Phase-5 leg on
    # 3700..3768, the band-0 mint over the freed tail, parked shell.
    for detail in "[init] --- Phase 8: Demand Paging & VM Pager ---" "[init] Test thread started. Waiting for Page Fault..." "[init-demand-test] Reading from unmapped address 0x5000_0000..." "[init] ✓ Received Page Fault (#PF) at address:" "[init] Frame mapped successfully. Resuming test thread..." "[init] Waiting for test thread success signal..." "[init-demand-test] Magic value verified! Signaling success..." "[init] ✓ Demand Paging validation successful!" "[init] --- Phase 5: VM Pager & Exception IPC ---" "[init] Test thread started. Waiting for Page Fault via Exception IPC..." "[init-pager-test] Reading from unmapped address 0x5000_0000..." "[init] ✓ Received VM Pager Exception IPC Page Fault!" "Fault Address: 1342177280" "[init] Frame mapped successfully. Resuming test thread via tcb_fault_reply..." "[init] Waiting for test thread success signal..." "[init-pager-test] Magic value verified! Signaling success..." "[init] ✓ VM Pager Exception IPC validation successful!" "[init-tx] sender online" "spawned fetch pid=" "[SPAWN] run fetch -> band 0" "[FETCH] alive" "[FETCH] domain-arm corroborated" "VERIDIAN-D1-FILE-CONTENT-0" "[FETCH] done" "[FETCH] exit" "spawn bands used=" "region=3760" "[SHELL] parked" "[init] ✓ Demand Paging validation successful!"; do
        line="$(grep -anF -- "$detail" "$iter_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done
    # Count-pinned legs — each phase marker must fire exactly once
    # (neither leg is a retry loop), the fetch roundtrip exactly
    # once, and the wedge-class failure strings must be absent.
    echo "iter${i}_demand_phase_count=$(grep -acF 'Phase 8: Demand Paging' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_demand_success_count=$(grep -acF 'Demand Paging validation successful' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_demand_failed_count=$(grep -acF 'demand paging: ' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_demand_fault_count=$(grep -acF 'Received Page Fault (#PF) at address' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_demand_reading_count=$(grep -acF 'init-demand-test] Reading' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pager_phase_count=$(grep -acF 'Phase 5: VM Pager' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pager_success_count=$(grep -acF 'VM Pager Exception IPC validation successful' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pager_failed_count=$(grep -acF 'VM Pager: failed' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pager_fault_count=$(grep -acF 'Received VM Pager Exception IPC Page Fault' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_fetch_exit_count=$(grep -acF '[FETCH] exit' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_spawn_band0_count=$(grep -acF 'run fetch -> band 0' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_cmd_count=$(grep -acF '[SHELL] cmd=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_prompt_count=$(grep -acF 'veridian> ' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_rx_byte_count=$(grep -acF '[CONSOLE] rx byte=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_busy_err_count=$(grep -acF 'reason=busy' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_tmpfs_serving_count=$(grep -acF '[TMPFS] serving door=97' "$iter_log" || true)" >> "$cmd_side"

    {
        echo "iter${i}_exit_status=$status"
        if [[ "$status" -eq 124 ]]; then
            echo "iter${i}_timeout_status=timed_out"
        elif grep -aqF '[SHELL] parked' "$iter_log"; then
            echo "iter${i}_timeout_status=early_exit_by_design (parked -> QEMU killed; timeout is the runaway bound only)"
        else
            echo "iter${i}_timeout_status=not_timed_out"
        fi
        if [[ "$a_ok" -eq 1 && "$r_ok" -eq 1 && "$b_ok" -eq 1 && "$v_ok" -eq 1 && "$g_ok" -eq 1 && "$c_ok" -eq 1 && "$p_ok" -eq 1 && "$x_ok" -eq 1 && "$t_ok" -eq 1 && "$p5_ok" -eq 1 && "$s_ok" -eq 1 && "$d1_ok" -eq 1 && "$o_ok" -eq 0 ]]; then
            echo "iter${i}_marker_chains=all_present_in_order"
        else
            echo "iter${i}_marker_chains=BROKEN"
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status chains=$([[ $a_ok -eq 1 ]] && echo -n A || echo -n 'A!')$([[ $r_ok -eq 1 ]] && echo -n R || echo -n 'R!')$([[ $b_ok -eq 1 ]] && echo -n B || echo -n 'B!')$([[ $v_ok -eq 1 ]] && echo -n V || echo -n 'V!')$([[ $g_ok -eq 1 ]] && echo -n G || echo -n 'G!')$([[ $c_ok -eq 1 ]] && echo -n C || echo -n 'C!')$([[ $p_ok -eq 1 ]] && echo -n P || echo -n 'P!')$([[ $x_ok -eq 1 ]] && echo -n X || echo -n 'X!')$([[ $t_ok -eq 1 ]] && echo -n T || echo -n 'T!')$([[ $p5_ok -eq 1 ]] && echo -n P5 || echo -n 'P5!')$([[ $s_ok -eq 1 ]] && echo -n S || echo -n 'S!')$([[ $d1_ok -eq 1 ]] && echo -n D1 || echo -n 'D1!')$([[ $o_ok -eq 0 ]] && echo -n O || echo -n 'O!') log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    # 143 (SIGTERM from the designed early exit) is a valid outcome —
    # only a non-124/non-143 nonzero status folds into the verdict.
    if [[ "$status" -ne 0 && "$status" -ne 124 && "$status" -ne 143 && "$overall_status" -eq 0 ]]; then
        overall_status="$status"
    fi
done

{
    echo "timestamp_end=$(date -Iseconds)"
    echo "exit_status=$overall_status"
} >> "$cmd_side"

log "[DONE] sidecar=$cmd_side"
