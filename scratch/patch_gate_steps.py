#!/usr/bin/env python3
"""Lane-01 gate steps: append 6 scripted steps to $shellSteps for
Ctrl-C line cancel (basic / mid-line / inside-CSI / on-recall) and
the 128-byte cmd_buf overflow bound (append overflow + mid-line
insert at capacity). CRLF file — binary patch."""
import sys

PATH = "tools/ci-boot-smoke.ps1"
src = open(PATH, "rb").read()

ANCHOR = (
    b"                @{ Command = [char]27 + '[A' + [char]27 + '[D' + [char]27 + '[Dq'\r\n"
    b'                   Expected = "WqXZ`n" }\r\n'
    b"            )\r\n"
)

NEW = (
    b"                @{ Command = [char]27 + '[A' + [char]27 + '[D' + [char]27 + '[Dq'\r\n"
    b'                   Expected = "WqXZ`n" },\r\n'
    b"                # Lane-01 r4: Ctrl-C (0x03) cancels the line. The\r\n"
    b"                # abort runs ahead of the CSI/SS3 swallow and walks\r\n"
    b"                # a mid-line cursor to end first so the killed line\r\n"
    b"                # prints whole as 'echo MID^C'. The buffer, cursor,\r\n"
    b"                # recall state, and any pending esc_state all reset\r\n"
    b"                # before the fresh prompt; the '^C' echo marks it.\r\n"
    b"                # If the byte were merely dropped (old control-byte\r\n"
    b"                # path) 'ver' would glue onto the dead text and the\r\n"
    b"                # line would submit 'echo DROPMEver' - echo output,\r\n"
    b"                # never the version banner.\r\n"
    b"                @{ Command = 'echo DROPME' + [char]3 + 'ver'\r\n"
    b'                   Expected = "^C`nveridian> ver`nVeridianOS v0.1.0" },\r\n'
    b"                # Mid-line cursor: LEFT x2 parks on 'D', Ctrl-C\r\n"
    b"                # still cancels (cursor walks to end, 'echo MIDX'\r\n"
    b"                # prints whole ahead of ^C); 'uname' runs clean.\r\n"
    b"                @{ Command = 'echo MIDX' + [char]27 + '[D' + [char]27 + '[D' + [char]3 + 'uname'\r\n"
    b'                   Expected = "^C`nveridian> uname`nVeridianOS v0.1.0" },\r\n'
    b"                # Ctrl-C inside a half-received CSI: ESC [ leaves\r\n"
    b"                # esc_state=2 where 0x03 would be swallowed as a\r\n"
    b"                # param byte and 'ver' glued onto 'echo CSIX' (or\r\n"
    b"                # eaten as the sequence final). The abort preempts.\r\n"
    b"                @{ Command = 'echo CSIX' + [char]27 + '[' + [char]3 + 'ver'\r\n"
    b'                   Expected = "^C`nveridian> ver`nVeridianOS v0.1.0" },\r\n'
    b"                # Ctrl-C on a recalled history line: Up fetches the\r\n"
    b"                # last submitted 'ver', the cancel clears it AND\r\n"
    b"                # resets hist_active - a swallowed cancel would\r\n"
    b"                # submit 'verver' and answer 'Unknown command'.\r\n"
    b"                @{ Command = [char]27 + '[A' + [char]3 + 'ver'\r\n"
    b'                   Expected = "^C`nveridian> ver`nVeridianOS v0.1.0" },\r\n'
    b"                # Lane-01 r4: 128-byte cmd_buf bound, byte-exact.\r\n"
    b"                # 135 keystrokes for a 128-cell buffer: 'echo ' (5)\r\n"
    b"                # + 123 A's fill it; the last 7 A's are refused with\r\n"
    b"                # BEL. Enter then warns '[line truncated at 128\r\n"
    b"                # bytes]' and echo prints exactly 123 A's - the `n\r\n"
    b"                # anchor makes a 122- or 124-A run both miss.\r\n"
    b"                @{ Command = 'echo ' + ('A' * 130)\r\n"
    b'                   Expected = "truncated at 128 bytes]`n" + (\'A\' * 123) + "`n" },\r\n'
    b"                # Mid-line insert at capacity refuses too: buffer\r\n"
    b"                # full at 'echo '+123 B's, LEFT parks the cursor on\r\n"
    b"                # the last B, 'Z' gets BEL + drop (the tail shift\r\n"
    b"                # would write buf[128] - out of bounds). The echo\r\n"
    b"                # output is still exactly 123 B's.\r\n"
    b"                @{ Command = 'echo ' + ('B' * 123) + [char]27 + '[D' + 'Z'\r\n"
    b'                   Expected = "truncated at 128 bytes]`n" + (\'B\' * 123) + "`n" }\r\n'
    b"            )\r\n"
)

n = src.count(ANCHOR)
print("anchor count:", n)
if n != 1:
    sys.exit("anchor not unique -- aborting")
src = src.replace(ANCHOR, NEW)
open(PATH, "wb").write(src)
print("patched OK")
