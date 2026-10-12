#!/usr/bin/env python3
"""Build native terminal utilities and observe their real process output on TCG."""
import hashlib
import importlib
import json
from pathlib import Path
import re
import subprocess
import tarfile

base = importlib.import_module("run-u41-tcg")
u44 = importlib.import_module("run-u44-tcg")
observer = importlib.import_module("run-u43-tcg")
ROOT = Path(__file__).resolve().parents[1]
SOURCES = list(dict.fromkeys(u44.SOURCES + [
    "shared/src/console_contract.rs", "userland_rt/src/streams.rs", "userland_rt/src/services.rs",
    "userland_rt/src/file_apps.rs", "user/cat/src/main.rs", "user/cat/Cargo.toml",
    "user/cksum/src/main.rs", "user/cksum/Cargo.toml", "tools/manifest.py",
    "manifest/userland.toml", "Cargo.toml", "tools/run-u45-tcg.py",
]))


def build(args, run):
    u44.build(args, run)
    image_path = run / "image.json"
    image = json.loads(image_path.read_text())
    image["lane"] = "U45"
    image["source_sha256"].update({p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest() for p in SOURCES})
    image["programs"] = {}
    for app in ("cat", "cksum"):
        elf = run / f"stage/user-{app}.elf"
        pages = base.load_pages(elf)
        image["programs"][app] = {"bytes": elf.stat().st_size, "load_pages": pages, "demand": pages + 5, "reserve": 29}
    loader = (ROOT / "init/src/loader.rs").read_text()
    spec = re.sub(r"//[^\n]*", "", loader.split('elf_name: "console.elf",', 1)[1].split("grant_untyped", 1)[0])
    image["console_band"] = list(map(int, re.search(r"stage_span: SlotSpan\s*\{\s*base: (\d+),\s*limit: (\d+)", spec).groups()))
    image["console_load_pages"] = base.load_pages(run / "stage/console.elf")
    image["console_demand"] = image["console_load_pages"] + 5
    with tarfile.open(run / "stage/initramfs.tar") as archive:
        programs = [m for m in archive.getmembers() if m.name.startswith("user-") and m.name.endswith(".elf")]
    tar_bytes = sum(512 + ((m.size + 511) // 512) * 512 for m in programs) + 1024
    image["delegated_pack"] = {"programs": len(programs), "tar_bytes": tar_bytes,
                               "frames": 1 + (tar_bytes + 4095) // 4096, "frame_limit": 192}
    crc, count = subprocess.run(["cksum", str(run / "binary.bin")], stdout=subprocess.PIPE,
                                check=True, text=True).stdout.split()[:2]
    image["binary_posix_crc"] = int(crc); image["binary_bytes"] = int(count)
    validate(image, run)
    image_path.write_text(json.dumps(image, indent=2) + "\n")


def validate(image, _run):
    if image.get("lane") != "U45" or not set(SOURCES).issubset(image.get("source_sha256", {})):
        raise ValueError("U45 needs its own built image and complete source receipts")
    for member in ("console", "shell", "tmpfs", "vfs", "pm"):
        lo, hi = image[member + "_band"]
        if image[member + "_demand"] > hi - lo:
            raise ValueError(f"{member} staging exceeds its band")
    for name in ("cat", "cksum"):
        app = image["programs"][name]
        if app["demand"] > app["reserve"]:
            raise ValueError(f"{name} does not fit the ordinary 29-slot program reserve")
    if image["delegated_pack"]["frames"] > image["delegated_pack"]["frame_limit"]:
        raise ValueError("new utilities exceed the delegated pack frame cap")


def exercise(session, records):
    def command(text, pattern):
        response = session.command(text)
        records.append({"command": text, "response": response, "expected": pattern})
        if re.search(pattern, response) is None:
            raise AssertionError(f"{text}: expected {pattern!r} in {response!r}")
        return response
    command("help", r"\brun\b")
    # Start with the new native path, ahead of copy/install or legacy probes.
    response = command("run cat blk:hello.txt", r"VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk")
    if re.search(r"wait pid=\d+ exited code=0", response) is None:
        raise AssertionError("cat did not complete successfully")
    expected = int(subprocess.run(["cksum"], input=u44.binary_fixture(), stdout=subprocess.PIPE, check=True).stdout.split()[0])
    response = command("run cksum blk:binary.bin", rf"{expected} 2051 blk:binary\.bin")
    if re.search(r"wait pid=\d+ exited code=0", response) is None:
        raise AssertionError("cksum did not complete successfully")
    command("echo abc >tmp:sample", r"wrote")
    command("run cat tmp:sample", r"abc")
    command("run cksum tmp:sample", r"\d+ \d+ tmp:sample")
    command("run cat tmp:missing", r"cat: err not-found")
    command("run cksum", r"usage: run cksum")
    command("echo input-owner-retained", r"input-owner-retained")
    return records


if __name__ == "__main__":
    base.main(build_image=build, drive=exercise, lane="U45", description=__doc__,
              validate_image=validate, session_type=observer.Session)
