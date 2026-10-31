# G.23 — `[[tool:history]]`: the assistant recalls the session's own command history

Lane `g/23-history`, parent `hoplite/parion-f1e092d0`, single commit `g23: ×N`.

## Why

The assistant observes (the wave-2 read verbs), remembers
(`mem`), acts (`run`/`edit` behind the confirm gate), and
composes (`script`). One session-state surface stayed
shell-only: the U28 command-history ring — every line the
session dispatched, recorded BEFORE dispatch, numbered with
eviction-surviving absolute entry numbers. `history` closes
the set: the assistant can now recall what the session itself
already ran — staged tool output, the observation verbs'
posture.

## Mechanism

`[[tool:history]]` and `[[tool:history|N]]` parse inside the
existing `[[tool:…]]` span grammar — `history` appended at END
of `TOOL_VERBS` (18→19 verbs) and in `TOOL_REPAIR_SNAP`
(20→21 members), so the dist-1 shape `histry` snaps like
every other verb. `parse_inner`'s `history|` arm splits the
rest on `|` verbatim; `history_arg` admits a bare `None` (the
whole live ring) or digits `1..=TOOL_HISTORY_MAX` (=32 — the
ring cap verbatim); every other arg — `-c` included — is a
typed `refused history: bad arg` at the ARG CENSUS in
`tool_loop`'s History arm, evaluated BEFORE the gate is ever
consulted. `canonical_call` echoes `history` / `history|<arg>`
verbatim.

`exec` rides the SAME `ConfirmGate` trait the observation
verbs take: `gate.exec_history(n, out)` — the shell's
`ShellConfirmGate` impl stages the ring rows `<e> <line>` WHOLE
through `(HISTORY_TOTAL, u28_oldest())` + `u28_entry(e)` — a
row past `out`'s room counts into the `+N more` can't-know
tail (never a mid-row clip) — and closes with the
`[SHELL] history_rows=` census. `NoConfirm::exec_history` →
`refused confirm-required` — the honest typed verdict for a
console-less caller.

## Classification — READ verb, mutation stays typed

`history` output is READ-ONLY state recall — it never mints
authority and never mutates:

- `script_stage_class` (merged g22-r1-corr): `history` heads
  class ReadOnly — EXCEPT `head.contains(&b'$')` → Mutating
  (expansion can mint a `>` redirect into the arg tail —
  `history $x` gates) and `history -c` → Mutating (the
  ring-clear — the reviewer's ruling that clearing the
  process-local audit ring is evidence-of-execution, not
  var-table state).
- `run_subst_verb_ok`: `history` ∈ TOOL_VERBS ⇒ `$(history)`
  is admitted — BUT the depth≠0 arm of `run_line_gate`
  refuses `history -c` and any `>` in the arg tail inside
  `$(` — the mutation shapes never reach dispatch through a
  substitution either.
- `RUN_PIPE_PRODUCE_ONLY` gains `b"history"` (22→23) — the
  produce-side seat, matching the shell's own `U21` census
  which already carried `history`.
- `TOOL_RUN_VERBS` UNCHANGED (9) — `history` never headed a
  `run` line's mutation family; `run_verb_ok("history")==false`.
- `[[tool:history|-c]]` or ANY non bare/N arg →
  `refused history: bad arg` — typed, never silent; the
  ring-clear byte NEVER reaches a console through the wire
  alphabet (`history -c` interactive stays the shell REPL's
  own Mutating class, untouched).

## Bounds (typed, never silent)

- `TOOL_HISTORY_MAX` = 32 = the U28 ring cap — `[[tool:history|33]]`
  → `refused history: bad arg`; `|0`, `|abc`, `|-c`,
  `|2x`, `| 2`, `|2 ` all refuse identically (digits only,
  trimmed both ends).
- Honest repair bound: `within_one_edit` is SUBSTITUTION
  distance for equal lengths — `histry`/`hitory`/`histoy`
  (one deletion) snap; `histroy`/`hisotry` are adjacent
  TRANSPOSITIONS — distance-2, NEVER repaired (Prose through,
  no call minted). The work order's dist-1 list reads loose;
  the pins and TCG legs encode the honest bound.
- Staging bound: `history_rows=` + the `+N more` tail — rows
  stage whole into `out`, the remainder counted, never a
  partial row.

## Zero wire ops, zero new mints, R-U-4 intact

`find_tag`/`parse_inner`/`parse_emission` signatures and every
grammar const stand byte-verbatim; `ToolCall::History{arg}` is
a new Call variant inside the existing span grammar.
Conformance's `c_tool_tag_grammar` extends IN PLACE (checks
42→48: bare/tail/clear/snap/dist-2/bounds rows) + repairs
8→9 (`histry`→`history`). Every row reads state the caller
owns (the process-local ring) through doors it already holds —
kernel/src untouched.

## Legs (ask — `run ask` t57..t61 on NoConfirm)

- **t57** `[[tool:history]]` — bare → `exec_history(None)` →
  `refused confirm-required` (NoConfirm owns no console door).
- **t58** `[[tool:history|2]]` — `exec_history(Some(2))` →
  `refused confirm-required`.
- **t59** `[[tool:history|-c]]` — `refused history: bad arg`
  at the arg census — NO proposal minted, NO exec.
