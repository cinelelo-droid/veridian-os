#!/usr/bin/env python3
"""Observe sustained program use, live/job protection and filesystem work in one boot."""
import argparse
import hashlib
import importlib
import json
from pathlib import Path
import re
import sys

u51 = importlib.import_module("run-u51-tcg")
u50 = u51.u50
base = u51.base
ROOT = Path(__file__).resolve().parents[1]
SOURCES = list(dict.fromkeys(u51.SOURCES + [
    "pm/src/proc_table.rs", "pm/src/spawn_pool.rs", "pm/src/spawn_door.rs",
    "shell/src/process_native.rs", "shell/src/main.rs", "userland_rt/src/lib.rs",
    "shared/src/spawn_contract.rs", "tools/run-u52-tcg.py",
]))


def build(args, run):
    u51.build(args, run)
    path = run / "image.json"
    image = json.loads(path.read_text())
    image["lane"] = "U52"
    image["source_sha256"].update({p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest() for p in SOURCES})
    validate(image, run)
    path.write_text(json.dumps(image, indent=2) + "\n")


def validate(image, run):
    if image.get("lane") != "U52" or not set(SOURCES).issubset(image.get("source_sha256", {})):
        raise ValueError("U52 requires complete own source receipts")
    u51.validate(dict(image, lane="U51"), run)


def exercise(session, records, sequential_launches=20):
    session.expect(b"[VFS] serving", 0, 180)
    boot = bytes(session.data).decode("ascii", errors="replace").replace("\r", "")
    chain = ["bdf=0000:00:03.0 vendor=1af4 device=1042",
             "[VBLK] VBLK_DDENV_CORROBORATED gen=1 handle=70 dma_auth=69",
             "[VBLK] VBLK_IRQ_DRIVEN", "[D3] blk provider registered",
             "[D3] vfs server: mount ok", "[VFS] serving"]
    if not all(marker in boot for marker in chain):
        raise AssertionError("missing native PCI/claim/IRQ/mount/publication chain")
    records.append({"boot_chain": chain, "same_boot": True})

    def command(text, expected, code=None):
        return u51.checked_command(session, records, text, expected, code)

    command("help", r"\brun\b")
    live = command("run --background hello", r"job %(\d+) pid=(\d+) background")
    live_job, live_pid = map(int, re.search(r"job %(\d+) pid=(\d+) background", live).groups())
    done = command("run --background bye 7", r"job %(\d+) pid=(\d+) background")
    done_job, done_pid = map(int, re.search(r"job %(\d+) pid=(\d+) background", done).groups())
    command(f"wait -t 1s %{done_job}", rf"wait pid={done_pid} exited code=7")
    previous = done_pid
    launched = []
    for sequence in range(sequential_launches):
        response = command("run bye 0", r"wait pid=\d+ exited code=0\b", 0)
        pid = int(re.search(r"wait pid=(\d+) exited code=0\b", response)[1])
        if pid <= previous or pid in (0x77, 0x78):
            raise AssertionError("new PID reused/truncated or aliased a raw pull sentinel")
        previous = pid
        launched.append(pid)
    records.append({"completed_sequential_launches": len(launched), "pids": launched,
                    "same_boot": True, "table_capacity_unchanged": 20})
    snapshot = command("ps", rf"  pid {live_pid} live hello")
    rows = [int(pid) for pid in re.findall(r"  pid (\d+) (?:live|exit|kill|fault)\b", snapshot)]
    if len(rows) != 20 or rows != sorted(set(rows)) or done_pid in rows:
        raise AssertionError("bounded PID-ordered history did not retire confirmed terminal rows")
    records.append({"pressure_snapshot_pids": rows, "live_pid_preserved": live_pid,
                    "confirmed_terminal_pid_retired": done_pid})
    command(f"wait -t 0 %{done_job}", rf"wait pid={done_pid} exited code=7")
    command(f"wait -t 0 %{live_job}", u50.raw_literal("wait: deadline reached (child remains live)"))
    command("jobs", rf"job pid={done_pid} exited code=7")
    command(f"kill {live_pid}", rf"killed pid={live_pid}")
    command(f"wait -t 1s %{live_job}", rf"wait pid={live_pid} killed code=0")
    # Native disk/RAM work now fits in the same sustained boot.
    u51.exercise_disk(command)
    u51.exercise_install(command)
    command(f"wait -t 0 %{live_job}", rf"wait pid={live_pid} killed code=0")
    command(f"wait -t 0 %{done_job}", rf"wait pid={done_pid} exited code=7")
    command("jobs -c", r"jobs: cleared=2")
    observed = sorted({int(pid) for row in records for pid in
                       re.findall(r"wait pid=(\d+) (?:exited|killed|running)", row.get("response", ""))})
    if 0x77 in observed or 0x78 in observed:
        raise AssertionError("native sequence allocated a raw PID sentinel")
    records.append({"observed_unique_pids": observed,
                    "sentinel_boundary_crossed": observed[-1] > 0x78,
                    "maximum_observed_pid": observed[-1]})
    command("echo u52-continuous-use", "u52-continuous-use")
    raw = bytes(session.data).decode("ascii", errors="replace")
    for forbidden in ("proc-table full", "terminal cleanup deferred"):
        if forbidden in raw:
            raise AssertionError(f"healthy sustained boot contains {forbidden}")


if __name__ == "__main__":
    own = argparse.ArgumentParser(add_help=False)
    own.add_argument("--sequential-launches", type=int, default=20)
    selection, remaining = own.parse_known_args()
    if not 20 <= selection.sequential_launches <= 2000:
        own.error("--sequential-launches must be within 20..2000")
    sys.argv[1:] = remaining
    base.diagnose = u50.diagnose
    base.main(build_image=build,
              drive=lambda session, records: exercise(session, records, selection.sequential_launches),
              lane="U52", description=__doc__,
              validate_image=validate, session_type=u50.Session)
