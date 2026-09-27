# shell-ro-gate-rev-1 — adversarial REVIEW of `a-shell-r3cc-corr`

**Lane:** `rev/shell-ro-gate` — cut from `origin/corr/shell-r3cc` @ `33628e0a`
(`corr shell-r3cc: ×1`; report `docs/a-shell-r3cc-corr.md`, claim
`closures-confirmed` 1/1 for R-SHELL-R3CC-REV-1-1; priors
`docs/shell-r3cc-rev-1.md`, `docs/a-shell-r3c-corr.md`,
`docs/shell-r3c-rev-1.md`, `docs/a-shell-r3-corr.md`,
`docs/shell-r3-rev-1.md`).

**Review HEAD:** `33628e0a` — the REDESIGN corrective: a dispatch-side
`SCRIPT_RO` gate. `ConfirmGate::exec_script_ro` arms `ScriptRoGuard`
(Drop restores) then delegates to `exec_script`; under the flag
`dispatch` refuses (a) heads not in the shared
`SCRIPT_RO_VERBS [&str;46]` table, (b) post-expansion non-ReadOnly
stages via `script_stage_class`, (c) minted `>` tails, and (d)
effectful assigns before `u19_assign`. The classifier is now
consent-presentation only.

**Verdict:** `findings-filed` — **0c/0M/1m/1n**.

