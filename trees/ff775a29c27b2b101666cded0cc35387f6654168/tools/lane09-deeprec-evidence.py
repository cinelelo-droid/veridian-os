#!/usr/bin/env python3
"""Lane-09 stack-safety evidence driver: boots the staged ESP under
QEMU with the serial console on a TCP chardev, then types a short
scripted session — `run deeprec` (unbounded recursion into the 4-page
run-child stack), `tasks` (the row must render `faulted vec=14`), and
`kill 0` — capturing the whole COM1 stream to a log.

The pass condition is the kernel park line:

    [FAULT] unhandled ring-3 #PF rip=.. fault_addr=.. rsp=.. err=..
        reason=stack underflow (unmapped access within 8KiB of live rsp)
        -- thread "tcb-child" tid=.. (idx=..) parked (Faulted)

with fault_addr inside the unmapped band directly below the child
stack floor (0x7FFF_FFFE_Bxxx, one page under 0x7FFF_FFFE_C000).

Usage:
    python tools/lane09-deeprec-evidence.py [--log target/ci/lane09-deeprec.serial.log]

Exits 0 when every step's expected text landed and the decoded
reason is the stack-underflow class; 1 otherwise.
"""

import argparse
import os
import re
import socket
import subprocess
import sys
import time

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
ESP = os.path.join(ROOT, "target", "esp")
OVMF = os.path.join(ROOT, "target", "ovmf", "OVMF.fd")
DEFAULT_LOG = os.path.join(ROOT, "target", "ci", "lane09-deeprec.serial.log")
COMMANDS_LOG = os.path.join(ROOT, "target", "ci", "lane09-deeprec.commands.txt")

BOOT_RE = re.compile(rb"veridian> ")


