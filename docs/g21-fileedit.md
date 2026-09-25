# G.21 — `[[tool:edit]]`: bounded file editing for the assistant

Lane `ai/g21-fileedit`, parent `hoplite/parion-f1e092d0`, single commit `g21: ×15`.

## Why

The assistant can observe (the wave-2 read verbs), remember (`mem`
writes), and act (`[[tool:run]]` behind the confirm gate). The
missing verb class was **modifying a file on tmpfs directly** —
the last piece of the assistant-as-operator story. `edit` lands
it as a first-class gated mutation: the model proposes, the
operator decides, the file changes.

## Mechanism

`[[tool:edit|<path>|<op>|<args…>]]` parses inside the existing
`[[tool:…]]` span grammar — `edit` is appended at END of
`TOOL_VERBS` (17 verbs) and sits in `TOOL_REPAIR_SNAP` before
`run`/`confirm` (19 members), so G.20's ladder snaps
`[[tool:edot|…]]` misspellings the same as every other verb. The
grammar arm builds an `EditSpec{path, op, arg, text}`:

- **Op alphabet** — `TOOL_EDIT_OPS` = `append` / `insert` /
  `replace` / `delete`: the ed-subset semantics the interactive
  `edit` verb already implements client-side — REUSED, never
  re-implemented.
- **Arity** — `edit_arity_ok`: `append`/`delete` carry no text
  slot; `insert`/`replace` require one. `append`'s payload rides
  `arg`; `insert`/`replace` ride `arg` (1-based line#) + `text`.
- **Line#** — `edit_lineno` parses strict all-digit (`parse_u64`,
  ≤20 chars), rejects 0 — 1-based, bounds-checked against the
  staged file's REAL length: `insert` admits `n+1` (the append
  slot), `replace`/`delete` bind at `n`.
- **Bounds** — `TOOL_EDIT_ARG_MAX` = `TOOL_RUN_LINE_MAX −
  len("edit|")` = 81. `confirm:edit|<81-char rest>` = 8+5+81 =
  94 = `TOOL_TAG_INNER_MAX` exactly — the gate's `confirm:`
  re-wrap re-parses as `Confirm` BY CONSTRUCTION.

`edit` is NOT in `TOOL_RUN_VERBS` — it is a REPL arm, not a
one-shot; `run … | edit` refuses `run: verb not allowed`
(dispatchability exclusion). It IS in the mutation census —
`userland_rt`'s exec walk classifies `Run|Confirm|Edit` in one
arm (`TOOL_REFUSED_CONFIRM_REQUIRED` on `NoConfirm`), and the
canonical echo `call="edit|tmp:askpad|append|hello"` rides the
same `TOOL_CALL` marker the `confirm:` gate re-wrap splices
verbatim.

## The gate order is the invariant

`edit` proposes through `ShellConfirmGate` exactly like `run` —
the Edit arm in the tool_loop runs the bad-op/bad-line census
first (free of run cost), burns the proposal against
`TOOL_RUN_MAX`, emits `TOOL_CONFIRM proposed=`, and on
`Approve` re-parses the `confirm:`-wrapped canonical line —
`Confirm{cl} == eline` verbatim — then `gate.exec_edit(&spec,
res_buf)`. `Deny` → `refused confirm-denied`; `NoConfirm` →
`verdict=no-path` → `refused confirm-required`. A forged
`confirm:edit|…` re-entry lands the same confirm-required
refusal — re-parse still lands typed, never an armed mutation.

Inside the shell's `exec_edit` (the SAME propose→apply shape
`exec_line` carries): R-U-4's ns verdict FIRST — `!tmp:` refuses
`ns` before any door leg resolves (never `blk:`) — then op/arity
re-verify, `u14_write_gate` + `u14_parent_check` door legs
verbatim, `ed_stage` (the staging read leg extracted verbatim
from `cmd_edit` — epoch→stat→is-dir/too-large→open→scan→release;
single mechanism, never a parallel impl), the REAL-length line#
bind, the op's row transform, and `ed_write` → `applied` +
`edit: wrote N bytes`.

## Honest bounds (disclosed, never silent)

- The consent display shows the resolved op + path + bounded
  preview through the SAME `TOOL_CONFIRM proposed=` row `run`
  takes — control bytes escape `\xNN` per the llm-corr fix.
- Typed refusals are first-class: `refused ns` (R-U-4),
  `refused bad-op`, `refused bad-line`,
  `refused confirm-required`/`confirm-denied`,
  `refused run: verb not allowed` (as a `run` stage),
  `refused too-large` (line-count/line-width staging bound).
- `[[tool:edot|…]]` snaps via the G.20 ladder —
  `repaired: edot→edit` lands in the splice BEFORE the gate
  proposal; the rewrite the user sees, never a silent fix.
- Staging reuses `SORT_LINES`/`SORT_LENS` —
  `EDIT_MAX_LINES`/`EDIT_MAX_LINE` bounds verbatim; a file over
  bound keeps `cmd_edit`'s own `too-large` posture.

