#!/usr/bin/env python3
"""Phase 39.3 corpus generator — emits `conformance/fuzz/corpus/<h>/NNN-<name>.hex`.

Deterministic by construction: every case is built from literal fields
(no randomness); regenerate + `diff` to audit corpus drift. `.hex`
format is tolerant (hex_decode ignores whitespace, `_`, `:`, `#`
comments) so each file documents its structure inline.

The byte layouts here mirror the decoders in
`conformance/fuzz/src/harness/<h>.rs` — keep them in lockstep.
"""

import os, struct, sys

ROOT = os.path.join(os.path.dirname(__file__), "..", "corpus")

CASES = {}  # harness -> [(name, bytes)]


def case(h, name, data, comment=""):
    h = h.replace("-", "_")
    CASES.setdefault(h, []).append((name, bytes(data), comment))


def w64(*ws):
    out = b""
    for w in ws:
        out += struct.pack("<Q", w)
    return out


def msg(op, tid=1, a2=0, a3=0, a4=0, a5=0, a6=0, a7=0):
    return w64(op, tid, a2, a3, a4, a5, a6, a7)


# ── d3-wire ──────────────────────────────────────────────────────────
# ops: NEXT=0x38 CLOSE=0x39 HELLO=0x40 OPEN=0x41 READ=0x42 VCLOSE=0x43
#      LS=0x44 STAT=0x45 SEEK=0x46 CREATE=0x47 WRITE=0x48 DELETE=0x49
#      LOAD_RANGE=0x31 CHUNK=0x32 STORE_CHUNK=0x33 STORE_RANGE=0x34
#      DONE=0x35 ACK=0x36 ERR=0x37  ERR reply dword: low16=0x37,hi16=code
H, C, N, O, R, VC = 0x40, 0x39, 0x38, 0x41, 0x42, 0x43

case("d3_wire", "hello-bind", msg(H, 1))
case("d3_wire", "hello-rehello", msg(H, 1) + msg(H, 1))
case("d3_wire", "sessions-full", b"".join(msg(H, t) for t in range(1, 6)))
case("d3_wire", "close-idempotent",
     msg(C, 9) + msg(H, 9) + msg(C, 9) + msg(C, 9))
case("d3_wire", "pull-next",
     msg(H, 1) + msg(R, 1, a2=17) + msg(N, 1) + msg(N, 1) + msg(N, 1) + msg(N, 1))
case("d3_wire", "pull-lapse",
     msg(H, 1) + msg(R, 1, a2=64) + msg(N, 1) + msg(0x45, 1) + msg(N, 1))
case("d3_wire", "fd-cap",
     msg(H, 1) + b"".join(msg(O, 1, a2=fd) for fd in range(1, 10)))
case("d3_wire", "fd-foreign",
     msg(H, 1) + msg(H, 2) + msg(O, 1, a2=7) + msg(VC, 2, a2=7)
     + msg(VC, 1, a2=7) + msg(VC, 1, a2=8) + msg(VC, 9, a2=1))
case("d3_wire", "release-rebind", msg(H, 1) + msg(C, 1) + msg(H, 1) + msg(N, 1))
case("d3_wire", "unknown-ops",
     b"".join(msg(op, 1, a2=0x0000_0005_0000_0037)
              for op in [0x30, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x99, 0x00]))
case("d3_wire", "unknown-val-word", msg(0x99, 1, a2=0x0000_DEAD_0000_0042))
case("d3_wire", "short-tail", msg(H, 1) + w64(R, 1)[:16])
case("d3_wire", "empty", b"")
case("d3_wire", "op-space-sweep",
     b"".join(msg(op, 1) for op in range(0x30, 0x50)))
case("d3_wire", "cross-tid-fd",
     msg(H, 1) + msg(H, 2) + msg(O, 1, a2=9) + msg(VC, 2, a2=9) + msg(N, 2))
