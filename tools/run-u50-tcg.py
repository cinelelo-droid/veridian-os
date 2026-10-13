#!/usr/bin/env python3
"""Observe native process progress and capture bounded paused QMP stack snapshots."""
import hashlib
import importlib
import json
from pathlib import Path
import re
import socket
import subprocess

base = importlib.import_module("run-u41-tcg")
u49 = importlib.import_module("run-u49-tcg")
observer = importlib.import_module("run-u43-tcg")
ROOT = Path(__file__).resolve().parents[1]
SOURCES = list(dict.fromkeys(u49.SOURCES + [
    "kernel/src/mm/tlb.rs", "kernel/src/arch/x86_64/smp.rs",
    "kernel/src/acpi/madt.rs", "tools/run-u50-tcg.py",
    "kernel/src/arch/x86_64/mod.rs", "kernel/src/arch/x86_64/timer.rs",
    "kernel/src/sched/scheduler.rs", "kernel/src/sched/timer_rearm.rs",
]))
original_diagnose = base.diagnose

# Match real output with known diagnostic lines between its fragments.
# Keep the complete raw response; never accept a value from a diagnostic.
DIAGNOSTIC_GAP = r"(?:\[(?:registry|CONSOLE|SHELL|loader|SPAWN|init|bootcheck)\][^\n]*\n)*"


def raw_literal(value):
    return DIAGNOSTIC_GAP.join(re.escape(char) for char in value)


class Session(observer.Session):
    def command(self, text):
        encoded = text.encode("ascii")
        if not encoded or len(encoded) >= 128:
            raise ValueError("U50 command outside the native line bound")
        last_echo = None
        for byte in encoded:
            offset = len(observer.echo_view(self.data)[0])
            self.sock.sendall(bytes([byte]))
            at, positions = self.expect_echo(bytes([byte]), offset, 30)
            last_echo = positions[at]
        # Each byte was paced and observed. Concurrent diagnostics can
        # leave orphan tails between those bytes, so the whole command
        # need not be contiguous in a filtered stream. Exclude all input
        # through its final echoed byte before checking raw responses.
        self.sock.sendall(b"\n")
        raw_start = last_echo + 1
        prompt = self.expect(b"veridian> ", raw_start, 120)
        return bytes(self.data[raw_start:prompt]).decode("ascii", errors="replace").replace("\r", "")


def diagnose(path):
    result = original_diagnose(path)
    # Pause after the failed observation only. No guest memory/register edit.
    # Resume even if a monitor request fails; the parent owns termination.
    paused = False
    try:
        with socket.socket(socket.AF_UNIX) as sock:
            sock.settimeout(3)
            sock.connect(str(path))
            stream = sock.makefile("rb")
            json.loads(stream.readline())

            def request(command, arguments=None):
                packet = {"execute": command, "id": command}
                if arguments is not None:
                    packet["arguments"] = arguments
                sock.sendall(json.dumps(packet).encode() + b"\n")
                while True:
                    answer = json.loads(stream.readline())
                    if answer.get("id") == command:
                        return answer

            request("qmp_capabilities")
            try:
                result["pause"] = request("stop")
                paused = "return" in result["pause"]
                registers = request("human-monitor-command", {"command-line": "info registers"})
                result["paused_registers"] = registers
                rsp = re.search(r"RSP=([0-9a-fA-F]+)", registers.get("return", ""))
                if rsp:
                    result["paused_stack"] = request("human-monitor-command", {
                        "command-line": f"x /96gx 0x{rsp[1]}"})
            finally:
                if paused:
                    result["resume"] = request("cont")
    except (OSError, ValueError, KeyError) as error:
        result["stack_error"] = str(error)
    return result


def build(args, run):
    u49.build(args, run)
    path = run / "image.json"
    image = json.loads(path.read_text())
    image["lane"] = "U50"
    image["source_sha256"].update({p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest() for p in SOURCES})
    validate(image, run)
    path.write_text(json.dumps(image, indent=2) + "\n")


def validate(image, run):
    if image.get("lane") != "U50" or not set(SOURCES).issubset(image.get("source_sha256", {})):
        raise ValueError("U50 requires complete source receipts")
    u49.validate(dict(image, lane="U49"), run)


def exercise(session, records):
    def command(text, expected, code=None):
        record = {"command": text, "expected": expected, "exit_code": code, "completed": False}
        records.append(record)
        response = session.command(text)
        record.update(response=response, completed=True)
        if re.search(expected, response) is None:
            raise AssertionError(f"{text}: missing verified outcome {expected}")
        if code is not None and re.search(rf"wait pid=\d+ exited code={code}\b", response) is None:
            raise AssertionError(f"{text}: missing native exit code {code}")
        return response

    command("help", r"\brun\b")
    command("run bye 7", r"wait pid=\d+ exited code=7\b", 7)
    before = command("uptime", r"uptime (\d+) us")
    command("sleep 20ms && echo u50-sleep-complete", "u50-sleep-complete")
    after = command("uptime", r"uptime (\d+) us")
    start = int(re.search(r"uptime (\d+) us", before)[1])
    end = int(re.search(r"uptime (\d+) us", after)[1])
    if end - start < 20_000:
        raise AssertionError("scheduler clock did not advance through cooperative sleep")
    records.append({"clock_before_us": start, "clock_after_us": end, "minimum_delta_us": 20_000})

    command("run genfile tmp:u50 4097 Z", raw_literal("genfile: created bytes=4097"), 0)
    command("run stat tmp:u50", r"file bytes=4097 exec=no name=tmp:u50", 0)
    for pattern in (b"Z", b"Q"):
        reference = subprocess.check_output(["cksum"], input=pattern * 4097).decode().split()
        records.append({"reference": "GNU cksum", "pattern": pattern.decode(), "bytes": 4097,
                        "crc": int(reference[0])})
        command("run cksum tmp:u50", rf"{reference[0]} 4097 tmp:u50", 0)
        command("run rm tmp:u50", "rm: removed", 0)
        command("run stat tmp:u50", raw_literal("stat: err not-found"), 1)
        if pattern == b"Z":
            command("run genfile tmp:u50 4097 Q", raw_literal("genfile: created bytes=4097"), 0)

    response = command("run --background hello", r"job %\d+ pid=(\d+) background")
    pid = int(re.search(r"job %\d+ pid=(\d+) background", response)[1])
    command(f"wait -t 0 {pid}", raw_literal("wait: deadline reached (child remains live)"))
    command(f"kill {pid}", rf"killed pid={pid}")
    command(f"wait -t 1s {pid}", rf"wait pid={pid} killed code=0")
    command("timeout 200ms hello", r"timeout pid=\d+ killed code=0")
    command("echo u50-native-progress", "u50-native-progress")


if __name__ == "__main__":
    base.diagnose = diagnose
    base.main(build_image=build, drive=exercise, lane="U50", description=__doc__,
              validate_image=validate, session_type=Session)
