#!/usr/bin/env bash
# run-d2-persist-tcg.sh — the D2 persistent-storage boot evidence
# (ADR-0014). THREE TCG boots over ONE disk image:
#
#   boot 1 (writable image): the vfs domain mounts VRD2FS through the
#     blk provider (tagged reads, chunked writes, real device flushes);
#     `run d2demo` performs the full client journey — mkdir, 768-byte
#     multi-sector write (sentinel-collision payloads included),
#     byte-for-byte readback, rename, truncate, delete, marker —
#     `[D2DEMO] boot1 PASS`.
#   boot 2 (SAME image file): `run d2demo` verifies the committed
#     state survived the power cut — `[D2DEMO] boot2 persist PASS`.
#   boot 3 (image attached READ-ONLY): the driver negotiates
#     VIRTIO_BLK_F_RO, the mount is read-only, reads still verify and
#     the write probe refuses typed — `[D2DEMO] ro-write refusal typed`.
#
# Every boot's QEMU kill is a POWER CUT (no clean shutdown anywhere).
#
# Usage: tools/run-d2-persist-tcg.sh [--run-root DIR] [--timeout SECS]
# The evidence log lands at $run_root/logs/d2-persist-tcg.log.

set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

run_root=""
timeout_s=2400
qemu_bin="${QEMU_BIN:-qemu-system-x86_64}"
skip_build=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --run-root) run_root="${2:?}"; shift 2 ;;
        --timeout) timeout_s="${2:?}"; shift 2 ;;
        --skip-build) skip_build=1; shift ;;
        -h|--help)
            sed -n '2,16p' "$0"; exit 0 ;;
        *) echo "unknown argument: $1" >&2; exit 2 ;;
    esac
done

[[ -n "$run_root" ]] || run_root="$project_root/kernel/logs/solo-integration/d2-persist-run"
mkdir -p "$run_root"/{logs,esp,ovmf,serial,disks,target}
log_path="$run_root/logs/d2-persist-tcg.log"
: > "$log_path"

log() { printf '[%s] %s\n' "$(date +%H:%M:%S)" "$*" | tee -a "$log_path"; }

export PATH="$PATH:$HOME/.cargo/bin:/c/Program Files/qemu"
command -v cargo >/dev/null || { log "FATAL cargo missing"; exit 1; }
command -v "$qemu_bin" >/dev/null || { log "FATAL qemu missing"; exit 1; }
command -v python3 >/dev/null || { log "FATAL python3 missing"; exit 1; }
command -v timeout >/dev/null || { log "FATAL timeout missing"; exit 1; }

CARGO_TARGET_DIR="$run_root/target"
export CARGO_TARGET_DIR
export RUST_MIN_STACK=16777216

AGENT_RUSTFLAGS="-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=-no-dynamic-linker"

KERNEL_FEATURES="r02b-i1-logical-topology,pci-program,iommu-program-confirm,storage-d1"
INIT_FEATURES="blk-conf-profile"

# ── Firmware ─────────────────────────────────────────────────────────────
OVMF_CODE="/c/Program Files/qemu/share/edk2-x86_64-code.fd"
OVMF_VARS_TEMPLATE="/c/Program Files/qemu/share/edk2-i386-vars.fd"
[[ -f "$OVMF_CODE" ]] || { log "FATAL no OVMF code at $OVMF_CODE"; exit 1; }
[[ -f "$OVMF_VARS_TEMPLATE" ]] || { log "FATAL no OVMF vars template"; exit 1; }

# ── Build + stage ────────────────────────────────────────────────────────
stage_esp() {
    local target="$CARGO_TARGET_DIR/x86_64-unknown-uefi/debug"
    [[ -d "$target" ]] || target="$CARGO_TARGET_DIR/x86_64-unknown-uefi/release"
    mkdir -p "$run_root/esp/EFI/BOOT" "$run_root/esp/EFI/veridian"
    cp "$target/veridian-bootloader.efi" "$run_root/esp/EFI/BOOT/BOOTX64.EFI"
    local kt="$CARGO_TARGET_DIR/x86_64-unknown-none/debug"
    [[ -d "$kt" ]] || kt="$CARGO_TARGET_DIR/x86_64-unknown-none/release"
    cp "$kt/veridian-kernel" "$run_root/esp/EFI/veridian/kernel.bin"
    cp "$kt/init" "$run_root/esp/EFI/veridian/init.elf"
    cp "$run_root/stage/initramfs.tar" "$run_root/esp/EFI/veridian/initramfs.tar"
    log "[STAGE] esp staged"
}

build_all() {
    mkdir -p "$run_root/stage"
    local member name kind elf package features
    log "[BUILD] kernel features=$KERNEL_FEATURES"
    RUSTFLAGS="" cargo build -p veridian-kernel --target x86_64-unknown-none --features "$KERNEL_FEATURES"
    cargo build -p init --target x86_64-unknown-none --features "$INIT_FEATURES"
    cargo build -p veridian-bootloader --target x86_64-unknown-uefi
    # Every manifest member, with per-member feature/elf overrides:
    # the driver carries storage-d1; vfs_server carries d2-persist
    # (the ONLY difference from the D1 lanes' ELF).
    while IFS='|' read -r name kind elf package run features optional; do
        [[ "$kind" == "init" ]] && continue
        local extra=""
        case "$name" in
            virtio_blk_driver) extra="--features storage-d1" ;;
            vfs_server) extra="--features storage-d1,d2-persist" ;;
        esac
        log "[BUILD] member $name $extra"
        RUSTFLAGS="$AGENT_RUSTFLAGS" cargo build -p "$package" $extra
        local src="$CARGO_TARGET_DIR/debug/$package"
        [[ -f "$src" ]] || src="$CARGO_TARGET_DIR/release/$package"
        cp "$src" "$run_root/stage/$elf"
    done < <(python3 tools/manifest.py members)
    # Build the tar with data members (ELFs verbatim, programs as
    # user-<run>.elf DATA members — the runner staging contract).
    (cd "$run_root/stage" && tar cf initramfs.tar --dereference \
        $(python3 tools/manifest.py members | awk -F'|' '$2!="init"{print $3}'))
    log "[BUILD] initramfs staged: $(cd "$run_root/stage" && tar tf initramfs.tar | wc -l) members"
    stage_esp
}

