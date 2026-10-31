#!/usr/bin/env bash
# w25-file-mmap: pack the stock buildroot payload PLUS the lane's
# authored disk image AND the lane's -nostdlib helper inside the
# built initramfs.cpio -- every member rides through byte-
# verbatim except pf-probe and tick-probe, which drop out to buy
# back the payload-window pages the disk image consumes (the
# single radix-12 window carries the ~14 MiB kernel member's 3540
# pages plus this archive; the virtio probes vsock-probe/
# rng-probe/con-probe stay -- their queue traffic is the
# deliverable vector that keeps the early hlt-idle park windows
# alive; usr/bin/cf9rst stays -- the w21 door scripts drive the
# reset door through it).
#
# vs w25-fileio-persist's pack: this lane also compiles
# tools/linux-guest/src/w25-fmmap.c into usr/bin/w25fmmap (a
# ~14 KB -nostdlib static, ~= 4 archive pages -- a glibc static
# would cost ~= 225 pages and the window cannot afford it) and
# injects it as a cpio member ahead of disk.img. The stock /init
# stays in charge; the UART-fed W25FM_GEN_SCRIPTS invoke the
# helper per generation.
#
# disk.img layout (deterministic, authored fresh each pack):
#   sector 0      MBR -- 0x55AA, one type-0x83 partition at
#                 LBA 128 spanning the filesystem image
#   sector 1      VERIDIAN-W25FM-IMG provenance tag
#   sectors 2..127  zeroed pre-partition gap -- the w14 slot's
#                 absolute `dd seek=9` scratch write (and every
#                 sibling lane's pattern window) lands here, clear
#                 of the filesystem's metadata
#   sectors 128+  ext2 filesystem (mke2fs -O none, fixed UUID +
#                 E2FSPROGS_FAKE_TIME=0 -> byte-deterministic)
#
# The VMM stages the image bytes out of the cpio into the
# virtio_blk model's private backing frames (ADR W11_VIRTIO_BLK
# decision-3's door), so the gen-0 shell's `mount -t ext2
# /dev/vda1` + the helper's MAP_SHARED write-through rides the
# guest's real fs layer onto a backing that survives the reset
# door.
#
# Usage: tools/linux-guest/pack-w25-fmmap-initramfs.sh INPUT_CPIO OUTPUT_CPIO
# INPUT_CPIO is target/linux-guest/initramfs.cpio after build.sh;
# the carrier consumes the output via --linux-initramfs-path.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
if [[ $# != 2 ]]; then
    echo "Usage: $0 INPUT_CPIO OUTPUT_CPIO" >&2
    exit 2
fi
input="$1"
output="$2"
work="$root/target/w25-fmmap-initramfs"
mkdir -p "$work" "$(dirname "$output")"

# The lane helper: built with the host gcc against the shared
# raw-syscall headers. -nostdlib -static -fno-pie, no libc -- the
# byte count lands in the pack's stdout and the sidecar.
helper="$work/w25fmmap"
gcc -static -nostdlib -fno-stack-protector -fno-pie -O2 \
    -I "$root/tools/linux-guest/src" \
    -o "$helper" "$root/tools/linux-guest/src/w25-fmmap.c"
echo "[w25fm] w25fmmap built -> $(stat -c %s "$helper") bytes"

# The filesystem image: W25FM_FS_KB bytes worth of ext2, byte-
# deterministic (fixed UUID, zeroed faketime, no feature flags --
# an ext2-rev0 volume the guest's ext4 driver mounts via
# EXT4_USE_FOR_EXT2 on `-t ext2`, or as `-t ext4` directly).
# 128K leaves the packed archive ~548 window pages: kernel 3540 +
# 548 = 4088 <= 4095 (the radix-12 window bound; the loader
# prints `payload window staged: <n> pages` verbatim) with
# pf/tick probes dropped.
fs_kb="${W25FM_FS_KB:-128}"
fs_img="$work/fs.img"
: > "$fs_img"
E2FSPROGS_FAKE_TIME=0 mke2fs -t ext2 -b 1024 -N 16 -O none \
    -L W25FM -U 00000000-0000-0000-0000-0000000000f6 \
    -F "$fs_img" "${fs_kb}K" >/dev/null 2>&1
echo "[w25fm] ext2 fs.img ${fs_kb}K -> $(stat -c %s "$fs_img") bytes"

W25FM_FS_IMG="$fs_img" W25FM_HELPER="$helper" python3 - \
    "$input" "$fs_img" "$helper" "$output" <<'PYEOF'
import os
import stat
import struct
import sys

src_path, fs_path, helper_path, out_path = (
    sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4])

with open(src_path, "rb") as f:
    data = f.read()
with open(fs_path, "rb") as f:
    fs = f.read()
with open(helper_path, "rb") as f:
    helper = f.read()

if not data.startswith(b"070701"):
    raise SystemExit("input initramfs is not newc (070701)")
if len(fs) % 512 != 0:
    raise SystemExit("fs image is not sector-aligned (%d)" % len(fs))

# The authored disk image: partition at LBA 128, fs occupying the
# remainder. 128 sectors of pre-partition gap keeps the w14 slot's
# absolute `seek=9` scratch write (and the w25-blk 64..72 pattern
# window sibling runs carry) outside the filesystem entirely.
PART_LBA = 128
img = bytearray((PART_LBA * 512) + len(fs))
img[510] = 0x55
img[511] = 0xAA
img[512:512 + len(b"VERIDIAN-W25FM-IMG")] = b"VERIDIAN-W25FM-IMG"
# MBR partition 1: not bootable, type 0x83 (Linux), CHS fields are
# the conventional 1023-cylinder dummies for an LBA entry.
img[446] = 0x00
img[447:450] = b"\x00\x02\x00"
img[450] = 0x83
img[451:454] = b"\xff\xff\xff"
struct.pack_into("<I", img, 454, PART_LBA)
struct.pack_into("<I", img, 458, len(fs) // 512)
img[PART_LBA * 512:] = fs

def pad4(off):
    return (4 - off % 4) % 4

# Walk the members; each unchanged member re-emits verbatim.
members = []
off = 0
while True:
    if data[off:off + 6] != b"070701":
        raise SystemExit("bad newc magic at %d" % off)
    fields = [int(data[off + 6 + 8 * i:off + 6 + 8 * (i + 1)], 16)
              for i in range(13)]
    (ino, mode, uid, gid, nlink, mtime, size,
     devmaj, devmin, rdevmaj, rdevmin, namesz, check) = fields
    name_start = off + 110
    name = data[name_start:name_start + namesz - 1].decode()
    name_end = name_start + namesz
    body_start = name_end + pad4(name_end)
    body_end = body_start + size
    next_off = body_end + pad4(body_end)
    members.append((name, fields, off, next_off))
    if name == "TRAILER!!!":
        break
    off = next_off

names = [m[0] for m in members]
if "TRAILER!!!" not in names:
    raise SystemExit("input initramfs has no trailer")
for want in ("init", "bin/busybox", "bin/mount", "bin/sh"):
    if want not in names:
        raise SystemExit("input initramfs missing /%s" % want)

# The probe drop list: staged by post-build.sh for lanes whose
# personas invoke them; this lane's persona is the stock /init
# (the staged UART scripts drive the mounted-fs work), so the
# binaries only cost payload-window pages -- but the virtio
# probes also keep the guest busy through the early park
# windows (their MSI traffic is the deliverable vector that
# keeps a hlt-idle boot from dead-parking), so the drop stays
# minimal: W25FM_DROP=none keeps every probe, the default list
# sheds the two probes that never touch a virtio queue.
# cf9rst stays -- the w21 door scripts reset through it.
DROP_ALL = {"usr/bin/vsock-probe", "usr/bin/pf-probe", "usr/bin/rng-probe",
            "usr/bin/con-probe", "usr/bin/tick-probe"}
DROP = (set() if os.environ.get("W25FM_DROP") == "none"
        else {"usr/bin/pf-probe", "usr/bin/tick-probe"} |
             {m for m in DROP_ALL
              if m in os.environ.get("W25FM_DROP", "").split(",")})
present = DROP & set(names)
missing = DROP - set(names)
for m in missing:
    print("[w25fm] drop-candidate absent (stock image drift): %s" % m)

def ent(ino, mode, name, body):
    hdr = ("070701"
           "%08x%08x%08x%08x%08x%08x%08x%08x%08x%08x%08x%08x%08x"
           % (ino, mode, 0, 0, 1, 0, len(body),
              3, 1, 0, 0, len(name) + 1, 0))
    blob = hdr.encode() + name.encode() + b"\0"
    blob += b"\0" * pad4(len(blob))
    blob += body
    blob += b"\0" * pad4(len(blob))
    return blob

max_ino = max(m[1][0] for m in members)
out = b""
dropped = 0
for name, fields, m_off, m_next in members:
    if name == "TRAILER!!!":
        # The helper + disk.img land immediately before the
        # trailer so the leg's `w22_newc_find` scan picks them up
        # like its sibling lanes' members.
        out += ent(max_ino + 1,
                   stat.S_IFREG | 0o755, "usr/bin/w25fmmap", helper)
        out += ent(max_ino + 2,
                   stat.S_IFREG | 0o644, "disk.img", bytes(img))
    if name in present:
        dropped += 1
        continue
    out += data[m_off:m_next]
out += b"\0" * ((512 - len(out) % 512) % 512)

with open(out_path, "wb") as f:
    f.write(out)
print("[w25fm] packed w25fmmap %d B + disk.img %d B "
      "(part @LBA128, fs %d sectors), dropped %d probe members, "
      "wrote %s (%d bytes)"
      % (len(helper), len(img), len(fs) // 512, dropped,
         out_path, len(out)))
PYEOF

echo "[w25fm] listing (init + busybox + mount + w25fmmap + disk.img must be present):"
cpio -it < "$output" | grep -E "^(init|bin/busybox|bin/mount|bin/sh|usr/bin/cf9rst|usr/bin/w25fmmap|disk.img)$" || true
sha256sum "$input" "$output"
