#!/usr/bin/env python3
"""U42 native tmpfs session: shared arena growth, copy, no-space and reuse.

Uses the U41 native image/serial observer machinery, with an independently
hashed tmpfs implementation and measured tmpfs staging. TCG/max/smp1 only;
expected text in echoed input is excluded from response checks.
"""

import hashlib
import importlib
import json
from pathlib import Path
import re

base = importlib.import_module("run-u41-tcg")
ROOT = Path(__file__).resolve().parents[1]
SOURCES = ["tmpfs/src/main.rs", "tmpfs/src/storage.rs", "shared/src/d3_contract.rs",
           "shared/src/d3_session.rs", "userland_rt/src/lib.rs", "userland_rt/src/d3_len.rs",
           "libveridian/src/ipc.rs", "tools/run-u41-tcg.py", "tools/run-u42-tcg.py"]


def build(args, run):
    base.build(args, run)
    path = run / "image.json"
    image = json.loads(path.read_text())
    image["lane"] = "U42"
    image["source_sha256"].update({p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest() for p in SOURCES})
    pages = base.load_pages(run / "stage/tmpfs.elf")
    row = re.sub(r"//[^\n]*", "", (ROOT / "init/src/loader.rs").read_text().split('elf_name: "tmpfs.elf",', 1)[1].split("grant_untyped", 1)[0])
    start, limit = map(int, re.search(r"stage_span: SlotSpan\s*\{\s*base: (\d+),\s*limit: (\d+)", row).groups())
    image.update(tmpfs_load_pages=pages, tmpfs_demand=pages + 5, tmpfs_band=[start, limit])
    validate(image, run)
    path.write_text(json.dumps(image, indent=2) + "\n")


def validate(image, _run):
    if image.get("lane") != "U42" or not set(SOURCES).issubset(image.get("source_sha256", {})):
        raise ValueError("U42 needs its own build and complete source receipts")
    start, limit = image["tmpfs_band"]
    if image["tmpfs_demand"] > limit - start:
        raise ValueError("tmpfs staging exceeds its unchanged loader band")


def exercise(session, records):
    def command(text, pattern):
        if len(text.encode()) > 128:
            raise ValueError("scripted command exceeds native LINE_CAP")
        response = session.command(text)
        if re.search(pattern, response) is None:
            raise AssertionError(f"{text}: expected {pattern!r} in response {response!r}")
        records.append({"command": text, "response": response, "expected": pattern})
        return response

    command("mounts", r"RAM arena rw \(64KiB, 8 files, shared 4KiB pages\)")
    command("set payload=" + "Z" * 64, r"")
    # Four bounded 64-iteration loops append 256 65-byte lines. The
    # REPL line stays below 128 bytes and tmpfs remains the write venue.
    loop = "for a in 1 2 3 4; do let i=0; while test $i -lt 64; do echo $payload >>tmp:large; let i=i+1; done; done"
    command(loop, r"appended")
    command("stat tmp:large", r"16640")
    command("cp tmp:large tmp:copy", r"cp: copied .*bytes=16640")
    command("stat tmp:copy", r"16640")
    command("cp tmp:large tmp:third", r"cp: copied .*bytes=16640")
    command("cp tmp:large tmp:partial", r"cp: err no-space")
    command("stat tmp:partial", r"not-found")
    command("rm tmp:copy", r"deleted")
    command("cp tmp:large tmp:reused", r"cp: copied .*bytes=16640")
    command("echo reset >tmp:large", r"wrote")
    command("stat tmp:large", r"6")
    command("cat tmp:large", r"reset")
    command("rm tmp:large", r"deleted")
    command("rm tmp:third", r"deleted")
    command("rm tmp:reused", r"deleted")
    return records


if __name__ == "__main__":
    base.main(build_image=build, drive=exercise, lane="U42", description=__doc__, validate_image=validate)
