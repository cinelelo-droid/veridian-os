#!/usr/bin/env bash
# Lane 3 (process lifecycle) runtime evidence — build + boot + scripted
# pm session under QEMU/TCG.
#
# Why not tools/check-boot-smoke.sh: its serial transport is QEMU's
# `-chardev pipe`, whose Windows backend opens `\\.\pipe\<path>.in`
# named pipes — the MSYS FIFO path the script passes is not openable by
# native Windows QEMU. This driver uses the socket chardev instead and
# injects the lane's own session (run hello / run bye / run bye 7 /
# run filereader / ps / kill / ps); the image staging is the smoke
# script's (same manifest-driven tar, same ESP layout, same D1 disk).
set -uo pipefail

WT=/c/Users/leo1l/Haze/repos/veridian-wt/n3-proc
BLOCK=/c/Users/leo1l/Haze/repos/veridian-wt/.lck-build
QLOCK=/c/Users/leo1l/Haze/repos/veridian-wt/.lck-qemu
QEMU="/c/Program Files/qemu/qemu-system-x86_64.exe"
OVMF_CODE_WIN="C:/Program Files/qemu/share/edk2-x86_64-code.fd"
OVMF_VARS_WIN="C:/Program Files/qemu/share/edk2-i386-vars.fd"
TOOLBIN=/c/Users/leo1l/.rustup/toolchains/nightly-2026-09-02-x86_64-pc-windows-msvc/lib/rustlib/x86_64-pc-windows-msvc/bin
PORT=45917
stamp=$(date -u +%Y%m%d-%H%M%S)
RUN=$WT/kernel/logs/lane3/run-$stamp
LOG=$RUN/serial.log
mkdir -p "$RUN"
export PATH="$TOOLBIN:/c/Program Files/qemu:$PATH"
export RUSTFLAGS_AGENT=""

cd "$WT" || exit 3
say() { echo "[lane3-boot] $*"; echo "[lane3-boot] $*" >> "$RUN/harness.log"; }

# ── phase 1: build under the shared build mutex ──────────────────────
say "waiting for .lck-build"
while ! mkdir "$BLOCK" 2>/dev/null; do sleep 15; done
trap 'rmdir "$BLOCK" 2>/dev/null' EXIT
say "build lock acquired"

AGENT_RUSTFLAGS="-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"
INIT_RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"
KF="r02b-i1-logical-topology,pci-program,iommu-program-confirm"
IF=$(python3 tools/manifest.py members | awk -F'|' '$1=="init"{print $6}')

build_one() { # pkg flags features
  local pkg="$1" flags="$2" feats="$3"
  local args=(build --release -p "$pkg" --target x86_64-unknown-none)
  [[ -n "$feats" ]] && args+=(--features "$feats")
  if [[ -n "$flags" ]]; then
    RUSTFLAGS="$flags" cargo "${args[@]}" >>"$RUN/build.log" 2>&1
  else
    cargo "${args[@]}" >>"$RUN/build.log" 2>&1
  fi
}

