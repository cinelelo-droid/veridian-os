#!/usr/bin/env python3
"""Observe native block access; --scenario disk|install selects bounded boot legs."""
import argparse
import hashlib
import importlib
import json
from pathlib import Path
import re
import subprocess
import sys

u50 = importlib.import_module("run-u50-tcg")
base = u50.base
ROOT = Path(__file__).resolve().parents[1]
REFERENCES = {}
SOURCES = list(dict.fromkeys(u50.SOURCES + [
    "init/src/main.rs", "init/src/loader.rs", "crates/virtio-blk-driver/src/main.rs",
    "crates/virtio-blk-driver/src/block_read.rs", "vfs_server/src/block_read.rs",
    "tools/run-userland-tcg.sh", "tools/run-u51-tcg.py",
]))


def build(args, run):
    u50.build(args, run)
    path = run / "image.json"
    image = json.loads(path.read_text())
    image["lane"] = "U51"
    image["source_sha256"].update({p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest() for p in SOURCES})
    validate(image, run)
    path.write_text(json.dumps(image, indent=2) + "\n")


def validate(image, run):
    if image.get("lane") != "U51" or not set(SOURCES).issubset(image.get("source_sha256", {})):
        raise ValueError("U51 requires its own complete source receipts")
    prior = dict(image, lane="U50")
    u50.validate(prior, run)
    for name, path in [("binary.bin", run / "binary.bin"),
                       ("runtime.elf", run / "stage/user-bye.elf")]:
        data = path.read_bytes()
        if name == "runtime.elf" and hashlib.sha256(data).hexdigest() != image["runtime_elf_sha256"]:
            raise ValueError("staged runtime ELF differs from disk input")
        crc, count = subprocess.check_output(["cksum"], input=data).decode().split()[:2]
        REFERENCES[name] = {"crc": int(crc), "bytes": int(count),
                            "sha256": hashlib.sha256(data).hexdigest()}


def checked_command(session, records, text, expected, code=None):
    row = {"command": text, "expected": expected, "exit_code": code, "completed": False}
    records.append(row)
    response = session.command(text)
    row.update(response=response, completed=True)
    if code is not None:
        live = re.search(r"wait pid=(\d+) running\b", response)
        if live is not None:
            # Foreground run has a finite poll bound. Observe the same
            # real PID through explicit wait; never assume it has exited.
            wait_text = f"wait -t 60s {live[1]}"
            completion = {"command": wait_text, "expected_pid": int(live[1]),
                          "exit_code": code, "completed": False}
            records.append(completion)
            later = session.command(wait_text)
            completion.update(response=later, completed=True)
            if re.search(rf"wait pid={live[1]} exited code={code}\b", later) is None:
                raise AssertionError(f"{text}: explicit wait did not confirm the same child's exit")
            response += "\n" + later
    patterns = expected if isinstance(expected, list) else [expected]
    if any(re.search(pattern, response) is None for pattern in patterns):
        raise AssertionError(f"{text}: missing verified outcome {expected}")
    if code is not None and re.search(rf"wait pid=\d+ exited code={code}\b", response) is None:
        raise AssertionError(f"{text}: missing native exit code {code}")
    return response


def exercise(session, records, scenario="disk"):
    def command(text, expected, code=None):
        return checked_command(session, records, text, expected, code)

    # Shell RX may become ready before the asynchronous VFS mount finishes.
    session.expect(b"[VFS] serving", 0, 180)
    boot = bytes(session.data).decode("ascii", errors="replace").replace("\r", "")
    required = ["bdf=0000:00:03.0 vendor=1af4 device=1042",
                "[VBLK] VBLK_DDENV_CORROBORATED gen=1 handle=70 dma_auth=69",
                "[VBLK] VBLK_IRQ_DRIVEN", "[D3] blk provider registered",
                "[D3] vfs server: mount ok", "[VFS] serving"]
    if not all(marker in boot for marker in required):
        raise AssertionError("missing native PCI/claim/IRQ/mount/publication chain")
    if "[VFS] FAIL reason=blk-lookup" in boot:
        raise AssertionError("block lookup failed during boot")
    records.append({"scenario": scenario, "boot_chain": required, "references": REFERENCES,
                    "process_table_limit": "Existing retained-row bound; independent boot legs."})
    command("help", r"\brun\b")
    if scenario == "disk":
        exercise_disk(command)
    else:
        exercise_install(command)
    command("echo u51-native-block-progress", "u51-native-block-progress")


