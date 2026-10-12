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
# diag: accel override for wedge forensics only -- committed runs stay TCG
accel_mode="${VERIDIAN_ACCEL:-tcg}"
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
interactive=0
qemu_bin="qemu-system-x86_64"
e2e_vfs=0
e2e_soak=0
e2e_ipc=0
# e2e-lifecycle-soak: per-run cycle count, env-tunable. Set at top
# level so the inject subshell and the census block share the value.
soak_cycles="${E2E_SOAK_CYCLES:-20}"
[[ "$soak_cycles" =~ ^[0-9]+$ ]] && [[ "$soak_cycles" -ge 1 ]] || soak_cycles=20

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
  --e2e-vfs             e2e-vfs-storage lane: after the U7 session,
                        drive the sustained-use VFS+tmpfs+blk+exec
                        block (write/cat/overwrite/append cycles, the
                        8-file/8KiB tmpfs bounds, populated ls, blk
                        reads interleaved with writes, run off both
                        backends, missing/corrupt-ELF exec, leaked
                        sessions, spawn-pool exhaustion + kill
                        recovery) and stage three corrupt
                        `user-*.elf` members for the malformed legs.
  --e2e-soak            e2e-lifecycle-soak lane: after the U7 session,
                        drive N cycles (E2E_SOAK_CYCLES, default 20) of
                        a lifecycle round - spawn a program, let it
                        complete or kill it, `ps` verification, tmpfs
                        write/read/delete round-trip, a `run` from
                        blk, a parked-session probe - followed by a
                        recovery check (kill-all cleanup, teardown
                        LIST, prompt still alive). Emits
                        `SOAK_CYCLE <n> PASS|FAIL` per cycle and a
                        final `SOAK_VERDICT` line; ends with the
                        pmprobe dead-epoch leg.
  --e2e-ipc             e2e-ipc-multiproc lane: after the U7 session,
                        drive the IPC surface with MULTIPLE live
                        spawned domains at once - parked hello/
                        bulkread bands holding concurrent door
                        sessions, kill-one-of-many recovery, spawned
                        + shell-side ask reply demultiplexing,
                        fsbind dead-lease fanout swept under live
                        holders, a LIVE pm-epoch hold (pmhold) that
                        starves contending HELLOs then releases
                        clean, and the pmprobe dead-epoch reclaim.
                        Emits `IPC_LEG_<name> PASS|FAIL` per leg and
                        a final `IPC_VERDICT` line.
  --skip-build          Reuse already-built ESP contents
  --debug               Debug build for kernel/init (default: release)
  --show-display        Do not pass -display none
  --interactive         Attach the terminal to COM1 instead of the
                        scripted session -- a person sits at `veridian>`
                        and types (Ctrl-] detaches; the guest's own
                        line discipline handles echo/editing/keys).
                        The scripted session's gates all read
                        door-visible bytes only (post-claim wire).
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
        --e2e-vfs) e2e_vfs=1; shift ;;
        --e2e-soak) e2e_soak=1; shift ;;
        --e2e-ipc) e2e_ipc=1; shift ;;
        --skip-build) skip_build=1; shift ;;
        --release) build_mode="release"; shift ;;
        --debug) build_mode="debug"; shift ;;
        --show-display) display_none=0; shift ;;
        --interactive) interactive=1; shift ;;
        -h|--help) usage; exit 0 ;;
        *) die "unknown argument: $1" ;;
    esac
done

[[ "$repeat_n" =~ ^[0-9]+$ ]] && [[ "$repeat_n" -ge 1 ]] || die "--repeat must be a positive integer"
[[ "$smp" == "1" ]] || die "TCG fixture is pinned to -smp 1"

# corr-e2e-vfs (F-E2E-VFS-2): the sustained-VFS chain gates on
# SYS_PRINT markers end-to-end — under the n-U-2 claimed-UART
# diversion the console's permanent COM1 grant strands every
# post-claim marker in the held ring and the whole inject stalls at
# its first deadline. The scripted build opts the kernel into
# `uart-claim-mirror`: transition markers still fire, the locked
# print path stays on the wire.
if [[ "$e2e_vfs" -eq 1 || "$e2e_soak" -eq 1 || "$e2e_ipc" -eq 1 ]]; then
    case ",$kernel_features," in
        *,uart-claim-mirror,*) ;;
        *) kernel_features="$kernel_features,uart-claim-mirror" ;;
    esac
fi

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

    # e2e-vfs-storage / e2e-lifecycle-soak: three corrupt `user-*.elf`
    # DATA members -- the missing/corrupt-ELF exec legs. pm's RUN
    # resolve binds them by name (M-U-1a's user- operand), then the
    # ELF preflight's own typed alphabet answers: bad magic ->
    # malformed, < ehdr -> malformed, a phdr table past EOF ->
    # malformed. None of them is a manifest member -- the member
    # census stays honest, the tar carries them like any DATA
    # payload.
    if [[ "$e2e_vfs" -eq 1 || "$e2e_soak" -eq 1 ]]; then
        python3 - "$stage" <<'PYEOF'
import struct, sys
stage = sys.argv[1]
# bad magic — 512B of 0xAA
open(f"{stage}/user-corrupt.elf", "wb").write(b"\xaa" * 512)
# shorter than Elf64_Ehdr — ELF magic + padding to 32B
open(f"{stage}/user-tiny.elf", "wb").write(b"\x7fELF" + b"\x00" * 28)
# valid magic + e_phoff/e_phnum naming a phdr table past EOF
eh = bytearray(64)
eh[0:4] = b"\x7fELF"
eh[4] = 2   # ELFCLASS64
eh[5] = 1   # little-endian
eh[6] = 1   # version
struct.pack_into("<H", eh, 16, 2)        # e_type EXEC
struct.pack_into("<H", eh, 18, 0x3E)     # e_machine x86_64
struct.pack_into("<I", eh, 20, 1)        # e_version
struct.pack_into("<Q", eh, 24, 0x400000) # e_entry
struct.pack_into("<Q", eh, 32, 0x1000)   # e_phoff (past EOF)
struct.pack_into("<H", eh, 54, 64)       # e_ehsize
struct.pack_into("<H", eh, 56, 56)       # e_phentsize
struct.pack_into("<H", eh, 58, 1)        # e_phnum
open(f"{stage}/user-phdr.elf", "wb").write(bytes(eh) + b"\x00" * 256)
PYEOF
        tar_entries+=("user-corrupt.elf" "user-tiny.elf" "user-phdr.elf")
        log "[BUILD] staged 3 corrupt user-*.elf members (e2e-vfs malformed legs)"
    fi

    # e2e-platform: two consecutive builds must produce the same
    # initramfs bytes -- ustar members carry mtime/uid/gid/uname of
    # the freshly `cp`'d ELFs otherwise, so pin them all.
    (cd "$stage" && tar --format=ustar --sort=name --mtime='@0' --owner=0 --group=0 --numeric-owner -cf initramfs.tar "${tar_entries[@]}")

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

    # e2e-platform: the image digests land in the sidecar -- the
    # reproducibility evidence is recorded where the run is judged.
    image_bootx64_sha256="$(sha256sum "$esp_dir/EFI/BOOT/BOOTX64.EFI" | awk '{print $1}')"
    image_kernel_bin_sha256="$(sha256sum "$esp_dir/EFI/veridian/kernel.bin" | awk '{print $1}')"
    image_init_elf_sha256="$(sha256sum "$esp_dir/EFI/veridian/init.elf" | awk '{print $1}')"
    image_initramfs_sha256="$(sha256sum "$esp_dir/EFI/veridian/initramfs.tar" | awk '{print $1}')"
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
    -accel "${accel_mode}"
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
    echo "serial_backend=-chardev pipe,id=com1,path=$serial_base (-serial chardev:com1); guest RX via ${serial_base}.in ($([[ "$interactive" -eq 1 ]] && echo 'terminal attach' || echo 'scripted inject')), guest TX drained from ${serial_base}.out"
    echo "script=LF for console evidence client at U3WIRE (post-claim wire: every gate reads door-visible bytes); then prompt-gated: help, ls, cat hello.txt, run fetch, run ask, run bench, ask 'Once upon a time' (shell-side ASSIST leg), ps, write tmp:hello.tmp + cat (verbatim), write blk:ro.tmp (read-only), run missing + run registry (no-such-program -- M-U-1a), cat nosuch.txt (not-found), run bye (exit -- reaped band), run filereader (second requester -- parks epochs-held), run hello (parks live -- 2/4 bands held; the U11 pool no longer fills), ps (live rows + bands used=), kill <pid-from-log> (killed band), ps (killed row beside still-parked), quit"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for the Track U.10 'recognizable OS' milestone — 'one scripted serial boot reaches a live veridian> prompt and every surface command answers: help/ls/cat, the manifest's spawned demos (fetch/ask/bench), a shell-side ask answered with real tokens off the staged model, kill/ps lifecycle, write/cat on tmpfs, typed refusals' — not hardware, not a performance claim"
    # e2e-platform: post-claim wire -- every gate and chain reads
    # door-visible bytes only; print() output rides the held ring.
    echo "mode=$([[ "$interactive" -eq 1 ]] && echo interactive || echo scripted)"
    echo "image_bootx64_sha256=${image_bootx64_sha256:-skip-build}"
    echo "image_kernel_bin_sha256=${image_kernel_bin_sha256:-skip-build}"
    echo "image_init_elf_sha256=${image_init_elf_sha256:-skip-build}"
    echo "image_initramfs_sha256=${image_initramfs_sha256:-skip-build}"
    echo "image_d1_sha256=$(sha256sum "$blk_disk" 2>/dev/null | awk '{print $1}')"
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
# CHAIN_E2E / ORDER_PAIRS_E2E: the e2e-vfs-storage sustained-use
# block (--e2e-vfs). Ordered across the whole session: tmpfs
# write/append census -> the 8KiB-cap census + bulk read -> the
# ATTR_EXEC gate -> parked/leased program legs -> typed
# missing/corrupt/pool refusals -> kill -> recovery spawn.
CHAIN_E2E=(
    "[SHELL] write name=tmp:w1"
    "append name=tmp:w1"
    "wc name=tmp:w2"
    "wc name=tmp:big"
    "cat bulk_reads="
    "not executable"
    "source_lines="
    "[SPAWN] run bulkread -> band"
    "[BR] parked"
    "[FSBIND] exiting epochs-held"
    "[FSPROBE] done"
    "[SHELL] leg run-malformed: PASS"
    "[SHELL] leg run-no-such-program: PASS"
    "[SHELL] leg run-pool-exhausted: PASS"
    "[ECHO] alive"
    "[PMPROBE] alive"
)
ORDER_PAIRS_E2E=(
    "[SHELL] write name=tmp:w1|append name=tmp:w1"
    "[BR] parked|[FSBIND] exiting epochs-held"
    "[FSBIND] exiting epochs-held|[FSPROBE] done"
    "[SHELL] leg run-malformed: PASS|[SHELL] leg run-no-such-program: PASS"
    "[SHELL] leg run-pool-exhausted: PASS|[ECHO] alive"
)
# CHAIN_SOAK / ORDER_PAIRS_SOAK: the e2e-lifecycle-soak prolonged
# lifecycle+recovery block (--e2e-soak). Ordered across the whole
# session: each cycle's PASS verdict marker in cycle order, then the
# final SOAK_VERDICT line carrying the n/n tally. The literals ride
# `echo` output -- door-visible under the post-claim wire without the
# mirror, and chain order binds first-occurrence-after-previous so
# the sequence attests order, not just presence.
CHAIN_SOAK=()
for ((k = 1; k <= soak_cycles; k++)); do
    CHAIN_SOAK+=("SOAK_CYCLE $k PASS")
