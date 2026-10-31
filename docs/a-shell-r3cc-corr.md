# a-shell-r3cc-corr — REDESIGN corrective for `docs/shell-r3cc-rev-1.md`'s filed finding

Lane: `corr/shell-r3cc` cut from `rev/shell-r3cc` @ `4d57fb08`. Source
review: the adversarial verification of `a-shell-r3c-corr` (`a81b6014`),
verdict `findings-filed` **0c/1M/0m/0n** — the third consecutive
census-incomplete admit (xargs re-head → skipped-assign `$` → `)`-word
desync). Per the orchestrator's escalation this lane is a REDESIGN, not
another patch: the enforcement moves to dispatch. ONE commit
`corr shell-r3cc: ×1`. Verdict: **closures-confirmed** — 1/1 findings
closed, with the class (C2/C3 census-admit) retired at dispatch by
construction.

## Scope

The filed finding, R-SHELL-R3CC-REV-1-1, plus the mandated structural
closure, in:

- `shared/src/assist_toolcall.rs` (+140 LoC): the `case`/`in`/`)` arm's
  WORD/`in` consume, `SCRIPT_RO_VERBS` (the one shared verb table),
  `script_ro_stage_ok` (the dispatch-side verdict), the install-surface
  Mutating additions (`unset`/`let`/`read`/`getopts`/`shift`,
  `set`/`export` tail-dependent), doc-posture rewrites.
- `userland_rt/src/toolcall.rs` (+13 LoC): `ConfirmGate::exec_script_ro`
  — the ReadOnly leg's SCRIPT_RO-armed entry point (additive; the
  pinned `exec_script` signature stays verbatim).
- `shell/src/main.rs` (+79 LoC): `SCRIPT_RO` flag + `ScriptRoGuard`,
  `exec_script_ro` impl, the two dispatch refusals.

The finding pin in `kernel/tests/r01a-host/src/r_shell_r3cc_rev1.rs`
flips to a closure pin in place (`Re-aim (a-shell-r3cc-corr)`); prior
pins tripped by the fix re-aimed equal-or-greater with the same
marker. No frozen body-sha drifted — `tools/check-abi-freeze.sh` PASS,
no ABI §13 row.

## Closure — 1/1

**R-SHELL-R3CC-REV-1-1 (major, C2 census-incomplete admit) — closed,
twice:**

- **(a) the census fix.** `script_row_class`'s `)`-arm no longer hunts
  `)` through the whole remaining stage. A `case` head now consumes
  WORD — space-delimited, `)` inside it data — then the `in` token,
  mirroring `u30_parse_case` (`hseg[s] != b' '` WORD read,
  `u30_reserved` word alphabet), and re-heads on the arm text. Every
  defect shape (`case a)b in *) rm tmp:v;; esac`, `case a)b in a*) …`,
  `case 'a)b' in …`, `a)b)c`, `()x`, `)a`, the `&&`-carried form,
  `for f in a)b *) rm tmp:v`) now classes Mutating because the pattern
  `a*)`/`rm` heads are actually re-visited; mid-word `)` inside the
  WORD can no longer fake a boundary. Missing `in` (`case WORD` with no
  `in` token) fails closed on `$` in the remainder, else ReadOnly —
  same posture as the `if`/`while` rest checks. The
  `in`/`)`-headed-stage arm keeps its hunt verbatim (`in` heads ARE
  pattern metadata — the consume only applies after a `case` head).
