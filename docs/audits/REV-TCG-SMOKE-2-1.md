# REV-TCG-SMOKE-2-1 — hostile review of merged `feat/tcg-smoke-2`

Reviewed object: merge `b268b2ed` on `hoplite/parion-f1e092d0` (squash
`eb06d217` — TCG boot-smoke shell-probe phase; gate
`tools/check-boot-smoke.sh`, doc `docs/tracku/TCG-SMOKE-2.md`, pins
`kernel/tests/r01a-host/src/r_tcg_smoke2.rs`, wire evidence
`kernel/logs/solo-integration/tcg-smoke-2.serial.log` +
`tcg-smoke-2.boot-smoke.cmd.txt`). Read-only on production files.

**Verdict: SOUND — 0c/0M/2m/4n.**

The composite verdict cannot be satisfied without the underlying
capabilities actually working: the `ps` live rows only print inside
`pm_ps`'s LIST-pull callback, ` exited code=7` is produced only by the
shell's atomic wait-verdict write after a real RUNV+exit, and
`no-such-program` only prints past the door's member-resolve refusal.
The committed serial log's sha256 matches the boot-smoke sidecar
(`4cbe10f4…65c2695`) and carries every asserted answer. The two
minors are marker-precision/evidence-integrity gaps that cannot lift
the verdict on this tree but weaken guarantees the lane documents.

## Claim-by-claim disposition

* **`ps` row requirement proves the LIST pull** — VERIFIED.
  `pm_ps` prints the `processes (pm door LIST):` header only after the
  door's LIST ACK and each `  pid N live <name>` row only inside the
  `pull_bounded` callback (`shell/src/main.rs` ~871-896, `pm_row_print`
  ~812). The pm-absent fallback prints `domains by registry probe …`
  + `  <name> registered|absent` — a disjoint shape that can never
  satisfy the `live` row regex. No boot-phase print produces
  `  pid N live <name>` (log census: rows exist only at :482-488,
  post-injection). A dead/faulted domain row reads `exit`/`fault`/
  `kill`, never `live`.
* **`run bye 7` vs D1-mount probe / stale bytes** — VERIFIED clean.
  The D1 chain prints `[D1] …` shapes only; the sole producers of
  `spawned <name> pid=` and `wait pid=` are the shell's run path
  (`cmd_run`/`pm_wait_report`). The log is truncated per run
  (`: > "$log_path"` at script:502 before the `cat` splice at :506),
  so no prior-run bytes can pre-satisfy markers. `bye`'s own
  `[BYE] exit code=7` rides SYS_PRINT, diverted into the held ring
  post-claim (absent from the wire — confirmed at log:495-499), and
  ` exit code=` lacks the `d` anyway.
* **marker_span vs mid-fragment splice** — VERIFIED fail-closed.
  Each `|`-fragment must appear whole at a non-decreasing line;
  a splice inside a write destroys the fragment bytes → miss →
  re-inject → loud fail. Inter-write splices are tolerated as
  documented. (But see m-TS2-1/n-TS2-1/n-TS2-2 — presence-only
  fragment matching binds fragments to *lines*, not to *the answer's
  writes*.)
