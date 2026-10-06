#!/usr/bin/env bash
# w25-statfs: pack the filesystem-geometry-query persona as a
# standalone initramfs.cpio -- the stock payload's /init is a
# busybox shell, so the lane ships a tiny static init that runs
# the statfs(2)/fstatfs(2) chain itself: statfs on "/" (tmpfs
# rootfs 01021994), "/proc" (9fa0), "/sys" (62656572), "/dev"
# (devtmpfs -> tmpfs 01021994) -> the statfs-vs-fstatfs
# identity door on "/" (field-equal incl. fsid, eq=1) ->
# fstatfs on an O_PATH fd rc=0 -> the size=4m tmpfs mount
# readback (01021994 + f_blocks=1024 verbatim) -> fstatfs on
# the mount's dirfd eq=1 -> the live-geometry write (8192 B
# drops f_bfree exactly 2 pages) -> fstatfs on the regular
# FILE fd vs statfs on its path eq=1 -> the mount cutover
# (the same path pre=01021994 post=858458f6 blk=0; the
# size=4m option rides the /w25st.t tmpfs mount, not the
# /w25st.sw ramfs cutover) -> fstatfs on a pipe end
# (PIPEFS_MAGIC 50495045)
# -> the refusal doors (-ENOENT path, -EBADF closed fd,
# -EFAULT bad pointer on BOTH doors) -> close/unlink/umount/
# rmdir teardown (see src/w25-statfs-init.c,
# src/w25-statfs-uart.h over the shared src/w25-proc-uart.h
# doors). One binary only: the whole leg runs in pid 1 (no
# fork, no execve), so /bin carries nothing. dev/null rides
# both devtmpfs and a packed node.
#
# Usage: tools/linux-guest/pack-w25-statfs-initramfs.sh OUTPUT_CPIO
# The carrier consumes it via target/linux-guest/initramfs.cpio --
# the committed kernel/payloads/linux pair is not modified.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
if [[ $# != 1 ]]; then
    echo "Usage: $0 OUTPUT_CPIO" >&2
    exit 2
fi
output="$1"
work="$root/target/w25-statfs-initramfs"
mkdir -p "$work" "$(dirname "$output")"

# -nostdlib raw-syscall build: the payload window is one radix-12
# store (4096 slots / 16 MiB) shared with bzImage, so glibc static
# personas (~900 KB each) cannot ship -- every persona call is a
# direct x86_64 syscall (see src/w25-proc-uart.h +
# w25-statfs-uart.h).
CFLAGS="-static -nostdlib -ffreestanding -fno-stack-protector -fno-pie -no-pie -Os -Wall -Wextra"
gcc $CFLAGS -o "$work/init" "$root/tools/linux-guest/src/w25-statfs-init.c"

# newc (070701) cpio, emitted directly -- gen_init_cpio needs a
# built kernel tree this lane does not carry. Entries mirror the
# stock payload: /init + the console/null/ttyS0/zero/proc nodes.
python3 - "$work" "$output" <<'PYEOF'
import os
import stat
import sys

work, out_path = sys.argv[1], sys.argv[2]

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

out = b""
out += ent(1, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "dev")
out += ent(7, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "proc")
out += ent(9, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "sys")
out += ent(2, stat.S_IFREG | 0o755, 1, 0, len(init_data),
           0, 0, 0, 0, "init", init_data)
out += ent(3, stat.S_IFCHR | 0o600, 1, 0, 0, 0, 0, 5, 1, "dev/console")
out += ent(4, stat.S_IFCHR | 0o666, 1, 0, 0, 0, 0, 1, 3, "dev/null")
out += ent(5, stat.S_IFCHR | 0o600, 1, 0, 0, 0, 0, 4, 64, "dev/ttyS0")
out += ent(8, stat.S_IFCHR | 0o666, 1, 0, 0, 0, 0, 1, 5, "dev/zero")
out += ent(6, 0, 1, 0, 0, 0, 0, 0, 0, "TRAILER!!!")
out += b"\0" * ((512 - len(out) % 512) % 512)

with open(out_path, "wb") as f:
    f.write(out)
print("[w25st] wrote %s (%d bytes)" % (out_path, len(out)))
PYEOF

echo "[w25st] listing:"
cpio -it < "$output" || true
sha256sum "$work/init" "$output"
