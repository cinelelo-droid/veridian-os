#!/usr/bin/env python3
"""Read actual ELF PT_LOAD memory demand, including loader stack and DDENV."""
import hashlib
import pathlib
import re
import struct
import sys

root = pathlib.Path(__file__).resolve().parents[1]
path = pathlib.Path(sys.argv[1])
data = path.read_bytes()
assert data[:6] == b"\x7fELF\x02\x01", "ELF64 little-endian required"
offset = struct.unpack_from("<Q", data, 32)[0]
entry, count = struct.unpack_from("<HH", data, 54)
loads = []
for i in range(count):
    kind, flags, off, va, pa, filesz, memsz, align = struct.unpack_from("<IIQQQQQQ", data, offset + i * entry)
    if kind == 1:
        loads.append((va, memsz, ((va & 4095) + memsz + 4095) // 4096))
loader = (root / "init/src/loader.rs").read_text()
match = re.search(r"stage_span:\s*SlotSpan\s*\{\s*base:\s*(3888),\s*limit:\s*(\d+)", loader)
assert match, "one live stage span"
base, limit = map(int, match.groups())
pages = sum(item[2] for item in loads)
demand = pages + 16 + 1
print(f"elf={path}")
print(f"sha256={hashlib.sha256(data).hexdigest()}")
print(f"PT_LOAD={loads}")
print(f"load-pages={pages} stack-pages=16 DDENV-pages=1 demand={demand}")
print(f"live-span={base}..{limit} required-edge={base+demand} capacity={limit-base} fits={demand <= limit-base}")
sys.exit(0 if demand <= limit - base else 1)
