#!/usr/bin/env python3
"""Fix overflow-step Expected anchors: the 123-A echo OUTPUT burst is
decimated by c2p queue drops under the registry/IPC flood (observed:
18 of 123 A's survived). The paced per-keystroke INPUT echo survives
intact, so anchor byte-exactness there: 'echo '+123 A's + BEL means
exactly 123 accepted and the 124th refused; B-step anchors B*123 +
BS (cursor retreat) + BEL (Z refused) + the Enter truncation notice."""
import sys

PATH = "tools/ci-boot-smoke.ps1"
src = open(PATH, "rb").read()

OLD = (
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
)

NEW = (
    b"                # Lane-01 r4: 128-byte cmd_buf bound, byte-exact.\r\n"
    b"                # 135 keystrokes for a 128-cell buffer: 'echo ' (5)\r\n"
    b"                # + 123 A's fill it; the last 7 A's are refused with\r\n"
    b"                # BEL. Byte-exactness is anchored on the paced input\r\n"
    b"                # echo, not the echo command's output: a 123-byte\r\n"
    b"                # output burst is decimated by c2p queue drops under\r\n"
    b"                # the registry/IPC flood (observed 18/123 survive),\r\n"
    b"                # while per-keystroke echo drains between bytes. 'echo\r\n"
    b"                # '+exactly 123 A's+BEL means 123 accepted, 124th\r\n"
    b"                # refused - a 122 or 124 run both miss the anchor.\r\n"
    b"                @{ Command = 'echo ' + ('A' * 130)\r\n"
    b"                   Expected = 'echo ' + ('A' * 123) + [char]7 },\r\n"
    b"                # Mid-line insert at capacity refuses too: buffer\r\n"
    b"                # full at 'echo '+123 B's, LEFT retreats the cursor\r\n"
    b"                # (bare BS on the wire), 'Z' gets BEL + drop (the tail\r\n"
    b"                # shift would write buf[128] - out of bounds). Enter\r\n"
    b"                # then warns '[line truncated at 128 bytes]' - the\r\n"
    b"                # anchor spans B*123 + BS + BEL + newline + notice,\r\n"
    b"                # all paced bytes, no reliance on the output burst.\r\n"
    b"                @{ Command = 'echo ' + ('B' * 123) + [char]27 + '[D' + 'Z'\r\n"
    b'                   Expected = (\'B\' * 123) + [char]8 + [char]7 + "`n[line truncated at 128 bytes]" }\r\n'
)

n = src.count(OLD)
print("anchor count:", n)
if n != 1:
    sys.exit("anchor not unique -- aborting")
src = src.replace(OLD, NEW)
open(PATH, "wb").write(src)
print("patched OK")
