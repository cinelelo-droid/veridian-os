# G22-REV-1 — adversarial review of g/22-toolscript (merged g22)

Lane: `g22-rev-1` · branch `rev/g22-1` · one commit `rev g22-1: ×1` ·
cut from `hoplite/parion-f1e092d0` at merge `0fbda842`. Subject
under review: `[[tool:script|<lines>]]` — the bounded multi-line
shell program for the assistant (observe + remember + act +
MODIFY + COMPOSE): `script` appended at END of `TOOL_VERBS`
(17→18) + `TOOL_REPAIR_SNAP` (19→20); rows dispatched through the
single `u26_dispatch_row(con,"script",false,row)`→`dispatch_line`
leg; `script_gate` union-censuses every row's stage heads BEFORE
row 1; `SCRIPT_LINES_MAX`=8 / `SCRIPT_BYTES_MAX`=79 (=
`TOOL_RUN_LINE_MAX`−7, so `confirm:script|<79>`=8+7+79=94=
`TOOL_TAG_INNER_MAX`, Bytes consulted FIRST); `SCRIPT_CAP` tee in
`con_write` → `SCRIPT_OUT[768]`; ask legs t49..t56; conformance
checks 38→42 / repairs 7→8. Claims source: `docs/g22.md` +
`| g22 |` ledger row — verified against merged truth, never the
lane's own pin text.

Verdict: **findings-filed — REVISE — 1c/0M/1m/0n**.

REVIEW — never fix: zero `kernel/src` bytes, zero `shared/src`
bytes, zero `user/`·`init/`·`bootloader/`·`shell/`·`userland_rt/`·
`conformance/`·`tools/` bytes changed by this lane. Writes:
`kernel/tests/r01a-host/src/r_g22_rev1.rs`, `pub mod r_g22_rev1;`
at lib.rs END, this report, the sidecar, the ledger row, and
equal-or-greater re-aim repairs in `kernel/tests` only.

## Verbatim gate outputs (merged truth, `tc::script_gate`)

The attack rows and their verbatim verdicts — the census classes
stage heads on the AS-WRITTEN text; dispatch re-derives each verb
POST-expansion:

```
script_gate("x=rm; $x tmp:v")            == ReadOnly   ← ungated
script_gate("x=rm\n$x tmp:v")            == ReadOnly   ← ungated
script_gate("$(echo rm) tmp:v")          == ReadOnly   ← ungated
script_gate("$(echo rm) tmp:v; ls")      == ReadOnly   ← ungated
script_gate("x=$(cat tmp:f); echo $x")   == ReadOnly   ← ungated
script_gate("echo $(history)")           == ReadOnly   ← ungated
script_gate("echo $(cat tmp:f)")         == ReadOnly   ← ungated
script_gate("history -c")                == ReadOnly   ← ungated
script_gate("set X=1")                   == ReadOnly   ← sanctioned
script_gate("export X=1")                == ReadOnly   ← sanctioned
script_gate("unset X")                   == ReadOnly   ← sanctioned
script_gate("eval rm tmp:v")             == ReadOnly   ← unknown command inline
script_gate("case x")                    == ReadOnly   ← unknown command inline
script_gate("until ls; do ls; done")     == ReadOnly   ← unknown command inline
script_gate("quit") / ("exit")           == ReadOnly   ← refused dispatch inline
script_gate("ls; rm tmp:x")              == Mutating
script_gate("ls && rm tmp:x")            == Mutating
script_gate("ls || rm tmp:x")            == Mutating
script_gate("ls | rm tmp:x")             == Mutating
script_gate("for x in a; do rm tmp:y; done")        == Mutating
script_gate("for x in $(rm tmp:v); do ls; done")    == Mutating
script_gate("while true; do rm tmp:v; done")        == Mutating
script_gate("if [ $x = 1 ]; then rm tmp:x; fi")     == Mutating
script_gate("x='a > tmp:v'")             == Mutating   ← quoted > still mutates
script_gate("echo hi > tmp:x")           == Mutating
script_gate("history > tmp:x")           == Mutating
script_gate("run ls") / ("kill 3")       == Mutating
script_gate("source tmp:rc") / (". tmp:rc")         == Mutating
script_gate("echo $(rm tmp:x)")          == Mutating   ← $( inner propagates
script_gate("echo $(ls tmp:")            == Mutating   ← unclosed over-gates
script_gate("rm tmp:v") / ("sed tmp:x s/a/b/")      == Mutating
script_gate("edit tmp:x")..("toolseq ls")           == Interactive
script_gate("echo [[tool:x]]")           == NestedTool
script_gate("a\nb\nc\nd\ne\nf\ng\nh\ni") == Lines      ← 9 rows > 8
script_gate(<80 bytes>)                  == Bytes      ← consulted FIRST
script_gate("$(echo rm) tmp:v | wc")     == ReadOnly   ← pipe census owns it
```

