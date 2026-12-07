#!/usr/bin/env bash
# run-u5-spawn-tcg.sh — Track U.5 spawn door TCG leg (R-U-3/R-U-6,
# ARCH-DECISION-5): init arms a `pm` spawn door (contract
# shared/src/spawn_contract.rs, ops 0x70..0x78 — RUN/LIST/STATUS plus
# the HELLO/NEXT/CLOSE pull epochs on the D3 wire discipline) fed by a
# programmatic slot pool (4 program bands × 32 slots at 3760..3888 —
# the U11 bounded raise: territory relocated to the radix-top free
# span, fenced by INIT_ROOT_SLOTS itself; the U5-vintage 1065..1129
# window is freed, tmpfs at 1130 untouched).
# The shell's new `run <name>` command drives the whole leg: registry
# lookup `pm` → HELLO → RUN → the program is a real claims-free domain
# (spawn_driver_domain, runtime-built spec) → `ps` prefers the door's
# LIST pull over the U4 registry-probe fallback.
#
# THE INJECTION CHOREOGRAPHY (the lane's claim: "run hello → SPAWN
# door → a real domain; a second run → pool-exhaustion refusal"):
# QEMU's `-chardev pipe` exposes COM1 as host FIFOs — `com1.out` is
# guest TX, `com1.in` guest RX. The runner writes a scripted session:
#   1. `irq4 armed` → one LF byte for the console domain's in-domain
#      evidence client (its READ poll serves it instantly, the client
#      then CLOSEs the epoch — the shell's HELLO takes over cleanly).
#   2. `[SHELL] prompt up` AND `[SPAWN] registered as pm` → the shell
#      owns the console epoch and the pm door is published. Each
#      injected command gates on the NEXT `[SHELL] cmd=` marker (one
#      per completed dispatch) — NOT the wire prompt count: init's
#      legacy in-process shell dumps a `veridian> ` banner to serial
#      during its Phase-6 validation leg, which would desync a
#      prompt-count gate. The `[SHELL] cmd=` markers are shell.elf's.
#   3. `run missing` lands the NO_SUCH_PROGRAM typed refusal (the
#      name decodes, no `user-missing.elf` member exists); under
#      U-rev M-U-1a the operand set is the declared `user-*.elf`
#      manifest, so `run registry` names a SERVICE ELF — its
#      `user-registry.elf` member never exists — and earns the same
#      typed refusal, never a service spawn.
#   4. `run bye` starts a real program that EXITS (`process_exit`):
#      the second `run bye` lands the wedge cell — the door's
#      RUN-entry lazy sweep reaps the dead domain's band
#      (`[SPAWN] reaped band N`) and the acquire reuses it —
#      `run bye -> band 0` twice is M-U-1b's pinned evidence, while
#      the domain's own [BYE] legs print over kernel debug print.
#   5. `run hello` on the narrowed mints (badged lookup-scoped
#      registry EP, no bootstrap untyped — M-U-2) still runs
#      end-to-end and fills a pool band — each spawn prints
#      `[SPAWN] run hello -> band N` on init's side and the hello
#      domain's own [HELLO] legs over kernel debug print; then
#      `run hello` ×3 more fills bands 1..3 (`bands used=4/4` at ps),
#      and two further RUNs land the POOL_EXHAUSTED typed refusal
#      twice (pool.acquire fails before any retype — refuse typed,
#      don't die; the e1000-stub exhaustion precedent). The pool
#      bound is band-territory-limited: G10 (ai/g10-cdt) measured the
#      kernel's CDT arena at ~484/2048 nodes sustained under the full
#      fabric (~10-13 per spawned program — 4 live bands ≈52 nodes on
#      ~1,500 of headroom) — the earlier draft's
#      "program 3 dies inside SYS_RETYPE" ran under the monolithic
#      fabric whose dominant consumer was the assistant's 4 KiB-
#      granularity grant (~1,281 nodes for the 5 MiB declared grant),
#      cut to 49 by the hugepage ruling. The honest bound is the
#      contiguous band territory: U11 relocated it to 3760..3888,
#      fenced by the radix top itself (INIT_ROOT_SLOTS=4096).
#   6. `ps` ×3 exercises the LIST pull: NEXT-pull rows of
#      `pid N live hello` AND `pid N exit bye` (the reaped rows'
#      honest state) instead of the registry-probe fallback.
#   7. U8's lifecycle leg on the v2-negotiated epoch: `status` on an
#      exited bye row (the state word IS the exit-status record —
#      `SYS_PROCESS_EXIT` carries no code), `kill` on a service pid
#      (typed `not-spawned` — R-U-3, KILL kills spawned programs
#      only), `kill` on the last live hello (`[SPAWN] killed band`
#      before the `killed pid=` ACK), `ps` showing the `kill` row +
#      the spawn-budget footer (`bands used=` + the named watermark
#      limit line), `status` on the killed pid (the dead record
#      serves), `status 999` (typed `no-such-pid`), and a second
#      `kill` on the dead pid (typed `already-exited`) — the full
#      refusal lattice.
#   8. `quit` releases the console epoch and parks — honest, never a
#      shutdown claim.
#
# ELF path ruling (recorded in init/src/spawn_door.rs): the program's
# bytes come from the IN-IMAGE stage channel — the door re-opens the
# boot initramfs tar and finds `user-<name>.elf` by name. vfs was
# declined: it is single-requester with unrecoverable lapsed reads
# under a 400ms deadline, and a RUN-side bulk sector pull would need
# named v2 carry work outside this lane.
#
# Initramfs: registry.elf + virtio_blk_driver.elf + vfs_server.elf +
# assistant.elf (real model.gguf via build_d1_disk.py --model-file) +
# console.elf + shell.elf + user-hello.elf + user-bye.elf (data
# members — not DRIVER_DOMAINS rows; only the pm door's RUN ever
# loads them, and only through the `user-*.elf` operand bound).
# Timeout-124 is the designed exit — the guest idles after the
# evidence markers land. TCG only: no KVM claims, no hardware
# claims.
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
  tools/run-u5-spawn-tcg.sh [options]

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
                        `ask` then reports 'assistant not registered'
                        (typed absence, still honest evidence)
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