case("d3_wire", "store-range-arm", msg(H, 3) + msg(0x31, 3, a2=200) + msg(N, 3))
case("d3_wire", "next-no-session", msg(N, 7) + msg(R, 7, a2=8))
# F-39-2-B (39.2-corr): the STORE_CHUNK off-wrap class — `off + 48`
# wraps at off >= 2^64-48, and the old compute-then-check fed the wrap
# into `stage[off..]` (panic). These cases pin refusal-not-panic on
# the checked-add bound, plus the in-range edges either side of 2048.
SC, SR = 0x33, 0x34
U64MAX = 0xFFFF_FFFF_FFFF_FFFF
case("d3_wire", "store-chunk-wrap",
     msg(H, 1)
     + msg(SC, 1, a2=U64MAX)
     + msg(SC, 1, a2=U64MAX - 47)
     + msg(SC, 1, a2=U64MAX - 40))
case("d3_wire", "store-chunk-boundary",
     msg(H, 1)
     + msg(SC, 1, a2=0)
     + msg(SC, 1, a2=2000)
     + msg(SC, 1, a2=2001)
     + msg(SC, 1, a2=2048))
case("d3_wire", "store-chunk-no-session", msg(SC, 7, a2=0) + msg(SC, 7))
case("d3_wire", "store-range-huge-count",
     msg(H, 1)
     + msg(SR, 1, a2=1 << 55)
     + msg(SR, 1, a2=5)
     + msg(SR, 1, a2=4)
     + msg(SR, 1, a2=0))

# A-G1-1 (a-g1-corr): the armed-window sentinel-in-data class. ST
# plants the staged word a hypothetical server serves; the pull
# model classifies every served word — a DONE/ERR-class word INSIDE
# the window (before `want` words arrive) is `pull:ambiguity`,
# never a silent hole; chunks after the refusal keep serving raw
# (the wire state is the server's).
ST, DONE, E = 0xFE, 0x35, 0x37
TYPED_ERR = E | (5 << 32)

case("d3_wire", "armed-sentinel-done",
     msg(H, 1) + msg(ST, 1, a2=2, a3=DONE) + msg(R, 1, a2=64)
     + msg(N, 1) + msg(N, 1) + msg(N, 1) + msg(N, 1))
case("d3_wire", "armed-sentinel-err",
     msg(H, 1) + msg(ST, 1, a2=1, a3=TYPED_ERR) + msg(R, 1, a2=24)
     + msg(N, 1) + msg(N, 1) + msg(N, 1) + msg(N, 1) + msg(N, 1))
case("d3_wire", "armed-sentinel-short",
     msg(H, 1) + msg(ST, 1, a2=1, a3=E) + msg(R, 1, a2=24)
     + msg(N, 1) + msg(N, 1) + msg(N, 1))
case("d3_wire", "armed-clean-close",
     msg(H, 1) + msg(ST, 1, a2=0, a3=0xAA55) + msg(R, 1, a2=16)
     + msg(N, 1) + msg(N, 1) + msg(N, 1) + msg(N, 1))

# ── n1-vb-wire ───────────────────────────────────────────────────────
# VB1 frame: magic u32 0x00314256 | len u32 | class u16 | op u16 | tag u32 | payload
# classes: 0=CTL 1=FUNC 2=DATA ; CTL ops HELLO=1 HELLO_ACK=2 PING=3 PONG=4
#          BYE=5 ERR=6 ; FUNC ops EXPORT=1 EXPORT_ACK=2 ATTACH=3
#          ATTACH_ACK=4 FUNC_REQ=5 FUNC_RESP=6 FUNC_CLOSE=7 FUNC_CLOSE_ACK=8
VB_MAGIC = 0x00314256


def frame(cls, op, tag=1, payload=b"", magic=VB_MAGIC, declen=None):
    ln = len(payload) if declen is None else declen
    return struct.pack("<IIHHI", magic, ln, cls, op, tag) + payload


case("n1_vb_wire", "hello-session",
     frame(0, 1, 1, struct.pack("<HHI", 1, 1, 0)))
case("n1_vb_wire", "short-8", b"VB1\0ABCD")
case("n1_vb_wire", "bad-magic", frame(0, 1, 1, b"", magic=0xDEADBEEF))
case("n1_vb_wire", "oversize", frame(0, 1, 1, b"", declen=0x0001_0001))
case("n1_vb_wire", "unknown-class", frame(9, 0, 1))
case("n1_vb_wire", "unknown-op", frame(0, 0x99, 1))
case("n1_vb_wire", "short-payload", frame(0, 1, 1, b"\x01\x00\x01\x00"))
case("n1_vb_wire", "net-export",
     frame(0, 1, 1, struct.pack("<HHI", 1, 1, 0))
     + frame(0, 3, 2, struct.pack("<HH", 2, 3) + b"net"))
