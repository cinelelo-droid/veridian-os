#!/usr/bin/env python3
"""Observe the native graphical console and real PS/2 input on QEMU TCG."""
import hashlib
import importlib
import json
from pathlib import Path
import re
import socket
import time
from PIL import Image

u52 = importlib.import_module("run-u52-tcg")
u51 = u52.u51
u50 = u52.u50
base = u52.base
ROOT = Path(__file__).resolve().parents[1]
SOURCES = list(dict.fromkeys(u52.SOURCES + [
    "shared/src/boot_info.rs", "kernel/src/loader/display_info.rs", "kernel/src/loader/mod.rs",
    "init/src/console_graphics.rs", "init/src/main.rs", "init/src/loader.rs",
    "console/src/main.rs", "console/src/graphics.rs", "console/src/desktop.rs",
    "console/src/keyboard.rs", "kernel/src/font8x16.raw", "tools/run-u53-tcg.py",
]))


def build(args, run):
    u52.build(args, run)
    path = run / "image.json"
    data = json.loads(path.read_text())
    data["lane"] = "U53"
    data["source_sha256"].update({name: hashlib.sha256((ROOT / name).read_bytes()).hexdigest() for name in SOURCES})
    validate(data, run)
    path.write_text(json.dumps(data, indent=2) + "\n")


def validate(data, run):
    if data.get("lane") != "U53" or not set(SOURCES).issubset(data.get("source_sha256", {})):
        raise ValueError("U53 requires all display/keyboard/loader source receipts")
    u52.validate(dict(data, lane="U52"), run)


class Qmp:
    def __init__(self, path):
        self.socket = socket.socket(socket.AF_UNIX)
        self.socket.settimeout(5)
        self.socket.connect(str(path))
        self.reader = self.socket.makefile("rb")
        self.greeting = json.loads(self.reader.readline())
        self.sequence = 0
        self.request("qmp_capabilities")

    def request(self, execute, arguments=None):
        self.sequence += 1
        packet = {"execute": execute, "id": self.sequence}
        if arguments is not None:
            packet["arguments"] = arguments
        self.socket.sendall(json.dumps(packet).encode() + b"\n")
        while True:
            response = json.loads(self.reader.readline())
            if response.get("id") == self.sequence:
                if "error" in response:
                    raise RuntimeError(response["error"])
                return response

    def key(self, qcode, down):
        self.request("input-send-event", {"events": [
            {"type": "key", "data": {"down": down, "key": {"type": "qcode", "data": qcode}}}
        ]})

    def tap(self, qcode):
        self.key(qcode, True)
        self.key(qcode, False)

    def close(self):
        self.reader.close()
        self.socket.close()


PLAIN = {" ": "spc", "\n": "ret", "-": "minus", "=": "equal", ".": "dot",
         "/": "slash", ";": "semicolon", "'": "apostrophe", "[": "bracket_left",
         "]": "bracket_right", "\\": "backslash", "`": "grave_accent"}
SHIFT = {":": "semicolon", "_": "minus", "+": "equal", "?": "slash"}


