#!/usr/bin/env python3
"""U41 native shell session: observe console bytes, not SYS_PRINT markers.

Build the declared manifest without its optional assistant, stage an ESP,
and exercise real Ring-3 process control under TCG. Firmware/QEMU paths
can point to locally extracted packages. No KVM or hardware claim.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import select
import shutil
import socket
import struct
import subprocess
import tarfile
import time

import manifest

ROOT = Path(__file__).resolve().parents[1]
AGENT_FLAGS = (
    "-C link-arg=-Tagent.ld -C link-arg=--entry=_start "
    "-C link-arg=-z -C link-arg=max-page-size=4096 "
    "-C relocation-model=static -C code-model=small "
    "-C link-arg=-static -C link-arg=--no-dynamic-linker"
)
KERNEL_FEATURES = "r02b-i1-logical-topology,pci-program,iommu-program-confirm"


def load_pages(path):
    data = path.read_bytes()
    if data[:5] != b"\x7fELF\x02":
        raise ValueError(f"not ELF64: {path}")
    phoff = struct.unpack_from("<Q", data, 32)[0]
    size, count = struct.unpack_from("<HH", data, 54)
    return sum(
        (va + mem + 4095) // 4096 - va // 4096
        for typ, _, _, va, _, _, mem, _ in (
            struct.unpack_from("<IIQQQQQQ", data, phoff + n * size)
            for n in range(count)
        )
        if typ == 1 and mem
    )


def build(args, run):
    problems = manifest.check(ROOT / "manifest/userland.toml")
    if problems:
        raise ValueError("; ".join(problems))
    _, members = manifest.parse(ROOT / "manifest/userland.toml")
    target = Path(args.target_dir).resolve()
    env = dict(os.environ, CARGO_TARGET_DIR=str(target))
    stage = run / "stage"
    stage.mkdir(parents=True, exist_ok=True)
    esp = run / "esp"
    with (run / "build.log").open("w") as log:
        def cargo(package, platform, flags=None, features=None):
            command = ["cargo", "build", "-p", package, "--target", platform, "--release"]
            if features:
                command += ["--features", features]
            child_env = env.copy()
            child_env.pop("RUSTFLAGS", None)
            if flags:
                child_env["RUSTFLAGS"] = flags
            log.write(json.dumps(command) + "\n")
            log.flush()
            subprocess.run(command, cwd=ROOT, env=child_env, stdout=log, stderr=log, check=True)

        cargo("veridian-bootloader", "x86_64-unknown-uefi")
        cargo("veridian-kernel", "x86_64-unknown-none", features=KERNEL_FEATURES)
        cargo("init", "x86_64-unknown-none", AGENT_FLAGS.replace("-Tagent.ld", "-Tinit/linker.ld"), "blk-conf-profile")
        entries = []
        for member in members:
            if member["kind"] == "init" or member["name"] == "assistant":
                continue
            cargo(member["package"], "x86_64-unknown-none", AGENT_FLAGS, member.get("features"))
            elf = member["elf"]
            shutil.copyfile(target / "x86_64-unknown-none/release" / member["package"], stage / elf)
            entries.append(elf)
        with tarfile.open(stage / "initramfs.tar", "w", format=tarfile.USTAR_FORMAT) as archive:
            for elf in entries:
                archive.add(stage / elf, arcname=elf, recursive=False)
        for directory in [esp / "EFI/BOOT", esp / "EFI/veridian"]:
            directory.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(target / "x86_64-unknown-uefi/release/veridian-bootloader.efi", esp / "EFI/BOOT/BOOTX64.EFI")
        shutil.copyfile(target / "x86_64-unknown-none/release/init", esp / "EFI/veridian/init.elf")
        shutil.copyfile(stage / "initramfs.tar", esp / "EFI/veridian/initramfs.tar")
        subprocess.run(["objcopy", "-O", "binary", str(target / "x86_64-unknown-none/release/veridian-kernel"), str(esp / "EFI/veridian/kernel.bin")], check=True)
        subprocess.run(["python3", str(ROOT / "tools/build_d1_disk.py"), str(run / "d1.img")], cwd=ROOT, stdout=log, stderr=log, check=True)
    pages = load_pages(stage / "shell.elf")
    shell_spec = re.sub(r"//[^\n]*", "", (ROOT / "init/src/loader.rs").read_text().split('elf_name: "shell.elf",', 1)[1].split("grant_untyped", 1)[0])
    base, limit = map(int, re.search(r"stage_span: SlotSpan\s*\{\s*base: (\d+),\s*limit: (\d+)", shell_spec).groups())
    if pages + 5 > limit - base:
        raise ValueError(f"shell staging exceeds loader band: {pages} LOAD + 4 stack + 1 DDENV > {limit-base}")
    hashes = {
        str(path.relative_to(run)): hashlib.sha256(path.read_bytes()).hexdigest()
        for path in [*sorted(stage.glob("*.elf")), esp / "EFI/BOOT/BOOTX64.EFI", esp / "EFI/veridian/kernel.bin", esp / "EFI/veridian/init.elf", esp / "EFI/veridian/initramfs.tar", run / "d1.img"]
    }
    sources = {path: hashlib.sha256((ROOT / path).read_bytes()).hexdigest() for path in ["shell/src/main.rs", "shell/src/process.rs", "shell/src/process_native.rs", "console/src/main.rs", "init/src/loader.rs", "pm/src/spawn_pool.rs", "libveridian/src/syscalls.rs"]}
    (run / "image.json").write_text(json.dumps({"assistant": False, "manifest_sha256": hashlib.sha256((ROOT / "manifest/userland.toml").read_bytes()).hexdigest(), "tar_entries": entries, "shell_load_pages": pages, "shell_demand": pages + 5, "shell_band": [base, limit], "sha256": hashes, "source_sha256": sources}, indent=2) + "\n")


class Session:
    def __init__(self, sock, process, log):
        self.sock, self.process, self.log = sock, process, log
        self.data = bytearray()

    def expect(self, marker, start, seconds):
        end = time.monotonic() + seconds
        while True:
            index = self.data.find(marker, start)
            if index >= 0:
                return index
            if self.process.poll() is not None:
                raise RuntimeError(f"QEMU exited {self.process.returncode}; waiting for {marker!r}")
            if time.monotonic() >= end:
                raise TimeoutError(f"console bound waiting for {marker!r}, offset={start}, bytes={len(self.data)}")
            if select.select([self.sock], [], [], min(0.2, max(0, end-time.monotonic())))[0]:
                data = self.sock.recv(65536)
                if not data:
                    raise RuntimeError("serial socket closed")
                self.data.extend(data)
                self.log.write(data)
                self.log.flush()

    def command(self, text):
        # Echo-paced UART input avoids overrunning the 16550 RX FIFO.
        # Record only the response AFTER the echoed input newline:
        # an expected token in the command itself cannot count as output.
        encoded = text.encode("ascii")
        if len(encoded) >= 128:
            raise ValueError("session command exceeds shell line bound")
        start = len(self.data)
        for byte in encoded:
            offset = len(self.data)
            self.sock.sendall(bytes([byte]))
            self.expect(bytes([byte]), offset, 30)
        self.sock.sendall(b"\n")
        echoed = self.expect(encoded, start, 30)
        newline = self.expect(b"\n", echoed + len(encoded), 30)
        prompt = self.expect(b"veridian> ", newline + 1, 120)
        return bytes(self.data[newline + 1:prompt]).decode("ascii", errors="replace").replace("\r", "")


def exercise(session, records):
    def command(text, pattern):
        response = session.command(text)
        record = {"command": text, "response": response, "expected": pattern}
        records.append(record)
        if not re.search(pattern, response):
            raise AssertionError(f"native response mismatch: {record!r}")
        return response
    first = command("uptime", r"uptime (\d+) us \(scheduler monotonic\)")
    command("sleep 20ms", r"^\s*$")
    second = command("uptime", r"uptime (\d+) us \(scheduler monotonic\)")
    if int(re.search(r"uptime (\d+)", second)[1]) - int(re.search(r"uptime (\d+)", first)[1]) < 20_000:
        raise AssertionError("native sleep returned before its scheduler-clock deadline")
    spawn = command("run --background hello", r"job %(\d+) pid=(\d+) background")
    job, pid = re.search(r"job %(\d+) pid=(\d+) background", spawn).groups()
    command("jobs", rf"job pid={pid} running")
    command(f"wait -t 0 %{job} || echo u41-wait-bound", r"wait: deadline reached \(child remains live\)\s+u41-wait-bound")
    command(f"kill {pid}", rf"killed pid={pid}")
    command(f"wait -t 1s %{job} || echo u41-killed", rf"wait pid={pid} killed code=\d+")
    command("jobs -c", r"jobs: cleared=1")
    spawn = command("run --background bye 7", r"job %(\d+) pid=(\d+) background")
    job, pid = re.search(r"job %(\d+) pid=(\d+) background", spawn).groups()
    command(f"wait -t 5s %{job} || echo u41-exit-seven", rf"wait pid={pid} exited code=7\s+u41-exit-seven")
    command("jobs -c", r"jobs: cleared=1")
    command("timeout 20ms hello || echo u41-timeout", r"timeout: deadline reached; kill acknowledged\s+timeout pid=\d+ killed code=\d+\s+u41-timeout")
    command("timeout 5s bye 0 && echo u41-clean-exit", r"timeout pid=\d+ exited code=0\s+u41-clean-exit")
    command("sleep -1 || echo u41-invalid-sleep", r"sleep: bad duration\s+u41-invalid-sleep")
    command("sleep 61s || echo u41-delay-bound", r"sleep: duration exceeds 60s\s+u41-delay-bound")
    command("wait -t 0 %99999 || echo u41-no-job", r"wait: no such job or invalid job\s+u41-no-job")
    command("timeout 1ms missing || echo u41-no-program", r"run missing: no-such-program\s+u41-no-program")
    command("run --bare echo || echo u41-bare", r"wait pid=\d+ exited code=9\s+u41-bare")
    command("jobs", r"jobs: none")
    return records


def diagnose(path):
    """Read QMP status and registers after an observable-channel bound."""
    result = {}
    try:
        with socket.socket(socket.AF_UNIX) as monitor:
            monitor.settimeout(2)
            monitor.connect(str(path))
            reader = monitor.makefile("rb")
            result["greeting"] = json.loads(reader.readline())
            for name, request in [
                ("capabilities", {"execute": "qmp_capabilities"}),
                ("status", {"execute": "query-status"}),
                ("cpus", {"execute": "query-cpus-fast"}),
                ("registers", {"execute": "human-monitor-command", "arguments": {"command-line": "info registers"}}),
                ("lapic", {"execute": "human-monitor-command", "arguments": {"command-line": "info lapic"}}),
            ]:
                monitor.sendall(json.dumps(dict(request, id=name)).encode() + b"\n")
                while True:
                    reply = json.loads(reader.readline())
                    if reply.get("id") == name:
                        result[name] = reply
                        break
    except (OSError, ValueError) as error:
        result["error"] = str(error)
    return result


def main(*, build_image=build, drive=exercise, lane="U41", description=None, validate_image=None, session_type=Session):
    parser = argparse.ArgumentParser(description=description or __doc__)
    parser.add_argument("--run-root", required=True)
    parser.add_argument("--target-dir", default=os.environ.get("CARGO_TARGET_DIR", str(ROOT / "target")))
    parser.add_argument("--qemu", default="qemu-system-x86_64")
    parser.add_argument("--qemu-data-dir")
    parser.add_argument("--icount", choices=["auto", "3"], help="optional TCG instruction-clock profile; no timing-performance claim")
    parser.add_argument("--ovmf-code", default="/usr/share/OVMF/OVMF_CODE_4M.fd")
    parser.add_argument("--ovmf-vars", default="/usr/share/OVMF/OVMF_VARS_4M.fd")
    parser.add_argument("--timeout", type=int, default=900, help="boot bound in seconds")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--build-only", action="store_true")
    mode.add_argument("--skip-build", action="store_true")
    args = parser.parse_args()
    if args.timeout <= 0:
        parser.error("--timeout must be positive")
    run = Path(args.run_root).resolve()
    run.mkdir(parents=True, exist_ok=True)
    if not args.skip_build:
        build_image(args, run)
    if args.build_only:
        print(f"{lane} image built: {run}", flush=True)
        return
    image = json.loads((run / "image.json").read_text())
    if validate_image is not None:
        validate_image(image, run)
    for path, expected in image["sha256"].items():
        if hashlib.sha256((run / path).read_bytes()).hexdigest() != expected:
            raise ValueError(f"staged image drift: {path}")
    for path, expected in image["source_sha256"].items():
        if hashlib.sha256((ROOT / path).read_bytes()).hexdigest() != expected:
            raise ValueError(f"{lane} source changed since image build: {path}")
    sock_path = run / "com1.sock"
    if sock_path.exists():
        raise ValueError(f"serial socket already exists: {sock_path}")
    shutil.copyfile(args.ovmf_vars, run / "OVMF_VARS.fd")
    # The declarative driver claim names 00:03.0 (record 0x1800).
    # QEMU's automatic placement changes when the default NIC is absent.
    qemu = [args.qemu, "-accel", "tcg", "-cpu", "max", "-smp", "1", "-machine", "q35", "-m", "256", "-display", "none", "-net", "none", "-no-reboot", "-no-shutdown", "-device", "intel-iommu,intremap=on,dma-translation=on", "-drive", f"if=pflash,format=raw,readonly=on,file={args.ovmf_code}", "-drive", f"if=pflash,format=raw,file={run / 'OVMF_VARS.fd'}", "-drive", f"format=raw,file=fat:rw:{run / 'esp'}", "-drive", f"file={run / 'd1.img'},if=none,id=testdrv,format=raw", "-device", "virtio-blk-pci,drive=testdrv,bus=pcie.0,addr=0x3,disable-legacy=on,iommu_platform=on", "-chardev", f"socket,id=com1,path={sock_path},server=on,wait=off", "-serial", "chardev:com1"]
    if args.qemu_data_dir:
        qemu += ["-L", args.qemu_data_dir]
    if args.icount:
        qemu += ["-icount", f"shift={args.icount},sleep=on"]
    qemu += ["-qmp", f"unix:{run / 'monitor.sock'},server=on,wait=off"]
    report = {"backend": "TCG", "smp": 1, "assistant": False, "qemu_argv": qemu, "head": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(), "dirty": bool(subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT)), "verdict": "BOUND"}
    process = None
    sock = socket.socket(socket.AF_UNIX)
    try:
        with (run / "qemu.stderr.log").open("wb") as err, (run / "serial.raw.log").open("wb") as log:
            process = subprocess.Popen(qemu, stdout=err, stderr=err)
            end = time.monotonic() + 10
            while True:
                try:
                    sock.connect(str(sock_path))
                    break
                except (FileNotFoundError, ConnectionRefusedError):
                    if process.poll() is not None or time.monotonic() >= end:
                        raise RuntimeError("QEMU serial socket unavailable; see qemu.stderr.log")
                    time.sleep(0.05)
            session = session_type(sock, process, log)
            session.expect(b"U3WIRE", 0, args.timeout)
            sock.sendall(b"\n")  # observed console WRITE means the RX service is armed
            session.expect(b"veridian> ", 0, args.timeout)
            report["commands"] = []
            drive(session, report["commands"])
            report["verdict"] = "PASS"
    except Exception as error:
        report["error"] = f"{type(error).__name__}: {error}"
        if process is not None:
            report["diagnostic"] = diagnose(run / "monitor.sock")
        raise
    finally:
        sock.close()
        if process is not None:
            process.terminate()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
        report["qemu_returncode"] = None if process is None else process.returncode
        (run / "session.json").write_text(json.dumps(report, indent=2) + "\n")
    print(f"{lane} native TCG session PASS: {run}", flush=True)


if __name__ == "__main__":
    main()
