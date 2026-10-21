import socket, time

HOST, PORT = "127.0.0.1", 49210
s = socket.create_connection((HOST, PORT), timeout=10)
s.settimeout(0.2)

t0 = time.time()
def ts():
    return time.time() - t0

buf = b""
# drain pending
end = ts() + 3
while ts() < end:
    try:
        d = s.recv(65536)
        if not d: break
        buf += d
    except socket.timeout:
        pass
print(f"[{ts():6.1f}] drained {len(buf)}B"); buf = b""

s.sendall(b"dmesg\n")
sent = ts()
marks = {}
end = ts() + 150
while ts() < end:
    try:
        d = s.recv(65536)
        if not d: break
        buf += d
        if b"dmesg: last" in buf and "trailer" not in marks:
            marks["trailer"] = ts() - sent
        if buf.rstrip().endswith(b"veridian>") and "prompt" not in marks:
            marks["prompt"] = ts() - sent
    except socket.timeout:
        pass
    if "prompt" in marks:
        break
print(f"[{ts():6.1f}] total received {len(buf)}B")
for k, v in marks.items():
    print(f"  {k}: +{v:.1f}s")
print("tail:", repr(buf[-200:]))
s.close()
