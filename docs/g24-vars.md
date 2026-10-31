# G.24 — `[[tool:vars]]`: the assistant reads the session's own SHELL_VAR table

Lane `g/24-vars`, parent `hoplite/parion-f1e092d0`, single commit `g24: ×N`.

## Why

The assistant observes (the wave-2 read verbs), remembers
(`mem`), acts (`run`/`edit` behind the confirm gate),
composes (`script`), and recalls (`history`). One
session-state surface stayed shell-only: the U19 variable
table — `export`/`set`/`env`/`unset` and the `$NAME`/`${NAME}`/
`$?`/`$$` expansion state the session's own lines carry.
`vars` closes the set: the assistant can now read the
session's live variable state — staged tool output, the
observation verbs' posture (the personal-assistant pillar:
the assistant sees the session's live state, not just file
bytes and history).

## Mechanism

`[[tool:vars]]`, `[[tool:vars|N]]`, and `[[tool:vars|NAME]]`
parse inside the existing `[[tool:…]]` span grammar — `vars`
appended at END of `TOOL_VERBS` (19→20 verbs) and in
`TOOL_REPAIR_SNAP` (21→22 members), so the dist-1 shapes
`var`/`vrs`/`vas`/`ars` snap like every other verb.
`parse_inner`'s `vars|` arm splits the rest on `|` verbatim;
`vars_arg` admits a bare `None` (the whole live table),
digits `1..=TOOL_VARS_MAX` (=16 — the `SHELL_VARS_MAX` cap
verbatim, derived not duplicated) as `VarsSel::Count(n)` — the
FIRST n live entries — or a u19-alphabet name ≤
`TOOL_VARS_NAME_MAX` (=24) as `VarsSel::Name` (the single var
by name; a miss stages the typed empty read — zero rows,
never a refusal). Every other arg — `0`, over-cap, empty,
`-`-flags, non-name, over-long — is a typed `refused vars:
bad arg` at the ARG CENSUS in `tool_loop`'s Vars arm,
evaluated BEFORE the gate is ever consulted.
`canonical_call` echoes `vars` / `vars|<arg>` verbatim.

`exec` rides the SAME `ConfirmGate` trait the observation
verbs take: `gate.exec_vars(sel, out)` — the shell's
`ShellConfirmGate` impl stages the var rows `NAME=VAL` WHOLE
through the var table's own dense-prefix slot iteration
(`SHELL_VAR_NAMES`/`SHELL_VAR_VALS`/`SHELL_VAR_NLENS`/
`SHELL_VAR_VLENS`, insertion order — the same walk
`u19_list` takes; slots never fragment: survivors shift on
`unset`) — a row past `out`'s room counts into the `+N more`
can't-know tail (never a mid-row clip) — and closes with the
`[SHELL] vars_rows=` census. `NoConfirm::exec_vars` →
`refused confirm-required` — the honest typed verdict for a
console-less caller.

## Classification — READ verb, writes stay REPL-side

`vars` output is READ-ONLY session state — it never mints
authority and never mutates:

- `script_stage_class` / `script_gate`: a `vars` line heads
  class ReadOnly (the head-class default — `vars` is not a
  mutating builtin; the table's writes `export`/`set`/`env`/
  `unset` stay REPL-side, never a tool arm).
- `run_subst_verb_ok` / `run_line_gate`: `vars` joins the
  exclusion class `lookup`/`mem`/`edit`/`script` already own —
  a tool-tag verb carrying no dispatch arm (`unknown command`
  inside a capture), so `$(vars)` refuses at the `$(`-inner
  census and a `vars` segment refuses at depth-0 alike; a
  pipe stage refuses it likewise (`vars` sits in no
  produce-side seat — the tool tag stages rows, not the REPL
  word).
- `TOOL_RUN_VERBS` UNCHANGED (10) — `vars` never headed a
  `run` line's mutation family; `run_verb_ok("vars")==false`.
- `[[tool:vars|-z]]` or ANY non-count/non-name arg →
  `refused vars: bad arg` — typed, never silent; the arg
  census owns the verdict BEFORE any gate (no keystroke, no
  minted authority).

## Bounds (typed, never silent)

- `TOOL_VARS_MAX` = 16 = the `SHELL_VARS_MAX` cap —
  `[[tool:vars|17]]` → `refused vars: bad arg`; `|0`, `|abc`,
  `|-z`, `|2x`, `|2 x`, `|`, a 25-char name all refuse
  identically (digits-only counts in `1..=16`, the
  `[A-Za-z_][A-Za-z0-9_]*` name alphabet ≤ `TOOL_VARS_NAME_MAX`
  =24 — the grammars are disjoint by construction: a name
  never starts a digit, so the census judges counts first).
- Honest repair bound: `within_one_edit` is ins/del/sub
  distance ≤1 — `var`/`vrs`/`vas`/`ars` (one deletion or
  substitution) snap; `vras`/`vasr`/`avrs` are adjacent
  TRANSPOSITIONS — distance-2, NEVER repaired (Prose through,
  no call minted). The work order's `vras`-repaired leg was
  the same loose read the G.23 order made of `histroy`; the
  ladder's honest reach owns the truth — `var` is the snap
  leg, `vras` the honest bound leg.
- Staging bound: `vars_rows=` + the `+N more` tail — rows
  stage whole into `out`, the remainder counted, never a
  partial row. A `|NAME` miss is a typed EMPTY read
  (`vars_rows=0`) — absence is data, never a refusal.

## Zero wire ops, zero new mints, R-U-4 intact

