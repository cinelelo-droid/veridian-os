# g22-r2-corr-rev-1 — adversarial review of the g22-r2-corr corrective

Review lane `g22-r2-corr-rev-1` (branch `rev/g22-r2-corr`), base merge
`f42e3533` on `hoplite/parion-f1e092d0`. Read-only on source — the only
edits are this lane's pin file, the lib.rs/ledger END entries, and
equal-or-greater re-aims of pins tripped by those END entries.

**VERDICT: REVISE — 0 critical / 1 major / 2 minor / 1 nit.**

## Verdict summary (verbatim for the ledger row)

> the adversarial review of the r2 corrective at f42e3533: verdict REVISE —
> **0c/1M/2m/1n**: **R-G22-R2-REV-1-1 (M)** `eval` mints ungated verbs inside
> `script|` — `script_head_class` names no `eval` (ReadOnly), `cmd_eval`
> re-enters `dispatch_line` on the joined args with NO census, and the
> REV-1-1 SCRIPT_CAP re-gate refuses Interactive mints only — `eval rm`,
> `eval 'source tmp:f'`, `eval 'rm;ls'`, `xargs eval …`, `eval echo hi $x`
> (`>`-mint behind the join) all run mutation verbs with zero consent;
> the corrective's own pin at r_g22_r2_corr.rs:342 asserts the shape
> ReadOnly under "inner dispatch refuses" — false, enshrining the hole.
> **R-G22-R2-REV-1-2 (m)** `run_line_gate`'s depth≠0 `history` arm kept
> the space-only trim REV-1-2 replaced in `script_stage_class` —
> `$(history -c\t)` inside `[[tool:run]]` admits what dispatch `trim()`
> fires as `-c`. **R-G22-R2-REV-1-3 (m)** the run gate admits
> `$(echo $x)`-shaped tails inside spans — no `>`-mint arm at either
> depth; var-carried `>` mints into `u14_write_gate` inside a consented
> line (the channel `tail_dollar_sourced` guards script-side only).
> **R-G22-R2-REV-1-4 (n)** positional `$N`/`$@`/`$*`/`$#` ReadOnly is
> safe by reachability (frames arm only via Mutating `source` rows), not
> by the doc's "fixed splice" claim — class right, reason wrong. Sound:
> the two-byte `$(` marker (no consumer reads one-byte semantics), the
> `-c` census/dispatch parity end-to-end incl. NUL/invalid-UTF8,
> SCRIPT_CAP arming on every row path, the tool-run alphabet's
 immunity to minted heads.

## Findings

### R-G22-R2-REV-1-1 (MAJOR) — `eval` mints ungated verbs inside `script|`

- **Census**: `script_head_class` (shared/src/assist_toolcall.rs:2582-2601)
  names Mutating = TOOL_RUN_VERBS ∪ {run,kill,source,.} and Interactive =
  {edit,ed,ask,tool,toolrep,toolseq} — `eval` is in NEITHER → every
  `eval …` stage is ReadOnly. `script_stage_class` recurses `xargs`'s
  inner head — `xargs eval rm tmp:v` is ReadOnly the same way.
- **Exec**: `dispatch` arms `"eval" => cmd_eval` (shell/src/main.rs:10987);
  `cmd_eval` (12984-13025) joins `arg.split(' ')` into `joined` and calls
  `dispatch_line(con, &joined[..jlen])` at 13022 — **no census, no
  gate**. The only post-expansion head check anywhere is
  `if unsafe { SCRIPT_CAP } && tc::script_head_class(name) ==
  tc::ScriptClass::Interactive` (10882) — `ScriptClass::Mutating` does
  not appear in shell/src/main.rs at all.
- **Hole shapes** (all censused ReadOnly, all dispatching):
  - `script|eval rm tmp:v|` → `rm` runs — no consent.
  - `script|eval 'source tmp:f'|` → `u26_run_file` runs arbitrary rows.
  - `script|eval 'rm;ls'|` → eval joins, `dispatch_line` splits `;`,
    `rm` stage runs.
  - `script|xargs eval rm tmp:v|` — `xargs`'s stage-class recursion
    lands `eval` ReadOnly; `cmd_xargs` calls `dispatch` (13453) which
    hits the eval arm.
  - `script|if eval rm tmp:v; then ls; fi|` / `while …; do eval rm
    tmp:v; done` / `case a in a) eval rm tmp:v;; esac` — eval mints
    inside construct rests and case arms.
  - `script|eval echo hi $x|` — a SECOND hole inside the hole: the
    eval join drops `$x` into `echo`'s post-strip arg scan; file bytes
    containing `>` mint a `u14_write_gate` write that NEITHER the
    echo-tail rule (eval's head isn't echo) NOR the re-gate sees.
  - `script|eval edit|` → refused `script: interactive` mid-run — the
    ONLY class the re-gate covers; `eval rm` runs.
