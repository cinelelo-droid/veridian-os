#!/usr/bin/env python3
"""rev-w25-mincore hostile re-probe of every host-probe.log verdict
on 6.8.0-1061-aws (this box's kernel -- the same one the lane
probed). ctypes mincore + raw mmap for the PROT_READ vec door."""
import ctypes, mmap, os
libc = ctypes.CDLL(None, use_errno=True)
libc.mmap.restype = ctypes.c_void_p
libc.mmap.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_long]
PG = 4096
NPG = 8
PROT_READ, PROT_WRITE = 1, 2
MAP_PRIVATE, MAP_ANON = 2, 0x20

def mcv(addr, length, npg=NPG):
    vec = (ctypes.c_ubyte * npg)()
    ctypes.set_errno(0)
    rc = libc.mincore(ctypes.c_ulong(addr), ctypes.c_ulong(length), vec)
    return rc, ctypes.get_errno(), bytes(vec).hex()

def mcp(addr, length, vecptr):
    ctypes.set_errno(0)
    rc = libc.mincore(ctypes.c_ulong(addr), ctypes.c_ulong(length), ctypes.c_void_p(vecptr))
    return rc, ctypes.get_errno()

print("uname:", os.uname().release)
# tmpfs sparse fixture (/dev/shm = tmpfs, same shmem semantics
# as the guest's initramfs rootfs)
path = "/dev/shm/w25mc_rev_probe.f"
try: os.unlink(path)
except FileNotFoundError: pass
fd = os.open(path, os.O_RDWR | os.O_CREAT | os.O_TRUNC, 0o600)
w = os.write(fd, b"K" * PG) + os.write(fd, b"K" * PG)
os.ftruncate(fd, NPG * PG)
m = mmap.mmap(fd, NPG * PG, flags=mmap.MAP_SHARED,
              prot=mmap.PROT_READ | mmap.PROT_WRITE)
addr = ctypes.addressof(ctypes.c_char.from_buffer(m))
print("tmpfs sparse fresh MAP_SHARED  ", mcv(addr, NPG*PG))
rb = os.pread(fd, PG, 2*PG)
print("pread hole p2 ->", len(rb), "bytes")
print("tmpfs after read() page        ", mcv(addr, NPG*PG))
b3 = m[3*PG]
print("map read-fault hole p3 ->", b3)
print("tmpfs after read-fault hole p3 ", mcv(addr, NPG*PG))
m[2*PG] = 0x58; m[3*PG] = 0x59
print("tmpfs after write-touch 2,3    ", mcv(addr, NPG*PG))
m.close()
# partial munmap + straddle requery + surviving half
f = libc.mmap(None, NPG*PG, PROT_READ|PROT_WRITE, MAP_PRIVATE|MAP_ANON, -1, 0)
libc.munmap(ctypes.c_void_p(f + 4*PG), 4*PG)
vecbuf = libc.mmap(None, PG, PROT_READ|PROT_WRITE, MAP_PRIVATE|MAP_ANON, -1, 0)
print("requery across munmap edge     ", mcp(f, NPG*PG, vecbuf))
print("surviving first half           ", mcp(f, 4*PG, vecbuf))
# anon private map: untouched / touched
a = mmap.mmap(-1, NPG * PG)
aa = ctypes.addressof(ctypes.c_char.from_buffer(a))
print("anon untouched                 ", mcv(aa, NPG*PG))
for p in (0,2,4,6): a[p*PG] = 1
print("anon touch 0,2,4,6             ", mcv(aa, NPG*PG))
for p in (1,3,5,7): a[p*PG] = 1
print("anon all touched               ", mcv(aa, NPG*PG))
a.close()
# refusal taxonomy
b = mmap.mmap(-1, PG)
ba = ctypes.addressof(ctypes.c_char.from_buffer(b))
print("unaligned addr (a+1)           ", mcp(ba+1, PG, vecbuf))
h = libc.mmap(None, 4*PG, PROT_READ|PROT_WRITE, MAP_PRIVATE|MAP_ANON, -1, 0)
libc.munmap(ctypes.c_void_p(h), 4*PG)
print("never-mapped hole              ", mcp(h, PG, vecbuf))
print("huge len wrap (start+len wraps)", mcp(h, 0xFFFFFFFFFFFFFFFF - (PG-1), vecbuf))
print("huge len -1                    ", mcp(h, 0xFFFFFFFFFFFFFFFF, vecbuf))
print("len 0                          ", mcp(ba, 0, vecbuf))
r = libc.mmap(None, PG, PROT_READ, MAP_PRIVATE|MAP_ANON, -1, 0)
print("vec in PROT_READ map           ", mcp(ba, PG, r))
hv = libc.mmap(None, PG, PROT_READ|PROT_WRITE, MAP_PRIVATE|MAP_ANON, -1, 0)
libc.munmap(ctypes.c_void_p(hv), PG)
print("vec into unmapped hole         ", mcp(ba, PG, hv))
print("straddle map end (adjacent vma)", mcp(ba, 2*PG, vecbuf))
print("sane single page               ", mcv(ba, PG, 1))
b.close()
os.close(fd); os.unlink(path)