## Zero wire-shape change

`find_tag`/`parse_inner`/`parse_emission` signatures and every
grammar const stand byte-verbatim; `EditSpec` is a new Call
variant inside the existing span grammar. Conformance's
`c_tool_tag_grammar` extends IN PLACE (checks 31→38): edit rows
+ the `edot` snap row. `TOOL_RUN_VERBS` unchanged. kernel/src
untouched — the verb is client-side dispatch upstream of the
same tmpfs write machinery `edit` uses interactively.

## Legs (ask — `run ask` t43..t48 on NoConfirm)

- **t43** `[[tool:edit|tmp:askpad|append|hello]]` — the proposal
  reaches the gate: `call="edit|…"` → `TOOL_CONFIRM proposed=` →
  `verdict=no-path` → `refused confirm-required`.
- **t44** `[[tool:edot|tmp:askpad|append|hi]]` — snap →
  `repaired: edot→edit`, then the same gate order.
- **t45** `[[tool:run edit tmp:askpad]]` — `edit` as a run HEAD
  refuses `tool-unsupported` (not in `TOOL_RUN_VERBS`).
- **t46** `[[tool:confirm:edit|tmp:askpad|append|hi]]` — the
  forged re-entry → `refused confirm-required`, NO proposal
  minted.
- **t47** `[[tool:run touch tmp:assist_mem_notes | edit]]` —
  `edit` as a `run` STAGE → `refused run: verb not allowed`
  (the `touch` head admits the pipe so the stage check fires).
- **t48** `mem` + `[[tool:edit|tmp:askpad|append|hi]]` + `df` —
  seq-internal gated edit mid-walk (seq=2; `mem` executes, the
  proposal no-paths, `df` executes after).

Aggregate emission bound extends n1..n42 → n1..n48.

## Legs (shell — ShellConfirmGate, real keystroke path)

- `write tmp:assist_edit_s1 alpha` — plant.
- `toolseq [[tool:edit|tmp:assist_edit_s1|append|bravo]]` → `y` →
  `verdict=approve` → `reparse=call` → `applied`;
  `cat` shows `alpha`+`bravo` (the apply is real tmpfs content).
- `toolseq [[tool:edit|tmp:assist_edit_s1|delete|1]]` → `n` →
  `verdict=deny` → `refused confirm-denied` (file stands).
- `toolseq [[tool:edot|tmp:assist_edit_s1|append|charlie]]` →
  `repaired: edot→edit` precedes the gate; `y` → `applied`.
- `toolseq [[tool:edit|blk:assist_edit_s1|append|x]]` → `y`
  approves, the re-parse lands, R-U-4's ns gate refuses —
  `refused ns`, never `applied`.
- Final `cat` — `alpha`/`bravo`/`charlie`: the denied delete and
  the refused `blk:` op changed nothing.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test
  --manifest-path kernel/tests/r01a-host/Cargo.toml --lib`
- `tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel` + `--features pci-program`
- `cargo check --manifest-path shell/Cargo.toml`,
  `shared/Cargo.toml`, `userland_rt/Cargo.toml`,
  `assistant/Cargo.toml`, `user/ask/Cargo.toml`
- `tools/run-ai-g21-tcg.sh` — COM1-FIFO TCG session per
  convention; honest bounds recorded in the sidecar.

## Host pins

`kernel/tests/r01a-host/src/r_g21.rs` (+`pub mod r_g21;` at
lib.rs END): the 17-verb census + 19-member snap alphabet
verbatim, every parse arm on production (`EditSpec` census
verdicts — bad-op/bad-line/bad-arity/ns typed), the canonical
echo + `confirm:` re-wrap bound math (`81+5+8=94=INNER_MAX`),
`TOOL_RUN_VERBS` exclusion, the `edot` snap landing a gated
proposal (never an armed mutation), the shell `exec_edit` source
surface (ns-first, door legs, real-length bind, single staging
mechanism), mutation-class membership (`NoConfirm` refuses all
three arms verbatim), ask legs + aggregate, conformance extended
in place, runner + sidecar shapes, `| g21 |` at END, lib-mod
LAST, re-aim census, merged recount cells.

## Re-aims

Equal-or-greater `// Re-aim (g21):` markers: 17-verb literals in
r_g15 + r_shared_audit1; checks 31→38 in r_g18 + r_g19;
`gate.propose(` 1→2 in r_g18_rev1 + r_llm_r1_corr + r_llm_r1_rev +
r_llm_r2_corr + r_llm_rev1 (the Edit arm proposes through the
same gate site); r_llm_r1_rev size table
45/38/36/33/32/29/39/41/28; `|| last.trim() == "pub mod r_g21;"`
disjunctions in r_shared_corr + r_shared_rev1 + r_vfs_audit1 +
r_vfs_corr1 + the pw2 whitelist's 31-file census; r_u20's three
cmd_edit pins re-aimed onto `ed_stage` (the extracted single
mechanism); r_urt_audit1 census cells re-derived for the
EditSpec/tool_loop/exec_edit growth.
