# shell-r3cc-rev-1 — adversarial review of corrective `a-shell-r3c-corr`

- **Lane:** `shell-r3cc-rev-1` (`rev/shell-r3cc`) — ADVERSARIAL REVIEW, not a
  corrective. No production bytes touched.
- **Subject:** corrective commit `a81b6014` (`corr shell-r3c: ×1`) on
  `corr/shell-r3c`, claiming `closures-confirmed` 1/1 (+1 sweep instance)
  for R-SHELL-R3C-REV-1-1 (skipped-assign `$` mint) from
  `docs/shell-r3c-rev-1.md` (review `fa44a392`). Claim source:
  `docs/a-shell-r3c-corr.md`. Priors: `docs/a-shell-r3-corr.md`,
  `docs/shell-r3-rev-1.md`. The corrective is NOT merged.
- **Method:** every claim re-derived from source at review HEAD —
  `shared/src/assist_toolcall.rs`, `shell/src/main.rs`,
  `userland_rt/src/toolcall.rs` — never the lane's own pin text.
  Behavioral verdicts below were probed against `tc::script_gate`
  on a scratch module (deleted; not a deliverable).
- **Verdict:** `findings-filed` — **0c/1M/0m/0n**. All three r3c
  `$`-hoist legs verify intact (stage-loop assign skip, `)`-arm
  head/span checks, xargs `inner_head.is_empty()` ordering). A fourth
  census-vs-dispatch desync remains — a new instance of the same
  class: the `case`/`in`/`)` arm hunts `)` in the whole remaining
  stage text, including inside the `case` WORD, where dispatch's
  grammar treats `)` as an ordinary word byte.

## R-SHELL-R3CC-REV-1-1 (major) — `)` inside the `case` WORD desyncs the arm-hunt: `case a)b in *) rm tmp:v;; esac` classes ReadOnly and runs `rm`

**Sites:** `script_row_class`'s `)`-arm
(shared/src/assist_toolcall.rs:2626-2658 — `rest.iter().position(|&b| b == b')')`
at :2636) vs the dispatch-side case grammar:
`u30_parse_case`'s WORD read (shell/src/main.rs:6336-6353),
`u30_arm_head`'s pattern scan (:6240-6316), `u23_run_list`'s
strip-and-run (:6769-6821), reaching `dispatch` → `cmd_rm`.

**Mechanism.** The `)`-leg fires for `case`/`in` heads and for
`)`-carrying heads, and hunts the first `)` in `rest` — which still
contains the head (`head = &rest[..head_end]` borrows; `rest` never
advances inside the leg). Its model: every `)` is an arm's
pattern-close, so the skipped span `rest[..p]` is pattern metadata
and `rest[p+1..]` is the list's first command. Dispatch's truth:
`)` is a pattern boundary ONLY in arm-head position
(`u30_arm_head`); inside the `case` WORD it is an ordinary word byte
— the WORD read at :6346-6349 is space-delimited and
`u30_reserved` (:6186-6190) admits `)`-carrying words.

Trace `case a)b in *) rm tmp:v;; esac`:

- Census: head `case` → `)`-leg → `position(')')` lands on the
  WORD's `)` at index 6 → skipped span `rest[..6]` = `case a`
  carries no `$` → re-head `rest[7..]` = `b in *) rm tmp:v` → head
  `b` → `script_stage_class(b)` → ReadOnly. The text after the word
  — ` in *) rm tmp:v` — is never visited: the leg split INSIDE the
  word and the union ends on `b`.
- Dispatch (re-derived by code walk): `u23_census` sees seg-head
  `case` → `u30_parse_case` reads WORD `a)b` verbatim → `in` found in
  the same segment (:6365) → arm-scan hits `*) rm tmp:v` →
  `u30_arm_head` closes the pattern `*` at its `)` →
  `u27_match(b"*", b"a)b")` matches → `u23_run_list` strips the
  arm-head and runs ` rm tmp:v` through `u23_run_segment` →
  `u19_expand` → `dispatch` → `cmd_rm` — `tmp:v` is deleted under an
  UNGATED `exec_script` (the ReadOnly leg at toolcall.rs:2833 — the
  operator is never shown the row).

Probe-verified ReadOnly — every row mints at dispatch:

- `case a)b in a*) rm tmp:v;; esac` / `case a)b in *) rm tmp:v;; esac`
  / `case a)b in a??) rm tmp:v;; esac` — `a*`, `*`, `a??` all match
  `a)b`.
