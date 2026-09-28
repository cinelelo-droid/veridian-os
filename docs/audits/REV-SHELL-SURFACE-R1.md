# REV-SHELL-SURFACE-R1 — hostile re-review of `corr/shell-surface-r1`

**Lane:** `rev/shell-surface-r1` (branch `rev/shell-surface-r1`)
**Under review:** `corr/shell-surface-r1` — lane commit `f1f7e68e`, merged at `326b2d55` on `hoplite/parion-f1e092d0`. Reviewed at tip `14542dba` (two further merges `007d8510` userland-rt-r1 and `1c5a97d1`/`38d8c985`/`14542dba` re-aims sit above the reviewed merge — none touch `shell/src/main.rs`).
**Mode:** read-only on production files. Zero production bytes in this lane — pins + report + ledger + sidecar only.
**Verdict: SOUND — 0c / 0M / 0m / 2n.**

The corrective claims to close AUDIT-SHELL-SURFACE's F-SS-1..5 by mechanism and the seven n-notes by mechanism-or-documentation, in `shell/src/main.rs` (+205 LoC, 17,007 → 17,212). Every claim was re-verified at mechanism level against the merged tree, and the re-derived defect pins in `r_audit_shellsurf` were re-run against the pre-fix parent to prove they still fail unfixed. Merge fidelity: `git diff f1f7e68e 326b2d55 -- shell/src/main.rs` is empty — the corrective's production diff is preserved byte-for-byte; the merge added only concurrent lanes' census re-derivations.

## Attack axes

### (a) Is `pipe: nested` reachable for every nested-dispatch path? — CLOSED (complete coverage)

The `PIPE_*` statics have exactly ONE arming site — inside `u23_run_segment`'s pipeline executor, *after* the new guard (`7498–7505` guard `if unsafe { PIPE_CAP || PIPE_IN_ACTIVE }` → `pipe: nested` + `fail()`; reset at `7506–7510`). Censuses prove there is no arm-then-recurse-before-check path:

- `dispatch_line(` call-site census = 9 (1 def + 8 calls): the `$(` inner dispatch (9561, itself SubstNested/SUBST_CAP-gated), `cmd_time` (12292), the post-`y` confirmed line in `propose` (12519 — unreachable under capture since the new gate denies first), `u26_dispatch_row` for `source`/startup rows (14135), `cmd_eval` (16127), `u36_trap_deliver` trap text (16732), and the REPL (17171/17176). Every one re-enters `dispatch_line` → its segments route to `u23_run_segment` (call-site census = 3: def + the chain loop at 6509 + `u23_run_list` at 7622) → a pipeline-forming nested line hits the guard before any reset.
- `PIPE_CAP = `/`PIPE_IN_ACTIVE = `/`PIPE_OUT_LEN = `/`PIPE_IN_LEN = ` write sites exist only inside `u23_run_segment` (4+4+2+2); the sole other `PIPE_*` write is `PIPE_OFLOW = true` in `con_write` (a flag, not a reset).
- `nstages == 1` early-returns to `dispatch` *before* the guarded region — nested non-pipeline segments compose into the outer capture exactly as the report claims, and never touch `PIPE_*`.
- The named scenario is reachable and refused: `xargs` sits in `U21_CONSUME`, so `seq | xargs eval` mid-pipe composes `eval <row>`; a row `a | b` reaches `cmd_eval` → `dispatch_line` → the executor → `pipe: nested`. ERR-trap-in-source-in-xargs (`xargs source f`, a failed row fires `u36_trap_deliver` at 14142 → trap text `a | b`) refuses the same way. `TRAP_BUSY` flattens re-delivery, `EVAL_DEPTH`/`SOURCE_DEPTH` bound depth — the refusal cannot recurse.
- Ordering quibble resolved: the guard sits *after* the malformed/unsupported censuses, so a nested pipeline with bad grammar refuses `pipe: err malformed|unsupported` first — still a typed refusal with zero `PIPE_*` mutation. Sound either way.
- `pipe: nested` is written raw (`con_write(b"pipe: nested\r\n")`) rather than via `u21_err` — correctly so: `u21_err` emits `pipe: err <tag>`, a different string. Not a defect.

