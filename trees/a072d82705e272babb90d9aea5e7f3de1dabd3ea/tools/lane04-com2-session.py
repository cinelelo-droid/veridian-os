#!/usr/bin/env python3
# lane04-com2-session.py — scripted COM2 (guest ttyS1) interaction.
#
# Runs INSIDE WSL2 (the QEMU -serial unix socket lives there). Connects
# to the socket server QEMU created, captures the full transcript to a
# file, waits for the guest shell banner/prompt, then drives a short
# command sequence and exits. This is scripted I/O over the emulated
# UART — honest label, not a manual terminal.
#
# usage: lane04-com2-session.py <socket-path> <transcript-out> [timeout]
#
# Phases:
#   0: wait for shell-ready evidence ("ttyS1 attached" banner or "# "
#      prompt) -> send "echo hello-from-guest\n"
#   1: wait for the command OUTPUT — "\nhello-from-guest" (the tty also
#      echoes the input line "echo hello-from-guest", which never has
#      "hello" right after a newline) -> send "uname -a\n"
#   2: wait for uname output containing "Linux" -> send "exit\n"
#   3: drain for a fixed window, then close
import socket
import sys
import time


def main() -> int:
    if len(sys.argv) < 3:
        print("usage: lane04-com2-session.py <sock> <transcript> [timeout]", file=sys.stderr)
        return 2
    sock_path = sys.argv[1]
    out_path = sys.argv[2]
    deadline = time.time() + (float(sys.argv[3]) if len(sys.argv) > 3 else 130.0)

    transcript = open(out_path, "wb")

    def stamp(msg: str) -> None:
        line = f"[{time.time():.3f}] {msg}\n"
        transcript.write(line.encode())
        transcript.flush()
        sys.stderr.write(line)
        sys.stderr.flush()

    # Connect (QEMU creates the socket at chardev init; retry until it
    # appears or the deadline lapses).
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
    phase = 0
    # Liveness probe: if the shell prompt already scrolled past before we
    # connected (server=nowait drops pre-client bytes), a bare newline
    # re-prompts — "\r\n~ # " lands in the transcript and arms phase 0.
    sock.sendall(b"\n")
    stamp("sent probe newline")

    def seen(needle: bytes) -> bool:
        return needle in buf

    def send(cmd: bytes) -> None:
        stamp(f">>> send {cmd!r}")
        sock.sendall(cmd)

    drain_until = None

    while time.time() < deadline:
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
            send(b"echo hello-from-guest\n")
            phase = 1
        elif phase == 1 and seen(b"\nhello-from-guest"):
            send(b"uname -a\n")
            phase = 2
        elif phase == 2 and seen(b"Linux"):
            send(b"exit\n")
            phase = 3
            drain_until = time.time() + 4.0
        elif phase == 3 and drain_until is not None and time.time() > drain_until:
            stamp("drained after exit — done")
            break

        time.sleep(0.05)

    stamp(f"phase={phase} bytes={len(buf)}")
    transcript.write(b"\n[client] end of transcript\n")
    transcript.close()
    sock.close()
    return 0 if phase >= 3 else 1


if __name__ == "__main__":
    sys.exit(main())
