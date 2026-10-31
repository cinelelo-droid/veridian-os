# Lane-01 shell-UX: input editing + clear + help <cmd>

Commit: `4c1e36c` (branch `lane/01-shell-ux`)
Gate: `tools/ci-boot-smoke.ps1 -Profile default -BuildMode debug -ScriptedShell -ExtraShellSteps <9 steps>`
Verdict: **PASS** — 13/13 ordered markers, 26/26 shell steps (17 built-in + 9 extra).

## What was verified as already present (no code needed)

- Ctrl+C (0x03): cleared buffer + `^C` + fresh prompt — already implemented.
- Ctrl+U (0x15): killed buffer in place — existed, but wire echo only moved
  the cursor (see below).
- Line-buffer backspace for both 0x08 and 0x7F — existed.
- ESC-sequence swallow for arrows/Home/End — existed.

## What was missing and implemented

- **(a) wire erase**: backspace/DEL and Ctrl-U emitted a bare `0x08`, which
  retreats the terminal cursor but leaves the deleted glyph on screen.
  Added `shell_erase_char` (BS SP BS) used by both paths.
- **(c) `clear`/`cls`**: emits `ESC[2J` + `ESC[H`; the dispatch loop re-prints
  `veridian> ` right after, which doubles as the redraw.
- **(d) `help <topic>`**: new `shell_help_topic` fn — usage + one-line detail
  for all 14 commands; aliases (lsinit/threads/uname/ticks/cls) fold to the
  primary topic; unknown topic prints `help: no help for '<x>' - try 'help'`.
  Help table updated (`help [cmd]` row + `clear` row).

All new code is `#[inline(never)]` named fns in `.shell.text`, raw-pointer
int-math only (no closures, no ptr.add). `.shell.text` = 19,686 B
(4.81 pages; cap is 10). `.rodata` = 44.6 pages (cap 64).

## Scripted-gate steps (extra)

| sent bytes | expected | proves |
|---|---|---|
| `help cat` | `usage: cat` | per-command detail |
| `help lsinit` | `usage: ls` | alias folds to ls |
| `help bogus` | `no help for` | unknown-topic path |
| `clear` | `ESC[2J` | ANSI erase emitted |
| `hep 0x08 lp` | `Available commands:` | BS edits buffer → runs `help` |
| `verr 0x7f` | `VeridianOS v0.1.0` | DEL byte edits buffer → runs `ver` |
| `zzz 0x15 ver` | `VeridianOS v0.1.0` | ^U kills `zzz` → runs `ver` |
| `junk 0x03` | `^C` | ^C cancels line |
| `zz 0x08` | `0x08 0x20 0x08` | erase sequence on the wire |

The task brief assumed editing keys couldn't be scripted — they can: the
gate writes `ASCII.GetBytes(command + '\n')` to the serial socket, so
control bytes embedded in the step's command reach the shell as wire bytes.

## Wire evidence (serial log, control bytes tagged)

```
help cat                    ->   cat - print an initramfs file (streams via spawn service, 8 KiB cap)
                                 usage: cat <name>
help lsinit                 ->   ls - list initramfs contents (alias: lsinit) / usage: ls
help bogus                  ->   help: no help for 'bogus' - try 'help'
clear                       ->   <ESC>[2J<ESC>[H  veridian>
hep<BS> <BS>lp              ->   Available commands: ...   (buffer 'help')
verr<BS> <BS>               ->   VeridianOS v0.1.0 ...     (DEL 0x7f erased 'r')
zzz<BS> <BS>x3 ver          ->   VeridianOS v0.1.0 ...     (^U killed 'zzz')
junk^C                      ->   ^C + fresh prompt
zz<BS> <BS>                 ->   Unknown command: 'z'      (buffer 'z')
```

## Files

- `boot-smoke.serial.log` — raw serial capture (control bytes intact)
- `shell-ux-steps.serial.txt` — the 9 extra steps with `<ESC>/<BS>` tags
- `boot-smoke.commands.txt` — sent commands
- `row.stdout.txt` — gate transcript (verdict)

## Note: file reverts during editing

`init/src/main.rs` was externally reverted mid-session at least once (an
editor/agent buffer clobber, or a stale read-tool snapshot — read/edit tools
observed showing a different file version than `exec`/git). Workaround used:
patch applied via `scratch/patch_shellux.py` over exec, verified by grep +
rebuild, committed immediately.
