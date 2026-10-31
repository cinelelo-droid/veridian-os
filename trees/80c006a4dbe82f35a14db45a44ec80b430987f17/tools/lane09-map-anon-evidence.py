#!/usr/bin/env python3
"""Lane-09 r7 evidence driver: boots the staged ESP under QEMU with the
serial console on a TCP chardev, then runs `run memhog2` — the small
probe that calls SYS_VSPACE_MAP_ANON one page at a time after spawn —
and `mem`, capturing the whole COM1 stream to a log.

Two honest outcomes depending on how the kernel was built:

  * default profile (vspace-map-anon OFF, the shipped lane09 build):
        [SYSCALL] SYS_VSPACE_MAP_ANON: feature disabled
        [memhog2] map-anon refused at 0 pages (feature off or invalid)
        [MM] memhog2 post-spawn growth refused pages=0
    `mem` still shows the row's charged ledger at its spawn footprint.

  * --features vspace-map-anon build:
        [memhog2] mapped=32 pages so far ... (progress lines)
        [MM] map-anon quota refused: vspace=.. mapped=256 need=1 cap=256
        [memhog2] map-anon quota refused after N pages
    `mem` keeps rendering the row's init-side charge ledger at its
    spawn footprint (~70/256): under this dev feature the kernel
    enforces the cap from the live leaf count while init's
    charged_pages ledger is deliberately NOT debited by the kernel
    arm — the divergent ledgers are the documented seam; the grant
    wiring that reconciles them is a named flip blocker.

Usage:
    python tools/lane09-map-anon-evidence.py [--expect feature-off|feature-on]
                                             [--log target/ci/lane09-map-anon.serial.log]

Exits 0 when the scripted session completed and the expected refusal
evidence for the chosen profile is in the log; 1 otherwise.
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
DEFAULT_LOG = os.path.join(ROOT, "target", "ci", "lane09-map-anon.serial.log")
COMMANDS_LOG = os.path.join(ROOT, "target", "ci", "lane09-map-anon.commands.txt")

BOOT_RE = re.compile(rb"veridian> ")


def log_line(cmds, msg):
    cmds.write(f"{time.monotonic():.1f}: {msg}\r\n")
    cmds.flush()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--log", default=DEFAULT_LOG)
    ap.add_argument("--expect", choices=["feature-off", "feature-on"],
                    default="feature-off",
                    help="which kernel build the ESP carries")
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
    # memhog2's own verdict lines are payload serial — never gate a
    # command's prompt on them; they are grepped out of the log at the
    # end. `run memhog2` must spawn OK in BOTH profiles (small image).
    steps = [
        ("run memhog2", b"component spawned", 8.0),
        # mem: the row renders its charge ledger (spawn footprint on
        # feature-off; ~cap on feature-on).
        ("mem", b"mapped=", 1.0),
        ("tasks", b"memhog2", 1.0),
    ]

    sock = None
    deadline = time.monotonic() + args.timeout
    step_i = -1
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
        # Give late serial a beat, then harvest the growth evidence.
        time.sleep(2.0)
        full = log_tail(0).replace(b"\r", b"")
        probe = re.findall(rb"\[memhog2\][^\n]*", full)
        kquota = re.findall(rb"\[MM\] map-anon quota refused[^\n]*", full)
        koff = re.findall(rb"SYS_VSPACE_MAP_ANON: feature disabled[^\n]*", full)
        pquota = re.findall(rb"\[MM\] memhog2 post-spawn growth refused[^\n]*", full)
        memrow = re.findall(rb"mapped=\d+/256[^\n]*", full)
        print(f"[drv] steps done={step_i}/{len(steps)}; probe lines={len(probe)}; "
              f"kernel-quota={len(kquota)} kernel-disabled={len(koff)}")
        for r in koff + kquota + probe + pquota + memrow:
            sys.stdout.buffer.write(b"    " + r + b"\n")
            sys.stdout.buffer.flush()

        if not ok:
            print("[drv] FAIL: not all steps completed")
            return 1
        if args.expect == "feature-off":
            if not koff or not pquota:
                print("[drv] FAIL: feature-off build but no disabled/"
                      "probe-refusal lines")
                return 1
        else:
            if not kquota or not any(b"quota refused after" in p for p in probe):
                print("[drv] FAIL: feature-on build but no map-site quota "
                      "refusal / probe count")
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