# K-03 fail-fast admission: the assistant declares a 96 MiB ADR-0005 grant
# (init/src/loader.rs:3379-3382, shared/src/syscall_abi.rs:1574). At 256 MiB
# the machine has ~79 MiB usable RAM (108 MiB kernel window) and the pool
# carve stops at 15/72 slots = 60 MiB, so the eager grant cannot provision.
# 512 MiB is the lowest measured working profile
# (kernel/logs/lane06/assist/ASSIST-S13.md). Declared values only: no pool
# census, no ABI change.
if [[ "$with_assistant" -eq 1 && "$memory_mib" -lt 512 ]]; then
    echo "[runner] assistant not staged: --memory ${memory_mib} cannot serve its 96 MiB ADR-0005 grant (needs >= 512; 256 MiB carves 60 MiB)" >&2
    if [[ "${VERIDIAN_REQUIRE_ASSISTANT:-0}" == "1" ]]; then
        exit 1
    fi
    with_assistant=0
fi
if [[ "${VERIDIAN_PROFILE_CHECK_ONLY:-0}" == "1" ]]; then
    exit 0
fi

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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-u5-spawn-tcg.log"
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
    log "=   VeridianOS U.5 SPAWN DOOR TCG Builder           ="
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

    # Initramfs: the full U.4 fabric — vblk (the claim-domain provider
    # vfs mounts through) + vfs + assistant (the model-carrying second
    # service; its staging leg is why vfs got the D3_OP_CLOSE release)
    # + console + shell. registry.elf publishes every name. The
    # program set stages as `user-*.elf` DATA members: they are no
    # DRIVER_DOMAINS rows, so the static loop never spawns them —
    # only the pm door's RUN does, and only inside the `user-*`
    # operand bound (M-U-1a). `user-bye.elf` is the wedge cell's
    # exiting program (M-U-1b). Absent ELFs are simply skipped by the
    # DRIVER_DOMAINS loop.
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-u5-stage.XXXXXX)"
    else
        mkdir -p "$stage"
    fi

    local tar_entries=()
    # wave-a-c5: the reg-doomed probe prints `[REG] reply-failure
    # tolerated:` from `bootcheck.elf` — stage the domain so the REG
    # chain keeps its gate.
    for member in virtio_blk_driver vfs_server console shell bootcheck pm; do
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
    for member in hello bye; do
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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-u5.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-u5.XXXXXX.fd)"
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
# assistant is staged (the G5 leg's image shape); without the
# assistant the plain VRD1FS disk still feeds ls/cat.
# Unique image name per invocation — a write lock left by a killed
# QEMU makes a reused path refuse the -device attach.
blk_disk="/tmp/u5-disks/u5_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/u5_d1.img"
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
    echo "script=LF for console evidence client at 'irq4 armed'; then prompt+pm-gated: help, run missing (NO_SUCH_PROGRAM), run registry (service-ELF typed refusal), run bye x2 (band 0 exit->reap->reuse wedge), ps (exit rows), run hello (reap+reuse band 0), ps, run hello x3 (bands 1..3 — pool full), run hello x2 (POOL_EXHAUSTED at N=5), ps (bands used=4/4 + per-band rows), status <bye> (exit record), kill <svc> (not-spawned R-U-3), kill <live hello> (killed pid=), ps (kill row + bands used=3/4), status <killed> (dead record serves), status 999 (no-such-pid), kill <dead> (already-exited), quit"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for Track U.5 — 'run hello reaches the pm spawn door; a real claims-free domain runs; the pool refuses typed at exhaustion'; not hardware, not a performance claim"
} > "$cmd_side"

