# G22-R1-CORR — corrective for G22-REV-1 (`[[tool:script]]` union census)

Lane: `g22-r1-corr` · branch `corr/g22-r1` · one commit `g22 r1 corr: ×N` ·
cut from `hoplite/parion-f1e092d0` at tip `8f0ee2a9`. Subject: the
g22-rev-1 discharge (`docs/g22-rev-1.md`) against the merged
`[[tool:script]]` lane — the union census classed stage heads on
AS-WRITTEN text while `dispatch_line` re-derives every verb
POST-expansion. Zero `kernel/src` bytes. Writes:
`shared/src/assist_toolcall.rs` (the census itself),
`kernel/tests/r01a-host/src/r_g22_r1_corr.rs`, `pub mod
r_g22_r1_corr;` at lib.rs END, this report, the sidecar, the
ledger row, `tools/run-ai-g22-tcg.sh` + `docs/g22.md` honesty
legs, and equal-or-greater re-aim repairs in `kernel/tests`.

## R-G22-REV-1-1 (critical → FIXED)

The census's `script_subst_arm` Ok arm skipped the `$(` span
without copying anything to `nbuf`, so a stage's head classifier
saw only post-span text — `$(echo rm) tmp:v` censused a head of
`tmp:v` while `u19_expand` mints `rm` at dispatch, and `$NAME`/
`${x}` bytes rode the default read path into head position.
Separately, `echo`/`history` run their own post-strip
`arg.find('>')` scans on EXPANDED args — `echo $x` /
`echo $(history)` minted `>`/`>>` writes the `>` byte-scan
never saw.

**Fix — mark derived text, gate the expansion surface:**

1. **The `b'$'` marker.** Both `$(` arms of the row scan
   (quoted-delimiter arm ~assist_toolcall.rs:2146 and unquoted
   arm ~:2193) write one `b'$'` byte into `nbuf` at the span's
   position instead of nothing. The stage classifier now sees
   "expansion was here" verbatim — `$(echo rm) tmp:v`'s head is
   `$`, never `tmp:v`. `$NAME`/`${x}`/`$$`/`$?` already copy
   their `$` byte verbatim, so every expansion form carries the
   same marker.

2. **`script_stage_class` — the new per-stage rule**
   (~assist_toolcall.rs:2362):
   * `head.contains(&b'$')` → Mutating — a `$`-bearing head is
     derived text whose dispatched verb the as-written class
     never saw (`x=rm; $x tmp:v`, `x=rm\n$x tmp:v`, `x=rm &&
     $x tmp:v`, `x=rm; ${x} tmp:v`, `$(echo rm) tmp:v`,
     `$(echo rm) tmp:v; ls`, `$(echo rm) tmp:v | wc`).
   * `(head == "echo" || head == "history") &&
     tail.contains(&b'$')` → Mutating — only those two verbs
     run post-strip `>` arg scans (`shell/src/main.rs` echo
     :4272, history :10553), so expansion output can mint
     `>`/`>>` into `u14_write_gate` (`x=$(cat tmp:f); echo $x`,
     `echo $(history)`, `echo $(cat tmp:f)`, `x=3; echo $x`,
     `count=$(ls tmp:); echo $count`, `x=rm; history $x`).
   * `head == "history" && arg == "-c"` → Mutating — see
     R-G22-REV-1-2.
   * `script_head_class` result is consulted between the two —
     a Mutating/Interactive head never weakens (the `$` check
     runs FIRST so expansion can't launder a mutating head into
     a weaker class, and a gated head can't be laundered out by
     a `$`-less tail either — `class != ReadOnly` short-circuits).