def exercise(session, records, capture_override=None):
    session.expect(b"[CONSOLE] graphics ready backend=bochs width=800 height=600", 0, 180)
    session.expect(b"[CONSOLE] keyboard ready backend=ps2 set=1 irq=1", 0, 180)
    session.expect(b"[VFS] serving", 0, 180)
    session.expect(b"veridian> ", 0, 120)
    monitor = Path(session.log.name).parent / "monitor.sock"
    # The base session does not own QMP; create a separate observer connection.
    qmp = Qmp(monitor)
    run = monitor.parent

    def capture(name, expected=()):
        if capture_override is not None:
            return capture_override(qmp, run, records, name, expected)
        path = run / (name + ".png")
        qmp.request("screendump", {"filename": str(path), "format": "png"})
        # Read the real PNG without changing it. Match native glyph pixels,
        # rather than crediting UART output as proof of visible terminal text.
        frame = Image.open(path).convert("RGB")
        if frame.size != (800, 600):
            raise AssertionError("native framebuffer has unexpected geometry")
        font = (ROOT / "kernel/src/font8x16.raw").read_bytes()
        glyphs = {tuple((font[(b - 32) * 16 + y] >> (7 - x)) & 1
                        for y in range(14) for x in range(8)): chr(b) for b in range(32, 127)}

        def line(x, y, count, ink=(220, 236, 232)):
            return "".join(glyphs.get(tuple(int(frame.getpixel((x + c * 8 + gx, y + gy)) == ink)
                                           for gy in range(14) for gx in range(8)), "?")
                           for c in range(count)).rstrip()

        if line(68, 24, 10) != "VeridianOS":
            raise AssertionError("native desktop branding is absent")
        visible = "\n".join(line(32, 132 + row * 16, 92) for row in range(25))
        if any(token not in visible for token in expected):
            raise AssertionError(f"{name}: required output is absent from actual native pixels")
        if any(token in visible for token in ("U3WIRE", "U3H", "U3P", "U3C")):
            raise AssertionError("boot wire witnesses leaked into the user terminal")
        records.append({"screenshot": path.name, "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
                        "bytes": path.stat().st_size, "source": "actual QEMU VGA framebuffer",
                        "visible_terminal": visible, "required_visible_text": expected})

    def type_text(text):
        last_echo = None
        for char in text:
            offset = len(u50.observer.echo_view(session.data)[0])
            shifted = char in SHIFT or char.isupper()
            qcode = SHIFT.get(char) if char in SHIFT else PLAIN.get(char, char.lower())
            if shifted:
                qmp.key("shift", True)
            qmp.tap(qcode)
            if shifted:
                qmp.key("shift", False)
            at, positions = session.expect_echo(char.encode(), offset, 30)
            last_echo = positions[at]
        return last_echo

    def keyboard_command(text, expected, code=None, edit=False):
        if edit:
            type_text("echo EditX")
            start = len(session.data)
            qmp.tap("backspace")
            session.expect(b"\x08 \x08", start, 30)
            last_echo = type_text("ed")
        else:
            last_echo = type_text(text)
        qmp.tap("ret")
        if last_echo is None:
            raise ValueError("empty keyboard command")
        at = session.expect(b"veridian> ", last_echo + 1, 120)
        response = bytes(session.data[last_echo + 1:at]).decode("ascii", errors="replace").replace("\r", "")
        record = {"command": text, "input": "native PS/2 via QMP key events", "expected": expected,
                  "exit_code": code, "response": response, "completed": True}
        records.append(record)
        if re.search(expected, response) is None:
            raise AssertionError(f"{text}: required keyboard-driven outcome absent")
        if code is not None and re.search(rf"wait pid=\d+ exited code={code}\b", response) is None:
            raise AssertionError(f"{text}: native exit status absent")
        return response

    def shortcut(number, command, expected, code=None):
        start = len(session.data)
        qmp.tap("f" + str(number))
        cmd = session.expect(("[SHELL] cmd=" + command).encode(), start, 60)
        end = session.expect(b"veridian> ", cmd, 120)
        response = bytes(session.data[cmd:end]).decode("ascii", errors="replace").replace("\r", "")
        records.append({"shortcut": number, "command": command, "response": response,
                        "expected": expected, "input": "native PS/2 function key"})
        if re.search(expected, response) is None:
            raise AssertionError(f"F{number}: native service outcome absent")
        if code is not None and re.search(rf"wait pid=\d+ exited code={code}\b", response) is None:
            raise AssertionError(f"F{number}: native exit status absent")
        if number == 3 and "spawn bands used=" in response:
            raise AssertionError("F3 exposed the technical capacity report")
        return response

    try:
        capture("desktop-start", ("VeridianOS terminal", "veridian>"))
        keyboard_command("echo Graphical-Keyboard", "Graphical-Keyboard")
        keyboard_command("echo Edited", "Edited", edit=True)
        # F1 clears a partly typed command through the shell's own Ctrl-U.
        if (ROOT / "console/src/workspace.rs").exists():
            help_response = keyboard_command("help", r"commands:")
        else:
            type_text("echo SHOULD-NOT-RUN")
            help_response = shortcut(1, "help", r"commands:")
        if "[SHELL] cmd=echo" in help_response:
            raise AssertionError("shortcut executed the abandoned partial command")
        capture("desktop-help")
        start = len(session.data)
        qmp.key("ctrl", True)
        qmp.tap("l")
        qmp.key("ctrl", False)
        clear = session.expect(b"\x1b[2J\x1b[H", start, 30)
        session.expect(b"veridian> ", clear, 30)
        records.append({"control": "Ctrl+L", "input": "native PS/2 control key",
                        "terminal_clear_and_prompt_redraw": True})
        keyboard_command("run ls -l blk:", "hello.txt", 0)
        capture("desktop-files", ("hello.txt", "exited code=0"))
        # Colon is a real Shift+semicolon key event, not injected guest text.
        keyboard_command("run stat blk:hello.txt", r"file bytes=49 exec=no name=blk:hello.txt", 0)
        keyboard_command("run cat blk:hello.txt", r"VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk", 0)
        keyboard_command("run bye 7", r"wait pid=\d+ exited code=7\b", 7)
        if (ROOT / "console/src/workspace.rs").exists():
            keyboard_command("ps --brief", r"processes \(pm door LIST\)")
        else:
            shortcut(3, "ps", r"processes \(pm door LIST\)")
        capture("desktop-processes", ("processes (pm door LIST):", "live shell", "code=7"))
        # Serial remains the same operator surface beside the native keyboard.
        u51.checked_command(session, records, "echo u53-serial-retained", "u53-serial-retained")
        capture("desktop-final", ("u53-serial-retained", "veridian>"))
    finally:
        qmp.close()


