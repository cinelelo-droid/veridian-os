#!/usr/bin/env python3
"""Verify real theme changes and retained native input on the extensible desktop."""
import hashlib
import importlib
import json
from pathlib import Path

u54 = importlib.import_module("run-u54-tcg")
ROOT = Path(__file__).resolve().parents[1]
SOURCES = list(dict.fromkeys(u54.SOURCES + [
    "console/src/actions.rs", "console/src/layout.rs", "console/src/theme.rs",
    "console/src/components.rs", "tools/run-u55-tcg.py",
]))


def build(args, run):
    u54.build(args, run)
    path = run / "image.json"
    data = json.loads(path.read_text())
    data["lane"] = "U55"
    data["source_sha256"].update({name: hashlib.sha256((ROOT / name).read_bytes()).hexdigest() for name in SOURCES})
    validate(data, run)
    path.write_text(json.dumps(data, indent=2) + "\n")


def validate(data, run):
    if data.get("lane") != "U55" or not set(SOURCES).issubset(data.get("source_sha256", {})):
        raise ValueError("U55 requires the actual theme/layout/action/component receipts")
    u54.validate(dict(data, lane="U54"), run)


def type_text(qmp, session, text):
    for char in text:
        offset = len(u54.u53.u50.observer.echo_view(session.data)[0])
        shifted = char.isupper() or char in u54.u53.SHIFT
        qcode = u54.u53.SHIFT.get(char, u54.u53.PLAIN.get(char, char.lower()))
        if shifted:
            qmp.key("shift", True)
        qmp.tap(qcode)
        if shifted:
            qmp.key("shift", False)
        session.expect_echo(char.encode("ascii"), offset, 30)


def exercise(session, records):
    u54.exercise(session, records)
    qmp = u54.u53.Qmp(Path(session.log.name).parent / "monitor.sock")
    run = Path(session.log.name).parent
    try:
        # Leave an actual unsubmitted command in the shell's native READ state.
        start = len(session.data)
        type_text(qmp, session, "echo Theme-")
        session.expect(b"[CONSOLE] rx drained", start, 30)
        before = len(session.data)
        qmp.tap("f5")
        end = session.expect(b"[CONSOLE] desktop theme=Escuro", before, 90)
        response = bytes(session.data[before:end]).decode("ascii", errors="replace")
        if "[SHELL] cmd=" in response or "console epoch released" in response:
            raise AssertionError("theme action submitted/cleared input or released its epoch")
        palette = {"ink": (235, 234, 244), "paper": (36, 38, 49),
                   "cursor": (166, 155, 255), "menu": (35, 35, 50)}
        u54.capture(qmp, run, records, "desktop-dark-partial", ("echo Theme-", "Welcome to VeridianOS"), palette)
        records.append({"shortcut": 5, "input": "native PS/2 function key", "theme": "Escuro",
                        "partial_input_retained": True, "no_console_input_packet": True, "response": response})
        start = len(session.data)
        type_text(qmp, session, "Retained")
        qmp.tap("ret")
        command = session.expect(b"[SHELL] cmd=echo", start, 30)
        echoed = session.expect(b"Theme-Retained", command, 30)
        session.expect(b"veridian> ", echoed, 30)
        records.append({"command": "echo Theme-Retained", "input": "native PS/2; continued across theme change",
                        "completed": True, "expected": "Theme-Retained"})
        u54.capture(qmp, run, records, "desktop-dark", ("Theme-Retained", "veridian>"), palette)
        start = len(session.data)
        qmp.tap("f5")
        end = session.expect(b"[CONSOLE] desktop theme=Claro", start, 90)
        response = bytes(session.data[start:end]).decode("ascii", errors="replace")
        if "[SHELL] cmd=" in response or "console epoch released" in response:
            raise AssertionError("returning to light changed console ownership")
        records.append({"shortcut": 5, "input": "native PS/2 function key", "theme": "Claro",
                        "output_retained": True, "response": response})
        u54.capture(qmp, run, records, "desktop-light-return", ("Theme-Retained", "Welcome to VeridianOS"))
    finally:
        qmp.close()


if __name__ == "__main__":
    u54.u53.base.diagnose = u54.u53.u50.diagnose
    u54.u53.base.main(build_image=build, drive=exercise, lane="U55", description=__doc__,
                      validate_image=validate, session_type=u54.u53.u50.Session)
