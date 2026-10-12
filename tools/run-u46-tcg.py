#!/usr/bin/env python3
"""Build and observe native ls/stat metadata programs on TCG."""
import hashlib
import importlib
import json
from pathlib import Path
import re

base = importlib.import_module("run-u41-tcg")
u45 = importlib.import_module("run-u45-tcg")
observer = importlib.import_module("run-u43-tcg")
ROOT = Path(__file__).resolve().parents[1]
SOURCES = list(dict.fromkeys(u45.SOURCES + [
    "userland_rt/src/directory.rs", "userland_rt/src/directory_apps.rs",
    "user/ls/Cargo.toml", "user/ls/src/main.rs", "user/stat/Cargo.toml",
    "user/stat/src/main.rs", "tools/run-u46-tcg.py",
]))


def build(args, run):
    u45.build(args, run)
    path = run / "image.json"
    image = json.loads(path.read_text())
    image["lane"] = "U46"
    image["source_sha256"].update({p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest() for p in SOURCES})
    for app in ("ls", "stat"):
        elf = run / f"stage/user-{app}.elf"
        pages = base.load_pages(elf)
        image["programs"][app] = {"bytes": elf.stat().st_size, "load_pages": pages,
                                  "demand": pages + 5, "reserve": 29}
    validate(image, run)
    path.write_text(json.dumps(image, indent=2) + "\n")


def validate(image, _run):
    if image.get("lane") != "U46" or not set(SOURCES).issubset(image.get("source_sha256", {})):
        raise ValueError("U46 needs its own image and complete source receipts")
    for member in ("console", "shell", "tmpfs", "vfs", "pm"):
        lo, hi = image[member + "_band"]
        if image[member + "_demand"] > hi - lo:
            raise ValueError(f"{member} exceeds its unchanged staging band")
    for name in ("cat", "cksum", "ls", "stat"):
        app = image["programs"][name]
        if app["demand"] > app["reserve"]:
            raise ValueError(f"{name} exceeds the ordinary program reserve")
    if image["delegated_pack"]["frames"] > image["delegated_pack"]["frame_limit"]:
        raise ValueError("metadata programs exceed the delegated pack frame cap")


def exercise(session, records):
    def command(text, pattern, code=None):
        response = session.command(text)
        records.append({"command": text, "response": response, "expected": pattern, "exit_code": code})
        if re.search(pattern, response) is None:
            raise AssertionError(f"{text}: missing {pattern!r}")
        if code is not None and re.search(rf"wait pid=\d+ exited code={code}\b", response) is None:
            raise AssertionError(f"{text}: missing native exit code {code}")
    command("help", r"\brun\b")
    # The first process command is this lane's new program, not an older probe.
    command("run ls -l blk:", r"file bytes=2051 exec=no binary\.bin", 0)
    command("run stat blk:binary.bin", r"file bytes=2051 exec=no name=blk:binary\.bin", 0)
    command("echo " + "x" * 52 + " >tmp:sample", r"wrote")
    command("run stat tmp:sample", r"file bytes=53 exec=no name=tmp:sample", 0)
    command("chmod +x tmp:sample", r"")
    command("run ls -l tmp:", r"file bytes=53 exec=yes sample", 0)
    command("run stat tmp:missing", r"stat: err not-found", 1)
    command("run stat", r"usage: run stat", 2)
    command("echo input-owner-retained", r"input-owner-retained")


if __name__ == "__main__":
    base.main(build_image=build, drive=exercise, lane="U46", description=__doc__,
              validate_image=validate, session_type=observer.Session)
