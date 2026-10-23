#!/usr/bin/env bash
# run-phase4-virtio.sh — Phase 4 VirtIO + IOMMU boot runner (QEMU/KVM, WSL-friendly).
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

build_mode="debug"
memory_mib=256
smp=1
timeout_s=90
repeat_n=1
kernel_features="pci-program,iommu-program"
iommu_kind="intel"
virtio_blk=1
log_path=""
esp_dir=""
run_root="${RUN_ROOT:-}"
skip_build=0
with_virtio_driver=0
storage_d1=0
net_daemon=0
accel="kvm"

usage() {
    cat <<'USAGE'
Usage:
  tools/run-phase4-virtio.sh [options]

Options:
  --features FEATURES   Kernel features (default: pci-program,iommu-program)
  --iommu intel|amd|none  IOMMU device to attach (default: intel)
  --virtio-blk 0|1      Attach virtio-blk-pci device (default: 1)
  --smp N               QEMU -smp N (default: 1)
  --repeat N            Number of boot iterations (default: 1)
  --timeout SECONDS     External timeout per iteration (default: 90)
  --memory MiB          QEMU RAM (default: 256)
  --log PATH            Serial log base path (required unless --run-root)
  --esp DIR             Temporary ESP directory (required unless --run-root)
  --run-root DIR        Artifact root; defaults log/esp/ovmf under it
  --skip-build          Reuse already-built ESP contents
  --release             Release build
  --with-virtio-driver  Build crates/virtio-blk-driver, stage virtio_blk_driver.elf
                        into the initramfs and pre-fill LBA0 of the test disk with
                        the G3 data-verification pattern (PHASE4-G3-CANON runs)
  --storage-d1         Build the D1 driver profile and deterministic D1 disk image
  --netd               Stage veridian_netd.elf INSTEAD of virtio_net_claimer.elf
                       (lane-08 round-6: the persistent ring-3 `net` daemon;
                       both would race the same VIRTIO_DEVICES handle)
  --accel kvm|tcg      QEMU accelerator (default: kvm)
USAGE
}

log() { printf '%s\n' "$*"; }
die() { printf '[ERROR] %s\n' "$*" >&2; exit 1; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        --features) kernel_features="$2"; shift 2 ;;
        --iommu) iommu_kind="${2:?}"; shift 2 ;;
        --virtio-blk) virtio_blk="${2:?}"; shift 2 ;;
        --smp) smp="${2:?}"; shift 2 ;;
        --repeat) repeat_n="${2:?}"; shift 2 ;;
        --timeout) timeout_s="${2:?}"; shift 2 ;;
        --memory) memory_mib="${2:?}"; shift 2 ;;
        --log) log_path="${2:?}"; shift 2 ;;
        --esp) esp_dir="${2:?}"; shift 2 ;;
        --run-root) run_root="${2:?}"; shift 2 ;;
        --skip-build) skip_build=1; shift ;;
        --with-virtio-driver) with_virtio_driver=1; shift ;;
        --storage-d1) storage_d1=1; with_virtio_driver=1; shift ;;
        --netd) net_daemon=1; storage_d1=1; with_virtio_driver=1; shift ;;
        --accel) accel="${2:?}"; shift 2 ;;
        --release) build_mode="release"; shift ;;
        -h|--help) usage; exit 0 ;;
        *) die "unknown argument: $1" ;;
    esac
done

[[ "$repeat_n" =~ ^[0-9]+$ ]] && [[ "$repeat_n" -ge 1 ]] || die "--repeat must be a positive integer"
case "$iommu_kind" in intel|amd|none) ;; *) die "--iommu must be intel|amd|none" ;; esac
case "$accel" in kvm|tcg) ;; *) die "--accel must be kvm|tcg" ;; esac
if [[ "$storage_d1" -eq 1 && ",${kernel_features}," != *,storage-d1,* ]]; then
    kernel_features="${kernel_features},storage-d1"
fi

export PATH="$PATH:$HOME/.cargo/bin"
command -v cargo >/dev/null || die "cargo not found"
command -v rustc >/dev/null || die "rustc not found"
command -v qemu-system-x86_64 >/dev/null || die "qemu-system-x86_64 not found"
command -v timeout >/dev/null || die "timeout not found"
command -v tar >/dev/null || die "tar not found"
command -v python3 >/dev/null || die "python3 not found"
command -v uname >/dev/null || die "uname not found"
command -v lscpu >/dev/null || die "lscpu not found"
command -v uptime >/dev/null || die "uptime not found"