case("n1_vb_wire", "attach-wrong-dir",
     frame(0, 1, 1, struct.pack("<HHI", 1, 1, 0))
     + frame(0, 5, 3, struct.pack("<I", 1)))
case("n1_vb_wire", "twin-frames",
     frame(0, 1, 1, struct.pack("<HHI", 1, 1, 0))
     + frame(0, 12, 2, struct.pack("<Q", 0xCAFE)))
case("n1_vb_wire", "truncated-payload",
     struct.pack("<IIHHI", VB_MAGIC, 8, 0, 1, 1) + b"\x01\x00\x01\x00")
case("n1_vb_wire", "bye-closes",
     frame(0, 1, 1, struct.pack("<HHI", 1, 1, 0))
     + frame(0, 9, 9, struct.pack("<I", 0)))
case("n1_vb_wire", "garbage-tail",
     frame(0, 1, 1, struct.pack("<HHI", 1, 1, 0)) + b"\xde\xad\xbe\xef\x00\x11\x22")
case("n1_vb_wire", "connector-side",
     frame(0, 2, 1, struct.pack("<HHII", 1, 0, 0, 7))
     + frame(0, 4, 2, struct.pack("<I", 9))
     + frame(0, 5, 3, struct.pack("<I", 1))
     + frame(0, 13, 4, struct.pack("<Q", 7)))
case("n1_vb_wire", "max-len-partial",
     struct.pack("<IIHHI", VB_MAGIC, 0x10000, 2, 1, 5) + b"\xAA" * 32)
case("n1_vb_wire", "empty", b"")

# ── vsock-frames ─────────────────────────────────────────────────────
# record: q u8 | split u8 | fl u8 | len u16le | payload
# fl bit0 invert-WRITE, bit1 indirect-shell. hdr(): src,dst,sp,dp,len,ty,op,fl,ba,fc
HOST, GUEST = 2, 3


def vhdr(src=GUEST, dst=HOST, sp=7777, dp=1024, ln=0, ty=1, op=1, fl=0, ba=0, fc=0):
    return struct.pack("<QQIIIHHIII", src, dst, sp, dp, ln, ty, op, fl, ba, fc)


def rec(q, payload, split=0, fl=0):
    return struct.pack("<BBBH", q, split, fl, len(payload)) + payload


TX, RX, EV = 1, 0, 2
REQ, RESP, RST, SD, RW, CU, CR = 1, 2, 3, 4, 5, 6, 7

case("vsock_frames", "request", rec(TX, vhdr(op=REQ)))
case("vsock_frames", "request-dup",
     rec(TX, vhdr(op=REQ)) + rec(TX, vhdr(op=REQ)))
case("vsock_frames", "short-packet", rec(TX, vhdr(op=REQ)[:30]))
case("vsock_frames", "len-mismatch", rec(TX, vhdr(op=RW, ln=16)))
case("vsock_frames", "packet-too-large",
     rec(TX, vhdr(op=RW, ln=5000) + b"\x55" * 5000))
case("vsock_frames", "bad-dst-cid", rec(TX, vhdr(dst=9, op=REQ)))
case("vsock_frames", "bad-src-cid", rec(TX, vhdr(src=7, op=REQ)))
case("vsock_frames", "bad-port", rec(TX, vhdr(sp=0, op=REQ)))
case("vsock_frames", "bad-type", rec(TX, vhdr(ty=2, op=REQ)))
case("vsock_frames", "bad-op", rec(TX, vhdr(op=0)))
case("vsock_frames", "bad-flags", rec(TX, vhdr(op=REQ, fl=8)))
case("vsock_frames", "len-on-ctrl", rec(TX, vhdr(op=REQ, ln=4) + b"AAAA"))
case("vsock_frames", "rst-dead", rec(TX, vhdr(op=RST)))
case("vsock_frames", "tx-writable", rec(TX, vhdr(op=REQ), fl=1))
case("vsock_frames", "rx-not-writable",
     rec(RX, b"\x00" * 256, fl=1))