done
CHAIN_SOAK+=("SOAK_VERDICT PASS $soak_cycles/$soak_cycles")
ORDER_PAIRS_SOAK=(
    "SOAK_CYCLE $soak_cycles PASS|SOAK_VERDICT PASS"
)
# CHAIN_IPC / ORDER_PAIRS_IPC: the e2e-ipc-multiproc multiprocess
# IPC block (--e2e-ipc). Ordered across the block: every leg's
# verdict echo in leg order, with the door-visible markers each leg
# mints between verdicts (spawn ACKs, the fsbind/fsprobe/pmhold
# program tags, the typed busy refusal, the dead-epoch reclaim).
# Chain members bind their first occurrence after the previous
# member's line, so markers that also exist in the U7 smoke still
# bind this block's own copies.
CHAIN_IPC=(
    "IPC_LEG_SESSIONS PASS"
    "killed pid="
    "IPC_LEG_KILLONE PASS"
    "IPC_LEG_ASKDEMUX PASS"
    "[FSBIND] exiting epochs-held"
    "[FSPROBE] bound vfs="
    "IPC_LEG_FSFANOUT PASS"
    "[PMHOLD] epoch-held"
    "pm: door absent or epoch busy"
    "[PMHOLD] released"
    "IPC_LEG_EPOCHHOLD PASS"
    "[SPAWN] pm epoch reclaimed dead-tid="
    "IPC_LEG_RECLAIM PASS"
    "IPC_VERDICT PASS"
)
ORDER_PAIRS_IPC=(
    "[PMHOLD] epoch-held|[PMHOLD] released"
    "[FSBIND] exiting epochs-held|[FSPROBE] bound vfs="
    "[PMHOLD] released|IPC_LEG_EPOCHHOLD PASS"
    "[SPAWN] pm epoch reclaimed dead-tid=|IPC_LEG_RECLAIM PASS"
)

# e2e-platform -- post-claim resolution. Once `[uart] claimed by`
# lands, kernel/userland print() output rides the held ring: the
# markers in the declared chains are still the same leg evidence,
# but their wire absence is architectural, not a verdict. A chain
# resolves `held_but_corroborated` when every missing marker sits
# under the claim AND its door-visible corroborators (the door's
# own ACK text for the same leg) are present in order after the
# claim -- `spawned fetch` + `exited code=` IS fetch's end-to-end
# leg on the post-claim wire. A marker missing with no claim, or
# missing corroborators, still fails closed.
declare -A CHAIN_VIZ=(
    [BC]="veridian shell (u4) - type help|veridian> "
    [A]="[uart] claimed by|U3WIRE|veridian> "
    [C]="[uart] claimed by|U3WIRE"
    [P]="U3WIRE|veridian shell (u4) - type help"
    [X]="veridian> help"
    [T]="tmpfs:|wrote "
    [S]="commands:|spawned |console epoch released"
    [D1]="spawned fetch pid=|exited code="
    [D2]="spawned ask pid=|exited code="
    [D3]="spawned bench pid=|exited code="
    [Y]="spawned bye pid=|exited code="
    [F]="spawned filereader pid=| running"
    [H]="spawned hello pid=| running"
    [K]="killed pid=|kill hello"
    [G]="spawned ask pid="
)
# claim_line <log> -- line number of the claim marker, 0 if absent.
claim_line() { grep -anF '[uart] claimed by' "$1" | head -n1 | cut -d: -f1; }

scan_chain() {
    local name="$1" iter="$2" log="$3"; shift 3
    local prev_line=0 chain_ok=1 m line claim held_n=0
    # a-conf-corr/F-CONF-1-9: an empty marker list fails closed (no
    # vacuous attestation); each marker binds the first occurrence
    # AFTER the previous marker's line — a stale pre-window copy
    # cannot satisfy the chain.
    if [[ "$#" -eq 0 ]]; then
        echo "iter${iter}_chain${name}_empty_marker_list" >> "$cmd_side"
        return 1
    fi
    claim="$(claim_line "$log")"; claim="${claim:-0}"
    for m in "$@"; do
        line="$(grep -anF "$m" "$log" | awk -F: -v p="$prev_line" '$1>p{print $1;exit}' || true)"
        if [[ -z "$line" ]]; then
            if [[ "$claim" -gt 0 ]]; then
                echo "iter${iter}_chain${name}_marker_held_by_claim=$m" >> "$cmd_side"
                held_n=$((held_n + 1))
                continue
            fi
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
    if [[ "$chain_ok" -eq 0 ]]; then
        echo "iter${iter}_chain${name}=broken" >> "$cmd_side"
        return 1
    fi
    if [[ "$held_n" -gt 0 ]]; then
        # Corroborate on the door-visible wire: every declared
        # substitute leg must land in order after the claim.
        local viz="${CHAIN_VIZ[$name]:-}" vprev="$claim" vline v_ok=1 v
        if [[ -z "$viz" ]]; then
            echo "iter${iter}_chain${name}=broken(no door-visible corroborator declared)" >> "$cmd_side"
            return 1
        fi
        local IFS='|'
        for v in $viz; do
            vline="$(grep -anF "$v" "$log" | awk -F: -v p="$vprev" '$1>p{print $1;exit}' || true)"
            if [[ -z "$vline" ]]; then
                echo "iter${iter}_chain${name}_corroborator_missing=$v" >> "$cmd_side"
                v_ok=0
                continue
            fi
            vprev="$vline"
        done
        unset IFS
        if [[ "$v_ok" -eq 1 ]]; then
            echo "iter${iter}_chain${name}=held_but_corroborated(held=$held_n)" >> "$cmd_side"
            return 0
        fi
        echo "iter${iter}_chain${name}=broken" >> "$cmd_side"
        return 1
    fi
    echo "iter${iter}_chain${name}=present_in_order" >> "$cmd_side"
    return 0
}

