#!/usr/bin/env python3
"""GGUF v3 -> v3 quantize for the G6 lane's quantized-forward pin.

Rewrites a real F32 GGUF (e.g. fixtures/stories260k.gguf) into a real
quantized one: every eligible 2-d F32 tensor (inner dim a multiple of 32 —
the same rule llama.cpp applies, which is why ffn_down's 172-wide inner
dim stays F32) is re-encoded with the reference ggml quantizer, bit-for-
bit in layout: f16 scale (+ f16 min for *_1), nibble packing lo=elem i /
hi=elem i+16, and the LE u32 high-bit word for Q5_*. Norm vectors (1-d)
and non-conforming inner dims are copied through unchanged.

Quantizers match `ggml-quants.c` reference implementations:
  q4_0: d = max/-8 (sign-preserving argmax), q = min(15, int(x*id + 8.5))
  q4_1: d = (max-min)/15, m = f16(min), q = min(15, int((x-min)*id + 0.5))
  q5_0: d = max/-16, q = min(31, int(x*id + 16.5)), bit4 -> qh[j]/qh[j+16]
  q5_1: d = (max-min)/31, m = f16(min), same 5-bit packing as q5_0
  q8_0: d = amax/127 (abs-max), q = roundf(x*id) half away from zero

Usage:
  tools/gguf_quantize.py IN.gguf OUT.gguf --type q8_0
  tools/gguf_quantize.py IN.gguf OUT.gguf --type mixed   # cycles all five
  tools/gguf_quantize.py IN.gguf OUT.gguf --selftest     # + dequant error report
"""
import argparse
import struct
import sys
from pathlib import Path

import numpy as np

MAGIC = 0x46554747  # "GGUF"
ALIGN = 32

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

# ggml type code -> (elems/block, bytes/block)
GGML_BLOCK = {
    0: (1, 4),    # F32
    1: (1, 2),    # F16
    2: (32, 18),  # Q4_0
    3: (32, 20),  # Q4_1
    6: (32, 22),  # Q5_0
    7: (32, 24),  # Q5_1
    8: (32, 34),  # Q8_0
    16: (1, 1),   # I8
    17: (1, 2),   # I16
    18: (1, 4),   # I32
    19: (1, 8),   # I64
    20: (1, 8),   # F64
}
CODE = {"f32": 0, "f16": 1, "q4_0": 2, "q4_1": 3, "q5_0": 6, "q5_1": 7, "q8_0": 8}
MIXED_CYCLE = ["q8_0", "q4_0", "q4_1", "q5_0", "q5_1"]


def align(n: int, a: int = ALIGN) -> int:
    return (n + a - 1) & ~(a - 1)


def f16(v: float) -> int:
    """f32 -> f16 storage bits (np.float16 round-trip)."""
    return int(np.float16(v).view(np.uint16))


def f16f(v: float) -> np.float32:
    """f32 -> f16 -> f32 (the scale value a reader actually sees)."""
    return np.float32(np.float16(v))


# ── reference quantizers: (nblocks, 32) f32 -> payload bytes ──────────

def quant_q4_0(b: np.ndarray) -> bytes:
    out = bytearray()
    for blk in b:
        i = int(np.argmax(np.abs(blk)))
        mx = np.float32(blk[i])
        d = np.float32(mx / np.float32(-8.0))
        idv = np.float32(1.0) / d if d != 0 else np.float32(0.0)
        qs = np.minimum(15, (blk * idv + np.float32(8.5)).astype(np.int8)).astype(np.uint8)
        out += struct.pack("<H", f16(d))
        out += bytes((qs[:16] & 0x0F) | ((qs[16:] & 0x0F) << 4))
    return bytes(out)


def quant_q4_1(b: np.ndarray) -> bytes:
    out = bytearray()
    for blk in b:
        mn = np.float32(blk.min())
        mx = np.float32(blk.max())
        d = np.float32((mx - mn) / np.float32(15.0))
        idv = np.float32(1.0) / d if d != 0 else np.float32(0.0)
        qs = np.minimum(15, ((blk - mn) * idv + np.float32(0.5)).astype(np.int8)).astype(np.uint8)
        out += struct.pack("<HH", f16(d), f16(mn))
        out += bytes((qs[:16] & 0x0F) | ((qs[16:] & 0x0F) << 4))
    return bytes(out)


def _pack5(qs: np.ndarray) -> bytes:
    """qs: (32,) uint8 quanta -> qs[16] bytes + qh u32 (caller orders)."""
    lo = qs[:16] & 0x0F
    hi = (qs[16:] & 0x0F) << 4
    nib = bytes(lo | hi)
    qh = 0
    for j in range(16):
        qh |= ((int(qs[j]) & 0x10) >> 4) << j
        qh |= ((int(qs[j + 16]) & 0x10) >> 4) << (j + 16)
    return struct.pack("<I", qh), nib


