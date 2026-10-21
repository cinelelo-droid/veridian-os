import socket, time

HOST, PORT = "127.0.0.1", 49210
s = socket.create_connection((HOST, PORT), timeout=10)
s.settimeout(0.5)

def pump(dur):
    out = b""
    end = time.time() + dur
    while time.time() < end:
        try:
            d = s.recv(65536)
            if not d:
                break
            out += d
        except socket.timeout:
            pass
    return out

def send(cmd, wait=4.0, label=""):
    s.sendall(cmd)
    r = pump(wait)
    print(f"=== {label or cmd!r} ({len(r)}B)")
    print(repr(r))
    return r

# initial prompt may be pending
print("drain:", repr(pump(2.0))[:200])

send(b"dmesg -c\n", 4.0, "dmesg -c")
send(b"echo SMALL\n", 4.0, "echo SMALL")
# a burst >128B through echo: 'echo ' + 200 chars -> ~220B response
send(b"echo " + b"X" * 200 + b"\n", 6.0, "echo X*200")
send(b"dmesg\n", 8.0, "dmesg #1")
send(b"dmesg\n", 8.0, "dmesg #2")
send(b"help dmesg\n", 4.0, "help dmesg")
s.close()
