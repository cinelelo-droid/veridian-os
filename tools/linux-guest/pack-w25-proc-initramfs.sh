#!/usr/bin/env bash
# w25-process-lifecycle: pack the process-lifecycle persona as a
# standalone initramfs.cpio -- the stock payload's /init is a
# busybox shell, so the lane ships a tiny static init that runs the
# fork -> execve -> _exit(42) -> waitpid chain itself plus the two
# distinct child binaries it execve's (see src/w25-proc-init.c,
# src/w25-proc-exit.c, src/w25-proc-hold.c).
#
# Usage: tools/linux-guest/pack-w25-proc-initramfs.sh OUTPUT_CPIO
# The carrier consumes it via target/linux-guest/initramfs.cpio --
# the committed kernel/payloads/linux pair is not modified.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
if [[ $# != 1 ]]; then
    echo "Usage: $0 OUTPUT_CPIO" >&2
    exit 2
fi
output="$1"
work="$root/target/w25-proc-initramfs"
mkdir -p "$work/bin" "$(dirname "$output")"

# -nostdlib raw-syscall builds: the payload window is one radix-12
# store (4096 slots / 16 MiB) shared with bzImage, so glibc static
# personas (~900 KB each) cannot ship -- every persona call is a
# direct x86_64 syscall (see src/w25-proc-uart.h).
CFLAGS="-static -nostdlib -ffreestanding -fno-stack-protector -fno-pie -no-pie -Os -Wall -Wextra"
gcc $CFLAGS -o "$work/init" "$root/tools/linux-guest/src/w25-proc-init.c"
gcc $CFLAGS -o "$work/bin/w25exit" "$root/tools/linux-guest/src/w25-proc-exit.c"
gcc $CFLAGS -o "$work/bin/w25hold" "$root/tools/linux-guest/src/w25-proc-hold.c"

# newc (070701) cpio, emitted directly -- gen_init_cpio needs a
# built kernel tree this lane does not carry. Entries mirror the
# stock payload: /init + the console/null/ttyS0 nodes, plus /bin
# holding the two exec targets.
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
exit_data = slurp(os.path.join(work, "bin", "w25exit"))
hold_data = slurp(os.path.join(work, "bin", "w25hold"))

out = b""
out += ent(1, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "dev")
out += ent(7, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "bin")
out += ent(10, stat.S_IFDIR | 0o755, 2, 0, 0, 0, 0, 0, 0, "proc")
out += ent(2, stat.S_IFREG | 0o755, 1, 0, len(init_data),
           0, 0, 0, 0, "init", init_data)
out += ent(8, stat.S_IFREG | 0o755, 1, 0, len(exit_data),
           0, 0, 0, 0, "bin/w25exit", exit_data)
out += ent(9, stat.S_IFREG | 0o755, 1, 0, len(hold_data),
           0, 0, 0, 0, "bin/w25hold", hold_data)
out += ent(3, stat.S_IFCHR | 0o600, 1, 0, 0, 0, 0, 5, 1, "dev/console")
out += ent(4, stat.S_IFCHR | 0o666, 1, 0, 0, 0, 0, 1, 3, "dev/null")
out += ent(5, stat.S_IFCHR | 0o600, 1, 0, 0, 0, 0, 4, 64, "dev/ttyS0")
out += ent(6, 0, 1, 0, 0, 0, 0, 0, 0, "TRAILER!!!")
out += b"\0" * ((512 - len(out) % 512) % 512)

with open(out_path, "wb") as f:
    f.write(out)
print("[w25] wrote %s (%d bytes)" % (out_path, len(out)))
PYEOF

echo "[w25] listing:"
cpio -it < "$output" || true
sha256sum "$work/init" "$work/bin/w25exit" "$work/bin/w25hold" "$output"
