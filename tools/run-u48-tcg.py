#!/usr/bin/env python3
"""Build and observe native RAM-file removal and storage reuse on TCG."""
import hashlib
import importlib
import json
from pathlib import Path
import re

base = importlib.import_module("run-u41-tcg")
u47 = importlib.import_module("run-u47-tcg")
observer = importlib.import_module("run-u43-tcg")
ROOT = Path(__file__).resolve().parents[1]
SOURCES = list(dict.fromkeys(u47.SOURCES + [
    "userland_rt/src/removal.rs", "user/rm/Cargo.toml", "user/rm/src/main.rs",
    "tools/run-u48-tcg.py",
]))


def build(args, run):
    u47.build(args, run)
    path = run / "image.json"
    image = json.loads(path.read_text())
    image["lane"] = "U48"
    image["source_sha256"].update({p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest() for p in SOURCES})
    elf = run / "stage/user-rm.elf"
    pages = base.load_pages(elf)
    image["programs"]["rm"] = {"bytes": elf.stat().st_size, "load_pages": pages,
                              "demand": pages + 5, "reserve": 29}
    validate(image, run)
    path.write_text(json.dumps(image, indent=2) + "\n")


def validate(image, _run):
    if image.get("lane") != "U48" or not set(SOURCES).issubset(image.get("source_sha256", {})):
        raise ValueError("U48 needs its own image and complete source receipts")
    for member in ("console", "shell", "tmpfs", "vfs", "pm"):
        lo, hi = image[member + "_band"]
        if image[member + "_demand"] > hi - lo:
            raise ValueError(f"{member} exceeds its unchanged staging band")
    for name in ("cat", "cksum", "ls", "stat", "genfile", "rm"):
        app = image["programs"][name]
        if app["demand"] > app["reserve"]:
            raise ValueError(f"{name} exceeds the ordinary program reserve")
    if image["delegated_pack"]["frames"] > image["delegated_pack"]["frame_limit"]:
        raise ValueError("native removal exceeds the delegated pack frame cap")


def exercise(session, records):
    def command(text, pattern, code=None):
        response = session.command(text)
        records.append({"command": text, "response": response, "expected": pattern, "exit_code": code})
        if re.search(pattern, response) is None:
            raise AssertionError(f"{text}: missing {pattern!r}")
        if code is not None and re.search(rf"wait pid=\d+ exited code={code}\b", response) is None:
            raise AssertionError(f"{text}: missing native exit code {code}")
    command("help", r"\brun\b")
    # Exercise the new program before relying on any earlier child program.
    command("run rm tmp:u48-missing", r"rm: err not-found removal=not-removed", 1)
    command("run genfile tmp:7 65536", r"genfile: created bytes=65536", 0)
    command("run rm tmp:7", r"rm: removed", 0)
    command("run stat tmp:7", r"stat: err not-found", 1)
    command("run genfile tmp:7 65536", r"genfile: created bytes=65536", 0)
    command("run rm tmp:7", r"rm: removed", 0)
    command("run rm tmp:7", r"rm: err not-found removal=not-removed", 1)
    command("run rm blk:hello.txt", r"rm: err read-only removal=not-removed", 1)
    command("run rm", r"usage: run rm", 2)
    command("echo input-owner-retained", r"input-owner-retained")


if __name__ == "__main__":
    base.main(build_image=build, drive=exercise, lane="U48", description=__doc__,
              validate_image=validate, session_type=observer.Session)