- `case 'a)b' in *) rm tmp:v;; esac` — quotes strip identically on
  both legs.
- `case a)b)c in a*b*c*) rm tmp:v;; esac`, `case ()x in *) rm;;` —
  multi-`)` and `(`-prefixed words.
- `case )a in *) rm tmp:v;; esac` — `)` at word START works too
  (re-head lands on the suffix `a`).
- The hidden list dispatches through `u23_run_segment`, so the whole
  verb table is reachable: `history -c`, `trap ls EXIT` (arms an
  opaque EXIT trap the consent display never showed), `eval rm
  tmp:v`, `xargs rm tmp:v`, `source tmp:v`, `write tmp:v`, `kill x`,
  `run rm tmp:v`, `x=1 rm tmp:v` (assign + verb), `eval 'rm tmp:v'`.
- `ls && case a)b in *) rm tmp:v;; esac` — the construct rides a
  connector too (the `&&` segment itself stays ReadOnly).

Consistent controls — both sides agree:

- `case ab in a*) rm tmp:v;; esac` — no `)` in the WORD → the arm's
  real `)` re-heads to ` rm` → Mutating (the leg works when `)` is
  at arm position).
- `case a)b; in *) rm tmp:v;; esac` — `in` carried by the NEXT
  segment is visited separately: the `in` head's `)`-leg re-heads to
  ` rm` → Mutating. The hole needs `in` in the SAME segment as the
  `)`-word.
- `case a)b in a) rm tmp:v;; esac` — pattern `a` never matches
  `a)b` → nothing runs → consistent ReadOnly.
- `case a)b in *) rm tmp:v; rm tmp:w;; esac` and `… esac && rm
  tmp:w` → Mutating — a second command after `;;`/`&&` is its own
  segment and is caught.
- `case a)b in missing *) rm;;` (`case: missing in` refuse),
  `case a)b in *) rm;; esac` (`rm` usage-refuse), `case a)b in *)
  ls;; esac` (`ls` runs — ReadOnly-true), `for f in a)b *) rm tmp:v;
  do ls; done` (items, not commands) — all consistent.