### (b) Does SubstNested cover all expand sites? — CLOSED (census-proven)

`u19_expand(` call-site census = 4 (1 def + 3 callers): `u30_expand` (the `case` WORD + arm-pattern expander, via `u23_exec`), `u23_run_segment`'s segment expansion (7319), and the `for`-head expander inside `u23_exec` (7679). All three gained `Err(U19ExpandErr::SubstNested) → u25_err(con, b"nested")` arms — and because `SubstNested` is a new enum variant in an exhaustive `match`, a fourth unhandled site could not compile. There is no fourth: every `$(` expansion in the shell routes through `u19_expand` (eval/time/source/trap/xargs text re-enters `dispatch_line` → per-segment `u19_expand`; `if`/`while` conditions and construct bodies route through `u23_run_list` → `u23_run_segment`; `case` through `u30_expand`; `for` through the head expander). The arm sits correctly between the `SUBST_CAP` self-guard and `SUBST_CAP = true`, gated on `PIPE_CAP || PIPE_IN_ACTIVE`. The `$((expr))` arithmetic arm at 9491 intentionally carries no pipe guard — it never dispatches or captures.

### (c) Can `!n` still wrap via a different fold? — CLOSED

`u28_expand` has exactly one digit fold (`spec.iter().all(|&b| b.is_ascii_digit())` → `checked_mul(10)`/`checked_add`); `!!` uses `HISTORY_TOTAL` directly, `!prefix`/`!?` take the string path, and `!-n` is unsupported entirely (a `-`-carrying spec falls to `u28_prefix` and refuses). Every other `* 10` fold in the module was already `checked_mul` (452, 8642, 10155). Overflow now refuses `history: no such entry` like any out-of-range index — `!18446744073709551618` can no longer wrap to `u28_entry(2)`. Leading zeros (`!0002`) fold honestly to the named entry — not a wrap.

### (d) Does the no-stdin gate break legit interactive use? — CLOSED (no regression)