## Findings

### R-G22-REV-1-1 (critical) — pre-expansion census vs post-expansion dispatch

**Site**: `shared/src/assist_toolcall.rs:2180-2189` (the
`script_subst_arm` Ok arm skips the `$(` span without copying it
to `nbuf`), `:2229-2294` (head census classifies the nbuf text),
`shell/src/main.rs:7148-7204` (`u19_expand` mints `$NAME`/`$(…)`
into the segment before `u23_run_segment` re-parses), `:4272` +
`:10066` (the two `arg.find('>')` post-strip scans inside `echo`
and `history`), `:6104-6280` (the `u21` produce/consume census
that owns only the `|` boundary).

**Attack trace** (all verified at merged truth):

1. `[[tool:script|x=rm; $x tmp:v]]` — row head `$x` → ReadOnly;
   `gate.exec_script` runs it UNGATED. Dispatch: `u19_assign`
   binds `x=rm`, `u19_lookup` splices `rm` into the head slot,
   `rm` RUNS. Same across ROWS (`x=rm` on row 1, `$x tmp:v` on
   row 2) — the union census cannot save it: every row is
   ReadOnly on its own text.
2. `[[tool:script|$(echo rm) tmp:v]]` — the `$(` arm's inner
   `echo rm` classes ReadOnly → `ScriptArm::Ok` skips the span
   verbatim WITHOUT writing it to `nbuf` (the run-side twin
   `run_subst_arm` copies `&line[open..=close]` — the asymmetry
   is verbatim). The census head lands on `tmp:v` → ReadOnly.
   Dispatch: `$(` re-enters `dispatch_line` under `SUBST_CAP`,
   the capture splices `rm` → `rm tmp:v` RUNS.
3. `[[tool:script|x=$(cat tmp:f); echo $x]]` — file content or
   the history ring (`echo $(history)`) mints `>`/`>>` INSIDE
   `echo`'s own post-strip `arg.find('>')` scan →
   `u14_write_gate` → an ungated WRITE the `>` byte-scan never
   saw (the scan is over the written row, not the expanded arg).
4. `x=source; $x tmp:f` — `source` minted through the same door
   (opaque file statements beyond the consent display, the very
   class `source`/`.` is Mutating FOR).

**Boundary** (partial, not a fix): inside `|` stages the
post-expansion verb hits the `u21` produce/consume census — a
subst-minted `rm` refuses `pipe: err unsupported`. The hole is
single-stage rows and `;`/`&&`/`||` segment heads only.

**The honest reads that make it a hole, not a posture**: the
census doc itself promises "the UNION" — "if ANY statement … is
in a mutation class, the WHOLE script rides propose/confirm".
`rm` through a variable or a capture IS the mutation class,
reached by construction, gated never. The run gate's head is
alphabet-bounded (unlisted verb refuses — refuse-side); the
script gate's head is class-table (unlisted head is ReadOnly —
admit-side, and the lane's own TCG leg `x=3; echo $x` rides the
sanction, so the `$`-in-head path is exercised).

**Minimal closing shape** (for the corrective lane — review does
not fix): over-gate the expansion class — a statement-head token
carrying an UNQUOTED `$`, `${`, or `$(` → Mutating; an
`echo`/`history` stage whose arg scan could re-derive `>` (any
unquoted `$NAME`/`$(` in the args) → Mutating. Both are
equal-or-greater additions to `script_row_class`'s per-statement
census; the var-table sanction (`set`/`export`/`unset`/`NAME=VAL`
assigns) stays ReadOnly under this shape.

### R-G22-REV-1-2 (minor) — `history -c` erases the audit ring ungated

**Site**: `shell/src/main.rs:10058-10063` (`arg == "-c"` clears
the process-local history ring); census head `history` → ReadOnly.

`[[tool:script|history -c]]` rides `gate.exec_script` ungated and
empties the session's command-history ring — the audit record of
what the script itself just ran. The var-table sanction covers
session-state writes in general, but the ring is specifically
evidence-of-execution. Within the merged-truth verdict: ReadOnly
is *consistent* (the ring is process-local, replayable content,
not a capability) — the corrective lane decides whether
audit-erasure belongs inside the mutation class.

