#!/usr/bin/env python3
# lane04-timer-session3.py — fast guest-timer evidence over COM2.
import socket, sys, time, re
sock_path = sys.argv[1]; out_path = sys.argv[2]
deadline = time.time() + (float(sys.argv[3]) if len(sys.argv) > 3 else 250.0)
tx = open(out_path, "wb")
def stamp(msg):
    line = f"[{time.time():.3f}] {msg}\n"
    tx.write(line.encode()); tx.flush(); sys.stderr.write(line); sys.stderr.flush()
sock = None
while time.time() < deadline:
    try:
        sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM); sock.connect(sock_path); break
    except OSError:
        if sock: sock.close()
        sock = None; time.sleep(0.3)
if sock is None:
    stamp("FAIL: no com2 socket"); sys.exit(1)
sock.setblocking(False); stamp(f"connected {sock_path}")
buf = b""
def pump(seconds):
    global buf
    end = time.time() + seconds
    while time.time() < end:
        try:
            data = sock.recv(65536)
            if not data: break
            buf += data; tx.write(data); tx.flush()
        except BlockingIOError:
            time.sleep(0.02)
        except OSError:
            break
def wait_for(pattern, timeout):
    rx = re.compile(pattern); end = time.time() + timeout
    while time.time() < end:
        if rx.search(buf): return True, time.time()
        pump(0.05)
    return False, time.time()
def send(cmd):
    sock.sendall(cmd.encode() + b"\n")
ok, _ = wait_for(rb"ttyS1 attached|BusyBox|# ", 200)
if not ok:
    stamp("FAIL: no shell evidence"); sys.exit(1)
pump(0.8); stamp("shell evidence seen")
send(""); pump(0.5)
PROMPT = rb"~ # "
def timed(cmd, timeout, label):
    global buf
    buf = b""
    t0 = time.time(); send(cmd)
    ok, t1 = wait_for(PROMPT, timeout)
    stamp(f"{label} wall={t1-t0:.2f}s matched={ok}")
    return t1 - t0
timed("echo PING", 10, "ECHO_RTT")
# guest epochs bracketing sleeps: each adjacent delta should equal the sleep
buf = b""
t0 = time.time()
send("date +%s; sleep 2; date +%s; sleep 2; date +%s")
ok, t1 = wait_for(PROMPT, 40)
stamp(f"CHAIN_SLEEP2x2 wall={t1-t0:.2f}s matched={ok}")
nums = re.findall(rb"(?<![\d.])(\d{10})(?![\d.])", buf)
stamp(f"EPOCHS {[n.decode() for n in nums]}")
# longer single sleep, wall-timed
timed("sleep 5", 30, "WALL_SLEEP5")
# epoch drift across host-measured gap
buf = b""; send("date +%s"); wait_for(rb"\d{10}", 10)
m = re.search(rb"(\d{10})", buf); g0 = int(m.group(1)) if m else -1; h0 = time.time()
pump(8.0)
buf = b""; send("date +%s"); wait_for(rb"\d{10}", 10)
m = re.search(rb"(\d{10})", buf); g1 = int(m.group(1)) if m else -1; h1 = time.time()
stamp(f"DRIFT guest_delta={g1-g0}s host_delta={h1-h0:.2f}s")
stamp("done"); tx.close()
