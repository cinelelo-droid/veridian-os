#!/usr/bin/env python3
"""COM1-over-TCP driver for the VeridianOS userland image (Windows hosts).

`tools/run-userland-tcg.sh` carries COM1 on `-chardev pipe` host FIFOs.
Those do not exist on a native-Windows QEMU (`mkfifo` is an MSYS-layer
construct a Windows binary cannot open), so the scripted userland boot
cannot run there as-is.  This harness keeps the guest image, the OVMF
pflash pair and the prompt-gated injection contract identical, and only
swaps the COM1 carrier for a TCP socket (`-serial tcp:...`): the host
side both reads the guest TX stream and injects command bytes, and the
whole stream is written verbatim to `--log` (the same file the runner's
`-chardev pipe` would produce).

Two scripted sessions:
  L2_SESSION=a (default) — the acceptance spine: `ls` (both
      namespaces), `cat hello.txt`, `write tmp:...` + `cat`, the typed
      `not-found` leg, `quit`.
  L2_SESSION=b — the wider storage probe: `stat`, the 1.5-sector
      `multisector.bin`, `write`+`append`+`cat` round trip, `tail`,
      `rm` then `cat` (must be `not-found`), `ls tmp:`.

The image must already be built (`tools/run-userland-tcg.sh` with a
`--skip-build`-shaped ESP, or the build-only sequence recorded in
`docs/l2-vfs-runtime-evidence.md`).

Usage:
  python3 tools/run-userland-com1-socket.py --esp DIR --disk IMG \
      --log FILE [--timeout 900] [--memory 256M] [--intremap on]
"""
import argparse
import os
import re
import socket
import subprocess
import sys
import time

PROMPT = b"veridian> "

# Session B: the wider storage probe — STAT, the 1.5-sector binary
# (768 B), the tmp write/append/cat round trip, tail, rm-then-cat.
SCRIPT_B = [
    ("stat hello.txt", b"stat hello.txt\r"),
    ("cat multisector.bin", b"cat multisector.bin\r"),
    ("write tmp:hello.tmp AABBCCDD", b"write tmp:hello.tmp AABBCCDD\r"),
    ("append tmp:hello.tmp EFGH", b"append tmp:hello.tmp EFGH\r"),
    ("cat tmp:hello.tmp", b"cat tmp:hello.tmp\r"),
    ("tail hello.txt", b"tail hello.txt\r"),
    ("rm tmp:hello.tmp", b"rm tmp:hello.tmp\r"),
    ("cat tmp:hello.tmp", b"cat tmp:hello.tmp\r"),
    ("ls tmp:", b"ls tmp:\r"),
    ("quit", b"quit\r"),
]

# The scripted session: (label, command bytes, gate).
# The gate is the number of `veridian> ` prompts expected before sending.
SCRIPT = [
    ("ls", b"ls\r"),
    ("cat hello.txt", b"cat hello.txt\r"),
    ("write tmp:hello.tmp AABBCCDD", b"write tmp:hello.tmp AABBCCDD\r"),
    ("cat tmp:hello.tmp", b"cat tmp:hello.tmp\r"),
    ("cat nosuch.txt", b"cat nosuch.txt\r"),
    ("quit", b"quit\r"),
]


