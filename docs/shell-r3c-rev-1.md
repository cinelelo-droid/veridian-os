# shell-r3c-rev-1 — adversarial review of corrective `a-shell-r3-corr`

- **Lane:** `shell-r3c-rev-1` (`rev/shell-r3c`) — ADVERSARIAL REVIEW, not a
  corrective. No production bytes touched.
- **Subject:** corrective commit `987a233f` (`corr shell-r3: ×1`) on
  `corr/shell-r3`, claiming `closures-confirmed` 2/2 for
  R-SHELL-R3-REV-1-1 (major, `xargs` census bypass) and
  R-SHELL-R3-REV-1-2 (minor, `u32_pos` wrap) from
  `docs/shell-r3-rev-1.md` (review commit `135c3d1d`). Claim source:
  `docs/a-shell-r3-corr.md`. The corrective is NOT merged.
- **Method:** every claim re-derived from source at review HEAD —
  `shared/src/assist_toolcall.rs`, `shell/src/main.rs`,
  `userland_rt/src/toolcall.rs` — never the lane's own pin text.
  Behavioral verdicts below were probed against `tc::script_gate`
  on a scratch module (deleted; not a deliverable).
- **Verdict:** `findings-filed` — **0c/1M/0m/0n**. The consume-seat
  closure, the `u32_pos` fix, the re-entry census, the ABI freeze and
  the re-aims all verify. The assign-skip closure is INCOMPLETE: the
  fail-closed `$` guard the corrective itself introduced covers only
  the `xargs` arm's non-empty-inner-head leg — the same mint survives
  at the stage loop's own skip and in the arm's own assign-only leg.

## R-SHELL-R3C-REV-1-1 (major) — skipped `NAME=VAL` words carrying `$` still re-head post-expansion; the new fail-closed guard covers one of three skip legs

**Sites:** `script_row_class`'s stage-loop skip
(shared/src/assist_toolcall.rs:2580-2592) and `script_stage_class`'s
xargs arm (assist_toolcall.rs:2724-2740), vs `dispatch`'s
leading-assign loop (shell/src/main.rs:10924-10942) fed by
`u19_expand`'s verbatim byte splice (main.rs:8414+; `$(…)` output is
whitespace-normalized at :8596-8613).

**Mechanism.** The corrective's own stated invariant — "a skipped
assign word carrying `$` expands derived bytes INTO the word stream
dispatch re-splits — boundaries shift after the census ran, so the
union fails closed" — is applied at exactly one leg: inside the
`xargs` arm, and only *after* the `inner_head.is_empty()` early
return. Two skip legs never consult `$` in the words they skip:

1. **The stage loop's own skip (:2580-2592).** `run_assign_shape`
   skips each leading `NAME=VAL` word and `None => break
   ScriptClass::ReadOnly` fires on the assign-only exhaust — no `$`
   inspection on either exit. Probe-verified ReadOnly (each mints a
   Mutating verb at dispatch):
   - `x=$(echo a rm tmp:v)` — census: skip `x=$(…)` assign, empty
     rest, ReadOnly. Runtime: `u19_expand` splices `a rm tmp:v` into
     the segment → dispatch sees `x=a rm tmp:v` → installs `x=a`,
     verb `rm` → `cmd_rm` deletes `tmp:v`. Self-contained, one row,
     no preset state.
   - `x=$v` / `x=${v}` / `x=1 y=$(echo a rm tmp:v)` — same leg
     (preset `v` for the `$v` forms).
   - `x=$v echo` — census skips `x=$v`, sees head `echo`, ReadOnly;
     dispatch expands `x=a rm echo`, assigns `x=a`, mints `rm echo`.
     The verb the census judged is not the verb that runs.
   - The hole reaches inside every construct/connector rest the loop
     walks: `if ls; then x=$(echo a rm tmp:v); fi`,
     `ls && x=$(echo a rm tmp:v)`, `while ls; do x=$(echo a rm
     tmp:v); done`, `case x in a) x=$(echo a rm tmp:v);; esac` — all
     probe-verified ReadOnly.
   - The comment at :2589-2591 — "an assign-only stage mutates
     nothing the dispatch legs can reach — var-table only" — encodes
     the invariant the corrective itself disproved one function
     away.
