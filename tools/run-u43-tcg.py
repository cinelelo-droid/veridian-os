#!/usr/bin/env python3
"""Build and observe native ELF installation, permission and execution on TCG."""
import hashlib
import importlib
import json
from pathlib import Path
import re
import select
import subprocess
import time

base = importlib.import_module("run-u41-tcg")
ROOT = Path(__file__).resolve().parents[1]
SOURCES = ["pm/src/main.rs", "pm/src/spawn_door.rs", "pm/src/tmpfs_exec.rs",
           "pm/src/tmpfs_native.rs", "pm/src/elf_image.rs", "pm/src/pm_loader.rs",
           "tmpfs/src/main.rs", "tmpfs/src/storage.rs", "shell/src/programs.rs",
           "shared/src/d3_contract.rs", "shared/src/spawn_contract.rs",
           "shared/src/d3_session.rs", "shared/src/ddenv.rs", "userland_rt/src/lib.rs",
           "user/bye/src/main.rs", "tools/run-u41-tcg.py", "tools/run-u43-tcg.py",
           "tools/build_d1_disk.py", "init/src/pm_delegation.rs"]

ECHO_PREFIXES = tuple(b"[" + name + b"]" for name in
                      (b"CONSOLE", b"registry", b"SHELL", b"loader", b"SPAWN",
                       b"init", b"init-tx", b"init-rx", b"bootcheck"))


def echo_view(data):
    """Map echo bytes to raw positions, skipping known domain diagnostics.

    Used only for UART pacing and the input newline boundary. All response
    assertions and retained evidence use the complete unfiltered raw stream.
    Incomplete diagnostic prefixes/lines cannot count as an echo character.
    """
    visible, positions = bytearray(), []
    at = 0
    while at < len(data):
        if data[at] == ord("["):
            if any(data.startswith(prefix, at) for prefix in ECHO_PREFIXES):
                end = data.find(b"\n", at)
                if end < 0:
                    break
                at = end + 1
                continue
            if any(prefix.startswith(data[at:]) for prefix in ECHO_PREFIXES):
                break
        visible.append(data[at])
        positions.append(at)
        at += 1
    return bytes(visible), positions


class Session(base.Session):
    def expect_echo(self, marker, start, seconds):
        end = time.monotonic() + seconds
        while True:
            visible, positions = echo_view(self.data)
            at = visible.find(marker, start)
            if at >= 0:
                return at, positions
            if self.process.poll() is not None or time.monotonic() >= end:
                raise TimeoutError(f"UART echo bound waiting for {marker!r}; raw bytes={len(self.data)}")
            if select.select([self.sock], [], [], 0.2)[0]:
                data = self.sock.recv(65536)
                if not data:
                    raise RuntimeError("serial socket closed")
                self.data.extend(data)
                self.log.write(data)
                self.log.flush()

    def command(self, text):
        encoded = text.encode("ascii")
        if len(encoded) >= 128:
            raise ValueError("command exceeds native line bound")
        start = len(echo_view(self.data)[0])
        for byte in encoded:
            offset = len(echo_view(self.data)[0])
            self.sock.sendall(bytes([byte]))
            self.expect_echo(bytes([byte]), offset, 30)
        self.sock.sendall(b"\n")
        echoed, _ = self.expect_echo(encoded, start, 30)
        newline, positions = self.expect_echo(b"\n", echoed + len(encoded), 30)
        raw_start = positions[newline] + 1
        prompt = self.expect(b"veridian> ", raw_start, 120)
        return bytes(self.data[raw_start:prompt]).decode("ascii", errors="replace").replace("\r", "")


def build(args, run):
    base.build(args, run)
    image_path = run / "image.json"
    image = json.loads(image_path.read_text())
    # Install an actual in-repo native ELF from the read-only disk.
    # `app` is absent from the pack, so only the tmpfs path can run it.
    program = run / "stage/user-bye.elf"
    payload = program.read_bytes()
    if len(payload) > 65536 or "user-app.elf" in image["tar_entries"]:
        raise ValueError("runtime fixture does not establish the tmpfs-only path")
    # cp's unchanged raw-word pull has named sentinel ambiguity.
    # Refuse an unsuitable fixture; never edit bytes to force a pass.
    for off in range(0, len(payload), 8):
        word = int.from_bytes(payload[off:off + 8], "little")
        if word in (0x35, 0x37) or word >= 2**64 - 64:
            raise ValueError(f"cp fixture has a raw-wire sentinel at {off}")
    subprocess.run(["python3", str(ROOT / "tools/build_d1_disk.py"), str(run / "d1.img"),
                    "--extra-file", f"runtime.elf={program}"], check=True, cwd=ROOT)
    image["sha256"]["d1.img"] = hashlib.sha256((run / "d1.img").read_bytes()).hexdigest()
    image["lane"] = "U43"
    image["runtime_elf_bytes"] = len(payload)
    image["runtime_elf_sha256"] = hashlib.sha256(payload).hexdigest()
    image["source_sha256"].update({p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest() for p in SOURCES})
    image["pm_load_pages"] = base.load_pages(run / "stage/pm.elf")
    image["pm_demand"] = image["pm_load_pages"] + 5
    image["pm_band"] = [3760, 3888]
    image["tmpfs_load_pages"] = base.load_pages(run / "stage/tmpfs.elf")
    image["tmpfs_demand"] = image["tmpfs_load_pages"] + 5
    image["tmpfs_band"] = [1140, 1199]
    validate(image, run)
    image_path.write_text(json.dumps(image, indent=2) + "\n")


def validate(image, _run):
    if image.get("lane") != "U43" or not set(SOURCES).issubset(image.get("source_sha256", {})):
        raise ValueError("U43 needs its own built image and complete source receipts")
    for member in ("pm", "tmpfs", "shell"):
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
    command("help", r"\brun\b")
    command("run app", r"no-such-program")
    command("cp blk:runtime.elf tmp:app", r"cp: copied .*bytes=\d+")
    command("run tmp:app", r"not-executable")
    command("chmod +x tmp:app", r"chmod:.*\+x|chmod:.*exec|chmod:.*attrs")
    command("export U43=runtime", r"")
    response = command("run tmp:app 7", r"wait pid=\d+ exited code=7")
    if "[BYE] exit code=7" not in response or "[BYE] env U43=runtime" not in response:
        raise AssertionError("runtime program did not witness argv/envp and its own real exit")
    command("run --bare tmp:app", r"wait pid=\d+ exited code=0")
    command("chmod -x tmp:app", r"chmod:")
    command("run tmp:app", r"not-executable")
    command("chmod +x tmp:app", r"chmod:")
    command("echo invalid >tmp:app", r"wrote")
    command("run tmp:app", r"not-executable")
    command("chmod +x tmp:app", r"chmod:")
    command("run tmp:app", r"malformed")
    command("rm tmp:app", r"deleted")
    command("run tmp:app", r"no-such-program")
    return records


if __name__ == "__main__":
    base.main(build_image=build, drive=exercise, lane="U43", description=__doc__, validate_image=validate, session_type=Session)