if [[ "$accel" == "kvm" ]]; then
    [[ -e /dev/kvm ]] || die "HostKvmUnavailable: /dev/kvm not found"
    test -r /dev/kvm -a -w /dev/kvm || die "HostKvmUnavailable: /dev/kvm not accessible"
fi

if [[ -n "$run_root" ]]; then
    mkdir -p "$run_root"/{logs,esp,ovmf,disks}
    [[ -n "$esp_dir" ]] || esp_dir="$run_root/esp"
    [[ -n "$log_path" ]] || log_path="$run_root/logs/phase4-${iommu_kind}-virtio${virtio_blk}-smp${smp}.log"
    : "${CARGO_TARGET_DIR:=$run_root/target}"
    export CARGO_TARGET_DIR
fi

[[ -n "$log_path" ]] || die "--log or --run-root required"
[[ -n "$esp_dir" ]] || die "--esp or --run-root required"
mkdir -p "$(dirname "$log_path")" "$esp_dir"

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

build_disk() {
    local features="$1"
    local cargo_target="${CARGO_TARGET_DIR:-$project_root/target}"
    local release_args=()
    [[ "$build_mode" == "release" ]] && release_args=(--release)

    log "[BUILD] CARGO_TARGET_DIR=$cargo_target"
    log "[BUILD] mode=$build_mode features=$features"

    cargo build -p veridian-bootloader --target x86_64-unknown-uefi "${release_args[@]}"

    local kernel_args=(build -p veridian-kernel --target x86_64-unknown-none)
    kernel_args+=("${release_args[@]}")
    if [[ -n "$features" ]]; then
        kernel_args+=(--features "$features")
    fi
    cargo "${kernel_args[@]}"

    with_rustflags "-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build -p init --target x86_64-unknown-none "${release_args[@]}"

    with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build -p registry --target x86_64-unknown-none "${release_args[@]}"

    with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build --bin llm_agent --manifest-path llm_agent/Cargo.toml --target x86_64-unknown-none "${release_args[@]}"

    with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
        cargo build --bin vision_agent --manifest-path vision_agent/Cargo.toml --target x86_64-unknown-none "${release_args[@]}"

    if [[ "$with_virtio_driver" -eq 1 ]]; then
        # Built in release mode regardless of the kernel build mode: the
        # driver is loaded by init's loader, which retypes one 4 KiB frame
        # per ELF page from init's bootstrap Untyped pool. The dev-profile
        # ELF (~1.1 MB text across driver + libveridian + veridian-shared)
        # exceeds the pool headroom left by the initramfs agents; the
        # release build fits with room to spare.
        local driver_features=()
        [[ "$storage_d1" -eq 1 ]] && driver_features=(--features storage-d1)
        with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
            cargo build --bin virtio-blk-driver --manifest-path crates/virtio-blk-driver/Cargo.toml --target x86_64-unknown-none --release "${driver_features[@]}"
    fi

    # ADR-0009 (PLAN-PHASE10 10.6): the separate VFS server agent ships in
    # storage-profile initramfs images only.
    if [[ "$storage_d1" -eq 1 ]]; then
        with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
            cargo build -p vfs_server --target x86_64-unknown-none --release
        if [[ "$net_daemon" -eq 1 ]]; then
            # Lane-08 round-6: veridian-netd — the persistent ring-3
            # network daemon (`net` service; ARP/ICMP/UDP/DNS). Staged
            # INSTEAD of the one-shot claimer: both would race the same
            # VIRTIO_DEVICES handle.
            with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
                cargo build -p veridian-netd --target x86_64-unknown-none --release
        else
            # Lane-08 round-5: the virtio-net claimer (the netd seam) ships in
            # the same storage-profile initramfs — net gate rows carry
            # storage-d1 anyway (blk stays attached); on storage-only boots
            # the loader's bind scan finds nothing and init logs a SKIP.
            with_rustflags "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker" \
                cargo build --bin virtio-net-claimer --manifest-path crates/virtio-net-claimer/Cargo.toml --target x86_64-unknown-none --release
        fi
    fi

    python3 tools/generate_dummy.py

    local target_dir="$cargo_target/x86_64-unknown-none/${build_mode}"
    local uefi_dir="$cargo_target/x86_64-unknown-uefi/${build_mode}"
    local stage="${run_root:-target-phase4}/build-stage"
    mkdir -p "$stage"

    cp "${target_dir}/llm_agent" "$stage/llm_agent.elf"
    cp "${target_dir}/registry" "$stage/registry.elf"
    cp "${target_dir}/vision_agent" "$stage/vision_agent.elf"
    tar_entries=(registry.elf llm_agent.elf vision_agent.elf dummy.safetensors)
    if [[ "$with_virtio_driver" -eq 1 ]]; then
        # The driver is always built in release mode (see build step above).
        cp "$cargo_target/x86_64-unknown-none/release/virtio-blk-driver" "$stage/virtio_blk_driver.elf"
        tar_entries+=(virtio_blk_driver.elf)
    fi
    if [[ "$storage_d1" -eq 1 ]]; then
        cp "$cargo_target/x86_64-unknown-none/release/vfs_server" "$stage/vfs_server.elf"
        tar_entries+=(vfs_server.elf)
        if [[ "$net_daemon" -eq 1 ]]; then
            cp "$cargo_target/x86_64-unknown-none/release/veridian-netd" "$stage/veridian_netd.elf"
            tar_entries+=(veridian_netd.elf)
        else
            cp "$cargo_target/x86_64-unknown-none/release/virtio-net-claimer" "$stage/virtio_net_claimer.elf"
            tar_entries+=(virtio_net_claimer.elf)
        fi
    fi
    if [[ -f target/dummy.safetensors ]]; then
        cp target/dummy.safetensors "$stage/dummy.safetensors"
    elif [[ -f "$cargo_target/dummy.safetensors" ]]; then
        cp "$cargo_target/dummy.safetensors" "$stage/dummy.safetensors"
    fi
    (cd "$stage" && tar --format=ustar -cf initramfs.tar "${tar_entries[@]}")

    local kernel_elf="${target_dir}/veridian-kernel"
    local kernel_bin="${target_dir}/veridian-kernel.bin"
    local sysroot objcopy
    sysroot="$(rustc --print sysroot)"
    objcopy="$(find "$sysroot/lib/rustlib" -type f -name 'llvm-objcopy*' | head -n 1)"
    [[ -n "$objcopy" ]] || die "llvm-objcopy not found"
    "$objcopy" -O binary "$kernel_elf" "$kernel_bin"

    mkdir -p "$esp_dir/EFI/BOOT" "$esp_dir/EFI/veridian"
    cp "${uefi_dir}/veridian-bootloader.efi" "$esp_dir/EFI/BOOT/BOOTX64.EFI"
    cp "$kernel_bin" "$esp_dir/EFI/veridian/kernel.bin"
    cp "${target_dir}/init" "$esp_dir/EFI/veridian/init.elf"
    cp "$stage/initramfs.tar" "$esp_dir/EFI/veridian/initramfs.tar"
}