`find_tag`/`parse_inner`/`parse_emission` signatures and every
grammar const stand byte-verbatim; `ToolCall::Vars{arg}` is a
new Call variant inside the existing span grammar.
Conformance's `c_tool_tag_grammar` extends IN PLACE (checks
48→55: bare/count/name/flag/empty/prefix/prose rows) +
repairs 9→10 (`var`→`vars`) + the `vras`/`vasr`/`avrs`
distance-2 refusals; `c_tool_bounds` gains the
`TOOL_VARS_*` const census + the `vars_arg` verdict table.
Every row reads state the caller owns (the process-local var
table) through doors it already holds — kernel/src untouched.

## Legs (ask — `run ask` t62..t67 on NoConfirm)

- **t62** `[[tool:vars]]` — bare → `exec_vars(None)` →
  `refused confirm-required` (NoConfirm owns no console door).
- **t63** `[[tool:vars|3]]` — `exec_vars(Some(Count(3)))` →
  `refused confirm-required`.
- **t64** `[[tool:vars|X]]` — `exec_vars(Some(Name("X")))` →
  `refused confirm-required`.
- **t65** `[[tool:vars|-z]]` — `refused vars: bad arg` at
  the arg census — NO proposal minted, NO exec.
- **t66** `[[tool:var]]` — `repaired: var→vars` (dist-1
  snap) → the same console-less verdict — repair mints zero
  authority.
- **t67** `[[tool:vras]]` — the honest dist-2 bound: NO
  repair, NO call (Prose through).

Aggregate emission bound extends n1..n61 → n1..n67.

## Legs (shell — ShellConfirmGate, real keystroke path)

- `export X=1` — an ordinary REPL line feeds the U19 var
  table (the dense prefix's first live slot).
- `toolseq [[tool:vars]]` — the READ verb runs UNGATED (no
  TOOL_CONFIRM anywhere): the staged `NAME=VAL` rows carry
  `X=1`; `[SHELL] vars_rows=` census closes the leg.
- `toolseq [[tool:vars|X]]` — the name filter stages the
  single `X=1` row only — `vars_rows=1`.
- `toolseq [[tool:vars|zzz]]` — the name-filter miss stages
  the typed empty read — `vars_rows=0`, never a refusal.
- `toolseq [[tool:vars|-z]]` — `refused vars: bad arg`
  typed at the arg census: NO gate, NO exec, NO rows census.
- `toolseq [[tool:var]]` — `repaired: var→vars` discloses,
  then the same ungated exec stages the table.
- `toolseq [[tool:vras]]` — the honest dist-2 bound: NO
  repair mark, NO call, NO splice (a prose round —
  `tool done calls=0`).
- `quit` — honest close.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test
  --manifest-path kernel/tests/r01a-host/Cargo.toml --lib`
- `tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel` + `cargo build --release
  -p shell --target x86_64-unknown-none`
- `tools/run-g24-tcg.sh` — COM1-FIFO TCG session per
  convention; honest bounds recorded in
  `kernel/logs/solo-integration/g24_vars.cmd.txt`.
- `cd /tmp && cargo test --manifest-path
  conformance/assist/Cargo.toml` — the `vars` rows extend
  `c_tool_tag_grammar` in place (checks 48→55, repairs 9→10;
  CASE_COUNT=49 unchanged — the table grows inside the
  grammar check, no new rows).

## Host pins

`kernel/tests/r01a-host/src/r_g24.rs` (+`pub mod r_g24;` at
lib.rs END): the 20-verb + 22-member census verbatim, parse
arms on production (`vars`/`vars|N`/`vars|NAME`/`vars|-z`/
`var`/`vras` — the dist-1/dist-2 split honest), `vars_arg`
grammar + refusal consts verbatim, gate classification
(ReadOnly; the `$(`-inner + depth-0 exclusion class),
`run_verb_ok` exclusion + pipe-stage refusal, exec_vars
impl-stage ordering (table read → whole-row push →
`+N more` tail → `vars_rows=` census), trait arm +
NoConfirm verdict, ask legs t62..t67 verbatim, conformance
55/10 cell, runner + sidecar + report + `| G24 |` END row,
lib-mod LAST + re-aim census (the mechanical
equal-or-greater invariant over the whole pin directory),
kernel/src zero-drift cell.

## Re-aims

Equal-or-greater `// Re-aim (g24)` markers: `TOOL_VERBS`
19→20 + `vars` member in r_shared_audit1's literal table +
the flat needles + `pubconst` pins; `TOOL_REPAIR_SNAP`
21→22 + `contains(&"vars")` asserts; `LAST_OK [&str; 53]`→
`[&str; 54]` in r_llm_audit1 + assert mirrors; pw2
nine-file table `[76,69,67,64,63,60,70,72,59]`→
`[77,70,68,65,64,61,71,73,60]` + string mirrors +
`(file,n)` cells re-derived to the bumped decls; LoC count
asserts ASTOOL 2,898→3,033 / TOOLCALL 3,083→3,122 /
SHELL 13,561→13,648 in r_g18_r1_corr + r_llm_audit1 +
r_llm_r2_corr + r_urt_audit1 own cells + the r_u34 mirror;
cases `;48`→`;55` in r_g18/r_g19/r_g18_rev1 + TOOL_VERBS
literal `+"vars"`; `pub mod r_g24;`/`| G24 |` admissions on
every last-mod/last-row disjunct the new END mod + END row
trip; r_g24's own census test enforces the invariant
mechanically (any file containing the prior lanes' admission
needles must contain the g24 admission + marker;
`mod_files ≥ 67`, `row_files ≥ 156`) — zero kernel/src bytes.
