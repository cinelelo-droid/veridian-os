# Lane 1 wave48 prep 3 — interactive validation procedure

Design only. No code changed, no boot run by this task. Base:
`orch47/lane1` at `d5310667d`. Purpose: define, before it is
attempted, exactly what scripted input, expected output and
evidence would justify the claim **INTERACTIVELY VALIDATED** for
the native shell, once init IPC bootstrap passes (Lane 6 retype
fix) — and what would not.

Status vocabulary used throughout (orchestrator's ladder):
IMPLEMENTED / BUILT / TESTED / BOOTED / INTERACTIVELY VALIDATED.
Wave47 first TCG boot reached BOOTED (bootloader → kernel →
init spawn + scheduler, serial-observed) with init IPC
bootstrap failing at `setup_bootstrap_ipc_endpoint`
(`[init-tx] endpoint retype failed`, SYS_RETYPE usable-RAM
predicate). Nothing interactive has been observed yet.

## 1. The shell's actual I/O paths (evidence from tree)

This determines everything below; the shell is **not** a serial
shell today.

- **Input is PS/2 keyboard only.** `keyboard_driver_thread_entry`
  (`init/src/main.rs:3985`) waits IRQ1, reads ports 0x64/0x60,
  maps make codes via `kbd_map::scancode_to_char`
  (`init/src/kbd_map.rs`), pushes chars to keyboard shmem and
  signals; `console_server` forwards kb queue → shell p2c queue;
  `shell_main` line-edits and dispatches on Enter. There is no
  serial-input path into the shell. Typing on `-serial stdio`
  does nothing to the shell.
- **Output is framebuffer only.** `shell_write_char/str` push to
  shell c2p shmem; `console_server` draws glyphs (8x16 font) to
  the GOP framebuffer at 0x9000_0000. The prompt `veridian> `,
  banner and all command output exist **only as pixels**. The
  single serial shell line is `[shell] online\n` via SYS_PRINT
  at `shell_main` entry. Serial logs therefore prove the shell
  task started, never what it printed or received.
- **Keyboard charset is letters/digits/space/Enter/backspace.**
  `kbd_map.rs` maps a–z, 0–9, space, `\n`, `\x08` — **no slash,
  dot, dash or underscore**. Consequences for scripting:
  paths must be relative bare names (`cat note`, never
  `cat /note` — the slash cannot be typed; relative paths
  resolve against the namespace root, Lane 2 wave47 pins);
  no flags, no extensions, no uppercase. Unknown make codes
  log `[KEYBOARD] Unknown key scancode: N` to serial — useful
  as a negative signal that a scripted key was dropped.
- **Verbs today:** help/echo/mem/ps/cap/ls/cat exactly (wave47
  help-accuracy pin). `write` does not exist yet (wave48
  write-door plan, `76c1d53a0`); §5 therefore has two script
  variants. Guest `ls` issues a single ReadDir and prints **at
  most one entry**; empty-directory and empty-file success
  currently collapse into the conditional notice
  (`ls: VFS unavailable in this build (guest end-to-end is
  conditional).`) until the typed-error plan (`d5310667d`)
  lands. The boot VFS is `MockFsDriver` over an **empty**
  `InMemoryMockFs` (`boot_vfs_server`, `init/src/main.rs:2391`)
  — there is no seeded file to `cat` before a `write` exists.
- **Boot markers that gate interactivity** (serial, anchored):
  `[init-tx] bootstrap IPC endpoint ready`,
  `[init-rx] receiver online`, `[KEYBOARD] User-space keyboard
  driver thread online!`, `[console-srv] TTY online`,
  `[shell] online`, `[init] VFS server constructed and
  retained`, `[init] VFS server task spawned`. Absence of the
  VFS-spawned line (or presence of `[init] VFS server NOT
  started: stopped at ...`) means ls/cat/write evidence is
  impossible in that run, however good help/echo look.

## 2. Driving options

### A. QEMU monitor `sendkey` + `screendump` (architect decision: first, for the claim)

Runner changes needed (Lane 6/9 scope, not this lane):
`-display none` stays, add `-monitor unix:<sock>,server,nowait`
(or qmp), keep `-serial` to a log file. Script drives the
monitor socket: `sendkey <key>` per character (QEMU key names
are the letters/digits themselves, `spc`, `ret`, `backspace`),
`sendkey` hold-time default is fine; insert per-key delay
(§4). After each command, `screendump <file>.ppm` and OCR or
template-match the framebuffer text.

Weaknesses, stated plainly: OCR of an 8x16 bitmap font over a
scrolled screen is the weakest evidence link (confusable glyphs,
scroll position unknown); screendump proves pixels, and the
claim then rests on the OCR step. Mitigations in §6 (unique
nonce token, prompt-return counting, negative controls) are
mandatory if this route is used for the claim.

### B. Serial mirror + serial input (later, after Lane 7 review)

Small, deliberate guest change (future lane task, design here):
mirror shell output bytes to SYS_PRINT (serial) **and** accept
serial RX bytes into the same line-editor queue, behind a
build/profile flag so the framebuffer path remains the product
path. Then the script is: write command lines to the serial
chardev socket, read anchored lines back, assert byte-exact.
This converts interactive evidence into the same anchored-log
discipline Lane 9 built for boot markers (LF-only split,
line-anchored matching, no substring forgery).

Authority note for Lane 7 review before implementing: serial
input is a new input authority into the shell; it must enter
through the console server (same queue, same signalling), not
as a new cap held by the shell, and must be off in release
profiles unless explicitly enabled. Mirror output is
disclosure of shell I/O to the serial log — acceptable for a
validation profile, must be labelled in the sidecar.

### C. Human at a display

Valid for a demo, not for the claim: no reproducible artifact,
no anchored evidence. Record as demonstration only.

**Architect decision (2026-12-13):** Route A
(`sendkey`+`screendump`) goes first and carries the first
INTERACTIVELY VALIDATED claim, with the full §6 anti-forgery
set plus retained screendumps a reviewer can eyeball — it
needs no guest change and proves the PS/2→console→shell→FB
chain end to end. Route B (serial mirror/input) comes later,
only after Lane 7 authority review of the serial input path;
it is not a precondition for the first claim.

## 3. Preconditions (all must hold, checked from serial log)

1. Integrated tree identified by SHA; profile recorded
   (accel tcg/kvm, smp, memory, timeout) in sidecar, per
   Lane 9 check-all discipline. TCG timeout ≥300 s (wave47:
   90 s canonical is far too short under load).
2. Boot markers §1 all present, anchored, in order-ish
   (keyboard/console/shell/VFS after bootstrap IPC ready).
3. No `[init-tx] endpoint retype failed`, no
   `VFS server NOT started`, no `KERNEL PANIC`, no
   `[KEYBOARD] Wait failed!` / `IRQ ACK failed!` in the log
   before input starts.
4. Prompt observed (route A: screendump shows
   `VeridianOS Interactive Shell` banner + `veridian> `;
   route B: mirrored banner + prompt line) **before** first
   key is sent. Sending keys into a not-yet-listening shell
   and later claiming the transcript is the classic false
   positive; the queue may or may not retain them.

## 4. Timing discipline

TCG under host load is slow and variable (wave47 boot alone
took minutes). Therefore: **wait-for-prompt, never sleep-and-
hope.** After each command, poll (screendump/serial) until a
fresh `veridian> ` prompt appears or a per-command timeout
(suggested 60 s TCG, 10 s KVM) expires; only then send the
next line. Per-key delay ≥50 ms (PS/2 IRQ per make code; the
driver reads one scancode per IRQ wake — bursting risks lost
keys, which the transcript would show as mangled commands).
Record actual timings in the run log; a timeout is a FAIL of
that step, not a reason to extend and retry within the same
run (rerun whole procedure as a new run-id instead).

## 5. Scripted sequence

Nonce: pick a per-run token from letters/digits only, e.g.
`echo veridian47x9` where `47x9` varies per run and is
recorded in the sidecar before the run. The token must appear
in output **only** because the shell echoed it.

### Variant 1 — current verbs (pre-write-door)

| # | Send | Expected output (framebuffer / mirrored serial) | Proves |
|---|---|---|---|
| 1 | `help` | `Available commands:` + 7 verb lines incl. `ls [path]     List directory entries (VFS conditional)` | dispatch, help accuracy |
| 2 | `echo veridian47x9` | `veridian47x9` on its own line | input→editor→dispatch→output round trip, nonce |
| 3 | `mem` | `System Telemetry Statistics:` + 4 counter lines, numeric | live telemetry read |
| 4 | `ps` | `Static thread layout (expected, not live):` | honest labelling in guest |
| 5 | `cap` | `Shell capability slots (init-known layout):` + Slot 12/13 line | grant layout as built |
| 6 | `ls` | conditional notice **or** empty success (record which; empty mock FS) | VFS door attempted; see note |
| 7 | `cat note` | conditional notice today; typed `cat: note: No such file or directory` after typed-error plan | server refusal path, not a hang |
| 8 | `xyzzy` | `Unknown command: 'xyzzy'. Type 'help' for a list of commands.` | unknown-verb arm |
| 9 | `helx` + backspace + `p` | help output again | line editing (erase) in guest |
| 10 | `  echo  spaced  ` | ` spaced  ` payload verbatim (leading strip, echo payload preserved) | wave47 space-strip semantics in guest |
| 11 | `echo veridian47x9` again | token again, prompt returns | shell still alive after errors (no wedged door) |

Note on step 6/7: with an empty mock FS and today's collapse,
the conditional notice is the **expected** output and must not
be reported as VFS success. **Architect decision
(2026-12-13): Variant 1 carries the label
shell-interactivity only** — it validates interactivity of
the shell itself, never VFS file operations; VFS
interactivity is claimed separately at Variant 2, with
scoped wording per §6.7. Claiming otherwise is the exact
overclaim this procedure exists to prevent.

### Variant 2 — post-write-door (the Native Alpha script)

Requires write-door (c)+(d)+arm landed; typed errors
recommended first (plan order). Empty-text rule: `Usage`
(architect decision, Lane 2 §11.6); the write-door plan's D3
has been corrected to match (empty write = `Usage`, never a
legal zero-byte write / accidental truncate).

| # | Send | Expected | Proves |
|---|---|---|---|
| 1–5 | as Variant 1 steps 1–5 | as above | shell alive |
| 6 | `write note veridian47x9` | silent success + prompt (mock-mode volatile warning on first write if persistence slice present) | send door data leg, server Write, bytes-written check |
| 7 | `ls` | `note` (single entry; guest prints at most one) | ReadDir over written file |
| 8 | `cat note` | `veridian47x9` verbatim | Open/Read/Close round trip, content integrity |
| 9 | `write note second47` then `cat note` | `second47` | truncate/replace semantics |
| 10 | `cat missing` | typed NotFound line (post typed-errors) | refusal distinct from unavailable |
| 11 | `write note` (no text) | `Usage: write <path> <text>` (exact string per implementation) | empty-text ruling |
| 12 | `echo veridian47x9` | token, prompt | still alive after VFS errors |

Persistence (wave48 sector-RPC slice) adds Variant 3: same
script, kill QEMU after step 8 reply, reboot same kept disk
image, `cat note` must return the token before any write in
boot 2. That is a separate claim (durable), not implied by
Variant 2.

## 6. Evidence criteria for INTERACTIVELY VALIDATED

All required; any missing item downgrades the claim to
BOOTED (or TESTED) with the gap named.

1. **Artifacts retained:** serial log, sidecar (SHA, profile,
   accel, timeout, nonce, timings), monitor command log
   (route A) or serial transcript (route B), screendumps per
   step (route A), hashes of each. Logs judged with anchored
   matching only (Lane 9 discipline: LF-only, line-anchored;
   substring/`echo`-forged evidence is invalid by construction).
2. **Prompt discipline:** banner+prompt before first input;
   prompt returns after **every** command (count prompts =
   commands + 1). A missing prompt return = wedged shell =
   FAIL, even if output looked right.
3. **Nonce:** token appears exactly where echo/cat must
   produce it, and nowhere in boot output before input.
4. **Negative controls in-script:** unknown verb, missing
   file, usage error all render their distinct lines and the
   shell survives (final echo step). A run where everything
   "works" but errors were never exercised proves less.
5. **No forbidden lines** in serial log for the whole run:
   panic, `endpoint retype failed`, `VFS server NOT started`,
   `[KEYBOARD] Unknown key scancode` (dropped/mangled keys),
   IRQ ACK failures. Conditional notice present only where
   the variant table predicts it.
6. **Repeatability:** two consecutive runs, same SHA/profile,
   both pass (RUN-01 intermitency discipline from AGENTS.md).
   One green run is a demonstration; two is validation.
   Report both run-ids, including any failed attempt between.
7. **Claim scoping in the report:** state accel (TCG vs KVM),
   route (A/B), variant (1/2/3), and exactly which verbs were
   observed. "Interactive shell validated (TCG, route B,
   variant 2)" is a claim; "the OS is usable" is not supported
   by this procedure.

