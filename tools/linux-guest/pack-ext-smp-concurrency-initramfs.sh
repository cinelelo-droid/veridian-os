#!/usr/bin/env bash
# Deterministic standalone /init, with the reserved door's /dev/mem node.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
[[ $# == 1 ]] || { echo "usage: $0 OUTPUT_CPIO" >&2; exit 2; }
work="$root/target/ext-smp-concurrency-initramfs"
mkdir -p "$work" "$(dirname "$1")"
gcc -static -nostdlib -ffreestanding -fno-stack-protector -fno-pie -no-pie \
    -Wl,--build-id=none -Os -o "$work/init" "$root/tools/linux-guest/src/ext-smp-concurrency-init.c"
python3 - "$work/init" "$1" <<'PY'
import pathlib, stat, sys
binary, output = map(pathlib.Path, sys.argv[1:])
data = binary.read_bytes()
entries = [('dev', stat.S_IFDIR | 0o755, b'', 0, 0),
           ('init', stat.S_IFREG | 0o755, data, 0, 0),
           ('dev/mem', stat.S_IFCHR | 0o600, b'', 1, 1),
           ('dev/console', stat.S_IFCHR | 0o600, b'', 5, 1),
           ('TRAILER!!!', 0, b'', 0, 0)]
out = bytearray()
for ino, (name, mode, payload, major, minor) in enumerate(entries, 1):
    fields = [ino, mode, 0, 0, 2 if stat.S_ISDIR(mode) else 1, 0,
              len(payload), 0, 0, major, minor, len(name) + 1, 0]
    out.extend(('070701' + ''.join(f'{v:08x}' for v in fields)).encode())
    out.extend(name.encode() + b'\0')
    out.extend(b'\0' * (-len(out) % 4))
    out.extend(payload)
    out.extend(b'\0' * (-len(out) % 4))
out.extend(b'\0' * (-len(out) % 512))
output.write_bytes(out)
print(f'persona binary={len(data)} cpio={len(out)} bytes')
PY
sha256sum "$work/init" "$1"