- **Contract violation**: the union census's invariant is "ReadOnly ⇒
  the rows mint no mutation verb." `eval` is a mint verb that produces
  a second dispatch line — ReadOnly is wrong for it structurally (like
  `source`, which IS in the Mutating table for exactly this reason).
- **The pin enshrines it**: r_g22_r2_corr.rs:342 asserts
  `("eval rm tmp:v", "eval head — inner dispatch refuses")` →
  ReadOnly — the label claims inner dispatch REFUSES; it RUNS. The
  pin is correct as current-truth but its comment is false and the
  sanctioned ReadOnly class is the hole itself.
- **History**: g22-r1-corr-rev-1 (84a9731e) listed eval among "dead
  verbs" — correct then (u31 merged `eval` AFTER that review's base;
  `git merge-base --is-ancestor d47a53dc f42e3533` = true — u31's live
  `eval` arm was in the tree before g22-r2-corr was written). The
  corrective swept the post-merge surface on every axis EXCEPT the
  dispatch verb table's recursion class.
- **Suggested fix direction** (for the corrective lane, not this one):
  `eval` belongs in the Mutating head table (it mints a dispatch line —
  the same reason `source`/`.` sit there); optionally join `eval`-shaped
  inner heads in `run_subst_verb_ok`'s exclusion list too, so
  `$(eval …)` inside a run span refuses rather than free-dispatching
  (today `eval` ∉ run alphabet → refuses by non-membership — keep it).

### R-G22-R2-REV-1-2 (minor) — run-side `history` arm kept space-trim

- `run_line_gate` (assist_toolcall.rs:2017-2029), inside the depth≠0
  subst census, still does `rest.iter().position(|&b| b != b' ')` +
  `while arg.last() == Some(&b' ')` — space-only strip — then
  `arg == b"-c" || arg.contains(&b'>')` refuses.
- REV-1-2 replaced the script-side arm with
  `core::str::from_utf8(tail).unwrap_or("").trim() == "-c"` — dispatch
  parity — but the sibling arm inside the RUN census keeps the old
  shape.
- `[[tool:run|ls $(history -c\t)]]`: inner `history -c\t` at depth 1 →
  arg `-c\t` ≠ `-c`, no `>` → admitted → consent shows `ls` +
  `$(history -c\t)` → exec `history -c\t` → `arg.unwrap_or("").trim()`
  → `-c` → clears the ring inside the consented span.
- `\t` survives the tag window (`find_tag` only bounds `]]` position,
  byte-unrestricted) — reachable today, unlike the script-side variant
  which was dead-on-arrival via the bad-byte arm. Severity stays minor
  because the line rides `[[tool:run]]`'s y/n consent — the deception
  is in what the consent shows, not in skipping consent.
- Same shape via `$(history -c\u{b})`, `$(history -c\u{a0})` (UTF-8
  tail — `from_utf8` on the dispatch arg succeeds; `trim()` covers
  NBSP).
- Fix direction: replicate the `from_utf8(tail).unwrap_or("").trim()`
  arm in `run_line_gate`'s history arm — the same verbatim parity the
  corrective established.

### R-G22-R2-REV-1-3 (minor) — run gate has no echo/history `>`-mint tail arm

- `run_subst_verb_ok` (1802-1809) admits `echo` + TOOL_VERBS inside
  `$( )` with a NAME-ONLY check — no tail rule at either depth.
- `[[tool:run|ls $(echo $x)]]`: inner `echo $x` → admitted → consent
  shows `ls` + a substitution → exec → `$(echo $x)` → dispatch_line →
  `echo` arm → post-expansion arg `a>b` (var content from a prior
  consented call, e.g. `script|x=$(cat tmp:f)|` which IS ReadOnly) →
  `arg.find('>')` → `u14_write_gate` writes `b`. The consent displayed
  an `ls` reading a capture — the write is invisible.
- Asymmetry pinned live: `ls $(echo 'a>b')` refuses (raw `>` is
  quote-blind at depth≠0, assist_toolcall.rs:1872) — the byte-level
  `>` scan can't see the expansion-carried byte. Exactly the class
  `tail_dollar_sourced` guards script-side (`(head == echo ||
  history) && tail_dollar_sourced(tail)`); the run census never grew
  a sibling.
- Var contents don't have to come from a `$(cat)` — `x=a>b` can't ride
  (the `>` byte refuses at depth 0 verbatim-copy), but `x=$(cat tmp:f)`
  inside a `script|` row IS assign-only → ReadOnly → ungated → then the
  run-line span mints the `>`.
- Severity minor: consent does show `$(echo $x)` — the mutation class
  is real but the line is inside a gate, unlike finding 1's ungated
  `script|`.
- Fix direction: a `run_subst_verb_ok`-adjacent tail scan — inside
  `$( )`, an `echo`/`history` stage whose tail carries a `$`-sourced
  form (same alphabet as `tail_dollar_sourced`) refuses or re-gates.

### R-G22-R2-REV-1-4 (nit) — positional forms: right class, wrong reason

