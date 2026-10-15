#!/usr/bin/env python3
"""Observe the native file browser with real VFS/tmpfs data and preserved terminal input."""
import hashlib
import importlib
import json
from pathlib import Path
import re
from PIL import Image

u56 = importlib.import_module("run-u56-tcg")
u55 = u56.u55
ROOT = Path(__file__).resolve().parents[1]
SOURCES = list(dict.fromkeys(u56.SOURCES + [
    "console/src/files.rs", "console/src/file_exchange.rs", "console/src/file_worker.rs",
    "console/src/desktop_events.rs", "userland_rt/src/directory.rs", "userland_rt/src/services.rs",
    "tools/run-u57-tcg.py",
]))


def build(args, run):
    u56.build(args, run)
    path = run / "image.json"
    data = json.loads(path.read_text())
    data["lane"] = "U57"
    data["source_sha256"].update({name: hashlib.sha256((ROOT / name).read_bytes()).hexdigest() for name in SOURCES})
    validate(data, run)
    path.write_text(json.dumps(data, indent=2) + "\n")


def validate(data, run):
    if data.get("lane") != "U57" or not set(SOURCES).issubset(data.get("source_sha256", {})):
        raise ValueError("U57 requires its real browser/worker/runtime/observer receipts")
    u56.validate(dict(data, lane="U56"), run)


def verify_text(frame, font_name, x, y, text, ink, background):
    # Adjacent glyph boxes can overlap. Zero coverage leaves prior ink intact;
    # compare the final composed string, including every background pixel.
    glyphs = u55.u54.glyphs(font_name, ink, background)
    expected = {}
    for byte in text.encode("ascii"):
        advance, width, height, x0, y0, coverage = glyphs[byte]
        for gy in range(height):
            for gx in range(width):
                point = (x + x0 + gx, y + y0 + gy)
                expected.setdefault(point, tuple(background))
                alpha = coverage[gy * width + gx]
                if alpha:
                    expected[point] = u55.u54.blend(ink, background, alpha)
        x += advance
    for point, colour in expected.items():
        if frame.getpixel(point) != colour:
            raise AssertionError(f"real glyph absent: {text!r} at {point}")


