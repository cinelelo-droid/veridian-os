#!/usr/bin/env python3
"""qemu-boot-win.py — headless VeridianOS boot on a Windows host, with
serial capture, ordered stage analysis and an honest ceiling report.

Why this exists
---------------
tools/run-userland-tcg.sh is a POSIX launcher: it needs mkfifo COM1
pairs and /usr/share/OVMF, and it passes POSIX paths straight to QEMU.
On this host qemu-system-x86_64.exe is a *native* Windows binary, so it
cannot open an MSYS path at all ("open /tmp/x.log failed") and a FIFO
chardev is not available. This launcher keeps the same QEMU device model
(q35 + intel-iommu + virtio-blk-pci + the OVMF split pflash pair) and
replaces only the host plumbing:

  * every path handed to QEMU is converted with cygpath -w;
  * COM1 is a TCP chardev (QEMU is the server, this script the single
    client), so the guest TX stream is drained byte-exactly into the log
    file and RX injection is gated on log markers, never wall clock;
  * QMP (tcp, 127.0.0.1) gives a clean `quit` so the guest's final UART
    bytes are flushed before the process exits — no SIGKILL truncation;
  * the run writes a <log>.cmd.txt sidecar (exact command line, firmware
    files, image hashes, timings) and prints the ordered stage table.

Exit status: 0 when the configured ceiling marker was reached, 3 when
the run stopped short (timeout / early QEMU exit), 4 on setup error.
"""
import argparse
import hashlib
import json
import os
import re
import socket
import subprocess
import sys
import threading
import time

# ── Ordered stage table ───────────────────────────────────────────────
# (id, label, marker-substring). The marker text is what the tree
# already prints; nothing here is invented for this launcher.
STAGES = [
    ("S0", "firmware: OVMF hands off, bootloader entry", "[BOOT] VeridianOS Bootloader"),
    ("S1", "kernel entry", "[KERN] VeridianOS boot"),
    ("S2", "ACPI tables parsed", "[ACPI] probe complete"),
    ("S3", "DMAR parsed + topology frozen", "[R02BI1] topology frozen"),
    ("S4", "PCI enumeration (virtio-blk visible)", "[PCI] device bdf="),
    ("S5", "platform manifest frozen", "[PHASE2] platform manifest frozen"),
    ("S6", "IOMMU programmed (TE on)", "[IOMMU] program complete"),
    ("S7", "IOMMU self-test roundtrip", "[PHASE3] iommu roundtrip PASS"),
    ("S8", "device broker provisions virtio-blk", "[PHASE4] broker provisioned virtio-blk"),
    ("S9", "init loads the initramfs (ring 3)", "[init] Initramfs loaded successfully at ring 3!"),
    ("S10", "registry service answers (naming server)", "[REG] reply-failure tolerated"),
    ("S11", "blk domain mounts VRD1FS over virtio-blk", "[D1] VFS mount ok"),
    ("S12", "vfs_server serves the read-only namespace", "[VFS] serving"),
    ("S13", "assistant service staged/serving", "[ASSIST] serving door="),
    ("S14", "console domain claims COM1 (uart ioport)", "[CONSOLE] uart ioport enabled"),
    ("S15", "console irq4 armed/fired", "[CONSOLE] irq4 fired"),
    ("S16", "shell prompt on the wire (veridian>)", "veridian> "),
]

# Spawn order evidence, in the order init prints it.
SPAWN_RE = re.compile(r"\[init\] Found and spawning '([^']+)'")
PLUMB_RE = re.compile(r"'([^']+)' plumbed")

CEILING_MARKER = "veridian> "

# Emulators this process started; killed on any exit path so a crash here can
# never leave a guest holding the QEMU lock's resources.
LIVE_QEMU = []


def winpath(p: str) -> str:
    """MSYS/POSIX path -> Windows path QEMU can open."""
    if not p:
        return p
    try:
        out = subprocess.run(["cygpath", "-w", p], capture_output=True, text=True, check=True)
        return out.stdout.strip()
    except Exception:
        return p.replace("/", "\\")


