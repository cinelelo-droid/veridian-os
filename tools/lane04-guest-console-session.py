#!/usr/bin/env python3
"""Lane-04 guest-console evidence driver — types real host-shell
keystrokes into QEMU's stdio COM1 wire and captures the transcript.

Same model as tools/check-serial-shell.py (QEMU serial over pipes) and
tools/lane04-com2-session.py (phase machine on transcripted bytes), but
the wire here is the *machine COM1* — the operator's own terminal — so
this exercises the full SYS_GUEST_RUN path: host shell `guest` verb,
kernel COM1 drain through the `~.` escape parser into the guest's
emulated COM2, guest COM2 TX mirrored back onto COM1, `~.` detach, and
host-shell restoration.

Two children run side by side (mirroring lane04-run-work-wsl2.sh):
  * QEMU via `wsl ... qemu -serial stdio -serial unix:com2.sock` — COM1
    is bidirectional stdio (this driver's pipes); COM2 is the unix
    socket the *boot-time scripted smoke* uses.
  * `tools/lane04-com2-session.py` inside the same WSL distro, attached
    to that socket — it completes the boot-time scripted session
    (`echo hello-from-guest`, `uname -a`, `exit`) so the payload powers
    off and kernel_main proceeds to the VeridianOS shell.

Phase machine on COM1 then proves the opt-in interactive path:
  0 wait "veridian> "                -> send "guest\n"
  1 wait "~ #" (guest busybox ash)   -> send "echo hello\n"
  2 wait "\nhello" output line       -> send "uname -a\n"
  3 wait "Linux " uname output       -> send "~." (BOL-escaped detach)
  4 wait "[guest] host shell restored"
                                     -> send "echo HOST_BACK\n"
  5 wait "HOST_BACK" output          -> success, drain briefly, exit 0

Markers are searched only *after* the previous phase's match position —
the boot-time smoke's `[SVM][UART2]` line mirror also prints `~ #`
shaped text, and without the cursor a stale prompt could false-arm the
interactive phases.
"""

import argparse
import subprocess
import sys
import tempfile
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
    "-drive if=pflash,format=raw,file=/tmp/veridian-gcons/OVMF_VARS.fd "
    "-drive format=raw,file=fat:rw:/tmp/veridian-gcons/esp "
    "-display none "
    "-accel kvm "
    "-cpu host,migratable=off,+nx,+xsave,+svm,+npt,+nrip-save "
    "-smp {smp} "
    "-D /tmp/veridian-gcons/qemu-debug.log -d int,cpu_reset"
)

PHASES = (
    # (marker waited-for, bytes sent on hit, human label)
    (b"veridian> ", b"guest\n", "host prompt -> 'guest'"),
    (b"~ #", b"echo hello\n", "guest ash prompt -> 'echo hello'"),
    (b"\nhello", b"uname -a\n", "guest echo output -> 'uname -a'"),
    (b"Linux ", b"~.", "uname output -> '~.' detach"),
    (b"[guest] host shell restored", b"echo HOST_BACK\n",
     "shell restored -> 'echo HOST_BACK'"),
    (b"HOST_BACK", None, "host echo output -> done"),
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
    ap.add_argument("--timeout", type=int, default=300)
    ap.add_argument("--memory", type=int, default=512,
                    help="512 matches lane04-run-work-wsl2.sh: the 96 MiB "
                         "guest window + kernel BSS no longer fits 256")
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
        / f"guest-console-{time.strftime('%Y%m%d-%H%M%S')}.serial.txt"
    )
    ts_path = Path(ts_name)
    ts_path.parent.mkdir(parents=True, exist_ok=True)

    # Map the worktree ESP + COM2 session driver into the WSL distro
    # (drvfs) and stage the ESP to tmpfs — the same staging
    # run-qemu-wsl2-kvm.sh performs. wslpath takes Windows paths verbatim.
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
        rm -rf /tmp/veridian-gcons
        mkdir -p /tmp/veridian-gcons
        cp -r '%s' /tmp/veridian-gcons/esp
        cp /usr/share/OVMF/OVMF_VARS_4M.fd /tmp/veridian-gcons/OVMF_VARS.fd
        echo "[WSL2] staged esp+ovmf"
    ''' % esp_wsl)

    qemu = QEMU_TEMPLATE.format(
        timeout=args.timeout, memory=args.memory, smp=args.smp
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

    # The COM2 scripted-session driver inside WSL — completes the
    # boot-time smoke exactly like lane04-run-work-wsl2.sh does. Its
    # transcript lands next to this one's.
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

    def seen(needle: bytes):
        with buf_lock:
            idx = buf.find(needle, cursor)
            return idx

    def send(data: bytes) -> None:
        stampf(transcript, f">>> send {data!r}")
        proc.stdin.write(data)
        proc.stdin.flush()

    phase = 0
    last_send_at = 0.0

    try:
        while time.time() < deadline and phase < len(PHASES):
            needle, payload, label = PHASES[phase]
            idx = seen(needle)
            if idx >= 0:
                stampf(transcript, f"phase {phase} hit ({label})")
                cursor = idx + len(needle)
                if payload is not None:
                    send(payload)
                    last_send_at = time.time()
                phase += 1
                continue
            # '~.' detach retry: if the first send didn't land (BOL was
            # not where we expected), re-arm BOL with a CR and resend.
            if (
                phase == 4
                and last_send_at
                and time.time() - last_send_at > 8.0
            ):
                stampf(transcript, "detach retry: send CR + '~.'")
                send(b"\r~.")
                last_send_at = time.time()
            time.sleep(0.05)

        done = phase >= len(PHASES)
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
            'pkill -f "qemu-system-x86_64.*veridian-gcons" 2>/dev/null; true',
            check=False)

    return 0 if done else 1


if __name__ == "__main__":
    sys.exit(main())
