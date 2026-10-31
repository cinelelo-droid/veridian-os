# a-shell-r3-corr — corrective for `docs/shell-r3-rev-1.md`'s filed findings

Lane: `corr/shell-r3` cut from `rev/shell-r3` @ `135c3d1d`. Source
review: the adversarial verification of `g22-r3-corr` + `U36` + `G24`,
verdict `findings-filed` **0c/1M/1m/0n**. ONE commit
`corr shell-r3: ×1`. Verdict: **closures-confirmed** — 2/2 findings
closed.

## Scope

Both filed findings, R-SHELL-R3-REV-1-1 and R-SHELL-R3-REV-1-2, in
`shared/src/assist_toolcall.rs` + `shell/src/main.rs`. The review's
finding pins in `kernel/tests/r01a-host/src/r_shell_r3_rev1.rs` flip to
closure pins (`// Re-aim (a-shell-r3-corr)`); prior-lane pins tripped by
the fixes re-aimed equal-or-greater with the same marker. No frozen
body-sha drifted — `tools/check-abi-freeze.sh` PASS, no ABI §13 row.

## Closures — 2/2

- **R-SHELL-R3-REV-1-1 (major, C2) — closed**, on the shared-helper
  option the finding preferred, plus fail-closed consume seating:
  - **(a) assign-skip parity, by construction.** New
    `tc::stage_verb_rest(stage) -> (verb, rest)` is the ONE
    leading-assign skip: `run_assign_shape` and `run_name_shape` are now
    `pub`, and dispatch-side `u19_assign_shape`/`u19_name_shape`
    delegate to them — the census and dispatch can no longer disagree
    on which leading words are assigns. `run_stage_verb` collapses to
    `stage_verb_rest(stage).0`; the `script_stage_class` xargs arm
    resolves its inner head through `stage_verb_rest` instead of a
    naive first-word split. `xargs X=1 rm tmp:v` and
    `xargs X=1 eval rm tmp:v` class Mutating, as dispatch does.
    Edge held closed: a skipped assign word carrying `$` expands
    derived bytes INTO the word stream dispatch re-splits
    (`xargs X=$v echo`) — the arm returns Mutating on `$` in the
    skipped prefix, the head-`$` rule's own posture.
  - **(b) consume seat fails closed.** `script_stage_class` gains a
    `consume: bool` parameter; `script_row_class`'s stage loop now
    enumerates (`si > 0` = a producer precedes the stage in the `|`
    chain). A consume-seated `xargs` returns Mutating before the inner
    verb is ever consulted: `cat tmp:f | xargs echo`/`history`/`trap`/
    `X=1 <verb>`/`xargs rm` all mint Mutating — the bytes it composes
    its argv from were never in the consent display. Non-seated xargs
    keeps the inner-verb recursion verdict verbatim. The two callers
    (the row loop and the arm's own recursion) both thread `consume`.
  - **Census re-derived and pinned** — `reentry_census_complete`
    recounts every `dispatch_line(`/`dispatch(`/`u36_trap_deliver(`
    site post-fix: unchanged at 8/4/4 in `shell/src/main.rs`, zero in
    `shared/src` — no new re-entry was minted by the fix.
  - Run-side still immune: `xargs` is in no run alphabet.
  - Trap-display proof (b) is restored for the xargs seat: an unshown
    `trap` arm can no longer be composed under a ReadOnly verdict.
- **R-SHELL-R3-REV-1-2 (minor) — closed.** `u32_pos` computes the
  frame index with `base.checked_add(k - 1)` — `None` (the
  `k == usize::MAX` saturation operand from `u32_pos_index`'s
  `saturating_mul(10).saturating_add` fold on a ~20-digit `${N}` run)
  returns `b""`, the out-of-frame refusal; the wrap into an in-bounds
  shifted-away slot is gone. The `idx >= argc` bound is unchanged.

## Re-aims (equal-or-greater, `Re-aim (a-shell-r3-corr)` markers)

- `r_shell_r3_rev1.rs`: defect shapes flipped ReadOnly → Mutating
  (+`xargs X=$v echo`, `cat tmp:f | xargs xargs rm` closure shapes),
  mechanism needles re-pointed at the shared-helper arm, new ReadOnly
  controls (`xargs echo ok`, `xargs X=1`, `xargs X=1 echo ok`) pin the
  no-over-gate leg, `u32_pos` pin asserts `checked_add` and the absent
  raw add, `own_artifacts` admits the successor ledger row + corr
  report/sidecar, `production_zero_drift` cells re-derived
  (SHELL 14,213 → 14,224; ASTOOL 3,090 → 3,126).
- Mechanism needles elsewhere: `script_stage_class` signature +
  `si > 0` call site re-aimed in `r_g22_r1_corr`, `r_g22_r1_corr_rev1`,
  `r_g22_r2_corr_rev1`; the xargs recursion needle in `r_u35`;
  `u19_assign_shape`'s shape-test probe in `r_u19`
  (`tc::run_assign_shape`).
- Census cells: `r_urt_audit1` ASTOOL 3,090 → 3,126 and
  SHELL 14,213 → 14,224 with delta comments; the consumers
  (`r_u32`, `r_u29`, `r_u31`, `r_u34`, `r_g18_r1_corr`,
  `r_llm_r2_corr`, `r_llm_audit1`) carry the new literals.

## Gates

See `kernel/logs/solo-integration/a-shell-r3-corr.cmd.txt`.
