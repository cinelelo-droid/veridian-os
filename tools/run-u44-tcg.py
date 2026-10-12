#!/usr/bin/env python3
"""Build and observe native binary copies and explicit installation on TCG."""
import hashlib
import importlib
import json
from pathlib import Path
import re
import subprocess

base = importlib.import_module("run-u41-tcg")
observer = importlib.import_module("run-u43-tcg")
ROOT = Path(__file__).resolve().parents[1]
SOURCES = list(dict.fromkeys(observer.SOURCES + [
    "shell/src/file_transfer.rs", "shell/src/file_transfer_native.rs",
    "vfs_server/src/main.rs", "tmpfs/Cargo.toml", "Cargo.lock", "tools/run-u44-tcg.py",
] + [str(p.relative_to(ROOT)) for p in sorted((ROOT / "crates/veridian-vfs-core/src").rglob("*.rs"))]))


def binary_fixture():
    controls = [0x35, 0x37, 2**64 - 1, 2**64 - 64, 0xFFFFFFFF00000037]
    pattern = b"".join(word.to_bytes(8, "little") for word in controls) + bytes(range(256))
    return (pattern * 8)[:2051]


def build(args, run):
    base.build(args, run)
    image_path = run / "image.json"
    image = json.loads(image_path.read_text())
    program = run / "stage/user-bye.elf"
    payload = program.read_bytes()
    if len(payload) > 65536 or "user-app.elf" in image["tar_entries"]:
        raise ValueError("runtime program must fit RAM and be absent under the app pack name")
    fixture = run / "binary.bin"
    fixture.write_bytes(binary_fixture())
    subprocess.run(["python3", str(ROOT / "tools/build_d1_disk.py"), str(run / "d1.img"),
                    "--extra-file", f"runtime.elf={program}", "--extra-file", f"binary.bin={fixture}"], check=True, cwd=ROOT)
    image["sha256"]["d1.img"] = hashlib.sha256((run / "d1.img").read_bytes()).hexdigest()
    image["sha256"]["binary.bin"] = hashlib.sha256(fixture.read_bytes()).hexdigest()
    image["lane"] = "U44"
    image["runtime_elf_bytes"] = len(payload)
    image["runtime_elf_sha256"] = hashlib.sha256(payload).hexdigest()
    image["binary_bytes"] = len(fixture.read_bytes())
    image["source_sha256"].update({p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest() for p in SOURCES})
    loader = (ROOT / "init/src/loader.rs").read_text()
    for member, elf in [("pm", "pm.elf"), ("tmpfs", "tmpfs.elf"), ("vfs", "vfs_server.elf")]:
        image[member + "_load_pages"] = base.load_pages(run / "stage" / elf)
        image[member + "_demand"] = image[member + "_load_pages"] + 5
        if member == "pm":
            image[member + "_band"] = [3760, 3888]  # delegated pm, init/pm_delegation.rs
        else:
            spec = re.sub(r"//[^\n]*", "", loader.split(f'elf_name: "{elf}",', 1)[1].split("grant_untyped", 1)[0])
            image[member + "_band"] = list(map(int, re.search(r"stage_span: SlotSpan\s*\{\s*base: (\d+),\s*limit: (\d+)", spec).groups()))
    validate(image, run)
    image_path.write_text(json.dumps(image, indent=2) + "\n")


def validate(image, _run):
    if image.get("lane") != "U44" or not set(SOURCES).issubset(image.get("source_sha256", {})):
        raise ValueError("U44 needs its own image and complete source receipts")
    for member in ("pm", "tmpfs", "vfs", "shell"):
        start, limit = image[member + "_band"]
        if image[member + "_demand"] > limit - start:
            raise ValueError(f"{member} staging exceeds its loader band")


def exercise(session, records):
    def command(text, pattern):
        response = session.command(text)
        records.append({"command": text, "response": response, "expected": pattern})
        if re.search(pattern, response) is None:
            raise AssertionError(f"{text}: expected {pattern!r} in {response!r}")
        return response
    command("help", r"\binstall\b")
    command("cp blk:binary.bin tmp:bits", r"cp: copied .*bytes=2051")
    command("stat tmp:bits", r"2051")
    command("cp tmp:bits tmp:bits2", r"cp: copied .*bytes=2051")
    command("install blk:runtime.elf tmp:app", r"install: installed .*bytes=\d+")
    command("install blk:runtime.elf tmp:app", r"install: exists")
    command("export U44=installed", r"")
    response = command("run tmp:app 7", r"wait pid=\d+ exited code=7")
    if "[BYE] exit code=7" not in response or "[BYE] env U44=installed" not in response:
        raise AssertionError("installed program did not witness its own argv/envp and exit")
    command("cp tmp:app tmp:plain", r"cp: copied .*bytes=\d+")
    command("run tmp:plain", r"not-executable")
    command("install blk:runtime.elf blk:other", r"install: use tmp:")
    for name in ("bits", "bits2", "app", "plain"):
        command(f"rm tmp:{name}", r"deleted")
    return records


if __name__ == "__main__":
    base.main(build_image=build, drive=exercise, lane="U44", description=__doc__,
              validate_image=validate, session_type=observer.Session)