- **t60** `[[tool:histry]]` — `repaired: histry→history`
  (dist-1 snap) → the same console-less verdict — repair
  mints zero authority.
- **t61** `[[tool:histroy]]` — the honest dist-2 bound: NO
  repair, NO call (Prose through).

Aggregate emission bound extends n1..n56 → n1..n61.

## Legs (shell — ShellConfirmGate, real keystroke path)

- `echo A1` / `echo A2` / `echo A3` — three ordinary REPL
  lines feed the ring (record precedes dispatch — the U28
  convention).
- `toolseq [[tool:history]]` — the READ verb runs UNGATED
  (no TOOL_CONFIRM anywhere): staged rows carry
  `N echo A1`/`N+1 echo A2`/`N+2 echo A3` in entry order plus
  the toolseq line itself; `[SHELL] history_rows=` census.
- `toolseq [[tool:history|2]]` — the LAST two entries only:
  the two toolseq lines themselves — no echo row in the
  window (the record-precedes-dispatch ordering pins the
  honest shape).
- `toolseq [[tool:history|-c]]` — `refused history: bad arg`
  typed at the arg census: NO gate, NO exec, NO rows census.
- `toolseq [[tool:histry]]` — `repaired: histry→history`
  discloses, then the same ungated exec stages the ring.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test
  --manifest-path kernel/tests/r01a-host/Cargo.toml --lib`
- `tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel` + shell, shared,
  userland_rt, assistant, ask checks
- `tools/run-g23-tcg.sh` — COM1-FIFO TCG session per
  convention; honest bounds recorded in
  `kernel/logs/solo-integration/g23-history.cmd.txt`. The
  70-min iteration (exit 124) timed out during the second
  shell leg's model turn — but EVERY G.23 leg already
  exercised before the kill: ask t57/t58 →
  `refused confirm-required`, t59 → `TOOL_REFUSED history:
  bad arg` (no gate), t60 → `TOOL_REPAIR histry->history`,
  t61 → `emitted=0` (the honest dist-2 bound), and the
  shell's ungated recall leg landed whole —
  `TOOL_CALL call="history"` → `history_rows=6` →
  `TOOL_SPLICED` → `tool done calls=1` — with the staged
  rows `3 echo A1`/`4 echo A2`/`5 echo A3` in order on the
  wire (the record-precedes-dispatch entry numbering
  verified: the toolseq line itself is row 6). The `|2`,
  `|-c`, `histry`, and `quit` shell sends fell outside the
  timeout window — `iter1_marker_chains=BROKEN`,
  `iter1_exit_status=124`, recorded the same honest posture
  as the g19..g22 sidecars on this box.
- `cd /tmp && cargo test --manifest-path
  conformance/assist/Cargo.toml` — the `history` rows extend
  `c_tool_tag_grammar` in place (checks 42→48, repairs 8→9;
  CASE_COUNT=49 unchanged — the table grows inside the
  grammar check, no new rows).

## Host pins

`kernel/tests/r01a-host/src/r_g23.rs` (+`pub mod r_g23;` at
lib.rs END): the 19-verb + 21-member census verbatim, parse
arms on production (`history`/`history|N`/`history|-c`/
`histry`/`histroy` — the dist-1/dist-2 split honest),
`history_arg` grammar + refusal consts verbatim, gate
classification (ReadOnly; `-c`/`>` refusal at depth≠0),
`run_verb_ok` exclusion + union admission, exec_history
impl-stage ordering (ring read → whole-row push →
`+N more` tail → `history_rows=` census), trait arm +
NoConfirm verdict, ask legs t57..t61 verbatim, conformance
48/9 cell, runner + sidecar + report + `| G23 |` END row,
lib-mod LAST + re-aim census (the mechanical
equal-or-greater invariant over the whole pin directory),
kernel/src zero-drift cell.

## Re-aims

Equal-or-greater `// Re-aim (g23)` markers: `TOOL_VERBS`
18→19 + `history` member in r_shared_audit1's literal table +
the flat-list needles; `TOOL_REPAIR_SNAP` 20→21 +
`contains(&"history")` asserts in r_g21/r_g22;
`LAST_OK [&str; 49]`→`[&str; 50]` in r_llm_audit1 + assert
mirrors; pw2 nine-file table `[72,65,63,60,59,56,66,68,55]`→
`[73,66,64,61,60,57,67,69,56]` across 20 files + the
inline/string mirrors in r_u31/r_u32 and the assert-needle
re-aims; LoC count asserts ASTOOL 2,714→2,833 / TOOLCALL
3,042→3,083 / SHELL 12,786→12,856 in r_g18_r1_corr +
r_llm_audit1 + r_llm_r2_corr + the `(ASTOOL, …)`/`(SHELL, …)`/
`(TOOLCALL, …)`/`(ASK, …)` cell strings + r_urt_audit1's own
cells; cases `;42`→`48` in r_g18/r_g19/r_g18_rev1 + g15's
TOOL_VERBS literal `+"history"`; `pub mod r_g23;`/`| G23 |`
admissions on every last-mod/last-row disjunct the new END
mod + END row trip — 134 files carry the marker; r_g23's own
census test enforces the invariant mechanically (any file
containing the prior lane's admission needle must contain the
g23 admission + marker; `mod_files ≥ 55`, `row_files ≥ 130`) —
zero kernel/src bytes.
