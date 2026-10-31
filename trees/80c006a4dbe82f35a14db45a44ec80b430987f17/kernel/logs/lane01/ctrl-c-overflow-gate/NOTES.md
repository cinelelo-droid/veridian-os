# Lane-01 r3 shell-UX: Ctrl-C line cancel + cmd_buf overflow bound

Branch: `lane/01-shell-ux` (worktree `lane01`)
Gate: `tools/ci-boot-smoke.ps1 -Profile default -BuildMode debug -ScriptedShell -LogDir kernel\logs\lane01\ctrl-c-overflow-gate`
Verdict: **PASS** — 13/13 ordered markers, **33/33** shell steps (27 prior + 6 new built-ins).

## What changed (init/src/main.rs, all `#[inline(never)]` `.shell.text`)

### Ctrl-C (0x03) line cancel — hoisted ahead of the escape machine

0x03 previously sat as a `match` arm *after* the CSI/SS3 escape-state
dispatch, so a byte arriving inside a half-received sequence was eaten
as a param/final byte and the abort was lost (`ESC` `0x03` → esc_state
reset, byte swallowed; `ESC [` `0x03` → CSI param, `ver` then glued
onto the dead line). The check now runs first in the key loop:

- prints `^C\r\n`, `cmd_len = 0`, `cmd_cur = 0`, `hist_active = false`,
  `last_eol = 0`, `esc_state = 0` (the half-received sequence dies with
  the line), fresh `veridian> ` prompt.
- `shell_cursor_to_end` walks a mid-line cursor to EOL first so the
  killed line prints whole — `echo MIDX^C` — instead of `^C`
  splintering the tail past the park cell.
- history slot survives (cancel ≠ wipe); recall state resets.

### 128-byte cmd_buf bound (audit of existing paths — already correct)

- `shell_insert_byte`: `*cmd_len >= 128` → BEL (0x07) + drop, ahead of
  both the append fast path and the mid-line tail shift — so an insert
  at capacity can never write `buf[128]` (the shift's last byte).
- Enter on a full line warns `[line truncated at 128 bytes]` before
  dispatch.
- `shell_line_replace` writes `hist_len ≤ 128`; `shell_tab_complete`
  checks `cmd_len + suffix > 128` / `< 128`. No unbounded write path.

## Scripted-gate steps (new built-ins #28–33)

| sent bytes | expected | proves |
|---|---|---|
| `echo DROPME` `0x03` `ver` | `^C` + prompt + version | basic cancel, buffer discarded |
| `echo MIDX` `ESC[D`x2 `0x03` `uname` | `^C` + prompt + version | mid-line cancel + cursor-to-end walk |
| `echo CSIX` `ESC` `[` `0x03` `ver` | `^C` + prompt + version | cancel inside half-received CSI |
| `ESC[A` `0x03` `ver` | `^C` + prompt + version | cancel on recalled line, hist_active reset |
| `echo ` + `A`×130 | `echo ` + `A`×123 + `BEL` | byte-exact bound: 123 accepted, 124th refused |
| `echo ` + `B`×123 `ESC[D` `Z` | `B`×123 + `BS` + `BEL` + truncation notice | mid-line insert at capacity refused |

## Wire evidence (serial log, control bytes shown raw, spam-stripped)

```
echo DROPME^C                          -> cancel at EOL
echo MIDX<BS><BS>DX^C                  -> cursor_to_end re-echo + ^C
echo CSIX^C                            -> ESC[ prefix dies with line
ver^C                                  -> recall canceled, hist reset
echo A*123 <BEL>*7 -> [truncated]      -> 123 stored, 7 refused
echo B*123 <BS><BEL> -> [truncated]    -> cursor left, Z refused
```

Byte-exactness is anchored on the paced per-keystroke input echo, not
the echo command's output: the first run proved a 123-byte output burst
is decimated by c2p queue drops under the registry/IPC flood (18/123
survived — the known console-drain wedge), while the input echo drains
between bytes and survived whole.

## Audit (same trap class as r1/r2)

`llvm-objdump -d --section=.shell.text init`: 189 out-of-section call
sites, all `panic_const_*`/`panic_bounds_check` (debug overflow guards,
identical count and pattern to r2). Zero non-panic calls leave
`.shell.text`; the new block calls only `shell_cursor_to_end` +
`shell_write_str`, both in-section.

`.shell.text` = **28,838 B** (0x70a6, ~7.04 pages; cap is 10). Was
28,806 B (7.03) — the hoisted cancel block + cursor walk cost +32 B.

## Bugs found this round

1. 0x03 swallowed inside CSI/SS3 sequences and after a lone ESC —
   fixed by hoisting the check ahead of the escape-state dispatch.
2. Mid-line `^C` splintered the display tail (`echo MIDLI^CE`) —
   fixed by walking the cursor to end first.
3. Gate anchor fragility (infra, not product): byte-exact expected
   must ride the paced input echo — the 123-byte output burst loses
   ~85% of its bytes to c2p drops under the IPC flood.

## Files

- `profile-default/` — full child-gate logs (serial, commands, stdout).