## 7. Failure diagnosis table

| Symptom | Likely layer | Next check |
|---|---|---|
| No `[shell] online` | bootstrap/spawn | init IPC markers, retype fix |
| Banner, no prompt | console/shell shmem | `[console-srv] TTY online`, signal slots |
| Keys echo nothing, unknown-scancode lines | kbd map / sendkey names | charset §1; per-key delay |
| Command mangled (missing letters) | IRQ/key loss under TCG load | increase delay; check ACK failures |
| help/echo fine, ls/cat conditional | VFS grant/server | `VFS server task spawned`, grant step |
| ls prints entry, cat conditional | Read trailer leg | wave40/43 door, handle validity |
| Prompt never returns after a command | wedged door/loop | bounds CAT/LS; server task state |
| Output correct once, second run differs | intermitency (RUN-01 class) | keep both logs; do not cherry-pick |

## 8. Architect decisions (ruled 2026-12-13)

1. **Route A first for the claim:** QEMU monitor
   `sendkey`+`screendump` with the full §6 anti-forgery set
   carries the first INTERACTIVELY VALIDATED claim.
2. **Route B later:** serial mirror/input only after Lane 7
   authority review of the serial input path (profile flag,
   console-server entry, off in release unless explicitly
   enabled, sidecar-labelled); not a precondition for the
   first claim.
3. **Variant 1 label = shell-interactivity only:** no VFS
   file-operations claim from Variant 1; VFS interactivity
   claimed separately at Variant 2, scoped wording per §6.7.
4. Per-command timeouts and key delay defaults for TCG vs KVM
   remain as suggested in §4; tune from first real run
   timings and record them.

Honest status: procedure designed, not executed. Shell
behaviour remains TESTED (host) + BOOTED (task started,
wave47); nothing here is INTERACTIVELY VALIDATED until a run
satisfying §6 exists.