## Per-axis verification

### Axis 1 — union-census completeness: **VERIFIED with the R-G22-REV-1-1 class found**

- `export`/`set`/`unset`/`NAME=VAL` — ReadOnly and PINNED as the
  var-table sanction: the dispatch legs (`u19_assign`/`u19_unset`/
  `u19_list`) write only the process-local var table — bounded
  session state, within the read-only class by design.
- `eval`, `elif`, `case`, `until`, `select` — not verbs:
  dispatch answers `unknown command` inline; ReadOnly consistent.
- `for x in a; do rm tmp:y; done` — `rm` IS found inside `do`:
  `;`-split segs (0x02) re-classify `do`'s rest → Mutating.
- `for x in $(rm tmp:v); do ls; done` — the `for` word list's
  `$(`s are censused by the byte-scan (inner `rm` → Mutating).
- `ls; rm tmp:x` on ONE row — whole-line census via 0x02
  sentinels → Mutating. Pipes ride 0x01 stage splits the same way.
- `x='a > tmp:v'` — a QUOTED `>` still Mutating (echo's own
  post-strip arg scan reads it; the byte census agrees) — echo
  cannot hide the redirect inside delimiters.
- `$(cmd)` inside a row head — THE HOLE (finding 1).
- `run`/`kill`/`source`/`.` → Mutating; `edit`/`ed`/`ask`/`tool`/
  `toolrep`/`toolseq` → Interactive; unquoted `[[tool:` →
  NestedTool; unclosed/too-deep `$(` → Mutating (over-gate).
- `quit`/`exit` → ReadOnly, dispatch-side `!keep` →
  `script: refused dispatch` — consistent (the verdict names the
  exec outcome, and the refusal lands inline typed).

### Axis 2 — gate-vs-dispatch divergence: **the hole is axes 1+2's shared root**

The census is whole-statement (not head-only) — `;`/`&&`/`||`/`|`
tails ARE seen. The divergence is TEMPORAL, not spatial: census
runs on written text, dispatch on expanded text. The
F-IPC-1-1/r_llm_r1-rev `$(echo > x)` class is present in a new
register — expansion mints the verb head itself (finding 1) and
`>`s inside `echo`/`history` args (finding 1, trace 3).

### Axis 3 — confirm re-wrap integrity: **VERIFIED — bound by construction**

- `]]` can never sit inside `<lines>`: the grammar truncates the
  tag at the first `]]` — `parse_emission(b"[[tool:script|a]]b]]")`
  yields `Script{lines:"a"}` — so the verbatim re-wrap can never
  smuggle the close bytes; `Confirm{cl}==eline` owns the compare
  on the canonical echo.
- Bytes consulted FIRST — `script_gate` returns `ScriptGate::Bytes`
  at :2077 before the row loop calls `script_row_class` at :2101;
  an 80-byte script refuses `script: bytes` and never reaches
  `gate.propose`.
- `SCRIPT_BYTES_MAX` = `TOOL_RUN_LINE_MAX` − `TOOL_SCRIPT_PREFIX.len()`
  = 86−7 = 79; `TOOL_CONFIRM_PREFIX`(8) + `script|`(7) + 79 = 94 =
  `TOOL_TAG_INNER_MAX` — the maximal consent payload re-parses
  inside the tag window exactly.

### Axis 4 — output tee arm order: **VERIFIED — faithful mirror**

