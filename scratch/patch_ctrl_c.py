#!/usr/bin/env python3
"""Lane-01 Ctrl-C line cancel: hoist 0x03 ahead of the CSI/SS3
escape-state machine and walk the insertion cursor to end first.
Binary-mode patch: file is CRLF."""
import sys

PATH = "init/src/main.rs"
src = open(PATH, "rb").read()

OLD_HEAD = (
    b"        while let Some(key_val) = shell_shmem_pop(shell_p2c) {\r\n"
    b"            let key = key_val as u8;\r\n"
    b"\r\n"
    b"            // Escape-sequence handling runs ahead of everything else.\r\n"
)

NEW_HEAD = (
    b"        while let Some(key_val) = shell_shmem_pop(shell_p2c) {\r\n"
    b"            let key = key_val as u8;\r\n"
    b"\r\n"
    b"            // Ctrl-C (0x03) is the line abort and runs ahead of even\r\n"
    b"            // the escape-state machine: arriving inside a CSI/SS3\r\n"
    b"            // sequence (or right after a lone ESC) it must still\r\n"
    b"            // cancel -- inside the swallow below it would be eaten as\r\n"
    b"            // a param/final byte and the half-typed line survive.\r\n"
    b"            // Canceling also clears a pending esc_state -- the sane\r\n"
    b"            // semantic: the half-received sequence dies with the\r\n"
    b"            // line. The cursor walks to end first so the killed line\r\n"
    b"            // stays whole on screen ('echo MID^C') instead of '^C'\r\n"
    b"            // splintering the tail past the mid-line park cell.\r\n"
    b"            if key == 0x03 {\r\n"
    b"                esc_state = 0;\r\n"
    b"                shell_cursor_to_end(\r\n"
    b"                    shell_shmem,\r\n"
    b"                    cmd_buf_ptr,\r\n"
    b"                    cmd_len,\r\n"
    b"                    &mut cmd_cur,\r\n"
    b"                );\r\n"
    b"                cmd_len = 0;\r\n"
    b"                cmd_cur = 0;\r\n"
    b"                hist_active = false;\r\n"
    b"                last_eol = 0;\r\n"
    b'                shell_write_str(shell_shmem, &raw const *b"^C\\r\\n" as *const u8, 4);\r\n'
    b'                shell_write_str(shell_shmem, &raw const *b"veridian> " as *const u8, 10);\r\n'
    b"                continue;\r\n"
    b"            }\r\n"
    b"\r\n"
    b"            // Escape-sequence handling runs ahead of everything else.\r\n"
)

# Remove the old 0x03 match arm: anchor on the unique tail of the Enter
# arm + the arm itself + the start of the 0x15 arm.
ANCHOR_PRE = (
    b'                    shell_write_str(shell_shmem, &raw const *b"veridian> " as *const u8, 10);\r\n'
    b"                }\r\n"
    b"                0x03 => {\r\n"
)
ANCHOR_POST = b"                0x15 => {\r\n"

n1 = src.count(OLD_HEAD)
n2 = src.count(ANCHOR_PRE)
n3 = src.count(ANCHOR_POST)
print("counts:", n1, n2, n3)
if n1 != 1 or n2 != 1 or n3 != 1:
    sys.exit("patch anchors not unique -- aborting")

# Delete the arm: from the start of '0x03 => {' line up to (not
# including) the '0x15 =>' line, preserving the preceding '}\r\n'
# that closes the Enter arm.
pre_i = src.find(ANCHOR_PRE) + len(
    b'                    shell_write_str(shell_shmem, &raw const *b"veridian> " as *const u8, 10);\r\n'
    b"                }\r\n"
)
post_i = src.find(ANCHOR_POST, pre_i)
src = src[:pre_i] + src[post_i:]

n1b = src.count(OLD_HEAD)
src = src.replace(OLD_HEAD, NEW_HEAD)
print("head replaced; arm removed bytes:", post_i - pre_i)
open(PATH, "wb").write(src)
print("patched OK")
