#!/usr/bin/env python3
"""Scripted rehearsal of the interactive-shell comfort features (orch5 ux).

Drives tools/interactive-session.sh under a pty with REAL key bytes,
three boots on one disk image:
  1. history (Up), Tab completion, write `disk:` file, Ctrl-]
  2. same disk, no --fresh-disk: the `disk:` file is still there
  3. --fresh-disk: the file is gone
(later steps of the lane extend session 1 with background programs.)
Usage: interactive-ux-rehearsal.py ROOT [extra interactive-session args]
  (ROOT = artifact root, keeps the staged image and the disk)
"""
import os, pty, select, subprocess, sys, time, re

root = sys.argv[1]
extra = sys.argv[2:]
UP, DOWN, TAB = b"\x1b[A", b"\x1b[B", b"\t"
ok = True


def check(name, cond):
    global ok
    print(("PASS " if cond else "FAIL ") + name, flush=True)
    ok &= bool(cond)


class Session:
    def __init__(self, args):
        cmd = ["tools/interactive-session.sh", "--root", root] + extra + args
        self.pid, self.fd = pty.fork()
        if self.pid == 0:
            os.execvp(cmd[0], cmd)
        self.buf = b""

    def pump(self, t):
        end = time.time() + t
        while time.time() < end:
            r, _, _ = select.select([self.fd], [], [], 0.5)
            if r:
                try:
                    d = os.read(self.fd, 65536)
                except OSError:
                    return False
                if not d:
                    return False
                self.buf += d
        return True

    def wait_for(self, pat, t, start=0):
        end = time.time() + t
        while time.time() < end:
            if re.search(pat, self.buf[start:]):
                return True
            if not self.pump(1):
                return bool(re.search(pat, self.buf[start:]))
        return False

    def send(self, data, pat, name, t=240):
        """data: bytes, or a list of chunks typed 1.5 s apart (a human is slower
        than the console echo, so Up/Tab and the Enter are separate presses)."""
        mark = len(self.buf)
        for chunk in ([data] if isinstance(data, bytes) else data):
            os.write(self.fd, chunk)
            if not isinstance(data, bytes):
                self.pump(1.5)
        check(name, self.wait_for(pat, t, mark))

    def quit(self):
        os.write(self.fd, b"\x1d")
        t0 = time.time()
        status = None
        while time.time() - t0 < 120:
            p, st = os.waitpid(self.pid, os.WNOHANG)
            if p:
                status = st
                break
            self.pump(1)
        check("session exited after Ctrl-]", status is not None)
        self.pump(1)


def session1():
    s = Session([])
    check("boot prompt", s.wait_for(rb"veridian> ", 1700))
    s.send(b"echo UXR1\r", rb"\r\nUXR1\r", "echo")
    s.send([UP, b"\r"], rb"echo UXR1\r\nUXR1\r", "Up recalls and re-runs the line")
    s.send([b"his" + TAB, b"\r"], rb"\d+ history", "Tab completes `his` to history")
    s.send(b"echo PERSIST-7 > disk:uxp\r", rb"wrote \d+ bytes to disk:uxp", "write disk:uxp")
    s.send([b"cat disk:ux" + TAB, b"\r"], rb"\r\nPERSIST-7", "Tab completes disk: name, cat")
    s.quit()


def session2(fresh):
    s = Session(["--fresh-disk"] if fresh else [])
    check("boot prompt", s.wait_for(rb"veridian> ", 1700))
    if fresh:
        s.send(b"cat disk:uxp\r", rb"not.found|no such", "fresh disk: file gone")
    else:
        s.send(b"cat disk:uxp\r", rb"\r\nPERSIST-7", "file written in the previous session persists")
    s.quit()


os.makedirs(root, exist_ok=True)
session1()
session2(False)
session2(True)
q = subprocess.run(["pgrep", "-f", "qemu-system-x86_64.*" + re.escape(root)], capture_output=True)
check("no QEMU left", q.returncode != 0)
print("OK" if ok else "FAILED")
sys.exit(0 if ok else 1)