# ── Marker waits ─────────────────────────────────────────────────────────
wait_marker() {
    local file="$1" marker="$2" deadline=$(( $(date +%s) + $3 ))
    while [[ $(date +%s) -lt $deadline ]]; do
        if grep -aqF "$marker" "$file"; then return 0; fi
        sleep 2
    done
    log "TIMEOUT waiting for: $marker"
    return 1
}

# ── One boot ─────────────────────────────────────────────────────────────
# $1 = boot label, $2 = extra qemu args (e.g. readonly image), $3.. = script
boot_once() {
    local label="$1"; shift
    local ro_args="$1"; shift
    local iter_log="$run_root/logs/d2-boot-$label.log"
    : > "$iter_log"
    local serial_base="$run_root/serial/com1-$label"
    rm -f "${serial_base}.in" "${serial_base}.out"
    mkfifo "${serial_base}.in" "${serial_base}.out"
    # Hold the RX fifo open (QEMU's pipe backend blocks until a writer
    # exists; the held fd keeps the channel alive across injects).
    exec 7<>"${serial_base}.in"
    local vars_file="$run_root/ovmf/VARS-$label.fd"
    cp "$OVMF_VARS_TEMPLATE" "$vars_file"

    cat "${serial_base}.out" >> "$iter_log" &
    local cat_pid=$!

    (
        deadline=$(( $(date +%s) + timeout_s - 60 ))
        wait_marker "$iter_log" "[SHELL] prompt up" $((timeout_s - 120 )) || exit 0
        wait_marker "$iter_log" "[SPAWN] registered as pm" $((timeout_s - 120)) || exit 0
        printf 'run d2demo\n' >&7
        log "[inject][$label] sent: run d2demo"
    ) &
    local inject_pid=$!

    log "[QEMU][$label] boot starting"
    set +e
    timeout --foreground "${timeout_s}s" "$qemu_bin" \
        -accel tcg -cpu max -machine q35 -m 256M -smp 1 \
        -chardev pipe,id=com1,path="$serial_base" \
        -serial chardev:com1 -monitor none -display none -no-reboot -no-shutdown \
        -device intel-iommu,intremap=on,dma-translation=on \
        -drive format=raw,file=fat:rw:"$run_root/esp" \
        -drive file="$run_root/disks/d2.img",if=none,id=testdrv,format=raw,readonly=$ro_args \
        -device virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on \
        -drive if=pflash,format=raw,readonly=on,file="$OVMF_CODE" \
        -drive if=pflash,format=raw,file="$vars_file" \
        >>"$iter_log" 2>&1
    local status=$?
    set -e
    kill "$cat_pid" 2>/dev/null || true
    kill "$inject_pid" 2>/dev/null || true
    wait "$cat_pid" 2>/dev/null || true
    wait "$inject_pid" 2>/dev/null || true
    log "[QEMU][$label] exited status=$status (power cut)"
}

# ── The image ────────────────────────────────────────────────────────────
if [[ "$skip_build" -eq 0 ]]; then
    build_all
fi
python3 tools/build_d2_disk.py "$run_root/disks/d2.img" --size-mib 8 | tee -a "$log_path"

# boot 1: create + verify + commit
boot_once 1 off
for m in "[D2] flush negotiated" "[D2] vfs mount ok fmt=VRD2FS writable=1" \
         "[D2DEMO] readback match bytes=768" "[D2DEMO] rename done" \
         "[D2DEMO] truncate 768->512" "[D2DEMO] unlink done" \
         "[D2DEMO] boot1 PASS" "[D2DEMO] exit"; do
    wait_marker "$run_root/logs/d2-boot-1.log" "$m" 30 || { log "FAIL boot1 missing: $m"; exit 1; }
done
log "[PASS] boot1 complete (created, compared, renamed, truncated, deleted — committed)"

# boot 2: SAME image — persistence of the confirmed state
boot_once 2 off
for m in "[D2DEMO] renamed.bin bytes match=512" "[D2DEMO] state.bin marker intact" \
         "[D2DEMO] tmp.bin still gone" "[D2DEMO] boot2 persist PASS" "[D2DEMO] exit"; do
    wait_marker "$run_root/logs/d2-boot-2.log" "$m" 30 || { log "FAIL boot2 missing: $m"; exit 1; }
done
log "[PASS] boot2 complete — persisted state verified byte for byte"

# boot 3: READ-ONLY image — RO negotiation, RO mount, typed refusal
boot_once 3 on
for m in "[D2] device read-only" "[D2] vfs mount ok fmt=VRD2FS writable=0" \
         "[D2DEMO] renamed.bin bytes match=512" "[D2DEMO] ro-write refusal typed" \
         "[D2DEMO] boot2 persist PASS" "[D2DEMO] exit"; do
    wait_marker "$run_root/logs/d2-boot-3.log" "$m" 30 || { log "FAIL boot3 missing: $m"; exit 1; }
done
log "[PASS] boot3 complete — read-only device protected, writes refused typed"

log "D2-PERSIST ALL BOOTS PASS"
exit 0
