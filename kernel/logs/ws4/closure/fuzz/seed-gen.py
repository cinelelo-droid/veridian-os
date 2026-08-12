import struct, sys
def madt(entries, checksum_delta=0):
    hdr_len = 44
    body = b"".join(entries)
    total = hdr_len + len(body)
    hdr = bytearray(hdr_len)
    hdr[0:4] = b"APIC"
    struct.pack_into("<I", hdr, 4, total)
    hdr[8] = 1  # revision
    struct.pack_into("<I", hdr, 24, 0xFEE00000)  # local APIC address
    struct.pack_into("<I", hdr, 28, 1)           # PC-AT compatibility flag
    def lapic(uid, apic, flags):
        e = bytearray(8); e[0]=0; e[1]=8; e[2]=uid; e[3]=apic
        struct.pack_into("<I", e, 4, flags); return bytes(e)
    full = bytes(hdr) + body + entries_dummy  # placeholder never used
    return hdr, [lapic, body]
# simpler: build with entries known
def build(entries):
    hdr_len = 44
    body = b"".join(e for e in entries)
    total = hdr_len + len(body)
    hdr = bytearray(hdr_len)
    hdr[0:4] = b"APIC"
    struct.pack_into("<I", hdr, 4, total)
    hdr[8] = 1
    struct.pack_into("<I", hdr, 24, 0xFEE00000)
    struct.pack_into("<I", hdr, 28, 1)
    return bytes(hdr)+body
def lapic(uid, apic, flags):
    e = bytearray(8); e[0]=0; e[1]=8; e[2]=uid & 0xff; e[3]=apic & 0xff
    struct.pack_into("<I", e, 4, flags); return bytes(e)
def fix_checksum(t):
    t = bytearray(t)
    s = sum(t) % 256
    # header checksum byte offset 9; adjust so total % 256 == 0
    t[9] = (t[9] - s) % 256
    assert sum(t) % 256 == 0
    return bytes(t)
one = lapic(0,0,1)                      # enabled
four = b"".join(lapic(i,i,1) for i in range(4))
open(sys.argv[1],"wb").write(fix_checksum(build([one])))          # valid-1cpu
open(sys.argv[2],"wb").write(fix_checksum(build([four])))         # valid-4cpu
bad = bytearray(fix_checksum(build([one]))); bad[9]=(bad[9]+1)%256; open(sys.argv[3],"wb").write(bytes(bad))  # bad-checksum
print("seeds written:", sys.argv[1], sys.argv[2], sys.argv[3])
