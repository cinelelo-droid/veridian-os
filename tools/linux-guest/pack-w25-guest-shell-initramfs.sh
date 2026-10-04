#!/usr/bin/env bash
# w25-guest-shell: swap the stock buildroot payload's /init for the
# lane's shell-session persona (src/w25-shell-init.c, built static)
# AND /etc/inittab for the lane's hvc0-getty inittab INSIDE the built
# initramfs.cpio -- every other member (busybox, dev nodes, probes,
# passwd/shadow, issue, hostname) rides through byte-verbatim, so the
# getty/login/shell chain the persona execs is the recipe's own.
#
# The inittab line `hvc0::respawn:/sbin/getty -L hvc0 0 vt100` is the
# lane's image-path getty adjustment: stock buildroot puts getty on
# /dev/console (the GENERIC_SERIAL substitution); naming hvc0 keeps
# the TTY-session boundary on the virtio-console port explicitly.
# Root's shadow entry is empty upstream (no password demand) and no
# /etc/securetty ships (busybox is_tty_secure rules an absent file
# all-secure) -- the stock accounts need no touch-up.
#
# Usage: tools/linux-guest/pack-w25-guest-shell-initramfs.sh INPUT_CPIO OUTPUT_CPIO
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
work="$root/target/w25-guest-shell-initramfs"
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
"$cc" -static -O2 -o "$work/init" "$root/tools/linux-guest/src/w25-shell-init.c"
echo "[w25] persona cc=$cc size=$(stat -c %s "$work/init")"
init_src="$work/init"

# The lane inittab: minimal sysinit (the persona already mounted the
# kernel filesystems; hostname so getty's prompt reads the way the
# stock issue names it) + the hvc0 getty respawn. No rcS line -- the
# stock skeleton ships no init.d scripts, so this keeps sysinit
# quiet and deterministic.
cat > "$work/inittab" <<'EOF'
# /etc/inittab -- w25-guest-shell: a real login session on hvc0.
::sysinit:/bin/hostname -F /etc/hostname
hvc0::respawn:/sbin/getty -L hvc0 0 vt100
::shutdown:/bin/umount -a -r
::ctrlaltdel:/sbin/reboot
EOF
inittab_src="$work/inittab"

python3 - "$input" "$init_src" "$inittab_src" "$output" <<'PYEOF'
import sys

src_path, init_path, inittab_path, out_path = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4]

with open(src_path, "rb") as f:
    data = f.read()
with open(init_path, "rb") as f:
    init_data = f.read()
with open(inittab_path, "rb") as f:
    inittab_data = f.read()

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
for want in ("init", "etc/inittab"):
    if want not in names:
        raise SystemExit("input initramfs has no /%s member to swap" % want)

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

swap = {"init": init_data, "etc/inittab": inittab_data}
out = b""
swapped = 0
for name, fields, m_off, m_next in members:
    if name in swap:
        out += ent(fields, name, swap[name])
        swapped += 1
    else:
        out += data[m_off:m_next]
out += b"\0" * ((512 - len(out) % 512) % 512)

with open(out_path, "wb") as f:
    f.write(out)
print("[w25] swapped init + etc/inittab members (swapped=%d) wrote %s (%d bytes)"
      % (swapped, out_path, len(out)))
PYEOF

echo "[w25] listing (init + getty + login + sh must be present):"
cpio -it < "$output" | grep -E "^(init|etc/inittab|bin/busybox|bin/sh|sbin/getty|bin/login|dev/hvc0)$" || true
sha256sum "$input" "$output"