3. **The `case`/`in`/`)` delimiter rule** (~:2293) — a THIRD
   hole class the review did not enumerate, found under the
   corrective: `case` arm LISTs dispatch as real segments
   through `;;` separators (u30, merged `09712fe0`) — the
   census head `case` was ReadOnly while `case a in a) rm
   tmp:v;; esac` runs `rm` at dispatch. `case`/`in` heads and
   any head carrying `)` now re-class the text after the `)`
   boundary — the arm's own verb (`case a in a) rm tmp:v;;
   esac`, `case $v in a) rm tmp:v;; esac`, `case a in a|b) rm
   tmp:v;; esac` all gate; `case x` stays ReadOnly).

**Sanctions hold** (equal-or-greater, never over):

* the var-table sanction — `set`/`export`/`unset`/`NAME=VAL`
  heads never reach the new rules (assign-skip), and `x=$(cat
  tmp:f)` keeps the marker INSIDE the assign word so it skips
  too;
* var-expanded args through verbs with no `>` arg scan stay
  read — `x=tmp:; ls $x`, `x=$(cat tmp:f); wc $x`, `ls $$`,
  `wc $?`, `x=3; ls $x | head -1` — the expansion is visible
  to the user and the verb's own arg scan can't mint a write;
* truncated `case x` and the dead-at-dispatch verbs
  (`elif`/`until`/`eval rm tmp:v`) stay in the unknown-read
  default — dispatch's own `unknown command` lands inline;
* `quit`/`exit`, `for`/`if`/`while` pure-read shapes, `ls`/
  `cat`/`grep`/`wc` pipes — unchanged.

**Equal-or-greater:** every pre-existing Mutating/Interactive/
NestedTool/Lines/Bytes verdict is intact — `;`/`&&`/`||`/`|`
tails, construct-rest re-classification, quoted `>` (echo's own
scan), `run`/`kill`/`source`/`.`, `edit`/`ed`/`ask`/`tool`/
`toolrep`/`toolseq`, unquoted `[[tool:`, unclosed/too-deep `$(`
over-gates — all pinned verbatim.

**Boundary unchanged:** u21's produce/consume census still owns
the `|` refusal at dispatch — `$(echo rm) tmp:v | wc` now
verdicts Mutating at the census (it rides the consent path
rather than needing the dispatch-time refusal to see it).

## R-G22-REV-1-2 (minor → FIXED)

`history -c` (`shell/src/main.rs`:10545 `HISTORY_TOTAL = 0;
HISTORY_LENS = [0; HISTORY_MAX];`) clears the process-local
audit ring — evidence-of-execution, not the var-table sanction's
session-state writes. The `history` arm of `script_stage_class`
gates `arg == "-c"` → Mutating (`history -c`, `history -c; ls`
gate; `history`/`history $x` handled by the tail rule).

## Verbatim verdicts at the new truth

```
script_gate("x=rm; $x tmp:v")                == Mutating   (was ReadOnly)
script_gate("x=rm\n$x tmp:v")                == Mutating   (was ReadOnly)
script_gate("x=rm && $x tmp:v")              == Mutating
script_gate("x=rm; ${x} tmp:v")              == Mutating
script_gate("$(echo rm) tmp:v")              == Mutating   (was ReadOnly)
script_gate("$(echo rm) tmp:v; ls")          == Mutating   (was ReadOnly)
script_gate("$(echo rm) tmp:v | wc")         == Mutating   (was ReadOnly)
script_gate("x=$(cat tmp:f); echo $x")       == Mutating   (was ReadOnly)
script_gate("echo $(history)")               == Mutating   (was ReadOnly)
script_gate("echo $(cat tmp:f)")             == Mutating   (was ReadOnly)
script_gate("x=3; echo $x")                  == Mutating   (was ReadOnly)
script_gate("count=$(ls tmp:); echo $count") == Mutating   (was ReadOnly)
script_gate("x=rm; history $x")              == Mutating
script_gate("history -c")                    == Mutating   (was ReadOnly)
script_gate("case a in a) rm tmp:v;; esac")  == Mutating   (was ReadOnly)
script_gate("case $v in a) rm tmp:v;; esac") == Mutating
script_gate("case a in a|b) rm tmp:v;; esac")== Mutating
script_gate("x=$(cat tmp:f)")                == ReadOnly   (assign-skip)
script_gate("x=$(cat tmp:f); wc $x")         == ReadOnly   (sanction)
script_gate("x=tmp:; ls $x")                 == ReadOnly   (sanction)
script_gate("set X=1" / "export X=1" / "unset X") == ReadOnly
script_gate("case x")                        == ReadOnly
script_gate("elif x" / "until ls; do ls; done" / "eval rm tmp:v") == ReadOnly
script_gate("quit" / "exit")                 == ReadOnly
```

## Consequential honest-leg updates

* `tools/run-ai-g22-tcg.sh`: the TCG read-only leg `x=3; echo
  $x; ls tmp: | head -1` would now gate (the `echo $x` stage).
  Re-aimed to `x=tmp:; ls $x | head -1; echo done` — still an
  assign + a var-expanded arg through `ls` (no `>`-scanning
  verb) + a pipe + an echo row: 3 rows, `script lines=3 err=0`,
  no TOOL_CONFIRM. All 11 occurrences + comments + expected
  emits updated; the gated legs unchanged.
* `docs/g22.md`: the legs table now names the re-aimed leg and
  records the class change (echo/history `$`-args joined
  Mutating).
* `user/ask` NoConfirm legs unchanged — the ask-side
  `Mutating` legs (rm-head unions) verdict identically; the
  `[[tool:script|ls tmp:]]` read leg stays ungated.

## Pins

`kernel/tests/r01a-host/src/r_g22_r1_corr.rs` (8 tests):
`closed_holes_mutating` (the review's verbatim escapes + the
case-arm class at Mutating), `sanctions_hold_readonly`,
`gated_classes_held`, `mechanism_needles_verbatim` (the marker
×2, `script_stage_class` rules, case/`)` re-entry, dispatch
needles unchanged incl. `HISTORY_TOTAL=0;HISTORY_LENS=[0;
HISTORY_MAX];`), `runner_leg_reaimed`, `own_artifacts`,
`re_aims_equal_or_greater`, `kernel_src_zero_drift`
(246/147,824/570/135).

## Re-aims (equal-or-greater)

* `r_g22.rs` — the census pin's three ReadOnly rows that now
  gate (`x=3; echo $x`, `count=$(ls tmp: | wc); echo $count`,
  `for f in $(ls tmp:); do echo $f; done`) moved to a Mutating
  table at the new truth; the read table re-seeded with `ls`/
  `wc`-verb equivalents (`x=3; ls $x`, `count=$(ls tmp: | wc);
  wc $count`, `for f in $(ls tmp:); do ls $f; done`).
* `r_g22_rev1.rs` — `hole_verdicts_pinned_at_merged_truth`
  rewritten: every hole row now asserts Mutating (the test is
  the rollback tripwire), the sanction rows re-seeded at
  ReadOnly, the pipe-boundary assert flipped to Mutating, the
  mechanism needles → the marker shape (`nbuf[nlen]=b'$'` ×2,
  `i=close+1;continue;` ×4, `script_stage_class` rules,
  `case`/`)` rule), own-artifact asserts → disjunctions,
  needle loop scoped to the review row, (file,N) + usize +
  escaped-string tables re-derived.
* Sweep — 14 SUCCESSORS unions +1 member +1 size
  (48/67/60/58/55/54/46/45/50/51/49/44/61/63), 16 FAMILIES +1
  `| g22-r1-corr |` member, LAST_OK 43→44, ~140 last-row
  admissions + ~80 last-mod disjunctions across the whitelist
  (`starts_with`/`contains`/`==`/`Some(..)`/`m.trim()`/
  `*last_mod`/`lib[last_pos..]` variants), 38 multi-`||` inline
  tails extended in place, nine-file census
  `[66usize,59,57,54,53,50,60,62,49]`→`[67usize,60,58,55,54,51,
  61,63,50]` + `(path,n)` tuples in r_fp_rev1/r_g22_rev1/
  r_shell_rev1/r_vfs2_rev1/r_plat_wire2_rev + 3 string mirrors
  + r_g22_rev1's escaped form.

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 cargo test
--manifest-path kernel/tests/r01a-host/Cargo.toml --lib` GREEN
+ `tools/check-abi-freeze.sh` PASS + `cargo check` clean —
verbatim in sidecar
`kernel/logs/solo-integration/g22-r1-corr.cmd.txt`. TCG runner
re-aimed but not re-run (host-side census surface).

Honest bounds: `eval`/`elif`/`until` stay ReadOnly — dead at
dispatch today (U31 will carry them when they gain arms). The
`case`/`in`/`)` rule over-gates a bare `)` head on a
non-`case` stage (`a) rm` is an unknown command at dispatch) —
sanctioned over-gate, never under-gate.
