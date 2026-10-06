#!/usr/bin/env bash
# w25-syncfs: pack the syncfs/sync_file_range persona as a
# standalone initramfs.cpio PLUS the lane's authored disk image
# -- the stock payload's /init is a busybox shell, so the lane
# ships a tiny static init that runs the flush chain itself:
# scratch-fs write -> syncfs(fd) -> byte-exact readback ->
# sync_file_range WRITE + WRITE_AND_WAIT flag legs -> the
# -EBADF/-EINVAL refusal doors -> same-fd syncfs repeat -> the
# block-device leg (mount /dev/vda1 ext4 rw -> needle write ->
# sync_file_range WRITE_AND_WAIT -> syncfs -> O_DIRECT-free
# partition scan readback) -> umount + close teardown -> ledger
# -> aggregate (see src/w25-syncfs-init.c, src/w25-syncfs-uart.h
# over the shared src/w25-proc-uart.h door). One binary only:
# the whole leg runs in pid 1 (no fork, no execve).
#
# disk.img layout (deterministic, authored fresh each pack --
# the w25-fileio shape):
#   sector 0      MBR -- 0x55AA, one type-0x83 partition at
#                 LBA 128 spanning the filesystem image
#   sector 1      VERIDIAN-W25FS-IMG provenance tag
#   sectors 2..127  zeroed pre-partition gap -- sibling lanes'
#                 absolute scratch windows land here, clear of
#                 the filesystem's metadata
#   sectors 128+  ext2 filesystem (mke2fs -O none, fixed UUID +
#                 hash_seed + E2FSPROGS_FAKE_TIME=1 -> byte-
#                 deterministic), populated with /w25fs-b.bin
#                 (4 KiB of 0x5a fill via mke2fs -d) so the
#                 persona's needle write reuses already-
#                 allocated blocks -- the needle can only reach
#                 media through the fs write path
#
# The VMM stages the image bytes out of the cpio into the
# virtio_blk model's private backing frames (ADR W11_VIRTIO_BLK
# decision-3's door) and the leg-side census scans that live
# backing for the needle (bsk=) vs the staged pristine member
# copy (bref=0 -- the needle exists nowhere in the image).
#
# Usage: tools/linux-guest/pack-w25-syncfs-initramfs.sh OUTPUT_CPIO
# The carrier consumes it via target/linux-guest/initramfs.cpio --
# the committed kernel/payloads/linux pair is not modified.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
if [[ $# != 1 ]]; then
    echo "Usage: $0 OUTPUT_CPIO" >&2
    exit 2
fi
output="$1"
work="$root/target/w25-syncfs-initramfs"
mkdir -p "$work" "$(dirname "$output")"

# -nostdlib raw-syscall build: the payload window is one radix-12
# store (4096 slots / 16 MiB) shared with bzImage, so glibc static
# personas (~900 KB each) cannot ship -- every persona call is a
# direct x86_64 syscall (see src/w25-proc-uart.h +
# src/w25-syncfs-uart.h).
CFLAGS="-static -nostdlib -ffreestanding -fno-stack-protector -fno-pie -no-pie -Os -Wall -Wextra"
gcc $CFLAGS -o "$work/init" "$root/tools/linux-guest/src/w25-syncfs-init.c"

# The filesystem image: ext2-rev0, byte-deterministic (fixed
# UUID + zeroed faketime + no feature flags; the guest's ext4
# driver mounts the ext2 layout). 1 MiB leaves the packed
# archive ~40 window pages on top of the kernel's 3540 -- well
# inside the 4096-slot radix-12 window even before the persona
# binary. -d populates /w25fs-b.bin with the 0x5a fill the
# persona overwrites with the needle.
popdir="$work/populate"
mkdir -p "$popdir"
python3 -c "
import sys
open('$popdir/w25fs-b.bin', 'wb').write(b'\x5a' * 4096)
"
# Epoch timestamps on the populated file + a fixed hash_seed +
# E2FSPROGS_FAKE_TIME=1 keep the fs image byte-deterministic.
# HONEST NOTE: the sibling lanes' `=0` recipe reads as epoch-0
# but e2fsprogs treats a falsy value as "disabled" -- superblock
# and inode times land as wall-clock NOW. `=1` is the smallest
# epoch that actually engages the override (verified on this
# box's e2fsprogs 1.46.5: identical images across runs).
touch -d "@0" "$popdir/w25fs-b.bin"
fs_kb=1024
fs_img="$work/fs.img"
: > "$fs_img"
E2FSPROGS_FAKE_TIME=1 mke2fs -t ext2 -b 1024 -N 16 -O none \
    -d "$popdir" \
    -L W25FS -U 00000000-0000-0000-0000-0000000000f6 \
    -E hash_seed=00000000-0000-0000-0000-0000000000f6 \
    -F "$fs_img" "${fs_kb}K" >/dev/null 2>&1
# mke2fs -d copies the source inode's ctime/uid/gid verbatim --
# ctime is always NOW, so strip it post-build for byte-
# determinism (atime/mtime already ride faketime).
printf 'sif /w25fs-b.bin ctime 0\nsif /w25fs-b.bin uid 0\nsif /w25fs-b.bin gid 0\n' \
    | debugfs -w "$fs_img" >/dev/null 2>&1
echo "[w25fs] ext2 fs.img ${fs_kb}K -> $(stat -c %s "$fs_img") bytes (populated /w25fs-b.bin)"

# newc (070701) cpio, emitted directly -- gen_init_cpio needs a
# built kernel tree this lane does not carry. Entries mirror the
# stock payload + the sibling standalone packs: /init + the
# console/null/ttyS0/zero nodes + the dev/proc/sys/mnt dirs the
# hush mounts and the mount target need + the disk.img member
# the VMM's w22_newc_find scan picks up like its sibling lanes'.
FS_IMG="$fs_img" python3 - "$work" "$output" <<'PYEOF'
import os
import stat
import struct
import sys

work, out_path = sys.argv[1], sys.argv[2]
fs_path = os.environ["FS_IMG"]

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
fs = slurp(fs_path)
if len(fs) % 512 != 0:
    raise SystemExit("fs image is not sector-aligned (%d)" % len(fs))

# The authored disk image: partition at LBA 128, fs occupying the
# remainder. 128 sectors of pre-partition gap keeps sibling
# lanes' absolute scratch windows outside the filesystem
# entirely (the w25-fileio convention).
PART_LBA = 128
img = bytearray((PART_LBA * 512) + len(fs))
img[510] = 0x55
img[511] = 0xAA
img[512:512 + len(b"VERIDIAN-W25FS-IMG")] = b"VERIDIAN-W25FS-IMG"
# MBR partition 1: not bootable, type 0x83 (Linux), CHS fields
# are the conventional 1023-cylinder dummies for an LBA entry.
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
out += ent(9, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "sys")
out += ent(10, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "mnt")
out += ent(2, stat.S_IFREG | 0o755, 1, 0, len(init_data),
           0, 0, 0, 0, "init", init_data)
out += ent(3, stat.S_IFCHR | 0o600, 1, 0, 0, 0, 0, 5, 1, "dev/console")
out += ent(4, stat.S_IFCHR | 0o666, 1, 0, 0, 0, 0, 1, 3, "dev/null")
out += ent(5, stat.S_IFCHR | 0o600, 1, 0, 0, 0, 0, 4, 64, "dev/ttyS0")
out += ent(8, stat.S_IFCHR | 0o666, 1, 0, 0, 0, 0, 1, 5, "dev/zero")
out += ent(11, stat.S_IFREG | 0o644, 1, 0, len(img),
           0, 0, 0, 0, "disk.img", bytes(img))
out += ent(6, 0, 1, 0, 0, 0, 0, 0, 0, "TRAILER!!!")
out += b"\0" * ((512 - len(out) % 512) % 512)

with open(out_path, "wb") as f:
    f.write(out)
print("[w25fs] wrote %s (%d bytes); disk.img %d bytes (part @LBA128, fs %d sectors)"
      % (out_path, len(out), len(img), len(fs) // 512))
PYEOF

echo "[w25fs] listing (init + dev/proc/sys/mnt + disk.img must be present):"
cpio -it < "$output" | grep -E "^(init|dev|proc|sys|mnt|dev/console|dev/null|dev/ttyS0|dev/zero|disk.img)$" || true
sha256sum "$work/init" "$fs_img" "$output"