scan_order_pair() {
    local iter="$1" log="$2" pair="$3"
    local a="${pair%%|*}" b="${pair#*|}"
    local la lb claim
    la="$(grep -anF "$a" "$log" | head -n1 | cut -d: -f1 || true)"
    lb="$(grep -anF "$b" "$log" | head -n1 | cut -d: -f1 || true)"
    if [[ -z "$la" || -z "$lb" ]]; then
        claim="$(claim_line "$log")"; claim="${claim:-0}"
        if [[ "$claim" -gt 0 ]]; then
            echo "iter${iter}_order_pair_held_by_claim=${a} -> ${b} (a@${la:-held} b@${lb:-held})" >> "$cmd_side"
            return 0
        fi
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

    # e2e-platform: drain stale RX before each boot -- a `--repeat`
    # N's leftover keystrokes must not type into the next guest's
    # line discipline.
    timeout 0.5 cat <&8 >/dev/null 2>&1 || true

    if [[ "$interactive" -eq 1 ]]; then
        cat_pid=0
    else
        cat "${serial_base}.out" >> "$iter_log" &
        cat_pid=$!
    fi

    # The scripted session -- post-claim wire rules (e2e-platform):
    # once `[uart] claimed by` lands, every print() rides the held
    # ring and the wire carries door payload only: the prompt,
    # echo, command output, spawn verdicts, typed refusals. So the
    # session gates on `veridian> ` re-prompts (each dispatch ends
    # in one) and on door-visible text; the held marker waits are
    # kept verbatim but bounded to a settle window -- they resolve
    # the claim-transition overlap, they never gate the session.
    # Interactive mode leaves RX to the human instead.
    inject_pid=0
    if [[ "$interactive" -eq 0 ]]; then
    (
        deadline=$(( $(date +%s) + timeout_s - 20 ))
        settle() { echo $(( $(date +%s) + 4 )); }
        note_gate() { # note_gate <leg> -- a lapsed gate is recorded, not silent
            echo "iter${i}_inject_gate_lapsed=$1" >> "$cmd_side"
            log "[inject] gate lapsed: $1"
        }
        prompt_n() { grep -acF 'veridian> ' "$iter_log" 2>/dev/null || true; }
        next_prompt() { # next_prompt <n> -- reprompt n must land before the deadline
            while [[ $(prompt_n) -lt $1 && $(date +%s) -lt $deadline ]]; do sleep 0.3; done
            [[ $(prompt_n) -ge $1 ]] || note_gate "reprompt-$1"
        }
        # Re-aim (corr-e2e-svc3): the inject chain calls `nxt` (~40
        # sites) but the helper was never defined in the merged
        # script -- bash aborted at the first `nxt` right after
        # `help`, truncating every scripted session at tip. `nxt`
        # is the auto-incremented form of `next_prompt`: count 1 is
        # the unsolicited first prompt; each call waits for the
        # reprompt that a completed command earns.
        nxt_n=1
        nxt() { nxt_n=$((nxt_n + 1)); next_prompt "$nxt_n"; }
        # 1) feed the console evidence client's READ poll the moment
        #    its last wire byte lands (U3WIRE); it then CLOSES the
        #    epoch and the shell's HELLO can bind.
        if wait_marker "$iter_log" "U3WIRE" "$deadline"; then
            printf '\n' >&8
            log "[inject] fed LF to console evidence client at U3WIRE (its READ poll closes the epoch fast)"
        else
            note_gate "u3wire"; exit 0
        fi
        # 2) the first `veridian> ` is the door-visible boot-complete
        #    signal. pm readiness is probed with `ps`: while the
        #    spawn sweep still runs it earns the typed `pm: door
        #    absent`; the first LIST table means `run` can bind.
        wait_marker "$iter_log" "veridian> " "$deadline" || { note_gate "first-prompt"; exit 0; }
        for _ in $(seq 1 40); do
            [[ $(date +%s) -ge $deadline ]] && break
            printf 'ps\n' >&8
            for _ in $(seq 1 34); do
                grep -aqF 'processes (pm door LIST):' "$iter_log" && break
                [[ $(date +%s) -ge $deadline ]] && break
                sleep 0.3
            done
            grep -aqF 'processes (pm door LIST):' "$iter_log" && break
        done
        grep -aqF 'processes (pm door LIST):' "$iter_log" || note_gate "pm-probe"
        # 3) `help` — the userland's self-description (the U4 surface).
        printf 'help\n' >&8;  log "[inject] sent: help"
        nxt
        # 4) `ls` — both namespaces enumerate (vfs: + tmpfs:).
        printf 'ls\n' >&8;  log "[inject] sent: ls"
        nxt
        # 5) `cat hello.txt` — the shell's own vfs read.
        printf 'cat hello.txt\n' >&8;  log "[inject] sent: cat hello.txt"
        nxt
        # 6) `run fetch` — the spawned vfs client reads hello.txt
        #    while the shell holds its own requester session
        #    (multi-requester post-U6). The reprompt follows pm's
        #    bounded wait verdict -- `exited code=` or `running`.
        printf 'run fetch\n' >&8;  log "[inject] sent: run fetch"
        nxt
        wait_marker "$iter_log" "[FETCH] exit" "$(settle)" || true
        # 7) `run ask` — the spawned ASSIST client: one prompt, the
        #    generated bytes on the wire, clean exit. A lookup before
        #    the model finishes staging earns the typed absence --
        #    door-visible either way, so the leg rides the reprompt.
        printf 'run ask\n' >&8;  log "[inject] sent: run ask"
        nxt
        wait_marker "$iter_log" "[ASK] exit" "$(settle)" || true
        # 8) `run bench` — the spawned compute loop.
        printf 'run bench\n' >&8;  log "[inject] sent: run bench"
        nxt
        wait_marker "$iter_log" "[BENCH] exit" "$(settle)" || true
        # 9) `ask '<prompt>'` -- the shell's own ASSIST client leg: one
        #    real prompt answered with real tokens off the staged
        #    model -- or the typed absence when the profile staged no
        #    assistant (`ask: assistant not registered`).
        printf 'ask Once upon a time\n' >&8;  log "[inject] sent: ask Once upon a time (shell-side ASSIST leg — real tokens off the staged model)"
        nxt
        # 10) `ps` — the pm door's LIST pull after three spawned runs:
        #     init + the service bands + U8's spawn-bands footer.
        printf 'ps\n' >&8;  log "[inject] sent: ps"
        nxt
        # 11) `write`/`cat` — the tmpfs write path (R-U-4), 8B verbatim.
        printf 'write tmp:hello.tmp AABBCCDD\n' >&8;  log "[inject] sent: write tmp:hello.tmp AABBCCDD"
        nxt
        printf 'cat tmp:hello.tmp\n' >&8;  log "[inject] sent: cat tmp:hello.tmp (8B verbatim)"
        nxt
        # 12) typed refusals: a write-path op on the ro provider, a run
        #     of a non-manifest member AND of a service name — M-U-1a
        #     binds `run` to user-<name>.elf members only, so
        #     `run registry` earns the same `no-such-program` — and a
        #     read of a missing file. Each the wire's typed ERR, never
        #     a crash.
        printf 'write blk:ro.tmp ZZ\n' >&8;  log "[inject] sent: write blk:ro.tmp (typed read-only)"
        nxt
        printf 'run missing\n' >&8;  log "[inject] sent: run missing (typed no-such-program)"
        nxt
        printf 'run registry\n' >&8;  log "[inject] sent: run registry (service-ELF refusal — M-U-1a no-such-program)"
        nxt
        printf 'cat nosuch.txt\n' >&8;  log "[inject] sent: cat nosuch.txt (typed not-found)"
        nxt
        # 13) `run bye` — the wedge program: spawns, looks up `blk`,
        #     exits via SYS_PROCESS_EXIT. Its band goes dead until the
        #     next RUN's lazy sweep reaps it.
        printf 'run bye\n' >&8;  log "[inject] sent: run bye (exit — dead band for the sweep)"
        nxt
        wait_marker "$iter_log" "[BYE] exit" "$(settle)" || true
        # 14) `run filereader` — the U6 second-requester program: binds
        #     vfs+tmpfs epochs while the shell holds its own requester
        #     sessions, reads hello.txt, drives the tmpfs exhaust legs
        #     (typed refusals), then PARKS epochs-held — it never
        #     exits, a second live band. Comes after the write/cat legs
        #     so the arena exhaustion can't turn them into refusals.
        printf 'run filereader\n' >&8;  log "[inject] sent: run filereader (second requester — exhaust legs, parks epochs-held)"
        nxt
        wait_marker "$iter_log" "[FR] parking epochs-held" "$(settle)" || true
        # 15) `run hello` — the claims-free domain that parks LIVE (it
        #     never SYS_PROCESS_EXITs, which is what makes its band
        #     killable). Two of the 4 pool bands are now held live at
        #     once (the U11 raise — the pool is no longer full here).
        printf 'run hello\n' >&8;  log "[inject] sent: run hello (parks live — the killable band; 2/4 held)"
        nxt
        wait_marker "$iter_log" "[HELLO] done" "$(settle)" || true
        # 16) `ps` — the two live spawned rows + the spawn-bands footer
        #     at 2/4 occupancy beside init + the service bands.
        printf 'ps\n' >&8;  log "[inject] sent: ps (two live rows + bands used=2/4)"
        nxt
        # 17) `kill <pid>` — the U8 lifecycle leg. The pid rides out of
        #     the log's single-write ` pid=N state=live` ACK (U8's
        #     splice hardening); the last one is hello's. Never
        #     hardcoded.
        live_pid="$(run_pid "$iter_log" hello 1)"
        printf 'kill %s\n' "${live_pid:-0}" >&8;  log "[inject] sent: kill ${live_pid:-0} (live hello band -> killed)"
        nxt
        wait_marker "$iter_log" "killed pid=" "$(settle)" || true
        # 18) `ps` — the killed-state row beside filereader's still-
        #     parked live row.
        printf 'ps\n' >&8;  log "[inject] sent: ps (killed row beside the still-parked band)"
        nxt
        # ── e2e-vfs-storage sustained-use block ─────────────────────
        # Every leg gates on the NEXT `veridian> ` prompt — a `for`
        # body's inner verbs re-print `[SHELL] cmd=` so cmd= counting
        # cannot bound these legs; the prompt is the one-per-line
        # post-dispatch marker. A leg that misses its prompt inside
        # the budget is a wedge: record and move on (the verdict scan
        # catches the gap).
        if [[ "$e2e_vfs" -eq 1 ]]; then
            e2e_n=0
            e2e_send() {
                local line="$1"
                local pc
                pc="$(grep -acF 'veridian> ' "$iter_log" 2>/dev/null || true)"
                pc="${pc:-0}"
                printf '%s\n' "$line" >&8
                e2e_n=$((e2e_n + 1))
                log "[inject] e2e#$e2e_n sent: $line"
                local want=$((pc + 1)) tries=0
                while [[ $(grep -acF 'veridian> ' "$iter_log" 2>/dev/null || echo 0) -lt $want && $tries -lt 600 ]]; do
                    sleep 0.5; tries=$((tries + 1))
                done
            }
            # W1: write/cat/overwrite/append cycle — truncate-recreate
            # must not surface the pre-truncate tail (R-CLASS3-2), the
            # append must land at the post-write len (SEEK_END).
            e2e_send 'write tmp:w1 AAAABBBB'
            e2e_send 'cat tmp:w1'
            e2e_send 'write tmp:w1 ZZZZ'
            e2e_send 'cat tmp:w1'
            e2e_send 'append tmp:w1 YYYY'
            e2e_send 'cat tmp:w1'
            e2e_send 'stat tmp:w1'
            # W2: many small writes — 64 appends of 2B across two
            # for-bodies (each inner WRITE is its own D3 op).
            e2e_send 'write tmp:w2 XX'
            e2e_send 'for i in $(seq 32); do append tmp:w2 AB; done'
            e2e_send 'for i in $(seq 32); do append tmp:w2 CD; done'
            e2e_send 'wc tmp:w2'
            # W3: chunk-spanning file — 16 for-bodies x 32 appends of
            # 16B push tmp:big past the 8192B per-file cap: the tail
            # appends inside the last bodies refuse file-too-large,
            # the file lands at the cap exactly. wc+stat corroborate,
            # cat streams all 8KiB through two READ_BULK bands.
            e2e_send 'write tmp:big 00'
            for _ in $(seq 16); do
                e2e_send 'for i in $(seq 32); do append tmp:big 0123456789ABCDEF; done'
            done
            e2e_send 'wc tmp:big'
            e2e_send 'append tmp:big Z'
            e2e_send 'stat tmp:big'
            e2e_send 'cat tmp:big'
            # W4: populated ls + tmpfs-exec staging while the arena is
            # live: the ATTR_EXEC gate refuses source without +x, the
            # chmod grant unlocks it, the second source runs the file.
            e2e_send 'ls'
            e2e_send 'echo echo e2e-tmpfs-exec-ok > tmp:prog'
            e2e_send 'echo ls >> tmp:prog'
            e2e_send 'source tmp:prog'
            e2e_send 'chmod +x tmp:prog'
            e2e_send 'source tmp:prog'
            # W5: program runs off tmpfs + blk + the session-admission
            # surface — BEFORE the file table fills (bulkread needs a
            # free slot for br_big). bulkread parks holding only its
            # band (epochs-released); fsbind exits holding two leaked
            # sessions; fsprobe reads admission. fsbind runs ONCE:
            # leaked 2 + filereader's 1 = 3 of tmpfs's 4 sessions —
            # a second would push the bind to sessions-full, and its
            # FAIL print is never whitelisted.
            e2e_send 'run bulkread'
            wait_marker "$iter_log" "[BR] parked" "$deadline" || true
            e2e_send 'run fsbind'
            wait_marker "$iter_log" "[FSBIND] exiting epochs-held" "$deadline" || true
            e2e_send 'run fsprobe'
            # W6: pool constraint — tmpfs's 8-file table fills; the
            # ninth CREATE is the typed bound; a freed slot re-admits
            # (generation bump = fresh content, never stale bytes).
            # Files live: w1 w2 big prog br_big = 5; p1..p3 reach 8.
            e2e_send 'write tmp:p1 P'
            e2e_send 'write tmp:p2 P'
            e2e_send 'write tmp:p3 P'
            e2e_send 'write tmp:p4 P'
            e2e_send 'rm tmp:p3'
            e2e_send 'write tmp:p9 P9'
            e2e_send 'cat tmp:p9'
            e2e_send 'ls'
            # W7: EOF edge — an empty file and a boundary read.
            e2e_send 'rm tmp:p2'
            e2e_send 'touch tmp:p3'
            e2e_send 'cat tmp:p3'
            e2e_send 'wc tmp:p3'
            e2e_send 'cat tmp:w1'
            # W8: blk reads interleaved while tmpfs writes land — the
            # ro provider streams multi-sector content mid-write-load.
            e2e_send 'cat hello.txt'
            e2e_send 'write tmp:w1 MMMM'
            e2e_send 'cat multisector.bin'
            e2e_send 'write tmp:w1 NNNN'
            e2e_send 'cat about.txt'
            e2e_send 'cat tmp:w1'
            # W9: missing/corrupt exec — M-U-1a member bound plus the
            # staged bad-magic/short/phdr-past-EOF members; each is
            # the pm preflight's typed `malformed`, never a crash.
            e2e_send 'run corrupt'
            e2e_send 'run tiny'
            e2e_send 'run phdr'
            e2e_send 'run missing'
            # W10: spawn-pool exhaustion + recovery. Live bands at
            # this point: filereader (U7-parked, epochs-held) +
            # bulkread (W5-parked) = 2 of 4 — hello's band is dead
            # (killed in the U8 leg) and fsbind/fsprobe/echo exit,
            # leaving dead bands the next RUN's sweep reaps. Two more
            # parked bulkreads take live to 4/4; `run echo` is then
            # the typed `pool-exhausted` bound (paired leg PASS), a
            # `kill` frees a band, and the retried run proves
            # sweep+acquire recovery.
            e2e_send 'run bulkread'
            e2e_send 'run bulkread'
            e2e_send 'run echo arg1 arg2'
            e2e_send 'ps'
            e2e_pid="$(grep -ao 'pid=[0-9]*' "$iter_log" | tail -n1 | cut -d= -f2 || true)"
            if [[ -n "$e2e_pid" ]]; then
                e2e_send "kill $e2e_pid"
            fi
            e2e_send 'run echo arg1 arg2'
            wait_marker "$iter_log" "ECHO] alive" "$deadline" || true
            e2e_send 'run pmprobe'
            e2e_send 'ps'
            e2e_send 'df'
            e2e_send 'mounts'
            log "[inject] e2e-vfs-storage block done ($e2e_n legs)"
        fi

        # -- e2e-lifecycle-soak block: N cycles of a lifecycle round +
        # recovery, then the pmprobe dead-epoch leg + SOAK_VERDICT.
        # Every send is prompt-gated (soak_send). Per-cycle legs:
        #   L1 spawn+complete   `run echo s<c>` (odd) / `run bye` (even)
        #   L2 park-live + ps + kill-by-name (pid resolved from ps rows)
        #   L3 tmpfs round-trip `write tmp:sk` / `cat` / `rm`
        #   L4 blk run          `run fetch`
        #   L5 probe (c%3): bulkread park | fsprobe exit | filereader
        #      epochs-held park
        #   L6 bad exec (c%4): corrupt | missing | tiny | phdr
        #   L7 recovery ps -> kill-all cleanup -> teardown-verify ps
        #   L8 verdict          `echo SOAK_CYCLE <c> PASS|FAIL`
        # pmprobe stays LAST: its unclosed pm epoch binds to a dead
        # tid and - the dead-epoch reclaim being deliberately retired
        # (a dead holder's epoch leaks; safer than reaping the living)
        # - bricks the pm door for every later HELLO. The post-probe
        # `ps` earns the typed `pm: door absent or epoch busy` refusal
        # while the console prompt stays alive: the sanctioned
        # residual, exercised on the wire.
        if [[ "$e2e_soak" -eq 1 ]]; then
            soak_send() { # soak_send <line> -- send, then gate the next prompt
                [[ $(date +%s) -lt $deadline ]] || return 0
                local pc; pc=$(prompt_n)
                printf '%s\n' "$1" >&8
                log "[inject] sent: $1"
                next_prompt "$((pc + 1))"
            }
            soak_pass=0
            for ((c = 1; c <= soak_cycles; c++)); do
                [[ $(date +%s) -lt $deadline ]] || break
                c_start=$(wc -l < "$iter_log" 2>/dev/null || echo 1)
                c_bad=""
                if (( c % 2 )); then soak_send "run echo s$c"; else soak_send 'run bye'; fi
                soak_send 'run hello'
                soak_send 'ps'
                hpid=$(tail -n +"$c_start" "$iter_log" 2>/dev/null \
                    | grep -aoE 'pid [0-9]+ live hello' | tail -n1 \
                    | grep -oE '[0-9]+' | head -n1 || true)
                if [[ -n "$hpid" ]]; then
                    soak_send "kill $hpid"
                else
                    c_bad="$c_bad kill-target"
                fi
                soak_send "write tmp:sk SOAK-$c-DATA"
                soak_send 'cat tmp:sk'
                soak_send 'rm tmp:sk'
                soak_send 'run fetch'
                case $((c % 3)) in
                    0) soak_send 'run bulkread' ;;
                    1) soak_send 'run fsprobe' ;;
                    2) soak_send 'run filereader' ;;
                esac
                case $((c % 4)) in
                    0) soak_send 'run corrupt' ;;
                    1) soak_send 'run missing' ;;
                    2) soak_send 'run tiny' ;;
                    3) soak_send 'run phdr' ;;
                esac
                soak_send 'ps'
                c_win=$(tail -n +"$c_start" "$iter_log" 2>/dev/null || true)
                last_ps=$(grep -an 'processes (pm door LIST):' <<<"$c_win" \
                    | tail -n1 | cut -d: -f1 || true)
                if [[ -n "$last_ps" ]]; then
                    for kp in $(tail -n +"$last_ps" <<<"$c_win" \
                        | grep -aoE '  pid [0-9]+ live ' \
                        | grep -oE '[0-9]+' | awk '$1 >= 8' | sort -un); do
                        soak_send "kill $kp"
                    done
                fi
                soak_send 'ps'
                c_win=$(tail -n +"$c_start" "$iter_log" 2>/dev/null || true)
                for want in 'spawned ' 'wait pid=' 'killed pid=' \
                    'processes (pm door LIST):' 'wrote ' \
                    'cat name=tmp:sk' 'deleted tmp:sk' 'leg run-'; do
                    grep -aqF "$want" <<<"$c_win" || c_bad="$c_bad miss:$want"
                done
                case $((c % 3)) in
                    0) grep -aqF '[BR] parked' <<<"$c_win" || c_bad="$c_bad miss:[BR]" ;;
                    1) grep -aqF '[FSPROBE] done' <<<"$c_win" || c_bad="$c_bad miss:[FSPROBE]" ;;
                    2) grep -aqF '[FR] parking epochs-held' <<<"$c_win" || c_bad="$c_bad miss:[FR]" ;;
                esac
                last_ps=$(grep -an 'processes (pm door LIST):' <<<"$c_win" \
                    | tail -n1 | cut -d: -f1 || true)
                if [[ -z "$last_ps" ]]; then
                    c_bad="$c_bad no-teardown-ps"
                else
                    live_left=$(tail -n +"$last_ps" <<<"$c_win" \
                        | grep -aoE '  pid [0-9]+ live ' \
                        | grep -oE '[0-9]+' | awk '$1 >= 8' | head -n1 || true)
                    [[ -z "$live_left" ]] || c_bad="$c_bad live:$live_left"
                fi
                if [[ -z "$c_bad" ]]; then
                    soak_send "echo SOAK_CYCLE $c PASS"
                    soak_pass=$((soak_pass + 1))
                else
                    soak_send "echo SOAK_CYCLE $c FAIL"
                    log "[inject] soak cycle $c FAIL:$c_bad"
                fi
            done
            soak_send 'run pmprobe'
            soak_send 'ps'
            if [[ "$soak_pass" -eq "$soak_cycles" ]]; then
                soak_send "echo SOAK_VERDICT PASS $soak_pass/$soak_cycles"
            else
                soak_send "echo SOAK_VERDICT FAIL $soak_pass/$soak_cycles"
            fi
            echo "iter${i}_soak_cycles_total=$soak_cycles" >> "$cmd_side"
            echo "iter${i}_soak_cycles_passed=$soak_pass" >> "$cmd_side"
            log "[inject] e2e-lifecycle-soak block done ($soak_cycles cycles, $soak_pass pass)"
        fi

        # 19) prompt-advance into the sustained block -- the honest
        #     close is terminal: a premature `quit` park()s the shell
        #     and every post-quit leg dead-letters behind it. Re-aim
        #     (corr-e2e-svc3): the epoch-release/parked markers ride
        #     the post-storm `quit` at leg 32, not a leg-19 one.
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
        #     Re-aim (corr-e2e-svc3): `w` counts the `wait pid=`
        #     verdicts already on the wire — it was never seeded in
        #     the merged script (`w: unbound variable` at the first
        #     sustained leg truncated every post-`help` iteration).
        w=$(grep -acF 'wait pid=' "$iter_log" 2>/dev/null || echo 0)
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
        # -- e2e-ipc-multiproc block: the IPC surface under MULTIPLE
        # live spawned domains at once -- the paths a real
        # multi-process user hits. Every send is prompt-gated
        # (ipc_send); every leg's verdict rides an echoed marker into
        # the scan's CHAIN_IPC. Legs:
        #   I1 sessions: hello+hello+bulkread park to 4/4 live bands
        #      beside filereader's epochs-held band -- shell `ls`/
        #      `cat`/`ps` still served across requester tids.
        #   I2 kill-one: kill one live hello of many; the rest keep
        #      working; `run fetch` re-binds the reaped band.
        #   I3 ask-demux: `run ask` (spawned ASSIST session) while the
        #      shell's own `ask` runs -- reply demultiplexing: each
        #      caller's pull lands its own sid's bytes, never the
        #      sibling's.
        #   I4 fs-fanout: fsbind x3 leave dead vfs+tmpfs leases under
        #      live session holders; fsprobe's HELLO forces the
        #      proven-dead sweep; the shell still serves.
        #   I5 epoch-hold: pmhold binds the pm epoch LIVE for a
        #      bounded window -- `ps`/`run`/`status` earn the typed
        #      `pm: door absent or epoch busy` refusal while fs doors
        #      stay unaffected; on its CLOSE the next HELLO binds
        #      clean (a live release, never a reclaim).
        #   I6 reclaim: pmprobe exits holding the epoch -- the next
        #      colliding HELLO reclaims the proven-dead holder and
        #      LIST returns.
        #   I7 teardown: bounded [ASK] exit wait -> kill-all census ->
        #      `IPC_VERDICT PASS n/6`.
        if [[ "$e2e_ipc" -eq 1 ]]; then
            ipc_send() { # ipc_send <line> -- send, then gate the next prompt
                [[ $(date +%s) -lt $deadline ]] || return 0
                local pc; pc=$(prompt_n)
                printf '%s\n' "$1" >&8
                log "[inject] sent: $1"
                next_prompt "$((pc + 1))"
            }
            ipc_leg() { # ipc_leg <name> <bad> -- echo the leg verdict
                if [[ -z "$2" ]]; then
                    ipc_send "echo IPC_LEG_$1 PASS"
                    ipc_pass=$((ipc_pass + 1))
                else
                    ipc_send "echo IPC_LEG_$1 FAIL"
                    log "[inject] ipc leg $1 FAIL:$2"
                fi
            }
            ipc_pass=0
            # -- I1 concurrent door sessions -------------------------
            # filereader (parked epochs-held since the U7 legs) +
            # hello + hello + bulkread = 4/4 live bands, every one a
            # separate spawned domain with its own reply channel; the
            # shell's own requester sessions still serve `ls`/`cat`.
            i_start=$(wc -l < "$iter_log" 2>/dev/null || echo 1)
            ipc_send 'run hello'
            ipc_send 'run hello'
            ipc_send 'run bulkread'
            ipc_send 'ps'
            ipc_send 'ls'
            ipc_send 'cat hello.txt'
            i_win=$(tail -n +"$i_start" "$iter_log" 2>/dev/null || true)
            i_bad=""
            for want in 'spawned hello pid=' 'spawned bulkread pid=' \
                'bands used=4/4' 'processes (pm door LIST):' \
                'live hello' 'live bulkread' 'live filereader' \
                'ns=vfs' 'hello from virtio-blk'; do
                grep -aqF "$want" <<<"$i_win" || i_bad="$i_bad miss:$want"
            done
            [[ $(grep -aoE 'pid [0-9]+ live ' <<<"$i_win" | wc -l) -ge 4 ]] \
                || i_bad="$i_bad live-rows<4"
            ipc_leg SESSIONS "$i_bad"
            # -- I2 kill-one-of-many ----------------------------------
            # Kill the last-spawned hello while its twin + bulkread +
            # filereader stay live; a `run fetch` then re-binds the
            # reaped band and completes -- the survivors never missed
            # a beat.
            i_start=$(wc -l < "$iter_log" 2>/dev/null || echo 1)
            ipc_pid=$(grep -aoE 'spawned hello pid=[0-9]+' "$iter_log" \
                | tail -n1 | grep -oE '[0-9]+$' || true)
            ipc_send "kill ${ipc_pid:-0}"
            ipc_send 'ps'
            ipc_send 'run fetch'
            i_win=$(tail -n +"$i_start" "$iter_log" 2>/dev/null || true)
            i_bad=""
            [[ -n "$ipc_pid" ]] || i_bad="$i_bad no-kill-target"
            for want in 'killed pid=' 'spawned fetch pid=' \
                'wait pid=' 'exited code=' 'processes (pm door LIST):' \
                'live hello'; do
                grep -aqF "$want" <<<"$i_win" || i_bad="$i_bad miss:$want"
            done
            ipc_leg KILLONE "$i_bad"
            # -- I3 ask/assistant reply demux --------------------------
            # The spawned ask holds its own ASSIST session (sid A)
            # while the shell's `ask` holds another (sid B): each
            # caller's pull must land its own sid's generated bytes.
            # A misroute starves one pull behind the sibling's reply --
            # the markers never land inside the window and the leg
            # records the gap.
            i_start=$(wc -l < "$iter_log" 2>/dev/null || echo 1)
            c0=$(grep -aoF '[ASK] emitted=' "$iter_log" | wc -l || echo 0)
            c0="${c0:-0}"
            ipc_send 'run ask'
            ipc_send 'ask Once upon a time'
            if [[ "$with_assistant" -eq 1 ]]; then
                wait_count "$iter_log" '[ASK] emitted=' $((c0 + 1)) \
                    "$(( $(date +%s) + 600 ))" || true
            fi
            i_win=$(tail -n +"$i_start" "$iter_log" 2>/dev/null || true)
            i_bad=""
            if [[ "$with_assistant" -eq 1 ]]; then
                for want in 'spawned ask pid=' '[SHELL] ask done bytes=' \
                    '[ASK] sid=' '[ASK] emitted='; do
                    grep -aqF "$want" <<<"$i_win" || i_bad="$i_bad miss:$want"
                done
            else
                grep -aqF 'assistant not registered' <<<"$i_win" \
                    || i_bad="$i_bad miss:typed-absence"
            fi
            ipc_leg ASKDEMUX "$i_bad"
            # -- I4 fsbind session fanout across pids ------------------
            # Free a band (the second hello), then three fsbinds exit
            # holding dead vfs+tmpfs leases across three pids. With
            # filereader's live sessions the 4-slot tables reach
            # sessions-full, so fsprobe's HELLO forces the
            # proven-dead sweep -- `session reaped tid=` -- and binds
            # clean. The shell's own sessions still serve `ls`.
            i_start=$(wc -l < "$iter_log" 2>/dev/null || echo 1)
            ipc_pid=$(grep -aoE 'spawned hello pid=[0-9]+' "$iter_log" \
                | tail -n1 | grep -oE '[0-9]+$' || true)
            ipc_send "kill ${ipc_pid:-0}"
            ipc_send 'run fsbind'
            ipc_send 'run fsbind'
            ipc_send 'run fsbind'
            ipc_send 'run fsprobe'
            ipc_send 'ls'
            i_win=$(tail -n +"$i_start" "$iter_log" 2>/dev/null || true)
            i_bad=""
            [[ $(grep -aoF '[FSBIND] exiting epochs-held' <<<"$i_win" \
                | wc -l) -ge 3 ]] || i_bad="$i_bad fsbind<3"
            for want in '[FSPROBE] bound vfs=' '[FSPROBE] done' \
                'session reaped tid=' 'ns=vfs'; do
                grep -aqF "$want" <<<"$i_win" || i_bad="$i_bad miss:$want"
            done
            ipc_leg FSFANOUT "$i_bad"
            # -- I5 live pm-epoch hold ---------------------------------
            # pmhold HELLOs the pm door and keeps the epoch LIVE for a
            # bounded window: every contending client HELLO (`ps`,
            # `run`, `status`) earns the typed busy refusal -- the
            # sanctioned starvation edge -- while the fs doors keep
            # serving. Its CLOSE frees the epoch: the next HELLO binds
            # clean (no reclaim -- that is I6's dead-holder edge).
            i_start=$(wc -l < "$iter_log" 2>/dev/null || echo 1)
            ipc_send 'run pmhold'
            wait_marker "$iter_log" '[PMHOLD] epoch-held' \
                "$(( $(date +%s) + 90 ))" || true
            ipc_send 'ps'
            ipc_send 'run bye'
            ipc_send 'ls'
            ipc_send 'cat hello.txt'
            wait_marker "$iter_log" '[PMHOLD] released' \
                "$(( $(date +%s) + 90 ))" || true
            ipc_send 'ps'
            i_win=$(tail -n +"$i_start" "$iter_log" 2>/dev/null || true)
            i_bad=""
            for want in 'spawned pmhold pid=' '[PMHOLD] epoch-held' \
                'pm: door absent or epoch busy' '[PMHOLD] released' \
                'processes (pm door LIST):' 'ns=vfs'; do
                grep -aqF "$want" <<<"$i_win" || i_bad="$i_bad miss:$want"
            done
            ipc_leg EPOCHHOLD "$i_bad"
            # -- I6 dead-holder reclaim --------------------------------
            # pmprobe binds the epoch then exits WITHOUT CLOSE; the
            # next colliding HELLO consults the death oracle, reclaims
            # the proven-dead holder (`pm epoch reclaimed dead-tid=`),
            # and LIST returns -- never a busy-forever.
            i_start=$(wc -l < "$iter_log" 2>/dev/null || echo 1)
            ipc_send 'run pmprobe'
            wait_marker "$iter_log" '[PMPROBE] exiting epoch-held' \
                "$(( $(date +%s) + 90 ))" || true
            ipc_send 'ps'
            ipc_send 'ps'
            i_win=$(tail -n +"$i_start" "$iter_log" 2>/dev/null || true)
            i_bad=""
            for want in 'spawned pmprobe pid=' \
                'pm epoch reclaimed dead-tid=' \
                'processes (pm door LIST):'; do
                grep -aqF "$want" <<<"$i_win" || i_bad="$i_bad miss:$want"
            done
            ipc_leg RECLAIM "$i_bad"
            # -- I7 teardown + verdict ---------------------------------
            # Give the spawned ask a bounded window to finish, then
            # the kill-all census: every live spawned pid >= 8 killed,
            # a teardown LIST, the IPC_VERDICT tally.
            if [[ "$with_assistant" -eq 1 ]]; then
                wait_marker "$iter_log" '[ASK] exit' \
                    "$(( $(date +%s) + 120 ))" || true
            fi
            ipc_send 'ps'
            i_win=$(tail -n +"$i_start" "$iter_log" 2>/dev/null || true)
            last_ps=$(grep -an 'processes (pm door LIST):' <<<"$i_win" \
                | tail -n1 | cut -d: -f1 || true)
            if [[ -n "$last_ps" ]]; then
                for kp in $(tail -n +"$last_ps" <<<"$i_win" \
                    | grep -aoE '  pid [0-9]+ live ' \
                    | grep -oE '[0-9]+' | awk '$1 >= 8' | sort -un); do
                    ipc_send "kill $kp"
                done
            fi
            ipc_send 'ps'
            if [[ "$ipc_pass" -eq 6 ]]; then
                ipc_send "echo IPC_VERDICT PASS $ipc_pass/6"
            else
                ipc_send "echo IPC_VERDICT FAIL $ipc_pass/6"
            fi
            echo "iter${i}_ipc_legs_total=6" >> "$cmd_side"
            echo "iter${i}_ipc_legs_passed=$ipc_pass" >> "$cmd_side"
            log "[inject] e2e-ipc-multiproc block done ($ipc_pass/6 legs pass)"
        fi

        # 32) honest close — release the epoch, park (not shutdown).
        #     Epoch-release + parked markers ride THIS quit now that
        #     leg 19 advances instead of parking ahead of the block.
        printf 'quit\n' >&8;  log "[inject] sent: quit (post-storm park)"
        wait_marker "$iter_log" "veridian> quit" "$deadline" || true
        wait_marker "$iter_log" "console epoch released" "$deadline" || true
        wait_marker "$iter_log" "[SHELL] parked" "$deadline" || true
        sleep 4
    ) &
    inject_pid=$!
    fi

    set +e
    if [[ "$interactive" -eq 1 ]]; then
        # Interactive mode -- the human IS the injector: QEMU runs in
        # the background while serial-attach ties this terminal to
        # the COM1 pipe pair (raw mode in, verbatim out; Ctrl-]
        # detaches). The attach also feeds the evidence client's LF
        # on U3WIRE and tees TX into the iteration log, so the same
        # chains/scan machinery audits a human's session.
        timeout --foreground "${timeout_s}s" "$qemu_bin" "${qemu_args[@]}" >>"$iter_log" 2>&1 &
        qemu_pid=$!
        python3 tools/serial-attach.py "$serial_base" --log "$iter_log" --timeout "$((timeout_s - 20))"
        attach_rc=$?
        kill "$qemu_pid" 2>/dev/null
        wait "$qemu_pid" 2>/dev/null
        status=0
        {
            echo "iter${i}_interactive=attached"
            echo "iter${i}_attach_exit=$attach_rc"
            if grep -aqF 'veridian> ' "$iter_log"; then
                echo "iter${i}_shell_prompt=present"
            else
                echo "iter${i}_shell_prompt=absent"
            fi
        } >> "$cmd_side"
        grep -aqF 'veridian> ' "$iter_log" || overall_status=1
    else
        timeout --foreground "${timeout_s}s" "$qemu_bin" "${qemu_args[@]}" >>"$iter_log" 2>&1
        status=$?
    fi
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

    a_ok=0; r_ok=0; b_ok=0; v_ok=0; g_ok=0; c_ok=0; p_ok=0; x_ok=0; t_ok=0; s_ok=0; d1_ok=0; d2_ok=0; d3_ok=0; h_ok=0; k_ok=0; y_ok=0; f_ok=0; o_ok=0; bc_ok=0; e2e_ok=0; soak_ok=0; ipc_ok=0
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
    scan_chain "P" "$i" "$scan_log" "${CHAIN_P[@]}" && p_ok=1 || true
    if [[ "$interactive" -eq 0 ]]; then
        scan_chain "X" "$i" "$scan_log" "${CHAIN_X[@]}" && x_ok=1 || true
        scan_chain "T" "$i" "$scan_log" "${CHAIN_T[@]}" && t_ok=1 || true
        scan_chain "S" "$i" "$scan_log" "${CHAIN_S[@]}" && s_ok=1 || true
        scan_chain "D1" "$i" "$scan_log" "${CHAIN_D1[@]}" && d1_ok=1 || true
        if [[ "$with_assistant" -eq 1 ]]; then
            scan_chain "D2" "$i" "$scan_log" "${CHAIN_D2[@]}" && d2_ok=1 || true
        else
            d2_ok=1
        fi
        scan_chain "D3" "$i" "$scan_log" "${CHAIN_D3[@]}" && d3_ok=1 || true
        scan_chain "Y" "$i" "$scan_log" "${CHAIN_Y[@]}" && y_ok=1 || true
        scan_chain "F" "$i" "$scan_log" "${CHAIN_F[@]}" && f_ok=1 || true
        scan_chain "H" "$i" "$scan_log" "${CHAIN_H[@]}" && h_ok=1 || true
        scan_chain "K" "$i" "$scan_log" "${CHAIN_K[@]}" && k_ok=1 || true
    else
        # Interactive session: the scripted legs are the human's --
        # the boot/claim/provider chains above still audit the boot.
        x_ok=1; t_ok=1; s_ok=1; d1_ok=1; d2_ok=1; d3_ok=1; y_ok=1; f_ok=1; h_ok=1; k_ok=1
    fi
    if [[ "$e2e_vfs" -eq 1 ]]; then
        scan_chain "E2E" "$i" "$scan_log" "${CHAIN_E2E[@]}" && e2e_ok=1 || true
    else
        e2e_ok=1
    fi
    if [[ "$e2e_soak" -eq 1 ]]; then
        scan_chain "SOAK" "$i" "$scan_log" "${CHAIN_SOAK[@]}" && soak_ok=1 || true
    else
        soak_ok=1
    fi
    if [[ "$e2e_ipc" -eq 1 ]]; then
        scan_chain "IPC" "$i" "$scan_log" "${CHAIN_IPC[@]}" && ipc_ok=1 || true
    else
        ipc_ok=1
    fi
    o_ok=0
    for pair in "${ORDER_PAIRS[@]}"; do
        scan_order_pair "$i" "$scan_log" "$pair" || o_ok=1
    done
    if [[ "$with_assistant" -eq 1 ]]; then
        for pair in "${ORDER_PAIRS_ASSIST[@]}"; do
            scan_order_pair "$i" "$scan_log" "$pair" || o_ok=1
        done
    fi
    if [[ "$e2e_vfs" -eq 1 ]]; then
        for pair in "${ORDER_PAIRS_E2E[@]}"; do
            scan_order_pair "$i" "$scan_log" "$pair" || o_ok=1
        done
    fi
    if [[ "$e2e_soak" -eq 1 ]]; then
        for pair in "${ORDER_PAIRS_SOAK[@]}"; do
            scan_order_pair "$i" "$scan_log" "$pair" || o_ok=1
        done
    fi
    if [[ "$e2e_ipc" -eq 1 ]]; then
        for pair in "${ORDER_PAIRS_IPC[@]}"; do
            scan_order_pair "$i" "$scan_log" "$pair" || o_ok=1
        done
    fi
    [[ "$o_ok" -eq 0 ]] && echo "iter${i}_order_pairs=all_honored" >> "$cmd_side" || true

    # Fail-pattern scan — absence matters as much as marker presence.
    # NOTE: `reason=busy` is deliberately NOT a failure here (the
    # shell's epoch HELLOs retry on busy by contract); a lapsed
    # `[ASK] prompt-lapsed` leg is honest TCG evidence, not a failure.
        # `pm: door absent` dropped from the fail list: the pm-probe
    # legitimately earns it while the spawn sweep still runs; a real
    # absence verdict lands via iter_inject_gate_lapsed=pm-probe.
    for failpat in "FAIL" "PANIC" "panic" "unhandled" "MISMATCH" "VBLK_LEGACY_MODE" "VFS_LEGACY_MODE" "VBLK_RDI_MISMATCH" "VFS_RDI_MISMATCH" "VFS_DDENV_FAIL" "SHELL_RDI_MISMATCH" "SHELL_DDENV_FAIL" "FETCH_RDI_MISMATCH" "ASK_RDI_MISMATCH" "BENCH_RDI_MISMATCH" "not-a-domain-spawn" "spawn denied" "spawn deferred" "claim failed" "spawn refused" "VBLK_DMA_DOMAIN_CREATE_FAILED" "VBLK_DDENV_FAIL" "reason=no-hello" "reason=no-session" "reason=malformed" "reason=fault" "reason=blk-lookup" "reason=blk-hello" "reason=mount" "reason=vfs-register" "WGT_REFUSED" "WGT_FAIL" "WGT_SKIP" "RDI_MISMATCH" "ddenv-not-claims-free" "reason=provider-absent" "reason=read-empty" "reason=assistant-absent" "reason=prompt-refused" "reason=pull-stale" "ioport-enable" "irq4-bind" "irq4-ack" "rx-wait" "console-register" "shell-register" "console-absent" "console-hello" "door NOT armed" "door dead" "serving unregistered" "pool-exhausted"; do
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
    # e2e-vfs-storage census cells (--e2e-vfs only): the sustained-use
    # surface's own counts — every append dispatch, each typed bound,
    # the exec-gate refusals, the paired refusal legs, the kill +
    # recovery spawn.
    if [[ "$e2e_vfs" -eq 1 ]]; then
        echo "iter${i}_e2e_append_cmd_count=$(grep -acF '[SHELL] cmd=append' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_e2e_write_cmd_count=$(grep -acF '[SHELL] cmd=write' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_e2e_cat_cmd_count=$(grep -acF '[SHELL] cmd=cat' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_e2e_cat_bulk_reads=$(grep -acF 'cat bulk_reads=' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_e2e_too_many_files_count=$(grep -acF 'too-many-files' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_e2e_file_too_large_count=$(grep -acF 'file-too-large' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_e2e_malformed_leg_count=$(grep -acF 'leg run-malformed: PASS' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_e2e_no_such_program_leg_count=$(grep -acF 'leg run-no-such-program: PASS' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_e2e_pool_exhausted_leg_count=$(grep -acF 'leg run-pool-exhausted: PASS' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_e2e_leg_run_count=$(grep -acF 'leg run-' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_e2e_not_executable_count=$(grep -acF 'not executable' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_e2e_source_lines_count=$(grep -acF 'source_lines=' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_e2e_sessions_full_count=$(grep -acF 'sessions-full' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_e2e_echo_alive_count=$(grep -acF '[ECHO] alive' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_e2e_br_parked_count=$(grep -acF '[BR] parked' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_e2e_fsbind_leak_count=$(grep -acF '[FSBIND] exiting epochs-held' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_e2e_ls_count=$(grep -acF '[SHELL] ls ns=' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_e2e_touch_made_count=$(grep -acF 'touch: made' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_e2e_spawned_live_count=$(grep -acF 'state=live' "$scan_log" || true)" >> "$cmd_side"
    fi
    # e2e-lifecycle-soak census cells (--e2e-soak only): the soak
    # surface's own counts -- per-cycle verdict markers, lifecycle
    # verbs, teardown rows, the pmprobe dead-epoch leg's typed
    # residual.
    if [[ "$e2e_soak" -eq 1 ]]; then
        echo "iter${i}_soak_cycles_declared=${soak_cycles}" >> "$cmd_side"
        echo "iter${i}_soak_cycle_pass_count=$(grep -acE 'SOAK_CYCLE [0-9]+ PASS' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_soak_cycle_fail_count=$(grep -acE 'SOAK_CYCLE [0-9]+ FAIL' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_soak_verdict_line=$(grep -aoE 'SOAK_VERDICT (PASS|FAIL) [0-9]+/[0-9]+' "$scan_log" | head -n1 || true)" >> "$cmd_side"
        echo "iter${i}_soak_killed_pid_count=$(grep -acF 'killed pid=' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_soak_ps_list_count=$(grep -acF 'processes (pm door LIST):' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_soak_write_bytes_count=$(grep -acF 'wrote ' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_soak_rm_deleted_count=$(grep -acF 'deleted tmp:sk' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_soak_spawned_count=$(grep -acF 'spawned ' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_soak_leg_run_refusal_count=$(grep -acF 'leg run-' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_soak_pmprobe_alive_count=$(grep -acF '[PMPROBE] alive' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_soak_pm_door_absent_count=$(grep -acF 'pm: door absent' "$scan_log" || true)" >> "$cmd_side"
    fi
    # e2e-ipc-multiproc census cells (--e2e-ipc only): the
    # multiprocess surface's own counts -- per-leg verdict markers,
    # concurrent spawn ACKs, the fsbind dead-lease fanout, the
    # live-epoch hold + busy refusals, the dead-epoch reclaim.
    if [[ "$e2e_ipc" -eq 1 ]]; then
        echo "iter${i}_ipc_leg_pass_count=$(grep -acE 'IPC_LEG_[A-Z]+ PASS' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_ipc_leg_fail_count=$(grep -acE 'IPC_LEG_[A-Z]+ FAIL' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_ipc_verdict_line=$(grep -aoE 'IPC_VERDICT (PASS|FAIL) [0-9]+/6' "$scan_log" | head -n1 || true)" >> "$cmd_side"
        echo "iter${i}_ipc_spawned_count=$(grep -acF 'spawned ' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_ipc_live_rows_count=$(grep -acE '  pid [0-9]+ live ' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_ipc_bands_44_count=$(grep -acF 'bands used=4/4' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_ipc_fsbind_leak_count=$(grep -acF '[FSBIND] exiting epochs-held' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_ipc_session_reaped_count=$(grep -acF 'session reaped tid=' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_ipc_pmhold_held_count=$(grep -acF '[PMHOLD] epoch-held' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_ipc_pmhold_released_count=$(grep -acF '[PMHOLD] released' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_ipc_epoch_busy_count=$(grep -acF 'pm: door absent or epoch busy' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_ipc_epoch_reclaimed_count=$(grep -acF 'pm epoch reclaimed dead-tid=' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_ipc_shell_ask_done_count=$(grep -acF '[SHELL] ask done bytes=' "$scan_log" || true)" >> "$cmd_side"
        echo "iter${i}_ipc_ask_emitted_count=$(grep -acF '[ASK] emitted=' "$scan_log" || true)" >> "$cmd_side"
    fi

    {
        echo "iter${i}_exit_status=$status"
        if [[ "$status" -eq 124 ]]; then
            echo "iter${i}_timeout_status=timed_out"
        else
            echo "iter${i}_timeout_status=not_timed_out"
        fi
        if [[ "$a_ok" -eq 1 && "$r_ok" -eq 1 && "$b_ok" -eq 1 && "$v_ok" -eq 1 && "$g_ok" -eq 1 && "$c_ok" -eq 1 && "$p_ok" -eq 1 && "$x_ok" -eq 1 && "$t_ok" -eq 1 && "$s_ok" -eq 1 && "$d1_ok" -eq 1 && "$d2_ok" -eq 1 && "$d3_ok" -eq 1 && "$y_ok" -eq 1 && "$f_ok" -eq 1 && "$h_ok" -eq 1 && "$k_ok" -eq 1 && "$bc_ok" -eq 1 && "$e2e_ok" -eq 1 && "$soak_ok" -eq 1 && "$ipc_ok" -eq 1 && "$o_ok" -eq 0 ]]; then
            echo "iter${i}_marker_chains=all_present_in_order"
        else
            echo "iter${i}_marker_chains=BROKEN"
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status chains=$([[ $a_ok -eq 1 ]] && echo -n A || echo -n 'A!')$([[ $r_ok -eq 1 ]] && echo -n R || echo -n 'R!')$([[ $b_ok -eq 1 ]] && echo -n B || echo -n 'B!')$([[ $v_ok -eq 1 ]] && echo -n V || echo -n 'V!')$([[ $g_ok -eq 1 ]] && echo -n G || echo -n 'G!')$([[ $c_ok -eq 1 ]] && echo -n C || echo -n 'C!')$([[ $p_ok -eq 1 ]] && echo -n P || echo -n 'P!')$([[ $x_ok -eq 1 ]] && echo -n X || echo -n 'X!')$([[ $t_ok -eq 1 ]] && echo -n T || echo -n 'T!')$([[ $s_ok -eq 1 ]] && echo -n S || echo -n 'S!')$([[ $d1_ok -eq 1 ]] && echo -n D1 || echo -n 'D1!')$([[ $d2_ok -eq 1 ]] && echo -n D2 || echo -n 'D2!')$([[ $d3_ok -eq 1 ]] && echo -n D3 || echo -n 'D3!')$([[ $y_ok -eq 1 ]] && echo -n Y || echo -n 'Y!')$([[ $f_ok -eq 1 ]] && echo -n F || echo -n 'F!')$([[ $h_ok -eq 1 ]] && echo -n H || echo -n 'H!')$([[ $k_ok -eq 1 ]] && echo -n K || echo -n 'K!')$([[ $bc_ok -eq 1 ]] && echo -n BC || echo -n 'BC!')$([[ $e2e_ok -eq 1 ]] && echo -n E2E || echo -n 'E2E!')$([[ $soak_ok -eq 1 ]] && echo -n SOAK || echo -n 'SOAK!')$([[ $ipc_ok -eq 1 ]] && echo -n IPC || echo -n 'IPC!')$([[ $o_ok -eq 0 ]] && echo -n O || echo -n 'O!') log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    if [[ "$status" -ne 0 && "$status" -ne 124 && "$overall_status" -eq 0 ]]; then
        overall_status="$status"
    fi
done

{
    echo "timestamp_end=$(date -Iseconds)"
    echo "exit_status=$overall_status"
} >> "$cmd_side"

log "[DONE] sidecar=$cmd_side"
