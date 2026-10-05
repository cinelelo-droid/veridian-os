#!/usr/bin/env bash
# w25-inotify: pack the inotify end-to-end persona as a
# standalone initramfs.cpio -- the stock payload's /init is a
# busybox shell, so the lane ships a tiny static init that runs
# the mount+mkdir+inotify chain itself (see src/w25-inotify-init.c,
# src/w25-inotify-uart.h). One binary only: /init self-drives
# every stage -- inotify evidence is a single fd's event stream,
# no fork/rendezvous rides this leg.
#
# The archive also carries the lane's authored `disk.img`
# member -- the byte-deterministic ext2 volume (mke2fs -O none,
# fixed UUID, nonzero faketime, zeroed seed field) under an MBR
# partition at LBA 128 -- that the VMM stages into the
# virtio_blk model's private backing frames (the w25-mount/
# w25-fileio door). The
# persona mounts it RW on /tmp and mkdirs the watched dir there.
#
# disk.img layout (the w25-fileio convention, verbatim):
#   sector 0      MBR -- 0x55AA, one type-0x83 partition at
#                 LBA 128 spanning the filesystem image
#   sector 1      VERIDIAN-W25IN-IMG provenance tag
#   sectors 2..127  zeroed pre-partition gap -- the w14 slot's
#                 absolute `dd seek=9` scratch write (and every
#                 sibling lane's pattern window) lands here, clear
#                 of the filesystem's metadata
#   sectors 128+  ext2 filesystem (128K)
#
# Usage: tools/linux-guest/pack-w25-inotify-initramfs.sh OUTPUT_CPIO
# The carrier consumes it via target/linux-guest/initramfs.cpio --
# the committed kernel/payloads/linux pair is not modified.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
if [[ $# != 1 ]]; then
    echo "Usage: $0 OUTPUT_CPIO" >&2
    exit 2
fi
output="$1"
work="$root/target/w25-inotify-initramfs"
mkdir -p "$work" "$(dirname "$output")"

# -nostdlib raw-syscall build: the payload window is one radix-12
# store (4096 slots / 16 MiB) shared with bzImage, so glibc static
# personas (~900 KB each) cannot ship -- every persona call is a
# direct x86_64 syscall (see src/w25-proc-uart.h + w25-inotify-uart.h).
CFLAGS="-static -nostdlib -ffreestanding -fno-stack-protector -fno-pie -no-pie -Os -Wall -Wextra"
gcc $CFLAGS -o "$work/init" "$root/tools/linux-guest/src/w25-inotify-init.c"

# The filesystem image: 128K of ext2, byte-deterministic (fixed
# UUID, pinned nonzero faketime, zeroed seed field, no feature
# flags -- an ext2-rev0 volume the guest's ext4 driver mounts on
# `-t ext4`; the kernel has no ext2 driver). Determinism fix
# (corr-w25-inotify): the recorded E2FSPROGS_FAKE_TIME=0 was the
# falsy form -- mke2fs treats 0 as unset and stamps wall-clock
# inode times -- and mke2fs fills the superblock's 16-byte hash
# seed field (sb+0xEC, offset 1260 in this -b 1024 image) with
# fresh randomness on every run. A nonzero faketime plus a dd
# zeroize of that field makes repacks byte-identical. The RW
# mount is the lane's deliverable: the watched dir and its
# children have to live on it.
fs_img="$work/fs.img"
: > "$fs_img"
E2FSPROGS_FAKE_TIME=1 mke2fs -t ext2 -b 1024 -N 16 -O none \
    -L W25IN -U 00000000-0000-0000-0000-0000000000f7 \
    -F "$fs_img" "128K" >/dev/null 2>&1 && \
    dd if=/dev/zero of="$fs_img" bs=1 seek=1260 count=16 \
    conv=notrunc status=none
echo "[w25in-inotify] ext2 fs.img 128K -> $(stat -c %s "$fs_img") bytes"

# newc (070701) cpio, emitted directly -- gen_init_cpio needs a
# built kernel tree this lane does not carry. Entries mirror the
# sibling lanes: /init + /dev nodes + /proc + /tmp (the mount
# point) + the disk.img member.
W25IN_FS_IMG="$fs_img" python3 - "$work" "$output" <<'PYEOF'
import os
import stat
import struct
import sys

work, out_path = sys.argv[1], sys.argv[2]
fs_path = os.environ["W25IN_FS_IMG"]

def ent(ino, mode, nlink, mtime, size, devmaj, devmin,
        rdevmaj, rdevmin, name, data=b""):
    namesz = len(name) + 1
    hdr = ("070701"
           "%08x%08x%08x%08x%08x%08x%08x%08x%08x%08x%08x%08x%08x"
           % (ino, mode, 0, 0, nlink, mtime, size,
              devmaj, devmin, rdevmaj, rdevmin, namesz, 0))
    blob = hdr.encode() + name.encode() + b"\0"
    blob += b"\0" * ((4 - len(blob) % 4) % 4)
    blob += data
    blob += b"\0" * ((4 - len(blob) % 4) % 4)
    return blob

def slurp(p):
    with open(p, "rb") as f:
        return f.read()

init_data = slurp(os.path.join(work, "init"))

# The authored disk image: partition at LBA 128, fs occupying
# the remainder (the w25-fileio layout verbatim -- 128 sectors of
# pre-partition gap keeps the sibling lanes' absolute scratch
# windows outside the filesystem entirely).
with open(fs_path, "rb") as f:
    fs = f.read()
if len(fs) % 512 != 0:
    raise SystemExit("fs image is not sector-aligned (%d)" % len(fs))
PART_LBA = 128
img = bytearray((PART_LBA * 512) + len(fs))
img[510] = 0x55
img[511] = 0xAA
img[512:512 + len(b"VERIDIAN-W25IN-IMG")] = b"VERIDIAN-W25IN-IMG"
img[446] = 0x00
img[447:450] = b"\x00\x02\x00"
img[450] = 0x83
img[451:454] = b"\xff\xff\xff"
struct.pack_into("<I", img, 454, PART_LBA)
struct.pack_into("<I", img, 458, len(fs) // 512)
img[PART_LBA * 512:] = fs

out = b""
out += ent(1, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "dev")
out += ent(7, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "proc")
out += ent(8, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "tmp")
out += ent(2, stat.S_IFREG | 0o755, 1, 0, len(init_data),
           0, 0, 0, 0, "init", init_data)
out += ent(3, stat.S_IFCHR | 0o600, 1, 0, 0, 0, 0, 5, 1, "dev/console")
out += ent(4, stat.S_IFCHR | 0o666, 1, 0, 0, 0, 0, 1, 3, "dev/null")
out += ent(5, stat.S_IFCHR | 0o600, 1, 0, 0, 0, 0, 4, 64, "dev/ttyS0")
# devtmpfs publishes the real virtio nodes; these static fallbacks
# cover a boot where devtmpfs is slow (vda majors 254/253 seen
# across kernels).
out += ent(9, stat.S_IFBLK | 0o600, 1, 0, 0, 0, 0, 254, 0, "dev/vda")
out += ent(10, stat.S_IFBLK | 0o600, 1, 0, 0, 0, 0, 254, 1, "dev/vda1")
# disk.img lands immediately before the trailer so the leg's
# `w22_newc_find` scan picks it up like its sibling lanes' members.
out += ent(11, stat.S_IFREG | 0o644, 1, 0, len(img),
           3, 1, 0, 0, "disk.img", bytes(img))
out += ent(6, 0, 1, 0, 0, 0, 0, 0, 0, "TRAILER!!!")
out += b"\0" * ((512 - len(out) % 512) % 512)

with open(out_path, "wb") as f:
    f.write(out)
print("[w25in-inotify] packed disk.img %d bytes (part @LBA128, "
      "fs %d sectors), wrote %s (%d bytes)"
      % (len(img), len(fs) // 512, out_path, len(out)))
PYEOF

echo "[w25in-inotify] listing (init + tmp + vda1 + disk.img must be present):"
cpio -it < "$output" | grep -E "^(init|tmp|dev/vda1?|disk.img)$" || true
sha256sum "$work/init" "$output"
