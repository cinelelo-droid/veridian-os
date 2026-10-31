#!/usr/bin/env python3
"""Exercise a staged default-profile image through QEMU's real COM1 socket.

Linux counterpart to ci-boot-smoke.ps1 -ScriptedShell. Builds are separate:
pass the ESP prepared by the repository runner, plus verified OVMF firmware.
The raw serial transcript contains only bytes received from the guest.
"""

import argparse
import contextlib
import hashlib
import json
import re
import selectors
import socket
import subprocess
import tempfile
import time
from pathlib import Path


BOOT_MARKERS = (
    "[BOOT] VeridianOS Bootloader",
    "[KERN] VeridianOS boot",
    "[KERN] BootInfo validated",
    "[PMM] All self-tests passed",
    "[init] Initramfs loaded successfully at ring 3!",
    "[INIT] agent registry spawned",
    "[INIT] registry up",
    "[INIT] agent llm_agent spawned",
    "[INIT] agent vision_agent spawned",
)
COMMANDS = (
    ("", "\n"),
    ("help", "Available commands:"),
    ("echo hi", "echo hi\nhi\n"),
    ("mem", "System Telemetry Statistics:"),
    ("ps", "Active system threads:"),
    ("cap", "Shell Process Capability Slots Layout:"),
)
REJECT = re.compile(
    r"receiver[- ]slot[^\r\n]*reused|unhandled[^\r\n]*fault|\bFATAL\b"
    r"|KERNEL PANIC|Invalid BootInfo",
    re.IGNORECASE,
)
FATAL_MARKERS = ("DOUBLE FAULT", "INVALID OPCODE")
PROMPT = "veridian> "


