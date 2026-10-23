#!/usr/bin/env python3
"""Drive the VeridianOS shell over the QEMU TCP serial chardev.

Usage: python drive.py <port> <transcript-path> <cmd-file>

Connects to 127.0.0.1:<port>, waits for the shell prompt, then for the
virtio-blk self-test's terminal marker ('delete-busy'), then sends each
line of <cmd-file> one at a time waiting for a fresh 'veridian> ' after
each. Everything seen goes to the transcript and stdout.
"""
import socket, sys, time

PORT = int(sys.argv[1])
TRANSCRIPT = sys.argv[2]
CMDS = [l.rstrip("\n") for l in open(sys.argv[3], encoding="ascii") if l.strip()]

def connect():
    while True:
        try:
            s = socket.create_connection(("127.0.0.1", PORT), timeout=5)
            s.settimeout(2)
            return s
        except OSError:
            time.sleep(0.5)

def pump(s, buf, out):
    try:
        data = s.recv(4096)
    except socket.timeout:
        return buf
    if not data:
        raise RuntimeError("serial socket closed")
    buf += data
    out.write(data)
    out.flush()
    sys.stdout.buffer.write(data)
    sys.stdout.buffer.flush()
    return buf

def wait_for(s, buf, out, needle, deadline_s, label):
    n = needle.encode()
    t0 = time.time()
    while n not in buf:
        if time.time() - t0 > deadline_s:
            print(f"\n[driver] TIMEOUT waiting for {label!r} ({needle!r})")
            return False
        buf = pump(s, buf, out)
    print(f"\n[driver] saw {label!r} at +{time.time()-t0:.1f}s")
    return True

def main():
    out = open(TRANSCRIPT, "wb")
    s = connect()
    buf = b""
    print("[driver] connected; waiting for first 'veridian> ' (boot+bring-up)")
    if not wait_for(s, buf, out, "veridian> ", 900, "shell prompt"):
        sys.exit(2)
    # The virtio-blk D3 self-test owns the vfs server until its terminal
    # marker; ops landing mid-remount are the documented wedge hazard.
    print("[driver] waiting for self-test end marker '[D3] client delete-busy'")
    if not wait_for(s, buf, out, "[D3] client delete-busy", 1200, "self-test end"):
        print("[driver] proceeding anyway (chain may have finished quietly)")
    # Drain to the next prompt so step 0 starts from a clean shell.
    wait_for(s, buf, out, "veridian> ", 60, "post-selftest prompt")
    for i, cmd in enumerate(CMDS):
        print(f"\n[driver] step {i}: send {cmd!r}")
        s.sendall(cmd.encode("ascii") + b"\n")
        if not wait_for(s, buf, out, "veridian> ", 180, f"prompt after {cmd!r}"):
            break
        # The echoed command's newline may arrive in a later chunk; give the
        # response a beat to settle so the transcript isn't mid-write.
        time.sleep(0.3)
        buf = pump(s, buf, out)
    print("\n[driver] done")

if __name__ == "__main__":
    main()
