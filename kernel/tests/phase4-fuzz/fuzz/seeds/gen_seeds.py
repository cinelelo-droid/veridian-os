#!/usr/bin/env python3
"""Deterministic well-formed seeds for the phase4 virtio fuzz targets.

Writes into ../corpus/<target>/seed-*.bin. Layouts are documented at the top
of each fuzz_targets/<target>.rs. Re-run after changing a layout.
"""
import os, struct

HERE = os.path.dirname(os.path.abspath(__file__))
CORPUS = os.path.join(HERE, "..", "corpus")

def put(target, name, data):
    d = os.path.join(CORPUS, target)
    os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, "seed-" + name + ".bin"), "wb") as f:
        f.write(data)

# ── virtio_queue_fuzz ────────────────────────────────────────────────────
NEXT, WRITE, INDIRECT = 1, 2, 4
def desc(addr, ln, flags, nxt):
    return struct.pack("<QIHH", addr, ln, flags, nxt)

def ctrl(qlog_byte=0, flags=0, maxd=0, maxb=0, avail_idx=1, heads=(0,)*8, ops=0xFF):
    h = list(heads) + [0] * (8 - len(heads))
    return bytes([qlog_byte, flags, maxd]) + struct.pack("<HH", maxb, avail_idx) + bytes(h[:8]) + bytes([ops])

# readable -> writable two-descriptor chain at head 0, published once
img = desc(0x2000, 16, NEXT, 1) + desc(0x2100, 64, WRITE, 0)
put("virtio_queue_fuzz", "two-desc", ctrl() + img)
# three heads published, each a single descriptor
img = desc(0x2000, 8, 0, 0) + desc(0x2200, 32, WRITE, 0) + desc(0x2400, 4, NEXT | WRITE, 3) + desc(0x2500, 4, WRITE, 0)
put("virtio_queue_fuzz", "three-heads", ctrl(avail_idx=3, heads=(0, 1, 2)) + img)
# indirect table at 0x2800 (two entries), image padded to reach it
img = desc(0x2800, 32, INDIRECT, 0)
pad = bytes(0x2800 - len(img))
table = desc(0x2000, 16, NEXT, 1) + desc(0x2100, 16, WRITE, 0)
put("virtio_queue_fuzz", "indirect", ctrl() + img + pad + table)
# event-idx + abort path, queue size 256
put("virtio_queue_fuzz", "evidx-abort", ctrl(qlog_byte=5, flags=2, avail_idx=1, ops=0) + desc(0x2000, 8, WRITE, 0))

# ── virtio_transport_fuzz ────────────────────────────────────────────────
def vcap(next_ptr, cfg_type, bar, off, ln, extra=b""):
    body = bytes([0x09, next_ptr, 16 + len(extra), cfg_type, bar, 0, 0, 0]) + struct.pack("<II", off, ln) + extra
    return body

cfg = bytearray(256)
struct.pack_into("<HH", cfg, 0, 0x1AF4, 0x1041)
struct.pack_into("<H", cfg, 6, 1 << 4)         # status: capabilities list
cfg[0x34] = 0x40
cfg[0x40:0x50] = vcap(0x54, 1, 4, 0x0000, 0x38)
cfg[0x54:0x68] = vcap(0x68, 2, 4, 0x3000, 0x1000, struct.pack("<I", 4))
cfg[0x68:0x78] = vcap(0x78, 3, 4, 0x1000, 0x1)
cfg[0x78:0x88] = vcap(0x88, 4, 4, 0x2000, 0x100)
cfg[0x88:0x94] = bytes([0x11, 0x00]) + struct.pack("<HII", 0x0002, 0x0000_0001, 0x0000_0801)
facts = struct.pack("<HHHQ", 2, 256, 1, 0x4000)
facts += struct.pack("<QQQQQ", 0, 8, 0x1000_0000, 0x1000_0080, 0x1000_0100)
facts += struct.pack("<H", 0) + struct.pack("<Q", 0) + bytes([1]) + struct.pack("<QHQ", 0x1000, 0, 0x1000)
put("virtio_transport_fuzz", "net-full", bytes(cfg) + facts)
# divergent notify BAR (single-grant rule) + pre-armed queue 0
c2 = bytearray(cfg); c2[0x54 + 4] = 2
put("virtio_transport_fuzz", "divergent-bar", bytes(c2) + facts)
f3 = bytearray(facts); struct.pack_into("<H", f3, 54, 1)
put("virtio_transport_fuzz", "prearmed", bytes(cfg) + bytes(f3))