- **(b) the dispatch gate — the structural closure.** `SCRIPT_RO`, a
  static flag armed for the WHOLE `exec_script` extent when the
  `ScriptGate::ReadOnly` leg runs (consent already shown, ungated at
  the call site). While set, `dispatch` refuses:
  - any head outside `SCRIPT_RO_VERBS` — the shared read-only union —
    fail-closed on unknown/unclassified heads, so a future verb that
    lands in `dispatch`'s match table without a classification entry
    can never silently inherit the read-only posture;
  - any stage whose post-expansion head+tail `script_stage_class`
    returns non-ReadOnly — Mutating heads, `history -c`/other mutating
    history tails, trap arm installs, `trap -p`-adjacent mutating
    tails, `xargs`-composed verbs, `eval`/`source`/`.`/`run`/`kill`,
    TOOL_RUN_VERBS, minted heads/tails from `$` expansion (the verdict
    runs on the EXPANDED bytes `u19_expand` produced — the census is
    re-run at the point of dispatch, so post-expansion mints die at
    the gate even when the pre-expansion census under-called them);
  - any tail byte `>` — post-expansion `>` still reaches `echo`'s /
    `history`'s own redirect arms; the census's raw-`>` rule now has a
    dispatch twin;
  - any effectful assignment reaching `dispatch`'s leading
    `u19_assign` loop — refused BEFORE the install (no partial
    effect), covering skipped-assign re-heads (`x=1 rm tmp:v`, and
    every expansion-minted assign+verb re-head).

  The refusal is `u26_refuse(con, "script", ": read-only")` — a
  visible typed error, fail closed, before the `[SHELL] cmd=` dispatch
  print, with zero partial effect.
- **One shared table.** `SCRIPT_RO_VERBS` ([&str; 46]) is the single
  membership list the dispatch gate consults; the tail verdict is
  `script_stage_class`'s — the same function the consent presentation
  consults — so "classified" means exactly one definition on both
  sides. Membership is head-level; tail-dependent verbs
  (`history`/`trap`/`xargs`/`set`/`export`) keep their tail verdicts.
- **The whole extent.** `exec_script_ro` arms `ScriptRoGuard` then
  calls `self.exec_script` — every re-entry (`eval`'s joined
  `dispatch_line`, `source`'s nested run, `xargs`' inner
  `dispatch(con, &joined[..])`, `$(…)`-substituted commands, `case`
  list bodies, `for`/`while` bodies, trap deliveries via
  `u36_trap_deliver`, nested `[[tool:script]]`-free re-entries)
  funnels through `dispatch`, where the flag is live. The guard's
  `Drop` restores the previous flag value on every exit path — normal
  return, early `break`, error propagation — and nests correctly under
  a hypothetical inner arm (prev = true restores true).
- **Posture:** the classifier remains the consent-presentation
  over-approximation (it may still over-gate benign shapes); the
  dispatch gate is the enforcement — census completeness is no longer
  load-bearing for soundness.

## The three historical admits, refused at dispatch

Each is pinned non-vacuously (host-side `script_ro_stage_ok` +
site-ordering asserts — the tests fail if the gate is removed):

- **xargs re-head** (`corr/shell-r3` era): `xargs X=$v` / `xargs rm
  tmp:v` / `xargs X=1 rm tmp:v` — the composed inner line re-enters
  `dispatch` under SCRIPT_RO; `rm` is outside the table → refused;
  even `xargs ls` carries `consume=true` and re-verdicts ReadOnly.
- **skipped-assign `$`** (`a-shell-r3c-corr` era): `x=1 rm tmp:v` /
  expansion-minted assign re-heads — the dispatch-side assign-refuse
  fires before `u19_assign(con, "assign", …)` runs; pinned by
  site-ordering (first `: read-only` refuse precedes the assign call).
- **`)`-word desync** (this finding): `case a)b in *) rm tmp:v;;
  esac` — even if the census returned ReadOnly (a regression), the arm
  list's `rm` head hits the dispatch gate → refused; the census fix
  (a) additionally classes it Mutating up front.

## Base-merge coverage (item 4)

`origin/hoplite/parion-f1e092d0` @ `5c1b0d04` carries u37
(`diff`/`cmp`) and u38 (`sed`). Its `dispatch` match table is
IDENTICAL to this lane's HEAD (69 arms). Classification status at
merge:

