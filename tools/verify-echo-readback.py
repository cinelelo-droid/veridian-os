#!/usr/bin/env python3
"""Verify the claimed-COM1 echo session from the captured serial bytes."""

import argparse
import re
from pathlib import Path


def verify(serial: bytes, stage: str, from_offset: int = 0) -> tuple[bool, str]:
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
    # Every spawned pid must be fresh against ALL earlier legs — an
    # ACK replaying a stale-transcript pid from any prior leg is a
    # splice, not merely a pid differing from its neighbour's.
    seen = {first_pid}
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
    if second_pid in seen:
        return False, "bare run reused an earlier PID"
    seen.add(second_pid)
    bare_wait, _ = next_line(rb"wait pid=" + second_pid + rb" exited code=1", bare_ack + 1)
    if bare_wait >= next_prompt:
        return False, "bare run PID-bound code=1 absent"
    if stage == "bare":
        return True, f"argument pid={first_pid.decode()} code=3; bare pid={second_pid.decode()} code=1"
    # echo-envp-argc0: the envp legs bind CONTENT, not just delivery —
    # `run echo --envp ECHO_V=lit` exits 30 only if the exported entry
    # reached the child's envp verbatim, and `--envp ECHO_V=zzz` must
    # exit 31 so the match is content-sensitive, not any-envp-present.
    envp_cmd, _ = next_line(rb"veridian> run echo --envp ECHO_V=lit", bare_wait + 1)
    if envp_cmd == len(lines):
        return False, "envp positive command not echoed by shell"
    envp_ack, third = next_line(rb"spawned echo pid=([0-9]+) state=live", envp_cmd + 1)
    next_prompt, _ = next_line(rb"veridian> .*", envp_cmd + 1)
    if third is None or envp_ack >= next_prompt:
        return False, "envp positive spawn ACK absent"
    third_pid = third.group(1)
    if third_pid in seen:
        return False, "envp positive reused an earlier PID"
    seen.add(third_pid)
    envp_wait, _ = next_line(rb"wait pid=" + third_pid + rb" exited code=30", envp_ack + 1)
    if envp_wait >= next_prompt:
        return False, "envp positive PID-bound code=30 absent"
    if stage == "envp-pos":
        return True, f"envp positive pid={third_pid.decode()} code=30"
    neg_cmd, _ = next_line(rb"veridian> run echo --envp ECHO_V=zzz", envp_wait + 1)
    if neg_cmd == len(lines):
        return False, "envp negative command not echoed by shell"
    neg_ack, fourth = next_line(rb"spawned echo pid=([0-9]+) state=live", neg_cmd + 1)
    next_prompt, _ = next_line(rb"veridian> .*", neg_cmd + 1)
    if fourth is None or neg_ack >= next_prompt:
        return False, "envp negative spawn ACK absent"
    fourth_pid = fourth.group(1)
    if fourth_pid in seen:
        return False, "envp negative reused an earlier PID"
    seen.add(fourth_pid)
    neg_wait, _ = next_line(rb"wait pid=" + fourth_pid + rb" exited code=31", neg_ack + 1)
    if neg_wait >= next_prompt:
        return False, "envp negative PID-bound code=31 absent"
    if stage == "envp-neg":
        return True, f"envp negative pid={fourth_pid.decode()} code=31"
    bare0_cmd, _ = next_line(rb"veridian> run --bare echo", neg_wait + 1)
    if bare0_cmd == len(lines):
        return False, "bare RUN command not echoed by shell"
    bare0_ack, fifth = next_line(rb"spawned echo pid=([0-9]+) state=live", bare0_cmd + 1)
    next_prompt, _ = next_line(rb"veridian> .*", bare0_cmd + 1)
    if fifth is None or bare0_ack >= next_prompt:
        return False, "bare RUN spawn ACK absent"
    fifth_pid = fifth.group(1)
    if fifth_pid in seen:
        return False, "bare RUN reused an earlier PID"
    seen.add(fifth_pid)
    bare0_wait, _ = next_line(rb"wait pid=" + fifth_pid + rb" exited code=9", bare0_ack + 1)
    if bare0_wait >= next_prompt:
        return False, "bare RUN PID-bound code=9 absent"
    if stage == "bare0":
        return True, (
            f"argument pid={first_pid.decode()} code=3; bare pid={second_pid.decode()} code=1; "
            f"envp pid={third_pid.decode()} code=30 pid={fourth_pid.decode()} code=31; "
            f"bare-RUN pid={fifth_pid.decode()} code=9"
        )
    # echo-bounds legs: the contract bounds are refusal-shaped on the
    # wire. argv-overflow must produce the typed refuse line and NO
    # spawn ACK (a silent clip would spawn a truncated argv readback);
    # the missing-expectation arm is a real child exit (code=32); the
    # envp-overflow refuse is staged after a for-loop floods exports;
    # recovery after unset re-runs the bare command to code=1.
    av_cmd, _ = next_line(rb"veridian> run echo a b c d e f g h", bare0_wait + 1)
    if av_cmd == len(lines):
        return False, "argv bound command not echoed by shell"
    next_prompt, _ = next_line(rb"veridian> .*", av_cmd + 1)
    av_refuse, _ = next_line(
        rb"run: argv exceeds the contract bounds \(8 entries, 32 bytes each\)",
        av_cmd + 1,
    )
    if av_refuse >= next_prompt:
        return False, "argv bound typed refusal absent"
    av_ack, _ = next_line(rb"spawned echo pid=[0-9]+ state=live", av_cmd + 1)
    if av_ack < next_prompt:
        return False, "argv bound spawned a child (clip smuggled)"
    if stage == "argv-bound":
        return True, "argv bound refused pre-door"
    miss_cmd, _ = next_line(rb"veridian> run echo --envp", av_refuse + 1)
    if miss_cmd == len(lines):
        return False, "envp missing-arg command not echoed by shell"
    miss_ack, sixth = next_line(rb"spawned echo pid=([0-9]+) state=live", miss_cmd + 1)
    next_prompt, _ = next_line(rb"veridian> .*", miss_cmd + 1)
    if sixth is None or miss_ack >= next_prompt:
        return False, "envp missing-arg spawn ACK absent"
    sixth_pid = sixth.group(1)
    if sixth_pid in seen:
        return False, "envp missing-arg reused an earlier PID"
    seen.add(sixth_pid)
    miss_wait, _ = next_line(rb"wait pid=" + sixth_pid + rb" exited code=32", miss_ack + 1)
    if miss_wait >= next_prompt:
        return False, "envp missing-arg PID-bound code=32 absent"
    if stage == "envp-missing":
        return True, f"envp missing-arg pid={sixth_pid.decode()} code=32"
    over_for, _ = next_line(
        rb"veridian> for v in 1 2 3 4 5 6 7 8; do export EN_V\$v=x; done", miss_wait + 1
    )
    if over_for == len(lines):
        return False, "envp overflow export loop not echoed by shell"
    # envp-over/recover legs inject two commands back-to-back; the
    # second pre-buffers on the FIFO, so its echo lands bare and the
    # belated prompt glues onto the command's first output line.
    over_cmd, _ = next_line(rb"(?:veridian> )?run echo", over_for + 1)
    if over_cmd == len(lines):
        return False, "envp overflow run command not echoed by shell"
    over_refuse, _ = next_line(
        rb"(?:veridian> )?run: envp exceeds the contract bounds \(8 entries, 32 bytes each\)",
        over_cmd + 1,
    )
    if over_refuse == len(lines):
        return False, "envp overflow typed refusal absent"
    # The refusal must land inside the command's own window: the belated
    # prompt glues onto the refusal line itself, so the glued refusal is
    # also the first prompt-prefixed line after the command echo.
    next_prompt, _ = next_line(rb"veridian> .*", over_cmd + 1)
    if over_refuse > next_prompt:
        return False, "envp overflow typed refusal outside the command window"
    # The child-free probe bounds by the next injected echo (the unset
    # loop), not by the belated prompt: the prompt marks only the
    # command's FIRST output line, so a clipped child can spawn on any
    # later line of the same output region — bare, or carrying the
    # glued prompt itself. At staged envp-over evaluation the unset
    # leg has not been injected yet, so the region runs to capture end.
    rec_for, _ = next_line(
        rb"veridian> for v in 1 2 3 4 5 6 7 8; do unset EN_V\$v; done", over_refuse + 1
    )
    over_ack, _ = next_line(
        rb"(?:veridian> )?spawned echo pid=[0-9]+ state=live", over_cmd + 1
    )
    if over_ack < rec_for:
        return False, "envp overflow spawned a child (clip smuggled)"
    if stage == "envp-over":
        return True, "envp overflow refused pre-door"
    if rec_for == len(lines):
        return False, "envp recovery unset loop not echoed by shell"
    rec_cmd, _ = next_line(rb"(?:veridian> )?run echo", rec_for + 1)
    if rec_cmd == len(lines):
        return False, "envp recovery run command not echoed by shell"
    # The belated prompt may glue onto the ACK/wait lines, so this
    # leg binds by position, not by prompt-window.
    rec_ack, seventh = next_line(
        rb"(?:veridian> )?spawned echo pid=([0-9]+) state=live", rec_cmd + 1
    )
    if seventh is None:
        return False, "envp recovery spawn ACK absent"
    seventh_pid = seventh.group(1)
    if seventh_pid in seen:
        return False, "envp recovery reused an earlier PID"
    rec_wait, _ = next_line(
        rb"(?:veridian> )?wait pid=" + seventh_pid + rb" exited code=1", rec_ack + 1
    )
    if rec_wait == len(lines):
        return False, "envp recovery PID-bound code=1 absent"
    return True, (
        f"argv bound refused; missing-arg pid={sixth_pid.decode()} code=32; "
        f"envp overflow refused; recovery pid={seventh_pid.decode()} code=1"
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument(
        "--stage",
        choices=(
            "export", "args", "bare", "envp-pos", "envp-neg", "bare0",
            "argv-bound", "envp-missing", "envp-over", "envp-recover",
        ),
        default="envp-recover",
    )
    parser.add_argument("--from-offset", type=int, default=0)
    parser.add_argument("--quiet", action="store_true")
    args = parser.parse_args()
    ok, reason = verify(args.log.read_bytes(), args.stage, args.from_offset)
    if not args.quiet:
        print(("PASS" if ok else "FAIL") + ": " + reason)
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