@contextlib.contextmanager
def lane_lock(path, timeout):
    deadline = time.monotonic() + timeout
    while True:
        try:
            path.mkdir()
            break
        except FileExistsError:
            if time.monotonic() >= deadline:
                raise RuntimeError(f"timed out waiting for {path}")
            time.sleep(0.1)
    try:
        yield
    finally:
        path.rmdir()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--esp", type=Path, required=True)
    parser.add_argument("--ovmf-code", type=Path, required=True)
    parser.add_argument("--ovmf-vars", type=Path, required=True)
    parser.add_argument("--output", type=Path, default=Path("target/serial-shell"))
    parser.add_argument("--qemu", default="qemu-system-x86_64")
    parser.add_argument("--timeout", type=float, default=120)
    parser.add_argument("--lock-timeout", type=float, default=120)
    parser.add_argument("--cpu", default="qemu64,+nx")
    parser.add_argument("--diagnose-all", action="store_true",
                        help="continue checking shell responses after a user-fault rejection; verdict remains FAIL")
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    esp = args.esp.resolve()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    firmware_code = args.ovmf_code.resolve()
    firmware_vars = args.ovmf_vars.resolve()
    staged = ("EFI/BOOT/BOOTX64.EFI", "EFI/veridian/kernel.bin",
              "EFI/veridian/init.elf", "EFI/veridian/initramfs.tar")
    files = [esp / x for x in staged] + [firmware_code, firmware_vars]
    for path in files:
        if not path.is_file() or "," in str(path):
            parser.error(f"missing file or unsupported comma in path: {path}")
    if args.timeout <= 0 or args.lock_timeout <= 0:
        parser.error("timeouts must be positive")
    result = {
        "mode": "scripted", "verdict": "FAIL", "commands_completed": [],
        "rejected_markers": [],
        "commit": subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=root, text=True).strip(),
        "artifacts": {str(p): hashlib.sha256(p.read_bytes()).hexdigest() for p in files},
    }
    serial_path = output / "boot.serial.log"
    started = time.monotonic()
    try:
        with lane_lock(root.parent / ".lck-qemu", args.lock_timeout):
            with tempfile.TemporaryDirectory(prefix="veridian-serial-", dir="/tmp") as tmp:
                runtime_vars = Path(tmp) / "OVMF_VARS.fd"
                runtime_vars.write_bytes(firmware_vars.read_bytes())
                socket_path = Path(tmp) / "com1.sock"
                command = [
                    args.qemu, "-accel", "tcg", "-cpu", args.cpu,
                    "-machine", "q35", "-m", "256M", "-smp", "1",
                    "-display", "none", "-monitor", "none", "-no-reboot", "-no-shutdown",
                    "-drive", f"format=raw,file=fat:rw:{esp}",
                    "-drive", f"if=pflash,format=raw,readonly=on,file={firmware_code}",
                    "-drive", f"if=pflash,format=raw,file={runtime_vars}",
                    "-chardev", f"socket,id=com1,path={socket_path},server=on,wait=on",
                    "-serial", "chardev:com1",
                ]
                result["qemu_command"] = command
                with (output / "qemu.log").open("wb") as qemu_log, serial_path.open("wb") as serial:
                    process = subprocess.Popen(command, cwd=root, stdout=qemu_log, stderr=qemu_log)
                    try:
                        deadline = time.monotonic() + args.timeout
                        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as connection:
                            while True:
                                if process.poll() is not None:
                                    raise RuntimeError(f"QEMU exited {process.returncode}; see qemu.log")
                                if time.monotonic() >= deadline:
                                    raise RuntimeError("timed out waiting for QEMU serial socket")
                                try:
                                    connection.connect(str(socket_path))
                                    break
                                except (FileNotFoundError, ConnectionRefusedError):
                                    time.sleep(0.01)
                            connection.setblocking(False)
                            data = bytearray()
                            boot_position = 0
                            boot_index = 0
                            command_index = 0
                            pending = False
                            response_offset = 0
                            with selectors.DefaultSelector() as selector:
                                selector.register(connection, selectors.EVENT_READ)
                                while time.monotonic() < deadline:
                                    if process.poll() is not None:
                                        raise RuntimeError(f"QEMU exited {process.returncode}")
                                    for key, _ in selector.select(timeout=0.05):
                                        chunk = key.fileobj.recv(65536)
                                        if not chunk:
                                            raise RuntimeError("QEMU serial socket closed")
                                        serial.write(chunk)
                                        serial.flush()
                                        data.extend(chunk)
                                    text = data.decode("utf-8", errors="replace").replace("\r", "")
                                    rejected = REJECT.search(text)
                                    if rejected:
                                        marker = rejected.group()
                                        if marker not in result["rejected_markers"]:
                                            result["rejected_markers"].append(marker)
                                        if not args.diagnose_all or "FATAL" in marker.upper() or "PANIC" in marker.upper():
                                            raise RuntimeError(f"rejected serial marker: {marker}")
                                    for marker in FATAL_MARKERS:
                                        if marker in text:
                                            raise RuntimeError(f"rejected serial marker: {marker}")
                                    while boot_index < len(BOOT_MARKERS):
                                        index = text.find(BOOT_MARKERS[boot_index], boot_position)
                                        if index < 0:
                                            break
                                        boot_position = index + len(BOOT_MARKERS[boot_index])
                                        boot_index += 1
                                    result["boot_markers_completed"] = boot_index
                                    if boot_index != len(BOOT_MARKERS) or PROMPT not in text:
                                        continue
                                    if pending:
                                        response = text[response_offset:]
                                        expected = COMMANDS[command_index][1]
                                        match = response.find(expected)
                                        if match < 0 or PROMPT not in response[match + len(expected):]:
                                            continue
                                        result["commands_completed"].append(COMMANDS[command_index][0])
                                        command_index += 1
                                        pending = False
                                        if command_index == len(COMMANDS):
                                            process.terminate()
                                            process.wait(timeout=5)
                                            while True:
                                                try:
                                                    remaining = connection.recv(65536)
                                                except BlockingIOError:
                                                    if not selector.select(timeout=0.1):
                                                        break
                                                    continue
                                                if not remaining:
                                                    break
                                                serial.write(remaining)
                                                data.extend(remaining)
                                            serial.flush()
                                            final_text = data.decode("utf-8", errors="replace").replace("\r", "")
                                            final_reject = REJECT.search(final_text)
                                            if final_reject and final_reject.group() not in result["rejected_markers"]:
                                                result["rejected_markers"].append(final_reject.group())
                                            for marker in FATAL_MARKERS:
                                                if marker in final_text and marker not in result["rejected_markers"]:
                                                    result["rejected_markers"].append(marker)
                                            if result["rejected_markers"]:
                                                result["error"] = "serial rejection recorded; command completion does not waive it"
                                            else:
                                                result["verdict"] = "PASS"
                                            break
                                    response_offset = len(text)
                                    connection.sendall((COMMANDS[command_index][0] + "\n").encode("ascii"))
                                    pending = True
                                else:
                                    raise RuntimeError(
                                        f"serial deadline exceeded; boot markers {boot_index}/{len(BOOT_MARKERS)}, "
                                        f"shell commands {command_index}/{len(COMMANDS)}")
                    finally:
                        if process.poll() is None:
                            process.terminate()
                            try:
                                process.wait(timeout=5)
                            except subprocess.TimeoutExpired:
                                process.kill()
                                process.wait(timeout=5)
                        result["qemu_exit"] = process.returncode
    except (OSError, RuntimeError) as error:
        result["error"] = str(error)
    finally:
        result["elapsed_seconds"] = round(time.monotonic() - started, 3)
        if serial_path.is_file():
            result["serial_sha256"] = hashlib.sha256(serial_path.read_bytes()).hexdigest()
        try:
            current_artifacts = {str(p): hashlib.sha256(p.read_bytes()).hexdigest() for p in files}
            result["images_unchanged"] = current_artifacts == result["artifacts"]
        except OSError:
            result["images_unchanged"] = False
        if not result["images_unchanged"]:
            result["verdict"] = "FAIL"
            result["error"] = "staged artifacts changed during the run; rebuild and rerun"
        (output / "result.json").write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result, indent=2))
    return 0 if result["verdict"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