# ── virtio_net_rx_fuzz ───────────────────────────────────────────────────
def csum(b):
    if len(b) % 2: b += b"\0"
    s = sum(struct.unpack("!%dH" % (len(b) // 2), b))
    while s >> 16: s = (s & 0xFFFF) + (s >> 16)
    return (~s) & 0xFFFF

MAC = bytes([0x52, 0x54, 0, 0x12, 0x34, 0x56]); GW = bytes([0x52, 0x55, 10, 0, 2, 2])
def ipv4(src, dst, proto, payload, ttl=64):
    h = bytearray(struct.pack("!BBHHHBBH4s4s", 0x45, 0, 20 + len(payload), 0, 0, ttl, proto, 0, bytes(src), bytes(dst)))
    struct.pack_into("!H", h, 10, csum(bytes(h)))
    return bytes(h) + payload
def eth(t, payload):
    return MAC + GW + struct.pack("!H", t) + payload
def rx(frame, buf_id=0):
    hdr = bytes(12)
    return struct.pack("<II", buf_id, len(hdr) + len(frame)) + hdr + frame

arp = struct.pack("!HHBBH", 1, 0x0800, 6, 4, 2) + GW + bytes([10, 0, 2, 2]) + MAC + bytes([10, 0, 2, 15])
put("virtio_net_rx_fuzz", "arp-reply", rx(eth(0x0806, arp)))

bootp = bytearray(236)
bootp[0] = 2; struct.pack_into("!I", bootp, 4, 0x3903F326)
bootp[16:20] = bytes([10, 0, 2, 15]); bootp[20:24] = bytes([10, 0, 2, 2])
opts = bytes([99, 130, 83, 99, 53, 1, 2, 3, 4, 10, 0, 2, 2, 0, 255])
udp_payload = bytes(bootp) + opts
udp = struct.pack("!HHHH", 67, 68, 8 + len(udp_payload), 0) + udp_payload
put("virtio_net_rx_fuzz", "dhcp-offer", rx(eth(0x0800, ipv4([10, 0, 2, 2], [255] * 4, 17, udp)), 1))

icmp = bytearray(struct.pack("!BBHHH", 0, 0, 0, 0x5608, 1) + bytes(range(0x10, 0x30)))
struct.pack_into("!H", icmp, 2, csum(bytes(icmp)))
put("virtio_net_rx_fuzz", "icmp-reply", rx(eth(0x0800, ipv4([10, 0, 2, 2], [10, 0, 2, 15], 1, bytes(icmp))), 2))

qname = b"\x07example\x03com\x00"
dns = struct.pack("!HHHHHH", 0x5308, 0x8180, 1, 2, 0, 0) + qname + struct.pack("!HH", 1, 1)
dns += b"\xc0\x0c" + struct.pack("!HHIH", 5, 1, 60, 2) + b"\xc0\x0c"            # CNAME (skipped)
dns += b"\xc0\x0c" + struct.pack("!HHIH", 1, 1, 60, 4) + bytes([93, 184, 215, 14])
udp = struct.pack("!HHHH", 53, 49152, 8 + len(dns), 0) + dns                   # csum 0 = absent
put("virtio_net_rx_fuzz", "dns-answer", rx(eth(0x0800, ipv4([10, 0, 2, 3], [10, 0, 2, 15], 17, udp)), 3))
# id that only passes a u16-truncated check (regression for net_boot rx id)
put("virtio_net_rx_fuzz", "rx-id-0x10000", rx(eth(0x0806, arp), 0x1_0000))
print("seeds written")