# ── Ordered marker chains ────────────────────────────────────────────
# CHAIN_A is the kernel-boot + init program-order spine (the same
# DMAR/PHASE3 shape the U.3/blk-conf runners pin) extended through the
# DRIVER_DOMAINS spawns in table order: vblk → assistant → vfs →
# console → shell → the pm door arm + registry publish (the door
# thread stages after the static spawns, before init's sender loop).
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
    "shell.elf'..."
    "'shell' plumbed"
    "[SPAWN] door thread armed"
    "[SPAWN] registered as pm"
)
CHAIN_R=(
    "[init] Found and spawning 'registry.elf' (Naming Server)..."
    "[REG] reply-failure tolerated: PASS"
)
# CHAIN_B: the vblk domain leg through `blk` publication (unchanged
# from the G5 profile — the claim domain is identical).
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
# CHAIN_G: the assistant's staging + evidence legs (the model carries
# the U.4 `ask` command — the second-client leg G5 deferred).
CHAIN_G=(
    "[ASSIST] alive"
    "ASSIST_RDI_MATCH"
    "[ASSIST] WGT_GRANT base=0000600000000000 bytes="
    "[ASSIST] WGT_OPEN name=model.gguf"
    "[ASSIST] WGT_STAGED bytes="
    "[ASSIST] ASSIST_REGISTERED name=assistant"
    "[ASSIST] serving door=97"
)
# CHAIN_C: the console domain's own program order — entry → workers →
# provider → registered → evidence client legs → serving.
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
# CHAIN_S: the shell domain — prompt → the scripted command stream →
# parked. scan_chain takes each marker's FIRST occurrence, so only the
# unique verbs chain here: `cmd=run` (the first, `run missing`),
# `cmd=ps` (the first), `cmd=quit`. Wire tokens are picked contiguous:
# kernel SCHED prints splice mid-line between the shell's per-field
# con_write calls, so `run missing: no-such-program` and
# `spawned hello pid=` never land whole — `no-such-program` and
# `state=live` are the honest fragments. The repeated `run hello`
# fills and the exhaustion refusals are pinned by count corroboration
# below.
CHAIN_S=(
    "[SHELL] SHELL_RDI_MATCH rdi="
    "[SHELL] SHELL_DDENV_CORROBORATED devices=0"
    "[SHELL] shell registered"
    "[SHELL] console door="
    "[SHELL] console hello ack ver=1"
    "[SHELL] prompt up"
    "[SHELL] cmd=help"
    "[SHELL] cmd=run"
    "no-such-program"
    "state=live"
    "[SPAWN] reaped band"
    "[SHELL] cmd=ps"
    "processes (pm door LIST):"
    "bands used="
    "[SHELL] cmd=status"
    "[SHELL] cmd=kill"
    "not-spawned"
    "[SPAWN] killed band"
    "killed pid="
    "kill hello"
    "no-such-pid"
    "already-exited"
    "[SHELL] cmd=quit"
    "[SHELL] parked"
)
# Causality edges across the streams.
ORDER_PAIRS=(
    "[CONSOLE] irq4 armed|[CONSOLE] irq4 fired"
    "[CONSOLE] close ack|[SHELL] console hello ack ver=1"
    "[SHELL] prompt up|[SHELL] cmd=help"
    "[D3] blk provider registered|[VFS] blk provider endpoint ok"
    "[D3] vfs registered|[ASSIST] WGT_OPEN name=model.gguf"
    "[SPAWN] registered as pm|[SHELL] cmd=run"
    "[SPAWN] door thread armed|[SPAWN] registered as pm"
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
        #    the UART is armed; it then CLOSES the epoch. (Bound under
        #    the global deadline so a late boot still proceeds.)
        if wait_marker "$iter_log" "[CONSOLE] irq4 armed" "$deadline"; then
            printf '\n' >&8
            log "[u5-inject] fed LF to console evidence client (its READ poll closes the epoch fast)"
        fi
        # 2) the shell owns the epoch once the first prompt is up;
        #    `pm` must also be published before `run` can bind it
        #    (the door thread registers after its stack/tcb staging).
        wait_marker "$iter_log" "[SHELL] prompt up" "$deadline" || exit 0
        wait_marker "$iter_log" "[SPAWN] registered as pm" "$deadline" || exit 0
        printf 'help\n' >&8;  log "[u5-inject] sent: help"
        while [[ $(cmd_count "$iter_log") -lt 1 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 3) the typed-refusal lattice first: names that decode but
        #    have no `user-*.elf` member → NO_SUCH_PROGRAM. `run
        #    registry` is the M-U-1a cell — a service ELF name can
        #    never resolve inside the program manifest.
        printf 'run missing\n' >&8;  log "[u5-inject] sent: run missing"
        while [[ $(cmd_count "$iter_log") -lt 2 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'run registry\n' >&8;  log "[u5-inject] sent: run registry (service-ELF refusal)"
        while [[ $(cmd_count "$iter_log") -lt 3 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 4) the wedge cell: `run bye` spawns a program that EXITS;
        #    the second `run bye`'s RUN-entry sweep reaps the dead
        #    domain's band ([SPAWN] reaped band) and the acquire
        #    reuses it — `run bye -> band 0` twice is M-U-1b's proof.
        printf 'run bye\n' >&8;  log "[u5-inject] sent: run bye (band 0 — exits)"
        while [[ $(cmd_count "$iter_log") -lt 4 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'run bye\n' >&8;  log "[u5-inject] sent: run bye (reaps + reuses band 0)"
        while [[ $(cmd_count "$iter_log") -lt 5 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'ps\n' >&8;  log "[u5-inject] sent: ps (exited rows + gap for bye2's reap)"
        while [[ $(cmd_count "$iter_log") -lt 6 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 5) hello on the narrowed mints — badged lookup-scoped
        #    registry EP + no bootstrap untyped (M-U-2) — its own
        #    end-to-end evidence reproves the authority it uses.
        printf 'run hello\n' >&8;  log "[u5-inject] sent: run hello (narrowed mints)"
        while [[ $(cmd_count "$iter_log") -lt 7 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'ps\n' >&8;  log "[u5-inject] sent: ps"
        while [[ $(cmd_count "$iter_log") -lt 8 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 6) fill the pool: the second hello, then two more RUNs must
        #    BOTH refuse POOL_EXHAUSTED typed — the sweep finds both
        #    bands live (hello never exits), so refuse, don't die.
        printf 'run hello\n' >&8;  log "[u5-inject] sent: run hello (band fill 1)"
        while [[ $(cmd_count "$iter_log") -lt 9 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # U11: the raised pool takes two more live hellos — bands
        # 2 and 3 — before the typed refusals start.
        printf 'run hello\n' >&8;  log "[u5-inject] sent: run hello (band fill 2)"
        while [[ $(cmd_count "$iter_log") -lt 10 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'run hello\n' >&8;  log "[u5-inject] sent: run hello (band fill 3 — pool full 4/4)"
        while [[ $(cmd_count "$iter_log") -lt 11 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'run hello\n' >&8;  log "[u5-inject] sent: run hello (exhaustion cell 1 — the N+1 RUN)"
        while [[ $(cmd_count "$iter_log") -lt 12 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'run hello\n' >&8;  log "[u5-inject] sent: run hello (exhaustion cell 2)"
        while [[ $(cmd_count "$iter_log") -lt 13 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'ps\n' >&8;  log "[u5-inject] sent: ps (final row states — bands used=4/4)"
        while [[ $(cmd_count "$iter_log") -lt 14 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 7) U8 lifecycle leg — the v2 ops on the negotiated epoch.
        #    Pids ride out of the log, never hardcoded: `pid=` ACKs
        #    land in spawn order (bye,bye,hello,hello), `  pid ` rows
        #    in table order (services first — the kill on one earns
        #    `not-spawned`, R-U-3's typed refusal).
        mapfile -t spawn_pids < <(grep -aoE 'pid=[0-9]+' "$iter_log" | grep -oE '[0-9]+' || true)
        bye_pid="${spawn_pids[0]:-0}"
        live_pid="${spawn_pids[$((${#spawn_pids[@]} - 1))]:-0}"
        svc_pid="$(grep -aoE '  pid [0-9]+' "$iter_log" | head -n1 | grep -oE '[0-9]+' || true)"
        svc_pid="${svc_pid:-0}"
        printf 'status %s\n' "$bye_pid" >&8;  log "[u5-inject] sent: status $bye_pid (exit record — state word, no fabricated code)"
        while [[ $(cmd_count "$iter_log") -lt 15 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'kill %s\n' "$svc_pid" >&8;  log "[u5-inject] sent: kill $svc_pid (service pid -> not-spawned, R-U-3)"
        while [[ $(cmd_count "$iter_log") -lt 16 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'kill %s\n' "$live_pid" >&8;  log "[u5-inject] sent: kill $live_pid (live hello -> killed)"
        while [[ $(cmd_count "$iter_log") -lt 17 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'ps\n' >&8;  log "[u5-inject] sent: ps (killed row + spawn-budget footer — bands used=3/4)"
        while [[ $(cmd_count "$iter_log") -lt 18 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'status %s\n' "$live_pid" >&8;  log "[u5-inject] sent: status $live_pid (the killed record serves)"
        while [[ $(cmd_count "$iter_log") -lt 19 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'status 999\n' >&8;  log "[u5-inject] sent: status 999 (no-such-pid)"
        while [[ $(cmd_count "$iter_log") -lt 20 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'kill %s\n' "$live_pid" >&8;  log "[u5-inject] sent: kill $live_pid (dead row -> already-exited)"
        while [[ $(cmd_count "$iter_log") -lt 21 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 8) honest close — release the epoch, park (not shutdown).
        printf 'quit\n' >&8;  log "[u5-inject] sent: quit"
        wait_marker "$iter_log" "[SHELL] parked" "$deadline" || true
    ) &
    inject_pid=$!

    set +e
    timeout --foreground "${timeout_s}s" "$qemu_bin" "${qemu_args[@]}" >>"$iter_log" 2>&1
    status=$?
    set -e

    wait "$inject_pid" 2>/dev/null || true
    wait "$cat_pid" 2>/dev/null || true

    a_ok=0; r_ok=0; b_ok=0; v_ok=0; g_ok=0; c_ok=0; p_ok=0; x_ok=0; s_ok=0; o_ok=0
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
    scan_chain "S" "$i" "$iter_log" "${CHAIN_S[@]}" && s_ok=1 || true
    o_ok=0
    for pair in "${ORDER_PAIRS[@]}"; do
        scan_order_pair "$i" "$iter_log" "$pair" || o_ok=1
    done
    [[ "$o_ok" -eq 0 ]] && echo "iter${i}_order_pairs=all_honored" >> "$cmd_side" || true

    # Fail-pattern scan — absence matters as much as marker presence.
    # NOTE: `reason=busy` is deliberately NOT a failure here — the
    # shell's epoch HELLOs retry on busy by contract (console's
    # evidence client holds the door until its CLOSE; the assistant
    # holds vfs through staging). Transient busy rejections are the
    # single-requester discipline working; they're counted as detail
    # below instead.
    for failpat in "FAIL" "PANIC" "panic" "unhandled" "MISMATCH" "VBLK_LEGACY_MODE" "VFS_LEGACY_MODE" "VBLK_RDI_MISMATCH" "VFS_RDI_MISMATCH" "VFS_DDENV_FAIL" "SHELL_RDI_MISMATCH" "SHELL_DDENV_FAIL" "HELLO_RDI_MISMATCH" "not-a-domain-spawn" "spawn denied" "spawn deferred" "claim failed" "VBLK_DMA_DOMAIN_CREATE_FAILED" "VBLK_DDENV_FAIL" "reason=no-hello" "reason=no-session" "reason=malformed" "reason=fault" "reason=blk-lookup" "reason=blk-hello" "reason=mount" "reason=vfs-register" "WGT_REFUSED" "WGT_FAIL" "WGT_SKIP" "RDI_MISMATCH" "ddenv-not-claims-free" "ioport-enable" "irq4-bind" "irq4-ack" "rx-wait" "console-register" "shell-register" "console-absent" "console-hello" "door NOT armed" "door dead" "serving unregistered" "pm: door absent" "kill-failed" ": unsupported-version"; do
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
    # `commands:` is scanned as a prefix — kernel sched prints splice
    # mid-line on the shared UART (documented interleave), so the tail
    # of the help banner is not guaranteed contiguous.
    for detail in "commands: help echo ls cat stat tail" "no-such-program" "state=live" "pool-exhausted" "processes (pm door LIST):" "live " "exit " "[SPAWN] registered as pm" "[SPAWN] run hello -> band" "[SPAWN] run bye -> band 0" "[SPAWN] run hello -> band 3" "[SPAWN] reaped band" "[BYE] alive" "[BYE] exit" "[HELLO] alive" "[HELLO] domain-arm corroborated" "[HELLO] registry blk=" "[HELLO] done" "console epoch released" "platform claim minted" "irq4 fired" "rx drained n=" "bands used=4/4" "untyped watermark" "kill hello" "[SPAWN] killed band" "killed pid=" "not-spawned" "no-such-pid" "already-exited"; do
        line="$(grep -anF "$detail" "$iter_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done
    # Count-pinned repeats — the chain scanner can't order identical
    # markers, so the 4 fills + the exhaustion refusals are counted:
    # exactly 4 bands/hellos (the U11 raised pool), exactly 2 bye runs
    # on the reaped band 0
    # (the wedge), ≥2 reaped-band markers, exactly 2 exhaustion
    # refusals (the N+1 and N+2 RUNs), exactly 2 no-such-program
    # refusals (`missing` + the
    # service-ELF `registry`), 4 LIST pulls, 6 `state=live` ACKs.
    echo "iter${i}_spawn_run_hello_count=$(grep -acF '[SPAWN] run hello -> band' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_spawn_run_bye_band0_count=$(grep -acF '[SPAWN] run bye -> band 0' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_reaped_band_count=$(grep -acF '[SPAWN] reaped band' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_bye_alive_count=$(grep -acF '[BYE] alive' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_bye_exit_count=$(grep -acF '[BYE] exit' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_exited_row_count=$(grep -acF 'exit ' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_hello_alive_count=$(grep -acF '[HELLO] alive' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_hello_corroborated_count=$(grep -acF '[HELLO] domain-arm corroborated' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_hello_regblk_count=$(grep -acF '[HELLO] registry blk=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_hello_done_count=$(grep -acF '[HELLO] done' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pool_exhausted_count=$(grep -acF 'pool-exhausted' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_no_such_program_count=$(grep -acF 'no-such-program' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pm_list_count=$(grep -acF 'processes (pm door LIST):' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_live_row_state_count=$(grep -acF 'live ' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_state_live_ack_count=$(grep -acF 'state=live' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_pid_row_count=$(grep -acF '  pid ' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_bands_used_count=$(grep -acF 'bands used=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_bands_used_4of4_count=$(grep -acF 'bands used=4/4' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_bands_used_3of4_count=$(grep -acF 'bands used=3/4' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_killed_pid_count=$(grep -acF 'killed pid=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_killed_band_count=$(grep -acF '[SPAWN] killed band' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_kill_hello_row_count=$(grep -acF 'kill hello' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_not_spawned_count=$(grep -acF 'not-spawned' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_no_such_pid_count=$(grep -acF 'no-such-pid' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_already_exited_count=$(grep -acF 'already-exited' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_status_cmd_count=$(grep -acF 'cmd=status' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_kill_cmd_count=$(grep -acF 'cmd=kill' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_prompt_count=$(grep -acF 'veridian> ' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_rx_byte_count=$(grep -acF '[CONSOLE] rx byte=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_busy_err_count=$(grep -acF 'reason=busy' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_cmd_count=$(grep -acF '[SHELL] cmd=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_registered_probe_count=$(grep -acF 'registered' "$iter_log" | head -1 || true)" >> "$cmd_side"

    {
        echo "iter${i}_exit_status=$status"
        if [[ "$status" -eq 124 ]]; then
            echo "iter${i}_timeout_status=timed_out"
        else
            echo "iter${i}_timeout_status=not_timed_out"
        fi
        if [[ "$a_ok" -eq 1 && "$r_ok" -eq 1 && "$b_ok" -eq 1 && "$v_ok" -eq 1 && "$g_ok" -eq 1 && "$c_ok" -eq 1 && "$p_ok" -eq 1 && "$x_ok" -eq 1 && "$s_ok" -eq 1 && "$o_ok" -eq 0 ]]; then
            echo "iter${i}_marker_chains=all_present_in_order"
        else
            echo "iter${i}_marker_chains=BROKEN"
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status chains=$([[ $a_ok -eq 1 ]] && echo -n A || echo -n 'A!')$([[ $r_ok -eq 1 ]] && echo -n R || echo -n 'R!')$([[ $b_ok -eq 1 ]] && echo -n B || echo -n 'B!')$([[ $v_ok -eq 1 ]] && echo -n V || echo -n 'V!')$([[ $g_ok -eq 1 ]] && echo -n G || echo -n 'G!')$([[ $c_ok -eq 1 ]] && echo -n C || echo -n 'C!')$([[ $p_ok -eq 1 ]] && echo -n P || echo -n 'P!')$([[ $x_ok -eq 1 ]] && echo -n X || echo -n 'X!')$([[ $s_ok -eq 1 ]] && echo -n S || echo -n 'S!')$([[ $o_ok -eq 0 ]] && echo -n O || echo -n 'O!') log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    if [[ "$status" -ne 0 && "$status" -ne 124 && "$overall_status" -eq 0 ]]; then
        overall_status="$status"
    fi
done

{
    echo "timestamp_end=$(date -Iseconds)"
    echo "exit_status=$overall_status"
} >> "$cmd_side"

log "[DONE] sidecar=$cmd_side"
