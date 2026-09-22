#!/usr/bin/env python3
"""GGUF v1 -> v3 transcode for the G5 lane.

assist_engine's `GgufFile::parse` is v3-only (u64 counts, u64 string/array
lengths, u64 tensor dims). The real model this lane stages
(klosax/tinyllamas-stories-260k) ships as GGUF v1 — same tensor payload
bytes, narrower container fields. This tool rewrites the container
deterministically: every metadata value and tensor payload byte is copied
verbatim; only the field widths and the freshly-laid-out data offsets
change. Output is byte-exact reproducible (no floats are touched — scores
and weights move as opaque bytes).

Usage: tools/gguf_v1_to_v3.py IN.gguf OUT.gguf
"""
import argparse
import hashlib
import struct
import sys
from pathlib import Path

MAGIC = 0x46554747  # "GGUF"
ALIGN = 32

# GGUF metadata value type codes.
SCALAR_BYTES = {
    0: 1,   # U8
    1: 1,   # I8
    2: 2,   # U16
    3: 2,   # I16
    4: 4,   # U32
    5: 4,   # I32
    6: 4,   # F32
    7: 1,   # BOOL
    10: 8,  # U64
    11: 8,  # I64
    12: 8,  # F64
}
TYPE_STRING = 8
TYPE_ARRAY = 9
# GGML tensor element sizes per block for the types this lane supports.
GGML_BLOCK = {
    0: (1, 4),    # F32
    1: (1, 2),    # F16
    2: (32, 18),  # Q4_0
    3: (32, 20),  # Q4_1
    6: (32, 22),  # Q5_0
    7: (32, 24),  # Q5_1 (G7: d+m+qh+qs — the real ggml block size)
    8: (32, 34),  # Q8_0
    16: (1, 1),   # I8
    17: (1, 2),   # I16
    18: (1, 4),   # I32
    19: (1, 8),   # I64
    20: (1, 8),   # F64
}


class V1Reader:
    def __init__(self, data: bytes):
        self.d = data
        self.pos = 0

    def u32(self) -> int:
        v = struct.unpack_from("<I", self.d, self.pos)[0]
        self.pos += 4
        return v

    def u64(self) -> int:
        v = struct.unpack_from("<Q", self.d, self.pos)[0]
        self.pos += 8
        return v

    def take(self, n: int) -> bytes:
        v = self.d[self.pos : self.pos + n]
        if len(v) != n:
            raise ValueError("truncated file")
        self.pos += n
        return v

    def s(self) -> bytes:
        n = self.u32()
        return self.take(n)


def read_value(r: V1Reader, vtype: int):
    """Return (vtype, payload) where payload is self-contained Python data."""
    if vtype in SCALAR_BYTES:
        return (vtype, r.take(SCALAR_BYTES[vtype]))
    if vtype == TYPE_STRING:
        return (vtype, r.s())
    if vtype == TYPE_ARRAY:
        elem = r.u32()
        n = r.u32()
        items = [read_value(r, elem)[1] for _ in range(n)]
        return (vtype, (elem, items))
    raise ValueError(f"unknown value type {vtype}")


def write_value(vtype: int, payload) -> bytes:
    out = bytearray()
    if vtype in SCALAR_BYTES:
        out += payload
    elif vtype == TYPE_STRING:
        out += struct.pack("<Q", len(payload)) + payload
    elif vtype == TYPE_ARRAY:
        elem, items = payload
        out += struct.pack("<I", elem) + struct.pack("<Q", len(items))
        for it in items:
            out += write_value(elem, it)
    else:
        raise ValueError(f"unknown value type {vtype}")
    return bytes(out)


def align_up(v: int, a: int) -> int:
    return (v + a - 1) // a * a


def transcode(src: bytes) -> bytes:
    r = V1Reader(src)
    if r.u32() != MAGIC:
        raise ValueError("bad magic")
    version = r.u32()
    if version != 1:
        raise ValueError(f"expected GGUF v1, got v{version}")
    tensor_count = r.u32()
    meta_count = r.u32()

    meta = []
    for _ in range(meta_count):
        key = r.s()
        vtype = r.u32()
        meta.append((key, read_value(r, vtype)))

    infos = []
    for _ in range(tensor_count):
        name = r.s()
        n_dims = r.u32()
        dims = [r.u32() for _ in range(n_dims)]
        tcode = r.u32()
        offset = r.u64()
        infos.append((name, dims, tcode, offset))

    if tcode not in GGML_BLOCK:
        raise ValueError(f"unsupported ggml type {tcode}")

    # v1 data section starts at the next aligned byte after the last info.
    v1_data_start = align_up(r.pos, ALIGN)
    payloads = []
    for name, dims, tcode, offset in infos:
        block, bsz = GGML_BLOCK[tcode]
        n_elems = 1
        for dd in dims:
            n_elems *= dd
        if n_elems % block:
            raise ValueError(f"{name!r}: {n_elems} not a multiple of block {block}")
        nbytes = n_elems // block * bsz
        start = v1_data_start + offset
        if start + nbytes > len(src):
            raise ValueError(f"{name!r}: payload out of bounds")
        payloads.append(src[start : start + nbytes])

    # Serialize v3.
    out = bytearray()
    out += struct.pack("<I", MAGIC)
    out += struct.pack("<I", 3)
    out += struct.pack("<Q", tensor_count)
    out += struct.pack("<Q", meta_count)
    for key, (vtype, payload) in meta:
        out += struct.pack("<Q", len(key)) + key
        out += struct.pack("<I", vtype)
        out += write_value(vtype, payload)

    # Tensor infos with recomputed, 32-aligned offsets into the new data
    # section.
    data_start_pad_len = 0  # computed after infos below
    info_blob = bytearray()
    new_offsets = []
    running = 0
    for (name, dims, tcode, _off), payload in zip(infos, payloads):
        running = align_up(running, ALIGN)
        new_offsets.append(running)
        info_blob += struct.pack("<Q", len(name)) + name
        info_blob += struct.pack("<I", len(dims))
        for dd in dims:
            info_blob += struct.pack("<Q", dd)
        info_blob += struct.pack("<I", tcode)
        info_blob += struct.pack("<Q", running)
        running += len(payload)

    head_len = len(out) + len(info_blob)
    data_start = align_up(head_len, ALIGN)
    pad = data_start - head_len
    out += info_blob
    out += b"\x00" * pad
    for payload, noff in zip(payloads, new_offsets):
        target = data_start + noff
        assert len(out) <= target
        out += b"\x00" * (target - len(out))
        out += payload
    return bytes(out)


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("src")
    ap.add_argument("dst")
    args = ap.parse_args()
    src = Path(args.src).read_bytes()
    out = transcode(src)
    Path(args.dst).write_bytes(out)
    print(f"src_bytes={len(src)} src_sha256={hashlib.sha256(src).hexdigest()}")
    print(f"dst_bytes={len(out)} dst_sha256={hashlib.sha256(out).hexdigest()}")


if __name__ == "__main__":
    sys.exit(main())
