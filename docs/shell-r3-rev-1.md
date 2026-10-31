# shell-r3-rev-1 — adversarial review of g22-r3-corr + U36 + G24

- **Lane:** `shell-r3-rev-1` (`rev/shell-r3`) — ADVERSARIAL REVIEW, not a
  corrective. No production bytes touched.
- **Subjects:** three merged shell/assistant lanes, reviewed at merged
  truth on `hoplite/parion-f1e092d0` @ `ef139f7c`:
  `g22-r3-corr` (merge `d9b6969f`, `docs/g22-r3-corr.md` — the `eval`
  Mutating reclass, the echo/history `$`-refusal, the run-side trim),
  `U36` (merge `821f83ce`, `docs/u36-trap-getopts.md` — `trap`/`getopts`),
  `G24` (merge `4dc3cb8c`, `docs/g24-vars.md` — `[[tool:vars]]`).
- **Method:** every claim re-derived from source at review HEAD — the
  gate (`shared/src/assist_toolcall.rs`), the dispatch legs
  (`shell/src/main.rs`), and the exec routing
  (`userland_rt/src/toolcall.rs`) — never the lanes' own pin text.
- **Verdict:** `findings-filed` — **0c/1M/1m/0n**. The mandated
  closures hold EXCEPT through the one uncensused `xargs` channel filed
  below; `getopts` and `vars` verify clean; all three lanes' pins are
  non-vacuous (C10).

## R-SHELL-R3-REV-1-1 (major) — `xargs` argv composition bypasses the union census: assign-head re-heading and pipe-staged bytes both mint ungated

**Site:** `script_stage_class`'s `xargs` arm
(shared/src/assist_toolcall.rs:2691-2706) vs `cmd_xargs`
(shell/src/main.rs:13518-13561) vs `dispatch`'s leading-assign loop
(shell/src/main.rs:10920-10938).

**Mechanism.** The census arm takes the first word of `xargs`'s tail as
`inner_head` and recurses `script_stage_class(inner_head, rest)` — two
deviations from what `cmd_xargs` actually dispatches:

1. **No assign-skip in the recursion.** The stage loop in
   `script_row_class` (assist_toolcall.rs:2560-2576) and `dispatch`
   itself (main.rs:10920-10938) both skip leading `NAME=VAL` words — the
   first non-assign word is the verb. The `xargs` arm calls
   `script_stage_class` directly on the first word, which has no
   assign-skip: `xargs X=1 rm tmp:v` judges `X=1` (not a verb →
   ReadOnly) while `dispatch` eats `X=1` as an assign and runs `rm
   tmp:v`. **As-written, no pipe needed:** any non-Interactive verb
   mints — `xargs X=1 rm tmp:v`, `xargs X=1 eval rm tmp:v`, `xargs
   X=1 trap "rm tmp:x" EXIT` (the action text is in the row but its
   class is never consulted). Interactive-classed heads are still
   refused mid-run by the `SCRIPT_CAP` re-gate (main.rs:10974-10982) —
   `edit`/`ed`/`ask`/`tool*` do not mint.
2. **Pipe-staged bytes are opaque argv.** `xargs` is consume-seated
   (U21_CONSUME, main.rs:4819); `cmd_xargs` appends each staged
   `pipe_in()` line as a verbatim word of the composed line
   (main.rs:13536-13552) and re-enters `dispatch` (not
   `dispatch_line`) at :13561. The gate scans only the as-written row,
   so staged bytes reach argv uncensused:
   `cat tmp:f | xargs echo` classes ReadOnly — but a staged line
   `a>tmp:v` composes `echo a>tmp:v` → `cmd_echo`'s post-expansion
   `arg.find('>')` (main.rs:4272) mints a `u14_write_gate` write;
   `cat tmp:f | xargs history` + staged `-c` composes `history -c` →
   ring clear (cmd_history exact `-c` arm, main.rs:11949); `cat tmp:f
   | xargs trap` + staged `rm tmp:x EXIT` composes `trap rm tmp:x
   EXIT` → **arms an opaque EXIT trap** — deferred code execution the
   consent layer never displayed (the row was ReadOnly, never
   proposed). Nested `xargs xargs echo` inherits the hole through the
   same recursion.