2. **The `xargs` arm's ordering (:2729 vs :2736).**
   `stage_verb_rest(arg)` returns `(b"", b"")` on an assign-only
   tail, and `if inner_head.is_empty() { return ReadOnly }` fires
   BEFORE the skipped-prefix `$` check — so the guard the corrective
   added is unreachable for exactly the shape it names:
   - `xargs X=$v`, `xargs X=${v}`, `xargs X=1 Y=$v`,
     `xargs X=$(echo a rm tmp:v)` — all probe-verified ReadOnly.
   - `cmd_xargs` composes the post-expansion arg verbatim and
     re-enters `dispatch` (main.rs:13572): `xargs X=$(echo a rm
     tmp:v)` → `xargs X=a rm tmp:v` → composed `X=a rm tmp:v` →
     assign + verb `rm`. The pinned Mutating shape `xargs X=$v echo`
     covers only the leg where a non-assign word follows — the
     assign-only leg was never gated.

Both sites are the same authority-mint class as
R-SHELL-R3-REV-1-1(a): a ReadOnly `[[tool:script]]` union runs
`exec_script` UNGATED (userland_rt/src/toolcall.rs:2833) — the
operator is never shown the row. The mint surface is Mutating-class
verbs (`rm`/`cp`/`mv`/`write`/`append`/`sed`/`tee`, `history -c`,
trap arms via composed text); Interactive-classed heads still refuse
mid-run under the SCRIPT_CAP re-gate.

**Reach bound.** `[[tool:script]]` rows only; `[[tool:run]]` immune
(assign-only and `xargs` stages fail `run_line_ok` by
`verb.is_empty()`/non-membership — probe-verified — and run lines
propose regardless). `$v` forms need a preset var; `$(…)` forms are
self-contained single rows. `$(…)` output folds every `c <= b' '`
run to a space, so the mint composes from plain words — and
symmetrically, expansion can mint word boundaries but not stage
boundaries (rows are printable-only at :9876, `read` refuses
SCRIPT_CAP at :8228, so 0x01 can never be loaded into the expanded
stream under script consent — the hole is verb re-heading only).

**Closure.** Apply the corrective's own posture at every skip leg:
in the :2580 loop, a skipped assign word containing `$` returns
Mutating before both the `continue` and the assign-only `break
ReadOnly` exits; in the xargs arm, hoist the skipped-prefix `$`
check above the `inner_head.is_empty()` return (or move the check
into `stage_verb_rest` so every caller inherits it). Fail-closed
flips the pinned honest captures — `x=$(cat tmp:f)`
(r_g22_r1_corr.rs:120, r_g22_r1_corr_rev1.rs:106,
r_g22_r2_corr_rev1.rs:138) and `x=$((1+2))` — to Mutating; that is
equal-or-greater and the corrective's own chosen posture for
expansion ambiguity. The POSIX-faithful alternative (dispatch-side
no-field-splitting inside assign RHS) preserves ReadOnly but changes
dispatch semantics; the census-side fail-closed is the minimal
consistent fix.

## Confirmed closures (re-derived at review HEAD)

### (a) shared head-resolution — shape parity VERIFIED, `$` coverage INCOMPLETE (the finding)

- `stage_verb_rest`/`run_assign_shape`/`run_name_shape` are `pub`,
  and `u19_assign_shape` (:8661) / `u19_name_shape` (:7385) delegate
  to `tc::run_assign_shape`/`tc::run_name_shape` — ONE shape
  predicate shared between census and dispatch. Verified: quote
  bytes are stripped identically on both legs (seg build :5556-5564
  drops quote chars; nbuf strips quotes), so quoted assigns resolve
  the same; multiple leading assigns loop identically
  (`xargs A=1 B=2 rm` → `rm` Mutating); nested `xargs xargs rm` →
  Mutating; `xargs eval`/`xargs history $v`/`xargs trap x` all
  Mutating through the recursion and the tail arms.
- Empty-rest shapes consistent: bare `xargs` → `inner_head` empty →
  ReadOnly; dispatch runs `dispatch("")` — no verb, consistent
  refusal.
- The residual is not a shape disagreement — the skipped words
  themselves are never `$`-inspected at two of the three legs (the
  finding).

### (b) consume-seated `xargs` fails closed on `si > 0` — VERIFIED complete

- `si > 0` (stage index inside the 0x01-split seg, :2551/:2634) is
  exactly dispatch's `PIPE_IN_ACTIVE = j > 0` (:6702): every
  as-written `|` seats stage j>0 consume-side. Verified against each
  re-entry: `u19_expand`'s `$(` inner line (:8580), `u26_dispatch_row`
  (:11188), `cmd_eval` (:13141), `u36_trap_deliver` (:13744), REPL
  (:14183/:14188), `exec_line` (:9685) — each re-enumerates its own
  stages from 0; no path seats a consume `xargs` at `si == 0`.
- Expansion precedes pipe activation (`u19_expand` at :6527 runs
  before the 0x01 split at :6596 and the stage loop): a `$(…)`-inner
  `xargs` always expands while `PIPE_IN_ACTIVE` is false, so the
  inner census's own `si > 0` can only over-gate — consistent
  direction. `cmd_xargs` re-enters `dispatch`, never `dispatch_line`
  (:13572) — its composed arg can't mint stage boundaries.
