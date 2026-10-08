#!/usr/bin/env bash
# w25-fspick: pack the fspick(2) detached-mount persona as a
# standalone initramfs.cpio -- the stock payload's /init is a
# busybox shell, so the lane ships a tiny static init that runs
# the nr 433 door: the pick mints an anon_inode:[fscontext] fd
# on a mount ROOT only (subdir/regfile/symlink/parent-dir all
# -EINVAL; "sub/.." back to the root and "." via the mount's
# own dirfd mint), the flag battery (CLOEXEC arms FD_CLOEXEC,
# NO_AUTOMOUNT mints, SYMLINK_NOFOLLOW on a link is -EINVAL,
# EMPTY_PATH unlocks "" on a mount-rooted fd incl. the
# AT_FDCWD+"" CWD leg pinned at "/" via the persona's chdir,
# unknown bits 0x10/0x1000/~0 are -EINVAL before the walk),
# the picked-fd verb table on tmpfs (CMD_CREATE -EBUSY,
# bogus key -EINVAL, cmd 99 -EOPNOTSUPP, fsmount -EBUSY,
# unstaged RECONFIGURE no-op 0; "nosuid"/"nodev"/"noexec"
# refuse -EINVAL at parse -- the fs's param table carries no
# MNT flags -- while "ro"/"rw" and the fs verb "size"=8m land
# via SET_* + CMD_RECONFIGURE: mounts shows the ro token, a
# post-ro write goes -EROFS, statfs f_blocks flips 1024->2048),
# the dirfd grammar (dirfd-relative pick, "." pick, filefd+rel
# -ENOTDIR, badfd+rel -EBADF, badfd+abs ignores dirfd, absent
# -ENOENT, file/x -ENOTDIR, NULL -EFAULT), the rootfs rw
# reconfigure (owned by pid-1's mountns -- lands 0), and the
# pinned-mount teardown (-EBUSY while a pick fd is held, then
# close-all -> umount2 0/0 + post-umount stat -ENOENT) -- see
# src/w25-fspick-init.c, src/w25-fspick-uart.h.
# One binary only: /init self-drives every stage -- no forked
# children, the wire stays single-writer COM1.
#
# No disk.img member: the measured object is the detached-mount
# pick + reconfigure grammar, so the lane carries /init + the
# dev nodes + /proc + /sys mount-point dirs (all fixtures ride
# tmpfs mounts the persona performs itself).
#
# Usage: tools/linux-guest/pack-w25-fspick-initramfs.sh OUTPUT_CPIO
# The carrier consumes it via target/linux-guest/initramfs.cpio --
# the committed kernel/payloads/linux pair is not modified.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
if [[ $# != 1 ]]; then
    echo "Usage: $0 OUTPUT_CPIO" >&2
    exit 2
fi
output="$1"
work="$root/target/w25-fspick-initramfs"
mkdir -p "$work" "$(dirname "$output")"

# -nostdlib raw-syscall build: the payload window is one radix-12
# store (4096 slots / 16 MiB) shared with bzImage, so glibc static
# personas (~900 KB each) cannot ship -- every persona call is a
# direct x86_64 syscall (see src/w25-proc-uart.h +
# w25-fspick-uart.h).
CFLAGS="-static -nostdlib -ffreestanding -fno-stack-protector -fno-pie -no-pie -Os -Wall -Wextra"
gcc $CFLAGS -o "$work/init" "$root/tools/linux-guest/src/w25-fspick-init.c"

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
print("[w25pi-fspick] packed /init %d bytes, wrote %s (%d bytes)"
      % (len(init_data), out_path, len(out)))
PYEOF

echo "[w25pi-fspick] listing (init + dev nodes + proc/sys must be present):"
cpio -it < "$output" | grep -E "^(init|dev(/(console|null|ttyS0|zero))?|proc|sys)$" || true
sha256sum "$work/init" "$output"
