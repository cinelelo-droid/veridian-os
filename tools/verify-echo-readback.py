#!/usr/bin/env python3
"""Verify the claimed-COM1 echo session from the captured serial bytes."""

import argparse
import re
from pathlib import Path


def verify(serial: bytes, stage: str, from_offset: int) -> tuple[bool, str]:
    if from_offset < 0 or from_offset > len(serial):
        return False, "injection offset outside captured serial"
    lines = serial.replace(b"\r\n", b"\n").split(b"\n")

    def next_line(pattern: bytes, start: int) -> tuple[int, re.Match[bytes] | None]:
        for index in range(start, len(lines)):
            match = re.fullmatch(pattern, lines[index])
            if match:
                return index, match
        return len(lines), None

    claim, _ = next_line(rb"\[uart\] claimed by [0-9]+", 0)
    if claim == len(lines):
        return False, "COM1 claim absent"
    next_claim, _ = next_line(rb"\[uart\] claimed by [0-9]+", claim + 1)
    if next_claim != len(lines):
        return False, "multiple COM1 claims in captured serial"
    # from_offset may straddle mid-line (wc -c runs while the shell is
    # mid-prompt): the straddled in-progress line binds, because the
    # injected command's echo completes it. A stale `export` echo that
    # merely contains the offset would bind identically — unreachable
    # in deployment (single injection, append order, single claim).
    first_line = serial[:from_offset].count(b"\n")
    export, _ = next_line(rb"veridian> export ECHO_V=lit", max(claim + 1, first_line))
    if export == len(lines):
        return False, "current export command not echoed by shell"
    later_export, _ = next_line(rb"veridian> export ECHO_V=lit", export + 1)
    if later_export != len(lines):
        return False, "export command echo is not unique to the current injection"
    prompt, _ = next_line(rb"veridian> (?:run echo a b)?", export + 1)
    if prompt == len(lines):
        return False, "export has not returned to prompt"
    if any(line.startswith((b"export:", b"usage: export")) for line in lines[export + 1:prompt]):
        return False, "export refused by shell"
    if stage == "export":
        return True, "export returned to prompt"

    args_cmd, _ = next_line(rb"veridian> run echo a b", export + 1)
    if args_cmd == len(lines):
        return False, "argument run command not echoed by shell"
    ack, first = next_line(rb"spawned echo pid=([0-9]+) state=live", args_cmd + 1)
    next_prompt, _ = next_line(rb"veridian> .*", args_cmd + 1)
    if first is None or ack >= next_prompt:
        return False, "argument run spawn ACK absent"
    first_pid = first.group(1)
    first_wait, _ = next_line(rb"wait pid=" + first_pid + rb" exited code=3", ack + 1)
    if first_wait >= next_prompt:
        return False, "argument run PID-bound code=3 absent"
    if stage == "args":
        return True, f"argument run pid={first_pid.decode()} code=3"
    bare_cmd, _ = next_line(rb"veridian> run echo", first_wait + 1)
    if bare_cmd == len(lines):
        return False, "bare run command not echoed by shell"
    bare_ack, second = next_line(rb"spawned echo pid=([0-9]+) state=live", bare_cmd + 1)
    next_prompt, _ = next_line(rb"veridian> .*", bare_cmd + 1)
    if second is None or bare_ack >= next_prompt:
        return False, "bare run spawn ACK absent"
    second_pid = second.group(1)
    if first_pid == second_pid:
        return False, "bare run reused argument PID"
    bare_wait, _ = next_line(rb"wait pid=" + second_pid + rb" exited code=1", bare_ack + 1)
    if bare_wait >= next_prompt:
        return False, "bare run PID-bound code=1 absent"
    return True, f"argument pid={first_pid.decode()} code=3; bare pid={second_pid.decode()} code=1"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--stage", choices=("export", "args", "bare"), default="bare")
    parser.add_argument("--from-offset", type=int, required=True)
    parser.add_argument("--quiet", action="store_true")
    args = parser.parse_args()
    ok, reason = verify(args.log.read_bytes(), args.stage, args.from_offset)
    if not args.quiet:
        print(("PASS" if ok else "FAIL") + ": " + reason)
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