case("vsock_frames", "split-chain", rec(TX, vhdr(op=REQ), split=20))
case("vsock_frames", "indirect-tx", rec(TX, vhdr(op=REQ), fl=2))
case("vsock_frames", "event-park", rec(EV, b"\x00" * 64))
case("vsock_frames", "shutdown-then-rw",
     rec(TX, vhdr(op=REQ))
     + rec(TX, vhdr(op=SD, fl=3))
     + rec(TX, vhdr(op=RW, ln=8) + b"DATA1234"))
# Consume exactly to VSOCK_RX_CAP, then 1 byte over.
case("vsock_frames", "credit-exceeded",
     rec(TX, vhdr(op=REQ))
     + rec(TX, vhdr(op=RW, ln=4096) + b"\xAA" * 4096)
     + rec(TX, vhdr(op=RW, ln=1) + b"\xBB"))
case("vsock_frames", "conn-full",
     b"".join(rec(TX, vhdr(sp=7777 + i, op=REQ)) for i in range(10)))
case("vsock_frames", "rx-buf-then-req",
     rec(RX, b"\x00" * 2048) + rec(TX, vhdr(op=REQ)))
case("vsock_frames", "lifecycle",
     rec(RX, b"\x00" * 2048)
     + rec(TX, vhdr(op=REQ))
     + rec(TX, vhdr(op=RW, ln=8) + b"payload!")
     + rec(TX, vhdr(op=CR))
     + rec(TX, vhdr(op=SD, fl=3))
     + rec(TX, vhdr(op=RST)))

# ── virtq-desc ───────────────────────────────────────────────────────
# input: mode u8(bit7=indirect-not-negotiated for mode0) | head u16 | avail_idx u16 |
#        ndesc u8 | desc-image (16B each) | indirect-image (16B each, ≤0x1000)
# mode1: head field = queue size; then 3×u64 desc/avail/used (ndesc byte absent)
# mode2: head = event_idx, avail_idx = new_idx, ndesc = old_idx low byte? — see harness.
BUF, ITAB, RAM = 0x40000, 0x50000, 0x200000


def desc(addr, ln, fl, nxt):
    return struct.pack("<QIHH", addr, ln, fl, nxt)


F_NEXT, F_WRITE, F_IND = 1, 2, 4


def walk(head, aidx, descs, ind=None, withhold=False):
    b = struct.pack("<BHHB", 0x80 if withhold else 0, head, aidx, len(descs))
    b += b"".join(descs)
    if ind:
        b += b"".join(ind)
    return b


case("virtq_desc", "single", walk(0, 1, [desc(BUF, 64, 0, 0)]))
case("virtq_desc", "chain-2",
     walk(0, 1, [desc(BUF, 64, F_NEXT, 1), desc(BUF + 64, 64, F_WRITE, 0)]))
case("virtq_desc", "self-loop", walk(0, 1, [desc(BUF, 64, F_NEXT, 0)]))
case("virtq_desc", "loop-2",
     walk(0, 1, [desc(BUF, 64, F_NEXT, 1), desc(BUF, 64, F_NEXT, 0)]))
case("virtq_desc", "next-oob", walk(0, 1, [desc(BUF, 64, F_NEXT, 9)]))
case("virtq_desc", "head-oob", walk(9, 1, [desc(BUF, 64, 0, 0)]))
case("virtq_desc", "addr-wrap", walk(0, 1, [desc(0xFFFF_FFFF_FFFF_FFF8, 64, 0, 0)]))
case("virtq_desc", "addr-oob", walk(0, 1, [desc(RAM - 8, 64, 0, 0)]))
case("virtq_desc", "bad-flags", walk(0, 1, [desc(BUF, 64, 0x10, 0)]))
case("virtq_desc", "chain-8-cyclic",
     walk(0, 1, [desc(BUF + 16 * i, 16, F_NEXT, (i + 1) % 8) for i in range(8)]))
case("virtq_desc", "indirect-ok",
     walk(0, 1, [desc(ITAB, 32, F_IND, 0)],
          ind=[desc(BUF, 64, F_NEXT, 1), desc(BUF + 64, 64, F_WRITE, 0)]))
case("virtq_desc", "indirect-not-neg",
     walk(0, 1, [desc(ITAB, 32, F_IND, 0)], withhold=True,
          ind=[desc(BUF, 64, 0, 0), desc(BUF, 64, 0, 0)]))
case("virtq_desc", "indirect-next-set",
     walk(0, 1, [desc(ITAB, 32, F_IND | F_NEXT, 0)]))