say "building bootloader + kernel + init + manifest members"
cargo build --release -p veridian-bootloader --target x86_64-unknown-uefi >>"$RUN/build.log" 2>&1 || { say "BOOTLOADER BUILD FAILED"; exit 3; }
build_one veridian-kernel "" "$KF" || { say "KERNEL BUILD FAILED"; exit 3; }
build_one init "$INIT_RUSTFLAGS" "$IF" || { say "INIT BUILD FAILED"; exit 3; }
while IFS='|' read -r m_name m_kind m_elf m_pkg m_run m_feats m_opt; do
  [[ "$m_name" =~ ^#.*$ || -z "$m_name" ]] && continue
  [[ "$m_kind" == "init" ]] && continue
  [[ "$m_opt" == "yes" ]] && { say "skip optional $m_name"; continue; }
  say "build $m_name ($m_pkg)"
  build_one "$m_pkg" "$AGENT_RUSTFLAGS" "$m_feats" || { say "MEMBER BUILD FAILED: $m_pkg"; exit 3; }
done < <(python3 tools/manifest.py members)

rmdir "$BLOCK" 2>/dev/null; trap - EXIT
say "build done; build lock released"

# ── phase 2: stage the ESP + initramfs + D1 disk ─────────────────────
ESP=$RUN/esp
DISK=$RUN/d1.img
# Native Windows binaries (QEMU, llvm-objcopy, python) need Windows
# paths; MSYS /c/... is theirs alone.
ESP_WIN=$(cygpath -m "$ESP")
DISK_WIN=$(cygpath -m "$DISK")
RUN_WIN=$(cygpath -m "$RUN")
WT_WIN=$(cygpath -m "$WT")
mkdir -p "$ESP/EFI/BOOT" "$ESP/EFI/veridian" "$RUN/initramfs"
cp target/x86_64-unknown-uefi/release/veridian-bootloader.efi "$ESP/EFI/BOOT/BOOTX64.EFI" || exit 3
llvm-objcopy -O binary "$(cygpath -m "$PWD/target/x86_64-unknown-none/release/veridian-kernel")" "$(cygpath -m "$ESP/EFI/veridian/kernel.bin")" || exit 3
cp target/x86_64-unknown-none/release/init "$ESP/EFI/veridian/init.elf" || exit 3
tar_entries=()
while IFS='|' read -r m_name m_kind m_elf m_pkg m_run m_feats m_opt; do
  [[ "$m_name" =~ ^#.*$ || -z "$m_name" ]] && continue
  [[ "$m_kind" == "init" ]] && continue
  [[ "$m_opt" == "yes" ]] && continue
  elf_base=$(basename "$m_elf")
  cp "target/x86_64-unknown-none/release/$m_pkg" "$RUN/initramfs/$elf_base" || { say "missing member ELF $m_pkg"; exit 3; }
  tar_entries+=("$elf_base")
done < <(python3 tools/manifest.py members)
(cd "$RUN/initramfs" && tar --format=ustar -cf "$ESP/EFI/veridian/initramfs.tar" "${tar_entries[@]}") || exit 3
say "staged ${#tar_entries[@]} initramfs members"
python3 tools/build_d1_disk.py "$DISK_WIN" >>"$RUN/build.log" 2>&1 || { say "d1 disk failed"; exit 3; }

# ── phase 3: boot under the QEMU mutex ───────────────────────────────
say "waiting for .lck-qemu"
while ! mkdir "$QLOCK" 2>/dev/null; do sleep 15; done
trap 'rmdir "$QLOCK" 2>/dev/null' EXIT
say "qemu lock acquired"

iommu_props="intremap=on,caching-mode=on"
if "$QEMU" -device intel-iommu,help 2>&1 | grep -q "dma-translation"; then
  iommu_props="dma-translation=on,$iommu_props"
fi
cp "$OVMF_VARS_WIN" "$RUN/OVMF_VARS.fd"
VARS_WIN=$(cygpath -m "$RUN/OVMF_VARS.fd")

"$QEMU" \
  -accel tcg -cpu max -machine q35 -m 256M -smp 1 -no-reboot -no-shutdown \
  -device "intel-iommu,$iommu_props" \
  -device virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on \
  -drive "if=none,id=testdrv,format=raw,file=$DISK_WIN" \
  -drive "format=raw,file=fat:rw:$ESP_WIN" \
  -display none \
  -chardev "socket,id=com1,host=127.0.0.1,port=$PORT,server=on,wait=on" \
  -serial chardev:com1 \
  -drive "if=pflash,format=raw,unit=0,file=$OVMF_CODE_WIN,readonly=on" \
  -drive "if=pflash,format=raw,unit=1,file=$VARS_WIN" \
  >"$RUN/qemu.out" 2>&1 &
qpid=$!
say "qemu pid=$qpid; driving the session"
python3 "$WT_WIN/scratch/lane3-drive.py" "$PORT" "$(cygpath -m "$LOG")" 420 90
rc=$?
say "driver exit=$rc"
sleep 2
kill -TERM "$qpid" 2>/dev/null
sleep 3
kill -KILL "$qpid" 2>/dev/null
rmdir "$QLOCK" 2>/dev/null; trap - EXIT
say "SESSION RC=$rc log=$LOG"
exit "$rc"
