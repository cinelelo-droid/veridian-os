#!/usr/bin/env bash
# w25-chroot-pivot: pack the first chroot(2)/pivot_root(2)
# end-to-end persona as a standalone initramfs.cpio -- the
# stock payload's /init is a busybox shell, so the lane ships
# a tiny static init that runs the jail chain itself (see
# src/w25-chroot-init.c, src/w25-chroot-uart.h): build a tmpfs
# jail at /jail (bin/lib/proc/oldroot + the persona copied to
# /jail/bin/init + a jail-only token), park a pre-chroot root
# fd and fork a still-old-rooted witness, chroot in, prove the
# "/" swap via getcwd/getdents64/open polarity, exercise the
# documented fd-pin escape and the ".." clamp, prove chroot is
# per-process (witness keeps the old root view; a post-chroot
# child inherits the jail), record all three pivot_root
# verdicts the kernel gives -- self-pivot -EBUSY (new_root on
# the caller's root), witness switch_root -EINVAL (initramfs
# rootfs has no parent), the intra-jail pivot onto a second
# tmpfs rc=0 -- then umount the peeled-off jail root --
# flag-0 frees it cleanly in the guest, the follow-up
# MNT_DETACH answers -EINVAL verbatim -- all
# serialized on the parent's single-writer COM1.
#
# No disk.img member: the whole leg lives on process state and
# the initramfs rootfs -- nothing this lane writes must outlive
# the boot (persistence across reset is NOT claimed). Members
# mirror the no-disk siblings: /init + /dev nodes + /proc.
#
# Usage: tools/linux-guest/pack-w25-chroot-initramfs.sh OUTPUT_CPIO
# The carrier consumes it via target/linux-guest/initramfs.cpio --
# the committed kernel/payloads/linux pair is not modified.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
if [[ $# != 1 ]]; then
    echo "Usage: $0 OUTPUT_CPIO" >&2
    exit 2
fi
output="$1"
work="$root/target/w25-chroot-initramfs"
mkdir -p "$work" "$(dirname "$output")"

# -nostdlib raw-syscall build: the payload window is one radix-12
# store (4096 slots / 16 MiB) shared with bzImage, so glibc static
# personas (~900 KB each) cannot ship -- every persona call is a
# direct x86_64 syscall (see src/w25-proc-uart.h + w25-chroot-uart.h).
CFLAGS="-static -nostdlib -ffreestanding -fno-stack-protector -fno-pie -no-pie -Os -Wall -Wextra"
gcc $CFLAGS -o "$work/init" "$root/tools/linux-guest/src/w25-chroot-init.c"

# newc (070701) cpio, emitted directly -- gen_init_cpio needs a
# built kernel tree this lane does not carry. Entries mirror the
# sibling lanes' no-disk members: /init + /dev nodes + /proc.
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
out += ent(2, stat.S_IFREG | 0o755, 1, 0, len(init_data),
           0, 0, 0, 0, "init", init_data)
out += ent(3, stat.S_IFCHR | 0o600, 1, 0, 0, 0, 0, 5, 1, "dev/console")
out += ent(4, stat.S_IFCHR | 0o666, 1, 0, 0, 0, 0, 1, 3, "dev/null")
out += ent(5, stat.S_IFCHR | 0o600, 1, 0, 0, 0, 0, 4, 64, "dev/ttyS0")
out += ent(6, 0, 1, 0, 0, 0, 0, 0, 0, "TRAILER!!!")
out += b"\0" * ((512 - len(out) % 512) % 512)

with open(out_path, "wb") as f:
    f.write(out)
print("[w25ch-chroot] packed /init %d bytes, wrote %s (%d bytes)"
      % (len(init_data), out_path, len(out)))
PYEOF

echo "[w25ch-chroot] listing (init + dev nodes must be present):"
cpio -it < "$output" | grep -E "^(init|dev/(console|null|ttyS0))$" || true
sha256sum "$work/init" "$output"
