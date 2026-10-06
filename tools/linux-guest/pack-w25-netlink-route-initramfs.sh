#!/usr/bin/env bash
# w25-netlink-route: pack the rtnetlink (AF_NETLINK/
# NETLINK_ROUTE) persona as a standalone initramfs.cpio -- the
# stock payload's /init is a busybox shell, so the lane ships a
# tiny static init that brings lo + eth0 up at the ioctl level
# (127.0.0.1/8 + 10.0.2.15/24, the staged wire's address), adds
# the default route via 10.0.2.2, then drives the route
# netlink socket chain itself: socket + bind(nl_pid=getpid) +
# getsockname read-back, a same-pid collision bind and a bogus
# port-id bind on second/third sockets, a bogus protocol
# socket refusal, the RTM_GETLINK/RTM_GETADDR/RTM_GETROUTE
# multi-part dumps parsed NLMSG_OK/NLMSG_NEXT per datagram
# (lo + eth0 links, eth0's IPv4 byte-exact, the default
# route's gateway+table), the 512-byte MSG_TRUNC bound, a
# garbage-type NLMSG_ERROR answer, and close (see
# src/w25-netlink-route-init.c, src/w25-netlink-route-uart.h).
# One binary only: /init self-drives, so /bin carries nothing.
#
# Usage: tools/linux-guest/pack-w25-netlink-route-initramfs.sh OUTPUT_CPIO
# The carrier consumes it via target/linux-guest/initramfs.cpio --
# the committed kernel/payloads/linux pair is not modified.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
if [[ $# != 1 ]]; then
    echo "Usage: $0 OUTPUT_CPIO" >&2
    exit 2
fi
output="$1"
work="$root/target/w25-netlink-route-initramfs"
mkdir -p "$work" "$(dirname "$output")"

# -nostdlib raw-syscall build: the payload window is one radix-12
# store (4096 slots / 16 MiB) shared with bzImage, so glibc static
# personas (~900 KB each) cannot ship -- every persona call is a
# direct x86_64 syscall (see src/w25-proc-uart.h +
# src/w25-netlink-route-uart.h).
CFLAGS="-static -nostdlib -ffreestanding -fno-stack-protector -fno-pie -no-pie -Os -Wall -Wextra"
gcc $CFLAGS -o "$work/init" "$root/tools/linux-guest/src/w25-netlink-route-init.c"

# newc (070701) cpio, emitted directly -- gen_init_cpio needs a
# built kernel tree this lane does not carry. Entries mirror the
# net-init pack: /init + the console/null/ttyS0 nodes. All
# mtime/uid/gid fields zeroed -- byte-identical across rebuilds.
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
print("[w25nl] wrote %s (%d bytes)" % (out_path, len(out)))
PYEOF

echo "[w25nl] listing:"
cpio -it < "$output" || true
sha256sum "$work/init" "$output"