find_ovmf_args() {
    local ovmf_vars_runtime=""
    if [[ -n "$run_root" ]]; then
        ovmf_vars_runtime="$run_root/ovmf/OVMF_VARS-phase4.fd"
        mkdir -p "$run_root/ovmf"
    else
        ovmf_vars_runtime="$(mktemp /tmp/OVMF_VARS-phase4.XXXXXX.fd)"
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
    die "OVMF firmware not found"
}

if [[ "$skip_build" -eq 0 ]]; then
    build_disk "$kernel_features"
fi

ovmf_args=()
find_ovmf_args

# Create dummy block backend if virtio_blk enabled
blk_img_args=()
if [[ "$virtio_blk" -eq 1 ]]; then
    blk_disk="${run_root:-target-phase4}/disks/test_blk.img"
    mkdir -p "$(dirname "$blk_disk")"
    if [[ "$storage_d1" -eq 1 ]]; then
        python3 tools/build_d1_disk.py "$blk_disk"
    else
        if [[ ! -f "$blk_disk" ]]; then
            dd if=/dev/zero of="$blk_disk" bs=1M count=1 status=none
        fi
        if [[ "$with_virtio_driver" -eq 1 ]]; then
            # Deterministic data pattern for the verified round-trip (shared::g3_contract).
            printf 'VERIDIAN-G3-DMA:' | dd of="$blk_disk" bs=1 seek=0 conv=notrunc status=none
        fi
    fi
    # QEMU keeps virtio's dma_as on address_space_memory unless the device
    # property is explicitly enabled. Negotiating VIRTIO_F_IOMMU_PLATFORM
    # alone is insufficient for VT-d translation/fault evidence.
    virtio_iommu_prop=""
    if [[ "$iommu_kind" != "none" ]]; then
        virtio_iommu_prop=",iommu_platform=on"
    fi
    blk_img_args=(-drive "file=$blk_disk,if=none,id=testdrv,format=raw" -device "virtio-blk-pci,drive=testdrv,disable-legacy=on${virtio_iommu_prop}")
