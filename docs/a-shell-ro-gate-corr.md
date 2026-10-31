# a-shell-ro-gate-corr — corrective closing `docs/shell-ro-gate-rev-1.md`

Lane `corr/shell-ro-gate` cut from `rev/shell-ro-gate` @ `54a5d1e5`
(the adversarial REVIEW of `a-shell-r3cc-corr` @ `33628e0a`, verdict
`findings-filed` 0c/0M/1m/1n — enforcement design structurally SOUND).
Verdict: **closures-confirmed 1/1** (+1 accepted nit).

## R-SHELL-RO-GATE-REV-1-1 (minor) — FIXED

The finding: under a ReadOnly consent, `for f in a b; do :; done`
installed `f=b` in `SHELL_VAR` persistently — the FOR executor's raw
`u19_store` bypassed dispatch's assign-gate (construct executors never
dispatch; `for` has no seat in `SCRIPT_RO_VERBS`), with no
save/restore/`u19_unset` on loop exit; the slot could overwrite an
existing var via `u19_slot` reuse and values could be file-derived via
`for f in $(cat tmp:x)`.

The closure (shell/src/main.rs):

- `u19_var_snapshot(nm)` captures the loop variable's prior state
  before the first store — `Some((bytes, len))` when the slot existed,
  `None` when the name was absent. `u19_var_restore(nm, save)` writes
  the saved bytes back (the post-loop `u19_store` reuses `nm`'s live
  slot, so it cannot run out of table) or `u19_unset`s when the loop
  minted the name.
- The FOR executor arms `ro_save` only under `SCRIPT_RO` — after
  `u23_for_parse` (name known), before `LOOP_ACTIVE = true` — and
  restores on **every post-store exit**: the table-full refuse
  (`return true`), the `u23_run_list` bail (`return false`), and the
  loop end that both normal completion and `break` fall through.
  Earlier exits (expand/glob/parse failures) return before any store —
  nothing to restore. Nested `for` restores compose on the stack
  (each level snapshots its own `nm`; a same-name inner loop restores
  the outer's per-iteration value, then the outer restores the
  pre-loop state). Interactive `for` keeps POSIX persistence — the
  snapshot arms only under the flag.

## Raw-store enumeration (the finding's audit ask)

Every persistent writer reachable outside dispatch was enumerated;
under `SCRIPT_RO` each is gated, unreachable, or now restored:

| writer | site | SCRIPT_RO reach | status |
|---|---|---|---|
| `u19_store` | for-arm `u19_store(nm,…)` (u23_exec) | direct | **restored — this fix** |
| `u19_store` | inside `u19_assign` | dispatch assigns (pre-gated by the assign refuse), `cmd_set`/`cmd_export` operand forms (tails class Mutating → refused), `cmd_let`/`cmd_read`/`cmd_getopts` internals (heads unlisted AND Mutating-classed → refused at the head check) | gated/unreachable |
| `u19_unset` | `cmd_unset`, `u36_getopts_end`/getopts arms | `unset`/`getopts` unlisted + Mutating | unreachable |
| `u32_pos_install` | `u26_run_file` only | `source`/`.`/`eval`-minted re-entry — unlisted heads refuse at dispatch | unreachable |
| `shift` → `POS_BASE` | `cmd_shift` | `shift` unlisted + Mutating | unreachable |
| `u28_record` (history) | REPL site + `history -c` | `-c` tail classes Mutating → refused | covered |
| `TRAP` table | `cmd_trap` | non-`-p` tails class Mutating → refused | covered |
| `LOOP_BREAK`/`LOOP_CONT` | `cmd_break`/`cmd_continue` | listed verbs but `LOOP_ACTIVE`-gated, cleared on consume | transient — no cross-boundary leak |

`read`, `getopts`, `shift` specifically: all three write through
`u19_assign`/`u19_unset`/`POS_BASE` but their heads sit outside
`SCRIPT_RO_VERBS` AND class Mutating — dispatch refuses the head
before the body runs; `xargs`-composed and `$(…)`-minted forms hit
the same double cover.

## R-SHELL-RO-GATE-REV-1-2 (nit) — ACCEPTED residual

No code change. The over-gate granularity (read-only `echo $x`/
`echo $(…)` tails and unlisted RO heads refusing mid-run) is the
deliberate fail-closed posture — recorded as accepted in the ledger.

## Pins

`kernel/tests/r01a-host/src/r_shell_ro_gate_rev1.rs` edited in place
(`// Re-aim (a-shell-ro-gate-corr)` markers) — no new module,
`r_shell_ro_gate_rev1` stays lib.rs END:

- `f4_for_var_restored_on_every_exit` — non-vacuous closure: snapshot
  needle + `if unsafe { SCRIPT_RO }` arm ordered parse→snapshot→
  `LOOP_ACTIVE = true`; exactly 3 `u19_var_restore(nm, save)` sites in
  the post-store tail with the bail's restore preceding `return
  false`; `u19_var_snapshot` internals (`u19_slot(name)?`,
  `copy_from_slice`); `u19_var_restore`'s `Some` → `u19_store` /
  `None` → `u19_unset` arms (the overwrite-of-existing-slot and
  minted-name cases); `for f in $(cat tmp:x)` still classes ReadOnly.
- `production_zero_drift` cells re-derived: SHELL 14,303→**14,356**
  (+51), TOOLCALL 3,296 / RUNTIME 3,135 unchanged.
- `own_artifacts` admits `| a-shell-ro-gate-corr |` as the tail row
  and field-checks it; resolves this lane's row by prefix.
- `reaims_admit_successor` adds the `Re-aim (a-shell-ro-gate-corr)`
  marker census.

Re-aims equal-or-greater (`Re-aim (a-shell-ro-gate-corr)` markers):
every `(SHELL, 14303)`/`14_303` cell or needle flipped to the new
truth — `r_urt_audit1`, `r_u32`, `r_u29`, `r_u31`, `r_u34` (both
needles), `r_g18_r1_corr`, `r_shell_r3cc_rev1`, `r_shell_r3c_rev1`,
`r_shell_r3_rev1`. The verbatim `u23`/`u27` ordering pins survive
unre-aimed — every needle still lands in order.

Zero frozen body-sha drift — `check-abi-freeze.sh` PASS, no ABI §13
row. The gate itself is untouched: `SCRIPT_RO` semantics, the table,
and both dispatch refuse sites are byte-identical — this corrective
adds only the construct-side restore.