def exercise_disk(command):
    listing = command("run ls -l blk:", "hello.txt", 0)
    for name in ("about.txt", "binary.bin", "multisector.bin", "runtime.elf", "scratch.bin"):
        if re.search(u50.raw_literal(name), listing) is None:
            raise AssertionError(f"native directory is missing {name}")
    command("run stat blk:hello.txt", r"file bytes=49 exec=no name=blk:hello.txt", 0)
    command("run cat blk:hello.txt", u50.raw_literal("VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk"), 0)
    for name in ("binary.bin", "runtime.elf"):
        ref = REFERENCES[name]
        command(f"run cksum blk:{name}", u50.raw_literal(f"{ref['crc']} {ref['bytes']} blk:{name}"), 0)
    command("cp blk:binary.bin tmp:bits", r"cp: copied .*bytes=2051")
    ref = REFERENCES["binary.bin"]
    command("run cksum tmp:bits", u50.raw_literal(f"{ref['crc']} 2051 tmp:bits"), 0)
    command("cp tmp:bits tmp:bits2", r"cp: copied .*bytes=2051")
    command("run cksum tmp:bits2", u50.raw_literal(f"{ref['crc']} 2051 tmp:bits2"), 0)
    for name in ("bits", "bits2"):
        command(f"run rm tmp:{name}", u50.raw_literal("rm: removed"), 0)
        command(f"run stat tmp:{name}", [u50.raw_literal(x) for x in ("stat: err ", "not-found")], 1)


def exercise_install(command):
    count = REFERENCES["runtime.elf"]["bytes"]
    command("install blk:runtime.elf tmp:app", rf"install: installed .*bytes={count}\b")
    command("run stat tmp:app", rf"file bytes={count} exec=yes name=tmp:app", 0)
    command("export U51=installed", r"")
    child = command("run tmp:app 7", r"wait pid=\d+ exited code=7\b", 7)
    if re.search(u50.raw_literal("[BYE] env U51=installed"), child) is None:
        raise AssertionError("disk-installed native program did not receive its environment")
    command("cp tmp:app tmp:plain", rf"cp: copied .*bytes={count}\b")
    command("run stat tmp:plain", rf"file bytes={count} exec=no name=tmp:plain", 0)
    command("run tmp:plain", r"not-executable")
    # Separate OUTPUT calls can interleave with the shell's spawn/status text.
    # Require each actual diagnostic field in the raw response and exit1.
    command("run rm blk:hello.txt", [u50.raw_literal(x) for x in
            ("rm: err ", "read-only", "removal=not-removed", "cleanup=complete")], 1)
    command("run genfile blk:new 1 Z", [u50.raw_literal(x) for x in
            ("genfile: err ", "read-only", "destination=not-created", "acknowledged=0", "cleanup=complete")], 1)
    command("run stat blk:hello.txt", r"file bytes=49 exec=no name=blk:hello.txt", 0)
    command("run stat blk:new", [u50.raw_literal(x) for x in ("stat: err ", "not-found")], 1)
    for name in ("app", "plain"):
        command(f"run rm tmp:{name}", u50.raw_literal("rm: removed"), 0)
        command(f"run stat tmp:{name}", [u50.raw_literal(x) for x in ("stat: err ", "not-found")], 1)


if __name__ == "__main__":
    own = argparse.ArgumentParser(add_help=False)
    own.add_argument("--scenario", choices=("disk", "install"), default="disk")
    selection, remaining = own.parse_known_args()
    sys.argv[1:] = remaining
    base.diagnose = u50.diagnose
    base.main(build_image=build, drive=lambda s, r: exercise(s, r, selection.scenario), lane="U51", description=__doc__,
              validate_image=validate, session_type=u50.Session)
