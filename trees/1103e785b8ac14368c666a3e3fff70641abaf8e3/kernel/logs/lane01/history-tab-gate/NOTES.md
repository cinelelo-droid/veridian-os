# Lane-01 shell-UX: input history (Up/Down) + TAB completion

Branch: `lane/01-shell-ux` (worktree `lane01`)
Gate: `tools/ci-boot-smoke.ps1 -Profile default -BuildMode debug -ScriptedShell -LogDir kernel\logs\lane01\history-tab-gate`
Verdict: **PASS** — 13/13 ordered markers, 20/20 shell steps (17 legacy + 3 new built-in).
Timing: build 8.7s + boot 74.1s = gate 82.7s.

## What was implemented (init/src/main.rs, all `#[inline(never)]` `.shell.text`)

### 1. Single-slot input history

- `hist_buf[128]` + `hist_len` in `shell_main`: on Enter the *trimmed*
  submitted line is copied out of `cmd_buf` before dispatch, so recall
  survives the buffer reset. Blank submits don't touch the slot.
- `hist_active`: true while the edit buffer holds a recalled line —
  Down only ever clears a recalled line, never a hand-typed one.
- `shell_line_replace()`: wire-erase current echo (BS SP BS per glyph,
  same as backspace) then copy+echo the replacement — shared by Up and
  Down.
- `shell_history_up()` / `shell_history_down()`: CSI/SS3 dispatch.
- Escape state machine grew a third state: `3 = SS3 (ESC O)` for
  application-mode arrows, alongside `1 = ESC`, `2 = CSI-until-final`.
  Final byte `A` = Up (recall), `B` = Down (clear to empty); all other
  sequences still swallowed. `last_eol` deliberately NOT reset in the
  escape path — an arrow between `\r` and `\n` must not break the
  complementary-pair swallow or the `\n` would submit the recalled line.

### 2. TAB completion (`run`/`cat`/`hexdump` name argument)

- `shell_tab_complete()`: parses the edit buffer (`<verb><spaces><arg>`
  single-word), CALLs `SPAWN_OP_LS` (op 2, same IPC shape as
  `shell_svc_dump`), then scans the svc-page listing — the
  `  <pad8-size>  <name>` rows `spawn_op_ls` formats — for a
  **unique** prefix match. Zero/ambiguous matches, non-completable
  verbs, and service failures are all silent no-ops (no bell).
  On a unique match the suffix is appended + echoed, plus a trailing
  space when it fits the 128-byte buffer. The old literal-space TAB
  fallback is gone (TAB is now completion-only per spec).
- Column sanity check (spaces at 0,1,10,11 + digit/space size field)
  keeps the `  ... (truncated)` trailer from being parsed as a name.

### 3. Help table

`keys:` line now reads `^C/^U kill line, BS erase, up/down history, TAB complete`.

## Scripted-gate steps (new built-ins #18–20)

| sent bytes | expected | proves |
|---|---|---|
| `echo ZHIST` `0x0a` `0x1b 5b 41` `0x0a` | `ZHIST\nveridian> echo ZHIST\nZHIST` | ESC[A recalls the submitted line verbatim into the buffer and Enter re-runs it |
| `0x1b 5b 41` `0x1b 5b 42` `ver` `0x0a` | `VeridianOS v0.1.0` | Up recalls `echo ZHIST`, Down clears the buffer to empty (else the line would submit `echo ZHISTver` → Unknown command) |
| `cat he` `0x09` `0x0a` | `Hello from the VeridianOS initramfs` | TAB unique-prefix-completes `he` → `hello.txt` via SPAWN_OP_LS and the completed `cat` runs |

## Wire evidence (serial log, control bytes shown raw)

```
echo ZHIST
ZHIST
veridian> echo ZHIST          <- Up recall echo (typed by shell, not user)
ZHIST
veridian> echo ZHIST<BS> <BS>x10ver   <- Down emits exactly 10x BS SP BS
VeridianOS v0.1.0 x86_64
veridian> cat he[spawn-srv] request w0=2
[spawn-srv] ls served 5 initramfs entries
llo.txt                        <- completion suffix + trailing space echoed
[spawn-srv] request w0=5 / read served 93 bytes
Hello from the VeridianOS initramfs!
```

## Bug found by the gate (fixed before this PASS)

First run faulted: `shell_history_down` used `core::ptr::null()`, which
debug-lowers to a `metadata::from_raw_parts` **call** into `.text` —
unmapped in the shell VSpace. Ring-3 ifetch #PF at `rip=0x417c60`,
thread parked, gate step 19 timed out (BOOT_TIMEOUT). Fixed by passing
`cmd_buf_ptr` with `src_len=0` (never dereferenced). Lesson recorded in
the code comment: no `core::ptr::null()`/`Option`-fat-pointer ctors in
`.shell.text`. Post-fix disasm scan: zero non-panic calls out of
`.shell.text`; the 156 remaining `panic_const_*` call sites are
unreachable-by-construction debug overflow paths (bounded indices), the
same pattern the payload already carried.

Side note for the gate itself: the unhandled-fault reject regex never
matched the *real* fault line because the serial stream is `\r\r\n`
(double CR) and the pattern anchors `[^\r\n]*\r?\n` — the second `\r`
defeats it. The step timeout still failed the run honestly.

## Sizes

`.shell.text` = 25,334 B (6.18 pages; cap is 10). Before this change:
19,686 B (4.81 pages). `.shell.rodata` unchanged.

## Files

- `profile-default/` — full child-gate logs (serial, commands, stdout).
