#!/usr/bin/env bash
# run-u12-bulkread-tcg.sh — Track U.12 vfs bulk-read TCG leg
# (A-U12-BULK; extends the A-U6-VFS non-regression suite): the D3_VFS
# contract grows ONE additive op — `D3_VFS_READ_BULK` = 0x4A in the
# vfs band — carrying up to `D3_BULK_MAX` = 4096 staged bytes per
# request over the same CHUNK/NEXT/DONE pull machinery (the U6 named
# carry: bulk reads above the 512-B window no longer walk one
# rendezvous per chunk). Both vfs-band providers serve it
# (blk-backed `vfs` and RAM `tmpfs`); the shell's `cat` goes
# bulk-first and falls back to the chunked path only on the typed
# `unknown-op` refusal.
#
# THE INJECTION CHOREOGRAPHY (the lane's claim: "`cat` on a multi-KiB
# file is byte-verbatim via bulk — one request, not eight; two
# requesters bulk-reading the same file get independent windows; a
# bulk read interleaved with a chunked read on the same fd keeps one
# honest position; every refusal is typed on the wire"):
# QEMU's `-chardev pipe` exposes COM1 as host FIFOs. The runner writes:
#   1. `irq4 armed` → one LF for the console evidence client.
#   2. `[SHELL] prompt up` AND `[SPAWN] registered as pm` → the shell
#      owns its epoch; the pm door is published. Each command gates on
#      the next `[SHELL] cmd=` marker.
#   3. `mounts`, `ls`, `write`/`cat`/`append`/`stat` on tmpfs,
#      `write blk:ro.tmp` (read-only refusal), `tail multisector.bin`
#      — the U6 surface verbatim (non-regression).
#   4. `run bulkread` — the spawned evidence program: a pre-HELLO
#      READ_BULK earns `no-session`; it fills `tmp:br_big.tmp` with
#      4 KiB of word-indexed pattern via WRITE; len=0 earns
#      `malformed`, a foreign fd earns `bad-handle`; chunked-then-bulk
#      on ONE fd verifies the shared cursor (words 64..511 verify);
#      then SEEK_SET 0 + a 512-word bulk pull, half drained, prints
#      `[BR] pull-armed` and PAUSES on a bounded yield spin.
#   5. `cat tmp:br_big.tmp` lands INSIDE that pause — the shell's
#      SECOND-session bulk read (independent windows) — then the
#      program resumes, the remaining 256 staged words still verify,
#      and `[BR] parked` ends its legs (epochs released first).
#   6. `cat tmp:br_big.tmp` again + `cat multisector.bin` — the
#      shell's own bulk reads print `bulk_reads=1 chunked_equiv=8`
#      (tmpfs 4 KiB) and `=1 / =2` (vfs 768 B) — the round-trip
#      reduction on the wire.
#   7. `run filereader` → its U6 legs → `cat hello.txt` + `ls tmp:`
#      while filereader holds epochs → `rm` + `cat` (not-found) →
#      `quit`.
#
# Initramfs: registry + virtio_blk_driver + vfs_server + assistant +
# console + tmpfs + shell + user-hello + user-filereader +
# user-bulkread (the last three are DATA members under M-U-1a's
# `user-*.elf` operand bound — only the pm door loads them).
# Timeout-124 is the designed exit. TCG only: no KVM claims, no
# hardware claims.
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
  tools/run-u12-bulkread-tcg.sh [options]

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
    [[ -n "$log_path" ]] || log_path="$run_root/logs/track-u12-bulkread-tcg.log"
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
    log "=   VeridianOS U.12 VFS BULK-READ TCG Builder            ="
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

    # Initramfs: the U.5 fabric + U.6's tmpfs service domain (a real
    # DRIVER_DOMAINS row, claims-free) + the pool programs as
    # `user-*.elf` DATA members — M-U-1a's operand bound: they are no
    # DRIVER_DOMAINS rows, so the static loop never spawns them and
    # only the pm door's RUN resolves `user-<name>.elf`.
    local stage="$run_root/build-stage"
    if [[ -z "$run_root" ]]; then
        stage="$(mktemp -d /tmp/veridian-u12-stage.XXXXXX)"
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

    # Pool programs — `run hello` / `run filereader` / `run bulkread`
    # resolve `user-<name>.elf` door-side (M-U-1a).
    for member in hello filereader bulkread; do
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
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-u12.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-u12.XXXXXX.fd)"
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
blk_disk="/tmp/u12-disks/u12_d1.$$.img"
[[ -n "$run_root" ]] && blk_disk="$run_root/disks/u12_d1.img"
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
    echo "script=LF for console evidence client at 'irq4 armed'; then prompt+pm-gated: mounts, ls, write tmp:hello.tmp, cat tmp:hello.tmp, append, cat, stat, write blk:ro.tmp (read-only), tail multisector.bin (SEEK), run bulkread (refusals + same-fd + armed-pull pause), cat tmp:br_big.tmp INSIDE the pause (independent windows), cat tmp:br_big.tmp + cat multisector.bin (bulk_reads=1 counts), run filereader (concurrent bind + arena exhaustion), cat hello.txt + ls tmp: while filereader holds epochs, rm, cat (not-found), quit"
    echo "backend=QEMU-TCG ($qemu_bin, -accel tcg -cpu max, q35, intel-iommu, virtio-blk-pci + VRD1FS disk, COM1 pipe chardev)"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
    echo "note=TCG emulated-evidence for Track U.12 — 'D3_VFS_READ_BULK arms a ≤D3_BULK_MAX pull in one request; per-session stages give requesters independent windows; one fd cursor serves chunked+bulk alike; refusals are typed on the wire'; not hardware, not a performance claim"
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
# CHAIN_T: the tmpfs domain's own program order — entry → DDENV
# corroborated → arena banner → registered → serving.
CHAIN_T=(
    "[TMPFS] alive"
    "[TMPFS] TMPFS_DDENV_CORROBORATED devices=0"
    "[TMPFS] arena bytes="
    "[TMPFS] tmpfs registered"
    "[TMPFS] serving door=97"
)
# CHAIN_U: the spawned bulkread program's legs — corroborate →
# lookups → the PRE-SESSION refusal (no-session before HELLO) → bind
# both epochs → fill br_big.tmp (4KiB pattern via WRITE) → the two
# typed refusals (len0=malformed, foreign fd=bad-handle) → same-fd
# chunked-then-bulk verify → the armed-pull PAUSE (the shell's cat
# lands inside it) → resumed pull verifies → the >BULK_MAX request
# clamps to the band → the raw blk door's untyped refusal → the vfs
# same-fd leg → epochs released → parked. The `verified=1` literals
# are load-bearing: a mismatch (corrupted stage, wrong cursor)
# breaks the chain.
CHAIN_U=(
    "[BR] alive"
    "[BR] domain-arm corroborated"
    "[BR] lookup vfs="
    "[BR] refusal pre-session code=3"
    "[BR] bound vfs=1 tmpfs=1"
    "[BR] fill wrote=4096"
    "[BR] create-full no-mutation=1 recovered=1"
    "[BR] refusal len0 code=1"
    "[BR] refusal bad-handle code=6"
    "[BR] samefd chunked=64 bulk=448 verified=1"
    "[BR] pull-armed half=256"
    "[BR] resumed-pull words=256 verified=1"
    "[BR] clamp requested=8192 served=4096 verified=1"
    "[BR] blk-door hello=0"
    "[BR] refusal blk-door code=0"
    "[BR] vfs samefd chunked=64 bulk=32"
    "[BR] epochs-released"
    "[BR] parked"
)
# CHAIN_F: the spawned filereader's legs — corroborate → lookup both
# providers → bind both epochs → vfs read of hello.txt (concurrent
# with the shell's live requester) → tmpfs arena exhaustion (typed
# file-too-large on the 8KiB slice, typed too-many-files on the
# 8-slot table) → park holding both epochs.
CHAIN_F=(
    "[FR] alive"
    "[FR] domain-arm corroborated"
    "[FR] lookup vfs="
    "[FR] bound vfs=1 tmpfs=1"
    "[FR] vfs hello.txt bytes="
    "[FR] exhaust write err code=11"
    "[FR] exhaust create err code=9"
    "[FR] parking epochs-held vfs+tmpfs"
)
# CHAIN_S: the shell domain — prompt → the scripted command stream →
# parked. scan_chain takes each marker's FIRST occurrence, so only the
# unique verbs chain here: cmd=mounts / cmd=ls / cmd=write (the tmp:
# write — first `write` dispatch), cmd=cat (first cat — the verbatim
# 8-byte readback), cmd=append, cmd=stat, cmd=tail, cmd=run, cmd=rm,
# cmd=quit. Wire tokens are picked contiguous where sched prints can
# splice mid-line; byte-exact payloads and the typed-refusal tags are
# corroborated by the detail scan below.
CHAIN_S=(
    "[SHELL] SHELL_RDI_MATCH rdi="
    "[SHELL] SHELL_DDENV_CORROBORATED devices=0"
    "[SHELL] shell registered"
    "[SHELL] console door="
    "[SHELL] console hello ack ver=1"
    "[SHELL] prompt up"
    "[SHELL] cmd=mounts"
    "[SHELL] cmd=ls"
    "[SHELL] cmd=write"
    "[SHELL] cmd=cat"
    "[SHELL] cmd=append"
    "[SHELL] cmd=stat"
    "[SHELL] cmd=tail"
    "[SHELL] cmd=run"
    "[SHELL] cmd=rm"
    "[SHELL] cmd=quit"
    "[SHELL] parked"
)
# Causality edges across the streams. The U12 interleave is pinned by
# `pull-armed → chunked_equiv=8 → resumed-pull`: the shell's cat of the
# 4KiB file (the only `chunked_equiv=8` producer at that point)
# completes INSIDE bulkread's armed-pull pause — two requesters, one
# file, independent windows — and the resumed half still verifies.
ORDER_PAIRS=(
    "[CONSOLE] irq4 armed|[CONSOLE] irq4 fired"
    "[CONSOLE] close ack|[SHELL] console hello ack ver=1"
    "[SHELL] prompt up|[SHELL] cmd=mounts"
    "[D3] blk provider registered|[VFS] blk provider endpoint ok"
    "[D3] vfs registered|[ASSIST] WGT_OPEN name=model.gguf"
    "[SPAWN] door thread armed|[SPAWN] registered as pm"
    "[TMPFS] serving door=97|[SHELL] cmd=mounts"
    "[TMPFS] tmpfs registered|[SHELL] cmd=ls"
    "[SHELL] cmd=run|[BR] alive"
    "[BR] pull-armed half=256|chunked_equiv=8"
    "chunked_equiv=8|[BR] resumed-pull words=256 verified=1"
    "[BR] parked|[FR] alive"
    "[FR] parking epochs-held vfs+tmpfs|[SHELL] cmd=quit"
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
            log "[u12-inject] fed LF to console evidence client (its READ poll closes the epoch fast)"
        fi
        # 2) the shell owns the epoch once the first prompt is up;
        #    `pm` must also be published before `run` can bind it.
        wait_marker "$iter_log" "[SHELL] prompt up" "$deadline" || exit 0
        wait_marker "$iter_log" "[SPAWN] registered as pm" "$deadline" || exit 0
        # 3) the provider roster: blk + vfs (ro) + tmpfs (rw arena).
        printf 'mounts\n' >&8;  log "[u12-inject] sent: mounts"
        while [[ $(cmd_count "$iter_log") -lt 1 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 4) bare ls enumerates BOTH namespaces on the v2 LS pull.
        printf 'ls\n' >&8;  log "[u12-inject] sent: ls"
        while [[ $(cmd_count "$iter_log") -lt 2 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 5) the R-U-4 write path: CREATE+WRITE 8 aligned bytes, then
        #    cat returns them byte-verbatim.
        printf 'write tmp:hello.tmp AABBCCDD\n' >&8;  log "[u12-inject] sent: write tmp:hello.tmp AABBCCDD"
        while [[ $(cmd_count "$iter_log") -lt 3 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'cat tmp:hello.tmp\n' >&8;  log "[u12-inject] sent: cat tmp:hello.tmp (8B verbatim)"
        while [[ $(cmd_count "$iter_log") -lt 4 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 6) append (OPEN + SEEK_END + WRITE) → 16B verbatim cat.
        printf 'append tmp:hello.tmp EEFFGGHH\n' >&8;  log "[u12-inject] sent: append tmp:hello.tmp EEFFGGHH"
        while [[ $(cmd_count "$iter_log") -lt 5 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'cat tmp:hello.tmp\n' >&8;  log "[u12-inject] sent: cat tmp:hello.tmp (16B verbatim)"
        while [[ $(cmd_count "$iter_log") -lt 6 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 7) the v2 STAT op: `tmp:hello.tmp - 16 bytes type=file`.
        printf 'stat tmp:hello.tmp\n' >&8;  log "[u12-inject] sent: stat tmp:hello.tmp"
        while [[ $(cmd_count "$iter_log") -lt 7 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 8) R-U-4 on the wire: a write-path op on the blk provider is
        #    the typed read-only refusal, never a write.
        printf 'write blk:ro.tmp ZZ\n' >&8;  log "[u12-inject] sent: write blk:ro.tmp (typed read-only)"
        while [[ $(cmd_count "$iter_log") -lt 8 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 9) SEEK on the ro provider: tail reads the last 512-byte
        #    window of the 768-byte multisector.bin by cursor
        #    reposition (END-512 -> off 256), not a re-open.
        printf 'tail multisector.bin\n' >&8;  log "[u12-inject] sent: tail multisector.bin (SEEK leg)"
        while [[ $(cmd_count "$iter_log") -lt 9 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 10) the U12 evidence program: `run bulkread` — its refusal
        #     legs land first (pre-session, len0, bad-handle), it fills
        #     tmp:br_big.tmp with 4 KiB of word-indexed pattern, proves
        #     the shared fd cursor chunked→bulk, then ARMS a 512-word
        #     bulk pull, drains half, prints `pull-armed`, and pauses.
        printf 'run bulkread\n' >&8;  log "[u12-inject] sent: run bulkread"
        while [[ $(cmd_count "$iter_log") -lt 10 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_marker "$iter_log" "[BR] pull-armed half=256" "$deadline" || exit 0
        # 11) THE INTERLEAVE: the shell bulk-reads the SAME file inside
        #     bulkread's armed-pull pause — a second session, its own
        #     staged window (`bulk_reads=1 chunked_equiv=8`). The
        #     ORDER_PAIRS pin the causality: the cat completes before
        #     `resumed-pull` fires.
        printf 'cat tmp:br_big.tmp\n' >&8;  log "[u12-inject] sent: cat tmp:br_big.tmp (inside [BR] armed-pull pause)"
        while [[ $(cmd_count "$iter_log") -lt 11 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_marker "$iter_log" "[BR] parked" "$deadline" || exit 0
        # 12) the shell's own bulk reads: br_big.tmp again (tmpfs,
        #     bulk_reads=1 chunked_equiv=8) and multisector.bin (vfs,
        #     768 B → chunked_equiv=2) — the round-trip reduction on
        #     both providers.
        printf 'cat tmp:br_big.tmp\n' >&8;  log "[u12-inject] sent: cat tmp:br_big.tmp (bulk_reads=1 chunked_equiv=8)"
        while [[ $(cmd_count "$iter_log") -lt 12 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'cat multisector.bin\n' >&8;  log "[u12-inject] sent: cat multisector.bin (bulk on vfs)"
        while [[ $(cmd_count "$iter_log") -lt 13 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 13) the U6 multi-requester non-regression leg: `run
        #     filereader` binds its own vfs+tmpfs epochs while the
        #     shell is a live requester — its vfs hello.txt read is
        #     already concurrent; then it drives the tmpfs arena to
        #     both typed bounds and PARKS holding the epochs.
        printf 'run filereader\n' >&8;  log "[u12-inject] sent: run filereader"
        while [[ $(cmd_count "$iter_log") -lt 14 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        wait_marker "$iter_log" "[FR] parking epochs-held vfs+tmpfs" "$deadline" || exit 0
        # 14) second requester on BOTH doors while filereader's epochs
        #     are held — under the lifted single-requester policy this
        #     was `busy` ERR; under v2 both are served.
        printf 'cat hello.txt\n' >&8;  log "[u12-inject] sent: cat hello.txt (concurrent with [FR] vfs epoch)"
        while [[ $(cmd_count "$iter_log") -lt 15 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'ls tmp:\n' >&8;  log "[u12-inject] sent: ls tmp: (concurrent with [FR] tmpfs epoch)"
        while [[ $(cmd_count "$iter_log") -lt 16 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 15) DELETE + typed not-found on the deleted file.
        printf 'rm tmp:hello.tmp\n' >&8;  log "[u12-inject] sent: rm tmp:hello.tmp"
        while [[ $(cmd_count "$iter_log") -lt 17 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        printf 'cat tmp:hello.tmp\n' >&8;  log "[u12-inject] sent: cat tmp:hello.tmp (typed not-found)"
        while [[ $(cmd_count "$iter_log") -lt 18 && $(date +%s) -lt $deadline ]]; do sleep 0.5; done
        # 16) honest close — release the epoch, park (not shutdown).
        printf 'quit\n' >&8;  log "[u12-inject] sent: quit"
        wait_marker "$iter_log" "[SHELL] parked" "$deadline" || true
    ) &
    inject_pid=$!

    set +e
    timeout --foreground "${timeout_s}s" "$qemu_bin" "${qemu_args[@]}" >>"$iter_log" 2>&1
    status=$?
    set -e

    wait "$inject_pid" 2>/dev/null || true
    wait "$cat_pid" 2>/dev/null || true

    a_ok=0; r_ok=0; b_ok=0; v_ok=0; g_ok=0; c_ok=0; p_ok=0; x_ok=0; t_ok=0; u_ok=0; f_ok=0; s_ok=0; o_ok=0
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
    scan_chain "U" "$i" "$iter_log" "${CHAIN_U[@]}" && u_ok=1 || true
    scan_chain "F" "$i" "$iter_log" "${CHAIN_F[@]}" && f_ok=1 || true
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
    # below instead. Same for `reason=no-session` — bulkread's
    # pre-HELLO leg produces it exactly once BY DESIGN (the typed
    # refusal is the evidence); it is count-pinned below.
    for failpat in "FAIL" "PANIC" "panic" "unhandled" "MISMATCH" "VBLK_LEGACY_MODE" "VFS_LEGACY_MODE" "VBLK_RDI_MISMATCH" "VFS_RDI_MISMATCH" "VFS_DDENV_FAIL" "SHELL_RDI_MISMATCH" "SHELL_DDENV_FAIL" "HELLO_RDI_MISMATCH" "not-a-domain-spawn" "spawn denied" "spawn deferred" "claim failed" "VBLK_DMA_DOMAIN_CREATE_FAILED" "VBLK_DDENV_FAIL" "reason=no-hello" "reason=malformed" "reason=fault" "reason=blk-lookup" "reason=blk-hello" "reason=mount" "reason=vfs-register" "WGT_REFUSED" "WGT_FAIL" "WGT_SKIP" "RDI_MISMATCH" "ddenv-not-claims-free" "ioport-enable" "irq4-bind" "irq4-ack" "rx-wait" "console-register" "shell-register" "console-absent" "console-hello" "door NOT armed" "door dead" "serving unregistered" "pm: door absent"; do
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
    for detail in "registered (virtio-blk, D3 provider)" "registered - VRD1FS ro" "registered - RAM arena rw" "[SHELL] write name=tmp:hello.tmp bytes=8" "[SHELL] append name=tmp:hello.tmp bytes=8" "bytes type=file" "seek-off=256" "read-only" "tag=read-only" "[SHELL] ls ns=vfs" "[SHELL] ls ns=tmpfs" "[FR] bound vfs=1 tmpfs=1" "exhaust write err code=" "exhaust create err code=" "file-too-large" "too-many-files" "not-found" "epochs-held" "console epoch released" "platform claim minted" "irq4 fired" "rx drained n=" "bulk_reads=" "chunked_equiv=" "[BR] fill wrote=4096" "[BR] resumed-pull" "[BR] clamp" "[BR] refusal" "reason=short-args" "reason=bad-handle" "reason=unknown-op" "[BR] epochs-released"; do
        line="$(grep -anF "$detail" "$iter_log" | head -n1 || true)"
        if [[ -n "$line" ]]; then
            echo "iter${i}_detail_found=$detail" >> "$cmd_side"
        else
            echo "iter${i}_detail_missing=$detail" >> "$cmd_side"
        fi
    done
    # Count-pinned repeats — identical markers can't chain-order, so
    # the byte-exact payloads, the typed refusals, and the
    # multi-requester legs are counted: exactly 2 verbatim cats of
    # hello.tmp (8B then 16B), 1 read-only refusal, the filereader's
    # two exhaustion codes, 1 not-found on the deleted name.
    echo "iter${i}_verbatim16_count=$(grep -acF 'EEFFGGHH' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_verbatim_write_count=$(grep -acF '[SHELL] write name=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_verbatim_append_count=$(grep -acF '[SHELL] append name=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_read_only_err_count=$(grep -acF 'tag=read-only' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_file_too_large_count=$(grep -acF 'code=11' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_too_many_files_count=$(grep -acF 'code=9' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_not_found_count=$(grep -acF 'tag=not-found' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_fr_bound_count=$(grep -acF '[FR] bound vfs=1 tmpfs=1' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_fr_parked_count=$(grep -acF 'epochs-held vfs+tmpfs' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_ls_vfs_count=$(grep -acF '[SHELL] ls ns=vfs' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_ls_tmpfs_count=$(grep -acF '[SHELL] ls ns=tmpfs' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_tmpfs_serving_count=$(grep -acF '[TMPFS] serving door=97' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_tail_seek_count=$(grep -acF 'seek-off=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_session_err_count=$(grep -acF 'reason=sessions-full' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_cmd_count=$(grep -acF '[SHELL] cmd=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_prompt_count=$(grep -acF 'veridian> ' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_rx_byte_count=$(grep -acF '[CONSOLE] rx byte=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_busy_err_count=$(grep -acF 'reason=busy' "$iter_log" || true)" >> "$cmd_side"
    # U12 evidence counts — the refusal legs and the round-trip
    # reduction are count-pinned: exactly ONE pre-session refusal, ONE
    # len0 malformed, ONE bad-handle, ONE blk-door untyped ERR; two
    # `chunked_equiv=8` cats of br_big.tmp (one inside the interleave
    # pause, one clean); ONE `chunked_equiv=2` on multisector.bin; the
    # shell's chunked fallback must NEVER fire on bulk-serving
    # providers (chunked_reads stays absent).
    echo "iter${i}_br_no_session_count=$(grep -acF 'reason=no-session' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_br_short_args_count=$(grep -acF 'reason=short-args' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_br_bad_handle_count=$(grep -acF 'reason=bad-handle' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_br_unknown_op_count=$(grep -acF 'reason=unknown-op' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_bulk_reads1_count=$(grep -acF 'bulk_reads=1' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_chunked_equiv8_count=$(grep -acF 'chunked_equiv=8' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_chunked_equiv2_count=$(grep -acF 'chunked_equiv=2' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_chunked_fallback_count=$(grep -acF 'chunked_reads=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_br_parked_count=$(grep -acF '[BR] parked' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_shell_cmd_count=$(grep -acF '[SHELL] cmd=' "$iter_log" || true)" >> "$cmd_side"
    echo "iter${i}_registered_probe_count=$(grep -acF 'registered' "$iter_log" | head -1 || true)" >> "$cmd_side"

    {
        echo "iter${i}_exit_status=$status"
        if [[ "$status" -eq 124 ]]; then
            echo "iter${i}_timeout_status=timed_out"
        else
            echo "iter${i}_timeout_status=not_timed_out"
        fi
        if [[ "$a_ok" -eq 1 && "$r_ok" -eq 1 && "$b_ok" -eq 1 && "$v_ok" -eq 1 && "$g_ok" -eq 1 && "$c_ok" -eq 1 && "$p_ok" -eq 1 && "$x_ok" -eq 1 && "$t_ok" -eq 1 && "$u_ok" -eq 1 && "$f_ok" -eq 1 && "$s_ok" -eq 1 && "$o_ok" -eq 0 ]]; then
            echo "iter${i}_marker_chains=all_present_in_order"
        else
            echo "iter${i}_marker_chains=BROKEN"
            [[ "$overall_status" -eq 0 ]] && overall_status=1
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status chains=$([[ $a_ok -eq 1 ]] && echo -n A || echo -n 'A!')$([[ $r_ok -eq 1 ]] && echo -n R || echo -n 'R!')$([[ $b_ok -eq 1 ]] && echo -n B || echo -n 'B!')$([[ $v_ok -eq 1 ]] && echo -n V || echo -n 'V!')$([[ $g_ok -eq 1 ]] && echo -n G || echo -n 'G!')$([[ $c_ok -eq 1 ]] && echo -n C || echo -n 'C!')$([[ $p_ok -eq 1 ]] && echo -n P || echo -n 'P!')$([[ $x_ok -eq 1 ]] && echo -n X || echo -n 'X!')$([[ $t_ok -eq 1 ]] && echo -n T || echo -n 'T!')$([[ $u_ok -eq 1 ]] && echo -n U || echo -n 'U!')$([[ $f_ok -eq 1 ]] && echo -n F || echo -n 'F!')$([[ $s_ok -eq 1 ]] && echo -n S || echo -n 'S!')$([[ $o_ok -eq 0 ]] && echo -n O || echo -n 'O!') log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    if [[ "$status" -ne 0 && "$status" -ne 124 && "$overall_status" -eq 0 ]]; then
        overall_status="$status"
    fi
done

{
    echo "timestamp_end=$(date -Iseconds)"
    echo "exit_status=$overall_status"
} >> "$cmd_side"

log "[DONE] sidecar=$cmd_side"
