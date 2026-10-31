# G.27 — `[[tool:diff]]`: the assistant diffs two tmpfs FILES

Lane `g/27-diff`, parent `hoplite/parion-f1e092d0`, single commit `g27: ×N`.

## Why

The assistant observes (the wave-2 read verbs + `search`),
remembers (`mem`), acts (`run`/`edit` behind the confirm
gate), composes (`script`), recalls (`history`), and reads
the session's var table (`vars`). `search`/`edit` left one
verification gap: after staging an edit the model could only
re-read one side — nothing compared two files mid-turn.
`diff` closes the loop: a read-only bounded LINE-DIFF of two
tmpfs files — `-`/`+` rows with `=` context, typed bounds,
never a mutation — so the model can check an edit landed
instead of trusting the stage.

## Mechanism

`[[tool:diff|<a-scope>|<b-scope>]]` parses inside the
existing `[[tool:…]]` span grammar — `diff` appended at END
of `TOOL_VERBS` (22→23 verbs) and in `TOOL_REPAIR_SNAP`
(24→25 members), so the dist-1 insert shapes `diif`/`difff`/
`ddiff` snap like every other verb. `parse_inner`'s `diff|`
arm splits the `|`-rest ONCE at the first `|` (the
write/search pipe shape): a-scope = the first field, b-scope
= the remainder. A missing `|` or an empty inner stays
Prose — the grammar owns the SHAPE; value verdicts are the
exec arm's own n-G3-2 layering. `canonical_call` echoes
`diff|<a>|<b>` verbatim.

Scope: `tmp:<name>` only — the scope census runs BEFORE any
probe (the `edit` R-U-4 boundary verbatim). An empty field,
or `tmp:` carrying no name, mints `refused bad-scope`; any
scope outside `tmp:` mints `refused ns`. Each side reads its
leading `TOOL_WIN_MAX` window via `read_window`; a missing
file splices the search miss convention (`refused absent` /
`refused code=<n>`), never a crash.

