#!/usr/bin/env bash
# run-e2e-shell-lifecycle.sh — e2e-shell-lifecycle lane: the Track-U
# scripted smoke's axes pushed past their single-shot shape under real
# use. Same manifest-driven image + COM1-FIFO injection machinery as
# run-userland-tcg.sh; the injected session is the stress sequence in
# docs/tracku/E2E_SHELL_LIFECYCLE.md:
#   spawn/exit churn (run bye x8) -> same-program concurrency +
#   kill + band reuse (run hello xN) -> full-house pool exhaustion +
#   kill -> recovery -> dead-leaseholder fs wedge (filereader live +
#   fsbind x3 dead) -> tmpfs slot exhaustion + reuse -> typed refusals
#   -> `;` burst -> dead pm-epoch wedge (pmprobe) -> quit.
# Defect class it corners: dead holders leaking the pm door epoch
# (`pm: door absent or epoch busy` forever) and the vfs/tmpfs session
# tables (`sessions-full` forever). Pre-heal the wedge markers are the
# evidence; post-heal `session reaped`/`epoch reclaimed` are.

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

manifest_path="${USERLAND_MANIFEST:-manifest/userland.toml}"
build_mode="release"
memory_mib=256
smp=1
timeout_s=1500
repeat_n=1
kernel_features="r02b-i1-logical-topology,pci-program,iommu-program-confirm"
init_features="blk-conf-profile"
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
  tools/run-userland-tcg.sh [options]

Options:
  --manifest PATH       Composition manifest (default:
                        manifest/userland.toml — the declared member
                        roster; --manifest switches the whole image)
  --features FEATURES   Kernel features (default:
                        r02b-i1-logical-topology,pci-program,iommu-program-confirm
                        — the P26-R6 milestone triple)
  --init-features F     init-crate features (default: blk-conf-profile —
                        suppresses the svc revoke-under-service choreo so
                        blk/console claims stay live for the session)
  --no-assistant        Do not stage the optional `assistant` member +
                        model.gguf — `run ask` then reports the typed
                        assistant-absent leg (still honest evidence)
  --intremap 0|1        Pass intremap=on to intel-iommu (default: 1)
  --smp N               QEMU -smp N (default: 1 — TCG cannot do SMP>1)
  --repeat N            Number of boot iterations (default: 1)
  --timeout SECONDS     External timeout per iteration (default: 1500 —
                        the assistant's ~150k-word staging leg is slow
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
        --manifest) manifest_path="${2:?}"; shift 2 ;;
        --features) kernel_features="${2:?}"; shift 2 ;;
        --init-features) init_features="${2:?}"; shift 2 ;;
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
[[ -f "$manifest_path" ]] || die "manifest not found: $manifest_path"

if [[ -n "$run_root" ]]; then
    mkdir -p "$run_root"/{logs,esp,ovmf,serial,disks}
    [[ -n "$esp_dir" ]] || esp_dir="$run_root/esp"
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-u7-userland-tcg.log"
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

# ── Manifest-driven staging ──────────────────────────────────────────
# The tar member list is READ from the manifest, not declared here —
# `manifest.py members` emits name|kind|elf|package|run|features|
# optional per member; the loop builds each package and stages it
# under its declared elf name. `optional = "yes"` members skipped by
# a profile flag (assistant) drop out without breaking the wire.
manifest_rows=()
while IFS='|' read -r m_name m_kind m_elf m_package m_run m_features m_optional; do
    manifest_rows+=("$m_name|$m_kind|$m_elf|$m_package|$m_run|$m_features|$m_optional")
done < <(python3 tools/manifest.py members)
[[ "${#manifest_rows[@]}" -gt 0 ]] || die "manifest declared no members: $manifest_path"
log "[MANIFEST] $manifest_path declares ${#manifest_rows[@]} members"
tar_entries=()