def quant_q5_0(b: np.ndarray) -> bytes:
    out = bytearray()
    for blk in b:
        i = int(np.argmax(np.abs(blk)))
        mx = np.float32(blk[i])
        d = np.float32(mx / np.float32(-16.0))
        idv = np.float32(1.0) / d if d != 0 else np.float32(0.0)
        qs = np.minimum(31, (blk * idv + np.float32(16.5)).astype(np.int8)).astype(np.uint8)
        qh, nib = _pack5(qs)
        out += struct.pack("<H", f16(d)) + qh + nib
    return bytes(out)


def quant_q5_1(b: np.ndarray) -> bytes:
    out = bytearray()
    for blk in b:
        mn = np.float32(blk.min())
        mx = np.float32(blk.max())
        d = np.float32((mx - mn) / np.float32(31.0))
        idv = np.float32(1.0) / d if d != 0 else np.float32(0.0)
        qs = np.minimum(31, ((blk - mn) * idv + np.float32(0.5)).astype(np.int8)).astype(np.uint8)
        qh, nib = _pack5(qs)
        out += struct.pack("<HH", f16(d), f16(mn)) + qh + nib
    return bytes(out)


def quant_q8_0(b: np.ndarray) -> bytes:
    out = bytearray()
    for blk in b:
        amax = np.float32(np.abs(blk).max())
        d = np.float32(amax / np.float32(127.0))
        idv = np.float32(1.0) / d if d != 0 else np.float32(0.0)
        v = blk * idv
        # roundf rounds half away from zero
        qs = np.copysign(np.floor(np.abs(v) + np.float32(0.5)), v).astype(np.int8)
        out += struct.pack("<H", f16(d)) + qs.tobytes()
    return bytes(out)


QUANTIZERS = {"q4_0": quant_q4_0, "q4_1": quant_q4_1,
              "q5_0": quant_q5_0, "q5_1": quant_q5_1, "q8_0": quant_q8_0}


# ── dequantizers (selftest only): mirror of the ggml row decode ───────

def dequant(code: int, payload: bytes) -> np.ndarray:
    out = []
    eb, bb = GGML_BLOCK[code]
    for off in range(0, len(payload), bb):
        blk = payload[off:off + bb]
        d = np.float32(np.frombuffer(blk[:2], np.uint16)[0].view(np.float16))
        if code == 2:    # q4_0
            qs = np.frombuffer(blk[2:18], np.uint8)
            q = np.concatenate([qs & 0x0F, qs >> 4]).astype(np.float32) - np.float32(8)
            out.append(q * d)
        elif code == 3:  # q4_1
            m = np.float32(np.frombuffer(blk[2:4], np.uint16)[0].view(np.float16))
            qs = np.frombuffer(blk[4:20], np.uint8)
            q = np.concatenate([qs & 0x0F, qs >> 4]).astype(np.float32)
            out.append(q * d + m)
        elif code == 6:  # q5_0
            qh = struct.unpack_from("<I", blk, 2)[0]
            qs = np.frombuffer(blk[6:22], np.uint8)
            lo = (qs & 0x0F) | (((qh >> np.arange(16, dtype=np.uint32)) & 1) << 4).astype(np.uint8)
            hi = (qs >> 4) | (((qh >> (np.arange(16, dtype=np.uint32) + 16)) & 1) << 4).astype(np.uint8)
            out.append((np.concatenate([lo, hi]).astype(np.float32) - np.float32(16)) * d)
        elif code == 7:  # q5_1
            m = np.float32(np.frombuffer(blk[2:4], np.uint16)[0].view(np.float16))
            qh = struct.unpack_from("<I", blk, 4)[0]
            qs = np.frombuffer(blk[8:24], np.uint8)
            lo = (qs & 0x0F) | (((qh >> np.arange(16, dtype=np.uint32)) & 1) << 4).astype(np.uint8)
            hi = (qs >> 4) | (((qh >> (np.arange(16, dtype=np.uint32) + 16)) & 1) << 4).astype(np.uint8)
            out.append(np.concatenate([lo, hi]).astype(np.float32) * d + m)
        elif code == 8:  # q8_0
            out.append(np.frombuffer(blk[2:34], np.int8).astype(np.float32) * d)
        else:
            raise ValueError(code)
    return np.concatenate(out)


# ── v3 reader (structural walk; metadata is copied verbatim) ──────────

class Reader:
    def __init__(self, data: bytes):
        self.d = data
        self.pos = 0

    def u32(self):
        v = struct.unpack_from("<I", self.d, self.pos)[0]; self.pos += 4; return v

    def u64(self):
        v = struct.unpack_from("<Q", self.d, self.pos)[0]; self.pos += 8; return v

    def take(self, n):
        v = self.d[self.pos:self.pos + n]; self.pos += n; return v

    def s(self):
        return self.take(self.u64())

    def value(self, t):
        if t in SCALAR_BYTES:
            return self.take(SCALAR_BYTES[t])
        if t == TYPE_STRING:
            return self.s()
        if t == TYPE_ARRAY:
            et = self.u32()
            n = self.u64()
            return [self.value(et) for _ in range(n)]
        raise ValueError(f"bad value type {t}")