`cmd_diff` (shell/src/main.rs) is console-coupled — its line
staging rides the SORT_LINES/SORT_LENS statics + the
u17_epoch/u17_stage_lines/u17_two_names wire labels — so the
SAME bounded semantics are re-implemented in
`exec_diff`/`stage_lines`/`diff_row` inside
userland_rt/src/toolcall.rs (documented — never a divergent
algorithm): `stage_lines` walks each window's lines into
offset/len tables bounded at `DIFF_LINES_MAX` = 256,
dropping a cut window's un-newlined trailing fragment;
`exec_diff` then walks both tables — equal lines emit `=
<line>` context, else the smallest `(di+dj) ≤
2*DIFF_SYNC_MAX` equal-pair resync drains `- <line>`/`+
<line>` rows, and a resync stalemate drains both remainders.
`diff_row` stages each row whole (leading ≤
`SEARCH_LINE_MAX`=48 bytes) inside `SEARCH_RESULT_MAX` = 384
≤ `TOOL_RESULT_MAX` and `TOOL_ROW_MAX` = 16; suppressed rows
count `+N more`; a `more_file` window cut or an unprobed
side is `+? more` can't-know; proven-equal windows land
`no diff` — the explicit empty read (never a refusal, never
minted on a can't-know tail).

`exec` is a DOOR verb: `exec_diff` sits under `exec()`'s own
fallthrough like `search`/`grep` — the verb runs REAL tmpfs
reads on BOTH `NoConfirm` and `ShellConfirmGate`, never a
proposal, never behind the gate (the `confirm-required`
catch-all sits AFTER the read arms in `exec`'s dispatch
order — a diff call never reaches it).

## Classification — READ verb, never a dispatchable builtin

`diff` output is READ-ONLY file content — it never mints
authority and never mutates:

- `script_stage_class` / `script_gate`: a `diff` line heads
  class ReadOnly (the head-class default — `diff` is not a
  mutating builtin).
- `run_subst_verb_ok` / `run_line_gate`: `diff` joins the
  exclusion class `search`/`lookup`/`mem`/`edit`/`script`/
  `vars` already own — a tool-tag verb carrying no dispatch
  arm, so `$(diff …)` refuses at the `$(`-inner census and a
  `diff` segment refuses at depth-0 alike; a pipe stage
  refuses it likewise.
- `TOOL_RUN_VERBS` UNCHANGED — `diff` never headed a `run`
  line's mutation family; `run_verb_ok("diff")==false`.
- `[[tool:diff|blk:x|tmp:a]]` → `refused ns`;
  `[[tool:diff|tmp:|tmp:a]]` → `refused bad-scope` —
  typed, never silent; the census owns each verdict BEFORE
  any gate or probe.

## Bounds (typed, never silent)

- `DIFF_LINES_MAX` = 256 — each side's staged line cap;
  a longer window stages the leading 256 and counts the
  rest can't-know.
- `DIFF_SYNC_MAX` = 16 — the resync bound: the smallest
  `(di+dj) ≤ 32` equal pair resyncs; a stalemate drains
  both remainders (the same bounded shape `cmd_diff`
  carries).
- `TOOL_WIN_MAX` = `D3_BULK_MAX` = 4096 — each side reads
  only its leading window; a `more_file` cut marks `+?
  more` (unprobed, never pretended-equal).
- `TOOL_ROW_MAX` = 16 / `SEARCH_RESULT_MAX` = 384 /
  `SEARCH_LINE_MAX` = 48 — the row/text/stage budgets;
  suppressed rows count `+N more`.
- Honest repair bound: `within_one_edit` is ins/del/sub
  distance ≤1 — `diif`/`difff`/`ddiff` snap; `dif`/`dff`
  TIE at distance-1 with `df` — the ladder's veto, no
  repair; `dfif`/`idff`/`fdif` are distance-2, NEVER
  repaired (Prose through, no call minted).
- `no diff` is the explicit empty read — equal files are
  data, never a refusal, and `no diff` is never emitted on
  an unprobed (`+? more`) tail.

## Zero wire ops, zero new mints, R-U-4 intact

`find_tag`/`parse_inner`/`parse_emission` signatures and
every grammar const stand byte-verbatim;
`ToolCall::Diff{a, b}` is a new Call variant inside the
existing span grammar. Conformance's `c_tool_tag_grammar`
extends IN PLACE (checks +repairs rows: pipe parse, prose
shapes, the `diif` snap row, the `dif`/`dff`/`dfif`/`idff`/
`fdif`/`ddif` refusals) + `c_tool_bounds` gains the
`DIFF_*` const census + canonical echo. Every window reads
bytes the caller's own vfs door already reaches —
kernel/src untouched.

## Legs (ask — `run ask` t84..t92 on NoConfirm)

- **t84** `[[tool:diff|tmp:assist_mem_notes|
  tmp:assist_mem_x]]` — the REAL exec → `- beep likes pie`
  then the fourteen `+ a` drain rows (t7's fixture pair);
  NO confirm-required anywhere in the window.
- **t85** `[[tool:diff|tmp:assist_mem_x|
  tmp:assist_mem_x]]` — proven-equal → `no diff` (the
  typed empty read, never a refusal).
- **t86** `[[tool:diff|tmp:assist_mem_notes|
  tmp:assist_mem_absent]]` — the missing b-side →
  `refused absent` (the search miss convention).
- **t87** `[[tool:diff|blk:x|tmp:assist_mem_x]]` —
  `refused ns` at the scope census — NO probe.
- **t88** `[[tool:diff|tmp:|tmp:assist_mem_x]]` —
  `refused bad-scope` at the scope census — `tmp:`
  carrying no name names no file.
- **t89** `[[tool:diif|tmp:assist_mem_x|
  tmp:assist_mem_x]]` — `repaired: diif→diff` (dist-1
  snap) → the same ungated exec — repair mints zero
  authority.
- **t90** `[[tool:dfif|tmp:assist_mem_x|
  tmp:assist_mem_x]]` — the honest dist-2 bound: NO
  repair, NO call (Prose through).
- **t91** `[[tool:run touch tmp:askpad ; diff
  tmp:assist_mem_x tmp:assist_mem_x]]` — a `diff`
  segment at depth-0 → `refused run: verb not allowed` —
  the dispatchability exclusion BEFORE any gate.
- **t92** `[[tool:run touch tmp:askpad $(diff
  tmp:assist_mem_x tmp:assist_mem_x)]]` — a `diff` inner
  head inside `$(…)` → the same refusal — the subst
  census's own exclusion.

Aggregate emission bound extends n1..n83 → n1..n92.

## Legs (shell — ShellConfirmGate, real keystroke path)

- `echo beep likes pie > tmp:g27a` + `echo apples and
  oranges > tmp:g27b` — ordinary REPL writes feed the
  fixture pair the diff legs read.
- `toolseq [[tool:diff|tmp:g27a|tmp:g27b]]` — the READ
  verb runs UNGATED (no TOOL_CONFIRM anywhere): `- beep
  likes pie` + `+ apples and oranges` land.
- `toolseq [[tool:diff|tmp:g27a|tmp:g27a]]` — the equal
  leg: `no diff`, never a refusal.
- `toolseq [[tool:diff|tmp:g27a|tmp:g27missing]]` — the
  missing b-side: `refused absent` typed, NO exec.
- `toolseq [[tool:diff|blk:x|tmp:g27a]]` — `refused ns`
  typed at the scope census: NO exec.
- `toolseq [[tool:diff|tmp:|tmp:g27a]]` — `refused
  bad-scope` typed at the scope census: NO gate, NO exec.
- `toolseq [[tool:diif|tmp:g27a|tmp:g27a]]` — `repaired:
  diif→diff` discloses, then the same ungated exec.
- `toolseq [[tool:dfif|tmp:g27a|tmp:g27a]]` — the honest
  dist-2 bound: NO repair mark, NO call, NO splice (a
  prose round — `tool done calls=0`).
- `quit` — honest close.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test
  --manifest-path kernel/tests/r01a-host/Cargo.toml --lib`
- `tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel`; `cargo check -p
  userland_rt -p ask -p assistant -p veridian-shared`
- `tools/run-g27-tcg.sh` — COM1-FIFO TCG session. Post-U-4
  the `[CONSOLE]`/`[SHELL]`/`[ASK]` SYS_PRINT channel is
  UART_HELD-ring-held once the console claims COM1, so the
  script rides the console wire itself: `veridian>` prompt
  census gates every send, `domains`' `live assistant` row
  + `toolseq '[[tool:vars]]'` probes gate door readiness,
  and the leg evidence is the sink-written `tool <call>
  ok|refused` acks plus `repaired: diif→diff` and the echo
  feed acknowledgements — the quoted `'`/`'` arg keeps `|`
  literal through the shell's pipe scanner. The guest parks
  rather than exits, so the iteration closes at the
  timeout (exit 124) with the SYS_PRINT-side marker
  chains/cross-check recorded BROKEN — the documented
  honest posture; the `iter1_wire_*` census carries the
  evidence that landed. Recorded verbatim in
  `kernel/logs/solo-integration/g27_diff.cmd.txt`.
- `cd /tmp && cargo test --manifest-path
  conformance/assist/Cargo.toml` — the `diff` rows extend
  the shared c_tool_tag_grammar/c_tool_bounds in place.

## Sidecar

`kernel/logs/solo-integration/g27_diff.cmd.txt` — the TCG
run's verbatim marker census (chains, order pairs, the
cross-check window verdicts, the per-class call/refusal/
repair/exec counts, the log sha256).
