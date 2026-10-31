# Lane-01 r2 shell-UX: mid-line cursor editing (insertion cursor)

Branch: `lane/01-shell-ux` (worktree `lane01`)
Gate: `tools/ci-boot-smoke.ps1 -Profile default -BuildMode debug -ScriptedShell -LogDir kernel\logs\lane01\cursor-edit-gate`
Verdict: **PASS** — 13/13 ordered markers, **27/27** shell steps (20 prior + 7 new built-ins).

## What was implemented (init/src/main.rs, all `#[inline(never)]` `.shell.text`)

### Insertion cursor (`cmd_cur`, 0..=cmd_len)

New `usize` local in `shell_main`; the wire cursor is always parked at
this cell. Append/recall/kill/dispatch paths re-park it at end of line.

- `shell_cursor_left` — CSI `D` / SS3 `D`: bare `0x08` on the wire,
  `cmd_cur -= 1`, clamped at column 0.
- `shell_cursor_right` — CSI `C` / SS3 `C`: re-echoes the covered byte
  (dumb-terminal cursor-right), `cmd_cur += 1`, clamped at EOL.
- `shell_cursor_to_end` — walks the cursor to EOL by re-echoing the
  tail; used by `shell_line_replace`, Ctrl-U kill, and TAB completion
  (all of which assume the wire cursor sits past the last glyph).
- `shell_tail_redraw(buf, from, len, park, blank_tail)` — re-echoes the
  shifted tail, optionally blanks the stale glyph at the old end,
  then BS-parks at the insert point. This is the dumb-serial substitute
  for terminal insert/delete-char modes.
- `shell_insert_byte` — printable insert: append+echo fast path at EOL;
  mid-line the tail is shifted right one byte by hand (manual loop —
  `core::ptr::copy` would lower to a memmove CALL into `.text`, the
  same unmapped-ifetch trap as the history `null()` fix), glyph echoes,
  tail re-echoes, cursor re-parks.
- `shell_backspace` (0x08) — erase byte BEFORE cursor; BS SP BS
  fast path at EOL, mid-line left-shift + redraw.
- `shell_delete_at` (0x7F byte **and** CSI `3` `~` — the real Delete
  key) — erase byte AT cursor (forward delete); no-op at EOL.

### Semantics change

`0x08 | 0x7F` used to share the backspace arm. Per spec they are now
split: 0x08 = erase-before, 0x7F = erase-at (readline `delete-char`).
esc_state gained `4` = "CSI opened by a `3` param" — a candidate
Delete key; only a `~` final fires `shell_delete_at`, any further param
byte falls back to the generic CSI swallow.

## Scripted-gate steps (new built-ins #21–27)

| sent bytes | expected | proves |
|---|---|---|
| `echo ABCD` `ESC[D`x2 `zz` | `ABzzCD` | mid-line insert ×2 |
| `echo ABCD` `ESC[D`x2 `0x08` | `ACD` | BS erases before cursor |
| `echo ABCD` `ESC[D`x2 `0x7F` | `ABD` | DEL erases at cursor |
| `echo ABCD` `ESC[D`x3 `ESC[C` `z` | `ABzCD` | RIGHT repositioning |
| `echo XY` `ESC[D` `ESC[C` `zz` | `XYzz` | RIGHT clamps at EOL → append |
| `echo WXYZ` `ESC O D`x2 `ESC[3~` | `WXZ` | SS3 LEFT + Delete key |
| `ESC[A` `ESC[D`x2 `q` | `WqXZ` | recall parks cursor at EOL |

## Wire evidence (serial log, control bytes shown raw)

```
echo ABCD<BS><BS>zCD<BS><BS>zCD<BS><BS>   -> ABzzCD   (insert)
echo ABCD<BS><BS><BS>CD <BS><BS><BS>      -> ACD      (BS mid-line)
echo ABCD<BS><BS>D <BS><BS>               -> ABD      (DEL mid-line)
echo ABCD<BS><BS><BS>BzCD<BS><BS>         -> ABzCD    (RIGHT re-echo 'B')
echo XY<BS>Yzz                            -> XYzz     (EOL clamp, append)
echo WXYZ<BS><BS>Z <BS><BS>               -> WXZ      (SS3 + CSI 3~)
echo WXZ<BS><BS>qXZ<BS><BS>               -> WqXZ     (recall + edit)
```

## Audit (same trap class as the r1 null() fix)

`llvm-objdump -d --section=.shell.text init`: all out-of-section calls
are `panic_const_*`/`panic_bounds_check` (189 sites; bounded-by-
construction debug overflow guards — same pattern as the 156 the
payload already carried). Zero non-panic calls leave `.shell.text`.
No `core::` helpers used in new code — raw pointers + asm r/w loops only.

`.shell.text` = 28,806 B (7.03 pages; cap is 10). Was 25,334 B (6.18).

## Files

- `profile-default/` — full child-gate logs (serial, commands, stdout).