fi

if [[ "$accel" == "kvm" ]]; then
    cpu_arg="host,migratable=off"
else
    cpu_arg="max"
fi
qemu_args=(
    -accel "$accel"
    -cpu "$cpu_arg"
    -machine q35
    -m "${memory_mib}M"
    -smp "$smp"
    -serial stdio
    -no-reboot
    -no-shutdown
    -drive "format=raw,file=fat:rw:$esp_dir"
)
if [[ -n "${QEMU_TRACE_FLAGS:-}" ]]; then
    qemu_args+=(${QEMU_TRACE_FLAGS})
fi
case "$iommu_kind" in
    intel) qemu_args+=(-device intel-iommu,dma-translation=on) ;;
    amd)   qemu_args+=(-device amd-iommu) ;;
    none)  ;;
esac
qemu_args+=("${blk_img_args[@]}")
qemu_args+=("${ovmf_args[@]}")
qemu_args+=(-display none)

full_cmd="qemu-system-x86_64 ${qemu_args[*]}"
log "[QEMU] Command: $full_cmd"
log "[QEMU] log=$log_path timeout=${timeout_s}s features=$kernel_features iommu=$iommu_kind smp=$smp"

cmd_side="${log_path%.log}.cmd.txt"
cpu_model="$(lscpu 2>/dev/null | sed -n 's/^Model name:[[:space:]]*//p' | head -n 1)"
load_avg="$(uptime 2>/dev/null)"
{
    echo "timestamp_start=$(date -Iseconds)"
    echo "features=$kernel_features"
    echo "iommu=$iommu_kind"
    echo "virtio_blk=$virtio_blk"
    echo "smp=$smp"
    echo "timeout_s=$timeout_s"
    echo "repeat=$repeat_n"
    echo "storage_d1=$storage_d1"
    echo "disk_sha256=$(if [[ -n "${blk_disk:-}" ]]; then sha256sum "$blk_disk" | awk '{print $1}'; else echo none; fi)"
    echo "backend=WSL2-${accel^^}"
    echo "host=$(uname -a)"
    echo "cpu_model=$cpu_model"
    echo "load_avg=$load_avg"
    echo "command=$full_cmd"
} > "$cmd_side"

overall_status=0
for ((i = 1; i <= repeat_n; i++)); do
    if [[ "$repeat_n" -eq 1 ]]; then
        iter_log="$log_path"
    else
        iter_log="${log_path%.log}.r${i}.log"
    fi
    log "[QEMU] iteration $i/$repeat_n log=$iter_log"

    set +e
    timeout --foreground "${timeout_s}s" qemu-system-x86_64 "${qemu_args[@]}" >"$iter_log" 2>&1
    status=$?
    set -e

    {
        echo "iter${i}_exit_status=$status"
        if [[ "$status" -eq 124 ]]; then
            echo "iter${i}_timeout_status=timed_out"
        else
            echo "iter${i}_timeout_status=not_timed_out"
        fi
        echo "iter${i}_log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    } >> "$cmd_side"

    log "[QEMU] iteration $i exit=$status log_sha256=$(sha256sum "$iter_log" | awk '{print $1}')"
    if [[ "$status" -ne 0 && "$overall_status" -eq 0 ]]; then
        overall_status="$status"
    fi
done

{
    echo "timestamp_end=$(date -Iseconds)"
    echo "exit_status=$overall_status"
    if [[ "$overall_status" -eq 124 ]]; then
        echo "timeout_status=timed_out"
    else
        echo "timeout_status=not_timed_out"
    fi
} >> "$cmd_side"

log "[QEMU] overall exit=$overall_status"
exit "$overall_status"
