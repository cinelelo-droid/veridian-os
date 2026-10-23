#!/usr/bin/env python3
"""Lane-04 persistent guest-session evidence driver — proves the
`~.` park / `guest` reattach / `guest kill` lifecycle over QEMU's
stdio COM1 wire.

Same harness as tools/lane04-guest-console-session.py (QEMU serial over
pipes + the COM2 unix-socket scripted driver that completes the
boot-time smoke), but the phase machine exercises the *parked session*
semantics added by SYS_GUEST_RUN(op):

  0  wait "veridian> "                    -> "guest kill\\n"
  1  wait "no parked guest session"       -> "guest\\n"        (fresh boot)
  2  wait "~ #"                           -> "V=lane04persist; echo set[$V]\\n"
  3  wait "set[lane04persist]"            -> "~."              (detach -> park)
  4  wait "guest parked:"                 -> "guest\\n"        (reattach)
  5  wait "[guest] attaching" (2nd)       -> "\\recho RESUMED-[$V]\\n"
  6  wait "RESUMED-[lane04persist]"       -> "~."              (RESUME PROOF:
                                                             shell var V survived
                                                             the detach — only a
                                                             live same-shell can
                                                             print it)
  7  wait "guest parked:" (2nd)           -> "guest kill\\n"
  8  wait "torn down"                     -> "guest\\n"        (fresh after kill)
  9  wait "~ #" (2nd prompt)              -> "echo fresh[$V]\\n"
  10 wait "fresh[]"                       -> "~."              (FRESH PROOF:
                                                             V is empty — this
                                                             shell never saw the
                                                             first session's var)
  11 wait "guest parked:" (3rd)           -> "guest kill\\n"
  12 wait "torn down" (2nd)               -> "guest kill\\n"   (idempotent)
  13 wait "no parked guest session" (2nd) -> "echo HOST_BACK\\n"
  14 wait "HOST_BACK"                     -> done

Phases 5/6 are the resume proof: after a `~.` park the SAME busybox
shell is still blocked in read() — a CR re-prompts and the process-
local variable $V is intact.  Phase 10 is the negative control: after
`guest kill` + fresh boot the new shell's $V is empty.
"""

import argparse
import subprocess
import sys
import threading
import time
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent

QEMU_TEMPLATE = (
    "timeout --foreground {timeout}s qemu-system-x86_64 "
    "-m {memory}M "
    "-serial stdio "
    "-serial unix:/tmp/lane04-com2.sock,server=on,wait=off "
    "-no-reboot -no-shutdown "
    "-drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd "
    "-drive if=pflash,format=raw,file=/tmp/veridian-gpersist/OVMF_VARS.fd "
    "-drive format=raw,file=fat:rw:/tmp/veridian-gpersist/esp "
    "-display none "
    "-accel kvm "
    "-cpu host,migratable=off,+nx,+xsave,+svm,+npt,+nrip-save "
    "-smp {smp} "
    "-D /tmp/veridian-gpersist/qemu-debug.log -d int,cpu_reset; "
    "cp /tmp/veridian-gpersist/qemu-debug.log {dbglog} 2>/dev/null; true"
)

