#!/usr/bin/env bash
# run-userland-tcg.sh — Track U.7 userland surface, end-to-end
# (A-U7-DEMOS + A-U7-MANIFEST): THE single evidence entry point. The
# image composition is no longer a per-script list — it is READ from
# `manifest/userland.toml` via `tools/manifest.py members` (the
# declared roster: init + registry + virtio_blk_driver + vfs_server
# + tmpfs + console + shell + assistant services, and the six
# `user-*.elf` programs hello/bye/filereader/fetch/ask/bench). U10's
# quickstart consumes this runner verbatim.
#
# THE SESSION (the lane's claim — one scripted serial run exercises
# the whole userland surface, every marker checked in order):
#   banner → `help` → `ls` (vfs + tmpfs namespaces) →
#   `cat hello.txt` → `run fetch` → `run ask` → `run bench` →
# n-U-2 claimed-COM1 reality (e2e-userland-services re-key): once the
# console domain's ioport grant binds, kernel/src/serial.rs diverts
# every later SYS_PRINT marker into the 8192-byte UART_HELD ring —
# `[SHELL] cmd=`, `[X] alive/done/exit`, `[SPAWN] *`, `[SHELL] prompt
# up`/`parked` never reach the wire. What stays observable post-claim
# is the console's own UART surface: `U3WIRE`, `veridian> ` prompts,
# injected-command echoes, and command output — each `run`'s
# `spawned <name> pid=N state=live` ACK plus the pid-bound
# `wait pid=N exited code=K`/`wait pid=N running` verdict, `ps` rows
# + `bands used=`, `killed pid=N`, typed refusals, ask reply text.
# Injection gates on prompt counts (one prompt per completed command)
# and `wait pid=` counts (one verdict per successful `run`). Legacy
# SYS_PRINT chains are retained as CHAIN_HELD_* — the documented
# ring-held expectation set — and are NOT scanned; the scanned set is
# the pre-claim spine (CHAIN_A/R/B/V/G) plus CHAIN_WIRE door receipts.
#
#   `ask '<prompt>'` shell-side (the G5-deferred second client — real
#   tokens off the staged model) → `ps` → `write`/`cat` (tmpfs
#   verbatim) → typed refusals (`write blk:` = read-only,
#   `run missing`/`run registry` = no-such-program — M-U-1a binds
#   `run` to user-*.elf members only, `cat nosuch` = not-found) →
#   `run bye` (exit → reaped) → `run filereader` (parks epochs-held)
#   → `run hello` (parks live — 2/4 bands held) → `ps` → `kill <pid>` →
#   `ps` (the killed row beside the still-parked band) → `quit` —
#   every declared manifest member chain-covered: the U10
#   "recognizable OS" milestone.
# QEMU's `-chardev pipe` exposes COM1 as host FIFOs; each command
# gates on the next `[SHELL] cmd=` marker or the spawned program's
# exit marker — never wall-clock — so TCG jitter can't desync it.
#
# Initramfs: manifest-driven — every declared member is staged from
# the workspace build (services spawn at boot; programs resolve
# door-side under M-U-1a). Timeout-124 is the designed exit. TCG
# only: no KVM claims, no hardware claims.
set -euo pipefail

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
    echo "script=LF for console evidence client at 'U3WIRE' (irq4 armed is ring-held post-claim); prompt-gated: help, ls, cat hello.txt, run fetch, run ask, run bench, ask 'Once upon a time' (shell-side ASSIST leg), ps, write tmp:hello.tmp + cat (verbatim), write blk:ro.tmp (read-only), run missing + run registry (no-such-program — M-U-1a), cat nosuch.txt (not-found), run bye (exit — reaped band), run filereader (second requester — parks epochs-held), run hello (parks live — 2/4 bands held; the U11 pool no longer fills), ps (live rows + bands used=), kill <pid-from-log> (killed band), ps (killed row beside still-parked), then the e2e-userland-services sustained legs: run fetch x3 + run bench + run ask x3 + shell ask x2 (inference repeat), run echo x2 (argv readback), run bye x2 (+ argv code leg), run bulkread (epoch work, parks), run hello x3 storm to bands used=4/4 + pool-exhausted refusals x2, ps census, kills of 3 parked + 1 busy band (reap + respawn), vfs/tmpfs calls post-kill, run filereader respawn, status killed/no-such-pid + kill not-spawned/already-exited legs, 5-leg IPC burst, quit"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for the Track U.10 'recognizable OS' milestone — 'one scripted serial boot reaches a live veridian> prompt and every surface command answers: help/ls/cat, the manifest's spawned demos (fetch/ask/bench), a shell-side ask answered with real tokens off the staged model, kill/ps lifecycle, write/cat on tmpfs, typed refusals' — not hardware, not a performance claim"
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
    "[CONSOLE] provider thread started"
    "[CONSOLE] rx thread started"
)
# CHAIN_HELD_A — the ring-held tail under n-U-2: init's tmpfs/shell
# plumbing and the pm door arm print after the claim binds, landing
# in UART_HELD instead of on the wire. Documented (pin-bound) but
# unscanned; the door substitutes are ps's `  pid N live <svc>` rows,
# every `run`'s spawned/wait verdicts (pm door + spawn path serving),
# `bands used=` (pm LIST) and the live prompt itself.
CHAIN_HELD_A=(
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
CHAIN_HELD_BC=(
    "[bootcheck] up"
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
)
# CHAIN_HELD_C — the ring-held tail: provider ready, registration,
# the evidence client's door ops, the serving marker.
CHAIN_HELD_C=(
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
CHAIN_HELD_P=(
    "[CONSOLE] uart ioport enabled"
    "[CONSOLE] uart init 8n1 115200 fifo ier=dr"
    "[CONSOLE] irq4 bound notif=102"
    "[CONSOLE] irq4 armed"
)
# CHAIN_X: the rx worker's IRQ leg on the injected LF.
CHAIN_HELD_X=(
    "[CONSOLE] irq4 fired"
    "[CONSOLE] rx byte=0x000000000000000a"
)
# CHAIN_T: the tmpfs domain's own program order.
CHAIN_HELD_T=(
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
CHAIN_HELD_S=(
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
CHAIN_HELD_D1=(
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
CHAIN_HELD_D2=(
    "[ASK] alive"
    "[ASK] domain-arm corroborated"
    "[ASK] sid="
    "[ASK] emitted="
    "[ASK] exit"
)
# CHAIN_D3: user/bench — the spawned compute loop: corroborate →
# iters marker → done → SYS_PROCESS_EXIT.
CHAIN_HELD_D3=(
    "[BENCH] alive"
    "[BENCH] domain-arm corroborated"
    "[BENCH] iters=4096"
    "[BENCH] done"
    "[BENCH] exit"
)
# CHAIN_Y: user/bye — the wedge program (SYS_PROCESS_EXIT): alive →
# registry probe → exit. Its dead band is what the next RUN's lazy
# sweep reaps.
CHAIN_HELD_Y=(
    "[BYE] alive"
    "[BYE] registry blk="
    "[BYE] exit"
)
# CHAIN_F: user/filereader — the U6 second-requester program: alive →
# corroborate → lookup both providers → bind BOTH epochs while the
# shell holds its own → vfs read → (tmpfs exhaust legs) → park
# epochs-held.
CHAIN_HELD_F=(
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
CHAIN_HELD_H=(
    "[HELLO] alive"
    "[HELLO] domain-arm corroborated"
    "[HELLO] registry blk="
    "[HELLO] done"
)
# CHAIN_K: the U8 lifecycle leg on that live band — `kill <pid>` →
# killed band → killed ACK → the killed-state proc row (`  pid N
# kill hello` — 'kill' is the row's state word, served by the next
# LIST pull).
CHAIN_HELD_K=(
    "[SHELL] cmd=kill"
    "[SPAWN] killed band"
    "killed pid="
    "kill hello"
)
# CHAIN_E2E_ECHO / CHAIN_E2E_BR: first-run bindings for the two
# roster programs only the e2e-userland-services sustained legs
# exercise (echo argv/envc readback; bulkread's vfs+tmpfs epoch work
# that parks live).
CHAIN_HELD_E2E_ECHO=(
    "[ECHO] alive"
    "[ECHO] argv[0]="
    "[ECHO] envc="
    "[ECHO] exit code="
)
CHAIN_HELD_E2E_BR=(
    "[BR] alive"
    "[BR] domain-arm corroborated"
    "[BR] lookup vfs="
    "[BR] bound vfs="
    "[BR] parked"
)
# CHAIN_HELD_E2E_STORM: the deliberate pool exhaustion — marker,
# first typed refusal, then the `bands used=4/4` census print (its
# door-receipt twin lives in CHAIN_WIRE, which IS scanned).
CHAIN_HELD_E2E_STORM=(
    "E2E_STORM_BEGIN"
    "pool-exhausted"
    "bands used=4/4"
)
# CHAIN_WIRE — the scanned post-claim evidence set (n-U-2 door
# receipts, in program order): the console's own wire writes, the
# prompt, the run ACK/verdict family, the storm window, the lifecycle
# refusal tails. First-occurrence literals only.
CHAIN_WIRE=(
    "U3WIRE"
    "veridian> "
    "spawned fetch pid="
    "wait pid="
    "spawned ask pid="
    "spawned bench pid="
    "bands used="
    "spawned bye pid="
    "spawned filereader pid="
    "spawned hello pid="
    "killed pid="
    "E2E_STORM_BEGIN"
    "pool-exhausted"
    "bands used=4/4"
    "not-spawned"
    "no-such-pid"
    "already-exited"
)

# Causality edges across the streams — including the run sequencing:
# the three demos run in injected order, each reaping its band before
# the next RUN's sweep (pool=4 never binds here — the U11 raise); the shell-side ask
# scripts only after the spawned ask exited; the live hello band
# exists (spawn ACK → done → park) before its kill lands.
ORDER_PAIRS=(
    # Pre-claim causality edges (SYS_PRINT visible until the console's
    # ioport grant binds the UART).
    "[D3] blk provider registered|[VFS] blk provider endpoint ok"
    "[D3] vfs registered|[ASSIST] WGT_OPEN name=model.gguf"
    # Post-claim door edges (n-U-2): every literal is a door-written
    # receipt — the console's banner, prompts, command echoes, spawn
    # ACKs, wait verdicts, census lines and typed refusals.
    "U3WIRE|veridian> "
    "veridian> run fetch|spawned fetch pid="
    "spawned fetch pid=|wait pid="
    "veridian> run ask|spawned ask pid="
    "veridian> run bench|spawned bench pid="
    "veridian> run bye|spawned bye pid="
    "veridian> run filereader|spawned filereader pid="
    "veridian> run hello|spawned hello pid="
    "veridian> kill|killed pid="
    "veridian> run echo e2e storm|spawned echo pid="
    "veridian> run bulkread|spawned bulkread pid="
    "E2E_STORM_BEGIN|pool-exhausted"
    "pool-exhausted|bands used=4/4"
)
# Assistant-only edges — scanned only when the assistant member
# stages (the `--no-assistant` profile earns the typed absence
# instead; the markers below don't exist on that wire).
ORDER_PAIRS_ASSIST=(
    "spawned ask pid=|veridian> ask "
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

# cmd_count — completed commands = `veridian> ` prompt occurrences
# minus the first (unsolicited) prompt. n-U-2: post-claim the shell's
# `[SHELL] cmd=` SYS_PRINT markers ride the UART_HELD ring and never
# reach the wire, so the door-written prompt is the dispatch gate.
cmd_count() {
    local n
    n="$(grep -aoF 'veridian> ' "$1" | wc -l || echo 0)"
    [[ "$n" -gt 0 ]] && echo $((n - 1)) || echo 0
}

# run_pid <log> <name> <occ> — the pid in the Nth `spawned <name>
# pid=N state=live` ACK (the pm spawn-door's launch receipt).
run_pid() {
    grep -aoE "spawned $2 pid=[0-9]+" "$1" | sed -n "${3}p" | grep -oE '[0-9]+$' || true
}

# wait_count <log> <marker> <n> <deadline-epoch> — poll-gate on the
# Nth occurrence of a marker (a stale first receipt can't stand in
# for a repeat run).
wait_count() {
    local log="$1" marker="$2" n="$3" deadline="$4"
    while [[ $(date +%s) -lt $deadline ]]; do
        local c; c=$(grep -aoF "$marker" "$log" | wc -l || echo 0)
        [[ "$c" -ge "$n" ]] && return 0
        sleep 0.5
    done
    return 1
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
        # 1) the console domain's own wire write is the UART-live
        #    proof; `irq4 armed` itself is ring-held post-claim.
        if wait_marker "$iter_log" "U3WIRE" "$deadline"; then
            printf '\n' >&8
            log "[inject] fed LF to console evidence client (its READ poll closes the epoch fast)"
        fi
        # 2) the prompt is the shell's live surface; pm's door is
        #    proven by the first `run` verdict — `[SHELL] prompt up`
        #    and `[SPAWN] registered as pm` are ring-held post-claim.
        wait_marker "$iter_log" "veridian> " "$deadline" || exit 0
        # w: cumulative `wait pid=` verdicts (one per successful run).
        w=0
        # 3) `help` — the userland's self-description (the U4 surface).
        printf 'help\n' >&8;  log "[inject] sent: help"
        while [[ $(cmd_count "$iter_log") -lt 1 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 4) `ls` — both namespaces enumerate (vfs: + tmpfs:).
        printf 'ls\n' >&8;  log "[inject] sent: ls"
        while [[ $(cmd_count "$iter_log") -lt 2 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 5) `cat hello.txt` — the shell's own vfs read.
        printf 'cat hello.txt\n' >&8;  log "[inject] sent: cat hello.txt"
        while [[ $(cmd_count "$iter_log") -lt 3 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 6) `run fetch` — the spawned vfs client reads hello.txt
        #    while the shell holds its own requester session
        #    (multi-requester post-U6). Gates on the exit marker so
        #    the band is reaped before the next run.
        printf 'run fetch\n' >&8;  log "[inject] sent: run fetch"
        while [[ $(cmd_count "$iter_log") -lt 4 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        w=$((w+1)); wait_count "$iter_log" "wait pid=" "$w" "$deadline" || exit 0
        # 7) `run ask` — the spawned ASSIST client: one prompt, the
        #    generated bytes on the wire, clean exit. The assistant
        #    registers ONLY after its model stages (~1.2MB of words
        #    over the blk wire — minutes at TCG cadence), so the run
        #    is gated on its serving marker, not on the spawn sweep:
        #    a lookup before `serving` earns the typed absence.
        if [[ "$with_assistant" -eq 1 ]]; then
            wait_marker "$iter_log" "[ASSIST] serving door=97" "$deadline" || exit 0
        fi
        printf 'run ask\n' >&8;  log "[inject] sent: run ask"
        while [[ $(cmd_count "$iter_log") -lt 5 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        w=$((w+1)); wait_count "$iter_log" "wait pid=" "$w" "$deadline" || exit 0
        # 8) `run bench` — the spawned compute loop.
        printf 'run bench\n' >&8;  log "[inject] sent: run bench"
        while [[ $(cmd_count "$iter_log") -lt 6 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        w=$((w+1)); wait_count "$iter_log" "wait pid=" "$w" "$deadline" || exit 0
        # 9) `ask '<prompt>'` — the shell's own ASSIST client leg (the
        #    G5-deferred second client): one real prompt answered with
        #    real tokens off the staged model. The NEXT pull can
        #    outlive the 400ms reply deadline under TCG, so the leg
        #    gates on its own done marker — or on the typed absence
        #    when the profile staged no assistant.
        printf 'ask Once upon a time\n' >&8;  log "[inject] sent: ask Once upon a time (shell-side ASSIST leg — real tokens off the staged model)"
        while [[ $(cmd_count "$iter_log") -lt 7 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        if [[ "$with_assistant" -eq 1 ]]; then
            : # the reply text + next prompt are the door receipt (done marker is ring-held)
        else
            wait_marker "$iter_log" "assistant not registered" "$deadline" || exit 0
        fi
        # 10) `ps` — the pm door's LIST pull after three spawned runs:
        #     init + the service bands + U8's spawn-bands footer.
        printf 'ps\n' >&8;  log "[inject] sent: ps"
        while [[ $(cmd_count "$iter_log") -lt 8 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 11) `write`/`cat` — the tmpfs write path (R-U-4), 8B verbatim.
        printf 'write tmp:hello.tmp AABBCCDD\n' >&8;  log "[inject] sent: write tmp:hello.tmp AABBCCDD"
        while [[ $(cmd_count "$iter_log") -lt 9 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'cat tmp:hello.tmp\n' >&8;  log "[inject] sent: cat tmp:hello.tmp (8B verbatim)"
        while [[ $(cmd_count "$iter_log") -lt 10 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 12) typed refusals: a write-path op on the ro provider, a run
        #     of a non-manifest member AND of a service name — M-U-1a
        #     binds `run` to user-<name>.elf members only, so
        #     `run registry` earns the same `no-such-program` — and a
        #     read of a missing file. Each the wire's typed ERR, never
        #     a crash.
        printf 'write blk:ro.tmp ZZ\n' >&8;  log "[inject] sent: write blk:ro.tmp (typed read-only)"
        while [[ $(cmd_count "$iter_log") -lt 11 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'run missing\n' >&8;  log "[inject] sent: run missing (typed no-such-program)"
        while [[ $(cmd_count "$iter_log") -lt 12 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'run registry\n' >&8;  log "[inject] sent: run registry (service-ELF refusal — M-U-1a no-such-program)"
        while [[ $(cmd_count "$iter_log") -lt 13 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'cat nosuch.txt\n' >&8;  log "[inject] sent: cat nosuch.txt (typed not-found)"
        while [[ $(cmd_count "$iter_log") -lt 14 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 13) `run bye` — the wedge program: spawns, looks up `blk`,
        #     exits via SYS_PROCESS_EXIT. Its band goes dead until the
        #     next RUN's lazy sweep reaps it.
        printf 'run bye\n' >&8;  log "[inject] sent: run bye (exit — dead band for the sweep)"
        while [[ $(cmd_count "$iter_log") -lt 15 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        w=$((w+1)); wait_count "$iter_log" "wait pid=" "$w" "$deadline" || exit 0
        # 14) `run filereader` — the U6 second-requester program: binds
        #     vfs+tmpfs epochs while the shell holds its own requester
        #     sessions, reads hello.txt, drives the tmpfs exhaust legs
        #     (typed refusals), then PARKS epochs-held — it never
        #     exits, a second live band. Comes after the write/cat legs
        #     so the arena exhaustion can't turn them into refusals.
        printf 'run filereader\n' >&8;  log "[inject] sent: run filereader (second requester — exhaust legs, parks epochs-held)"
        while [[ $(cmd_count "$iter_log") -lt 16 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        w=$((w+1)); wait_count "$iter_log" "wait pid=" "$w" "$deadline" || exit 0
        # e2e: remember FR's band — the busy-domain kill at cmd 44
        # targets this pid (the vfs+tmpfs epoch holder).
        fr_pid="$(run_pid "$iter_log" filereader 1)"
        # 15) `run hello` — the claims-free domain that parks LIVE (it
        #     never SYS_PROCESS_EXITs, which is what makes its band
        #     killable). Two of the 4 pool bands are now held live at
        #     once (the U11 raise — the pool is no longer full here).
        printf 'run hello\n' >&8;  log "[inject] sent: run hello (parks live — the killable band; 2/4 held)"
        while [[ $(cmd_count "$iter_log") -lt 17 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        w=$((w+1)); wait_count "$iter_log" "wait pid=" "$w" "$deadline" || exit 0
        # 16) `ps` — the two live spawned rows + the spawn-bands footer
        #     at 2/4 occupancy beside init + the service bands.
        printf 'ps\n' >&8;  log "[inject] sent: ps (two live rows + bands used=2/4)"
        while [[ $(cmd_count "$iter_log") -lt 18 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 17) `kill <pid>` — the U8 lifecycle leg. The pid rides out of
        #     the log's single-write ` pid=N state=live` ACK (U8's
        #     splice hardening); the last one is hello's. Never
        #     hardcoded.
        live_pid="$(run_pid "$iter_log" hello 1)"
        printf 'kill %s\n' "${live_pid:-0}" >&8;  log "[inject] sent: kill ${live_pid:-0} (live hello band -> killed)"
        while [[ $(cmd_count "$iter_log") -lt 19 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_marker "$iter_log" "killed pid=" "$deadline" || exit 0
        # 18) `ps` — the killed-state row beside filereader's still-
        #     parked live row.
        printf 'ps\n' >&8;  log "[inject] sent: ps (killed row beside the still-parked band)"
        while [[ $(cmd_count "$iter_log") -lt 20 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # ══ e2e-userland-services sustained legs (cmds 21+) ══
        # Real-usage push past the scripted smoke: every roster
        # program re-run >=2x, ask twice in a row (inference
        # repeatability), a spawn storm to the pool's typed refusal,
        # dead-band sweep + respawn, a busy-domain kill then a call
        # into the services it leased, lifecycle census legs, and a
        # back-to-back IPC burst. Count-gated waits make each Nth
        # receipt honest — a stale first marker can't stand in.

        # 19) repeat legs — same requester re-spawns under load.
        printf 'run fetch\n' >&8;  log "[inject] sent: run fetch (e2e #2 — IPC round-trip repeat)"
        while [[ $(cmd_count "$iter_log") -lt 21 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        w=$((w+1)); wait_count "$iter_log" "wait pid=" "$w" "$deadline" || exit 0
        printf 'run fetch\n' >&8;  log "[inject] sent: run fetch (e2e #3)"
        while [[ $(cmd_count "$iter_log") -lt 22 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        w=$((w+1)); wait_count "$iter_log" "wait pid=" "$w" "$deadline" || exit 0
        printf 'run bench\n' >&8;  log "[inject] sent: run bench (e2e #2)"
        while [[ $(cmd_count "$iter_log") -lt 23 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        w=$((w+1)); wait_count "$iter_log" "wait pid=" "$w" "$deadline" || exit 0
        # 20) inference repeatability — spawn-side ask twice more, then
        #     two shell-side asks back to back (ask twice in a row).
        printf 'run ask\n' >&8;  log "[inject] sent: run ask (e2e #2 — inference repeat)"
        while [[ $(cmd_count "$iter_log") -lt 24 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        if [[ "$with_assistant" -eq 1 ]]; then w=$((w+1)); wait_count "$iter_log" "wait pid=" "$w" "$deadline" || exit 0; fi
        printf 'run ask\n' >&8;  log "[inject] sent: run ask (e2e #3)"
        while [[ $(cmd_count "$iter_log") -lt 25 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        if [[ "$with_assistant" -eq 1 ]]; then w=$((w+1)); wait_count "$iter_log" "wait pid=" "$w" "$deadline" || exit 0; fi
        printf 'ask Once upon a time\n' >&8;  log "[inject] sent: ask (shell-side e2e #1 of two-in-a-row)"
        while [[ $(cmd_count "$iter_log") -lt 26 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        : # shell ask #1 — prompt advance is the receipt
        printf 'ask Once upon a time\n' >&8;  log "[inject] sent: ask (shell-side e2e #2 — twice in a row)"
        while [[ $(cmd_count "$iter_log") -lt 27 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        : # shell ask #2 — prompt advance is the receipt
        # 21) echo — the argv/envc readback program, argc=3 then argc=1.
        printf 'run echo e2e storm\n' >&8;  log "[inject] sent: run echo e2e storm (argc=3 -> exit 3)"
        while [[ $(cmd_count "$iter_log") -lt 28 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        w=$((w+1)); wait_count "$iter_log" "wait pid=" "$w" "$deadline" || exit 0
        e1_pid="$(run_pid "$iter_log" echo 1)"
        wait_marker "$iter_log" "wait pid=${e1_pid:-0} exited code=3" "$deadline" || exit 0
        printf 'run echo\n' >&8;  log "[inject] sent: run echo (argc=1)"
        while [[ $(cmd_count "$iter_log") -lt 29 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        w=$((w+1)); wait_count "$iter_log" "wait pid=" "$w" "$deadline" || exit 0
        e2_pid="$(run_pid "$iter_log" echo 2)"
        wait_marker "$iter_log" "wait pid=${e2_pid:-0} exited code=1" "$deadline" || exit 0
        # 22) bye — second clean exit plus the argv exit-code leg.
        printf 'run bye\n' >&8;  log "[inject] sent: run bye (e2e #2)"
        while [[ $(cmd_count "$iter_log") -lt 30 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        w=$((w+1)); wait_count "$iter_log" "wait pid=" "$w" "$deadline" || exit 0
        printf 'run bye 7\n' >&8;  log "[inject] sent: run bye 7 (argv exit code)"
        while [[ $(cmd_count "$iter_log") -lt 31 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        w=$((w+1)); wait_count "$iter_log" "wait pid=" "$w" "$deadline" || exit 0
        b7_pid="$(run_pid "$iter_log" bye 2)"
        wait_marker "$iter_log" "wait pid=${b7_pid:-0} exited code=7" "$deadline" || exit 0
        # 23) bulkread — vfs+tmpfs epoch work, then PARKS live: the
        #     second parked band (3/4 with FR still held is wrong —
        #     FR+BR = 2/4 at this point).
        printf 'run bulkread\n' >&8;  log "[inject] sent: run bulkread (epoch work, parks live — band 2/4)"
        while [[ $(cmd_count "$iter_log") -lt 32 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        w=$((w+1)); wait_count "$iter_log" "wait pid=" "$w" "$deadline" || exit 0
        br_pid="$(run_pid "$iter_log" bulkread 1)"
        # 24) the spawn storm — hello x2 fills the last bands, the
        #     marker opens the refusal window, two runs refuse typed.
        printf 'run hello\n' >&8;  log "[inject] sent: run hello (e2e #2 — band 3/4)"
        while [[ $(cmd_count "$iter_log") -lt 33 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        w=$((w+1)); wait_count "$iter_log" "wait pid=" "$w" "$deadline" || exit 0
        h2_pid="$(run_pid "$iter_log" hello 2)"
        printf 'run hello\n' >&8;  log "[inject] sent: run hello (e2e #3 — band 4/4, pool full)"
        while [[ $(cmd_count "$iter_log") -lt 34 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        w=$((w+1)); wait_count "$iter_log" "wait pid=" "$w" "$deadline" || exit 0
        h3_pid="$(run_pid "$iter_log" hello 3)"
        printf 'echo E2E_STORM_BEGIN\n' >&8;  log "[inject] sent: echo E2E_STORM_BEGIN"
        while [[ $(cmd_count "$iter_log") -lt 35 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_marker "$iter_log" "E2E_STORM_BEGIN" "$deadline" || exit 0
        printf 'run fetch\n' >&8;  log "[inject] sent: run fetch (storm refusal #1 — pool full)"
        while [[ $(cmd_count "$iter_log") -lt 36 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_marker "$iter_log" "pool-exhausted" "$deadline" || exit 0
        printf 'run fetch\n' >&8;  log "[inject] sent: run fetch (storm refusal #2)"
        while [[ $(cmd_count "$iter_log") -lt 37 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_count "$iter_log" "pool-exhausted" 2 "$deadline" || exit 0
        # 25) ps — the 4/4 census + four live parked rows (leak check).
        printf 'ps\n' >&8;  log "[inject] sent: ps (bands used=4/4 — the storm census)"
        while [[ $(cmd_count "$iter_log") -lt 38 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_marker "$iter_log" "bands used=4/4" "$deadline" || exit 0
        # 26) kill the three newest parked bands — the sweep+reap path
        #     must free them for reuse.
        printf 'kill %s\n' "${h3_pid:-0}" >&8;  log "[inject] sent: kill ${h3_pid:-0} (parked hello band)"
        while [[ $(cmd_count "$iter_log") -lt 39 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_count "$iter_log" "killed pid=" 2 "$deadline" || exit 0
        printf 'kill %s\n' "${h2_pid:-0}" >&8;  log "[inject] sent: kill ${h2_pid:-0} (parked hello band)"
        while [[ $(cmd_count "$iter_log") -lt 40 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_count "$iter_log" "killed pid=" 3 "$deadline" || exit 0
        printf 'kill %s\n' "${br_pid:-0}" >&8;  log "[inject] sent: kill ${br_pid:-0} (parked bulkread band)"
        while [[ $(cmd_count "$iter_log") -lt 41 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_count "$iter_log" "killed pid=" 4 "$deadline" || exit 0
        printf 'ps\n' >&8;  log "[inject] sent: ps (three kill rows beside still-parked FR)"
        while [[ $(cmd_count "$iter_log") -lt 42 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 27) respawn on reaped bands — the pool recovers post-storm.
        printf 'run fetch\n' >&8;  log "[inject] sent: run fetch (post-storm respawn onto a reaped band)"
        while [[ $(cmd_count "$iter_log") -lt 43 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        w=$((w+1)); wait_count "$iter_log" "wait pid=" "$w" "$deadline" || exit 0
        # 28) busy-domain kill: FR holds vfs+tmpfs leases mid-session —
        #     kill it, then call into both services it leased.
        printf 'kill %s\n' "${fr_pid:-0}" >&8;  log "[inject] sent: kill ${fr_pid:-0} (busy domain mid-lease — vfs/tmpfs epoch holder)"
        while [[ $(cmd_count "$iter_log") -lt 44 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_count "$iter_log" "killed pid=" 5 "$deadline" || exit 0
        printf 'cat hello.txt\n' >&8;  log "[inject] sent: cat hello.txt (vfs serves after its leaseholder died)"
        while [[ $(cmd_count "$iter_log") -lt 45 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'cat tmp:hello.tmp\n' >&8;  log "[inject] sent: cat tmp:hello.tmp (tmpfs serves post-kill)"
        while [[ $(cmd_count "$iter_log") -lt 46 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'run fetch\n' >&8;  log "[inject] sent: run fetch (fresh requester binds vfs post-kill)"
        while [[ $(cmd_count "$iter_log") -lt 47 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        w=$((w+1)); wait_count "$iter_log" "wait pid=" "$w" "$deadline" || exit 0
        # 29) respawn a parked program onto the freed band (init-side
        #     spawn still works after churn), then kill it again.
        printf 'run hello\n' >&8;  log "[inject] sent: run hello (e2e #4 — respawn on reaped band)"
        while [[ $(cmd_count "$iter_log") -lt 48 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        w=$((w+1)); wait_count "$iter_log" "wait pid=" "$w" "$deadline" || exit 0
        h4_pid="$(run_pid "$iter_log" hello 4)"
        printf 'kill %s\n' "${h4_pid:-0}" >&8;  log "[inject] sent: kill ${h4_pid:-0}"
        while [[ $(cmd_count "$iter_log") -lt 49 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_count "$iter_log" "killed pid=" 6 "$deadline" || exit 0
        printf 'run filereader\n' >&8;  log "[inject] sent: run filereader (e2e #2 — re-lease vfs/tmpfs)"
        while [[ $(cmd_count "$iter_log") -lt 50 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        w=$((w+1)); wait_count "$iter_log" "wait pid=" "$w" "$deadline" || exit 0
        # 30) lifecycle census + dead-record legs: status on a killed
        #     row serves it; a service pid refuses KILL authority;
        #     999 misses typed; a second kill reads already-exited.
        printf 'ps\n' >&8;  log "[inject] sent: ps (post-storm census — respawned FR parked)"
        while [[ $(cmd_count "$iter_log") -lt 51 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        svc_pid="$(grep -aoE '  pid [0-9]+' "$iter_log" | head -n1 | grep -oE '[0-9]+' || true)"
        printf 'status %s\n' "${h4_pid:-0}" >&8;  log "[inject] sent: status ${h4_pid:-0} (the killed record serves)"
        while [[ $(cmd_count "$iter_log") -lt 52 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'kill %s\n' "${svc_pid:-0}" >&8;  log "[inject] sent: kill ${svc_pid:-0} (service pid -> not-spawned)"
        while [[ $(cmd_count "$iter_log") -lt 53 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_marker "$iter_log" "not-spawned" "$deadline" || exit 0
        printf 'status 999\n' >&8;  log "[inject] sent: status 999 (no-such-pid)"
        while [[ $(cmd_count "$iter_log") -lt 54 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_marker "$iter_log" "no-such-pid" "$deadline" || exit 0
        printf 'kill %s\n' "${h4_pid:-0}" >&8;  log "[inject] sent: kill ${h4_pid:-0} (dead row -> already-exited)"
        while [[ $(cmd_count "$iter_log") -lt 55 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_marker "$iter_log" "already-exited" "$deadline" || exit 0
        # 31) IPC burst — five back-to-back round trips with no pause.
        printf 'ls\n' >&8;  log "[inject] sent: ls (IPC burst 1/5)"
        while [[ $(cmd_count "$iter_log") -lt 56 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'cat hello.txt\n' >&8;  log "[inject] sent: cat hello.txt (burst 2/5)"
        while [[ $(cmd_count "$iter_log") -lt 57 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'ps\n' >&8;  log "[inject] sent: ps (burst 3/5)"
        while [[ $(cmd_count "$iter_log") -lt 58 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'cat tmp:hello.tmp\n' >&8;  log "[inject] sent: cat tmp:hello.tmp (burst 4/5)"
        while [[ $(cmd_count "$iter_log") -lt 59 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'ls\n' >&8;  log "[inject] sent: ls (burst 5/5)"
        while [[ $(cmd_count "$iter_log") -lt 60 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 32) honest close — release the epoch, park (not shutdown).
        printf 'quit\n' >&8;  log "[inject] sent: quit (post-storm park)"
        wait_marker "$iter_log" "veridian> quit" "$deadline" || true
        sleep 4
    ) &
    inject_pid=$!

    set +e
    "$qemu_bin" "${qemu_args[@]}" >>"$iter_log" 2>&1 &
    qemu_pid=$!
    end_s=$(( $(date +%s) + timeout_s ))
    # A finished injector means `quit` echoed and the REPL parked —
    # close the run on SIGTERM instead of idling to the timeout
    # (a stuck injector still earns the designed deadline kill).
    while [[ $(date +%s) -lt $end_s ]]; do
        if ! kill -0 "$qemu_pid" 2>/dev/null; then break; fi
        if ! kill -0 "$inject_pid" 2>/dev/null; then
            sleep 3
            kill -TERM "$qemu_pid" 2>/dev/null || true
            break
        fi
        sleep 1
    done
    kill -TERM "$qemu_pid" 2>/dev/null || true
    wait "$qemu_pid" 2>/dev/null
    status=$?
    set -e

    kill "$inject_pid" 2>/dev/null || true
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

    # n-U-2: only pre-claim SYS_PRINT chains and the door-receipt
    # chain are scannable; the CHAIN_HELD_* arrays document what the
    # claim diverts into UART_HELD (unscanned by design).
    a_ok=0; r_ok=0; b_ok=0; v_ok=0; g_ok=0; c_ok=0; w_ok=0; o_ok=0
    scan_chain "A" "$i" "$scan_log" "${CHAIN_A[@]}" && a_ok=1 || true
    scan_chain "R" "$i" "$scan_log" "${CHAIN_R[@]}" && r_ok=1 || true
    scan_chain "B" "$i" "$scan_log" "${CHAIN_B[@]}" && b_ok=1 || true
    scan_chain "V" "$i" "$scan_log" "${CHAIN_V[@]}" && v_ok=1 || true
    if [[ "$with_assistant" -eq 1 ]]; then
        scan_chain "G" "$i" "$scan_log" "${CHAIN_G[@]}" && g_ok=1 || true
    else
        g_ok=1
    fi
    scan_chain "C" "$i" "$scan_log" "${CHAIN_C[@]}" && c_ok=1 || true
    scan_chain "WIRE" "$i" "$scan_log" "${CHAIN_WIRE[@]}" && w_ok=1 || true
    o_ok=0
    for pair in "${ORDER_PAIRS[@]}"; do
        scan_order_pair "$i" "$scan_log" "$pair" || o_ok=1
    done
    if [[ "$with_assistant" -eq 1 ]]; then
        for pair in "${ORDER_PAIRS_ASSIST[@]}"; do
            scan_order_pair "$i" "$scan_log" "$pair" || o_ok=1
        done
    fi
    [[ "$o_ok" -eq 0 ]] && echo "iter${i}_order_pairs=all_honored" >> "$cmd_side" || true

    # Fail-pattern scan — absence matters as much as marker presence.
    # NOTE: `reason=busy` is deliberately NOT a failure here (the
    # shell's epoch HELLOs retry on busy by contract); a lapsed
    # `[ASK] prompt-lapsed` leg is honest TCG evidence, not a failure.
    for failpat in "FAIL" "PANIC" "panic" "unhandled" "MISMATCH" "VBLK_LEGACY_MODE" "VFS_LEGACY_MODE" "VBLK_RDI_MISMATCH" "VFS_RDI_MISMATCH" "VFS_DDENV_FAIL" "SHELL_RDI_MISMATCH" "SHELL_DDENV_FAIL" "FETCH_RDI_MISMATCH" "ASK_RDI_MISMATCH" "BENCH_RDI_MISMATCH" "not-a-domain-spawn" "spawn denied" "spawn deferred" "claim failed" "VBLK_DMA_DOMAIN_CREATE_FAILED" "VBLK_DDENV_FAIL" "reason=no-hello" "reason=no-session" "reason=malformed" "reason=fault" "reason=blk-lookup" "reason=blk-hello" "reason=mount" "reason=vfs-register" "WGT_REFUSED" "WGT_FAIL" "WGT_SKIP" "RDI_MISMATCH" "ddenv-not-claims-free" "reason=provider-absent" "reason=read-empty" "reason=assistant-absent" "reason=prompt-refused" "reason=pull-stale" "ioport-enable" "irq4-bind" "irq4-ack" "rx-wait" "console-register" "shell-register" "console-absent" "console-hello" "door NOT armed" "door dead" "serving unregistered" "pm: door absent"; do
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

    # e2e-userland-services: `pool-exhausted` is a typed refusal the
    # storm leg mints ON PURPOSE — honest evidence only inside the
    # E2E_STORM_BEGIN window. A PRE-storm hit is a band leak -> fail.
    storm_ln="$(grep -anF 'E2E_STORM_BEGIN' "$iter_log" | head -n1 | cut -d: -f1 || true)"
    storm_ln="${storm_ln:-999999999}"
    pre_hit="$(grep -anF 'pool-exhausted' "$iter_log" | awk -F: -v s="$storm_ln" '$1<s{print;exit}' || true)"
    if [[ -n "$pre_hit" ]]; then
        echo "iter${i}_fail_pattern=pool-exhausted(pre-storm):$pre_hit" >> "$cmd_side"
        [[ "$overall_status" -eq 0 ]] && overall_status=1
    fi

    # Corroboration detail: the wire bytes the script produced.
    for detail in "[SHELL] write name=tmp:hello.tmp bytes=8" "read-only" "tag=read-only" "[SHELL] ls ns=vfs" "[SHELL] ls ns=tmpfs" "VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk" "[FETCH] ns=vfs path=hello.txt bytes=56" "[ASK] sid=" "[ASK] emitted=" "[BENCH] iters=4096" "[SPAWN] run fetch -> band" "[SPAWN] run ask -> band" "[SPAWN] run bench -> band" "[SPAWN] run bye -> band" "[SPAWN] run filereader -> band" "[SPAWN] run hello -> band" "[BYE] exit" "[FR] bound vfs=" "[FR] parking epochs-held" "[SHELL] ask sid=" "[SHELL] ask done bytes=" "state=live" "killed pid=" "kill hello" "bands used=" "no-such-program" "not-found" "processes (pm door LIST):" "console epoch released" "platform claim minted" "irq4 fired" "rx drained n=" "E2E_STORM_BEGIN" "pool-exhausted" "bands used=4/4" "[ECHO] argv[0]=" "[ECHO] envc=" "[ECHO] exit code=" "[BR] lookup vfs=" "[BR] bound vfs=" "[BR] parked" "[SPAWN] run echo -> band" "[SPAWN] run bulkread -> band" "[SPAWN] reaped band" "[SPAWN] killed band" "[BYE] exit code=7" "not-spawned" "no-such-pid" "already-exited" "kill bulkread" "kill filereader" "U3WIRE" "veridian> " "spawned fetch pid=" "spawned ask pid=" "spawned bench pid=" "spawned bye pid=" "spawned filereader pid=" "spawned hello pid=" "spawned echo pid=" "spawned bulkread pid=" "wait pid=" "exited code=7" "exited code=3" "exited code=1" " running" "live bootcheck" "live shell" "live tmpfs" "live pm"; do
        line="$(grep -anF "$detail" "$scan_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done
    # Count-pinned evidence: one fetch, one ask, one bench — each
    # exit marker exactly once (the band reaped clean); the typed
    # refusals exactly once each.
    echo "iter${i}_fetch_exit_count=$(grep -acF '[FETCH] exit' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_ask_exit_count=$(grep -acF '[ASK] exit' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_bench_exit_count=$(grep -acF '[BENCH] exit' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_fetch_ns_vfs_count=$(grep -acF '[FETCH] ns=vfs' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_ask_emitted_count=$(grep -acF '[ASK] emitted=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_bench_done_count=$(grep -acF '[BENCH] done' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_spawned_run_count=$(grep -acF '[SPAWN] run ' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_ask_done_count=$(grep -acF '[SHELL] ask done bytes=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_hello_done_count=$(grep -acF '[HELLO] done' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_killed_pid_count=$(grep -acF 'killed pid=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_bands_used_count=$(grep -acF 'bands used=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_bye_exit_count=$(grep -acF '[BYE] exit' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_fr_parking_count=$(grep -acF '[FR] parking epochs-held' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_no_such_program_count=$(grep -acF 'no-such-program' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_read_only_err_count=$(grep -acF 'tag=read-only' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_not_found_count=$(grep -acF 'tag=not-found' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_ls_vfs_count=$(grep -acF '[SHELL] ls ns=vfs' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_ls_tmpfs_count=$(grep -acF '[SHELL] ls ns=tmpfs' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_cmd_count=$(grep -acF '[SHELL] cmd=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_prompt_count=$(grep -acF 'veridian> ' "$scan_log" || true)" >> "$cmd_side"
    # e2e-userland-services sustained-leg receipts.
    echo "iter${i}_echo_exit_count=$(grep -acF '[ECHO] exit code=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_br_parked_count=$(grep -acF '[BR] parked' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_reaped_band_count=$(grep -acF '[SPAWN] reaped band' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_killed_band_count=$(grep -acF '[SPAWN] killed band' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_not_spawned_count=$(grep -acF 'not-spawned' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_no_such_pid_count=$(grep -acF 'no-such-pid' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_already_exited_count=$(grep -acF 'already-exited' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_storm_begin_count=$(grep -acF 'E2E_STORM_BEGIN' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_pool_exhausted_count=$(grep -acF 'pool-exhausted' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_status_cmd_count=$(grep -acF 'cmd=status' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_fr_alive_count=$(grep -acF '[FR] alive' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_wire_spawned_count=$(grep -acF 'state=live' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_wire_wait_count=$(grep -acF 'wait pid=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_wire_running_count=$(grep -acF ' running' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_wire_exited_count=$(grep -acF 'exited code=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_wire_ask_echo_count=$(grep -acF 'veridian> ask ' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_wire_quit_echo_count=$(grep -acF 'veridian> quit' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_gp_debug_count=$(grep -acF 'GP DEBUG' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_rx_byte_count=$(grep -acF '[CONSOLE] rx byte=' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_busy_err_count=$(grep -acF 'reason=busy' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_prompt_lapsed_count=$(grep -acF 'prompt-lapsed' "$scan_log" || true)" >> "$cmd_side"
    echo "iter${i}_manifest_member_count=${#manifest_rows[@]}" >> "$cmd_side"
    echo "iter${i}_tar_member_count=${#tar_entries[@]}" >> "$cmd_side"

    {
        echo "iter${i}_exit_status=$status"
        if [[ "$status" -eq 124 ]]; then
            echo "iter${i}_timeout_status=timed_out"
        else
            echo "iter${i}_timeout_status=not_timed_out"
        fi
        if [[ "$a_ok" -eq 1 && "$r_ok" -eq 1 && "$b_ok" -eq 1 && "$v_ok" -eq 1 && "$g_ok" -eq 1 && "$c_ok" -eq 1 && "$w_ok" -eq 1 && "$o_ok" -eq 0 ]]; then
            echo "iter${i}_marker_chains=all_present_in_order"
        else
            echo "iter${i}_marker_chains=BROKEN"
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status chains=$([[ $a_ok -eq 1 ]] && echo -n A || echo -n 'A!')$([[ $r_ok -eq 1 ]] && echo -n R || echo -n 'R!')$([[ $b_ok -eq 1 ]] && echo -n B || echo -n 'B!')$([[ $v_ok -eq 1 ]] && echo -n V || echo -n 'V!')$([[ $g_ok -eq 1 ]] && echo -n G || echo -n 'G!')$([[ $c_ok -eq 1 ]] && echo -n C || echo -n 'C!')$([[ $w_ok -eq 1 ]] && echo -n WIRE || echo -n 'WIRE!')$([[ $o_ok -eq 0 ]] && echo -n O || echo -n 'O!') log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    # 143 = SIGTERM post-quit close (the injector finished its script);
    # 124 = injector stuck on a missing marker and the deadline hit.
    if [[ "$status" -ne 0 && "$status" -ne 124 && "$status" -ne 143 && "$overall_status" -eq 0 ]]; then
        overall_status="$status"
    fi
done

{
    echo "timestamp_end=$(date -Iseconds)"
    echo "exit_status=$overall_status"
} >> "$cmd_side"

log "[DONE] sidecar=$cmd_side"