def free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    p = s.getsockname()[1]
    s.close()
    return p


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--esp", required=True)
    ap.add_argument("--disk", required=True)
    ap.add_argument("--log", required=True)
    ap.add_argument("--qemu", default="C:/Program Files/qemu/qemu-system-x86_64.exe")
    ap.add_argument("--ovmf-code", default="C:/Program Files/qemu/share/edk2-x86_64-code.fd")
    ap.add_argument("--ovmf-vars-src", default="C:/Program Files/qemu/share/edk2-i386-vars.fd")
    ap.add_argument("--vars-out", default=None)
    ap.add_argument("--timeout", type=int, default=900)
    ap.add_argument("--memory", default="256M")
    ap.add_argument("--intremap", default="on")
    args = ap.parse_args()

    global SCRIPT
    if os.environ.get("L2_SESSION", "a") == "b":
        SCRIPT = SCRIPT_B

    port = free_port()
    vars_out = args.vars_out or os.path.join(os.path.dirname(os.path.abspath(args.log)),
                                             "OVMF_VARS-l2.fd")
    with open(args.ovmf_vars_src, "rb") as f:
        blob = f.read()
    with open(vars_out, "wb") as f:
        f.write(blob)

    iommu = "intel-iommu,intremap=%s" % args.intremap
    try:
        help_out = subprocess.run([args.qemu, "-device", "intel-iommu,help"],
                                  capture_output=True, text=True, timeout=60).stdout
        if "dma-translation" in help_out:
            iommu = "intel-iommu,dma-translation=on,intremap=%s" % args.intremap
    except Exception as exc:  # noqa: BLE001
        print("[harness] iommu probe failed: %r" % (exc,), flush=True)

    cmd = [
        args.qemu,
        "-accel", "tcg", "-cpu", "max",
        "-machine", "q35",
        "-m", args.memory,
        "-smp", "1",
        "-monitor", "none",
        "-no-reboot", "-no-shutdown",
        "-display", "none",
        "-serial", "tcp:127.0.0.1:%d,server=on,wait=off" % port,
        "-drive", "if=pflash,format=raw,readonly=on,file=%s" % args.ovmf_code,
        "-drive", "if=pflash,format=raw,file=%s" % vars_out,
        "-drive", "format=raw,file=fat:rw:%s" % args.esp,
        "-drive", "file=%s,if=none,id=testdrv,format=raw" % args.disk,
        "-device", "virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on",
        "-device", iommu,
    ]
    print("[harness] qemu: %s" % " ".join(cmd), flush=True)

    logf = open(args.log, "wb")
    proc = subprocess.Popen(cmd, stdout=logf, stderr=subprocess.STDOUT)
    print("[harness] qemu pid=%d port=%d" % (proc.pid, port), flush=True)

    deadline = time.time() + args.timeout
    sock = None
    while time.time() < deadline:
        if proc.poll() is not None:
            print("[harness] qemu exited early: %s" % proc.returncode, flush=True)
            break
        try:
            sock = socket.create_connection(("127.0.0.1", port), timeout=5)
            break
        except OSError:
            time.sleep(0.5)
    if sock is None:
        print("[harness] could not connect to COM1 socket", flush=True)
        proc.kill()
        logf.close()
        return 1
    sock.setblocking(False)

    buf = bytearray()
    marks = []          # (label, byte offset at injection, prompt count before)
    prompts = 0
    idx = 0
    last_send = time.time()
    sent_lf = False
    state_log = open(args.log + ".drive.txt", "w")
    while time.time() < deadline and idx < len(SCRIPT) and proc.poll() is None:
        try:
            chunk = sock.recv(65536)
            if chunk:
                buf += chunk
        except BlockingIOError:
            chunk = None
        except OSError:
            break
        prompts = buf.count(PROMPT)
        if not sent_lf and prompts >= 1:
            sock.sendall(b"\r")
            sent_lf = True
            print("[harness] prompt up after %d bytes; sent LF" % len(buf), flush=True)
            last_send = time.time()
        # Gate: command i is sent once the guest has answered i-1 (its
        # own prompt reprint).  Generous per-command slack under TCG.
        if sent_lf and idx < len(SCRIPT) and prompts >= idx + 2:
            label, raw = SCRIPT[idx]
            sock.sendall(raw)
            marks.append((label, len(buf), prompts))
            print("[harness] inject %s @%d (prompts=%d)" % (label, len(buf), prompts),
                  flush=True)
            state_log.write("inject %s offset=%d prompts=%d\n" % (label, len(buf), prompts))
            state_log.flush()
            idx += 1
            last_send = time.time()
        time.sleep(0.05)
        if time.time() - last_send > 240:
            print("[harness] idle timeout at command %d" % idx, flush=True)
            break

    # Drain whatever is still buffered.
    end = time.time() + 20
    while time.time() < end:
        try:
            chunk = sock.recv(65536)
            if not chunk:
                break
            buf += chunk
        except BlockingIOError:
            time.sleep(0.1)
        except OSError:
            break
    try:
        sock.close()
    except OSError:
        pass

    with open(args.log, "wb") as f:
        f.write(bytes(buf))
    print("[harness] captured %d bytes, %d/%d commands injected"
          % (len(buf), idx, len(SCRIPT)), flush=True)

    proc.terminate()
    try:
        proc.wait(timeout=10)
    except subprocess.TimeoutExpired:
        proc.kill()
    logf.close()
    state_log.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
