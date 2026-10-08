#!/usr/bin/env bash
# w25-fchmodat2: pack the fchmodat2(2) end-to-end persona as a
# standalone initramfs.cpio -- the stock payload's /init is a
# busybox shell, so the lane ships a tiny static init that runs
# the nr 452 door: the family detect + dirfd grammar (dirfd-rel,
# AT_FDCWD, file-fd -ENOTDIR, bad-fd -EBADF, absolute-path
# ignores dirfd), the flag-mask taxonomy (the only legal bits
# AT_SYMLINK_NOFOLLOW 0x100 and AT_EMPTY_PATH 0x1000; every
# other bit -EINVAL before the walk), the link verdicts
# (-EOPNOTSUPP on link/chain-head/dangling/procfs-magic under
# nofollow vs chmod-the-target under follow), the empty-path
# handling ("" -ENOENT without EMPTY_PATH; fd+""+EMPTY_PATH
# chmods the fd's inode -- and AT_FDCWD+""+EMPTY_PATH chmods the
# caller's CWD inode, boxed inside a forked child parked in a
# sacrificial scratch dir so the lane's own working dir is never
# chmodded), the "." path door, suid|sgid|sticky preservation,
# the EROFS leg (remount-ro tmpfs), the EPERM arm (a
# setuid(65534) child), and the legacy-contrast pair (nr 268
# fchmodat never reads a flags register -- the dishonest
# contract this door fixes) -- see
# src/w25-fchmodat2-init.c, src/w25-fchmodat2-uart.h.
# One binary only: /init self-drives every stage -- the three
# fork children (cwd-chmod legs x2 + the EPERM leg) report
# through exit status and never emit on COM1, so the wire stays
# single-writer.
#
# No disk.img member: the measured object is the chmod-mode
# path/fd walk, so the lane carries /init + the dev nodes +
# /proc + /sys mount-point dirs (all fixtures ride a tmpfs the
# persona mounts itself).
#
# Usage: tools/linux-guest/pack-w25-fchmodat2-initramfs.sh OUTPUT_CPIO
# The carrier consumes it via target/linux-guest/initramfs.cpio --
# the committed kernel/payloads/linux pair is not modified.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
if [[ $# != 1 ]]; then
    echo "Usage: $0 OUTPUT_CPIO" >&2
    exit 2
fi
output="$1"
work="$root/target/w25-fchmodat2-initramfs"
mkdir -p "$work" "$(dirname "$output")"

# -nostdlib raw-syscall build: the payload window is one radix-12
# store (4096 slots / 16 MiB) shared with bzImage, so glibc static
# personas (~900 KB each) cannot ship -- every persona call is a
# direct x86_64 syscall (see src/w25-proc-uart.h +
# w25-fchmodat2-uart.h).
CFLAGS="-static -nostdlib -ffreestanding -fno-stack-protector -fno-pie -no-pie -Os -Wall -Wextra"
gcc $CFLAGS -o "$work/init" "$root/tools/linux-guest/src/w25-fchmodat2-init.c"

# newc (070701) cpio, emitted directly -- gen_init_cpio needs a
# built kernel tree this lane does not carry. Entries mirror the
# sibling lanes' no-disk members: /init + /dev nodes + the /proc
# and /sys mount-point dirs the hush mounts over.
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
out += ent(8, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "sys")
out += ent(2, stat.S_IFREG | 0o755, 1, 0, len(init_data),
           0, 0, 0, 0, "init", init_data)
out += ent(3, stat.S_IFCHR | 0o600, 1, 0, 0, 0, 0, 5, 1, "dev/console")
out += ent(4, stat.S_IFCHR | 0o666, 1, 0, 0, 0, 0, 1, 3, "dev/null")
out += ent(5, stat.S_IFCHR | 0o600, 1, 0, 0, 0, 0, 4, 64, "dev/ttyS0")
out += ent(9, stat.S_IFCHR | 0o666, 1, 0, 0, 0, 0, 1, 5, "dev/zero")
out += ent(6, 0, 1, 0, 0, 0, 0, 0, 0, "TRAILER!!!")
out += b"\0" * ((512 - len(out) % 512) % 512)

with open(out_path, "wb") as f:
    f.write(out)
print("[w25f2-fchmodat2] packed /init %d bytes, wrote %s (%d bytes)"
      % (len(init_data), out_path, len(out)))
PYEOF

echo "[w25f2-fchmodat2] listing (init + dev nodes + proc/sys must be present):"
cpio -it < "$output" | grep -E "^(init|dev(/(console|null|ttyS0|zero))?|proc|sys)$" || true
sha256sum "$work/init" "$output"
