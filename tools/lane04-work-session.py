#!/usr/bin/env python3
# lane04-work-session.py — scripted COM2 (guest ttyS1) work session.
#
# Same honest label as lane04-com2-session.py: scripted I/O over the
# emulated UART, not a manual terminal. Runs INSIDE WSL2 against the
# unix socket QEMU's second -serial backend serves.
#
# Difference: instead of a fixed 3-command exchange, this driver runs a
# numbered command sequence where each command is wrapped as
#     <cmd> ; echo ==Dn==
# and the driver waits for "\n==Dn==" in the byte stream (the sentinel
# never appears inside the echoed input line, which always has text in
# front of it on its line). The last command needn't carry a sentinel
# (typically `exit`).
#
# usage: lane04-work-session.py <socket> <transcript> <timeout_s> [cmd-file]
#   cmd-file: one guest command per line; blank lines / # comments skip.
#   Without cmd-file the built-in default work sequence is used.
import socket
import sys
import time

DEFAULT_COMMANDS = [
    "uname -a",
    # This Alpine virt kernel ships without procfs (mount -> ENODEV):
    # /proc/filesystems absent is itself honest evidence; sysfs stands in.
    "ls /proc 2>&1 | head -2",
    "cat /sys/devices/system/cpu/online",
    "dmesg | head -5",
    "ls -la /",
    "/bin/lane04-workload; echo WL_RC=$?",
    "date +%s",
    "/bin/spinsleep sleep 1000",
    "/bin/spinsleep alt 300 4",
    # HLT-bound probe: a pure-spin hog in the background CANNOT be
    # preempted without a periodic VM-exit source — the sleeper can't
    # even reach its nanosleep call until the hog exits. Evidence is
    # ORDERING: `hog done` before `sleep actual` means HLT-bound
    # (sleeper only ran post-hog — its ~2s window is all post-hog);
    # `sleep actual` before `hog done` means the guest preempted the
    # hog and let the sleeper complete mid-spin.
    "/bin/spinsleep hog 3000 & /bin/spinsleep sleep 2000",
    "wait; echo HOG_DONE",
    "date +%s",
    "exit",
]


def main() -> int:
    if len(sys.argv) < 4:
        print("usage: lane04-work-session.py <sock> <transcript> <timeout> [cmd-file]",
              file=sys.stderr)
        return 2
    sock_path, out_path = sys.argv[1], sys.argv[2]
    deadline = time.time() + float(sys.argv[3])

    commands = list(DEFAULT_COMMANDS)
    if len(sys.argv) > 4:
        with open(sys.argv[4], "r") as f:
            commands = [l.rstrip("\n") for l in f
                        if l.strip() and not l.lstrip().startswith("#")]

    transcript = open(out_path, "wb")

    def stamp(msg: str) -> None:
        line = f"[{time.time():.3f}] {msg}\n"
        transcript.write(line.encode())
        transcript.flush()
        sys.stderr.write(line)
        sys.stderr.flush()

    # Connect (retry until the QEMU socket appears or the deadline lapses).
    sock = None
    while time.time() < deadline:
        try:
            sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
            sock.connect(sock_path)
            break
        except OSError:
            if sock is not None:
                sock.close()
            sock = None
            time.sleep(0.5)
    if sock is None:
        stamp("FAIL: could not connect to com2 socket")
        return 1
    sock.setblocking(False)
    stamp(f"connected {sock_path}")

    buf = bytearray()

    def seen(needle: bytes) -> bool:
        return needle in buf

    def send(cmd: bytes) -> None:
        stamp(f">>> send {cmd!r}")
        sock.sendall(cmd)

    # Phase -1: liveness probe — a bare newline re-prompts if the banner
    # already scrolled past before we connected.
    sock.sendall(b"\n")
    stamp("sent probe newline")

    # Phase 0: wait for the shell prompt; phases 1..N send commands.
    phase = 0
    sent = 0
    total = len(commands)
    drain_until = None
    per_step_deadline = deadline

    while time.time() < min(deadline, per_step_deadline):
        try:
            data = sock.recv(4096)
            if data:
                buf.extend(data)
                transcript.write(data)
                transcript.flush()
            elif data == b"":
                stamp("socket closed by peer")
                break
        except BlockingIOError:
            pass
        except OSError as e:
            stamp(f"recv error: {e}")
            break

        if phase == 0 and (seen(b"ttyS1 attached") or seen(b"# ")):
            phase = 1
            continue

        if phase == 1 and sent < total:
            cmd = commands[sent]
            if sent == total - 1:
                send(cmd.encode() + b"\n")
                sent += 1
                drain_until = time.time() + 5.0
            else:
                marker = f"==D{sent + 1}=="
                send(cmd.encode() + f" ; echo {marker}\n".encode())
                sent += 1
                phase = 2
                per_step_deadline = time.time() + 120.0  # per-command bound
                continue
        elif phase == 2:
            if seen(f"\n==D{sent}==".encode()):
                phase = 1
                per_step_deadline = deadline
                continue
        if drain_until is not None and time.time() > drain_until:
            stamp("drained after final command — done")
            break

        time.sleep(0.05)

    stamp(f"done: commands_sent={sent}/{total} bytes={len(buf)}")
    transcript.write(b"\n[client] end of transcript\n")
    transcript.close()
    sock.close()
    # Success = every sentinel-bearing command completed.
    return 0 if sent >= total else 1


if __name__ == "__main__":
    sys.exit(main())
