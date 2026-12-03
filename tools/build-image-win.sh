#!/usr/bin/env bash
# build-image-win.sh — build the VeridianOS boot image on a Windows/MSYS host.
#
# This is the Windows counterpart of the staging half of
# tools/run-userland-tcg.sh. The Linux runner assumes a POSIX host: FIFO
# COM1 plumbing, /usr/share/OVMF, and `objcopy` on PATH. On this host the
# native Windows qemu-system-x86_64.exe cannot open MSYS paths at all, so
# the image build and the launch are split:
#
#   tools/build-image-win.sh   -> ESP + D1 disk + OVMF pair (this script)
#   tools/qemu-boot-win.py     -> headless launch, serial capture, analysis
#   tools/run-userland-win.sh  -> the one command that drives both
#
# The member roster is READ from manifest/userland.toml via
# tools/manifest.py members (never a script-local list), so this staging
# stays byte-comparable with the Linux runner's.
#
# Outputs (under --out, default target/win-image):
#   esp/EFI/BOOT/BOOTX64.EFI
#   esp/EFI/veridian/kernel.bin
#   esp/EFI/veridian/init.elf
#   esp/EFI/veridian/initramfs.tar
#   ovmf/OVMF_CODE.fd   (edk2-x86_64-code.fd, copied verbatim)
#   ovmf/OVMF_VARS.fd   (edk2-i386-vars.fd, copied verbatim)
#   disks/u7_d1.img     (VRD1FS disk; carries model.gguf with the assistant)
#   image.txt           (sha256 of every staged artifact + build line)
set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

manifest_path="${USERLAND_MANIFEST:-manifest/userland.toml}"
build_mode="release"
kernel_features="r02b-i1-logical-topology,pci-program,iommu-program-confirm"
init_features="blk-conf-profile"
with_assistant=1
out_dir="target/win-image"
skip_build=0

usage() {
    cat <<'USAGE'
Usage: tools/build-image-win.sh [options]

Options:
  --out DIR             Artifact root (default: target/win-image)
  --manifest PATH       Composition manifest (default: manifest/userland.toml)
  --features F          Kernel features (default: r02b-i1-logical-topology,pci-program,iommu-program-confirm)
  --init-features F     init crate features (default: blk-conf-profile)
  --no-assistant        Skip the optional assistant member + model.gguf
  --debug               Debug build (default: release)
  --skip-build          Reuse the compiled artifacts already in target/
USAGE
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --out) out_dir="${2:?}"; shift 2 ;;
        --manifest) manifest_path="${2:?}"; shift 2 ;;
        --features) kernel_features="${2:?}"; shift 2 ;;
        --init-features) init_features="${2:?}"; shift 2 ;;
        --no-assistant) with_assistant=0; shift ;;
        --debug) build_mode="debug"; shift ;;
        --skip-build) skip_build=1; shift ;;
        -h|--help) usage; exit 0 ;;
        *) echo "[ERROR] unknown argument: $1" >&2; exit 1 ;;
    esac
done

log() { printf '%s\n' "$*"; }
die() { printf '[ERROR] %s\n' "$*" >&2; exit 1; }

command -v cargo >/dev/null || die "cargo not found"
[[ -f "$manifest_path" ]] || die "manifest not found: $manifest_path"

release_args=()
[[ "$build_mode" == "release" ]] && release_args+=(--release)
target_dir="target/x86_64-unknown-none/${build_mode}"
uefi_dir="target/x86_64-unknown-uefi/${build_mode}"

# llvm-objcopy ships with llvm-tools-preview inside the pinned toolchain;
# it is not on PATH on this host (the Linux runner relies on PATH).
objcopy="$(command -v llvm-objcopy || command -v objcopy || true)"
if [[ -z "$objcopy" ]]; then
    sysroot="$(rustc --print sysroot)"
    for candidate in \
        "$sysroot/lib/rustlib/x86_64-pc-windows-msvc/bin/llvm-objcopy.exe" \
        "$sysroot/lib/rustlib/x86_64-unknown-linux-gnu/bin/llvm-objcopy"; do
        [[ -x "$candidate" ]] && objcopy="$candidate" && break
    done
fi
[[ -n "$objcopy" ]] || die "llvm-objcopy not found (rustup component add llvm-tools-preview)"

AGENT_RUSTFLAGS="-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"
INIT_RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"
# .cargo/config.toml already pins x86_64-unknown-none rustflags for the
# kernel (linker script, code model); userland crates must NOT inherit
# them, hence the explicit override below.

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

esp_dir="$out_dir/esp"
stage="$out_dir/build-stage"
mkdir -p "$esp_dir/EFI/BOOT" "$esp_dir/EFI/veridian" "$stage" "$out_dir/disks" "$out_dir/ovmf"

log "[BUILD] mode=$build_mode features=$kernel_features init_features=$init_features assistant=$with_assistant"
log "[BUILD] manifest=$manifest_path"

