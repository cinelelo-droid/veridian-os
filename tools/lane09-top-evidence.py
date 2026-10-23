#!/usr/bin/env python3
"""Lane-09 r10 evidence driver: boots the staged ESP under QEMU with the
serial console on a TCP chardev and stages the starvation scenario the
`top` verb exists to surface:

    1. `top` baseline — per-thread sched rows render (names + counters).
    2. `run hello park` x3 — three yield-loop children at default prio.
    3. `prio 0 60` — drop row 0's looper below the flood.
    4. `top` (retried) — row 0's `hello` stays queue-resident while the
       two prio-128 loopers round-robin above it; once its queued age
       passes SCHED_STARVE_TICKS the row renders `STARVED`.
    5. `prio 0 128` + `top` — the row rejoins the flood's band,
       dispatches again and the flag clears: the negative control
       proving the flag is liveness, not a sticky label. (A rescue
       ABOVE 128 would starve the console itself.)

Usage:
    python tools/lane09-top-evidence.py [--log target/ci/lane09-top.serial.log]
                                        [--smp 1]

-smp 1 is the evidence topology (one core ⇒ the prio-60 row cannot
escape to an idle sibling). -smp 4 is a sanity profile — the same
commands run but STARVED is not gated on (the loopers spread across
cores and may leave a sibling free to pick the low-prio row).

Exits 0 when every step's expected text landed and the STARVED flag
appeared then cleared; 1 otherwise.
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
DEFAULT_LOG = os.path.join(ROOT, "target", "ci", "lane09-top.serial.log")
COMMANDS_LOG = os.path.join(ROOT, "target", "ci", "lane09-top.commands.txt")

BOOT_RE = re.compile(rb"veridian> ")


def log_line(cmds, msg):
    cmds.write(f"{time.monotonic():.1f}: {msg}\r\n")
    cmds.flush()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--log", default=DEFAULT_LOG)
    ap.add_argument("--timeout", type=float, default=600.0,
                    help="whole-run hard cap (boot ~160 s under TCG)")
    ap.add_argument("--step-timeout", type=float, default=60.0)
    ap.add_argument("--smp", type=int, default=1,
                    help="1 = starvation evidence; 4 = sanity (no STARVED gate)")
    args = ap.parse_args()

    evidence = args.smp == 1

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
        "-smp", str(args.smp),
    ]
    print(f"[drv] launching qemu -smp {args.smp} (serial log {log_path})")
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

    # (command, expected-substring-after-echo, settle-seconds, repeats)
    # repeats>1 re-sends the command until expected lands — the STARVED
    # row needs guest-time to accumulate, and TCG pace varies.
    steps = [
        ("top", b"per-thread scheduler rows", 0.5, 1),
        ("run hello park", b"component spawned", 3.0, 1),
        ("run hello park", b"component spawned", 3.0, 1),
        ("run hello park", b"component spawned", 3.0, 1),
        ("prio 0 60", b"prio: task 0 -> priority 60", 1.0, 1),
    ]
    if evidence:
        # Guest-time settle: ~500 ticks of queue residency. Each retry
        # round costs one top; 12 rounds ≈ 2+ min of flood time. The
        # expected bytes must be the ROW flag, not the header legend:
        # a live marker renders `  STARVED\r\n` at line end, while the
        # header's `STARVED when queued>Nt` is mid-line documentation
        # that every top emits — matching bare "STARVED" would pass the
        # step on the first top with zero queue residency.
        steps.append(("top", b"STARVED\r", 1.0, 12))
        # Negative control: rejoin the flood's priority band (128 —
        # anything ABOVE it would starve the console thread itself and
        # `top` could never run), then the flag must be gone.
        steps.append(("prio 0 128", b"prio: task 0 -> priority 128", 1.0, 1))
        steps.append(("top", b"per-thread scheduler rows", 0.5, 1))
    else:
        # Sanity: rows render under SMP; a queued row may or may not
        # flag depending on which core has headroom — gate only on the
        # verb and the mirrored counters.
        steps.append(("top", b"disp=", 0.5, 1))

    sock = None
    deadline = time.monotonic() + args.timeout
    step_i = -1
    step_off = 0
    step_deadline = None
    step_repeat = 0
    nudges = 0
    pending_since = None
    settle_until = 0.0
    last_top_window = b""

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

            cmd, expected, settle, repeats = steps[step_i]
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
                    if cmd == "top":
                        last_top_window = window
                    step_i += 1
                    step_repeat = 0
                    step_off = size
                    step_deadline = None
                    settle_until = now + settle
                    continue
            if step_deadline is not None and now - pending_since > 8 and nudges < 6:
                sock.sendall(b"\n")
                nudges += 1
                pending_since = now
                continue
            if now > step_deadline:
                # Not found: retry the command while repeats remain —
                # queue age needs guest-time to pass the window.
                if step_repeat + 1 < repeats:
                    step_repeat += 1
                    step_off = size
                    step_deadline = None
                    print(f"[drv] step {step_i + 1}: retry {step_repeat}/{repeats - 1}")
                    continue
                print(f"[drv] FAIL: step {step_i + 1} {cmd!r} missing {expected!r}")
                return 1
            time.sleep(0.2)

        if step_i < len(steps):
            print("[drv] FAIL: deadline hit mid-run")
            return 1

        # Post-checks on the captured serial log.
        log = log_tail(0)
        ok = True
        if b"park mode: yield-looping" not in log:
            print("[drv] FAIL: no 'park mode: yield-looping' in log")
            ok = False
        if evidence:
            # Row-level markers only: a flag is line-terminal
            # (`STARVED` + line end — the chardev log doubles CR, so
            # rows land `STARVED\r\r\n`); the header legend and `help`
            # text are mid-line and must not satisfy either gate.
            # Strong form: the flagged row must be the pri=60 target
            # (row 0's hello).
            starved_row = rb"[^\r\n]*pri=60[^\r\n]*STARVED\r*\n"
            if not re.search(starved_row, log):
                print("[drv] FAIL: no pri=60 row rendered a line-terminal STARVED")
                ok = False
            elif re.search(rb"[^\r\n]*STARVED\r*\n", last_top_window):
                print("[drv] FAIL: STARVED still set after prio 128 rescue")
                ok = False
            else:
                print("[drv] STARVED appeared under flood and cleared after rescue")
        if ok:
            print("[drv] PASS")
            return 0
        return 1
    finally:
        cmds.close()
        try:
            if sock:
                sock.close()
        except OSError:
            pass
        proc.terminate()
        try:
            proc.wait(timeout=10)
        except subprocess.TimeoutExpired:
            proc.kill()


if __name__ == "__main__":
    sys.exit(main())