PHASES = (
    # (alternative markers waited-for, bytes sent on hit, human label,
    #  send-delay-s). Markers are tuples of alternatives: kernel serial
    # prints (registry/IPC spam) can interleave mid-line on COM1 and
    # split a long needle across runs — the byte-exact wait therefore
    # accepts any of several distinctive fragments.
    ((b"veridian> ", b"an> ", b"shell is live", b"Interactive shell"),
     b"guest kill\n", "host prompt -> 'guest kill' (nothing parked)", 0.0),
    ((b"no parked guest session", b"no parked"),
     b"guest\n", "kill empty -> 'guest' fresh boot", 0.0),
    ((b"~ #", b"BusyBox", b"ttyS1"),
     b"V=lane04persist; echo set[$V]\n", "guest ash -> set + echo marker", 0.0),
    ((b"set[lane04persist]", b"lane04persist]"),
     b"~.", "marker echoed -> '~.' detach", 0.0),
    # Parked/kill markers needle the *kernel* prints, not the shell's
    # c2p report lines — the shell report queues until the console
    # server's next <=5ms poll, while [GCONS] exit/enter/kill lines are
    # direct kernel serial writes (unraced). The shell lines still
    # appear later in the verbatim log; we just do not wait on them.
    ((b"parked=true", b"session #", b"parked"),
     b"guest\n", "parked report -> 'guest' reattach", 0.0),
    ((b"[GCONS] enter", b"COM1 claimed", b"GCONS] en"),
     b"\recho RESUMED-[$V]\n", "reattach -> CR + state probe", 2.0),
    ((b"RESUMED-[lane04persist]", b"[lane04persist]"),
     b"~.", "RESUME PROOF -> '~.' detach #2", 0.0),
    ((b"parked=true", b"session #", b"parked"),
     b"guest kill\n", "parked #2 -> 'guest kill'", 0.0),
    ((b"torn down", b"TornDown", b"kill done"),
     b"guest\n", "kill torn down -> 'guest' fresh boot", 0.0),
    ((b"~ #", b"BusyBox", b"ttyS1"),
     b"echo fresh[$V]\n", "fresh ash -> probe empty $V", 0.0),
    ((b"fresh[]", b"resh[]"),
     b"~.", "FRESH PROOF -> '~.' detach #3", 0.0),
    ((b"parked=true", b"session #", b"parked"),
     b"guest kill\n", "parked #3 -> 'guest kill' #2", 0.0),
    ((b"torn down", b"TornDown", b"kill done"),
     b"guest kill\n", "torn down #2 -> kill again (idempotent)", 0.0),
    ((b"no parked guest session", b"no parked", b"NoParked"),
     b"echo HOST_BACK\n", "kill empty #2 -> host echo", 0.0),
    ((b"HOST_BACK", b"HOST_"),
     None, "host echo output -> done", 0.0),
)


def stampf(transcript, msg):
    line = f"[{time.time():.3f}] {msg}\n"
    transcript.write(line.encode())
    transcript.flush()
    sys.stderr.write(line)
    sys.stderr.flush()