def capture(qmp, run, records, name, position, labels=(), palette=u56.LIGHT, terminal=()):
    u56.capture(qmp, run, records, name, position, terminal, palette)
    frame = Image.open(run / (name + ".png")).convert("RGB")
    receipts = []
    for item in labels:
        x, y, text, background = item[:4]
        ink = item[4] if len(item) == 5 else palette["ink"]
        verify_text(frame, "ui-sans", x, y, text, ink, background)
        receipts.append({"x": x, "y": y, "text": text, "background": background, "ink": ink})
    records[-1]["actual_browser_glyphs_verified"] = receipts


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

    def click(x, y):
        move(x, y)
        start = len(session.data)
        button(True)
        button(False)
        return start

    def visible(root, count, start):
        marker = f"[FILES] visible root={root} entries={count} status=ready".encode()
        end = session.expect(marker, start, 120)
        response = bytes(session.data[start:end + len(marker)]).decode("ascii", errors="replace")
        records.append({"browser_root": root, "entries": count, "real_snapshot_visible": True, "response": response})
        return end

    def terminal(start):
        at = session.expect(b"[FILES] terminal", start, 30)
        session.expect(b"[CONSOLE] desktop composed strips=25", at, 90)

    def checked(command, expected, code=None):
        return u55.u54.u53.u51.checked_command(session, records, command, expected, code)

    try:
        # Open/close are UI intents: retain an actual unsubmitted shell draft.
        u55.type_text(qmp, session, "echo Explorer-")
        start = len(session.data)
        qmp.tap("f2")
        visible("blk:", 6, start)
        if b"[SHELL] cmd=" in session.data[start:]:
            raise AssertionError("file browser submitted the shell draft")
        capture(qmp, run, records, "files-disk", position,
                [(192, 114, "blk:", u56.LIGHT["paper"]), (224, 240, "hello.txt", u56.LIGHT["paper"]), (728, 240, "49", u56.LIGHT["paper"], (121, 120, 137))])
        start = click(230, 248)
        session.expect(b"[FILES] selected name=hello.txt", start, 90)
        move(780, 420)
        capture(qmp, run, records, "files-selection", position,
                [(192, 474, "hello.txt", u56.LIGHT["paper"])])
        start = click(100, 204)
        visible("tmp:", 0, start)
        capture(qmp, run, records, "files-ram-empty", position, [(192, 114, "tmp:", u56.LIGHT["paper"])])
        start = len(session.data)
        qmp.tap("f5")
        session.expect(b"[CONSOLE] desktop theme=Escuro", start, 90)
        capture(qmp, run, records, "files-ram-dark", position, [(192, 114, "tmp:", u56.DARK["paper"])], u56.DARK)
        start = len(session.data)
        qmp.tap("f4")
        terminal(start)
        capture(qmp, run, records, "files-terminal-draft", position, palette=u56.DARK, terminal=("echo Explorer-",))
        start = len(session.data)
        u55.type_text(qmp, session, "Retained")
        qmp.tap("ret")
        at = session.expect(b"[SHELL] cmd=echo", start, 30)
        at = session.expect(b"Explorer-Retained", at, 30)
        session.expect(b"veridian> ", at, 30)
        records.append({"command": "echo Explorer-Retained", "completed": True,
                        "input": "native keyboard draft retained across browser/root/theme/terminal changes"})
        checked("run genfile tmp:desktop-note.txt 13 Desktop-Data", u55.u54.u53.u50.raw_literal("genfile: created bytes=13"), 0)
        start = click(356, 550)
        visible("tmp:", 1, start)
        capture(qmp, run, records, "files-ram-created", position,
                [(224, 180, "desktop-note.txt", u56.DARK["paper"]), (728, 180, "13", u56.DARK["paper"], (177, 173, 195))], u56.DARK)
        # Serial input returns to the terminal. The browser rereads actual tmpfs.
        checked("run genfile tmp:another.txt 1 X", u55.u54.u53.u50.raw_literal("genfile: created bytes=1"), 0)
        start = click(356, 550)
        visible("tmp:", 2, start)
        capture(qmp, run, records, "files-ram-updated", position,
                [(224, 180, "another.txt", u56.DARK["paper"]), (224, 210, "desktop-note.txt", u56.DARK["paper"])], u56.DARK)
        start = len(session.data)
        qmp.tap("r")
        visible("tmp:", 2, start)
        if b"[SHELL] cmd=" in session.data[start:]:
            raise AssertionError("browser refresh key leaked to the shell")
        checked("run rm tmp:another.txt", "removed", 0)
        checked("run rm tmp:desktop-note.txt", "removed", 0)
        start = click(356, 550)
        visible("tmp:", 0, start)
        start = click(100, 160)
        visible("blk:", 6, start)
        start = click(700, 120)
        visible("blk:", 6, start)
        capture(qmp, run, records, "files-disk-dark", position,
                [(192, 114, "blk:", u56.DARK["paper"]), (224, 240, "hello.txt", u56.DARK["paper"])], u56.DARK)
        start = click(475, 14)
        session.expect(b"[CONSOLE] desktop theme=Claro", start, 90)
        capture(qmp, run, records, "files-disk-light", position,
                [(192, 114, "blk:", u56.LIGHT["paper"]), (224, 240, "hello.txt", u56.LIGHT["paper"])])
        # Retain actual pointer/dock/process/text coverage from U56.
        start = click(532, 550)
        at = session.expect(b"[SHELL] cmd=help", start, 30)
        session.expect(b"veridian> ", at, 60)
        move(552, 550)
        start = len(session.data)
        button(True)
        at = session.expect(b"[SHELL] cmd=help", start, 30)
        session.expect(b"veridian> ", at, 60)
        move(540, 550)
        button(False)
        if bytes(session.data[start:]).count(b"[CONSOLE] mouse action=1") != 1:
            raise AssertionError("held button repeated its action")
        records.append({"held_button_no_repeat": True, "input": "native PS/2 held motion"})
        start = click(444, 550)
        at = session.expect(b"[SHELL] cmd=ps", start, 30)
        at = session.expect(b"processes (pm door LIST)", at, 60)
        session.expect(b"veridian> ", at, 60)
        start = click(268, 550)
        terminal(start)
        # Clear explicitly, then write beneath and expose the live pointer patch.
        qmp.key("ctrl", True)
        qmp.tap("l")
        qmp.key("ctrl", False)
        session.expect(b"\x1b[2J\x1b[H", start, 30)
        move(112, 100)
        checked("echo Pointer-Live", "Pointer-Live")
        capture(qmp, run, records, "files-pointer-live", position)
        move(780, 420)
        capture(qmp, run, records, "files-terminal-final", position, terminal=("Pointer-Live", "echo Pointer-Live"))
    finally:
        qmp.close()


if __name__ == "__main__":
    u55.u54.u53.base.diagnose = u55.u54.u53.u50.diagnose
    u55.u54.u53.base.main(build_image=build, drive=exercise, lane="U57", description=__doc__,
                        validate_image=validate, session_type=u55.u54.u53.u50.Session)
