#!/usr/bin/env bash
# w22-blk-persist: pack the blk-persist persona as a standalone
# initramfs.cpio -- clone of pack-blk-initramfs.sh carrying one extra
# member: /disk.img, the lane's authored disk image. The VMM stages the
# same bytes out of the cpio into the virtio_blk model's private
# backing frames (ADR W11_VIRTIO_BLK decision-3's "future lane stages
# a real image" door), so the guest's writes land on a real image
# instead of the zeroed scratch -- and survive the reset door.
#
# disk.img is generated deterministically: 1 MiB of zeros with a
# 0x55AA MBR signature and the VERIDIAN-W22-BLKIMG tag in sector 1 --
# the same provenance shape as the scratch disk, but authored content
# the model serves verbatim.
#
# Usage: tools/linux-guest/pack-blkpersist-initramfs.sh OUTPUT_CPIO
# The carrier consumes it via target/linux-guest/initramfs.cpio --
# the committed kernel/payloads/linux pair is not modified.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
if [[ $# != 1 ]]; then
    echo "Usage: $0 OUTPUT_CPIO" >&2
    exit 2
fi
output="$1"
work="$root/target/w22-blk-initramfs"
mkdir -p "$work" "$(dirname "$output")"

gcc -static -O2 -o "$work/init" "$root/tools/linux-guest/src/w22-blk-init.c"

# newc (070701) cpio, emitted directly -- gen_init_cpio needs a
# built kernel tree this lane does not carry. Entries mirror the
# blk persona: /init + the console/null/ttyS0/vda nodes, plus the
# authored /disk.img the VMM scans for (and the guest diffs against).
python3 - "$work" "$output" <<'PYEOF'
import os
import stat
import sys

work_dir, out_path = sys.argv[1], sys.argv[2]
init_path = os.path.join(work_dir, "init")
img_path = os.path.join(work_dir, "disk.img")

# The authored image: 1 MiB (2048 sectors) -- the single radix-12
# payload window (4096 pages) carries every spec member, so the
# image's budget sits beside the ~14 MiB kernel member's 3540
# pages; 1 MiB keeps the union inside the window with ~44 pages
# of slack (measured on the recipe payload).
img = bytearray(1024 * 1024)
img[510] = 0x55
img[511] = 0xAA
img[512:512 + len(b"VERIDIAN-W22-BLKIMG")] = b"VERIDIAN-W22-BLKIMG"
with open(img_path, "wb") as f:
    f.write(img)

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
with open(img_path, "rb") as f:
    img_data = f.read()

out = b""
out += ent(1, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "dev")
out += ent(7, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "sys")
out += ent(8, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "proc")
out += ent(9, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "tmp")
out += ent(2, stat.S_IFREG | 0o755, 1, 0, len(init_data),
           0, 0, 0, 0, "init", init_data)
out += ent(11, stat.S_IFREG | 0o644, 1, 0, len(img_data),
           0, 0, 0, 0, "disk.img", img_data)
out += ent(3, stat.S_IFCHR | 0o600, 1, 0, 0, 0, 0, 5, 1, "dev/console")
out += ent(4, stat.S_IFCHR | 0o666, 1, 0, 0, 0, 0, 1, 3, "dev/null")
out += ent(5, stat.S_IFCHR | 0o600, 1, 0, 0, 0, 0, 4, 64, "dev/ttyS0")
out += ent(10, stat.S_IFBLK | 0o600, 1, 0, 0, 0, 0, 254, 0, "dev/vda")
out += ent(6, 0, 1, 0, 0, 0, 0, 0, 0, "TRAILER!!!")
out += b"\0" * ((512 - len(out) % 512) % 512)

with open(out_path, "wb") as f:
    f.write(out)
print("[w22] wrote %s (%d bytes)" % (out_path, len(out)))
PYEOF

echo "[w22] listing:"
cpio -it < "$output" || true
sha256sum "$work/init" "$work/disk.img" "$output"
