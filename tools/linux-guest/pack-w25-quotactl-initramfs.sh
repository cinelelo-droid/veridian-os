#!/usr/bin/env bash
# w25-quotactl: pack the quotactl(2)/quotactl_fd(2) persona as a
# standalone initramfs.cpio PLUS the lane's authored disk image
# -- the stock payload's /init is a busybox shell, so the lane
# ships a tiny static init that runs the quota chain itself:
# door-level rejects (bad type / NULL special / ENOENT /
# ENOTBLK / EFAULT / unmounted blockdev / unknown subcmd) ->
# usrquota,grpquota ext4 mount of /dev/vda1 -> the disabled-sb
# -ESRCH probes -> the persona-emitted byte-exact vfsv1
# aquota.user/aquota.group pair -> Q_QUOTAON -> the live
# getfmt/getquota/setquota/getinfo/setinfo/getnextquota/sync
# reads -> the off->on cycle -> the Q_X* XFS-family floor ->
# the quotactl_fd sibling door -> the drop-privilege child
# probe -> umount teardown -> ledger -> aggregate (see
# src/w25-quotactl-init.c, src/w25-quotactl-uart.h over the
# shared src/w25-proc-uart.h door). One binary only: the whole
# leg runs in pid 1 (the permission child is a pipe-reported
# fork, never a COM1 writer).
#
# disk.img layout (deterministic, authored fresh each pack --
# the w25-fileio / w25-syncfs shape):
#   sector 0      MBR -- 0x55AA, one type-0x83 partition at
#                 LBA 128 spanning the filesystem image
#   sector 1      VERIDIAN-W25QC-IMG provenance tag
#   sectors 2..127  zeroed pre-partition gap -- sibling lanes'
#                 absolute scratch windows land here, clear of
#                 the filesystem's metadata
#   sectors 128+  ext2 filesystem (mke2fs -O none, fixed UUID +
#                 hash_seed + E2FSPROGS_FAKE_TIME=1 -> byte-
#                 deterministic), EMPTY at pack time: the
#                 persona writes the 6144-byte vfsv1
#                 aquota.user/aquota.group images itself at
#                 runtime so no host quota tooling is consumed
#
# The VMM stages the image bytes out of the cpio into the
# virtio_blk model's private backing frames (ADR W11_VIRTIO_BLK
# decision-3's door) -- the guest sees a real /dev/vda1 block
# device, the only path to a quota-capable superblock
# (tmpfs/procfs sbs carry no bdev handle for nr 179's
# quotactl_block lookup).
#
# Usage: tools/linux-guest/pack-w25-quotactl-initramfs.sh OUTPUT_CPIO
# The carrier consumes it via target/linux-guest/initramfs.cpio --
# the committed kernel/payloads/linux pair is not modified.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
if [[ $# != 1 ]]; then
    echo "Usage: $0 OUTPUT_CPIO" >&2
    exit 2
fi
output="$1"
work="$root/target/w25-quotactl-initramfs"
mkdir -p "$work" "$(dirname "$output")"

# -nostdlib raw-syscall build: the payload window is one radix-12
# store (4096 slots / 16 MiB) shared with bzImage, so glibc static
# personas (~900 KB each) cannot ship -- every persona call is a
# direct x86_64 syscall (see src/w25-proc-uart.h +
# src/w25-quotactl-uart.h).
CFLAGS="-static -nostdlib -ffreestanding -fno-stack-protector -fno-pie -no-pie -Os -Wall -Wextra"
gcc $CFLAGS -o "$work/init" "$root/tools/linux-guest/src/w25-quotactl-init.c"

# The filesystem image: ext2-rev0, byte-deterministic (fixed
# UUID + zeroed faketime + no feature flags; the guest's ext4
# driver mounts the ext2 layout). 1 MiB leaves the packed
# archive ~40 window pages on top of the kernel's 3540 -- well
# inside the 4096-slot radix-12 window even before the persona
# binary. No -d populate: the persona emits the vfsv1 quota
# files itself post-mount (they must predate quotaon, which is
# the syscall the lane measures).
fs_kb=1024
fs_img="$work/fs.img"
: > "$fs_img"
E2FSPROGS_FAKE_TIME=1 mke2fs -t ext2 -b 1024 -N 16 -O none \
    -L W25QC -U 00000000-0000-0000-0000-0000000000f7 \
    -E hash_seed=00000000-0000-0000-0000-0000000000f7 \
    -F "$fs_img" "${fs_kb}K" >/dev/null 2>&1
echo "[w25qc] ext2 fs.img ${fs_kb}K -> $(stat -c %s "$fs_img") bytes (empty; persona emits the quota files)"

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
img[512:512 + len(b"VERIDIAN-W25QC-IMG")] = b"VERIDIAN-W25QC-IMG"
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
print("[w25qc] wrote %s (%d bytes); disk.img %d bytes (part @LBA128, fs %d sectors)"
      % (out_path, len(out), len(img), len(fs) // 512))
PYEOF

echo "[w25qc] listing (init + dev/proc/sys/mnt + disk.img must be present):"
cpio -it < "$output" | grep -E "^(init|dev|proc|sys|mnt|dev/console|dev/null|dev/ttyS0|dev/zero|disk.img)$" || true
sha256sum "$work/init" "$fs_img" "$output"