build_disk() {
    local features="$1"
    local cargo_target="${CARGO_TARGET_DIR:-$project_root/target}"

    log "=================================================="
    log "=   VeridianOS U.7 userland TCG Builder (manifest)      ="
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

    # Initramfs: every declared member — services boot-spawn off
    # DRIVER_DOMAINS / the registry probe; programs stage as
    # `user-*.elf` DATA members under M-U-1a's operand bound (the
    # static loop never spawns them; only the pm door's RUN resolves
    # `user-<name>.elf`).
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-u7-stage.XXXXXX)"
    else
        mkdir -p "$stage"
    fi

    tar_entries=()
    local row m_name m_kind m_elf m_package m_run m_features m_optional
    for row in "${manifest_rows[@]}"; do
        IFS='|' read -r m_name m_kind m_elf m_package m_run m_features m_optional <<< "$row"
        [[ "$m_kind" == "init" ]] && continue   # ESP-staged, not a tar member
        if [[ "$m_optional" == "yes" && "$m_name" == "assistant" && "$with_assistant" -eq 0 ]]; then
            log "[BUILD] optional member skipped: $m_name"
            continue
        fi
        local feat_args=()
        [[ -n "$m_features" ]] && feat_args+=(--features "$m_features")
        # wave-a-c3: r01c2-runtime moved to the bootcheck crate — forward
        # it when it arrived as an init feature (init keeps the flag as
        # a no-op for run-script parity).
        [[ "$m_package" == "bootcheck" && ",$init_features," == *",r01c2-runtime,"* ]] \
            && feat_args+=(--features r01c2-runtime)
        with_rustflags "$AGENT_RUSTFLAGS" \
            cargo build -p "$m_package" --target x86_64-unknown-none --release "${feat_args[@]}"
        cp "$cargo_target/x86_64-unknown-none/release/$m_package" "$stage/$m_elf"
        tar_entries+=("$m_elf")
        log "[BUILD] staged $m_elf <- package $m_package (kind=$m_kind)"
    done

    (cd "$stage" && tar --format=ustar -cf initramfs.tar "${tar_entries[@]}")

    local target_dir="$cargo_target/x86_64-unknown-none/${build_mode}"
    local uefi_dir="$cargo_target/x86_64-unknown-uefi/${build_mode}"

    local kernel_elf="${target_dir}/veridian-kernel"
    local kernel_bin="${target_dir}/veridian-kernel.bin"
    local objcopy
    objcopy="$(command -v llvm-objcopy || command -v objcopy)"
    "$objcopy" -O binary "$kernel_elf" "$kernel_bin"

    mkdir -p "$esp_dir/EFI/BOOT" "$esp_dir/EFI/veridian"
    cp "${uefi_dir}/veridian-bootloader.efi" "$esp_dir/EFI/BOOT/BOOTX64.EFI"
    cp "$kernel_bin" "$esp_dir/EFI/veridian/kernel.bin"
    cp "${target_dir}/init" "$esp_dir/EFI/veridian/init.elf"
    cp "$stage/initramfs.tar" "$esp_dir/EFI/veridian/initramfs.tar"
    log "[BUILD] esp staged: BOOTX64.EFI kernel.bin init.elf initramfs.tar (${#tar_entries[@]} members)"
}

find_ovmf_args() {
    local ovmf_vars_runtime
    if [[ -n "$run_root" ]]; then
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-u7.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-u7.XXXXXX.fd)"
    fi
    local code="" vars=""
    for candidate in /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd; do
        [[ -f "$candidate" ]] && code="$candidate" && break
    done
    for candidate in /usr/share/OVMF/OVMF_VARS_4M.fd /usr/share/OVMF_VARS.fd; do
        [[ -f "$candidate" ]] && vars="$candidate" && break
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
# assistant the plain VRD1FS disk still feeds ls/cat/fetch.
blk_disk="/tmp/u7-disks/u7_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/u7_d1.img"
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
log "[QEMU] log=$log_path serial_pipe=$serial_base timeout=${timeout_s}s features=$kernel_features smp=$smp repeat=$repeat_n assistant=$with_assistant manifest=$manifest_path"

