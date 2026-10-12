#!/usr/bin/env python3
"""Build and observe bounded native launch; distinguish refusal from child completion."""
import hashlib
import importlib
import json
from pathlib import Path
import re

base = importlib.import_module("run-u41-tcg")
u48 = importlib.import_module("run-u48-tcg")
observer = importlib.import_module("run-u43-tcg")
ROOT = Path(__file__).resolve().parents[1]
SOURCES = list(dict.fromkeys(u48.SOURCES + [
    "shell/src/program_launch.rs", "shell/src/process.rs",
    "shell/src/process_native.rs", "tools/run-u49-tcg.py",
]))


def build(args, run):
    u48.build(args, run)
    path = run / "image.json"
    image = json.loads(path.read_text())
    image["lane"] = "U49"
    image["source_sha256"].update({p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest() for p in SOURCES})
    validate(image, run)
    path.write_text(json.dumps(image, indent=2) + "\n")


def validate(image, _run):
    if image.get("lane") != "U49" or not set(SOURCES).issubset(image.get("source_sha256", {})):
        raise ValueError("U49 requires its own source receipts")
    for member in ("console", "shell", "tmpfs", "vfs", "pm"):
        lo, hi = image[member + "_band"]
        if image[member + "_demand"] > hi - lo:
            raise ValueError(f"{member} exceeds its staging band")
    for app in image["programs"].values():
        if app["demand"] > app["reserve"]:
            raise ValueError("program exceeds its reserve")
    pack = image["delegated_pack"]
    if pack["frames"] > pack["frame_limit"]:
        raise ValueError("program pack exceeds its frame cap")


def exercise(session, records):
    response = session.command("help")
    records.append({"command": "help", "response": response, "expected": r"\brun\b"})
    if re.search(r"\brun\b", response) is None:
        raise AssertionError("help missing run")
    response = session.command("run bye 7")
    child = re.search(r"wait pid=\d+ exited code=7\b", response) is not None
    refused = re.search(r"run: launch (?:deadline|clock failure|protocol failure|transport failure).*launch=(?:not-started|possible)", response) is not None
    records.append({"command": "run bye 7", "response": response,
                    "child_completed": child, "bounded_refusal": refused,
                    "expected": "exit7 or explicit uncertain/refused launch followed by prompt"})
    if not child and not refused:
        raise AssertionError("launch produced neither verified child status nor bounded diagnostic")
    response = session.command("echo u49-prompt-recovered")
    records.append({"command": "echo u49-prompt-recovered", "response": response,
                    "expected": "u49-prompt-recovered"})
    if "u49-prompt-recovered" not in response:
        raise AssertionError("prompt recovery missing")
    if child:
        u48.exercise(session, records)


if __name__ == "__main__":
    base.main(build_image=build, drive=exercise, lane="U49", description=__doc__,
              validate_image=validate, session_type=observer.Session)