case("virtq_desc", "indirect-len-zero", walk(0, 1, [desc(ITAB, 0, F_IND, 0)]))
case("virtq_desc", "indirect-len-odd", walk(0, 1, [desc(ITAB, 17, F_IND, 0)]))
case("virtq_desc", "indirect-addr-mis", walk(0, 1, [desc(ITAB + 4, 32, F_IND, 0)]))
case("virtq_desc", "indirect-table-oob", walk(0, 1, [desc(RAM, 16, F_IND, 0)]))
case("virtq_desc", "indirect-nested",
     walk(0, 1, [desc(ITAB, 32, F_IND, 0)],
          ind=[desc(ITAB + 0x100, 32, F_IND, 0), desc(BUF, 64, 0, 0)]))
case("virtq_desc", "indirect-3-entries",
     walk(0, 1, [desc(ITAB, 48, F_IND, 0)],
          ind=[desc(BUF, 30000, F_NEXT, 1), desc(BUF, 30000, F_NEXT, 2),
               desc(BUF, 30000, 0, 0)]))
# len > remaining RAM: addr+len range check fires (TotalBytesOverflow
# needs >2^32 total bytes — unreachable through in-RAM descriptor
# tables; see README coverage note).
case("virtq_desc", "len-wrap",
     walk(0, 1, [desc(BUF, 0xFFFF_FFFF, F_NEXT, 1),
                 desc(BUF, 0xFFFF_FFFF, 0, 0)]))
case("virtq_desc", "avail-idx-jump", walk(0, 9, [desc(BUF, 64, 0, 0)]))
case("virtq_desc", "avail-slot-oob",
     walk(7, 1, [desc(BUF, 64, 0, 0)]))  # head=7 oob? no—in-range head, ring slot carries it


def layout(size, d, a, u, mode=1):
    return struct.pack("<BH", mode, size) + struct.pack("<QQQ", d, a, u)


G0 = (0x10000, 0x12000, 0x14000)
case("virtq_desc", "layout-ok", layout(8, *G0))
case("virtq_desc", "layout-size-bad", layout(3, *G0))
case("virtq_desc", "layout-nonpow2", layout(12, *G0))
case("virtq_desc", "layout-misaligned", layout(8, 0x10008, 0x12000, 0x14000))
case("virtq_desc", "layout-overlap", layout(8, 0x10000, 0x10010, 0x14000))
case("virtq_desc", "layout-oor", layout(8, 0x10000, 0x12000, 0x1FFFC0))
case("virtq_desc", "layout-wrap", layout(8, 0xFFFF_FFFF_FFFF_F000, 0x12000, 0x14000))


def event(ev, new, old):
    return struct.pack("<BHHH", 2, ev, new, old)


case("virtq_desc", "event-basic", event(5, 7, 3))
case("virtq_desc", "event-wrap", event(0xFFFE, 2, 0xFFFD))
case("virtq_desc", "event-none", event(7, 5, 5))
case("virtq_desc", "event-edge", event(3, 7, 3))

# ── pci-cfg-write ────────────────────────────────────────────────────
# input: declsel u8 | image 256B | records {off u16,size u8,pad u8,value u32}×8
# declsel[2:0] = bar preset; bit3 refuse_command; bit4 refuse_msix


def img256(bars=(0x1000, 0, 0, 0, 0, 0), rom=0, cap_ptr=0, caps=None):
    img = bytearray(256)
    img[0:2] = struct.pack("<H", 0x1AF4)
    img[2:4] = struct.pack("<H", 0x1041)
    for i, b in enumerate(bars):
        img[0x10 + 4 * i:0x14 + 4 * i] = struct.pack("<I", b)
    img[0x30:0x34] = struct.pack("<I", rom)
    img[0x34] = cap_ptr
    img[0x3C] = 0xFE
    img[0x3D] = 1
    for off, blob in (caps or {}).items():
        img[off:off + len(blob)] = blob
    return bytes(img)


def wr(off, size, val):
    return struct.pack("<HBBI", off, size, 0, val)


def pcase(name, declsel, img, writes):
    case("pci_cfg_write", name, bytes([declsel]) + img + b"".join(writes))


# MSI cap (0x05): ctrl u16|next u8|id u8 | msg_addr u32 | data u16  (14B? use 16)
def msi_cap(next_):
    return bytes([0x05, next_, 0, 0xC0]) + bytes(12)