cmd_side="${log_path%.log}.cmd.txt"
cpu_model="$(lscpu 2>/dev/null | sed -n 's/^Model name:[[:space:]]*//p' | head -n 1)"
load_avg="$(uptime 2>/dev/null)"
{
    echo "timestamp_start=$(date -Iseconds)"
    echo "manifest=$manifest_path"
    echo "features=$kernel_features"
    echo "init_features=${init_features:-<default>}"
    echo "smp=$smp"
    echo "timeout_s=$timeout_s"
    echo "repeat=$repeat_n"
    echo "qemu_version=$("$qemu_bin" --version | head -n 1)"
    echo "iommu_device=$iommu_device"
    echo "serial_backend=-chardev pipe,id=com1,path=$serial_base (-serial chardev:com1); guest RX scripted via ${serial_base}.in, guest TX drained from ${serial_base}.out"
    echo "script=LF for console client; then A..K stress: churn x8, concurrent hello, pool fill+recover, fsbind x3 dead-lease wedge, tmpfs slot loop, refusals, ; burst, pmprobe dead-epoch wedge, quit"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for the e2e-shell-lifecycle lane — stress of the interactive shell + process lifecycle under real use — not hardware, not a performance claim"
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
    "console.elf"
    "'console' plumbed"
    "tmpfs.elf'..."
    "'tmpfs' plumbed"
    "shell.elf'..."
    "'shell' plumbed"
    "[SPAWN] door thread armed"
    "[SPAWN] registered as pm"
)
# CHAIN_BC: the A-c1 bootcheck skeleton — the spawn-last DRIVER_DOMAINS
# spec (table END after shell). Its `[bootcheck] up` print races the
# pm-door arm, so it is a presence check of its own, not a CHAIN_A
# ordering member.
CHAIN_BC=(
    "[bootcheck] up"
    # F-E2E-SH-3 regression marker: the Part-4 leg's non-owner arm —
    # a declared-window retype by a caller that holds no ownership
    # must refuse; the healed leg asserts exactly that verdict.
    "[init] ✓ declared-device retype refused without ownership"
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
# CHAIN_G: the assistant's staging + evidence legs — the staged model
# is whatever the D1 image carries (stories260k today); the demo never
# asserts a model, the chain asserts the staging wire.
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
# CHAIN_S: the shell's scripted session — first occurrences only, so
# the repeated verbs chain as their first dispatch (`cmd=run` = run
# fetch, `cmd=ps`/`cmd=write`/`cmd=cat` = the U7 sequence's, `cmd=ask`
# = the shell-side ASSIST leg, `cmd=kill` = the lifecycle leg).
CHAIN_S=(
    "[SHELL] SHELL_RDI_MATCH rdi="
    "[SHELL] SHELL_DDENV_CORROBORATED devices=0"
    "[SHELL] shell registered"
    "[SHELL] console door="
    "[SHELL] console hello ack ver=1"
    "[SHELL] prompt up"
    "[SHELL] cmd=help"
    "[SHELL] cmd=ls"
    "[SHELL] cmd=cat"
    "[SHELL] cmd=run"
    "[SHELL] cmd=ask"
    "[SHELL] cmd=ps"
    "[SHELL] cmd=write"
    "[SHELL] cmd=kill"
    "[SHELL] cmd=quit"
    "[SHELL] parked"
)
# CHAIN_D1: user/fetch — the spawned vfs client: corroborate → bind
# vfs epoch → OPEN/READ/NEXT hello.txt → CLOSE → provenance marker →
# SYS_PROCESS_EXIT. The verbatim content is detail-scanned, not
# chained: the D1 mount probe prints the same bytes at boot, so a
# first-occurrence content marker can't order inside this chain.
CHAIN_D1=(
    "[FETCH] alive"
    "[FETCH] domain-arm corroborated"
    "[FETCH] ns=vfs path=hello.txt bytes="
    "[FETCH] done"
    "[FETCH] exit"
)
# CHAIN_D2: user/ask — the spawned ASSIST client: corroborate →
# HELLO|sid → PROMPT (the `prompt-lapsed` leg is optional evidence —
# TCG can hold the generate past the reply deadline and still serve
# it) → generated bytes → emitted marker → SYS_PROCESS_EXIT.
CHAIN_D2=(
    "[ASK] alive"
    "[ASK] domain-arm corroborated"
    "[ASK] sid="
    "[ASK] emitted="
    "[ASK] exit"
)
# CHAIN_D3: user/bench — the spawned compute loop: corroborate →
# iters marker → done → SYS_PROCESS_EXIT.
CHAIN_D3=(
    "[BENCH] alive"
    "[BENCH] domain-arm corroborated"
    "[BENCH] iters=4096"
    "[BENCH] done"
    "[BENCH] exit"
)
# CHAIN_Y: user/bye — the wedge program (SYS_PROCESS_EXIT): alive →
# registry probe → exit. Its dead band is what the next RUN's lazy
# sweep reaps.
CHAIN_Y=(
    "[BYE] alive"
    "[BYE] registry blk="
    "[BYE] exit"
)
# CHAIN_F: user/filereader — the U6 second-requester program: alive →
# corroborate → lookup both providers → bind BOTH epochs while the
# shell holds its own → vfs read → (tmpfs exhaust legs) → park
# epochs-held.
CHAIN_F=(
    "[FR] alive"
    "[FR] domain-arm corroborated"
    "[FR] lookup vfs="
    "[FR] bound vfs="
    "[FR] vfs hello.txt bytes="
    "[FR] parking epochs-held"
)
# CHAIN_H: user/hello — the claims-free spawned domain that PARKS
# live instead of exiting (the lane's killable band): alive →
# corroborate → registry probe → done → park.
CHAIN_H=(
    "[HELLO] alive"
    "[HELLO] domain-arm corroborated"
    "[HELLO] registry blk="
    "[HELLO] done"
)
# CHAIN_K: the U8 lifecycle leg on that live band — `kill <pid>` →
# killed band → killed ACK → the killed-state proc row (`  pid N
# kill hello` — 'kill' is the row's state word, served by the next
# LIST pull).
CHAIN_K=(
    "[SHELL] cmd=kill"
    "[SPAWN] killed band"
    "killed pid="
    "kill hello"
)
# Causality edges across the streams — including the run sequencing:
# the three demos run in injected order, each reaping its band before
# the next RUN's sweep (pool=4 never binds here — the U11 raise); the shell-side ask
# scripts only after the spawned ask exited; the live hello band
# exists (spawn ACK → done → park) before its kill lands.
ORDER_PAIRS=(
    "[CONSOLE] irq4 armed|[CONSOLE] irq4 fired"
    "[CONSOLE] close ack|[SHELL] console hello ack ver=1"
    "[SHELL] prompt up|[SHELL] cmd=help"
    "[D3] blk provider registered|[VFS] blk provider endpoint ok"
    "[D3] vfs registered|[ASSIST] WGT_OPEN name=model.gguf"
    "[SPAWN] door thread armed|[SPAWN] registered as pm"
    "[TMPFS] serving door=97|[SHELL] cmd=help"
    "[SHELL] cmd=run|[FETCH] alive"
    "[FETCH] exit|[ASK] alive"
    "[ASK] exit|[BENCH] alive"
    "[BENCH] exit|[SHELL] cmd=ps"
    "[SPAWN] run bye -> band|[BYE] alive"
    "[BYE] exit|[FR] alive"
    "[SPAWN] run filereader -> band|[FR] alive"
    "[FR] parking epochs-held|[HELLO] alive"
    "[SPAWN] run hello -> band|[HELLO] alive"
    "[HELLO] done|killed pid="
    "killed pid=|[SHELL] cmd=quit"
    "[SHELL] cmd=quit|[SHELL] parked"
)
# Assistant-only edges — scanned only when the assistant member
# stages (the `--no-assistant` profile earns the typed absence
# instead; the markers below don't exist on that wire).
ORDER_PAIRS_ASSIST=(
    "[ASK] exit|[SHELL] cmd=ask"
    "[SHELL] cmd=ask|[SHELL] ask done bytes="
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
        # e2e-shell-lifecycle session — the scripted smoke's axes pushed
        # to their real-use edges: spawn/exit churn, same-program
        # concurrency, kill+band-reuse, full-house pool exhaustion +
        # recovery, dead-leaseholder fs sessions (fsbind x3 + a live
        # filereader), tmpfs slot exhaustion + reuse, the typed-refusal
        # surface, a no-gate `;` burst, the dead pm-epoch wedge
        # (pmprobe), and quit. Every send gates on `cmd=` growth or a
        # program marker — never wall-clock — so TCG jitter cannot
        # desync it; a stalled gate exits the injector and the run hits
        # the iteration timeout as recorded evidence.
        marker_hits() { grep -acF "$1" "$iter_log" 2>/dev/null || true; }
        gate_marker() {
            while :; do
                [[ "$(marker_hits "$1")" -ge "$2" ]] && return 0
                [[ $(date +%s) -lt $deadline ]] || return 1
                sleep 0.5
            done
        }
        gate_cmd() {
            while :; do
                [[ "$(cmd_count "$iter_log")" -ge "$1" ]] && return 0
                [[ $(date +%s) -lt $deadline ]] || return 1
                sleep 0.5
            done
        }
        cmd_n=0
        send() {
            printf '%s\n' "$1" >&8 || true
            log "[inject] sent: $1"
            cmd_n=$((cmd_n + $2))
            gate_cmd "$cmd_n" || exit 0
        }
        last_spawn_pid() {
            grep -aoE 'pid=[0-9]+ state=live' "$iter_log" | tail -n1 | grep -oE '[0-9]+' || true
        }

        # The console evidence client's early READ poll still gets its
        # LF so its epoch closes before the shell owns the line.
        if wait_marker "$iter_log" "[CONSOLE] irq4 armed" "$deadline"; then
            printf '\n' >&8
        fi
        wait_marker "$iter_log" "[SHELL] prompt up" "$deadline" || exit 0
        wait_marker "$iter_log" "[SPAWN] registered as pm" "$deadline" || exit 0
        log "[inject] prompt up; stress session start"

        # A. sanity — the smoke surface still answers first
        send "help" 1
        send "ls" 1
        send "cat hello.txt" 1

        # B. spawn/exit churn — 8 exit-reap cycles back to back
        for k in 1 2 3 4 5 6 7 8; do
            send "run bye" 1
            gate_marker "[BYE] exit" "$k" || exit 0
        done
        send "ps" 1

        # C. same program twice concurrently + kill + band reuse
        send "run hello" 1
        gate_marker "[HELLO] done" 1 || exit 0
        pa="$(last_spawn_pid)"
        send "run hello" 1
        gate_marker "[HELLO] done" 2 || exit 0
        pb="$(last_spawn_pid)"
        send "ps" 1
        send "kill $pa" 1
        gate_marker "killed pid=" 1 || exit 0
        send "kill $pb" 1
        gate_marker "killed pid=" 2 || exit 0
        send "ps" 1
        send "run hello" 1
        gate_marker "[HELLO] done" 3 || exit 0
        pc="$(last_spawn_pid)"
        send "kill $pc" 1
        gate_marker "killed pid=" 3 || exit 0

        # D. full-house pool exhaustion -> typed refusal -> kill -> recover
        send "run hello" 1
        gate_marker "[HELLO] done" 4 || exit 0
        pd="$(last_spawn_pid)"
        send "run hello" 1
        gate_marker "[HELLO] done" 5 || exit 0
        pe="$(last_spawn_pid)"
        send "run hello" 1
        gate_marker "[HELLO] done" 6 || exit 0
        pf="$(last_spawn_pid)"
        send "run hello" 1
        gate_marker "[HELLO] done" 7 || exit 0
        pg="$(last_spawn_pid)"
        send "run bench" 1
        send "kill $pd" 1
        gate_marker "killed pid=" 4 || exit 0
        send "run bench" 1
        gate_marker "[BENCH] exit" 1 || exit 0
        send "kill $pe" 1
        send "kill $pf" 1
        send "kill $pg" 1
        gate_marker "killed pid=" 7 || exit 0
        send "ps" 1

        # E. dead-leaseholder wedge — a live filereader plus three
        # fsbind exits leave four foreign-held fs sessions; the next
        # fs HELLO either wedges (pre-heal) or admission-reaps (healed).
        send "run filereader" 1
        gate_marker "[FR] parking epochs-held" 1 || exit 0
        pfr="$(last_spawn_pid)"
        send "run fsbind" 1
        send "run fsbind" 1
        send "run fsbind" 1
        wait_marker "$iter_log" "FSBIND" "$deadline" || true
        send "ls" 1
        send "cat hello.txt" 1

        # F. argv leg — the RUNV stage under a real spawn
        send "run echo e2e arg2 arg3" 1
        gate_marker "[ECHO]" 1 || exit 0

        # G. tmpfs file-slot loop — fill to too-many-files, rm, reuse
        for f in w0 w1 w2 w3 w4 w5 w6 w7; do send "write tmp:$f aa" 1; done
        send "write tmp:w8 zz" 1
        send "rm tmp:w0" 1
        send "write tmp:w8 zz" 1
        send "cat tmp:w8" 1
        send "ls" 1

        # H. kill the live fs holder, then fs again — a killed holder's
        # session is dead-lease state the provider must survive
        send "kill $pfr" 1
        send "ls" 1

        # I. typed-refusal surface — every error stays typed
        send "run missing" 1
        send "run registry" 1
        send "run" 1
        send "kill" 1
        send "kill abc" 1
        send "kill 9999" 1
        send "status 9999" 1
        send "cat nosuch" 1
        send "write blk:x zz" 1

        # J. burst — one `;`-chained line then back-to-back sends:
        # console rx + dispatcher integrity with no recovery gaps
        send "ps ; ls ; cat hello.txt ; echo E2E-BURST-OK" 4
        gate_marker "E2E-BURST-OK" 1 || exit 0
        send "ps" 1
        send "ps" 1

        # K. dead pm-epoch wedge — pmprobe exits holding the bound
        # epoch; the next pm op either refuses busy forever (pre-heal)
        # or probes-and-reclaims (healed)
        send "run pmprobe" 1
        wait_marker "$iter_log" "PMPROBE" "$deadline" || true
        send "ps" 1
        send "run bye" 1

        send "quit" 1
        wait_marker "$iter_log" "[SHELL] parked" "$deadline" || true
        log "[inject] session complete cmds=$cmd_n"
    ) &
    inject_pid=$!

    set +e
    timeout --foreground "${timeout_s}s" "$qemu_bin" "${qemu_args[@]}" >>"$iter_log" 2>&1
    status=$?
    set -e

    wait "$inject_pid" 2>/dev/null || true
    wait "$cat_pid" 2>/dev/null || true

    # Deinterleaved scan view (n-U-2): COM1 is a single byte stream and
    # every writer's complete print — kernel diagnostic OR userland —
    # can be spliced mid-line inside another writer's line (observed:
    # `[loader] domain service 'tmpfs` ... `' plumbed` split by a
    # `[SCHED]` insert plus whole `[CONSOLE]` boot lines). A spliced
    # insert always runs to EOL (`[TAG]...` + `\n`); the interrupted
    # fragment resumes at the next line that does not open with `[`.
    # Reconstruct: strip trailing `[TAG]...` inserts onto their own
    # lines, buffer the non-whitespace-terminated fragment, and join it
    # to its continuation. Whitespace-tail fragments (`veridian> `) are
    # complete writes — emitted as their own lines so verbatim counts
    # stay honest. Insert lines are emitted in place, so markers inside
    # them still scan and chain order is preserved.
    scan_log="${iter_log%.log}.scan.log"
    awk '
      {
        line = $0
        ins = ""
        while (match(line, /\[[A-Za-z0-9_-]+\][^\[]*$/) && RSTART > 1 && substr(line, 1, RSTART - 1) !~ /^(\[[A-Za-z0-9_-]+\] *)+$/) {
          ins = substr(line, RSTART) "\n" ins
          line = substr(line, 1, RSTART - 1)
        }
        if (ins != "") {
          pending = pending line
          if (pending ~ /[ \t]$/) { print pending; pending = "" }
          printf "%s", ins
          next
        }
        if (pending != "") {
          if (line ~ /^\[/) { print line; next }
          print pending line
          pending = ""
          next
        }
        print line
      }
      END { if (pending != "") printf "%s\n", pending }
    ' "$iter_log" > "$scan_log"

    a_ok=0; r_ok=0; b_ok=0; v_ok=0; g_ok=0; c_ok=0; p_ok=0; x_ok=0; t_ok=0; l_ok=0; bc_ok=0
    scan_chain "A" "$i" "$scan_log" "${CHAIN_A[@]}" && a_ok=1 || true
    scan_chain "BC" "$i" "$scan_log" "${CHAIN_BC[@]}" && bc_ok=1 || true
    scan_chain "R" "$i" "$scan_log" "${CHAIN_R[@]}" && r_ok=1 || true
    scan_chain "B" "$i" "$scan_log" "${CHAIN_B[@]}" && b_ok=1 || true
    scan_chain "V" "$i" "$scan_log" "${CHAIN_V[@]}" && v_ok=1 || true
    if [[ "$with_assistant" -eq 1 ]]; then
        scan_chain "G" "$i" "$scan_log" "${CHAIN_G[@]}" && g_ok=1 || true
    else
        g_ok=1
    fi
    scan_chain "C" "$i" "$scan_log" "${CHAIN_C[@]}" && c_ok=1 || true
    scan_chain "P" "$i" "$scan_log" "${CHAIN_P[@]}" && p_ok=1 || true
    scan_chain "X" "$i" "$scan_log" "${CHAIN_X[@]}" && x_ok=1 || true
    scan_chain "T" "$i" "$scan_log" "${CHAIN_T[@]}" && t_ok=1 || true
    # The lifecycle spine — the lane's own session order.
    scan_chain "L" "$i" "$scan_log" \
        "[SHELL] prompt up" \
        "[SHELL] cmd=help" \
        "[SHELL] cmd=ls" \
        "[SHELL] cmd=cat" \
        "[SHELL] cmd=run" \
        "[BYE] exit" \
        "[SHELL] cmd=ps" \
        "[HELLO] done" \
        "[SHELL] cmd=kill" \
        "killed pid=" \
        "pool-exhausted" \
        "[BENCH] exit" \
        "[FR] parking epochs-held" \
        "E2E-BURST-OK" \
        "[SHELL] cmd=quit" \
        "[SHELL] parked" && l_ok=1 || true

    # Fail patterns — absence is the verdict. Typed refusals are
    # evidence, not failures: pool-exhausted / sessions-full /
    # too-many-files / busy / no-such-* are counted below, never
    # gated. Program-level typed FAILs (fsbind bind-refused, pmprobe
    # hello-refused) are admission evidence, whitelisted per line.
    for failpat in "PANIC" "panic" "unhandled" "MISMATCH" "FAIL" "VBLK_LEGACY_MODE" "VFS_LEGACY_MODE" "VBLK_RDI_MISMATCH" "VFS_RDI_MISMATCH" "VFS_DDENV_FAIL" "SHELL_RDI_MISMATCH" "SHELL_DDENV_FAIL" "FETCH_RDI_MISMATCH" "ASK_RDI_MISMATCH" "BENCH_RDI_MISMATCH" "not-a-domain-spawn" "spawn denied" "spawn deferred" "claim failed" "VBLK_DMA_DOMAIN_CREATE_FAILED" "VBLK_DDENV_FAIL" "reason=no-hello" "reason=no-session" "reason=malformed" "reason=fault" "reason=blk-lookup" "reason=blk-hello" "reason=mount" "reason=vfs-register" "WGT_REFUSED" "WGT_FAIL" "WGT_SKIP" "RDI_MISMATCH" "ddenv-not-claims-free" "reason=provider-absent" "reason=read-empty" "reason=assistant-absent" "reason=prompt-refused" "reason=pull-stale" "ioport-enable" "irq4-bind" "irq4-ack" "rx-wait" "console-register" "shell-register" "console-absent" "console-hello" "door NOT armed" "door dead" "serving unregistered"; do
        hit="$(grep -anF "$failpat" "$iter_log" | while IFS=: read -r ln rest; do
            case "$rest" in *op=ffffffffffffffff*) continue ;; esac
            # Program-admission typed FAILs are evidence legs, not
            # fatal: fsbind refused a full session table, pmprobe
            # refused a busy epoch — both counted below.
            case "$rest" in
                *"[FSBIND] FAIL"*|*"[PMPROBE] FAIL"*|*"[ECHO] FAIL"*) continue ;;
            esac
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
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
    done

    # Lane evidence counts — the session-script regression markers.
    {
        echo "iter${i}_shell_cmd_count=$(grep -acF '[SHELL] cmd=' "$scan_log" || true)"
        echo "iter${i}_bye_exit_count=$(grep -acF '[BYE] exit' "$scan_log" || true) (want>=8; 9th on the post-pmprobe pm check)"
        echo "iter${i}_hello_done_count=$(grep -acF '[HELLO] done' "$scan_log" || true) (want=7)"
        echo "iter${i}_killed_pid_count=$(grep -acF 'killed pid=' "$scan_log" || true) (want>=8)"
        echo "iter${i}_spawned_run_count=$(grep -acF '[SPAWN] run ' "$scan_log" || true)"
        echo "iter${i}_bands_used_count=$(grep -acF 'bands used=' "$scan_log" || true)"
        echo "iter${i}_pool_exhausted_count=$(grep -acF 'pool-exhausted' "$scan_log" || true) (want>=1: the full-house typed refusal)"
        echo "iter${i}_bench_exit_count=$(grep -acF '[BENCH] exit' "$scan_log" || true) (want=1)"
        echo "iter${i}_filereader_parked_count=$(grep -acF '[FR] parking epochs-held' "$scan_log" || true) (want=1)"
        echo "iter${i}_fsbind_exit_count=$(grep -acF '[FSBIND] exiting epochs-held' "$scan_log" || true)"
        echo "iter${i}_fsbind_fail_count=$(grep -acF '[FSBIND] FAIL' "$scan_log" || true)"
        echo "iter${i}_pmprobe_epochheld_count=$(grep -acF '[PMPROBE] exiting epoch-held' "$scan_log" || true)"
        echo "iter${i}_pmprobe_fail_count=$(grep -acF '[PMPROBE] FAIL' "$scan_log" || true)"
        echo "iter${i}_sessions_full_count=$(grep -acF 'sessions-full' "$scan_log" || true) (pre-heal want>=1)"
        echo "iter${i}_session_reaped_count=$(grep -acF 'session reaped' "$scan_log" || true) (healed want>=3)"
        echo "iter${i}_pm_epoch_reclaimed_count=$(grep -acF 'epoch reclaimed' "$scan_log" || true) (healed want>=1)"
        echo "iter${i}_pm_busy_refusal_count=$(grep -acF 'pm: door absent or epoch busy' "$scan_log" || true) (pre-heal want>=1)"
        echo "iter${i}_too_many_files_count=$(grep -acF 'too-many-files' "$scan_log" || true) (want>=1)"
        echo "iter${i}_no_such_pid_count=$(grep -acF 'no-such-pid' "$scan_log" || true) (want>=2)"
        echo "iter${i}_already_exited_count=$(grep -acF 'already-exited' "$scan_log" || true)"
        echo "iter${i}_not_spawned_count=$(grep -acF 'not-spawned' "$scan_log" || true)"
        echo "iter${i}_no_such_program_count=$(grep -acF 'no-such-program' "$scan_log" || true) (want>=2)"
        echo "iter${i}_not_found_count=$(grep -acF 'not-found' "$scan_log" || true) (want>=1)"
        echo "iter${i}_read_only_count=$(grep -acF 'read-only' "$scan_log" || true) (want>=1)"
        echo "iter${i}_burst_ok_count=$(grep -acF 'E2E-BURST-OK' "$scan_log" || true) (want=1)"
        echo "iter${i}_rx_byte_count=$(grep -acF '[CONSOLE] rx byte=' "$scan_log" || true)"
        echo "iter${i}_ls_vfs_count=$(grep -acF '[SHELL] ls ns=vfs' "$scan_log" || true)"
        echo "iter${i}_ls_tmpfs_count=$(grep -acF '[SHELL] ls ns=tmpfs' "$scan_log" || true)"
        echo "iter${i}_exit_status=$status"
        if [[ "$status" -eq 124 ]]; then
            echo "iter${i}_timeout_status=timed_out"
        else
            echo "iter${i}_timeout_status=not_timed_out"
        fi
        if [[ "$a_ok" -eq 1 && "$r_ok" -eq 1 && "$b_ok" -eq 1 && "$v_ok" -eq 1 && "$g_ok" -eq 1 && "$c_ok" -eq 1 && "$p_ok" -eq 1 && "$x_ok" -eq 1 && "$t_ok" -eq 1 && "$l_ok" -eq 1 && "$bc_ok" -eq 1 ]]; then
            echo "iter${i}_marker_chains=all_present_in_order"
        else
            echo "iter${i}_marker_chains=BROKEN"
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status chains=$([[ $a_ok -eq 1 ]] && echo -n A || echo -n 'A!')$([[ $r_ok -eq 1 ]] && echo -n R || echo -n 'R!')$([[ $b_ok -eq 1 ]] && echo -n B || echo -n 'B!')$([[ $v_ok -eq 1 ]] && echo -n V || echo -n 'V!')$([[ $g_ok -eq 1 ]] && echo -n G || echo -n 'G!')$([[ $c_ok -eq 1 ]] && echo -n C || echo -n 'C!')$([[ $p_ok -eq 1 ]] && echo -n P || echo -n 'P!')$([[ $x_ok -eq 1 ]] && echo -n X || echo -n 'X!')$([[ $t_ok -eq 1 ]] && echo -n T || echo -n 'T!')$([[ $l_ok -eq 1 ]] && echo -n L || echo -n 'L!')$([[ $bc_ok -eq 1 ]] && echo -n BC || echo -n 'BC!') log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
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
