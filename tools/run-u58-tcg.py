#!/usr/bin/env python3
"""Read real native text/binary/RAM files through the graphical desktop on QEMU TCG."""
import hashlib
import importlib
import json
from pathlib import Path
from PIL import Image

u57 = importlib.import_module("run-u57-tcg")
u55 = u57.u55
base = u55.u54.u53.base
ROOT = Path(__file__).resolve().parents[1]
SOURCES = list(dict.fromkeys(u57.SOURCES + ["console/src/file_preview.rs", "tools/run-u58-tcg.py"]))


def build(args, run):
    u57.build(args, run)
    path = run / "image.json"
    data = json.loads(path.read_text())
    data["lane"] = "U58"
    data["source_sha256"].update({name: hashlib.sha256((ROOT / name).read_bytes()).hexdigest() for name in SOURCES})
    validate(data, run)
    path.write_text(json.dumps(data, indent=2) + "\n")


def validate(data, run):
    if data.get("lane") != "U58" or not set(SOURCES).issubset(data.get("source_sha256", {})):
        raise ValueError("U58 needs its actual reader and observer receipts")
    u57.validate(dict(data, lane="U57"), run)


def capture(qmp, run, records, name, position, filename, lines=(), palette=u57.u56.LIGHT, labels=()):
    u57.capture(qmp, run, records, name, position,
                [(244, 114, filename, palette["paper"]), *labels], palette)
    frame = Image.open(run / (name + ".png")).convert("RGB")
    receipt = []
    for row, text in lines:
        u57.verify_text(frame, "terminal-mono", 200, 175 + row * 16, text, palette["ink"], palette["paper"])
        receipt.append({"row": row, "text": text})
    records[-1]["actual_content_glyphs_verified"] = receipt


def hex_line(data, offset):
    line = [" "] * 57
    line[:4] = f"{offset:04X}"
    for index, byte in enumerate(data[offset:offset + 12]):
        line[6 + index * 3:8 + index * 3] = f"{byte:02X}"
        line[45 + index] = chr(byte) if 32 <= byte <= 126 else "."
    return "".join(line)


