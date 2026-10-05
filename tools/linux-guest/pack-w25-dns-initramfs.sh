#!/usr/bin/env bash
# w25-dns-resolve: pack the getaddrinfo() persona as a standalone
# initramfs.cpio -- the stock payload's /init is a busybox shell,
# so the lane ships a static init that brings eth0 up at the
# ioctl level and drives the libc resolver path end to end (see
# src/w25-dns-init.c).
#
# The archive also carries the resolver's real config files --
# /etc/resolv.conf names the wire's synthesized nameserver
# (10.0.2.2:53, the w24-dns-udp arm), /etc/nsswitch.conf names
# `hosts: files dns`, /etc/hosts holds only localhost -- so the
# getaddrinfo() path the persona calls is the honest one: the
# files miss falls through to a real wire query, never a baked
# answer.
#
# Usage: tools/linux-guest/pack-w25-dns-initramfs.sh OUTPUT_CPIO
# The carrier consumes it via target/linux-guest/initramfs.cpio --
# the committed kernel/payloads/linux pair is not modified.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
if [[ $# != 1 ]]; then
    echo "Usage: $0 OUTPUT_CPIO" >&2
    exit 2
fi
output="$1"
work="$root/target/w25-dns-initramfs"
mkdir -p "$work" "$(dirname "$output")"

# glibc static persona (-static): nss_files + nss_dns live inside
# libc proper since glibc 2.34, so a static getaddrinfo() still
# emits the real wire query -- verified on the build host (strace
# shows the resolv.conf open, the SOCK_DGRAM connect to :53, the
# sendto/recvfrom wire pair).
gcc -static -O2 -o "$work/init" "$root/tools/linux-guest/src/w25-dns-init.c"

# newc (070701) cpio, emitted directly -- gen_init_cpio needs a
# built kernel tree this lane does not carry. Entries mirror the
# net-init pack: /init + the console/null/ttyS0 nodes + /etc's
# resolver files. All mtime/uid/gid fields zeroed -- byte-
# identical across rebuilds.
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

# The resolver config -- a real /etc/resolv.conf pointing at the
# wire's synthesized :53 endpoint (the w24-dns-udp arm), an
# nsswitch naming `files dns`, and an /etc/hosts that holds only
# localhost so the lane's name always falls through to the wire.
resolv_conf = b"nameserver 10.0.2.2\n"
nsswitch_conf = b"hosts: files dns\n"
hosts = b"127.0.0.1 localhost\n"

out = b""
out += ent(1, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "dev")
out += ent(7, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "sys")
out += ent(8, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "proc")
out += ent(9, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "tmp")
out += ent(10, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "etc")
out += ent(2, stat.S_IFREG | 0o755, 1, 0, len(init_data),
           0, 0, 0, 0, "init", init_data)
out += ent(3, stat.S_IFCHR | 0o600, 1, 0, 0, 0, 0, 5, 1, "dev/console")
out += ent(4, stat.S_IFCHR | 0o666, 1, 0, 0, 0, 0, 1, 3, "dev/null")
out += ent(5, stat.S_IFCHR | 0o600, 1, 0, 0, 0, 0, 4, 64, "dev/ttyS0")
out += ent(11, stat.S_IFREG | 0o644, 1, 0, len(resolv_conf),
           0, 0, 0, 0, "etc/resolv.conf", resolv_conf)
out += ent(12, stat.S_IFREG | 0o644, 1, 0, len(nsswitch_conf),
           0, 0, 0, 0, "etc/nsswitch.conf", nsswitch_conf)
out += ent(13, stat.S_IFREG | 0o644, 1, 0, len(hosts),
           0, 0, 0, 0, "etc/hosts", hosts)
out += ent(6, 0, 1, 0, 0, 0, 0, 0, 0, "TRAILER!!!")
out += b"\0" * ((512 - len(out) % 512) % 512)

with open(out_path, "wb") as f:
    f.write(out)
print("[w25dr] wrote %s (%d bytes)" % (out_path, len(out)))
PYEOF

echo "[w25dr] listing (init + etc/resolv.conf + etc/nsswitch.conf + etc/hosts must be present):"
cpio -it < "$output" | grep -E "^(init|etc|etc/resolv.conf|etc/nsswitch.conf|etc/hosts)$" || true
sha256sum "$work/init" "$output"