**Reach bound.** `[[tool:script|…]]` rows only: `xargs` sits in neither
run alphabet (TOOL_VERBS 20/TOOL_RUN_VERBS 10 — `run_verb_ok("xargs")`
is false at assist_toolcall.rs:298-322, and the host pin
`rev_1_1_eval_minting_censused` already asserts the run-side refusal),
so `[[tool:run]]` refuses by non-membership. Inside `$(…)` the outer
`$`-markers (`$(` in an echo/history tail, or a `$`-carrying head)
already gate Mutating, and a bare `xargs …` stage in first pipe
position sees `pipe_in() == None` — the staged-bytes arm needs a
produce stage ahead of it (`cat`/`ls`/`history`/`env`/… are all
PRODUCE_ONLY-seated at main.rs:4835-4840). Producer content is
model-controllable: `[[tool:write|assist_mem_x|a>tmp:v]]` stages the
payload under the memory-namespace sanction, then
`[[tool:script|cat tmp:assist_mem_x | xargs echo]]` mints `tmp:v`
ungated — a complete unconsented write chain, and via `xargs trap` an
unshown deferred command. This is the same authority-mint class the
eval finding (R-G22-R2-REV-1-1, major) closed — reopened through a
second argv-synthesis channel.

**Closure proposal.** Two independent closes, both needed: (i) apply
the assign-skip inside the `xargs` arm — loop `run_assign_shape`-shaped
words before judging the inner head, the parity both the stage loop
and `dispatch` already carry; and (ii) a consume-position `xargs`
stage (a `|` producer ahead of it) must class Mutating outright — the
staged bytes are argv the gate cannot see — or the inner-head walk
must be restricted to an arg-inert set (`echo`/`history`/`trap`/`read`
all mint from staged argv: `>`-scans, `-c`, arms, var writes).
Dispatch-side alternative: `cmd_xargs` could refuse `>`-carrying
staged words, but the census-side fix is the consistent closure (the
gate is the authority; dispatch-side refusals are the honest-verdict
layer).

## R-SHELL-R3-REV-1-2 (minor) — `u32_pos` index arithmetic wraps on a saturating `${N}`

**Site:** `fn u32_pos(k: usize)` (shell/src/main.rs:11576-11595):
`let idx = base + k - 1;` at :11582.