def parse_v3(data: bytes):
    r = Reader(data)
    assert r.u32() == MAGIC, "not a GGUF"
    assert r.u32() == 3, "input must be v3 (run gguf_v1_to_v3.py first)"
    n_tensors, n_kv = r.u64(), r.u64()
    meta_start = r.pos
    for _ in range(n_kv):
        r.s()
        r.value(r.u32())
    meta_end = r.pos
    infos = []
    for _ in range(n_tensors):
        name = r.s()
        nd = r.u32()
        dims = [r.u64() for _ in range(nd)]
        tcode = r.u32()
        off = r.u64()
        infos.append({"name": name, "dims": dims, "type": tcode, "offset": off})
    data_start = align(r.pos)
    for t in infos:
        eb, bb = GGML_BLOCK[t["type"]]
        n = 1
        for d0 in t["dims"]:
            n *= d0
        assert n % eb == 0
        t["n_elems"] = n
        t["data"] = data[data_start + t["offset"]:data_start + t["offset"] + (n // eb) * bb]
    return n_tensors, n_kv, data[meta_start:meta_end], infos


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("input")
    ap.add_argument("output")
    ap.add_argument("--type", default="q8_0",
                    choices=["q4_0", "q4_1", "q5_0", "q5_1", "q8_0", "mixed"])
    ap.add_argument("--selftest", action="store_true",
                    help="dequantize the output and report max abs/rel error")
    args = ap.parse_args()

    src = Path(args.input).read_bytes()
    n_tensors, n_kv, meta, infos = parse_v3(src)

    out = bytearray()
    out += struct.pack("<IIQQ", MAGIC, 3, n_tensors, n_kv)
    out += meta

    # Decide each tensor's target type: 2-d F32 with inner % 32 is eligible.
    qi = 0
    for t in infos:
        k = t["dims"][0]
        t["new_type"] = t["type"]
        if t["type"] == 0 and len(t["dims"]) == 2 and k % 32 == 0:
            t["new_type"] = CODE[MIXED_CYCLE[qi % len(MIXED_CYCLE)] if args.type == "mixed" else args.type]
            qi += 1
        print(f"  {t['name'].decode():32s} dims={t['dims']} "
              f"type {t['type']} -> {t['new_type']}", file=sys.stderr)

    # Tensor info section with fresh offsets.
    info_pos = len(out)
    out += b"\x00" * sum(8 + len(t["name"]) + 4 + 8 * len(t["dims"]) + 4 + 8
                         for t in infos)
    off = 0
    infos_bytes = bytearray()
    for t in infos:
        infos_bytes += struct.pack("<Q", len(t["name"])) + t["name"]
        infos_bytes += struct.pack("<I", len(t["dims"]))
        for dd in t["dims"]:
            infos_bytes += struct.pack("<Q", dd)
        infos_bytes += struct.pack("<I", t["new_type"]) + struct.pack("<Q", off)
        eb, bb = GGML_BLOCK[t["new_type"]]
        nbytes = (t["n_elems"] // eb) * bb
        if t["new_type"] == t["type"]:
            payload = t["data"]
        else:
            k = t["dims"][0]
            x = np.frombuffer(t["data"], np.float32).reshape(-1, 32)
            payload = QUANTIZERS[args.type if args.type != "mixed"
                                 else next(c for c, v in CODE.items() if v == t["new_type"])](x)
            assert len(payload) == nbytes, f"{t['name']}: {len(payload)} != {nbytes}"
        t["payload"] = payload
        off += align(nbytes)  # GGUF keeps each tensor's offset aligned
    out[info_pos:info_pos + len(infos_bytes)] = infos_bytes
    out += b"\x00" * (align(len(out)) - len(out))
    for t in infos:
        out += t["payload"]
        out += b"\x00" * (align(len(out)) - len(out))
    Path(args.output).write_bytes(bytes(out))
    print(f"wrote {args.output} ({len(out)} B)", file=sys.stderr)

    if args.selftest:
        for t in infos:
            if t["new_type"] == t["type"]:
                continue
            ref = np.frombuffer(t["data"], np.float32)
            got = dequant(t["new_type"], t["payload"])
            err = np.abs(ref - got)
            rel = err / np.maximum(np.abs(ref), 1e-8)
            print(f"  selftest {t['name'].decode():32s} "
                  f"max_abs={err.max():.5f} mean_abs={err.mean():.6f} "
                  f"max_rel={rel.max():.4f}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
