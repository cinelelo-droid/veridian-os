#!/usr/bin/env bash
# w25-getrandom: pack the getrandom(2)/urandom persona as a
# standalone initramfs.cpio -- the stock payload's /init is a
# busybox shell, so the lane ships a tiny static init that runs
# the GRND_INSECURE never-blocking door -> GRND_NONBLOCK honest
# -EAGAIN-or-fill -> first blocking getrandom (dt recorded) ->
# two-call byte-distinct pair -> len-0/-EFAULT/-EINVAL refusal
# doors -> /dev/urandom read -> first /dev/random read (dt
# recorded) -> two-device byte-compare -> GRND_RANDOM source ->
# 512-byte verbatim-rc request -> guest byte total -> aggregate
# chain itself (see src/w25-getrandom-init.c,
# src/w25-getrandom-uart.h). One binary only: /init
# self-drives, so /bin carries nothing. The cpio ALSO carries
# dev/random (1:8) + dev/urandom (1:9) char nodes -- belt and
# suspenders: the hush's devtmpfs mount would populate them
# anyway, but the doors exist even if that mount were refused.
#
# Usage: tools/linux-guest/pack-w25-getrandom-initramfs.sh OUTPUT_CPIO
# The carrier consumes it via target/linux-guest/initramfs.cpio --
# the committed kernel/payloads/linux pair is not modified.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
if [[ $# != 1 ]]; then
    echo "Usage: $0 OUTPUT_CPIO" >&2
    exit 2
fi
output="$1"
work="$root/target/w25-getrandom-initramfs"
mkdir -p "$work" "$(dirname "$output")"

# -nostdlib raw-syscall build: the payload window is one radix-12
# store (4096 slots / 16 MiB) shared with bzImage, so glibc static
# personas (~900 KB each) cannot ship -- every persona call is a
# direct x86_64 syscall (see src/w25-proc-uart.h +
# src/w25-getrandom-uart.h).
CFLAGS="-static -nostdlib -ffreestanding -fno-stack-protector -fno-pie -no-pie -Os -Wall -Wextra"
gcc $CFLAGS -o "$work/init" "$root/tools/linux-guest/src/w25-getrandom-init.c"

# newc (070701) cpio, emitted directly -- gen_init_cpio needs a
# built kernel tree this lane does not carry. Entries mirror the
# stock payload plus the entropy doors: /init + the
# console/null/ttyS0 nodes + dev/random (1:8) + dev/urandom
# (1:9).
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
out += ent(8, stat.S_IFCHR | 0o666, 1, 0, 0, 0, 0, 1, 8, "dev/random")
out += ent(9, stat.S_IFCHR | 0o666, 1, 0, 0, 0, 0, 1, 9, "dev/urandom")
out += ent(6, 0, 1, 0, 0, 0, 0, 0, 0, "TRAILER!!!")
out += b"\0" * ((512 - len(out) % 512) % 512)

with open(out_path, "wb") as f:
    f.write(out)
print("[w25gr] wrote %s (%d bytes)" % (out_path, len(out)))
PYEOF

echo "[w25gr] listing:"
cpio -it < "$output" || true
sha256sum "$work/init" "$output"