**Mechanism.** `u32_pos_index` (:11645-11657) saturates digit parses —
`${<a ~20-digit run>}` reaches `u32_pos` with `k == usize::MAX`
(`u19_expand`'s braces arm, main.rs:8507-8508). `base + usize::MAX`
wraps to `base - 1` (release) or panics (debug); the `- 1` then lands
`idx = base - 2`. With `POS_BASE ≥ 2` — i.e., inside a `source` frame
after `shift 2` — `idx` is `< argc`, so `${99999999999999999999}`
returns the shifted-away arg `argv[base - 2]` instead of the empty
expansion: a logically out-of-frame read (in-bounds bytes, wrong
slot). `getopts` cannot reach it — its index is bounded by `count ≤
SOURCE_ARGV_MAX` (:13995-14004); the only caller with an unbounded `k`
is the `${N}` expansion arm (and `shift`, which saturates *before* the
add and so fails `past count` correctly, :11694-11700).

**Reach bound.** A `source`d script under a live frame with `shift ≥
2`; expansion output only — the bytes read are the caller's own frame
args, in-bounds memory, no authority mint. Under a debug build the
same expression is a panic site.

**Closure proposal.** Guard before the add: `if k > argc - base` or
`base.checked_add(k).and_then(|x| x.checked_sub(1))` — the early
empty-return already handles `idx >= argc`.

## Confirmed closures (re-derived at review HEAD)

### (a) `dispatch_line`/`dispatch` re-entry census — complete except `xargs` argv

Every re-entry at HEAD (`rg 'dispatch_line\(|dispatch\('` over
shell/src/main.rs, defs excluded — 7 + 3 sites):

| Site | Re-entry | Census |
|---|---|---|
| `u19_expand` `$(` arm :8581 | inner span via `dispatch_line` (SUBST_CAP capture) | `script_subst_arm` re-censuses the inner text (assist_toolcall.rs:2408-2437,2470-2494); `$(` in an echo/history tail or a `$`-head gates Mutating via `tail_dollar_sourced` (:2741) / head-`$` (:2674) |
| `ShellConfirmGate::exec_line` :9681 | consented `[[tool:run]]` line | display = post-splice verbatim line (`proposed=`, :9652-9665; u25 comment :4891-4896) — operator gates what runs; every stage verb membership-checked by `run_line_gate`; `xargs`/`eval`/`trap`/`getopts` ∉ run alphabets → non-membership refusal |
| `u26_dispatch_row` :11184 | `source`/rc/`[[tool:script]]` rows | `source`/`.` are Mutating heads (opaque file — `script_head_class` :2773+); `[[tool:script]]` rows each stage-classed by `script_gate` before row 1 (toolcall.rs:2797-2835); row split byte-identical between gate and exec (`\n`/`\r`+`\r\n`-one, blank-skip — script_gate :2354-2368 vs exec_script :9850-9866) — no C3 drift; exec adds a printable-byte check (safe direction) |
| `cmd_eval` :13130 | joined args via `dispatch_line` (EVAL_DEPTH bound) | `eval` ∈ Mutating head table (:2779) — re-derived through all 16 pinned shapes incl. `xargs eval`, nested `xargs xargs eval`, `$(eval …)`, construct interiors |
| `u36_trap_deliver` :13733 | trap action via `dispatch_line` | arming is Mutating (set/reset tail arm :2717-2725) or — filed — the `xargs` staged-bytes channel |
| `u23_run_segment` :6619/:6709 | segment/pipe-stage `dispatch` | stage heads classed per stage; pipe seats membership-checked |
| `cmd_xargs` :13561 | composed line via `dispatch` | **the hole — R-SHELL-R3-REV-1-1** |
| REPL :14172/:14177 | operator line post-`u28_expand` | operator-typed (no consent layer); bang expansion is REPL-only (u28_expand sole call site :14169) — `!` inside script rows stays literal |

`case`/`in`/`)` and `if`/`while`/`then`/`do`/`else` rest re-entries in
the census (:2580-2618) verified complete against `u23_delim`
(main.rs:5858) + the opener set — `elif` is correctly absent from the
re-entry list because dispatch refuses it everywhere (`err malformed`
inside constructs :6034, `unknown command` top-level), so it cannot
mint. `for`'s rest is metadata (its `$(`s censused at scan :2470);
`fi`/`done`/`in` rests refuse `err malformed` at `u23_parse_ctrl`.
`until` is not a construct (absent from opener/delimiter sets — the
census is complete, not partial). As-written `>` (quoted or bare)
gates Mutating at the row scan (:2442, :2467); `[[tool:` nested →
NestedTool refusal (:2464).

### (b) ReadOnly `[[tool:script]]`/`[[tool:run]]` → Mutating verb / trap arm — holds except through R-SHELL-R3-REV-1-1

Re-derived per channel: Mutating head table (TOOL_RUN_VERBS ∪
`run`/`kill`/`source`/`.`/`eval` — :2773-2780); `xargs` inner-verb
recursion — **incomplete, filed**; `eval` Mutating under all re-entry
shapes; `$(…)` inner re-census at `script_subst_arm`; echo/history
`$`-sourced tails → `tail_dollar_sourced` Mutating; raw/quoted `>` →
Mutating at scan; `history` exact-`-c` trim arm parity with dispatch's
`arg == "-c"` (main.rs:11949 — `history x -c` dispatches to the usage
refusal, so the exact-match census is parity, not a gap);
`trap`-set/reset tails → Mutating (:2717-2725); `trap`/`-p` list
ReadOnly (a table read — `env`/`history` precedent); var-table writes
(`NAME=VAL`, `set`/`export`/`unset`/`let`/`read`/`getopts`/`shift`)
ReadOnly by the session-state sanction — consistent. Positional
`$N`/`$@`/`$*`/`$#` tails ride ReadOnly by reachability:
`u32_pos_install` runs only inside `u26_run_file` (`source`/`.`,
Mutating) — verified: no other call site exists, `exec_script` arms no
frame (g22-r3-corr's own claim, re-derived, and the correct invariant
for the class).

### (c) Trap action vs consent display — holds except through R-SHELL-R3-REV-1-1(b)

Arming channels enumerated: `trap <action> <sig>` → Mutating, consent
display = `script|<lines>` verbatim (toolcall.rs:2794-2796 — the whole
payload, action text included, no truncation); `eval …` → Mutating,
display shows the eval text (the action is in the args); `source`/`.`
→ Mutating, opaque-file delegation (the documented `source`
precedent — the consent grants the file's statements as a class);
`$(…)` output lands in argv, never re-enters dispatch as a verb
(gated anyway by `$`-markers). Delivery sites: REPL ERR (:14191), REPL
EXIT once (:14198), row ERR inside `u26_dispatch_row` gated on
`!SCRIPT_CAP` (:11190) — `[[tool:script]]` rows and `exec_line` never
deliver, matching the lane's claim verbatim; `TRAP_BUSY` flat delivery
(:13718-13734) blocks re-fire. `INT` is admitted-but-dead — nothing
raises it (documented :13596). Only the `xargs trap` + staged-bytes
channel arms an unshown action — filed as part of
R-SHELL-R3-REV-1-1.

### (d) `getopts` OPTIND/OPTARG bounds and arithmetic — VERIFIED clean

OPTIND read-back: unset → 1, digits via saturating `u32_pos_index` (a
digit run can't wrap), `0`/non-digits → `getopts: bad optind`
(:13976-13985). Caller-set OPTIND resets the intra-arg pointer
(`GETOPT_SEEN` witness, :13988-13991). Indexing: `i > count` ends
(:13996); `argv[i - 1]` requires `i ≤ count ≤ argc ≤
GETOPTS_ARGV_MAX` (in-bounds); `u32_pos(i)` bounded by
`u32_pos_count` honoring `POS_BASE`; `cur[inner]` guarded by
`inner >= cur.len() || inner < 1 → inner = 1` with `cur.len() ≥ 2`
established at :14010; `argv[i]` at :14072 needs `i + 1 ≤ count` —
checked. `next_i = i + 2` bounded (i ≤ 16). Optstring validation
rejects empty body/non-letter/`:`-misplacement before any bind; `name`
pre-validated `u19_name_shape` + ≤24 so doomed binds never consume an
arg. OPTARG unset legs on flag options and non-silent errors match
POSIX; end-of-options binds `?` + unsets OPTARG + nonzero `fail()`
(:13906-13911). `static mut` census 40→45 and the seat declarations
(`trap` produce-only, `getopts` unseated) verified verbatim. The one
shared-machinery defect adjacent to this audit is R-SHELL-R3-REV-1-2
(`u32_pos` overflow — unreachable from `getopts` itself).

### (e) `vars` staging, `+N more` tail, SHELL_VAR slot iteration — VERIFIED clean

`vars_arg` admits `None`/`Count(1..=TOOL_VARS_MAX)`/`Name(≤24
u19-shape)`; every other arg → `refused vars: bad arg` before any gate
consult (parse layer :1021-1023, census arm). `exec_vars`
(main.rs:10002-10073): dense-prefix iteration `nlens[i] > 0` —
`u19_unset` shifts survivors (:7474+), so no stale/unset slot can
emit; `Name` filter is exact-match; `want` for `Count(n)` is
`live.min(n)`; rows stage WHOLE (`starts[]` records each emitted
row's head) and overflow breaks to `more = want - taken + 1` — the
selected-but-unemitted count; the `+N more` walk-back drops only full
emitted rows and always terminates because the marker (≤ ~26B) fits
any `out` (`TOOL_RESULT_MAX` = 896). Selection-bounded output (`|N`)
honestly omits the marker — the user asked for N. `vars` ∉ run
alphabets and ∉ `run_subst_verb_ok` (`$(vars)` refused at depth≠0).
Dispatch-side `vars` is not a shell verb — `unknown command` inline
(documented bound).

### (f) Pin non-vacuity (C10) — all three lanes VERIFIED

`r_g22_r3_corr.rs`: behavioral — `script_head_class(b"eval") ==
Mutating`, `script_gate` over the 16 eval-mint shapes, run-alphabet
refusals via `run_line_ok`, plus verbatim machinery needles and the
dispatch-side `!ScriptClass::Mutating` absence assert (fails if a
Mutating re-gate appears — genuine mechanism pin). `r_u36.rs`:
verbatim machinery needles (TRAP_MAX/NAMES/TRAP_ACT/LEN/BUSY,
`u36_trap_sig`/`u36_trap_deliver`/`cmd_trap` fns, refusal strings,
seat arrays 15/27, HELP tail) + ordering asserts (TRAP_BUSY
set-before-clear, OPTIND read-before-reset) + classification needles —
deleting or weakening any mechanism trips the module.
`r_g24.rs`: behavioral `vars_arg` verdict table (admit/refuse both
sides), `TOOL_VERBS`/`SNAP`/`RUN_VERBS` membership counts, production
`parse_seq_repair` legs — all trip on mechanism drift. None are
file-existence-only. The one structural gap is coverage, not vacuity:
no lane's pin set exercised an assign-shaped `xargs` inner head or a
consume-position `xargs` — which is exactly the blind spot
R-SHELL-R3-REV-1-1 files (this lane's pins now cover both shapes).

## New-defects scan (the three merges vs the C-classes)

C2/C3 — R-SHELL-R3-REV-1-1 filed. C10 — verified (f). `getopts`/`vars`/
trap-table bounds — verified clean above; `u32_pos` arithmetic —
R-SHELL-R3-REV-1-2 filed. `trap`'s END-anchored action/sig rebuild
(:13759+) and the `trap ''`-unreachable bound are documented limits,
not defects. `history`'s `+N more` walk-back (exec_history) shares the
`vars` shape — verified along with it. Zero-drift check: this lane
touches only `docs/`, `kernel/tests/r01a-host/src/`,
`TRACK-U-NATIVE-USERLAND.md`, and `kernel/logs/solo-integration/`.

## Artifacts

- Report: `docs/shell-r3-rev-1.md` (this file)
- Host pins: `kernel/tests/r01a-host/src/r_shell_r3_rev1.rs` (+ `pub
  mod r_shell_r3_rev1;` at lib.rs END)
- Sidecar: `kernel/logs/solo-integration/shell-r3-rev-1.cmd.txt`
- Ledger row: `| shell-r3-rev-1 |` at END of `## U-ledger` in
  `TRACK-U-NATIVE-USERLAND.md`
- Commit: `rev shell-r3: ×2` on `rev/shell-r3` (push only — the
  architect merges; no PR)
