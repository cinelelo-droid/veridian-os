#!/usr/bin/env python3
"""Scripted rehearsal of tools/interactive-session.sh (no human).

Runs the script under a pty, waits for the prompt, types a short
session (including arrow/backspace bytes and Ctrl-C in `run hello`),
exits with Ctrl-], and verifies: prompt seen, answers seen, script
exits, no QEMU left. Usage: interactive-session-rehearsal.py [script args]
"""
import os, pty, select, subprocess, sys, time, re

args = sys.argv[1:]
cmd = ["tools/interactive-session.sh"] + args
pid, fd = pty.fork()
if pid == 0:
    os.execvp(cmd[0], cmd)
buf = b""

def pump(t):
    global buf
    end = time.time() + t
    while time.time() < end:
        r, _, _ = select.select([fd], [], [], 0.5)
        if r:
            try:
                d = os.read(fd, 65536)
            except OSError:
                return False
            if not d:
                return False
            buf += d
    return True

def wait_for(pat, t, start=0):
    end = time.time() + t
    while time.time() < end:
        if re.search(pat, buf[start:]):
            return True
        if not pump(1):
            return bool(re.search(pat, buf[start:]))
    return False

ok = True
def check(name, cond):
    global ok
    print(("PASS " if cond else "FAIL ") + name, flush=True)
    ok &= bool(cond)

check("prompt", wait_for(rb"veridian> ", 1700))
steps = [
    (b"help\r", rb"help|commands", "help"),
    (b"ls\r", rb"vfs:", "ls"),
    (b"ps\x1b[DX\x7f\r", rb"processes \(pm door LIST\)", "ps via Left+X+DEL"),
    (b"run bye 7\r", rb"wait pid=\d+ exited code=7", "run bye 7"),
    (b"run hello\r", rb"spawned hello pid=\d+", "run hello spawn"),
]
for data, pat, name in steps:
    mark = len(buf)
    os.write(fd, data)
    check(name, wait_for(pat, 240, mark))
mark = len(buf)
os.write(fd, b"\x03")
check("Ctrl-C kills hello", wait_for(rb"killed pid=\d+", 200, mark))
mark = len(buf)
os.write(fd, b"echo REHEARSAL\r")
check("prompt serves after ^C", wait_for(rb"\r\nREHEARSAL", 200, mark))
os.write(fd, b"\x1d")
t0 = time.time(); status = None
while time.time() - t0 < 120:
    p, st = os.waitpid(pid, os.WNOHANG)
    if p:
        status = st; break
    pump(1)
check("script exited after Ctrl-]", status is not None)
pump(1)
q = subprocess.run(["pgrep", "-f", "qemu-system-x86_64.*target/interactive"], capture_output=True)
check("no QEMU left", q.returncode != 0)
open("target/interactive/rehearsal-screen.log", "wb").write(buf)
print("OK" if ok else "FAILED")
sys.exit(0 if ok else 1)
