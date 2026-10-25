#!/usr/bin/env python3
"""Deterministic seed corpus for tools/fuzz targets.

    python3 tools/fuzz/seeds/gen_seeds.py   # writes tools/fuzz/corpus/<target>/seed-*

kernel_elf inputs are 1 config byte (fault injection: 0 = none) + an ELF64
image; vrd1fs inputs follow targets::vrd1fs's byte script; d1_lookup inputs
are a 512-byte superblock + a name.
"""
import os
import struct

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "corpus")

PT_LOAD, PF_X, PF_W, PF_R = 1, 1, 2, 4


def elf(segs, entry=0x401000, phentsize=56, extra=b"", phoff=64):
    """segs: list of (p_type, flags, offset, vaddr, filesz, memsz)."""
    eh = bytearray(64)
    eh[0:4] = b"\x7fELF"
    eh[4], eh[5], eh[6] = 2, 1, 1
    struct.pack_into("<HHIQQQIHHHHHH", eh, 16, 2, 0x3E, 1, entry, phoff, 0, 0,
                     64, phentsize, len(segs), 64, 0, 0)
    ph = bytearray()
    for (t, f, off, va, fs, ms) in segs:
        e = bytearray(phentsize)
        struct.pack_into("<IIQQQQQQ", e, 0, t, f, off, va, va, fs, ms, 0x1000)
        ph += e
    img = bytearray(eh) + ph
    if phoff != 64:
        img = bytearray(eh) + bytearray(max(0, phoff - 64)) + ph
    return bytes(img) + extra


def body(n, seed):
    return bytes((seed + i * 13) & 0xFF for i in range(n))


def kernel_elf_seeds():
    hdr_len = 64 + 56 * 3
    data = body(600, 7)
    s = []
    # text + data + bss, the shape of every user binary
    s.append(elf([(PT_LOAD, PF_R | PF_X, 0, 0x401000, 300, 300),
                  (PT_LOAD, PF_R | PF_W, 300, 0x402000 + 300 % 4096, 200, 9000),
                  (6, PF_R, 64, 0x400040, 56, 56)], extra=data))
    # two segments sharing one page (R + RX merge, legal)
    s.append(elf([(PT_LOAD, PF_R, 0, 0x400000, 120, 120),
                  (PT_LOAD, PF_R | PF_X, 120, 0x400000 + 120, 200, 200)], extra=data))
    # unaligned vaddr crossing a page boundary, filesz < memsz
    s.append(elf([(PT_LOAD, PF_R | PF_W, 64, 0x500ff0, 400, 5000)], entry=0x500ff0, extra=data))
    # RX segment followed by RW in a different page
    s.append(elf([(PT_LOAD, PF_R | PF_X, 0, 0x600000, 512, 512),
                  (PT_LOAD, PF_R | PF_W, 0, 0x601000, 0, 4096)], entry=0x600010, extra=data))
    # no program headers
    s.append(elf([], entry=0x401000))
    # big phentsize
    s.append(elf([(PT_LOAD, PF_R, 0, 0x700000, 100, 100)], entry=0x700000, phentsize=64, extra=data))
    # zero-memsz load + non-load
    s.append(elf([(PT_LOAD, PF_R, 0, 0, 0, 0), (PT_LOAD, PF_R | PF_X, 0, 0x401000, 64, 64)], extra=data))
    # near the canonical top
    s.append(elf([(PT_LOAD, PF_R | PF_W, 0, 0x7FFF_FFFF_E000, 64, 0x2000)], entry=0x7FFF_FFFF_E000, extra=data))
    out = [b"\x00" + x for x in s]
    # fault-injection variants
    out += [bytes([1 | (2 << 2)]) + s[0], bytes([2 | (1 << 2)]) + s[1], bytes([2]) + s[0]]
    return out


def sb(entries, mask=0, total=0, count=None):
    s = bytearray(512)
    s[0:8] = b"VRD1FS\0\0"
    struct.pack_into("<II", s, 8, len(entries) if count is None else count, mask)
    for i, (name, lba, ln) in enumerate(entries):
        b = 16 + i * 80
        s[b:b + len(name)] = name
        struct.pack_into("<QQ", s, b + 64, lba, ln)
    struct.pack_into("<Q", s, 496, total)
    return bytes(s)


def vrd1fs_seeds():
    out = []
    # structured image: count=3, mask 0b101, then op scripts
    structured = bytes([0x00, 0x03, 0x05]) + bytes([1, 0, 0x30, 0x01, 0, 2, 0, 0x00, 0x02, 0, 3, 0, 0x10, 0x00, 0])
    ops = [
        bytes([6, 0, 2, 7, 0, 0x00, 0x02, 8, 0, 0x40, 0x00, 0x33, 7, 0, 0x00, 0x04]),  # open/read/write
        bytes([0, 1, 1, 0, 1, 0x00, 0x04, 0, 1, 2, 3, 1, 0x01, 0x05, 13]),            # create/remount
        bytes([2, 0, 5, 9, 9, 3, 0, 40, 2, 13]),                                         # append/rewrite
        bytes([4, 0, 2, 1, 5, 2, 4, 13, 1, 0, 13]),                                      # rename/over/delete
        bytes([12, 0, 9, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 10, 0, 11, 0]),                  # stat/seek/close
    ]
    for o in ops:
        out.append(structured + bytes([0x61]) + o)
    # raw images (cfg bit0)
    raw = [
        sb([(b"hello.txt", 1, 50), (b"multisector.bin", 2, 768), (b"w.bin", 4, 1024)], mask=0b100, total=40),
        sb([(b"a", 1, 0), (b"b", 1, 0)]),
        sb([(b"x" * 64, 3, 2048)], mask=1),
        sb([], total=0),
        sb([(b"a", 1, 10)], count=7),
    ]
    for r in raw:
        out.append(bytes([0x01]) + r + bytes([0x61]) + ops[0] + ops[1])
    # fault-injection variants
    out.append(bytes([0x04 | 0x00, 0x03, 0x07]) + structured[3:] + bytes([0x61, 5]) + ops[1] + ops[2])
    out.append(bytes([0x02, 0x02, 0x03]) + structured[3:] + bytes([0x61, 9]) + ops[0])
    return out


def d1_lookup_seeds():
    return [
        sb([(b"hello.txt", 1, 50), (b"multisector.bin", 2, 768)]) + b"multisector.bin",
        sb([(b"a", 1, 1)], count=7) + b"a",
        sb([(b"z" * 64, 9, 9)]) + b"z" * 64,
        sb([]) + b"",
    ]


def write(target, seeds):
    d = os.path.join(OUT, target)
    os.makedirs(d, exist_ok=True)
    for i, s in enumerate(seeds):
        with open(os.path.join(d, "seed-%02d" % i), "wb") as f:
            f.write(s)


if __name__ == "__main__":
    write("kernel_elf", kernel_elf_seeds())
    write("vrd1fs", vrd1fs_seeds())
    write("d1_lookup", d1_lookup_seeds())
