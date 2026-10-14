#!/usr/bin/env python3
"""Verify actual PS/2 pointer pixels, dock clicks, live text and theme interaction."""
import hashlib
import importlib
import json
from pathlib import Path
import re
import time
from PIL import Image

u55 = importlib.import_module("run-u55-tcg")
ROOT = Path(__file__).resolve().parents[1]
SOURCES = list(dict.fromkeys(u55.SOURCES + [
    "console/src/mouse.rs", "console/src/pointer.rs", "tools/run-u56-tcg.py",
]))
OUTLINE = [1, 3, 7, 15, 31, 63, 127, 255, 511, 1023, 2047, 4095, 8191,
           127, 247, 483, 961, 896, 256, 0]
FACE = [0, 0, 2, 6, 14, 30, 62, 126, 254, 510, 1022, 2046, 62, 54, 98,
        192, 384, 256, 0, 0]
LIGHT = {"ink": (48, 52, 67), "paper": (253, 253, 255),
         "cursor": (99, 102, 236), "menu": (246, 244, 250)}
DARK = {"ink": (235, 234, 244), "paper": (36, 38, 49),
        "cursor": (166, 155, 255), "menu": (35, 35, 50)}


def build(args, run):
    u55.build(args, run)
    path = run / "image.json"
    data = json.loads(path.read_text())
    data["lane"] = "U56"
    data["source_sha256"].update({name: hashlib.sha256((ROOT / name).read_bytes()).hexdigest() for name in SOURCES})
    validate(data, run)
    path.write_text(json.dumps(data, indent=2) + "\n")


def validate(data, run):
    if data.get("lane") != "U56" or not set(SOURCES).issubset(data.get("source_sha256", {})):
        raise ValueError("U56 requires its actual mouse/pointer/observer source receipts")
    u55.validate(dict(data, lane="U55"), run)


def capture(qmp, run, records, name, position, expected=(), palette=LIGHT):
    # Pause genuine VGA snapshots; retain unsuccessful mid-frame overlay samples.
    for attempt in range(8):
        qmp.request("stop")
        try:
            path = run / (name + ".png")
            qmp.request("screendump", {"filename": str(path), "format": "png"})
            frame = Image.open(path).convert("RGB")
            x0, y0 = position
            visible = all(frame.getpixel((x0 + x, y0 + y)) ==
                          (palette["paper"] if FACE[y] & (1 << x) else palette["ink"])
                          for y in range(min(20, 600 - y0)) for x in range(min(14, 800 - x0))
                          if OUTLINE[y] & (1 << x))
            if visible:
                u55.u54.capture(qmp, run, records, name, expected, palette)
                records[-1].update(pointer_position=list(position), actual_pointer_pixels_verified=True,
                                   snapshot_attempts=attempt + 1)
                return
            retry = run / (name + f".attempt-{attempt + 1}.png")
            path.rename(retry)
            records.append({"overlay_snapshot_attempt": retry.name, "sha256": hashlib.sha256(retry.read_bytes()).hexdigest(),
                            "source": "actual QEMU VGA framebuffer", "reason": "provider between overlay erase and redraw"})
        finally:
            qmp.request("cont")
        time.sleep(0.02)
    raise AssertionError("native pointer coverage absent from all bounded VGA samples")