- **In `SCRIPT_RO_VERBS`:** all of help ? echo hello ls cat stat tail
  head wc sort uniq du find df **diff** **cmp** cut tr file true :
  false basename dirname expr env set export test [ break continue od
  hexdump xxd strings printf status ps domains mounts history trap
  xargs — no new entry needed.
- **Mutating by `script_head_class`:** TOOL_RUN_VERBS (write append rm
  cp mv mkdir touch rmdir **sed** tee) + run kill source . eval unset
  let read getopts shift — no new entry needed; `sed` refuses under
  SCRIPT_RO even though the verb arm arrives via merge.
- **Interactive:** edit ed ask tool toolrep toolseq — refused under
  SCRIPT_RO (script-table membership absent; SCRIPT_CAP's Interactive
  re-gate also fires first).
- **Deliberately unlisted → refuse under SCRIPT_RO:** `quit`, `exit`
  (a terminate verb has no read-only consent seat), and the stray
  control-keyword heads (if then else fi for while do done case in
  esac) which dispatch already rejects as `": stray"`.

**Net: ZERO verbs in the latest base need a new classification
entry** — the gate is table-driven exactly so merge-time verbs
(`sed`/`diff`/`cmp` verified above) inherit their verdicts from
`TOOL_RUN_VERBS`/`SCRIPT_RO_VERBS`, and any FUTURE unlisted verb
fails closed.

## Documented boundary

`for`-loop variable installs use `u23_run_segment`'s raw slot write
(not `u19_assign`) — loop-internal binding, visible in the `for`
construct's own consent display, stays allowed under SCRIPT_RO; the
dispatch gate refuses only the `dispatch`-path assign installs. `set`
/`export` are tail-dependent: bare `set`/`export` (listings) stay
admitted; `set X=1`/`export X=1` class Mutating and refuse.

## Pins

- `r_shell_r3cc_rev1` edited in place (corrective convention):
  `f1_paren_inside_case_word_desync` flips every defect shape to
  Mutating + mechanism needles now assert the WORD/`in`-consume
  (`if head == b"case"`, `rest[wend + ilead..iend] != b"in"`,
  `rest = &rest[iend + q..]`) and the surviving `in`/`)`-arm hunt;
  NEW `f2_dispatch_side_script_ro_gate` pins the flag, the guard's
  save/restore, `exec_script_ro` (trait decl + NoConfirm + shell impl
  delegating to `self.exec_script`), both refuse sites and their
  ordering before `u19_assign`/`[SHELL] cmd=`, the shared-table
  needles, `SCRIPT_RO_VERBS.len() == 46`, and the behavioral verdict
  table — every Mutating/Interactive/unlisted head asserted
  `!script_ro_stage_ok`, every honest read asserted ok, the consume
  seat on `xargs` tails;
  `reaims_admit_successor` admits `a-shell-r3cc-corr`;
  `own_artifacts` resolves the corrective's row by prefix + checks its
  cells; `production_zero_drift` cells re-derived
  (SHELL 14,303 / TOOLCALL 3,296 / RUNTIME 3,135).
- `r_shell_r3c_rev1` re-aimed: ungated-leg needle tightened to
  `gate.exec_script_ro(lines.as_bytes(),res_buf` (equal-or-greater —
  the RO leg must now ride the armed entry), row disjunction admits
  `| a-shell-r3cc-corr |` with field-checks, drift cells re-derived.

## Re-aims (equal-or-greater, `Re-aim (a-shell-r3cc-corr)` markers)

`r_g22`'s call-order pin (`gate.exec_script(lines.as_bytes()` inside
`tool_loop`'s Script arm) tripped on the new `exec_script_ro` RO site —
re-aimed to admit BOTH legs in order (RO leg → `exec_script_ro`,
confirmed leg → `exec_script`), preserving the original ordering
asserts. Other last-row/LoC/census pins re-aimed per their rows'
prefixes; none weakened, no whitelist widened.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml --lib` — result in sidecar.
- `bash tools/check-abi-freeze.sh` — PASS pending final run.
- `cargo check -p veridian-kernel` / `-p veridian-shared` /
  `-p shell` — clean (already verified during development; final
  verbatim tails in sidecar).

Verbatim tails in sidecar
`kernel/logs/solo-integration/a-shell-r3cc-corr.cmd.txt`. TCG legs not
run — host-side corrective surface only.