`con_read_line(` census = 6 (1 def + 5 calls): `read` (9300 — pre-existing gate), `propose` (12496 — new gate before the prompt), `cmd_edit`'s sub-REPL (13445/13521 — new gate before the REPL arms), and the main REPL (17154 — the stdin owner itself, ungated by design). Both new gates use `read`'s exact triple `PIPE_CAP || SUBST_CAP || SCRIPT_CAP`. Interactive posture is unchanged: no capture flags are armed at the REPL, and `edit`/`ask`/`tool`/`toolrep`/`toolseq` are deliberately unseated from `U21_*` (`x | edit`/`edit | x` already refuse `pipe: err unsupported`), so the gates' only live reach is `SUBST_CAP`/`SCRIPT_CAP` — precisely the defect's `$(edit tmp:x)`/`[[tool:script]]` scenario. The last-stage consume leg is untouched: `x | read` still reads `PIPE_IN` (gate triple doesn't include `PIPE_IN_ACTIVE` — the designed consume path), and a nested `eval`'d `read` in the last stage composes the same way.

### (e) Do the re-derived defect pins still fail on the pre-fix tree? — VERIFIED FAIL-ON-UNFIXED

Re-ran the five re-derived pins with `R01A_HOST_REPO_ROOT=/tmp/prefix-wt` pointed at parent `69a66bac` (`326b2d55^`):

```
running 5 tests — r_audit_shellsurf::tests::f_ss_* — ALL FAILED
f_ss_1_bang_fold_checked      FAILED  (F-SS-1 regression: fold wraps unchecked)
f_ss_2_pipe_nested_guarded    FAILED  (F-SS-2 regression: guard gone)
f_ss_3_subst_under_pipe_guarded FAILED (F-SS-3 regression: guard gone)
f_ss_4_interactive_under_capture_gated FAILED (F-SS-4: cmd_edit lost gate)
f_ss_5_quoted_subst_judged_at_scan FAILED   (F-SS-5: quote arm skips check)
```

Needle-level on the parent: the wrapping fold `n = n * 10 + (b - b'0') as usize` is present ×1; `pipe: nested`, `SubstNested`, `subst: nested`, `line_over` are all absent ×0; `no-stdin` appears ×2 but only `read`'s pre-existing gate (not `cmd_edit`/`propose` bodies). The pins discriminate honestly — they fail unfixed and hold at repaired truth.

## Findings

| id | sev | status |
|----|-----|--------|
| F-SS-1 (`!n` wrap) | M | **closed** — sole fold checked; no alternate fold path |
| F-SS-2 (PIPE_* reentrancy) | M | **closed** — single arming site post-guard; every nested-dispatch entry covered; nested non-pipes compose |
| F-SS-3 (`$(` under armed pipe) | m | **closed** — SubstNested between self-guard and arm; all 3 expand sites wired; exhaustive match |
| F-SS-4 (interactive under capture) | m | **closed** — edit/propose gated on `read`'s triple; no interactive regression (verbs unseated from pipes) |
| F-SS-5 (quoted `$(` scan) | m | **closed** — quote arm runs `u25_subst_close`; both grammar verdicts refuse pre-dispatch |
| F-SS-6..10, 12 (n-notes) | n | **closed** — restore journal, per-word drain, clamp, `elif` stray class, `rows == 0` floor ×2, `line_over`→`line: too long`, Mutating doc |
| F-SS-11 (live state) | n | **closed by documentation** — U25 header names the same-shell rule explicitly |

New nits filed by this review:

- **n-RSSR-1** — `docs/corr/SHELL-SURFACE-R1.md`'s F-SS-3 names the three expand-site callers as "`u23_run_segment`, `u23_chain_node`'s for-words path, the `for` head expander" — no `u23_chain_node` exists (`grep -c` = 0). The actual third site is `u30_expand` (the `case` WORD/arm-pattern expander called from `u23_exec`), and the `for`-words path lives inside `u23_exec`'s for-head expansion. Mechanism is complete; the doc invents a function name. Cosmetic doc-vs-code drift.
- **n-RSSR-2** — F-SS-7's per-word drain (`fs_stat_typed`/`fs_stat_pair`, "one NEXT per staged word") loops on `PullWord::Data` with no explicit iteration bound inside the shell — its termination rests on the provider honoring a finite staged window. That is the protocol contract (and better than the old fixed-count clip that left armed pulls), but a misbehaving provider streaming unbounded `Data` words would spin the loop. Honest bound is the door protocol, not the shell. Worth noting, not a defect.

Both bound at current truth in `kernel/tests/r01a-host/src/r_rev_ss_r1.rs`.

## Evidence

- Pins: `kernel/tests/r01a-host/src/r_rev_ss_r1.rs` (8 tests) — PIPE_* write-site census confined to `u23_run_segment` + guard-before-reset ordering + `nstages==1` compose path, `dispatch_line`/`u23_run_segment`/`u19_expand` call-site censuses + per-caller SubstNested mapping + arm ordering, single-checked-fold pin on `u28_expand`, `con_read_line` consumer census + gate ordering in `cmd_edit`/`propose`, quote-arm scan-time judgment, n-note mechanism holds, re-derived-pin discrimination record, lane bookkeeping.
- Parent verification: worktree `/tmp/prefix-wt` @ `69a66bac` — 5/5 re-derived defect pins FAIL (verbatim tails in the sidecar).
- Ledger: `TRACK-U-NATIVE-USERLAND.md` END row `| rev-shell-surface-r1 |`.