* **Typed-failure alphabet completeness** — VERIFIED. Every injected
  leg has a class: ls / ps / run-spawn / run-exit (elif-scoped:
  spawn ACK'd but no code-7 verdict) / bogus-refusal. A wedge
  leaving `exited code=7` unprinted — `running`, `lapsed`,
  `faulted`, `refused`, or silence — all collapse to `run-exit`,
  which names the failing step correctly. A door-absent or
  member-resolve miss on `run bye 7` fires `run-spawn`.
* **Prompt-fd corruption / subsequent phases** — VERIFIED none.
  `&8` is the `<>` end of the `-chardev pipe` backend, closed at
  `exec 8>&-` after `kill_qemu`; nothing writes to the guest after
  `markers-complete`. `run bye 7`'s `fail()` only marks `$?` for
  chain semantics — `run nosuchprobe` is a fresh line and ignores
  it. `bye` exits and its band is freed by the lazy sweep;
  `nosuchprobe` never spawns.
* **TCG-slow pm registration ordering** — VERIFIED handled.
  Claimed-mode injection gates on `SMOKE_SPINE`+`UART_MARKERS`
  only (pm's own spawn/PM_CHAIN prints are *not* required before
  injection), so a not-yet-registered door answers the shell's
  transient `pm: door absent or epoch busy` — which matches neither
  the run markers nor the bogus refusal — and every unanswered leg
  re-injects on the `probe_retry_s` cadence inside `probe_window_s`.
* **Pin sharpness** — VERIFIED sharp: every script-side needle
  (`PROBE_PS_ROWS`, `PROBE_RUN_*`, `PROBE_BOGUS_*`, the retry arms,
  the `shell_probe_fail=` classes, the completion predicate) is
  absent on the pre-probe tree, so the pins fail there; source
  bindings pin the shell writes, the `.elf` strip, the loader census,
  `bye`'s `args.arg(1)`→`exit(code)`, and the contract ops.

## Findings

* **m-TS2-1 (m)** — `PROBE_RUN_SPAWN_MARKER="spawned |bye| pid="` is
  not bound to the spawn-ACK write. Fragment 1 `spawned ` is
  satisfiable by pre-prompt boot lines (`[LOADER] Process spawned and
  scheduled`, `driver domain spawned successfully!` — log:394/405/
  415/429/451); fragment 2 `bye` is satisfiable by the injected
  command's own *echo* (`veridian> run bye 7`, log:495 — the first
  `bye` on the wire is the echo, not the answer); fragment 3 ` pid=`
  is satisfiable by the wait verdict itself (`wait pid=8`, log:497 —
  `wait pid=` contains ` pid=`). So `probe_run_answered`'s first half
  can pass with the `spawned bye pid=N state=live` line mangled or
  absent whenever any `wait pid=`/`killed pid=` line lands later —
  the documented "one `|`-fragment per con_write ⇒ a splice can never
  false-positive" does not hold for this marker, and
  `shell_probe_fail=run-spawn` can never name that shape. No verdict
  hole: the leg still requires a real `wait pid=N exited code=7`,
  which only a genuine run produces. Fix shape: carry a fragment only
  the ACK tail write produces (` state=live` — the sole producer on
  the wire is the `b" pid="…" state=live\r\n"` tail at
  shell/src/main.rs:653), e.g. `spawned |bye| pid=| state=live`.
* **m-TS2-2 (m)** — the committed serial evidence is pinned for
  *existence only*: `r_tcg_smoke2.rs` checks
  `anchor_path("…/tcg-smoke-2.serial.log").is_file()` and never reads
  a byte of it. A truncated, stale, or empty log passes every host
  pin — the lane's core evidence is unpinned. Fix shape: the pin file
  `read_anchor`s the log and asserts it carries `spawned bye pid=`,
  `wait pid=… exited code=7`, `run nosuchprobe: no-such-program`,
  and all seven `  pid N live <name>` rows.
* **n-TS2-1 (n)** — `PROBE_RUN_EXIT_MARKER="wait pid=| exited code=7"`
  splits a single atomic `con_write` into two fragments (no splice
  tolerance gained — the write is already atomic) and does not bind
  the wait pid to the spawned pid: a `wait pid=N running`/`lapsed`/
  `faulted` verdict plus any later ` exited code=7` line satisfies it
  cross-line. Still requires a real code-7 verdict to land; marker
  precision only.
* **n-TS2-2 (n)** — `PROBE_BOGUS_MARKER="run |nosuchprobe|: |
  no-such-program"` is presence-fragment matching: `nosuchprobe` can
  come from the command echo, `: ` from any later colon-space line
  (including the transient `pm: door absent or epoch busy`), and
  `no-such-program` from a *different* run's refusal line (e.g.
  `run bye: no-such-program` when bye's member-resolve broke). A true
  bogus-leg false-answer requires the run leg to fail independently
  (the stray `no-such-program` can only come from another refused
  run), so the verdict still cannot pass — precision nit.
* **n-TS2-3 (n)** — `probe_ps_rows_answered` is a ≥7 lower bound, not
  an exact census: an extra `live` row (a pm self-row regression, a
  dead domain mis-recorded live, or a live `bye` during a re-asked
  pull) passes silently. The row regex anchors the tail only —
  leading splice bytes on the row's line are tolerated (the row
  content itself is still proved present).
* **n-TS2-4 (n)** — TCG-timing residual: the exit leg requires `bye`
  to die inside `spawn_wait`'s in-guest `SPAWN_WAIT_POLLS` repoll
  bound; on a slower TCG host every retry prints
  `wait pid=N running`/`lapsed` → fail-loud `run-exit` (bands cap at
  4 → a late pool refusal also fails loud). Retries spawn a fresh pid
  rather than re-poll the original, so recovery is probabilistic —
  bounded flake posture, and the committed run shows the bound holds
  on the reference box.
