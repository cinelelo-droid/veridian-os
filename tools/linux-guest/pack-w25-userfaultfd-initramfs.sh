#!/usr/bin/env bash
# pack-w25-userfaultfd-initramfs.sh -- pack ONLY the
# w25-userfaultfd persona as /init into a fresh newc-cpio.
# The carrier recipe bakes this payload over
# target/linux-guest/initramfs.cpio right before the QEMU
# launch (same as every w25 line: build.sh's own cpio is the
# dev shell, the lane cpio carries only /init). UFFD_USER_MODE_ONLY
# + CAP_SYS_PTRACE at pid-1 root satisfy the kernel's post-5.11
# userfaultfd gate; the bzImage's linux.fragment carries
# CONFIG_USERFAULTFD=y (verified .config line in the sidecar).
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
work="$root/target/w25-userfaultfd-initramfs"
output="$root/target/linux-guest/initramfs.cpio"

mkdir -p "$work"

# The persona: w25-userfaultfd-init.c + the shared UART layer
# + this lane's userfaultfd door. Static, -nostdlib -- glibc
# statics blow the radix-12 payload budget (the w25-proc
# precedent).
CFLAGS="-static -nostdlib -ffreestanding -fno-stack-protector \
-fno-pie -no-pie -Os -Wall -Wextra"
# shellcheck disable=SC2086
gcc $CFLAGS -o "$work/init" \
    "$root/tools/linux-guest/src/w25-userfaultfd-init.c"

# newc (070701) cpio, emitted directly -- gen_init_cpio needs a
# built kernel tree this lane does not carry. Entries mirror the
# sibling packs: /init + the console/null/ttyS0 nodes. All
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
print("[w25uf] wrote %s (%d bytes)" % (out_path, len(out)))
PYEOF

echo "[w25uf] listing:"
cpio -it < "$output" || true
sha256sum "$work/init" "$output"