- No `<`/`<<`/here-doc exists in `dispatch_line`'s connector scan —
  `|` is the only staged-byte source. `if`/`while`/`case` bodies
  re-classify within the same enumerated stage text; a mid-pipe
  construct keyword (`a | if …`) is refused at dispatch (`if` is a
  seg-head construct, not a command) — consistent both sides.
- `[[tool:run]]` still immune: `xargs` is in no run alphabet
  (`run_line_ok` refuses every xargs shape — probe-verified).

### (c) re-entry census 8/4/4 — VERIFIED non-vacuous

- Re-derived independently: `dispatch_line(` ×8 (def :5539 + calls
  :8580, :9685, :11188, :13141, :13744, :14183, :14188);
  `dispatch(` ×4 (def :10917 + calls :6619, :6709, :13572);
  `u36_trap_deliver(` ×4 (def :13728 + calls :11195, :14203,
  :14209); zero in `shared/src`. The pin counts match-site
  occurrences including the `fn` defs — a new call site or a removed
  one both trip it.

### (d) `u32_pos` `checked_add` — VERIFIED

- `k == 0` returns `b""` at :11582, before the add — `k - 1` can
  never underflow; `base.checked_add(k - 1)` → `None` → `b""` on the
  `usize::MAX` saturation operand; `idx >= argc` bound unchanged.
  Release-safe AND debug-panic-free — strictly better than the old
  raw add.
- Siblings clean: `u32_pos_count` saturating_sub; `u32_pos_joined`
  guards `base >= argc` before indexing `POS_ARGV_OFF[d][base]`;
  `u32_pos_index` saturating mul/add fold; `cmd_shift`'s
  `n > argc - base` rides the `base <= argc` invariant (only writes:
  install `=0` :11689, guarded `base + n` :11729 with `n ≤
  argc - base`). OPTIND/OPTARG bind through `u19_assign` — var
  table, not positional arithmetic. getopts' `i ≤ count` bound
  precedes every index.

### (e) ABI freeze — VERIFIED

- `bash tools/check-abi-freeze.sh` → `PASS: frozen surface identical
  to committed manifest` — no §13 body-sha drift (my own run; see
  the sidecar).

### (f) re-aimed pins — equal-or-greater, non-vacuous

- ~46 files re-aimed in the corrective: last-row admissions disjoin
  `| a-shell-r3-corr |` with `// Re-aim (a-shell-r3-corr)` markers
  (old constraint retained, successor disjoined — the established
  equal-or-greater pattern); census cells re-derived to true counts
  (ASTOOL 3,090 → 3,126, SHELL 14,213 → 14,224 — I re-derived
  3,126/14,224/3,122 independently); mechanism needles track the new
  code (`script_stage_class(inner_head,inner_rest,consume)`,
  `si > 0` plumbing, `tc::run_assign_shape` delegation, `checked_add`
  + absent raw add). Behavioral gate calls keep the pins non-vacuous
  (C10 conformant).
- Remark (not filed): `r_u35.rs`'s re-aimed needle
  `ifinner_head.is_empty(){returnScriptClass::ReadOnly;}` pins the
  very ordering the finding re-opens — a fix will re-aim it again.
  The pin is non-vacuous and mechanically correct; it just happens
  to pin defective behavior.

### (g) audit-class-1 census over the touched code

- The finding is itself a C2/C3 instance (census-incomplete admit /
  staged-vs-dispatch drift): the corrective's mechanism applied
  incompletely — its own invariant, one leg short, twice.
- C9 clean post-fix (`checked_add`; siblings verified in (d)). C10
  conformant. C7's `U21_CONSUME: [&[u8]; 15]` member-count literal is
  pre-existing convention, unchanged. C14: the new comments cite the
  mechanism accurately. No other new instance found in the touched
  hunks.

## Artifacts

- Pins: `kernel/tests/r01a-host/src/r_shell_r3c_rev1.rs` —
  `pub mod r_shell_r3c_rev1;` at lib.rs END.
- Ledger: `| shell-r3c-rev-1 |` appended at END of
  `TRACK-U-NATIVE-USERLAND.md`.
- Sidecar: `kernel/logs/solo-integration/shell-r3c-rev-1.cmd.txt`.
- Re-aims: last-mod/last-row pins tripped by this lane admit
  `r_shell_r3c_rev1` / `| shell-r3c-rev-1 |` with
  `// Re-aim (shell-r3c-rev-1)` markers — equal-or-greater, nothing
  weakened.
