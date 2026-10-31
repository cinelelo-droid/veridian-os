#!/usr/bin/env python3
# lane04-timer-session.py — guest-timer evidence over COM2 (guest ttyS1).
# Runs INSIDE WSL2 against the QEMU -serial unix socket.
# Measures: (a) guest /proc/uptime progression vs host wall clock while
# the guest sits halted, (b) `sleep 2`/`sleep 5` wall-clock fidelity.
import socket, sys, time, re

sock_path = sys.argv[1]
out_path  = sys.argv[2]
deadline  = time.time() + float(sys.argv[3]) if len(sys.argv) > 3 else time.time() + 240.0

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
        sock = None; time.sleep(0.4)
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
    global buf
    end = time.time() + timeout
    rx = re.compile(pattern)
    while time.time() < end:
        if rx.search(buf): return True
        pump(0.1)
    return False

def send(cmd):
    stamp(f"send: {cmd!r}")
    sock.sendall(cmd.encode() + b"\n")

# 0) shell up?
if not wait_for(rb"# $|#\r?$|ttyS1|login|sh", 150):
    stamp("FAIL: no shell evidence"); sys.exit(1)
pump(1.0); stamp("shell evidence seen")

# give the prompt a beat, then wake it with a newline
send(""); pump(1.0)

# 1) uptime T0
buf = b""; send("cat /proc/uptime")
wait_for(rb"\d+\.\d\d", 15); pump(0.5)
m = re.findall(rb"(\d+\.\d\d) \d+\.\d\d", buf)
up0 = float(m[-1]) if m else -1.0
h0 = time.time(); stamp(f"UP0 guest_uptime={up0} host_wall={h0:.3f}")

# 2) host-wait ~5s with the guest idle (halted), then uptime T1
pump(5.0)
buf = b""; send("cat /proc/uptime")
wait_for(rb"\d+\.\d\d", 15); pump(0.5)
m = re.findall(rb"(\d+\.\d\d) \d+\.\d\d", buf)
up1 = float(m[-1]) if m else -1.0
h1 = time.time(); stamp(f"UP1 guest_uptime={up1} host_wall={h1:.3f} du_guest={up1-up0:.2f} du_host={h1-h0:.2f}")

# 3) sleep 2 wall-clock check: send and time the prompt's return
buf = b""; send("sleep 2")
t_send = time.time()
ok = wait_for(rb"# $", 20)
t_ret = time.time()
stamp(f"SLEEP2 prompt_returned={ok} wall={t_ret-t_send:.2f}s")

# 4) sleep 5
buf = b""; send("sleep 5")
t_send = time.time()
ok = wait_for(rb"# $", 30)
t_ret = time.time()
stamp(f"SLEEP5 prompt_returned={ok} wall={t_ret-t_send:.2f}s")

# 5) jiffies sanity via interrupts (timer count line may be 'LOC' or '0:')
buf = b""; send("cat /proc/interrupts | head -5")
pump(2.0); stamp("interrupts captured")

buf = b""; send("uname -a")
pump(2.0)

stamp("done"); tx.close()
