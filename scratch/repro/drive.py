import socket, time, sys

HOST, PORT = "127.0.0.1", 49210
s = socket.create_connection((HOST, PORT), timeout=10)
s.settimeout(0.5)
buf = b""
t0 = time.time()

def pump(dur):
    global buf
    end = time.time() + dur
    while time.time() < end:
        try:
            d = s.recv(65536)
            if not d:
                break
            buf += d
        except socket.timeout:
            pass

# wait for shell banner/prompt (vision_agent boot ~35s under TCG)
while time.time() - t0 < 120 and b"veridian> " not in buf:
    pump(0.5)
print("SHELL UP @", round(time.time() - t0, 1), "buflen", len(buf))
buf = b""

# settle a moment, then a trivial command
pump(2.0)
s.sendall(b"ver\n")
pump(3.0)
print("AFTER ver:", repr(buf[-200:]))
buf = b""

s.sendall(b"dmesg\n")
# observe for 90s, printing growth checkpoints
last = 0
for i in range(18):
    pump(5.0)
    grown = len(buf) - last
    last = len(buf)
    print(f"t+{(i+1)*5:3d}s  +{grown:4d}B  total={len(buf)}")
    if i in (0, 5, 11, 17):
        print("   tail:", repr(buf[-160:]))
s.close()
print("FINAL TAIL:", repr(buf[-500:]))