def exercise_reader(session, records):
    session.expect(b"[CONSOLE] desktop composed strips=25", 0, 180)
    qmp = u55.u54.u53.Qmp(Path(session.log.name).parent / "monitor.sock")
    run = Path(session.log.name).parent
    position = [12, 36]
    light, dark = u57.u56.LIGHT, u57.u56.DARK

    def tap(key):
        start = len(session.data)
        qmp.tap(key)
        return start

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

    def click(x, y):
        move(x, y)
        start = len(session.data)
        for down in [True, False]:
            qmp.request("input-send-event", {"events": [{"type": "btn", "data": {"down": down, "button": "left"}}]})
        return start

    def listing(root, count, start, selected=None):
        at = session.expect(f"[FILES] visible root={root} entries={count} status=ready".encode(), start, 120)
        if selected:
            session.expect(f"[FILES] selected name={selected}".encode(), at, 30)

    def preview(filename, total, length, mode, start, page=0):
        marker = f"[FILES] preview name={filename} bytes={total} captured={length} page={page} mode={mode} status=ready".encode()
        end = session.expect(marker, start, 120)
        records.append({"preview": filename, "bytes": total, "captured": length, "mode": mode, "page": page,
                        "real_read_visible": True, "response": bytes(session.data[start:end + len(marker)]).decode("ascii", errors="replace")})

    def terminal(start):
        at = session.expect(b"[FILES] terminal", start, 30)
        session.expect(b"[CONSOLE] desktop composed strips=25", at, 90)

    def checked(command, expected, code=0):
        return u55.u54.u53.u51.checked_command(session, records, command, expected, code)

    try:
        u55.type_text(qmp, session, "echo Reader-")
        start = tap("f2")
        listing("blk:", 6, start)
        start = click(230, 248)
        session.expect(b"[FILES] selected name=hello.txt", start, 90)
        start = tap("ret")
        preview("hello.txt", 49, 49, "text", start)
        payload = importlib.import_module("build_d1_disk").FILES[0][1].decode("ascii").rstrip("\n")
        capture(qmp, run, records, "reader-text-light", position, "hello.txt", [(0, payload)])
        start = tap("f5")
        session.expect(b"[CONSOLE] desktop theme=Escuro", start, 90)
        capture(qmp, run, records, "reader-text-dark", position, "hello.txt", [(0, payload)], dark)
        start = tap("r")
        preview("hello.txt", 49, 49, "text", start)
        start = tap("esc")
        listing("blk:", 6, start, "hello.txt")
        start = tap("up")
        session.expect(b"[FILES] selected name=binary.bin", start, 90)
        start = tap("ret")
        preview("binary.bin", 2051, 1024, "hex", start)
        binary = (run / "binary.bin").read_bytes()
        capture(qmp, run, records, "reader-binary-dark", position, "binary.bin", [(0, hex_line(binary, 0))], dark)
        start = tap("pgdn")
        preview("binary.bin", 2051, 1024, "hex", start, page=1)
        capture(qmp, run, records, "reader-binary-page", position, "binary.bin", [(0, hex_line(binary, 180))], dark)
        start = click(660, 440)
        preview("binary.bin", 2051, 1024, "hex", start)
        start = tap("esc")
        listing("blk:", 6, start, "binary.bin")
        start = click(100, 204)
        listing("tmp:", 0, start)
        start = tap("esc")
        terminal(start)
        start = len(session.data)
        u55.type_text(qmp, session, "Retained")
        qmp.tap("ret")
        at = session.expect(b"[SHELL] cmd=echo", start, 30)
        at = session.expect(b"Reader-Retained", at, 30)
        session.expect(b"veridian> ", at, 30)
        records.append({"command": "echo Reader-Retained", "completed": True,
                        "input": "native keyboard draft retained through text/binary/root/theme/back navigation"})
        literal = u55.u54.u53.u50.raw_literal
        checked("run genfile tmp:note.txt 25 VeridianOS-Reader", literal("genfile: created bytes=25"))
        checked("run genfile tmp:empty.txt 0 X", literal("genfile: created bytes=0"))
        start = tap("f2")
        if (ROOT / "console/src/workspace.rs").exists():
            listing("tmp:", 0, start)
            start = tap("r")
        listing("tmp:", 2, start)
        start = click(230, 218)
        session.expect(b"[FILES] selected name=note.txt", start, 90)
        start = click(704, 480)
        preview("note.txt", 25, 25, "text", start)
        note = (b"VeridianOS-Reader" * 2)[:25].decode("ascii")
        capture(qmp, run, records, "reader-ram-text", position, "note.txt", [(0, note)], dark)
        start = click(700, 120)
        listing("tmp:", 2, start, "note.txt")
        start = click(230, 188)
        session.expect(b"[FILES] selected name=empty.txt", start, 90)
        start = click(704, 480)
        preview("empty.txt", 0, 0, "text", start)
        capture(qmp, run, records, "reader-empty", position, "empty.txt", palette=dark,
                labels=[(224, 192, "Este ficheiro esta vazio.", dark["paper"], (177, 173, 195))])
        start = click(100, 160)
        listing("blk:", 6, start)
        for _ in range(3):
            start = tap("down")
            # Each key is a real extended Set1 navigation event.
            session.expect(b"[FILES] selected name=", start, 90)
        start = tap("ret")
        preview("hello.txt", 49, 49, "text", start)
        start = tap("f5")
        session.expect(b"[CONSOLE] desktop theme=Claro", start, 90)
        capture(qmp, run, records, "reader-final-light", position, "hello.txt", [(0, payload)])
        start = tap("f4")
        terminal(start)
        checked("run rm tmp:note.txt", "rm: removed")
        checked("run rm tmp:empty.txt", "rm: removed")
        checked("echo Reader-Finished", "Reader-Finished", None)
    finally:
        qmp.close()


def exercise(session, records):
    u55.exercise(session, records)
    exercise_reader(session, records)


if __name__ == "__main__":
    base.diagnose = u55.u54.u53.u50.diagnose
    base.main(build_image=build, drive=exercise, lane="U58", description=__doc__,
              validate_image=validate, session_type=u55.u54.u53.u50.Session)