if [[ "$skip_build" -eq 0 ]]; then
    log "[BUILD] bootloader (x86_64-unknown-uefi)"
    cargo build -p veridian-bootloader --target x86_64-unknown-uefi "${release_args[@]}"

    log "[BUILD] kernel (x86_64-unknown-none)"
    cargo build -p veridian-kernel --target x86_64-unknown-none "${release_args[@]}" \
        --features "$kernel_features"

    log "[BUILD] init (x86_64-unknown-none)"
    with_rustflags "$INIT_RUSTFLAGS" \
        cargo build -p init --target x86_64-unknown-none "${release_args[@]}" \
        --features "$init_features"

    tar_entries=()
    while IFS='|' read -r m_name m_kind m_elf m_package m_run m_features m_optional; do
        [[ "$m_kind" == "init" ]] && continue
        if [[ "$m_optional" == "yes" && "$m_name" == "assistant" && "$with_assistant" -eq 0 ]]; then
            log "[BUILD] optional member skipped: $m_name"
            continue
        fi
        feat_args=()
        [[ -n "$m_features" ]] && feat_args+=(--features "$m_features")
        log "[BUILD] member '$m_name' <- package $m_package (kind=$m_kind)"
        with_rustflags "$AGENT_RUSTFLAGS" \
            cargo build -p "$m_package" --target x86_64-unknown-none "${release_args[@]}" "${feat_args[@]}"
        cp "$target_dir/$m_package" "$stage/$m_elf"
        tar_entries+=("$m_elf")
    done < <(python3 tools/manifest.py members)
    [[ "${#tar_entries[@]}" -gt 0 ]] || die "manifest declared no members: $manifest_path"

    # Reproducible ustar: pinned mtime/owner so two builds are byte-equal.
    ( cd "$stage" && tar --format=ustar --sort=name --mtime='@0' --owner=0 --group=0 \
        --numeric-owner -cf initramfs.tar "${tar_entries[@]}" )

    "$objcopy" -O binary "$target_dir/veridian-kernel" "$target_dir/veridian-kernel.bin"

    cp "$uefi_dir/veridian-bootloader.efi" "$esp_dir/EFI/BOOT/BOOTX64.EFI"
    cp "$target_dir/veridian-kernel.bin"   "$esp_dir/EFI/veridian/kernel.bin"
    cp "$target_dir/init"                  "$esp_dir/EFI/veridian/init.elf"
    cp "$stage/initramfs.tar"              "$esp_dir/EFI/veridian/initramfs.tar"
    cp "$stage/initramfs.tar"              "$out_dir/initramfs.tar"
else
    log "[BUILD] --skip-build: reusing $esp_dir"
    tar_entries=()
fi

# ── VRD1FS D1 disk (the virtio-blk provider's backing store) ──────────
disk="$out_dir/disks/u7_d1.img"
if [[ "$with_assistant" -eq 1 && -f assist_engine/fixtures/stories260k.gguf ]]; then
    python3 tools/build_d1_disk.py --model-file assist_engine/fixtures/stories260k.gguf "$disk" >/dev/null
    log "[BUILD] D1 disk: $disk (with model.gguf)"
else
    python3 tools/build_d1_disk.py "$disk" >/dev/null
    log "[BUILD] D1 disk: $disk (no model)"
fi

# ── OVMF: the QEMU-shipped edk2 split pair ───────────────────────────
# The pairing is size-consistent — edk2-x86_64-code.fd (0x37C000) plus
# edk2-i386-vars.fd (0x84000) is exactly the 4 MiB flash window — and
# it is what QEMU 10.2's own firmware descriptor (share/firmware/
# 60-edk2-x86_64.json) declares for pc-q35-*. Verified on this host:
# the pair boots to the UEFI boot manager as two if=pflash drives.
find_qemu_share() {
    local candidates=(
        "/c/Program Files/qemu/share"
        "/c/Program Files (x86)/qemu/share"
        "${QEMU_SHARE:-}"
    )
    local c
    for c in "${candidates[@]}"; do
        [[ -n "$c" && -f "$c/edk2-x86_64-code.fd" ]] && { printf '%s\n' "$c"; return; }
    done
    return 1
}

ovmf_code_src=""
ovmf_vars_src=""
if share="$(find_qemu_share)"; then
    ovmf_code_src="$share/edk2-x86_64-code.fd"
    ovmf_vars_src="$share/edk2-i386-vars.fd"
else
    for c in /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd; do
        [[ -f "$c" ]] && ovmf_code_src="$c" && break
    done
    for c in /usr/share/OVMF/OVMF_VARS_4M.fd /usr/share/OVMF/OVMF_VARS.fd; do
        [[ -f "$c" ]] && ovmf_vars_src="$c" && break
    done
fi
[[ -n "$ovmf_code_src" && -n "$ovmf_vars_src" ]] || die "OVMF firmware not found (QEMU share: edk2-x86_64-code.fd + edk2-i386-vars.fd)"
cp "$ovmf_code_src" "$out_dir/ovmf/OVMF_CODE.fd"
cp "$ovmf_vars_src" "$out_dir/ovmf/OVMF_VARS.fd"
log "[BUILD] OVMF code <- $ovmf_code_src ($(stat -c %s "$ovmf_code_src") bytes)"
log "[BUILD] OVMF vars <- $ovmf_vars_src ($(stat -c %s "$ovmf_vars_src") bytes)"

{
    echo "build_mode=$build_mode"
    echo "manifest=$manifest_path"
    echo "kernel_features=$kernel_features"
    echo "init_features=$init_features"
    echo "assistant=$with_assistant"
    echo "rustc=$(rustc --version)"
    echo "objcopy=$objcopy"
    echo "ovmf_code_src=$ovmf_code_src"
    echo "ovmf_vars_src=$ovmf_vars_src"
    for f in "$esp_dir/EFI/BOOT/BOOTX64.EFI" "$esp_dir/EFI/veridian/kernel.bin" \
             "$esp_dir/EFI/veridian/init.elf" "$esp_dir/EFI/veridian/initramfs.tar" \
             "$out_dir/ovmf/OVMF_CODE.fd" "$out_dir/ovmf/OVMF_VARS.fd" "$disk"; do
        printf 'sha256 %s %s\n' "$(sha256sum "$f" | awk '{print $1}')" "$f"
    done
} > "$out_dir/image.txt"

log "[BUILD] esp staged: $(ls "$esp_dir/EFI/veridian" | tr '\n' ' ')"
log "[BUILD] image manifest: $out_dir/image.txt"
