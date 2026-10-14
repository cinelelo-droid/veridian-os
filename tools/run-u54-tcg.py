#!/usr/bin/env python3
"""Verify the redesigned native desktop, its keyboard dock and real glyph pixels."""
import hashlib
import importlib
import json
from pathlib import Path
import re
import struct
from PIL import Image

u53 = importlib.import_module("run-u53-tcg")
ROOT = Path(__file__).resolve().parents[1]
SOURCES = list(dict.fromkeys(u53.SOURCES + [
    "console/src/canvas.rs", "console/src/fonts.rs", "console/assets/ui-sans.bin",
    "console/assets/terminal-mono.bin", "console/assets/fonts.json",
    "console/assets/FONT-LICENSE.txt", "tools/build-u54-fonts.py", "tools/run-u54-tcg.py",
]))


def build(args, run):
    u53.build(args, run)
    path = run / "image.json"
    data = json.loads(path.read_text())
    data["lane"] = "U54"
    data["source_sha256"].update({name: hashlib.sha256((ROOT / name).read_bytes()).hexdigest() for name in SOURCES})
    validate(data, run)
    path.write_text(json.dumps(data, indent=2) + "\n")


def validate(data, run):
    if data.get("lane") != "U54" or not set(SOURCES).issubset(data.get("source_sha256", {})):
        raise ValueError("U54 requires its own font/canvas/observer receipts")
    u53.validate(dict(data, lane="U53"), run)


def blend(foreground, background, alpha):
    return tuple((f * alpha + b * (255 - alpha) + 127) // 255 for f, b in zip(foreground, background))


def glyphs(name, ink, background):
    data = (ROOT / "console/assets" / (name + ".bin")).read_bytes()
    result = {}
    for byte in range(32, 127):
        advance, width, height, x, y, reserved, offset = struct.unpack_from("<6BH", data, 8 + (byte - 32) * 8)
        result[byte] = (advance, width, height, x, y, data[offset:offset + width * height])
    return result


def capture(qmp, run, records, name, expected=(), palette=None):
    path = run / (name + ".png")
    qmp.request("screendump", {"filename": str(path), "format": "png"})
    frame = Image.open(path).convert("RGB")
    if frame.size != (800, 600):
        raise AssertionError("native desktop geometry changed")
    # Immutable native coverage masks, no OCR guesses or UART substitution.
    colours = palette or {"ink": (48, 52, 67), "paper": (253, 253, 255),
                          "cursor": (99, 102, 236), "menu": (246, 244, 250)}
    ink, paper, cursor = colours["ink"], colours["paper"], colours["cursor"]
    mono = glyphs("terminal-mono", ink, paper)
    patterns = {}
    for byte, (_, width, height, x, y, coverage) in mono.items():
        pattern = [paper] * 128
        for gy in range(height):
            for gx in range(width):
                pattern[(y + gy) * 8 + x + gx] = blend(ink, paper, coverage[gy * width + gx])
        patterns[byte] = pattern
    lines = []
    for row in range(25):
        chars = []
        for col in range(92):
            actual = [frame.getpixel((32 + col * 8 + x, 100 + row * 16 + y))
                      for y in range(16) for x in range(8)]
            matches = [byte for byte, pattern in patterns.items()
                       if all(a == cursor or a == b for a, b in zip(actual, pattern))]
            chars.append(chr(matches[0]) if matches else "?")
        lines.append("".join(chars).rstrip())
    visible = "\n".join(lines)
    if any(token not in visible for token in expected):
        raise AssertionError(f"{name}: required output absent from native coverage pixels")
    if any(token in visible for token in ("U3WIRE", "U3H", "U3P", "U3C")):
        raise AssertionError("startup wire markers reached the user desktop")
    # Test actual AA typeface pixels in the menu, not just the terminal.
    sans = glyphs("ui-sans", ink, paper)
    x = 39
    for byte in b"VeridianOS":
        advance, width, height, gx0, gy0, coverage = sans[byte]
        for gy in range(height):
            for gx in range(width):
                rgb = blend(ink, colours["menu"], coverage[gy * width + gx])
                if frame.getpixel((x + gx0 + gx, 4 + gy0 + gy)) != rgb:
                    raise AssertionError("native proportional menu typeface is absent")
        x += advance
    records.append({"screenshot": path.name, "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
                    "bytes": path.stat().st_size, "source": "actual QEMU VGA framebuffer",
                    "visible_terminal": visible, "required_visible_text": expected,
                    "anti_aliased_menu_glyphs_verified": True})


def exercise(session, records):
    session.expect(b"[CONSOLE] desktop composed strips=25", 0, 120)
    u53.exercise(session, records, capture_override=capture)
    qmp = u53.Qmp(Path(session.log.name).parent / "monitor.sock")
    try:
        # F4 preserves the terminal. Explicit Ctrl+L requests a clear.
        start = len(session.data)
        qmp.tap("f4")
        session.expect(b"[FILES] terminal", start, 30)
        qmp.key("ctrl", True)
        qmp.tap("l")
        qmp.key("ctrl", False)
        cleared = session.expect(b"\x1b[2J\x1b[H", start, 30)
        end = session.expect(b"veridian> ", cleared, 30)
        response = bytes(session.data[start:end]).decode("ascii", errors="replace")
        if "[SHELL] cmd=run" in response or "console epoch released" in response:
            raise AssertionError("F4 changed process/input ownership")
        records.append({"shortcut": 4, "input": "native PS/2 function key", "terminal_return": True,
                        "cleared_and_prompt_redrawn": True, "response": response})
        u53.u51.checked_command(session, records, "echo Welcome to VeridianOS", "Welcome to VeridianOS")
        capture(qmp, Path(session.log.name).parent, records, "desktop-refined",
                ("Welcome to VeridianOS", "veridian>"))
    finally:
        qmp.close()


if __name__ == "__main__":
    u53.base.diagnose = u53.u50.diagnose
    u53.base.main(build_image=build, drive=exercise, lane="U54", description=__doc__,
                  validate_image=validate, session_type=u53.u50.Session)