def sha256(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


class SerialTap(threading.Thread):
    """Drains the guest TX stream into the log file, byte-exactly."""

    def __init__(self, sock, log_file):
        super().__init__(daemon=True)
        self.sock = sock
        self.log_file = log_file
        self.received = 0
        self.stop_flag = threading.Event()

    def run(self):
        self.sock.settimeout(0.5)
        while not self.stop_flag.is_set():
            try:
                data = self.sock.recv(65536)
            except socket.timeout:
                continue
            except OSError:
                break
            if not data:
                break
            self.log_file.write(data)
            self.log_file.flush()
            self.received += len(data)

    def stop(self):
        self.stop_flag.set()


def read_log(path):
    try:
        with open(path, "rb") as f:
            return f.read().decode("utf-8", "replace")
    except FileNotFoundError:
        return ""


def wait_for(log_path, predicate, deadline_s):
    end = time.time() + deadline_s
    while time.time() < end:
        if predicate(read_log(log_path)):
            return True
        time.sleep(0.25)
    return False


def analyze(log_path, qemu_cmd, image_root, started, ended, exit_status, ceiling_hit,
            stalled=False, stall_window=0.0, no_assistant=False):
    text = read_log(log_path)
    present = []
    missing = []
    na = []
    for sid, label, marker in STAGES:
        idx = text.find(marker)
        if idx >= 0:
            present.append((sid, label, marker, idx))
        elif no_assistant and sid == "S13":
            # --no-assistant: the ASSIST member was not staged, so S13 is
            # not-applicable -- never a missing required stage.
            na.append((sid, label, marker))
        else:
            missing.append((sid, label, marker))
    # Monotonic stage order: each observed stage's first byte offset must be
    # greater than the previous observed stage's.
    stage_order_ok = all(present[i][3] < present[i + 1][3] for i in range(len(present) - 1))

    spawns = SPAWN_RE.findall(text)
    plumbed = PLUMB_RE.findall(text)
    ceiling = present[-1][0] if present else "none (no stage marker observed)"
    lines = []
    lines.append("# VeridianOS boot trace (Windows host, QEMU-TCG)")
    lines.append("")
    lines.append("log=%s bytes=%d" % (log_path, len(text.encode("utf-8", "replace"))))
    lines.append("wall_clock_s=%.1f" % (ended - started))
    lines.append("qemu_exit=%s" % exit_status)
    lines.append("ceiling_reached=%s (%s)" % (ceiling_hit, CEILING_MARKER))
    lines.append("stalled=%s (%s)" % (
        stalled, "no serial byte for %.0fs" % stall_window if stalled else "stream kept moving until exit"))
    lines.append("stage_ceiling=%s" % ceiling)
    # Per-run counters the round-2 review asks for: the prompt census and the
    # IPC reply-deadline arm/lapse census, independent of the stage table.
    lines.append("prompts=%d" % text.count("veridian> "))
    lines.append("ipc_timeout_armed=%d" % text.count("[SCHED] IPC_TIMEOUT_ARMED"))
    lines.append("ipc_timeout_fired=%d" % text.count("[SCHED] IPC_TIMEOUT_FIRED"))
    lines.append("shell_rc_clean=%d" % text.count("[SHELL] rc_lines=0 rc_err=0"))
    lines.append("stage_order_monotonic=%s" % stage_order_ok)
    lines.append("")
    lines.append("stage | observed | marker")
    seen = {p[0]: p for p in present}
    na_ids = {p[0] for p in na}
    for sid, label, marker in STAGES:
        state = "YES" if sid in seen else ("N/A" if sid in na_ids else "no")
        lines.append("%-4s | %-8s | %s -- %s" % (
            sid, state, label, marker))
    if missing:
        lines.append("")
        lines.append("first_missing_stage=%s (%s)" % (missing[0][0], missing[0][1]))
    if spawns:
        lines.append("")
        lines.append("init spawn order: " + " -> ".join(spawns))
    if plumbed:
        lines.append("plumbed: " + ", ".join(plumbed))
    # last non-empty serial line is the hang/progress point
    tail = [ln for ln in text.replace("\r", "").split("\n") if ln.strip()]
    if tail:
        lines.append("")
        lines.append("last_serial_lines:")
        for ln in tail[-6:]:
            lines.append("  | " + ln[:200])
    lines.append("")
    lines.append("qemu_command=" + " ".join(qemu_cmd))
    return "\n".join(lines) + "\n", ceiling_hit, present, missing, text


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--image-root", default="target/win-image")
    ap.add_argument("--log", required=True, help="serial log path (MSYS or Windows)")
    ap.add_argument("--qemu", default="")
    ap.add_argument("--timeout", type=float, default=1200.0,
                    help="hard wall-clock ceiling for the guest run (s)")
    ap.add_argument("--memory", type=int, default=256)
    ap.add_argument("--smp", type=int, default=1)
    ap.add_argument("--accel", default="tcg")
    ap.add_argument("--cpu", default="max")
    ap.add_argument("--no-assistant", action="store_true",
                    help="stage was built without the assistant (do not wait for it)")
    ap.add_argument("--kick-on", choices=["uart", "irq4"], default="irq4",
                    help="when to send the arming LF: on '[CONSOLE] uart ioport enabled' "
                         "(pre-arm) or on '[CONSOLE] irq4 armed' (the canonical kick the "
                         "lane-1 driver uses; default)")
    ap.add_argument("--stall-window", type=float, default=180.0,
                    help="stop the run when no serial byte arrives for N seconds (0 disables)")
    ap.add_argument("--boot-wait", type=float, default=0.0,
                    help="extra seconds to keep draining after the ceiling marker")
    ap.add_argument("--command", action="append", default=[],
                    help="inject this line after the previous prompt (repeatable)")
    ap.add_argument("--qemu-arg", action="append", default=[],
                    help="extra raw QEMU argument (repeatable)")
    args = ap.parse_args(argv)

    root = os.path.abspath(args.image_root)
    esp = os.path.join(root, "esp")
    ovmf_code = os.path.join(root, "ovmf", "OVMF_CODE.fd")
    ovmf_vars = os.path.join(root, "ovmf", "OVMF_VARS.fd")
    disk = os.path.join(root, "disks", "u7_d1.img")
    log_path = os.path.abspath(args.log)
    os.makedirs(os.path.dirname(log_path), exist_ok=True)

    for need in (esp, ovmf_code, ovmf_vars, disk):
        if not os.path.exists(need):
            print("[ERROR] missing artifact: %s (run tools/build-image-win.sh)" % need, file=sys.stderr)
            return 4

    qemu = args.qemu
    if not qemu:
        for c in (r"C:\Program Files\qemu\qemu-system-x86_64.exe",
                  r"C:\Program Files (x86)\qemu\qemu-system-x86_64.exe"):
            if os.path.exists(c):
                qemu = c
                break
    if not qemu:
        print("[ERROR] qemu-system-x86_64.exe not found", file=sys.stderr)
        return 4

    # Free ports for the serial chardev and QMP.
    def free_port():
        s = socket.socket()
        s.bind(("127.0.0.1", 0))
        p = s.getsockname()[1]
        s.close()
        return p

    serial_port = free_port()
    qmp_port = free_port()

    qemu_cmd = [
        qemu,
        "-accel", args.accel,
        "-cpu", args.cpu,
        "-machine", "q35",
        "-m", "%dM" % args.memory,
        "-smp", str(args.smp),
        "-chardev", "socket,id=com1,host=127.0.0.1,port=%d,server=on,wait=on" % serial_port,
        "-serial", "chardev:com1",
        "-qmp", "tcp:127.0.0.1:%d,server=on,wait=off" % qmp_port,
        "-monitor", "none",
        "-no-reboot",
        "-no-shutdown",
        "-display", "none",
        "-device", "intel-iommu,dma-translation=on,intremap=on",
        "-drive", "if=pflash,format=raw,readonly=on,file=%s" % winpath(ovmf_code),
        "-drive", "if=pflash,format=raw,file=%s" % winpath(ovmf_vars),
        "-drive", "format=raw,file=fat:rw:%s" % winpath(esp),
        "-drive", "file=%s,if=none,id=testdrv,format=raw,cache=writethrough" % winpath(disk),
        "-device", "virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on",
    ] + args.qemu_arg

    # Runtime copy of the vars store: firmware writes (boot entries, NVRAM)
    # must never mutate the template we staged from QEMU's share.
    runtime_vars = os.path.join(root, "ovmf", "OVMF_VARS.runtime.fd")
    with open(ovmf_vars, "rb") as src, open(runtime_vars, "wb") as dst:
        dst.write(src.read())
    # Replace the vars drive with the runtime copy.
    for i, a in enumerate(qemu_cmd):
        if a.startswith("if=pflash,format=raw,file="):
            qemu_cmd[i] = "if=pflash,format=raw,file=%s" % winpath(runtime_vars)

    started = time.time()
    with open(log_path, "wb") as log_file:
        proc = subprocess.Popen(qemu_cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        LIVE_QEMU.append(proc)
        # QEMU is the serial server (wait=on): it blocks until we connect.
        client = None
        conn_deadline = time.time() + 20
        while time.time() < conn_deadline:
            try:
                client = socket.create_connection(("127.0.0.1", serial_port), timeout=1.0)
                break
            except OSError:
                if proc.poll() is not None:
                    break
                time.sleep(0.2)
        if client is None:
            out = b""
            try:
                out = proc.stdout.read() or b""
            except Exception:
                pass
            proc.kill()
            print("[ERROR] could not attach to COM1 chardev; qemu said:\n" +
                  out.decode("utf-8", "replace"), file=sys.stderr)
            return 4
        tap = SerialTap(client, log_file)
        tap.start()

        def inject(payload):
            try:
                client.sendall(payload)
                return True
            except OSError:
                return False

        ceiling_hit = False
        stalled = False
        last_size = -1
        last_growth = time.time()
        deadline = started + args.timeout
        pending = list(args.command)
        prompts_sent = 0
        # The console domain's irq4 fires on the first byte; one LF is the
        # documented trigger (QUICKSTART "console claim" row). `--kick-on`
        # picks the gate: `uart` fires it as soon as the ioport is enabled
        # (pre-arm, the byte is drained by the console's boot evidence client),
        # `irq4` waits for the interrupt to be bound+armed (the canonical kick
        # the lane-1 driver uses, so the byte arrives on the wired path).
        kick_marker = "[CONSOLE] irq4 armed" if args.kick_on == "irq4" else "[CONSOLE] uart ioport enabled"
        nudge_sent = False
        while time.time() < deadline:
            if proc.poll() is not None:
                break
            text = read_log(log_path)
            size = len(text)
            if size != last_size:
                last_size = size
                last_growth = time.time()
            elif args.stall_window > 0 and (time.time() - last_growth) > args.stall_window:
                # No serial byte for the whole stall window: the guest is wedged,
                # not slow. Stop here so the QMP register snapshot names the site.
                stalled = True
                break
            if not nudge_sent and kick_marker in text:
                inject(b"\n")
                nudge_sent = True
            if pending:
                want = "veridian> "
                # one prompt per completed command
                if text.count(want) > prompts_sent:
                    inject(pending.pop(0).encode() + b"\r")
                    prompts_sent += 1
            if CEILING_MARKER in text and not pending:
                ceiling_hit = True
                if args.boot_wait <= 0:
                    break
                time.sleep(args.boot_wait)
                break
            time.sleep(0.25)

        ended = time.time()
        # Clean shutdown over QMP so the final UART bytes are flushed.
        # Before quitting, snapshot the CPU state: when the guest stalls
        # short of the ceiling, RIP is the only way to tell a userspace
        # spin from a kernel one. Two samples 2 s apart — an unchanged
        # RIP across 2 s of TCG is a real stall, not a slow path.
        qmp_lines = []
        q = None
        for attempt in range(10):
            try:
                q = socket.create_connection(("127.0.0.1", qmp_port), timeout=2.0)
                q.recv(4096)  # greeting
                q.sendall(b'{"execute":"qmp_capabilities"}\n')
                q.recv(4096)
                break
            except OSError:
                q = None
                time.sleep(0.3)
        if q is not None:
            def qmp_cmd(payload, wait=2.0):
                q.sendall(payload.encode() if isinstance(payload, str) else payload)
                q.settimeout(wait)
                buf = b""
                try:
                    while b"return" not in buf and b"error" not in buf:
                        chunk = q.recv(65536)
                        if not chunk:
                            break
                        buf += chunk
                except OSError:
                    pass
                return buf.decode("utf-8", "replace")

            for label, delay in (("sample1", 0.0), ("sample2", 2.0)):
                time.sleep(delay)
                for mon in ("info registers", "info status", "info lapic"):
                    out = qmp_cmd(json.dumps({
                        "execute": "human-monitor-command",
                        "arguments": {"command-line": mon}}) + "\n")
                    qmp_lines.append("### %s: %s" % (label, mon))
                    qmp_lines.append(out.strip())
            qmp_lines.append("### quit")
            try:
                q.sendall(b'{"execute":"quit"}\n')
                time.sleep(0.3)
            except OSError:
                pass
            q.close()
            try:
                with open(log_path + ".qmp.txt", "w", encoding="utf-8") as f:
                    f.write("\n".join(qmp_lines) + "\n")
            except OSError:
                pass
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait(timeout=5)
        time.sleep(0.3)
        try:
            client.settimeout(0.5)
            while True:
                data = client.recv(65536)
                if not data:
                    break
                log_file.write(data)
                log_file.flush()
        except OSError:
            pass
        tap.stop()
        client.close()
        exit_status = proc.returncode

    # Re-analyze against the final captured bytes.
    text = read_log(log_path)
    ceiling_hit = CEILING_MARKER in text
    report, ceiling_hit, present, missing, text = analyze(
        log_path, qemu_cmd, root, started, ended, exit_status, ceiling_hit,
        stalled=stalled, stall_window=args.stall_window,
        no_assistant=args.no_assistant)

    with open(log_path + ".stages.txt", "w", encoding="utf-8") as f:
        f.write(report)

    sidecar = log_path[:-4] + ".cmd.txt" if log_path.endswith(".log") else log_path + ".cmd.txt"
    with open(sidecar, "w", encoding="utf-8") as f:
        f.write("timestamp_start=%s\n" % time.strftime("%Y-%m-%dT%H:%M:%S%z", time.localtime(started)))
        f.write("host=%s\n" % sys.platform)
        f.write("accel=%s cpu=%s smp=%d memory_mib=%d\n" % (args.accel, args.cpu, args.smp, args.memory))
        f.write("qemu_version=%s\n" % subprocess.run([qemu, "--version"], capture_output=True,
                                                     text=True).stdout.splitlines()[0])
        f.write("ovmf_code=%s sha256=%s\n" % (winpath(ovmf_code), sha256(ovmf_code)))
        f.write("ovmf_vars_template=%s sha256=%s\n" % (winpath(ovmf_vars), sha256(ovmf_vars)))
        for name in ("EFI/BOOT/BOOTX64.EFI", "EFI/veridian/kernel.bin",
                     "EFI/veridian/init.elf", "EFI/veridian/initramfs.tar"):
            p = os.path.join(esp, name.replace("/", os.sep))
            f.write("image %s sha256=%s\n" % (name, sha256(p)))
        f.write("disk=%s sha256=%s\n" % (winpath(disk), sha256(disk)))
        f.write("serial_backend=chardev socket,server=on,wait=on,port=%d (drained byte-exact)\n" % serial_port)
        f.write("qmp=tcp:127.0.0.1:%d (clean quit)\n" % qmp_port)
        f.write("timeout_s=%.0f wall_s=%.1f qemu_exit=%s\n" % (args.timeout, ended - started, exit_status))
        f.write("command=%s\n" % " ".join('"%s"' % a if " " in a else a for a in qemu_cmd))
        f.write("log=%s\n" % log_path)
        f.write("stages=%s\n" % (log_path + ".stages.txt"))

    print(report)
    return 0 if ceiling_hit else 3


if __name__ == "__main__":
    try:
        sys.exit(main())
    finally:
        for p in LIVE_QEMU:
            if p.poll() is None:
                p.kill()
