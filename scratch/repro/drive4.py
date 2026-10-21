import socket, time

HOST, PORT = "127.0.0.1", 49210
s = socket.create_connection((HOST, PORT), timeout=10)
s.settimeout(0.2)

t0 = time.time()
def ts():
    return time.time() - t0

buf = b""
end = ts() + 3
while ts() < end:
    try:
        d = s.recv(65536)
        if not d: break
        buf += d
    except socket.timeout:
        pass
print(f"[{ts():6.1f}] drained {len(buf)}B")
print("drain-tail:", repr(buf[-300:]))
buf = b""

s.sendall(b"dmesg -c\n")   # bookmark: shrink the next dmesg's ring to near-zero
sent = ts()
marks = {}
end = ts() + 120
while ts() < end:
    try:
        d = s.recv(65536)
        if not d: break
        buf += d
        for key in (b"dmesg: cleared", b"dmesg: last"):
            if key in buf and key.decode() not in marks:
                marks[key.decode()] = ts() - sent
        if b"dmesg: cleared" in buf and buf.rstrip().endswith(b"veridian>"):
            marks["final-prompt"] = ts() - sent
            break
    except socket.timeout:
        pass
print(f"[{ts():6.1f}] dmesg -c: {len(buf)}B -> {marks}")
buf = b""

s.sendall(b"dmesg\n")
sent = ts()
marks = {}
end = ts() + 120
while ts() < end:
    try:
        d = s.recv(65536)
        if not d: break
        buf += d
        if b"dmesg: last" in buf and "trailer" not in marks:
            marks["trailer"] = ts() - sent
        if b"dmesg: last" in buf and buf.rstrip().endswith(b"veridian>"):
            marks["final-prompt"] = ts() - sent
            break
    except socket.timeout:
        pass
print(f"[{ts():6.1f}] dmesg: {len(buf)}B -> {marks}")
print("tail:", repr(buf[-200:]))
s.close()