if __name__ == "__main__":
    base.diagnose = u50.diagnose
    if (ROOT / "console/src/notes.rs").exists():
        current = importlib.import_module("run-u60-tcg")
        base.main(build_image=current.build, drive=current.exercise, lane="U60",
                  description=current.__doc__, validate_image=current.validate, session_type=u50.Session)
    elif (ROOT / "console/src/workspace.rs").exists():
        current = importlib.import_module("run-u59-tcg")
        base.main(build_image=current.build, drive=current.exercise, lane="U59",
                  description=current.__doc__, validate_image=current.validate, session_type=u50.Session)
    elif (ROOT / "console/src/file_preview.rs").exists():
        current = importlib.import_module("run-u58-tcg")
        base.main(build_image=current.build, drive=current.exercise, lane="U58",
                  description=current.__doc__, validate_image=current.validate, session_type=u50.Session)
    elif (ROOT / "console/src/files.rs").exists():
        current = importlib.import_module("run-u57-tcg")
        base.main(build_image=current.build, drive=current.exercise, lane="U57",
                  description=current.__doc__, validate_image=current.validate, session_type=u50.Session)
    elif (ROOT / "console/src/mouse.rs").exists():
        current = importlib.import_module("run-u56-tcg")
        base.main(build_image=current.build, drive=current.exercise, lane="U56",
                  description=current.__doc__, validate_image=current.validate,
                  session_type=u50.Session)
    elif (ROOT / "console/src/theme.rs").exists():
        current = importlib.import_module("run-u55-tcg")
        base.main(build_image=current.build, drive=current.exercise, lane="U55",
                  description=current.__doc__, validate_image=current.validate,
                  session_type=u50.Session)
    elif (ROOT / "console/assets/terminal-mono.bin").exists():
        # Preserve the documented command when the current tree uses the
        # refined typefaces/layout; the historical capture stays above.
        current = importlib.import_module("run-u54-tcg")
        base.main(build_image=current.build, drive=current.exercise, lane="U54",
                  description=current.__doc__, validate_image=current.validate,
                  session_type=u50.Session)
    else:
        base.main(build_image=build, drive=exercise, lane="U53", description=__doc__,
                  validate_image=validate, session_type=u50.Session)
