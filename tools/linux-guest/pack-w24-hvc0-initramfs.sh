#!/usr/bin/env bash
# w24-hvc0-input: swap the stock buildroot payload's /init for the
# lane's hvc0-input persona (src/w24-hvc0-init.c, built static)
# INSIDE the built initramfs.cpio -- every other member (busybox,
# dev nodes, probes) rides through byte-verbatim, so the shell the
# persona execs is the recipe's own /bin/sh.
#
# Usage: tools/linux-guest/pack-w24-hvc0-initramfs.sh INPUT_CPIO OUTPUT_CPIO
# INPUT_CPIO is target/linux-guest/initramfs.cpio after build.sh; the
# carrier consumes the output via --linux-initramfs-path.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
if [[ $# != 2 ]]; then
    echo "Usage: $0 INPUT_CPIO OUTPUT_CPIO" >&2
    exit 2
fi
input="$1"
output="$2"
work="$root/target/w24-hvc0-initramfs"
mkdir -p "$work" "$(dirname "$output")"
# Build the persona static. Prefer the buildroot cross toolchain
# (uclibc) -- its static output is ~40 KB; a host-gcc glibc static
# lands ~900 KB and pushes the loader's payload window over the
# radix-12 bound the carrier stages under (payload staging FAILED,
# domain runs payload-less -- the silent early exit).
cc="$(ls "$root"/target/linux-guest/buildroot-2026.08/output/host/bin/*-buildroot-linux-*-gcc 2>/dev/null | head -n1)"
if [[ -z "$cc" ]]; then
    cc=gcc
fi
"$cc" -static -O2 -o "$work/init" "$root/tools/linux-guest/src/w24-hvc0-init.c"
echo "[w24] persona cc=$cc size=$(stat -c %s "$work/init")"
init_src="$work/init"

python3 - "$input" "$init_src" "$output" <<'PYEOF'
import stat
import sys

src_path, init_path, out_path = sys.argv[1], sys.argv[2], sys.argv[3]

with open(src_path, "rb") as f:
    data = f.read()
with open(init_path, "rb") as f:
    init_data = f.read()

if not data.startswith(b"070701"):
    raise SystemExit("input initramfs is not newc (070701)")

def pad4(off):
    return (4 - off % 4) % 4

# Walk the members; remember each member's byte span so unchanged ones
# re-emit verbatim.
members = []
off = 0
while True:
    if data[off:off + 6] != b"070701":
        raise SystemExit("bad newc magic at %d" % off)
    fields = [int(data[off + 6 + 8 * i:off + 6 + 8 * (i + 1)], 16)
              for i in range(13)]
    (ino, mode, uid, gid, nlink, mtime, size,
     devmaj, devmin, rdevmaj, rdevmin, namesz, check) = fields
    name_start = off + 110
    name = data[name_start:name_start + namesz - 1].decode()
    name_end = name_start + namesz
    body_start = name_end + pad4(name_end)
    body_end = body_start + size
    next_off = body_end + pad4(body_end)
    members.append((name, fields, off, next_off))
    if name == "TRAILER!!!":
        break
    off = next_off

names = [m[0] for m in members]
if "init" not in names:
    raise SystemExit("input initramfs has no /init member to swap")

def ent(fields, name, body):
    (ino, mode, uid, gid, nlink, mtime, _size,
     devmaj, devmin, rdevmaj, rdevmin, namesz, check) = fields
    hdr = ("070701"
           "%08x%08x%08x%08x%08x%08x%08x%08x%08x%08x%08x%08x%08x"
           % (ino, mode, uid, gid, nlink, mtime, len(body),
              devmaj, devmin, rdevmaj, rdevmin, len(name) + 1, 0))
    blob = hdr.encode() + name.encode() + b"\0"
    blob += b"\0" * pad4(len(blob))
    blob += body
    blob += b"\0" * pad4(len(blob))
    return blob

out = b""
swapped = 0
for name, fields, m_off, m_next in members:
    if name == "init":
        out += ent(fields, name, init_data)
        swapped += 1
    else:
        out += data[m_off:m_next]
out += b"\0" * ((512 - len(out) % 512) % 512)

with open(out_path, "wb") as f:
    f.write(out)
print("[w24] swapped init member (swapped=%d) wrote %s (%d bytes)"
      % (swapped, out_path, len(out)))
PYEOF

echo "[w24] listing (init + busybox + sh must be present):"
cpio -it < "$output" | grep -E "^(init|bin/busybox|bin/sh|dev/hvc0)$" || true
sha256sum "$input" "$output"
