#!/usr/bin/env bash
# w25-mount-fs: pack the mount persona as a standalone
# initramfs.cpio -- the stock payload's /init is a busybox
# shell, so the lane ships a tiny static init that runs the
# partition-scan -> mount("/dev/vda1","/mnt","ext4",MS_RDONLY)
# -> open/read/fstat -> getdents64 -> nested-read ->
# byte-exact compare -> umount2 -> ENOENT-negative chain (see
# src/w25-mount-init.c). The VMM stages the image bytes out of
# the cpio into the virtio_blk model's private backing frames
# (ADR W11_VIRTIO_BLK decision-3's door), so the guest's mount
# parses a real filesystem off the real datapath.
#
# disk.img is generated deterministically: 1 MiB (2048
# sectors) carrying the lane's provenance tag in sector 1 and
# a REAL filesystem in a reserved partition: an MBR with one
# type-0x83 entry at LBA 128..2047, and inside it a hand-built
# ext2-layout filesystem (960 x 1KiB blocks, rev 1, FILETYPE)
# the guest mounts via `mount -t ext4` -- the 7.1.13 guest
# build carries CONFIG_EXT4_FS=y and no ext2/romfs driver, and
# the ext4 driver reads the ext2 on-disk layout natively.
# Contents: /hello.txt (4096B) and /w25dir/inner.bin (2048B),
# both carrying the lane's 8-byte tag + position-byte fill the
# persona re-derives for the byte-exact verdict.
#
# Usage: tools/linux-guest/pack-w25-mount-initramfs.sh OUTPUT_CPIO
# The carrier consumes it via target/linux-guest/initramfs.cpio --
# the committed kernel/payloads/linux pair is not modified.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
if [[ $# != 1 ]]; then
    echo "Usage: $0 OUTPUT_CPIO" >&2
    exit 2
fi
output="$1"
work="$root/target/w25-mount-initramfs"
mkdir -p "$work" "$(dirname "$output")"

# -nostdlib raw-syscall build: the payload window is one radix-12
# store (4096 slots / 16 MiB) shared with bzImage, so glibc static
# personas (~900 KB each) cannot ship -- every persona call is a
# direct x86_64 syscall (see src/w25-proc-uart.h).
CFLAGS="-static -nostdlib -ffreestanding -fno-stack-protector -fno-pie -no-pie -Os -Wall -Wextra"
gcc $CFLAGS -o "$work/init" "$root/tools/linux-guest/src/w25-mount-init.c"

# newc (070701) cpio, emitted directly -- gen_init_cpio needs a
# built kernel tree this lane does not carry. Entries mirror the
# blk persona: /init + the console/null/ttyS0/vda/vda1 nodes,
# the /mnt mount point, plus the authored /disk.img the VMM
# scans for and the guest partitions out of.
python3 - "$work" "$output" <<'PYEOF'
import os
import stat
import struct
import sys

work_dir, out_path = sys.argv[1], sys.argv[2]
init_path = os.path.join(work_dir, "init")
img_path = os.path.join(work_dir, "disk.img")

# ---- the authored disk image ---------------------------------
# 1 MiB = 2048 sectors. Sector 0: MBR (0x55AA + one type-0x83
# partition at LBA 128, 1920 sectors). Sector 1: lane tag.
# Sectors 128..2047: the ext2-layout filesystem.
img = bytearray(1024 * 1024)

# The pack-time file payload: 8-byte tag, then position bytes
# (the persona re-derives this same fill for the byte-exact
# verdict).
def file_bytes(tag, n):
    b = bytearray(tag)
    assert len(b) == 8
    b += bytes((0x40 + (i & 0x3f)) for i in range(8, n))
    return bytes(b)

HELLO = file_bytes(b"W25MFH01", 4096)   # /hello.txt
INNER = file_bytes(b"W25MFI01", 2048)   # /w25dir/inner.bin

# ---- ext2 filesystem: 960 x 1KiB blocks ----------------------
BLK = 1024
NBLOCKS = 960
NINODES = 64
ITABLE = 8                     # inode-table blocks (64 x 128B)
B_BMAP, B_IMAP, B_ITAB = 3, 4, 5
B_ROOT, B_LF, B_W25D = 13, 14, 19
B_HELLO, B_INNER = 15, 20      # hello 15..18, inner 20..21
USED_BLOCKS = 22               # boot reserve (block 0) + blocks 1..21
FREE_BLOCKS = NBLOCKS - USED_BLOCKS
FREE_INODES = NINODES - 14     # 1..14 allocated (1..10 reserved)
fs = bytearray(NBLOCKS * BLK)

def p32(off, v):  fs[off:off+4] = struct.pack("<I", v)
def p16(off, v):  fs[off:off+2] = struct.pack("<H", v)

# Superblock (block 1 = fs offset 1024); the leg's `sbm=` check
# reads the 0xEF53 magic at fs+1024+56 off the live backing.
sb = BLK
for off, v in [
    (0x00, NINODES), (0x04, NBLOCKS), (0x08, 0),
    (0x0C, FREE_BLOCKS), (0x10, FREE_INODES), (0x14, 1),
    (0x18, 0), (0x1C, 0), (0x20, 8192), (0x24, 8192),
    (0x28, NINODES), (0x2C, 0x66000000), (0x30, 0x66000000),
    (0x40, 0x66000000), (0x44, 0), (0x48, 0), (0x4C, 1),
    (0x54, 11), (0x5C, 0), (0x60, 0x2), (0x64, 0),
]:
    p32(sb + off, v)
p16(sb + 0x34, 0)              # s_mnt_count
p16(sb + 0x36, 0xFFFF)         # s_max_mnt_count
p16(sb + 0x38, 0xEF53)         # s_magic
p16(sb + 0x3A, 1)              # s_state (clean)
p16(sb + 0x3C, 1)              # s_errors
p16(sb + 0x3E, 0)              # s_minor_rev_level
p16(sb + 0x50, 0)              # s_def_resuid
p16(sb + 0x52, 0)              # s_def_resgid
p16(sb + 0x58, 128)            # s_inode_size
p16(sb + 0x5A, 0)              # s_block_group_nr
fs[sb + 0x68:sb + 0x78] = bytes(range(16))          # uuid
fs[sb + 0x78:sb + 0x88] = b"veridian-w25mf\0\0"     # volume name

# Group descriptor (block 2): one group covers all 960 blocks.
gd = 2 * BLK
p32(gd + 0, B_BMAP); p32(gd + 4, B_IMAP); p32(gd + 8, B_ITAB)
p16(gd + 12, FREE_BLOCKS); p16(gd + 14, FREE_INODES)
p16(gd + 16, 3)                # bg_used_dirs_count

# Block bitmap (block 3): bit i <-> block i+1 for a
# first_data_block=1 image -- block 0 is the boot reserve and
# lives outside the bitmap entirely. Mark bits 0..20 for the
# allocated set blocks 1..21.  Re-aim (corr-w25-mount-fs):
# F-W25MF-REV-4 -- the bitmap frontier stops at block 21 and
# the tail padding bits past the fs size must read as used,
# or e2fsck reports block-bitmap nits.
for i in range(USED_BLOCKS - 1):
    fs[B_BMAP * BLK + i // 8] |= 1 << (i % 8)
# Bitmap tail padding: bits for blocks at/past the fs frontier
# (bit NBLOCKS-1 <-> block NBLOCKS, which does not exist) read
# as used -- e2fsck wants every out-of-range bit set.
for i in range(NBLOCKS - 1, BLK * 8):
    fs[B_BMAP * BLK + i // 8] |= 1 << (i % 8)
# Inode bitmap (block 4): inodes 1..14 allocated (1..10 are the
# fs's reserved set, 11..14 ours); bit i <-> inode i+1.
for i in range(14):
    fs[B_IMAP * BLK + i // 8] |= 1 << (i % 8)
# Inode bitmap tail padding: bits NINODES..8191 are reserve
# space and must also read allocated for e2fsck-clean output.
for i in range(NINODES, BLK * 8):
    fs[B_IMAP * BLK + i // 8] |= 1 << (i % 8)

# Inodes (128B, table at block 5). i_blocks is in 512B units.
def inode(ino, mode, size, links, blocks, ptrs):
    off = B_ITAB * BLK + (ino - 1) * 128
    p16(off + 0, mode); p16(off + 2, 0); p32(off + 4, size)
    for i, t in enumerate([0x66000000] * 4):   # a/c/m/dtime
        p32(off + 8 + 4 * i, t if i < 3 else 0)
    p16(off + 24, 0); p16(off + 26, links)
    p32(off + 28, blocks); p32(off + 32, 0); p32(off + 36, 0)
    for i, bp in enumerate(ptrs):
        p32(off + 40 + 4 * i, bp)

def dirent(blk, off, ino, reclen, name, ftype):
    base = blk * BLK + off
    p32(base, ino); p16(base + 4, reclen)
    fs[base + 6] = len(name); fs[base + 7] = ftype
    fs[base + 8:base + 8 + len(name)] = name.encode()

# ino 2: root dir -- . .. lost+found hello.txt w25dir
inode(2, 0o040755, BLK, 4, 2, [B_ROOT])
o = 0
dirent(B_ROOT, o, 2, 12, ".", 2); o += 12
dirent(B_ROOT, o, 2, 12, "..", 2); o += 12
dirent(B_ROOT, o, 11, 20, "lost+found", 2); o += 20
dirent(B_ROOT, o, 12, 20, "hello.txt", 1); o += 20
dirent(B_ROOT, o, 13, BLK - o, "w25dir", 2)
# ino 11: lost+found -- the mkfs-conventional empty dir
inode(11, 0o040700, BLK, 2, 2, [B_LF])
dirent(B_LF, 0, 11, 12, ".", 2)
dirent(B_LF, 12, 2, BLK - 12, "..", 2)
# ino 12: hello.txt -- 4 direct blocks of the pack pattern
inode(12, 0o100644, len(HELLO), 1, 8,
      [B_HELLO, B_HELLO + 1, B_HELLO + 2, B_HELLO + 3])
for i in range(4):
    fs[(B_HELLO + i) * BLK:(B_HELLO + i + 1) * BLK] = \
        HELLO[i * BLK:(i + 1) * BLK]
# ino 13: w25dir -- . .. inner.bin
inode(13, 0o040755, BLK, 2, 2, [B_W25D])
dirent(B_W25D, 0, 13, 12, ".", 2)
dirent(B_W25D, 12, 2, 12, "..", 2)
dirent(B_W25D, 24, 14, BLK - 24, "inner.bin", 1)
# ino 14: inner.bin -- 2 direct blocks
inode(14, 0o100644, len(INNER), 1, 4, [B_INNER, B_INNER + 1])
fs[B_INNER * BLK:(B_INNER + 2) * BLK] = INNER

# The partition lands at LBA 128; everything below stays zero
# (sibling scratch windows 16..24 and 64..72 live there).
img[128 * 512:128 * 512 + len(fs)] = fs

# Sector 0 MBR: 0x55AA + partition 1 (type 0x83 Linux, LBA 128,
# 1920 sectors -- CHS values are decorative; Linux reads LBA).
img[510] = 0x55; img[511] = 0xAA
img[446 + 0] = 0x00            # not bootable
img[446 + 1:446 + 4] = bytes([0x02, 0x03, 0x00])
img[446 + 4] = 0x83            # type: Linux
img[446 + 5:446 + 8] = bytes([0xFE, 0xFF, 0xFF])
img[446 + 8:446 + 12] = struct.pack("<I", 128)
img[446 + 12:446 + 16] = struct.pack("<I", 1920)
# Sector 1: the lane's provenance tag.
tag = b"VERIDIAN-W25-MNTFS"
img[512:512 + len(tag)] = tag

with open(img_path, "wb") as f:
    f.write(img)

# ---- newc cpio -----------------------------------------------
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

with open(init_path, "rb") as f:
    init_data = f.read()
img_data = bytes(img)

out = b""
out += ent(1, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "dev")
out += ent(7, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "sys")
out += ent(8, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "proc")
out += ent(9, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "tmp")
out += ent(12, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "mnt")
out += ent(2, stat.S_IFREG | 0o755, 1, 0, len(init_data),
           0, 0, 0, 0, "init", init_data)
out += ent(11, stat.S_IFREG | 0o644, 1, 0, len(img_data),
           0, 0, 0, 0, "disk.img", img_data)
out += ent(3, stat.S_IFCHR | 0o600, 1, 0, 0, 0, 0, 5, 1,
           "dev/console")
out += ent(4, stat.S_IFCHR | 0o666, 1, 0, 0, 0, 0, 1, 3,
           "dev/null")
out += ent(5, stat.S_IFCHR | 0o600, 1, 0, 0, 0, 0, 4, 64,
           "dev/ttyS0")
# virtio-blk registers dynamic major 253 on this kernel -- the
# sysfs record on the wire reads dev=253:1; devtmpfs publishes
# the same node after hush mounts it, so the packed node is a
# fallback for the scan being slow to publish one.
out += ent(10, stat.S_IFBLK | 0o600, 1, 0, 0, 0, 0, 253, 0,
           "dev/vda")
out += ent(13, stat.S_IFBLK | 0o600, 1, 0, 0, 0, 0, 253, 1,
           "dev/vda1")
out += ent(6, 0, 1, 0, 0, 0, 0, 0, 0, "TRAILER!!!")
out += b"\0" * ((512 - len(out) % 512) % 512)

with open(out_path, "wb") as f:
    f.write(out)
print("[w25mf] wrote %s (%d bytes)" % (out_path, len(out)))
PYEOF

echo "[w25mf] listing:"
cpio -it < "$output" || true
sha256sum "$work/init" "$work/disk.img" "$output"
