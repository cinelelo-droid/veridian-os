#!/usr/bin/env python3
# lane04-timer-session2.py — guest-timer evidence over COM2 (ttyS1).
# Times guest `sleep N`/`date` deltas against host wall clock by
# timestamping when the prompt returns after each command.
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
    """Returns (matched, wall_time_of_match)."""
    end = time.time() + timeout
    rx = re.compile(pattern)
    while time.time() < end:
        if rx.search(buf): return True, time.time()
        pump(0.05)
    return False, time.time()
def send(cmd):
    sock.sendall(cmd.encode() + b"\n")
# shell up
ok, _ = wait_for(rb"ttyS1 attached|BusyBox|# ", 200)
if not ok:
    stamp("FAIL: no shell evidence"); sys.exit(1)
pump(0.8); stamp("shell evidence seen")
send(""); pump(0.8)
PROMPT = rb"~ # "
def timed(cmd, expect, timeout, label):
    global buf
    buf = b""
    t0 = time.time()
    send(cmd)
    ok, t1 = wait_for(expect, timeout)
    stamp(f"{label} wall={t1-t0:.2f}s matched={ok}")
    return t1 - t0
# baseline: echo roundtrip latency
timed("echo PING", PROMPT, 15, "ECHO_RTT")
# guest-measured sleep (busybox `time` reports guest-clock elapsed)
buf = b""
send("time sleep 2")
ok, _ = wait_for(rb"real\s+0m\s*(\d+\.\d+)s", 30)
m = re.search(rb"real\s+0m\s*(\d+\.\d+)s", buf)
stamp(f"GUEST_TIME_SLEEP2 real={m.group(1).decode() if m else '?'}")
wait_for(PROMPT, 15)
buf = b""
send("time sleep 5")
ok, _ = wait_for(rb"real\s+0m\s*(\d+\.\d+)s", 40)
m = re.search(rb"real\s+0m\s*(\d+\.\d+)s", buf)
stamp(f"GUEST_TIME_SLEEP5 real={m.group(1).decode() if m else '?'}")
wait_for(PROMPT, 15)
# wall-clock-measured sleep
timed("sleep 2", PROMPT, 20, "WALL_SLEEP2")
timed("sleep 5", PROMPT, 30, "WALL_SLEEP5")
# guest epoch delta across a host-measured gap
buf = b""; send("date +%s")
wait_for(rb"\d{10}", 15); m = re.search(rb"(\d{10})", buf)
g0 = int(m.group(1)) if m else -1; h0 = time.time()
pump(10.0)
buf = b""; send("date +%s")
wait_for(rb"\d{10}", 15); m = re.search(rb"(\d{10})", buf)
g1 = int(m.group(1)) if m else -1; h1 = time.time()
stamp(f"EPOCH guest_delta={g1-g0}s host_delta={h1-h0:.2f}s")
buf = b""; send("uname -a"); pump(2.0)
stamp("done"); tx.close()
