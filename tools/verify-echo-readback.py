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
    # corr/echo-envp-argc0-nits (n-EAA-3): distinctness is setwise — a
    # pid recycled from ANY earlier leg fails, not only the adjacent
    # one. `seen` grows one entry per bound leg.
    seen = {first_pid}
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
    # corr/echo-envp-argc0-nits (n-EAA-2): the envp flood arms 9
    # exported marks — over the RUNV budget — but `run --bare` ships no
    # envp at all, so it must still spawn and exit code=9. A flooded
    # table refusing the bare arm was the over-conservative defect.
    flood_cmd, _ = next_line(rb"veridian> for v in 1 2 3 4 5 6 7 8; do export EN_V\$v=x; done", bare0_wait + 1)
    if flood_cmd == len(lines):
        return False, "envp flood command not echoed by shell"
    # The second injected command echoes bare and the belated prompt
    # glues onto it — same double-injection reality as the bounds legs.
    flood2_cmd, _ = next_line(rb"(?:veridian> )?run --bare echo", flood_cmd + 1)
    if flood2_cmd == len(lines):
        return False, "flooded bare RUN command not echoed by shell"
    # The flood premise must be wire-attested: the export loop prints
    # nothing on success, so any refusal output between the `for` echo
    # and the run echo means the table never flooded — the whole point
    # of the stage is binding the flood to the bare spawn.
    if any(
        line.startswith((b"export:", b"usage:", b"run:"))
        for line in lines[flood_cmd + 1:flood2_cmd]
    ):
        return False, "envp flood output shows a refusal — table never flooded"
    flood_ack, sixth = next_line(rb"(?:veridian> )?spawned echo pid=([0-9]+) state=live", flood2_cmd + 1)
    if sixth is None:
        return False, "flooded bare RUN spawn ACK absent (flood refused the bare arm)"
    # The command's output region ends at the next bare prompt or the
    # next injected command echo — NOT at the first `veridian> ` line,
    # which can be the prompt-glued ACK itself. A flooded run that
    # produced nothing cannot borrow a later run's spawned/wait pair.
    region_end, _ = next_line(
        rb"veridian> (?!spawned echo pid=|wait pid=).*$", flood2_cmd + 1
    )
    sixth_pid = sixth.group(1)
    if sixth_pid in seen:
        return False, "flooded bare RUN reused an earlier PID"
    if flood_ack >= region_end:
        return False, "flooded bare RUN spawn ACK outside the command window"
    flood_wait, _ = next_line(rb"wait pid=" + sixth_pid + rb" exited code=9", flood_ack + 1)
    if flood_wait >= region_end:
        return False, "flooded bare RUN PID-bound code=9 absent"
    return True, (
        f"argument pid={first_pid.decode()} code=3; bare pid={second_pid.decode()} code=1; "
        f"envp pid={third_pid.decode()} code=30 pid={fourth_pid.decode()} code=31; "
        f"bare-RUN pid={fifth_pid.decode()} code=9; flooded-bare pid={sixth_pid.decode()} code=9"
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument(
        "--stage",
        choices=("export", "args", "bare", "envp-pos", "envp-neg", "bare0", "bare-flood"),
        default="bare-flood",  # Re-aim (corr-echo-envp-argc0-nits): chain end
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