`con_write`'s capture arms nest in scope order PIPE_CAP (`:111`)
→ SUBST_CAP (`:141`) → SCRIPT_CAP (`:168`): the script tee tees
bounded into `SCRIPT_OUT[768]`, marks `SCRIPT_OFLOW` on overflow,
then FALLS THROUGH to the console write (`:179` — "No early
return — the tee shape"). A script's output is display text and a
bounded caller copy — the gate compares `Confirm{cl}==eline` on
the canonical echo, never console bytes, so output cannot mint a
forged `confirm:`/`refused` transcript line into the gate. The
result tail carries `script: output cap` on overflow +
`script lines=N err=K` verbatim.

### Axis 5 — executor parity: **VERIFIED — single executor**

Every row rides `u26_dispatch_row(con,"script",false,row)` →
`dispatch_line` (`exec_script` :8420-8494) — no second executor.
Census-vs-dispatchable head table pinned:

| head | census class | dispatch outcome |
|---|---|---|
| `ls`/`cat`/`echo`/…, assigns, `$NAME`/`$(` heads | ReadOnly | runs (the hole for `$`-heads) |
| `TOOL_RUN_VERBS` 9, `run`/`kill`/`source`/`.` | Mutating | propose/confirm or refused |
| `edit`/`ed`/`ask`/`tool`/`toolrep`/`toolseq` | Interactive | `script: interactive` |
| `if`/`while`/`then`/`do`/`else` + rest, `for` metadata, `fi`/`done`/`in` bare | ReadOnly ∪ rest's class | control-flow shells + unknown-command members inline |
| `set`/`export`/`unset`/`history` | ReadOnly | var-table/ring writes (sanction; ring = finding 2) |
| `eval`/`elif`/`case`/`until`/`select`/`quit`/`exit` | ReadOnly | `unknown command` / `script: refused dispatch` |

### Axis 6 — ask legs + aggregate: **VERIFIED**

t49..t56 land IN ORDER at `user/ask/src/main.rs:779-795`
(SCRIPT_SCRIPT_RO/GATE/NESTED/INTERACTIVE/LINES/SNAP/SEQ/FORGE on
`tool_leg`, false flags, "t49".."t56" strings), `sid32` at :600 is
`u32::try_from(sid)` — never `sid as u32` — `toolcall::NoConfirm`
gates BOTH tool_loop sites, aggregate `+n47+…+n56` at :822-834.

### Axis 7 — re-aim drift: **VERIFIED + this lane's wave applied**

`||`/`contains` arms for `r_g22`/`| g22 |` exist across the
whitelists from the g22 wave; U30/U31/U32 had not landed at cut
time. This lane adds `pub mod r_g22_rev1;`/`| g22-rev-1 |`
admissions at equal-or-greater (`Re-aim (g22-rev-1)` markers):
+1 SUCCESSORS members (+1 sizes) on the 14 successor unions,
+1 FAMILIES row member on the 16 family unions, LAST_OK 41→42,
the nine-file union-size tables +1
(`[65usize, 58, 56, 53, 52, 49, 59, 61, 48]` + the three
string mirrors), ~40 last-mod `== "pub mod r_g22;"` disjunctions
+ the ~150 first-wave whitelist admissions, r_g22's own
last-mod assert → disjunction.

### Axis 8 — bounds: **VERIFIED**

`SCRIPT_LINES_MAX` = 8 → `script: lines` at row 9;
`SCRIPT_BYTES_MAX` = `TOOL_RUN_LINE_MAX`(86) −
`TOOL_SCRIPT_PREFIX.len()`(7) = 79 → `script: bytes` consulted
FIRST; `script` is `TOOL_VERBS`[18] LAST + `TOOL_REPAIR_SNAP`[20]
member and ABSENT from `TOOL_RUN_VERBS`[9]; the `$(`-subst census
excludes it (`verb==b"edit"||verb==b"script"` in
`run_subst_verb_ok`).

## Re-aims (equal-or-greater only, `Re-aim (g22-rev-1)` markers)

14 `const SUCCESSORS` unions +1 member +1 size; 16 `const
FAMILIES` unions +1 row member; `LAST_OK` 41→42 in r_llm_audit1;
nine-file union-size tables +1 (`[65usize, 58, 56, 53, 52, 49,
59, 61, 48]` usize literals + `[65, 58, 56, 53, 52, 49, 59, 61,
48]` `(path,n)` tuples + the three string-mirror tables);
~40 `== "pub mod r_g22;"` last-mod disjunctions; ~150 first-wave
last-row/whitelist admissions (`starts_with`/`contains` arms);
r_g22's own `assert_eq!(last, Some("pub mod r_g22;"))` →
disjunction; r_shell_rev1 + r_vfs2_rev1 string-table needles
recounted. Zero weakened pins.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml --lib` — **GREEN**
- `tools/check-abi-freeze.sh` — PASS
- `cargo check -p veridian-kernel -p libveridian -p userland_rt
  -p init -p veridian-bootloader` — clean
- `cargo check -p vfs_server -p virtio-blk-driver --features
  virtio-blk-driver/storage-d1` — clean
- kernel/src recount at merged truth: **246 .rs / 147,824 LoC /
  570 lexical unsafe / 135 `asm!`** — zero drift.
- TCG legs not run (review-lane convention; the g22 sidecar's
  own iter1 timed out on this box class — host-side surface).

findings-filed — **REVISE — 1c/0M/1m/0n**.