def msix_cap(next_):
    return bytes([0x11, next_]) + bytes(10)


pcase("mem32-bars", 1, img256(bars=(0x1000,)), [wr(0x10, 4, 0x0000_2000)])
pcase("capchain-msi-msix", 2,
      img256(bars=(0x1000, 0x2000), cap_ptr=0x40,
             caps={0x40: msi_cap(0x50), 0x50: msix_cap(0x00)}),
      [wr(0x40, 2, 0x0080), wr(0x44, 4, 0xFEE0_0000), wr(0x48, 2, 0x00AB),
       wr(0x52, 2, 0x8000), wr(0x54, 4, 0xAAAA_5555)])
pcase("bad-sizes", 1, img256(bars=(0x1000,)),
      [wr(0x04, 3, 0), wr(0x10, 1, 0), wr(0x10, 8, 0), wr(0x10, 0, 0)])
pcase("misaligned", 1, img256(bars=(0x1000,)),
      [wr(0x13, 4, 0), wr(0x05, 2, 0), wr(0x11, 1, 0)])
pcase("bar-io", 0, img256(bars=(0x1001,)), [wr(0x10, 4, 0x0000_C040)])
pcase("bar64", 2, img256(bars=(0x1004, 0x2000)),
      [wr(0x10, 4, 0x0000_4000 | 0x4), wr(0x14, 4, 0x1)])
pcase("rom-row", 2, img256(bars=(0x1000, 0x2000), rom=0x0000_8000),
      [wr(0x30, 4, 0x0000_9001), wr(0x30, 4, 0xFFFF_FFFF), wr(0x30, 1, 0)])
pcase("cap-loop", 1, img256(bars=(0x1000,), cap_ptr=0x40,
                            caps={0x40: bytes([0x05, 0x40]) + bytes(14)}),
      [wr(0x40, 2, 0x0080)])
# 20 caps at 4-byte stride (> CAP_RECORD_MAX=16) -> walk truncates
_pcaps = {0x40 + 4 * i: bytes([0x05, 0x44 + 4 * i if i < 19 else 0]) + bytes(14)
          for i in range(20)}
pcase("cap-runaway", 1, img256(bars=(0x1000,), cap_ptr=0x40, caps=_pcaps),
      [wr(0x3C, 4, 1)])
pcase("cap-below-40", 1, img256(bars=(0x1000,), cap_ptr=0x20), [wr(0x04, 2, 0)])
pcase("command-door-refused", 1 | 0x08, img256(bars=(0x1000,)),
      [wr(0x04, 2, 0x0003), wr(0x04, 2, 0x0407)])
pcase("msix-door-refused", 2 | 0x10,
      img256(bars=(0x1000, 0x2000), cap_ptr=0x50, caps={0x50: msix_cap(0)}),
      [wr(0x52, 2, 0x8000), wr(0x52, 2, 0x4000)])
pcase("excised-bar", 0, img256(bars=(0x1000, 0x2000)),
      [wr(0x10, 4, 0x0000_8000), wr(0x14, 4, 0x0000_9000)])
pcase("oob-writes", 1, img256(bars=(0x1000,)),
      [wr(0xFF, 4, 0), wr(0xFE, 4, 0), wr(0x100, 1, 0), wr(0x04, 2, 0x0003)])
pcase("vendor-readonly", 1, img256(bars=(0x1000,)),
      [wr(0x00, 4, 0xDEAD_BEEF), wr(0x0C, 1, 0xFF), wr(0x3C, 1, 0xAB)])


def main():
    for h, cases in CASES.items():
        d = os.path.join(ROOT, h.replace("_", "-"))
        os.makedirs(d, exist_ok=True)
        for i, (name, data, _) in enumerate(cases):
            fn = os.path.join(d, f"{i + 1:03d}-{name}.hex")
            hexs = data.hex()
            lines = []
            for off in range(0, len(data), 8):
                lines.append(" ".join(hexs[2 * j:2 * j + 2]
                                      for j in range(off, min(off + 8, len(data)))))
            with open(fn, "w") as f:
                f.write(f"# {h}/{name}\n" + "\n".join(lines) + "\n")
        print(f"{h}: {len(cases)} cases")


if __name__ == "__main__":
    main()
