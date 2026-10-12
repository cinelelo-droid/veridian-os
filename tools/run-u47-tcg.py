#!/usr/bin/env python3
"""Build and observe native exclusive RAM-file generation on TCG."""
import hashlib
import importlib
import json
from pathlib import Path
import re
import subprocess

base = importlib.import_module("run-u41-tcg")
u46 = importlib.import_module("run-u46-tcg")
observer = importlib.import_module("run-u43-tcg")
ROOT = Path(__file__).resolve().parents[1]
SOURCES = list(dict.fromkeys(u46.SOURCES + [
    "userland_rt/src/writer.rs", "userland_rt/src/genfile.rs",
    "user/genfile/Cargo.toml", "user/genfile/src/main.rs", "tools/run-u47-tcg.py",
]))


def build(args, run):
    u46.build(args, run)
    path = run / "image.json"
    image = json.loads(path.read_text())
    image["lane"] = "U47"
    image["source_sha256"].update({p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest() for p in SOURCES})
    elf = run / "stage/user-genfile.elf"
    pages = base.load_pages(elf)
    image["programs"]["genfile"] = {"bytes": elf.stat().st_size, "load_pages": pages,
                                   "demand": pages + 5, "reserve": 29}
    validate(image, run)
    path.write_text(json.dumps(image, indent=2) + "\n")


def validate(image, _run):
    if image.get("lane") != "U47" or not set(SOURCES).issubset(image.get("source_sha256", {})):
        raise ValueError("U47 needs its own image and complete source receipts")
    for member in ("console", "shell", "tmpfs", "vfs", "pm"):
        lo, hi = image[member + "_band"]
        if image[member + "_demand"] > hi - lo:
            raise ValueError(f"{member} exceeds its unchanged staging band")
    for name in ("cat", "cksum", "ls", "stat", "genfile"):
        app = image["programs"][name]
        if app["demand"] > app["reserve"]:
            raise ValueError(f"{name} exceeds the ordinary program reserve")
    if image["delegated_pack"]["frames"] > image["delegated_pack"]["frame_limit"]:
        raise ValueError("native generators exceed the delegated pack frame cap")


def exercise(session, records):
    def command(text, pattern, code=None):
        response = session.command(text)
        records.append({"command": text, "response": response, "expected": pattern, "exit_code": code})
        if re.search(pattern, response) is None:
            raise AssertionError(f"{text}: missing {pattern!r}")
        if code is not None and re.search(rf"wait pid=\d+ exited code={code}\b", response) is None:
            raise AssertionError(f"{text}: missing native exit code {code}")
    command("help", r"\brun\b")
    command("run genfile tmp:7 53", r"genfile: created bytes=53", 0)
    command("run stat tmp:7", r"file bytes=53 exec=no name=tmp:7", 0)
    crc = int(subprocess.run(["cksum"], input=bytes(range(53)), stdout=subprocess.PIPE, check=True).stdout.split()[0])
    command("run cksum tmp:7", rf"{crc} 53 tmp:7", 0)
    command("run genfile tmp:7 1", r"genfile: err exists destination=not-created", 1)
    command("run cksum tmp:7", rf"{crc} 53 tmp:7", 0)
    command("run genfile tmp:letters 55 abc", r"genfile: created bytes=55", 0)
    command("run stat tmp:letters", r"file bytes=55 exec=no name=tmp:letters", 0)
    command("run genfile blk:readonly 1", r"genfile: err read-only destination=not-created", 1)
    command("run genfile tmp:bad 65537", r"usage: run genfile", 2)
    command("echo input-owner-retained", r"input-owner-retained")


if __name__ == "__main__":
    base.main(build_image=build, drive=exercise, lane="U47", description=__doc__,
              validate_image=validate, session_type=observer.Session)
