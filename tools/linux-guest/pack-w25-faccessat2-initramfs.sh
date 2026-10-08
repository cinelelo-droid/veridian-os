#!/usr/bin/env bash
# w25-faccessat2: pack the faccessat2(2) honest-access persona as
# a standalone initramfs.cpio -- the stock payload's /init is a
# busybox shell, so the lane ships a tiny static init that runs
# the nr 439 door: the family detect + dirfd grammar (dirfd-rel,
# AT_FDCWD, file-fd -ENOTDIR, bad-fd -EBADF, absolute-path
# ignores dirfd), the access-mode taxonomy (R_OK/W_OK/X_OK/F_OK
# on plain + mode-0600 files incl. the root X_OK -EACCES on a
# no-x-bit regular file), the flag taxonomy (the only legal bits
# AT_EACCESS 0x200 / AT_SYMLINK_NOFOLLOW 0x100 / AT_EMPTY_PATH
# 0x1000; every other bit -EINVAL before the walk; mode must be
# <=7), the link verdicts (NOFOLLOW checks the LINK inode --
# 0777 for everyone -- so a dangling link's R/W/X/F row reads
# 0/0/0/0 where the follow door answers -ENOENT), the
# empty-path fd door (O_PATH fd + "" + EMPTY_PATH checks the
# fd's inode; AT_FDCWD+""+EMPTY_PATH checks the CALLER's CWD
# inode -- boxed inside a forked child parked in a sacrificial
# scratch dir), the AT_EACCESS split (children with
# ruid=0/euid=65534 and ruid=65534/euid=0, supplementary groups
# cleared first since group_info rides the eaccess check), the
# traversal -EACCES leg (nobody into a 0700 dir), the noexec
# mount X_OK -EACCES leg, the EROFS leg (W_OK -30 on a
# remount-ro tmpfs), the EFAULT edge (NULL path), and the
# legacy-contrast pair (nr 269 faccessat never reads a flags
# register -- a stuffed 0x100 in r10 is silently dropped and
# the door still answers -ENOENT on the dangling link where the
# honest flag answers 0; nr 21 access is the same 3-arg door
# without a dirfd at all) -- see src/w25-faccessat2-init.c,
# src/w25-faccessat2-uart.h.
# One binary only: /init self-drives every stage -- the six
# fork children (the CWD leg + four uid/gid-drop verdict
# batteries reporting over a results pipe + the traversal leg)
# report through exit status and the pipe and never emit on
# COM1, so the wire stays single-writer.
#
# No disk.img member: the measured object is the access-mode
# path/fd walk, so the lane carries /init + the dev nodes +
# /proc + /sys mount-point dirs (all fixtures ride a tmpfs the
# persona mounts itself).
#
# Usage: tools/linux-guest/pack-w25-faccessat2-initramfs.sh OUTPUT_CPIO
# The carrier consumes it via target/linux-guest/initramfs.cpio --
# the committed kernel/payloads/linux pair is not modified.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
if [[ $# != 1 ]]; then
    echo "Usage: $0 OUTPUT_CPIO" >&2
    exit 2
fi
output="$1"
work="$root/target/w25-faccessat2-initramfs"
mkdir -p "$work" "$(dirname "$output")"

# -nostdlib raw-syscall build: the payload window is one radix-12
# store (4096 slots / 16 MiB) shared with bzImage, so glibc static
# personas (~900 KB each) cannot ship -- every persona call is a
# direct x86_64 syscall (see src/w25-proc-uart.h +
# w25-faccessat2-uart.h).
CFLAGS="-static -nostdlib -ffreestanding -fno-stack-protector -fno-pie -no-pie -Os -Wall -Wextra"
gcc $CFLAGS -o "$work/init" "$root/tools/linux-guest/src/w25-faccessat2-init.c"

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
print("[w25ft-faccessat2] packed /init %d bytes, wrote %s (%d bytes)"
      % (len(init_data), out_path, len(out)))
PYEOF

echo "[w25ft-faccessat2] listing (init + dev nodes + proc/sys must be present):"
cpio -it < "$output" | grep -E "^(init|dev(/(console|null|ttyS0|zero))?|proc|sys)$" || true
sha256sum "$work/init" "$output"