- The corrective's narrative calls `$$`/`$?`/`$5`/`$-` "fixed splices
  that can't mint `>`". `$$`/`$?`/`$-` are; `$5` (and `$@`/`$*`/`$#`)
  are NOT — `u32_pos`/`u32_pos_joined`/`u32_pos_count`
  (shell/src/main.rs:11458-11540) read the innermost live `source`
  frame's caller-controlled args (`u32_pos_install` at 11144).
- The class is still correct TODAY by reachability: `u32_frame()`
  returns `None` unless `SOURCE_DEPTH > 0`, and the only frame-armer
  (`u26_run_file` ← `cmd_source` ← `source`/`.`) is Mutating at every
  census — inside `script|` a `source` row gates the whole line before
  any positional-bearing tail can dispatch.
- Worth documenting because the reason travels: if a positional frame
  ever goes live under a ReadOnly-classed row (an `eval`/`$( )` path
  that arms a frame — currently `eval` can't source, but see
  R-G22-R2-REV-1-1's `eval 'source tmp:f'` — which WOULD arm a frame
  ungated), `echo $1`/`echo $@` mint `>` at ReadOnly. The eval hole
  already makes `eval 'source tmp:f'` reachable — so this nit is
  partially live through the major finding's path.

## Verified-sound axes (evidence)

- **Two-byte `$(` marker**: BOTH arms (quoted 2255-2301, unquoted
  2320-2345) write `nbuf[nlen]=b'$'` then `nbuf[nlen]=b'('` +
  `last_b=b'('`. `SCRIPT_BYTES_MAX = TOOL_RUN_LINE_MAX - 7 = 79` <
  `nbuf[86]` → a row can never split the marker pair (nlen ≤ 79 before
  either write). Consumers — `head.contains(&b'$')` (stage-class `$`
  head gate), `tail_dollar_sourced` (any `$`+sourced-byte pair incl.
  the `$(` marker), assign-word `=` scan, `case`/`)` re-entry — all
  read `(` as an inert byte; no reader interprets a lone `$` as a span
  marker anymore, and none misreads `(` (it can't begin a head —
  `(` ∉ verb alphabet; can't name-tail — not name-start).
- **`-c` parity end-to-end**: census
  `core::str::from_utf8(tail).unwrap_or("").trim() == "-c"` ≡ dispatch
  `arg.unwrap_or("").trim() == "-c"` on the same post-quote-strip text;
  NUL/invalid-UTF8 tails → `unwrap_or("")` ≠ `-c` census-side AND
  `from_utf8`-err → `non-utf8 input dropped` dispatch-side — both
  resolve non-match; the bad-byte arm (0x20..=0x7e) refuses
  non-printables outright in `exec_script` — dead-row cover verified.
- **SCRIPT_CAP arming**: `exec_script` arms `SCRIPT_CAP = true` before
  the row loop and disarms unconditionally at exit (9885) — no early
  return path exists between (each failure arm `continue`s). Every row
  path reaches `dispatch` under the cap: `u26_dispatch_row` →
  `dispatch_line` → segments → `dispatch` → the guard. Nested shapes —
  `source` (re-enters rows through `u26_run_file` while still armed),
  `$( )` capture (dispatch_line nested), `eval` (dispatch_line),
  `xargs` (dispatch), `case`/pipe recursion — all dispatch while the
  cap is armed; `eval edit` verified refused mid-run. Stale-arm is
  impossible: arm/disarm bracket the loop body with no escape. The
  tool-run `$( )` path doesn't need the re-gate: minted heads refuse
  by union non-membership (`$(eval rm)` can't head a run span —
  `run_subst_verb_ok` admits only TOOL_VERBS∪echo minus
  write/lookup/mem/edit/script — `eval`/`rm`/`source` refuse by name).
- **Pin vacuity**: r_g22_r2_corr.rs pins are live — the Mutating/
  Interactive tuple lists flip if the two-byte marker, the narrowed
  alphabet, or the guard delete (e.g. `nbuf[nlen]=b'('` count pins
  ×2; `trim()=="-c"` needle; the guard's site-order assert). The one
  pin that would stay green on deletion of the covered mechanism is
  the ReadOnly tuple `"eval rm tmp:v"` — green under BOTH the buggy
  class and a dead-eval world — documented as REV-1-1's enshrinement.

## Re-aims applied (equal-or-greater, `// Re-aim (g22-r2-corr-rev-1)`)

- lib.rs END mod + END ledger row trip the last-mod/last-row disjunction
  set — each admits `pub mod r_g22_r2_corr_rev1;` /
  `| g22-r2-corr-rev-1 |` as an additional disjunct (strength holds —
  the whitelist is closed-world, one more named member).
- 14 `const SUCCESSORS: [&str; N]` decls + `LAST_OK [&str; N]` get the
  member + N+1 (they whitelist mods-after-anchor; my mod must be
  admitted).
- r_g22_r2_corr.rs own-mod `assert_eq!` → `assert!` disjunction
  admitting the review mod at END.
- Zero kernel/src bytes touched; recount pinned at (246, 147854, 570,
  135).