def log_line(cmds, msg):
    cmds.write(f"{time.monotonic():.1f}: {msg}\r\n")
    cmds.flush()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--log", default=DEFAULT_LOG)
    ap.add_argument("--timeout", type=float, default=420.0,
                    help="whole-run hard cap (boot ~160 s under TCG)")
    ap.add_argument("--step-timeout", type=float, default=60.0)
    args = ap.parse_args()

    log_path = args.log
    os.makedirs(os.path.dirname(log_path), exist_ok=True)
    if os.path.exists(log_path):
        os.remove(log_path)

    listener = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    listener.bind(("127.0.0.1", 0))
    listener.listen(1)
    port = listener.getsockname()[1]
    listener.close()

    qemu_args = [
        QEMU,
        "-m", "256M",
        "-monitor", "none",
        "-no-reboot",
        "-no-shutdown",
        "-chardev",
        f"socket,id=ci_serial,host=127.0.0.1,port={port},server=on,wait=on,logfile={log_path}",
        "-serial", "chardev:ci_serial",
        "-bios", OVMF,
        "-drive", f"format=raw,file=fat:rw:{ESP}",
        "-display", "none",
        "-cpu", "qemu64,+nx",
        "-smp", "4",
    ]
    print(f"[drv] launching qemu (serial log {log_path})")
    proc = subprocess.Popen(qemu_args, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    cmds = open(COMMANDS_LOG, "w", encoding="utf-8", newline="")

    def log_tail(offset):
        with open(log_path, "rb") as f:
            f.seek(offset)
            return f.read()

    # (command, expected-substring-after-echo, settle-seconds)
    # The [FAULT] reason line is kernel-side serial — never gate a
    # command's prompt on it; it is grepped out of the log at the end.
    # `run deeprec` passes no argv tail, so even the CHILD_ARGV_VADDR
    # page is absent — the entire band below the stack floor down to
    # the heap window is unmapped.
    steps = [
        ("run deeprec", b"component spawned", 6.0),
        ("tasks", b"faulted vec=14", 1.0),
        ("kill 0", b"kill: task 0 terminated", 1.0),
        ("tasks", b"run-spawned tasks (0/4 rows in use)", 1.0),
    ]

    sock = None
    deadline = time.monotonic() + args.timeout
    step_i = -1  # -1 = waiting for the first prompt
    step_off = 0
    step_deadline = None
    nudges = 0
    pending_since = None
    settle_until = 0.0

    try:
        while time.monotonic() < deadline:
            if proc.poll() is not None:
                print("[drv] FAIL: qemu exited early")
                return 1
            if sock is None:
                try:
                    sock = socket.create_connection(("127.0.0.1", port), timeout=2.0)
                    sock.settimeout(2.0)
                    sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
                    print("[drv] serial socket connected")
                except OSError:
                    time.sleep(0.2)
                    continue
            # drain any pending socket bytes (the logfile is authoritative;
            # we only keep the stream flowing so QEMU never blocks on a
            # full socket buffer).
            try:
                sock.setblocking(False)
                while sock.recv(65536):
                    pass
                sock.settimeout(2.0)
            except BlockingIOError:
                sock.settimeout(2.0)
            except OSError:
                sock = None
                continue

            data = log_tail(0)
            size = len(data)

            if step_i == -1:
                if BOOT_RE.search(data):
                    print(f"[drv] shell prompt seen @{size}B — starting steps")
                    step_i = 0
                    step_off = size
                    step_deadline = None
                else:
                    time.sleep(0.3)
                    continue

            now = time.monotonic()
            if now < settle_until:
                time.sleep(0.1)
                continue

            if step_i >= len(steps):
                break

            cmd, expected, settle = steps[step_i]
            window = data[step_off:]

            if step_deadline is None:
                wire = (cmd + "\n").encode("ascii")
                sock.sendall(wire)
                log_line(cmds, cmd)
                print(f"[drv] step {step_i + 1}/{len(steps)}: {cmd!r}")
                step_deadline = now + args.step_timeout
                pending_since = now
                nudges = 0
                continue

            if expected in window:
                tail = window[window.index(expected) + len(expected):]
                if b"veridian> " in tail:
                    print(f"[drv] step {step_i + 1} ok")
                    step_i += 1
                    step_off = size
                    step_deadline = None
                    settle_until = now + settle
                    continue
            if now - pending_since > 8 and nudges < 6:
                sock.sendall(b"\n")
                nudges += 1
                pending_since = now
                log_line(cmds, f"<nudge {nudges}>")
                print(f"[drv] step {step_i + 1} pending — nudge {nudges}")
                continue
            if now > step_deadline:
                print(f"[drv] FAIL: step {step_i + 1} {cmd!r} timed out waiting {expected!r}")
                return 1
            time.sleep(0.15)

        ok = step_i >= len(steps)
        # Give late serial (the faulted child's [FAULT] line) a beat.
        time.sleep(2.0)
        full = log_tail(0).replace(b"\r", b"")
        reasons = re.findall(rb"\[FAULT\] unhandled ring-3 #PF[^\n]*", full)
        print(f"[drv] steps done={step_i}/{len(steps)}; fault lines={len(reasons)}")
        verdict = False
        for r in reasons:
            sys.stdout.buffer.write(b"    " + r + b"\n")
            sys.stdout.buffer.flush()
            if b"reason=stack underflow" in r:
                # fault_addr must sit in the first band page below the
                # run-child stack floor (0x7FFF_FFFE_C000).
                m = re.search(rb"fault_addr=(0x[0-9a-fA-F]+)", r)
                if m:
                    fa = int(m.group(1), 16)
                    if 0x7FFF_FFFE_B000 <= fa < 0x7FFF_FFFE_C000:
                        verdict = True
        if ok and verdict:
            print("[drv] PASS: deeprec underflow decoded as stack underflow in the band page")
            return 0
        print("[drv] FAIL: expected `reason=stack underflow` with fault_addr in "
              "[0x7FFF_FFFE_B000, 0x7FFF_FFFE_C000)")
        return 1
    finally:
        try:
            if sock:
                sock.close()
        except OSError:
            pass
        cmds.close()
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.kill()


if __name__ == "__main__":
    sys.exit(main())