def wsl(distro, cmd, check=True, capture=True):
    res = subprocess.run(
        ["wsl", "-d", distro, "--", "bash", "-c", cmd],
        capture_output=capture,
        text=True,
    )
    if check and res.returncode != 0:
        raise RuntimeError(f"wsl cmd failed: {cmd}\n{res.stdout}\n{res.stderr}")
    return res


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--distro", default="Ubuntu")
    ap.add_argument("--timeout", type=int, default=600,
                    help="the full phase machine runs two more ~90 s "
                         "guest boots after the host-shell wait; 300 s "
                         "only ever reached phase 2")
    ap.add_argument("--memory", type=int, default=512,
                    help="512 matches lane04-run-work-wsl2.sh: the 96 MiB "
                         "guest window + kernel BSS no longer fits 256; a "
                         "parked session KEEPS its 96 MiB reserved")
    ap.add_argument("--smp", type=int, default=4)
    ap.add_argument("--transcript", default="")
    args = ap.parse_args()

    esp = REPO / "target" / "esp"
    if not (esp / "EFI" / "BOOT" / "BOOTX64.EFI").exists():
        print("[ERROR] target/esp not staged; run create-disk.ps1 first",
              file=sys.stderr)
        return 2

    ts_name = args.transcript or (
        REPO / "kernel" / "logs" / "lane04"
        / f"guest-persist-{time.strftime('%Y%m%d-%H%M%S')}.serial.txt"
    )
    ts_path = Path(ts_name)
    ts_path.parent.mkdir(parents=True, exist_ok=True)

    esp_wsl = wsl(
        args.distro, f"wslpath -u '{str(esp)}'"
    ).stdout.strip()
    com2_py_wsl = wsl(
        args.distro,
        f"wslpath -u '{str(REPO / 'tools' / 'lane04-com2-session.py')}'",
    ).stdout.strip()
    if not esp_wsl or esp_wsl == ".":
        print(f"[ERROR] could not map ESP path into WSL (got {esp_wsl!r})",
              file=sys.stderr)
        return 2

    wsl(args.distro, '''
        set -e
        [[ -e /dev/kvm ]] || { echo "HostKvmUnavailable: /dev/kvm missing"; exit 1; }
        command -v qemu-system-x86_64 >/dev/null || { echo "qemu missing"; exit 1; }
        [[ -r /usr/share/OVMF/OVMF_CODE_4M.fd ]] || { echo "OVMF missing"; exit 1; }
        rm -rf /tmp/veridian-gpersist
        mkdir -p /tmp/veridian-gpersist
        cp -r '%s' /tmp/veridian-gpersist/esp
        cp /usr/share/OVMF/OVMF_VARS_4M.fd /tmp/veridian-gpersist/OVMF_VARS.fd
        echo "[WSL2] staged esp+ovmf"
    ''' % esp_wsl)

    dbg_ts = str(ts_path.with_suffix(".qemu-int.log"))
    dbg_ts_wsl = wsl(
        args.distro, f"wslpath -u '{dbg_ts}'"
    ).stdout.strip()
    qemu = QEMU_TEMPLATE.format(
        timeout=args.timeout, memory=args.memory, smp=args.smp,
        dbglog=dbg_ts_wsl,
    )

    transcript = open(ts_path, "wb")
    stampf(transcript, f"launch: wsl -d {args.distro} -- bash -c {qemu!r}")

    proc = subprocess.Popen(
        ["wsl", "-d", args.distro, "--", "bash", "-c", qemu],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        bufsize=0,
    )

    com2_ts = str(ts_path.with_suffix(".com2-transcript.txt"))
    com2_ts_wsl = wsl(
        args.distro, f"wslpath -u '{com2_ts}'"
    ).stdout.strip()
    com2_proc = subprocess.Popen(
        ["wsl", "-d", args.distro, "--", "python3", com2_py_wsl,
         "/tmp/lane04-com2.sock", com2_ts_wsl, str(args.timeout)],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )

    buf = bytearray()
    buf_lock = threading.Lock()
    stop = threading.Event()

    def reader():
        try:
            while not stop.is_set():
                chunk = proc.stdout.read1(4096) if hasattr(
                    proc.stdout, "read1") else proc.stdout.read(4096)
                if not chunk:
                    break
                with buf_lock:
                    buf.extend(chunk)
                transcript.write(chunk)
                transcript.flush()
        except (OSError, ValueError):
            pass

    t = threading.Thread(target=reader, daemon=True)
    t.start()

    deadline = time.time() + args.timeout + 60
    cursor = 0  # match needles only at/after this offset

    def seen(needles):
        with buf_lock:
            found = -1
            for needle in needles:
                idx = buf.find(needle, cursor)
                if idx >= 0 and (found < 0 or idx < found):
                    found = idx
            return found

    def send(data: bytes) -> None:
        stampf(transcript, f">>> send {data!r}")
        proc.stdin.write(data)
        proc.stdin.flush()

    # Resend the PREVIOUS phase's trigger command when the current
    # marker stalls: a host-shell byte can be lost to COM1 FIFO overflow
    # during the arming window, and a lost `guest`/`guest kill`/probe
    # would otherwise stall the whole phase machine forever. Phases
    # that wait on a guest boot (after `guest`) get a longer window —
    # re-sending mid-boot would just hit GUEST_ACTIVE, but a resend
    # that arrives while a launch is already running is harmless.
    # phase -> stall seconds before resending PHASES[phase-1].payload:
    #   1: 'no parked' <- guest kill        (instant round-trip)
    #   2: '~ #'      <- guest fresh boot   (nested-KVM boot ~60-90s)
    #   3: 'set[..]'  <- var-set echo
    #   5: 'attaching'<- guest reattach     (resume, fast)
    #   8: 'torn down'<- guest kill
    #   9: '~ #'      <- guest fresh boot
    #  10: 'fresh[]'  <- echo probe
    #  12: 'torn down'<- guest kill
    #  13: 'no parked'<- guest kill
    #  14: 'HOST_BACK'<- echo
    # (Detach waits 4/7/11 and the RESUMED-probe wait 6 have their own
    # dedicated retries below.)
    RESEND_AFTER = {
        1: 15.0,
        2: 70.0,
        3: 15.0,
        5: 25.0,
        8: 20.0,
        9: 70.0,
        10: 15.0,
        12: 20.0,
        13: 15.0,
        14: 15.0,
    }

    phase = 0
    last_send_at = 0.0

    try:
        aborted = False
        while time.time() < deadline and phase < len(PHASES):
            # Host-side nested-virt limit: once L0 reports
            # `KVM internal error` the whole L1 VM is frozen — no
            # further phase can ever land. Abort immediately instead
            # of burning the resend window on a dead machine.
            with buf_lock:
                if buf.find(b"KVM internal error") >= 0:
                    stampf(
                        transcript,
                        "ABORT: KVM internal error (nested-virt L1 "
                        "emulation limit) — retry the whole run",
                    )
                    aborted = True
                    break
            needle, payload, label, delay = PHASES[phase]
            idx = seen(needle)
            if idx >= 0:
                stampf(transcript, f"phase {phase} hit ({label})")
                cursor = idx + len(needle)
                if payload is not None:
                    if delay:
                        # Let the kernel arm the console (launch-stack
                        # fill runs before the COM1 drain) so the probe
                        # bytes do not overflow the UART FIFO.
                        time.sleep(delay)
                    send(payload)
                    last_send_at = time.time()
                phase += 1
                continue
            # '~.' detach retry: if the send didn't land (BOL was not
            # where we expected), re-arm BOL with a CR and resend.
            if (
                phase in (4, 7, 11)
                and last_send_at
                and time.time() - last_send_at > 8.0
            ):
                stampf(transcript, "detach retry: send CR + '~.'")
                send(b"\r~.")
                last_send_at = time.time()
            # Resume-probe retry: the first send can lose bytes to the
            # FIFO during the arm window — resend the probe.
            if (
                phase == 6
                and last_send_at
                and time.time() - last_send_at > 12.0
            ):
                stampf(transcript, "resume-probe retry: send CR + echo")
                send(b"\recho RESUMED-[$V]\n")
                last_send_at = time.time()
            # Generic lost-byte resend: re-issue the trigger command of
            # the PREVIOUS phase when the response marker stalls. Only
            # phases listed in RESEND_AFTER resend; the command itself
            # is always idempotent for this phase machine.
            if (
                phase in RESEND_AFTER
                and last_send_at
                and time.time() - last_send_at > RESEND_AFTER[phase]
                and PHASES[phase - 1][1] is not None
            ):
                stampf(
                    transcript,
                    f"lost-byte resend: re-send {PHASES[phase - 1][1]!r}",
                )
                send(PHASES[phase - 1][1])
                last_send_at = time.time()
            time.sleep(0.05)

        done = phase >= len(PHASES) and not aborted
        drain_end = time.time() + (5.0 if done else 1.0)
        while time.time() < drain_end:
            time.sleep(0.1)

        stampf(transcript, f"phase={phase} bytes={len(buf)} done={done}")
        transcript.write(b"\n[client] end of transcript\n")
        transcript.close()
    finally:
        stop.set()
        try:
            com2_proc.wait(timeout=10)
        except subprocess.TimeoutExpired:
            com2_proc.terminate()
        try:
            proc.terminate()
        except OSError:
            pass
        wsl(args.distro,
            'pkill -f "qemu-system-x86_64.*veridian-gpersist" 2>/dev/null; true',
            check=False)

    return 0 if done else 1


if __name__ == "__main__":
    sys.exit(main())
