#!/usr/bin/env python3
"""Attach the caller's terminal to a veridian QEMU COM1 pipe pair.

The runner's `-chardev pipe,id=com1,path=<base>` backend makes
`<base>.out` the guest's TX stream and `<base>.in` its RX. This tool
ties the two ends of your terminal to those FIFOs so a person can sit
at `veridian> ` and type -- echo, line editing and command output all
run on the guest's console domain.

Detach: Ctrl-] (0x1d), or close stdin. The VM keeps running only as
long as the attach lives -- the runner kills QEMU when this exits.

Flags:
  --log PATH        append the guest TX stream to PATH (the iteration
                    log -- the same bytes the scripted mode's `cat`
                    drain writes).
  --feed-on TEXT    write a single LF to the guest when TEXT first
                    appears in the TX stream (default 'U3WIRE' -- the
                    console evidence client's banner; its READ poll
                    then closes the door epoch for the shell).
  --timeout SEC     auto-detach after SEC (default: none).
  --quiet           suppress the [attach] status lines on stderr.
"""
import argparse
import os
import select
import sys
import termios
import time
import tty

DETACH_BYTE = b"\x1d"  # Ctrl-]


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("serial_base", help="COM1 pipe base path (base.out / base.in)")
    ap.add_argument("--log", default=None, help="append guest TX bytes to this file")
    ap.add_argument("--feed-on", default="U3WIRE", help="feed one LF when this text appears (default: U3WIRE; '' disables)")
    ap.add_argument("--timeout", type=float, default=0, help="auto-detach after seconds")
    ap.add_argument("--quiet", action="store_true")
    args = ap.parse_args()

    out_path = args.serial_base + ".out"
    in_path = args.serial_base + ".in"
    log_f = open(args.log, "ab", buffering=0) if args.log else None

    def note(msg: str) -> None:
        if not args.quiet:
            sys.stderr.write(msg + "\n")
            sys.stderr.flush()

    note(f"[attach] {args.serial_base} -- veridian serial console (Ctrl-] detaches)")

    # .out is the guest TX FIFO: QEMU is its writer. O_RDONLY is
    # enough -- a writer (QEMU) is already attached once boot starts;
    # the open itself blocks until then, which is the desired wait.
    out_fd = os.open(out_path, os.O_RDONLY | os.O_NONBLOCK)
    # .in is the guest RX FIFO: QEMU is its reader. O_WRONLY rendez-
    # vous with that reader (the runner also holds an RDWR fd open, so
    # this never wedges even mid-boot).
    in_fd = os.open(in_path, os.O_WRONLY | os.O_NONBLOCK)

    stdin_fd = sys.stdin.fileno()
    stdin_is_tty = os.isatty(stdin_fd)
    saved_term = None
    if stdin_is_tty:
        saved_term = termios.tcgetattr(stdin_fd)
        tty.setraw(stdin_fd)

    deadline = time.monotonic() + args.timeout if args.timeout else None
    feed_marker = args.feed_on.encode() if args.feed_on else b""
    fed = False
    tail = b""  # rolling TX tail for the feed marker
    rc = 0
    try:
        while True:
            if deadline and time.monotonic() > deadline:
                note("[attach] timeout -- detaching")
                rc = 2
                break
            rset = [out_fd, stdin_fd]
            try:
                r, _, _ = select.select(rset, [], [], 0.2)
            except InterruptedError:
                continue
            for fd in r:
                if fd == out_fd:
                    try:
                        chunk = os.read(out_fd, 65536)
                    except BlockingIOError:
                        continue
                    except OSError:
                        chunk = b""
                    if not chunk:
                        # Writer count hit zero -- QEMU is gone.
                        note("[attach] guest closed the wire (VM exited)")
                        rc = 3
                        return rc
                    os.write(sys.stdout.fileno(), chunk)
                    if log_f:
                        log_f.write(chunk)
                    if not fed and feed_marker:
                        tail = (tail + chunk)[-4096:]
                        if feed_marker in tail:
                            try:
                                os.write(in_fd, b"\n")
                                fed = True
                                note("[attach] fed LF (console evidence client's READ poll)")
                            except OSError:
                                pass
                else:
                    try:
                        data = os.read(stdin_fd, 4096)
                    except BlockingIOError:
                        continue
                    except OSError:
                        data = b""
                    if not data:
                        note("[attach] stdin closed -- detaching")
                        return 0
                    if DETACH_BYTE in data:
                        note("[attach] Ctrl-] -- detaching")
                        return 0
                    # Forward everything else verbatim -- the guest's
                    # line discipline owns editing semantics.
                    try:
                        os.write(in_fd, data)
                    except OSError:
                        note("[attach] RX write failed (VM gone?)")
                        return 3
    finally:
        if saved_term is not None:
            termios.tcsetattr(stdin_fd, termios.TCSADRAIN, saved_term)
        try:
            os.close(out_fd)
        except OSError:
            pass
        try:
            os.close(in_fd)
        except OSError:
            pass
        if log_f:
            log_f.close()
    return rc


if __name__ == "__main__":
    sys.exit(main())