**Structural call:** the enforcement design is **structurally
SOUND** — the dispatch-side gate is the load-bearing boundary and it
closes the whole class that produced three consecutive census-admit
majors (xargs re-head → skipped-assign `$` → `)`-word). Every
dispatch-reaching verb under a ReadOnly consent is re-judged on the
*expanded* head+tail by the same census the consent display ran,
against one shared 46-verb table, with unlisted heads failing closed.
One residual survives *outside* the dispatch funnel (the `for`
construct's own `u19_store`), filed as the minor below; it needs a
bounded fix, not a redesign.

---

## Findings

### R-SHELL-RO-GATE-REV-1-1 (minor) — `for`-loop variable installs persist post-run, bypassing the dispatch assign-gate

Under a ReadOnly consent, `for f in a b; do :; done` runs and leaves
`f=b` installed in `SHELL_VAR_*` **permanently** — observable at the
REPL (`echo $f` prints `b`) and through the `[[tool:vars]]` door —
until `unset` (a Mutating verb) or a same-name overwrite.

Mechanism, end to end:

- `script_gate(b"for f in a b; do :; done")` → `ReadOnly` (probe):
  the census's `for` stage falls through the keyword legs to
  `script_stage_class(b"for", b"f in a b", false)` → `for` is not a
  Mutating/Interactive head → ReadOnly; the `in` rest is item
  metadata (correctly — items are never commands).
- At runtime the construct is consumed by `u23_census`'s FOR arm
  (`shell/src/main.rs` :6944+): `u23_for_parse` bounds the name
  (`[A-Za-z_][A-Za-z0-9_]*` ≤24B) and each word (≤64B, ≤32 words),
  then the loop body calls **`u19_store(nm, &rest[o..o+l])` at
  :6954** — the *raw* slot writer — once per item, with **no
  save/restore and no `u19_unset` on loop exit** (`LOOP_ACTIVE=false`
  then `true` at :6977).
- `u19_store` writes `SHELL_VAR_NAMES`/`SHELL_VAR_VALS` directly and
  reuses a same-name slot via `u19_slot` — so a ReadOnly-consented
  script can **overwrite an existing session variable** the operator
  relies on later.
- The dispatch assign-gate never sees it: the gate lives *inside*
  `dispatch` (leading-`NAME=VAL` refuse before `u19_assign`), but
  construct executors do not dispatch — `for f in …` is consumed
  before any `dispatch` call and `for` is not (and need not be) in
  `SCRIPT_RO_VERBS`.
- Value content is consented-text-visible or file-derived:
  `for f in $(cat tmp:x)` classes ReadOnly (inner `cat` is
  read-only) yet installs file bytes — bounded at 64B/word — into a
  persistent var.

Policy inconsistency this creates: a bare `f=b` assign stage is
refused *effectful* at dispatch under `SCRIPT_RO`, while
`for f in b; do :; done` installs the same slot through the same
`u19_store` silently. The corrective's report documents this as a
"loop-internal binding" boundary — that claim is inaccurate: the
binding is NOT loop-scoped (POSIX `for` vars persist post-loop, and
this implementation performs no save/restore), so the documented
boundary mischaracterizes an actual persistent write.

Blast radius is why this is a minor, not a major: name is literally
in the consent text, values bounded (24B name / 64B value / 16
slots), no fs/IPC reach, no verb minting (the install doesn't
re-enter dispatch), and table-full refuses typed.

Closure options (either suffices): (a) save the slot's prior value
before the loop (`u19_slot`) and restore-or-`u19_unset` on every
loop exit — including the `return false`/early-break exits; or
(b) class `for`-headed rows Mutating in `script_stage_class` so the
construct requires Mutating consent like every other var-table
writer (`set`/`export`/`unset`/`let`/`read`/`getopts`/`shift`).

### R-SHELL-RO-GATE-REV-1-2 (nit) — RO consent refuses read-only expansions and benign verb forms mid-run

Deliberate, consistent, fail-closed — noted for completeness, not a
defect: under `SCRIPT_RO`, `echo $x`/`echo $(cat tmp:x)` are
refused (`tail_dollar_sourced` classes every `$name`/`${…}`/`$(…)`
echo/history tail Mutating — both census and dispatch agree), so a
genuinely read-only var read or read-only substitution needs the
Mutating consent to run at all. Symmetrically, unlisted but
read-only heads (`quit`/`exit`/`vars`, stray keyword heads, `history`
non-`-c` forms that cmd-level usage would refuse anyway) class
ReadOnly at census then refuse `script: read-only` at dispatch —
visible, no effect, safe direction. The over-gate is the design's
documented posture (the census can't see expanded bytes; the `>`
twin must refuse minted `>` tails) — the only cost is consent
granularity: an assistant proposing `echo $x` forces a Mutating
confirm prompt for what is structurally a read.

---

## Verification areas (1–6)

### 1. WIRING — `exec_script_ro` is the ONLY ReadOnly path ✓

Every `exec_script*`/`dispatch` reach enumerated across
`shell/`, `userland_rt/`, `assistant/`, `llm_agent/`:

- `ConfirmGate` impls: exactly two — `ShellConfirmGate`
  (`shell/src/main.rs:9682`) and `NoConfirm`
  (`userland_rt/src/toolcall.rs:2322`).
- `exec_script_ro` call sites: exactly one — `toolcall.rs:2847`,
  under `tc::ScriptGate::ReadOnly =>` in the script-call arm.
- `exec_script` call sites: exactly two — `shell:9961` (the RO
  impl's own delegation inside `ScriptRoGuard::arm()` scope) and
  `toolcall.rs:2914` (Mutating-approved, after
  `gate.propose()` → `Approve` → `confirm:` re-wrap → `parse_emission`
  re-parse → `ToolCall::Confirm{line}==eline` match). The ReadOnly
  leg never reaches :2914 — the `match` arms are exclusive.
- `NoConfirm::exec_script_ro`/`exec_script` both refuse
  `confirm-required` typed (trait-shape arms, unreached by
  `user/ask`'s console-less spawn anyway).
- `exec()`'s door path refuses Script/Run/Confirm/Edit/History/Vars
  `confirm-required` (toolcall.rs:2238+) — no door bypass.
- `dispatch` callers: REPL top-level, `u23_run_segment` (script
  segments incl. `&&`/`||`/`;` and pipe stages), `dispatch_line`
  (line exec + `$(…)` bodies), `cmd_xargs`'s composed line,
  `u26_run_file` (source/rc — Mutating consent or REPL only),
  `cmd_eval` (Mutating). All in-script reaches execute under
  `SCRIPT_CAP`+`SCRIPT_RO` armed.

### 2. FLAG SCOPE ✓

- `SCRIPT_RO` is `static mut bool` (shell:4947) armed per-gate by
  `ScriptRoGuard::arm()` (:4951) which stores the prior value and
  restores it in `Drop` — every exit (normal, early `return true`,
  `return false` script-terminate, error return) restores. Nested
  `exec_script_ro` is unreachable in practice (interactive heads —
  `ask`/`tool` — refuse under `SCRIPT_CAP` before the RO leg, so the
  tool_loop can't re-enter mid-script) but the guard's prev-restore
  is correct regardless.
- Panic: `panic = "abort"` in the workspace profile — a panic kills
  the process; no stale-flag reuse possible.
- Deferred work: `u36_trap_deliver` sites (:14282 REPL ERR, :14288
  REPL EXIT) are outside `exec_script`; the ERR-trap site inside the
  dispatch row (:11272) is suppressed under `SCRIPT_CAP`. Traps
  can't be *armed* under RO (`trap` non-`-p` tails → Mutating →
  refused). History `u28_record` runs only at REPL (:14260); aliases
  and functions don't exist. Single-threaded REPL blocks inside
  `cmd_ask` — no concurrent interactive commands.
- `SCRIPT_CAP` cleared at `exec_script` loop end; `SCRIPT_RO` clears
  when `exec_script_ro` returns — no dispatch runs between the two
  clears.

### 3. TABLE — `SCRIPT_RO_VERBS` is the single source ✓

`script_ro_stage_ok` (assist_toolcall.rs:2986) is the only
dispatch-side verdict: `head ∈ SCRIPT_RO_VERBS && !tail.contains('>')
&& script_stage_class(head, tail, consume) == ReadOnly`. Both the
consent census and the dispatch gate share `script_stage_class` /
`script_head_class` / `run_assign_shape` / `run_name_shape` /
`stage_verb_rest` — no parallel grammar.

Bypass enumeration, all closed:

- `$(…)` bodies → `dispatch_line` under both flags (u19_expand);
  minted heads re-classify post-expansion (e.g. `$(echo rm)` head
  `rm` → unlisted → refused).
- `xargs` → composed line re-enters `dispatch` (head+tail re-gated);
  `xargs` stage-class consumes Mutating when pipe-seated
  (`consume`≡`PIPE_IN_ACTIVE`) or when the inner head is Mutating;
  `xargs X=$v`-style minted assigns hit the pre-loop assign refuse.
- `eval`/`source`/`.`/`run`/`kill`/`let`/`read`/`getopts`/`shift`/
  `unset`/`write`/`append`/`rm`/`cp`/`mv`/`mkdir`/`touch`/`rmdir`/
  `sed`/`tee` → Mutating heads AND unlisted → double-covered.
- `>`/`>>` (incl. quoted `>` — quotes don't survive to dispatch) →
  tail-`>` twin refuses; here-docs/`<` don't exist in the grammar.
- `history -c` → stage-class Mutating; `history >f` → `>` twin;
  `history -d`/other → cmd-level usage refuse (no `-d` exists).
- `trap` bare/`-p` admitted (list); all install/clear tails Mutating.
- `set`/`export` bare admitted (list); any operand tail Mutating.
- `command`/`builtin`/`alias`/`function`/`cd`/`pushd`/`vars`/
  `sysinfo`/`search`/`pwd`/`sleep`/`watch` — no such shell verbs;
  unlisted heads refuse under RO.
- `echo`/`history` `$`-tails → `tail_dollar_sourced` → Mutating
  (nit R-SHELL-RO-GATE-REV-1-2 records the over-gate breadth).
- All 46 entries audited arg-form-exhaustive: `xxd -r` refuses at
  cmd level; `env X=1` usage-refuses; `printf` has no `-v`;
  `find` has no `-exec`; `sort` no `-o`; `cut`/`tr`/`od`/`hexdump`/
  `strings`/`cat`/`ls`/`stat`/`tail`/`head`/`wc`/`du`/`df`/`diff`/
  `cmp`/`file`/`grep`/`test`/`[`/`expr`/`basename`/`dirname`/`true`/
  `:`/`false`/`help`/`?`/`hello`/`status`/`ps`/`domains`/`mounts`/
  `uniq` are pure readers; `break`/`continue` set transient loop
  flags cleared on loop exit.
- **Sole residual:** `for`'s own `u19_store` — above.

### 4. DIFFERENTIAL HUNT

Host-probed via `tc::script_gate`/`tc::script_ro_stage_ok` (pins in
`r_shell_ro_gate_rev1.rs`). Every persistent-state writer
enumerated: `SHELL_VAR_*` writes only via `u19_store` (:6954 for,
:7460 dispatch assign) — the for-site is the finding. `u19_unset`
callers are Mutating verbs (`unset`, `getopts`'s `OPTARG`).
`HISTORY_*` writes: `u28_record` REPL-only + `cmd_history -c`
Mutating. `TRAP_*` writes: `cmd_trap` Mutating tails. Positional
frames: `u32_pos_install` runs only inside `u26_run_file` (source —
Mutating). No alias/function/cwd state exists. Transient flags
(`LOOP_*`, `PIPE_IN_ACTIVE`, `$?`) cleared/renewed by construction.
`for`-var aside: no ReadOnly-consented input produces tmpfs
write/delete, var/alias/function/trap/history/cwd change, or
effectful IPC (spawn/kill are Mutating).

### 5. FAIL-CLOSED QUALITY ✓

Refusals are visible (`u26_refuse` → `script: read-only` /
`script: interactive` typed lines + `[SHELL] script ro head=`).
Order is correct: the assign refuse fires **before** the
`u19_assign` loop — `X=1 Y=2 cmd` under RO installs *nothing*. Per
pipe stage the gate runs inside `dispatch` before the match arm, so
a refused stage never executes; earlier stages that did run were
independently proven read-only by the same gate (no partial
*effect*; partial *output* is unavoidable and harmless — refused
stages emit their own refusal). Gate fires before
`print("[SHELL] cmd=")` — a refused verb produces no dispatch trace
beyond the refusal.

### 6. PINS + MERGE COVERAGE ✓

- `f2_dispatch_side_script_ro_gate` (r_shell_r3cc_rev1) is
  non-vacuous: it pins the flag+guard+delegation chain, both
  `SCRIPT_CAP && SCRIPT_RO` refuse sites ordered before
  `u19_assign`/`[SHELL] cmd=`, the shared-table needles,
  `SCRIPT_RO_VERBS.len()==46`, and a behavioral
  `script_ro_stage_ok` admit/refuse table incl. all three
  historical census-admits — deleting the gate or narrowing the
  table trips it.
- This lane's `r_shell_ro_gate_rev1.rs` adds probes for the
  for-var residual (`script_gate("for f in a b; do :; done")` ==
  ReadOnly — the admitted shape), `script_ro_stage_ok(b"for", …)` ==
  false (construct never dispatched), and mechanism needles for the
  `u19_store` bypass — re-aim on fix.
- Merge-base `ef139f7c` vs `origin/hoplite/parion-f1e092d0`
  (`bc9f9239`): the dispatch match-table heads are byte-identical
  (empty diff) — u37 diff/cmp, u38 sed, g25 sysinfo, g26 search
  arrived before this lineage. The gate covers the merged table
  *by construction*: any verb landing on merge that isn't in the
  46-table fails closed under RO (sed → Mutating via
  `TOOL_RUN_VERBS`; sysinfo/search are `[[tool:*]]` door verbs, not
  shell verbs). No new-verb admit is possible without editing
  `SCRIPT_RO_VERBS` — which is the single point the next reviewer
  must audit anyway.

## Gates

```
$ cd /tmp && RUST_MIN_STACK=16777216 cargo test \
    --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib
… ok — see sidecar

$ bash tools/check-abi-freeze.sh
… PASS — see sidecar

$ cargo check -p veridian-kernel -p veridian-shared -p shell
… clean — see sidecar
```

Host pins: `kernel/tests/r01a-host/src/r_shell_ro_gate_rev1.rs`
(+`pub mod r_shell_ro_gate_rev1;` at lib.rs END). Re-aims
equal-or-greater, marked `// Re-aim (shell-ro-gate-rev-1)`: every
last-mod/last-row pin tripped by the END placements admits
`r_shell_ro_gate_rev1` / `| shell-ro-gate-rev-1 |`. Zero production
bytes. TCG legs not run (host-side review surface).
