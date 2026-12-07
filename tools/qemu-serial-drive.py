#!/usr/bin/env python3
"""qemu-serial-drive.py -- drive the VeridianOS COM1 shell on a host whose
QEMU cannot consume the runner's POSIX `-chardev pipe` FIFO pair (native
Windows QEMU is a win32 binary; MSYS mkfifo nodes are not openable by it).

Same contract as tools/run-userland-tcg.sh's scripted session, different
transport: COM1 rides a TCP `-chardev socket` instead of a FIFO pair, the
guest's TX bytes are appended verbatim to --log, and each command is
injected only after the previous one's `veridian> ` prompt is seen --
prompt-gated, never wall-clock, so TCG jitter cannot desync the session.

The image half (ESP + initramfs + D1 disk) comes from the runner's own
staging path: `tools/run-userland-tcg.sh --stage-only`, which prints
`esp_dir=`, `blk_disk=`, `ovmf_code=`, `ovmf_vars=`. OVMF is booted as a
split pflash CODE (readonly) + VARS pair; the VARS file is copied to a
runtime file first so the pristine copy is never written by the guest.

Exit: 0 when the last command's prompt landed (the guest keeps running
and is then terminated -- `quit` parks the shell, it does not halt the
machine), 2 on timeout, 1 on a driver/QEMU failure.
"""

import argparse
import importlib.util
import os
import re
import shutil
import socket
import subprocess
import sys
import time
from pathlib import Path

_spec = importlib.util.spec_from_file_location(
    "serial_prompt_relay",
    Path(__file__).with_name("serial_prompt_relay.py"),
)
_serial_prompt_relay = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_serial_prompt_relay)
PromptRelay = _serial_prompt_relay.PromptRelay
PROMPT = _serial_prompt_relay.DEFAULT_PROMPT

DETACH_BYTE = b"\x1d"  # Ctrl-]


def select_interactive_input_path(is_tty: bool) -> tuple[str, object | None]:
    """Pick the raw-input backend (F-L1-RAWINPUT-1). Returns (path, saved_termios)."""
    saved_tty = None
    input_path = "line-buffered"
    if is_tty:
        try:
            import termios
            import tty

            saved_tty = termios.tcgetattr(sys.stdin.fileno())
            tty.setraw(sys.stdin.fileno())
            input_path = "termios-raw"
        except Exception:  # pragma: no cover - platform dependent
            try:
                import msvcrt  # noqa: F401

                input_path = "msvcrt-raw"
            except Exception:
                input_path = "line-buffered"
    return input_path, saved_tty


def read_interactive_unit(input_path: str) -> bytes:
    """One input unit, or b'' at EOF. Raw paths yield one character."""
    if input_path == "msvcrt-raw":
        import msvcrt

        ch = msvcrt.getwch()
        if ch in ("\x00", "\xe0"):  # extended key: swallow its scan code
            msvcrt.getwch()
            return b""
        return ch.encode("latin-1", "ignore")
    return os.read(sys.stdin.fileno(), 1)


def drain_host_input_to_com1(sendall, pop_byte, *, ignore_eof: bool = False):
    """Drain ready host keystrokes to COM1 (the interactive loop's host->guest leg).

    ``pop_byte()`` returns one ``bytes`` object (usually length 1), raises
    ``queue.Empty`` when nothing is ready, or ``None`` at stdin EOF.

    Returns ``(status, burst)`` where ``status`` is ``"ok"``, ``"ignored_eof"``,
    ``"eof"``, or ``"ctrl]"``, and ``burst`` is the concatenation forwarded
    this drain.
    """
    import queue

    burst = bytearray()
    while True:
        try:
            b = pop_byte()
        except queue.Empty:
            break
        if b is None:
            if ignore_eof:
                return "ignored_eof", bytes(burst)
            return "eof", bytes(burst)
        if b == DETACH_BYTE:
            return "ctrl]", bytes(burst)
        sendall(b)
        burst += b
    return "ok", bytes(burst)


