#!/usr/bin/env bash
# w25-ipv6: pack the AF_INET6 persona as a standalone
# initramfs.cpio -- the stock payload's /init is a busybox shell,
# so the lane ships a -nostdlib static init that drives the v6
# socket door end to end (see src/w25-ipv6-init.c): ::1 stream
# + datagram sessions, the kernel's eth0 link-local out the wire
# to the leg's synthesized fe80::2 peer, and the verbatim refusal
# bounds.
#
# Usage: tools/linux-guest/pack-w25-ipv6-initramfs.sh OUTPUT_CPIO
# The carrier consumes it via target/linux-guest/initramfs.cpio --
# the committed kernel/payloads/linux pair is not modified.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
if [[ $# != 1 ]]; then
    echo "Usage: $0 OUTPUT_CPIO" >&2
    exit 2
fi
output="$1"
work="$root/target/w25-ipv6-initramfs"
mkdir -p "$work" "$(dirname "$output")"

# -nostdlib static persona (same flags the w25-proc/rlimit
# siblings build with): the payload window is one radix-12
# store so a glibc static cannot ship; every syscall is a
# direct door via src/w25-proc-uart.h + the lane-local
# src/w25-ipv6-uart.h (the six-argument sendto/recvfrom door
# the frozen shared layer lacks -- documented lane-local).
gcc -static -nostdlib -ffreestanding -fno-stack-protector \
    -fno-pie -no-pie -Os -Wall -Wextra \
    -o "$work/init" "$root/tools/linux-guest/src/w25-ipv6-init.c"

# newc (070701) cpio, emitted directly -- gen_init_cpio needs a
# built kernel tree this lane does not carry. Entries mirror the
# sibling packs: /init + the console/null/ttyS0 nodes + the
# dev/sys/proc/tmp dirs the mounts need. All mtime/uid/gid
# fields zeroed -- byte-identical across rebuilds.
python3 - "$work/init" "$output" <<'PYEOF'
import os
import stat
import sys

init_path, out_path = sys.argv[1], sys.argv[2]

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

out = b""
out += ent(1, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "dev")
out += ent(7, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "sys")
out += ent(8, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "proc")
out += ent(9, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "tmp")
out += ent(2, stat.S_IFREG | 0o755, 1, 0, len(init_data),
           0, 0, 0, 0, "init", init_data)
out += ent(3, stat.S_IFCHR | 0o600, 1, 0, 0, 0, 0, 5, 1, "dev/console")
out += ent(4, stat.S_IFCHR | 0o666, 1, 0, 0, 0, 0, 1, 3, "dev/null")
out += ent(5, stat.S_IFCHR | 0o600, 1, 0, 0, 0, 0, 4, 64, "dev/ttyS0")
out += ent(6, 0, 1, 0, 0, 0, 0, 0, 0, "TRAILER!!!")
out += b"\0" * ((512 - len(out) % 512) % 512)

with open(out_path, "wb") as f:
    f.write(out)
print("[w25v6] wrote %s (%d bytes)" % (out_path, len(out)))
PYEOF

echo "[w25v6] listing (init must be present):"
cpio -it < "$output" | grep -E "^(init)$" || true
sha256sum "$work/init" "$output"
