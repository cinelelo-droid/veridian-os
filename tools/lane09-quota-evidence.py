#!/usr/bin/env python3
"""Lane-09 r6 evidence driver: boots the staged ESP under QEMU with the
serial console on a TCP chardev, then types a short scripted session —
`run memhog` (the 2 MiB-.bss payload whose whole mapped footprint of
582 pages exceeds the 256-page per-row quota), then `tasks` and `mem`
to show the refused row's quota epitaph — capturing the whole COM1
stream to a log.

Expected serial evidence:
    [loader] spawn refused: per-row quota — [MM] quota need=582 cap=256
    [spawn-srv] run refused: per-row memory quota
    [MM] quota row 0 refused: need=582 pages > cap=256
    run: quota refused - image footprint over the 256-page per-row cap
    tasks:  [0]  (free)  last: memhog quota-refused need=582pg
    mem:    rows (mapped pages at spawn; quota=256/row): ...

Usage:
    python tools/lane09-quota-evidence.py [--log target/ci/lane09-quota.serial.log]

Exits 0 when every step's expected text landed and the [MM] quota
refusal lines are in the log; 1 otherwise.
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
DEFAULT_LOG = os.path.join(ROOT, "target", "ci", "lane09-quota.serial.log")
COMMANDS_LOG = os.path.join(ROOT, "target", "ci", "lane09-quota.commands.txt")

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

    # Serial over a QEMU socket chardev: server=on,wait=on means QEMU
    # blocks at startup until we connect — nothing is missed.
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

    def log_size():
        try:
            return os.path.getsize(log_path)
        except OSError:
            return 0

    def log_tail(offset):
        with open(log_path, "rb") as f:
            f.seek(offset)
            return f.read()

    # (command, expected-substring-after-echo, settle-seconds)
    # The [MM] quota / [loader] refusal lines are spawn-srv serial —
    # never gate a command's prompt on them; they are grepped out of
    # the log at the end. `run memhog` must answer with the typed
    # shell verdict, NOT 'component spawned'.
    steps = [
        # The quota probe: memhog's whole mapped footprint (514 image
        # pages + 4 stack + 64 heap = 582) exceeds ROW_QUOTA_PAGES=256.
        ("run memhog", b"quota refused", 2.0),
        # tasks: the refused row carries the quota epitaph.
        ("tasks", b"quota-refused", 1.0),
        # mem: the rows section renders the cap and the refused row's
        # rejected footprint.
        ("mem", b"quota-refused", 1.0),
        # Re-run: idempotent refusal (quota is a function of the image,
        # not pool state — no reset lifts it, no carve consumed).
        ("run memhog", b"quota refused", 2.0),
        # And a normal spawn still succeeds on the very same row —
        # the refusal consumed nothing (no carve, no pool bytes).
        ("run hello", b"component spawned", 4.0),
        ("tasks", b"run-spawned tasks (1/4 rows in use)", 1.0),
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
                    print(f"[drv] shell prompt seen @{log_size()}B — starting steps")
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
        # Give late serial a beat, then harvest the quota evidence.
        time.sleep(2.0)
        full = log_tail(0).replace(b"\r", b"")
        quota = re.findall(rb"\[MM\] quota[^\n]*|\[loader\] spawn refused[^\n]*", full)
        refused = re.findall(rb"run: quota refused[^\n]*", full)
        print(f"[drv] steps done={step_i}/{len(steps)}; "
              f"[MM] quota lines={len(quota)}; shell refusals={len(refused)}")
        for r in quota + refused:
            sys.stdout.buffer.write(b"    " + r + b"\n")
            sys.stdout.buffer.flush()

        if not ok:
            print("[drv] FAIL: not all steps completed")
            return 1
        if not quota or not refused:
            print("[drv] FAIL: steps passed but [MM] quota / refusal lines missing")
            return 1
        print(f"[drv] PASS — serial log {log_path}")
        return 0
    finally:
        cmds.close()
        try:
            proc.terminate()
            proc.wait(timeout=10)
        except Exception:
            proc.kill()


if __name__ == "__main__":
    sys.exit(main())