**Why the sibling legs don't reproduce it.** The `)`-leg is the
census's only delimiter-hunt through uninspected text. Every other
skip is exact-keyword (`if`/`while`/`then`/`do`/`else` re-heads), a
single word (`run_assign_shape` + the `$` check), or a whole rest
that is metadata on BOTH sides (`for`'s word list). For `in`-headed
segments the `)` IS a dispatch boundary too (`in a)b` → pattern `a`,
list `b …` — the census lands on the same word). `)` inside a
`[`-class or a `(`-prefixed pattern re-heads repeatedly until the
true arm list — over-gate, safe direction. The desync exists ONLY
inside `case`'s WORD.

**Reach bound.** `[[tool:script]]` rows only — `run_line_ok` refuses
`case` by non-membership (`case` is in no run alphabet —
probe-verified) and run lines propose regardless. Self-contained
single row, no preset state: `case a)b in *) rm tmp:v;; esac` is 33
bytes, inside `SCRIPT_BYTES_MAX`/`SCRIPT_LINES_MAX`. Literal `>` is
still caught scan-level (row-global `>` → Mutating before any stage
logic), so the mint is verb-level + assign-level, not redirect-level.
Interactive heads inside the hidden list still refuse mid-run under
the SCRIPT_CAP re-gate (:10978). `$(…)`-minted `)`-words stay gated —
the `$(` marker's `$` trips every skipped-span check.

**Closure.** (a) Minimal/consistent: the `)`-hunt must not fire
inside a word. For `case` heads, consume the space-delimited WORD
and the `in` token (same-segment rest or next segment) BEFORE
hunting `)` — mirror `u30_parse_case`'s own two-word grammar — or
fail closed when `)` lands mid-word before `in` (`)`-words are
pathological; over-gating them costs nothing). (b)
Structural/defense-in-depth: `dispatch` already re-gates Interactive
heads under SCRIPT_CAP (:10978); arm a `SCRIPT_RO` flag on the
UNGATED ReadOnly exec leg (toolcall.rs:2833) — distinct from the
consented-Mutating path — and refuse `script_head_class ==
Mutating` heads under it. Every future census miss then lands on a
refusal instead of a mint: the whole class dies at dispatch.

## Structural verdict (mandated item 3)

An allow-list classifier on PRE-expansion bytes CAN be sound: it is a
conservative over-approximation, and over-gating is always the safe
direction. But this is the THIRD consecutive C2/C3 admit in the
chain (xargs re-head → skipped-assign `$` → `)`-word), each produced
by the same architectural shape: the census maintains a PARALLEL
grammar — its own skip/re-head/delimiter-hunt rules — that must
predict `dispatch_line`/`u30_parse_case`/`u30_arm_head` tokenization
byte-for-byte. Where last round's corrective shared a primitive
(`stage_verb_rest`/`run_assign_shape` — one shape predicate on both
sides), the hole class closed; where the census kept census-only
logic, the desync survived — the `)`-hunt has no dispatch twin
(`u30_arm_head`'s `)`-scan applies at arm position only, skips
`[`-classes and `$(` spans, and never sees the WORD). Soundness by
patching is possible but asymptotic: each fix closes the enumerated
miss while the parallel grammar stays divergent. Soundness that
doesn't depend on census completeness requires the dispatch-side
gate (closure (b)) — filed here as part of the finding per the
lane's structural-verdict mandate.

## Return-path table (mandated item 1)

`script_gate` (:2362-2397): `Bytes` (`len > SCRIPT_BYTES_MAX` = 79,
pre-scan) / `Lines` (`> SCRIPT_LINES_MAX` = 8) / first non-ReadOnly
row's class / `ReadOnly` on exhaust. Row splitting `\n`/`\r`/
`\r\n`-as-one ≡ `exec_script` (:9846-9891) — parity re-derived;
`exec_script` additionally refuses any byte outside `0x20..=0x7e`
(`script: bad byte`), so 0x01/0x02/`\t` can never ENTER a dispatched
row (the census's sentinels are normalization-internal).

`script_row_class` row scan (:2411-2548, into `nbuf [u8;86]`): quotes
stripped; `;`/`&&`/`||` → 0x02; `|`/raw-0x01 → 0x01; `$(`/`${` →
2-byte `$(` marker + `script_subst_arm` depth-1 re-census (the `$`
byte survives INTO nbuf → every skipped span stays `$`-checked);
unquoted `>` → Mutating; `[[tool:` → NestedTool; `#` iff seg-start
or space-led → comment break. nbuf can't saturate: a row is ≤79 < 86
bytes, so no truncation hole exists.

Stage loop (:2550-2668) over `0x02` segs × `0x01` stages:

1. empty stage → `continue` — nothing dispatched, consistent.
2. `run_assign_shape(&rest[..head_end])` → skip the word;
   `rest[..head_end].contains(&b'$')` → Mutating BEFORE either exit
   (the r3c hoist — VERIFIED intact); then non-space → re-head
   `continue`; none → ReadOnly (assign-only exhaust — var-table
   sanction, `u19_assign`/`u19_store` bounds name ≤24 / val ≤64 /
   16 slots).
3. `if`/`while`/`then`/`do`/`else` head → non-space re-head
   `continue`; none → ReadOnly (a bare keyword refuses the same at
   dispatch — stray/malformed).
4. `case`/`in`/head-`)` → head-`$` → Mutating; `position(')')` on
   `rest` (head INCLUDED) → `rest[..p]`-`$` → Mutating → re-head
   `rest[p+1..]` past spaces → `continue`; `None` → `rest`-`$` →
   Mutating else ReadOnly. **— the finding: the hunt treats a `)`
   inside the `case` WORD as a pattern boundary, splitting mid-word
   and dropping ` in PAT) CMD` from the census entirely.**
5. default → `script_stage_class(head, &rest[head_end..], si > 0)`.

`script_stage_class` (:2719+): head-`$` → Mutating; head table
(TOOL_RUN_VERBS + `run`/`kill`/`source`/`.`/`eval` → Mutating;
`edit`/`ed`/`ask`/`tool`/`toolrep`/`toolseq` → Interactive);
`echo`/`history` `tail_dollar_sourced` → Mutating; `history` trim ==
`-c` → Mutating; `trap` non-bare/non-`-p` tail → Mutating; `xargs` →
`consume` → Mutating / `stage_verb_rest(arg)` inner-head resolution /
`$` check on the skipped span HOISTED above `inner_head.is_empty()`
ReadOnly (the r3c fix — VERIFIED intact) / recurse; default →
ReadOnly. The default leg leaves tails uninspected — sound only
because every Mutating verb sits in the head table, `>` is caught
row-scan-level, and `$`-sourced tails are tail-checked for the two
verbs whose tails mint (`echo`/`history`).

`stage_verb_rest`: the ONE shared primitive — leading-assign skip +
`$` checks, used by `script_stage_class` and `run_stage_verb` alike.

## Confirmed closures (re-derived at review HEAD)

### (a) r3c's three `$`-hoist legs — VERIFIED intact

- Stage-loop assign skip: `rest[..head_end].contains(&b'$')` fires
  before both exits (:2587); every pinned Mutating shape
  (`x=$(echo a rm tmp:v)`, `x=$v`, `x=${v}`, `x=1 y=$(…)`,
  `x=$v echo`, the `)`-arm sweep shapes `case x in a$v) rm;; esac`)
  still classes Mutating — probe-verified.
- `)`-arm head-`$` (:2633) and skipped-span `$(` (:2638, :2653)
  checks present.
- `xargs` arm: the skipped-span `$` check precedes the
  `inner_head.is_empty()` ReadOnly return — ordering needle
  re-derived.
- Honest non-`$` legs stay ReadOnly (`x=1`, `xargs X=1`,
  `case x`, `for f in $(ls tmp:)`) — no over-gate regression.

### (b) consume seat + shared head-resolution — VERIFIED unchanged

- `si > 0` ≡ dispatch `PIPE_IN_ACTIVE = j > 0`; consume-seated
  `xargs` Mutating; `cat tmp:f | xargs echo`/`history`/`trap`/`X=1`
  all probe-verified Mutating. `cmd_xargs` re-enters `dispatch`,
  never `dispatch_line` — composed text can't mint stage boundaries.

### (c) re-entry census 8/4/4 — VERIFIED non-vacuous

- Re-derived: `dispatch_line(` ×8, `dispatch(` ×4,
  `u36_trap_deliver(` ×4 in shell/src/main.rs; ×0 in shared/src.

### (d) legs newly swept this round — VERIFIED consistent

- nbuf saturation is unreachable (row ≤79 < 86) — no truncation
  desync.
- `!` negation is REPL-only (`u28_expand` runs at REPL entry
  :14180+, not in script rows).
- Trap arms are unreachable under script rows — arming is
  Mutating-gated and `u36_trap_deliver`'s four sites are def +
  SCRIPT_CAP-suppressed/REPL.
- `u25_subst_close` ≡ `run_subst_close` — verbatim twins
  (balanced, quote-suppressed, nested `$(` → TooDeep).
- `u27_glob` can't mint verbs or sentinels — only `tmp:`-prefixed
  unquoted-metachar tokens glob; non-printable names → BadName;
  output is `tmp:`-words ASCII-sorted.
- `elif`/`until`/`select`/`{`/`}`/`command`/`builtin`/`time`/`!`/
  backtick/`<`/here-docs — absent from both grammars →
  unknown/stray refusals both sides.
- `for`'s rest is items on both sides (`for f in a)b *) rm` — `rm`
  is an item, never dispatched).
- `)`-variants that DO land at arm position — `[`-class `)`s,
  `(`-openers, `in`-carriers, `)`-headed segments — all re-head to
  the true list (over-gate).
- A `$(`/`${` marker inside any skipped span carries its `$` →
  Mutating at every `$`-checked leg.

### (e) audit-class census over the touched code

- The finding is a fresh C2/C3 instance (census-incomplete admit via
  parallel-grammar desync) — the third consecutive round this class
  produced a major.
- C9: no arithmetic added or changed. C10: conformant (pins are
  behavioral). C7: `U21_CONSUME: [&[u8]; 15]` convention unchanged.
  C14: the `)`-arm comment (:2618-2625) describes the intended
  mechanism accurately for arm heads — it doesn't claim word-
  position `)`s in `case`'s WORD are handled, and they aren't.

## Artifacts

- Pins: `kernel/tests/r01a-host/src/r_shell_r3cc_rev1.rs` —
  `pub mod r_shell_r3cc_rev1;` at lib.rs END.
- Ledger: `| shell-r3cc-rev-1 |` appended at END of
  `TRACK-U-NATIVE-USERLAND.md`.
- Sidecar: `kernel/logs/solo-integration/shell-r3cc-rev-1.cmd.txt`.
- Re-aims: last-mod/last-row pins tripped by this lane admit
  `r_shell_r3cc_rev1` / `| shell-r3cc-rev-1 |` with
  `// Re-aim (shell-r3cc-rev-1)` markers — equal-or-greater, nothing
  weakened.