def interactive_com1_recv_outcome(*, chunk: bytes | None, timed_out: bool) -> str:
    """Classify one blocking COM1 ``recv`` in ``run_interactive``.

    * ``timed_out`` (``socket.timeout``) → ``"wait"`` — keep the session.
    * zero-length ``chunk`` → ``"closed"`` — peer closed COM1, detach now.
    * non-empty ``chunk`` → ``"forward"`` — guest TX to log/stdout/relay.
    """
    if timed_out:
        return "wait"
    if chunk == b"":
        return "closed"
    return "forward"


def to_win_path(path, cygpath):
    """Native QEMU needs a Windows path; MSYS tools speak /c/... ."""
    if cygpath and not re.match(r"^[A-Za-z]:[\\/]", path):
        try:
            out = subprocess.run([cygpath, "-w", path], capture_output=True,
                                 text=True, check=True).stdout.strip()
            if out:
                return out
        except Exception:
            pass
    return path


def run_interactive(args, conn, proc, qlog, funcs, note):
    """Attach the host's stdin/stdout to COM1 — a person (or an operator
    feeding stdin) types at the guest's own line discipline.

    No command list exists here: bytes are forwarded as they arrive, the
    guest echoes them (`rx_echo`) and prints `veridian> ` when it is ready.
    Detach: EOF on stdin, Ctrl-] (also on a pipe), or SIGINT; the guest is
    terminated (it parks on `quit`, it does not halt).

    Honesty note for any evidence produced this way: this is an OPERATOR
    OVER A PIPE/TTY, not a human at a physical keyboard -- nothing about
    QEMU distinguishes the two, but the claim must not be upgraded.
    """
    import queue
    import threading

    log = open(args.log, "ab")
    funcs_note = note
    stdin_bytes = getattr(sys.stdin, "buffer", None)
    if stdin_bytes is None:
        funcs_note("no stdin buffer available")
        return 1

    is_tty = False
    try:
        is_tty = sys.stdin.isatty()
    except Exception:
        pass
    # F-L1-RAWINPUT-1: character-at-a-time input, guest-side echo.
    input_path, saved_tty = select_interactive_input_path(is_tty)
    if args.operator_port:
        funcs_note(f"operator channel also available on 127.0.0.1:{args.operator_port}")
    funcs_note(f"input path: {input_path}")

    q = queue.Queue()
    eof = threading.Event()

    def reader():
        while not eof.is_set():
            try:
                b = read_interactive_unit(input_path)
            except KeyboardInterrupt:  # Ctrl-C in a Windows console
                eof.set()
                q.put(None)
                break
            except Exception:
                break
            if not b:
                if input_path == "msvcrt-raw":
                    continue  # swallowed extended-key code, not EOF
                eof.set()
                q.put(None)
                break
            q.put(b)

    threading.Thread(target=reader, daemon=True).start()

    kick = args.kick_marker.encode() if args.kick_marker else b""
    kicked = not kick
    relay = PromptRelay(prompt=PROMPT)
    deadline = time.time() + args.timeout
    out = getattr(sys.stdout, "buffer", None)
    conn.settimeout(0.2)

    op_listen = None
    op_conn = None
    if args.operator_port:
        op_listen = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        op_listen.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        op_listen.bind(("127.0.0.1", args.operator_port))
        op_listen.listen(1)
        op_listen.setblocking(False)
        funcs_note(f"operator channel listening on 127.0.0.1:{args.operator_port}")
    funcs_note("attached: type at the guest (detach: EOF / Ctrl-] / SIGINT)")
    try:
        while time.time() < deadline:
            if op_listen is not None:
                if op_conn is None:
                    try:
                        op_conn, peer = op_listen.accept()
                        op_conn.setblocking(False)
                        funcs_note(f"operator connected: {peer[0]}:{peer[1]}")
                    except BlockingIOError:
                        pass
                if op_conn is not None:
                    try:
                        data = op_conn.recv(4096)
                    except BlockingIOError:
                        data = None
                    except OSError as exc:
                        funcs_note(f"operator recv error: {exc!r}")
                        data = b""
                    if data:
                        if DETACH_BYTE in data:
                            funcs_note("operator sent 0x1d -- detaching")
                            return 0
                        conn.sendall(data)
                        if funcs:
                            funcs.write("op:" + repr(data) + "\n")
                            funcs.flush()
                        funcs_note(f"operator typed: {data!r}")
                    elif data == b"":
                        try:
                            op_conn.close()
                        except OSError:
                            pass
                        op_conn = None

            status, burst = drain_host_input_to_com1(
                conn.sendall,
                q.get_nowait,
                ignore_eof=bool(args.operator_port),
            )
            if status == "ignored_eof":
                funcs_note("stdin EOF -- ignored (operator channel active)")
            elif status == "eof":
                funcs_note("stdin EOF -- detaching")
                return 0
            elif status == "ctrl]":
                funcs_note("Ctrl-] -- detaching")
                return 0
            if burst:
                if funcs:
                    for i in range(len(burst)):
                        funcs.write(repr(burst[i : i + 1]) + "\n")
                    funcs.flush()
                funcs_note(f"stdin burst ({len(burst)}B): {burst!r}")

            timed_out = False
            chunk = b""
            try:
                chunk = conn.recv(65536)
            except socket.timeout:
                timed_out = True
            except OSError as exc:
                funcs_note(f"recv error: {exc!r}")
                return 1
            recv_action = interactive_com1_recv_outcome(
                chunk=chunk, timed_out=timed_out
            )
            if recv_action == "wait":
                continue
            if recv_action == "closed":
                funcs_note("COM1 socket closed -- detaching")
                return 0
            log.write(chunk)
            log.flush()
            relay.ingest(chunk)
            if out is not None:
                out.write(chunk)
                out.flush()
            if not kicked and kick in relay.buffer:
                conn.sendall(b"\n")
                kicked = True
                funcs_note(f"sent: arming LF (marker seen: {args.kick_marker})")
        funcs_note("session timeout -- detaching")
        return 2
    finally:
        if saved_tty is not None:
            try:
                import termios

                termios.tcsetattr(sys.stdin.fileno(), termios.TCSADRAIN, saved_tty)
            except Exception:
                pass
        log.close()
        conn.close()
        if not args.keep_running:
            proc.terminate()
            try:
                proc.wait(timeout=15)
            except subprocess.TimeoutExpired:
                proc.kill()
        qlog.close()
        if funcs:
            funcs.close()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--esp", required=True, help="staged ESP directory")
    ap.add_argument("--disk", required=True, help="VRD1FS D1 disk image")
    ap.add_argument("--ovmf-code", required=True)
    ap.add_argument("--ovmf-vars", required=True)
    ap.add_argument("--log", required=True, help="serial log (guest TX, verbatim)")
    ap.add_argument("--qemu", default="qemu-system-x86_64")
    ap.add_argument("--funcs-log", default="", help="driver-side transcript")
    ap.add_argument("--commands", default="help\nls\ncat hello.txt\nps\nquit")
    ap.add_argument("--timeout", type=float, default=420.0)
    ap.add_argument("--boot-timeout", type=float, default=600.0,
                    help="seconds to wait for the first prompt; a contended TCG "
                         "host took ~5 min per boot here, so the default is generous")
    ap.add_argument("--port", type=int, default=45901)
    ap.add_argument("--memory", type=int, default=256)
    ap.add_argument("--intremap", default="on")
    ap.add_argument("--dma-translation", default="on")
    ap.add_argument("--operator-port", type=int, default=0,
                    help="with --interactive: also listen on 127.0.0.1:PORT for "
                         "an operator connection carrying keystrokes (each "
                         "connection may type one or more lines; 0x1d detaches)")
    ap.add_argument("--interactive", action="store_true",
                    help="attach stdin/stdout to COM1 instead of injecting a "
                         "command list: a person/operator types at the guest")
    ap.add_argument("--kick-marker", default="[CONSOLE] irq4 armed",
                    help="send the arming LF once this marker is on the wire "
                         "(empty = send immediately at connect)")
    ap.add_argument("--stop-markers", default="[SHELL] parked",
                    help="comma-separated completion markers that end the run "
                         "after the last command (quit parks: no prompt follows)")
    ap.add_argument("--settle", type=float, default=60.0,
                    help="seconds allowed after the last command for a stop marker")
    ap.add_argument("--keep-running", action="store_true",
                    help="leave QEMU alive after the script (forensics)")
    args = ap.parse_args()

    cygpath = shutil.which("cygpath")
    qemu = args.qemu
    if os.path.exists(qemu):
        qemu = to_win_path(os.path.abspath(qemu), cygpath)

    vars_runtime = os.path.splitext(args.ovmf_vars)[0] + "-runtime.fd"
    shutil.copyfile(args.ovmf_vars, vars_runtime)

    funcs = open(args.funcs_log, "w", encoding="utf-8") if args.funcs_log else None

    def note(msg):
        line = f"[drive {time.strftime('%H:%M:%S')}] {msg}"
        print(line, flush=True)
        if funcs:
            funcs.write(line + "\n")
            funcs.flush()

    iommu = f"intel-iommu,dma-translation={args.dma_translation},intremap={args.intremap}"
    cmd = [
        qemu,
        "-accel", "tcg", "-cpu", "max",
        "-machine", "q35",
        "-m", f"{args.memory}M",
        "-smp", "1",
        "-chardev", f"socket,id=com1,host=127.0.0.1,port={args.port},server=on,wait=on,nodelay=on",
        "-serial", "chardev:com1",
        "-monitor", "none",
        "-no-reboot", "-no-shutdown",
        "-device", iommu,
        "-drive", f"if=pflash,format=raw,readonly=on,file={to_win_path(os.path.abspath(args.ovmf_code), cygpath)}",
        "-drive", f"if=pflash,format=raw,file={to_win_path(os.path.abspath(vars_runtime), cygpath)}",
        "-drive", f"format=raw,file=fat:rw:{to_win_path(os.path.abspath(args.esp), cygpath)}",
        "-drive", f"file={to_win_path(os.path.abspath(args.disk), cygpath)},if=none,id=testdrv,format=raw",
        "-device", "virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on",
        "-display", "none",
    ]
    note("qemu: " + " ".join(cmd))
    if funcs:
        funcs.write("qemu_argv=" + " ".join(cmd) + "\n")

    qlog = open(args.log + ".qemu-side.txt", "w", encoding="utf-8")
    proc = subprocess.Popen(cmd, stdout=qlog, stderr=subprocess.STDOUT)

    deadline = time.time() + args.timeout
    conn = None
    while time.time() < deadline:
        try:
            conn = socket.create_connection(("127.0.0.1", args.port), timeout=2.0)
            break
        except OSError:
            if proc.poll() is not None:
                note(f"QEMU exited early rc={proc.returncode}; see {args.log}.qemu-side.txt")
                qlog.close()
                return 1
            time.sleep(0.5)
    if conn is None:
        note("no COM1 socket connection")
        proc.terminate()
        qlog.close()
        return 1
    conn.settimeout(0.5)
    note("COM1 socket connected")

    if args.interactive:
        return run_interactive(args, conn, proc, qlog, funcs, note)

    commands = [c for c in args.commands.split("\n") if c.strip() != ""]
    log = open(args.log, "wb")
    relay = PromptRelay(prompt=PROMPT)
    got = relay.buffer
    prompts = 0
    sent = 0
    boot_deadline = time.time() + args.boot_timeout
    stop_markers = [m for m in args.stop_markers.split(",") if m]
    settle_deadline = float("inf")
    kick = args.kick_marker.encode() if args.kick_marker else b""
    # The console's rx worker arms on the first LF (irq4 fire leg), and the
    # console's own boot evidence client holds the single-requester epoch
    # through its READ poll leg. An LF sent before the UART is initialised
    # is lost: that leg then polls to its 1<<22 bound, holding the epoch for
    # the whole boot while the shell's HELLO spins on `busy`. Gate the kick
    # on the arming marker (observed: an early LF cost ~1.6 MB of
    # `[CONSOLE] ERR op=0x60 reason=busy` lines before the first prompt).
    kicked = not kick
    if kicked:
        conn.sendall(b"\n")
        note("sent: bare LF (immediate)")

    while time.time() < deadline:
        timed_out = False
        chunk = b""
        try:
            chunk = conn.recv(65536)
        except socket.timeout:
            timed_out = True
        except OSError as exc:
            note(f"recv error: {exc!r}")
            break
        recv_action = interactive_com1_recv_outcome(
            chunk=chunk, timed_out=timed_out
        )
        if recv_action == "wait":
            if proc.poll() is not None:
                note(f"QEMU exited rc={proc.returncode} after {len(got)} bytes")
                break
            continue
        if recv_action == "closed":
            note("COM1 socket closed -- stopping the guest")
            break
        log.write(chunk)
        log.flush()
        relay.ingest(chunk)
        got = relay.buffer
        if not kicked and kick in got:
            conn.sendall(b"\n")
            kicked = True
            note(f"sent: bare LF (kick marker seen: {args.kick_marker})")
        if sent >= len(commands) and any(m.encode() in got for m in stop_markers):
            hit = [m for m in stop_markers if m.encode() in got]
            note(f"stop marker(s) observed: {hit} -- stopping the guest")
            if funcs:
                funcs.write(f"prompts={prompts}\nsent={sent}\nbytes={len(got)}\n")
            if not args.keep_running:
                proc.terminate()
            try:
                proc.wait(timeout=15)
            except subprocess.TimeoutExpired:
                proc.kill()
            log.close()
            conn.close()
            qlog.close()
            if funcs:
                funcs.close()
            return 0
        if time.time() > settle_deadline:
            note("settle timeout after the last command -- stopping")
            break
        while relay.prompt_count > prompts:
            prompts += 1
            note(f"prompt #{prompts} observed ({len(got)} bytes)")
            if sent < len(commands) and relay.may_send_next(sent):
                relay.send_line(conn.sendall, commands[sent])
                note(f"sent: {commands[sent]}")
                sent += 1
                if sent == len(commands):
                    settle_deadline = time.time() + args.settle
            elif sent >= len(commands):
                note("script complete -- stopping the guest")
                if funcs:
                    funcs.write(f"prompts={prompts}\nsent={sent}\nbytes={len(got)}\n")
                if not args.keep_running:
                    proc.terminate()
                try:
                    proc.wait(timeout=15)
                except subprocess.TimeoutExpired:
                    proc.kill()
                log.close()
                conn.close()
                qlog.close()
                if funcs:
                    funcs.close()
                return 0
        if prompts == 0 and time.time() > boot_deadline:
            note("boot timeout: no `veridian> ` prompt")
            break

    if funcs:
        funcs.write(f"prompts={prompts}\nsent={sent}\nbytes={len(got)}\n")
        funcs.write(f"timeout={time.time() >= deadline}\n")
    note(f"stopping: prompts={prompts} sent={sent} bytes={len(got)}")
    log.close()
    conn.close()
    if not args.keep_running:
        proc.terminate()
        try:
            proc.wait(timeout=15)
        except subprocess.TimeoutExpired:
            proc.kill()
    qlog.close()
    if funcs:
        funcs.close()
    return 2


if __name__ == "__main__":
    sys.exit(main())