def exercise(session, records):
    session.expect(b"[CONSOLE] mouse ready backend=ps2 packet=3 polled irq12=disabled", 0, 180)
    u55.exercise(session, records)
    qmp = u55.u54.u53.Qmp(Path(session.log.name).parent / "monitor.sock")
    run = Path(session.log.name).parent
    position = [12, 36]

    def move(x, y):
        while position != [x, y]:
            dx = max(-80, min(80, x - position[0]))
            dy = max(-80, min(80, y - position[1]))
            start = len(session.data)
            qmp.request("input-send-event", {"events": [
                {"type": "rel", "data": {"axis": "x", "value": dx}},
                {"type": "rel", "data": {"axis": "y", "value": dy}},
            ]})
            position[0] += dx
            position[1] += dy
            session.expect(f"[CONSOLE] pointer x={position[0]} y={position[1]}".encode(), start, 30)

    def button(down):
        qmp.request("input-send-event", {"events": [
            {"type": "btn", "data": {"down": down, "button": "left"}},
        ]})

    def click(action, command=None, expected=None):
        start = len(session.data)
        button(True)
        session.expect(f"[CONSOLE] mouse action={action}".encode(), start, 30)
        button(False)
        if command:
            at = session.expect(f"[SHELL] cmd={command}".encode(), start, 30)
            at = session.expect(expected.encode(), at, 60)
            end = session.expect(b"veridian> ", at, 60)
            response = bytes(session.data[start:end]).decode("ascii", errors="replace")
            records.append({"command": command, "input": "native PS/2 left click via QMP", "action": action,
                            "expected": expected, "completed": True, "response": response})
        else:
            records.append({"click": action, "input": "native PS/2 left click via QMP"})
        return start

    try:
        # A held button plus motion must not re-run a dock action.
        move(532, 550)
        start = len(session.data)
        button(True)
        at = session.expect(b"[CONSOLE] mouse action=1", start, 30)
        at = session.expect(b"[SHELL] cmd=help", at, 30)
        end = session.expect(b"veridian> ", at, 60)
        move(552, 550)
        button(False)
        response = bytes(session.data[start:end]).decode("ascii", errors="replace")
        if bytes(session.data[start:]).count(b"[CONSOLE] mouse action=1") != 1:
            raise AssertionError("held mouse button re-submitted help")
        records.append({"command": "help", "input": "native PS/2 left click/held motion", "completed": True,
                        "held_button_no_repeat": True, "response": response})
        move(356, 550)
        click(2, "run", "hello.txt")
        if not re.search(r"wait pid=\d+ exited code=0", records[-1]["response"]):
            raise AssertionError("mouse-launched native ls exit absent")
        capture(qmp, run, records, "desktop-mouse-files", position, ("hello.txt", "exited code=0"))
        move(444, 550)
        click(3, "ps", "processes (pm door LIST)")
        capture(qmp, run, records, "desktop-mouse-processes", position, ("processes (pm door LIST):", "live shell"))
        move(268, 550)
        start = click(4)
        at = session.expect(b"\x1b[2J\x1b[H", start, 30)
        session.expect(b"veridian> ", at, 30)
        move(112, 100)
        u55.u54.u53.u51.checked_command(session, records, "echo Pointer-Live", "Pointer-Live")
        capture(qmp, run, records, "desktop-pointer-over-live-output", position)
        move(700, 540)
        capture(qmp, run, records, "desktop-mouse-live-output", position, ("echo Pointer-Live", "Pointer-Live"))
        u55.type_text(qmp, session, "echo Mouse-")
        move(475, 14)
        start = click(5)
        end = session.expect(b"[CONSOLE] desktop theme=Escuro", start, 90)
        if "[SHELL] cmd=" in bytes(session.data[start:end]).decode("ascii", errors="replace"):
            raise AssertionError("theme click submitted a partial command")
        capture(qmp, run, records, "desktop-mouse-dark-partial", position, ("echo Mouse-", "Pointer-Live"), DARK)
        start = len(session.data)
        u55.type_text(qmp, session, "Retained")
        qmp.tap("ret")
        at = session.expect(b"[SHELL] cmd=echo", start, 30)
        at = session.expect(b"Mouse-Retained", at, 30)
        session.expect(b"veridian> ", at, 30)
        records.append({"command": "echo Mouse-Retained", "completed": True,
                        "input": "native keyboard line retained across a mouse theme click"})
        start = click(5)
        session.expect(b"[CONSOLE] desktop theme=Claro", start, 90)
        capture(qmp, run, records, "desktop-mouse-light-return", position, ("Mouse-Retained", "Pointer-Live"))
    finally:
        qmp.close()


if __name__ == "__main__":
    u55.u54.u53.base.diagnose = u55.u54.u53.u50.diagnose
    u55.u54.u53.base.main(build_image=build, drive=exercise, lane="U56", description=__doc__,
                        validate_image=validate, session_type=u55.u54.u53.u50.Session)
