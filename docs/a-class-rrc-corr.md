# a-class-rrc-corr — corrective for `docs/class-rev-corr-rev-1.md`'s filed residuals

Lane: `corr/class-rrc` cut from `rev/class-rev-corr` @ `ded8c56d`. Source
review: the adversarial verification of `a-class-rev-corr`, verdict
`findings-filed` **0c/0M/2m/4n**. ONE commit `corr class-rrc: ×1`.

## Scope

Five fixable findings R-CLASS-REV-CORR-1-1..5 in
`kernel/src/{syscall/mod,cap/space,cap/cnode,sched/mod,component/consumer}.rs`;
R-CLASS-REV-CORR-1-6 (merge commit `4914feb9` red tree) is recorded as a
bisectability note — no fix, by assignment. The review's residual pins in
`kernel/tests/r01a-host/src/r_class_rev_corr_rev1.rs` flip to closure pins
(`// Re-aim (a-class-rrc-corr)`); prior-lane pins tripped by the fixes were
re-aimed equal-or-greater with the same marker. Three dispatch bodies
drifted (SYS_CNODE_MOVE, SYS_PROCESS_EXIT, SYS_IOPORT_ENABLE) plus the
`recompute_ioport_ranges` `pub(crate)` signature row — ABI §13 row added
(`a-class-rrc-corr` → `corr/class-rrc`) and the manifest regenerated.

## Closures — 5/5 (+1 recorded note)

- **R-CLASS-REV-CORR-1-1 (minor) — closed.** The sweep now gates on
  `IOPORT_MUTATION_EPOCH` (`kernel/src/cap/space.rs`), an
  IoPort-reachability epoch sealed only when an IoPort cap is installed
  (`CNode::insert` on an IoPort write or an IoPort eviction), removed
  (`CNode::remove` on an IoPort), or retired (`free_slots` /
  `CNode::drop`). Unrelated cap churn — a MINT/COPY/REMOVE of a non-IoPort
  cap — bumps the global `CAP_MUTATION_EPOCH` only, so an unprivileged
  thread spamming cap ops can no longer starve the retry window. The
  per-thread Phase-3 gate and the loop-end early-return both read the
  IoPort epoch. On true exhaustion (every attempt straddling an IoPort
  mutation) the sweep fails closed: the last attempt clears the captured
  threads' `allowed_io_ranges` under the same generation + live-root
  revalidation, instead of stamping the stale snapshot — a revoked range
  can never outlive exhaustion, and the racing mutation's own door
  re-runs the sweep to restore legitimate grants. Lock order unchanged
  (`THREADS → CAP_SPACE → THREADS`); the second atomic adds no lock and
  no new nesting. The superseded "the final one still stamps /
  convergence follows the last writer" wording in
  `docs/a-class-rev-corr.md` is corrected in place.
- **R-CLASS-REV-CORR-1-2 (minor) — closed.** Non-revoke reachability
  shrinks now trigger the sweep:
  - `SYS_CNODE_MOVE` captures `moved_ioport` (the source slot's kind)
    before the move and runs `recompute_ioport_ranges()` on success —
    deterministic re-derivation after an IoPort leaves a root slot.
  - `report.removed_ioport` is consumed at all three `destroy_cspace`
    call sites: the `SYS_PROCESS_EXIT` destroy door and both
    `component-manifest`-gated teardown paths (`unwind_spawn`,
    `teardown_booted_component`) run the sweep when the destroy retired
    an IoPort grant. `recompute_ioport_ranges` is `pub(crate)` for the
    consumer-module callers.
- **R-CLASS-REV-CORR-1-3 (nit) — closed.** The cross-root
  `SYS_IOPORT_ENABLE` arm (REVOKE-right callers reaching a
  different-rooted target) now refuses unless the requested `(start,
  end)` is covered by the TARGET's own root grants — checked via
  `ioport_ranges_for_root(target_root.id)` under a `CAP_SPACE` hold
  before the ranges write. The caller's cap still authenticates the
  request; the range can never be minted from the caller's root.
- **R-CLASS-REV-CORR-1-4 (nit) — closed.** `free_slots` seals both
  epochs (`bump_cap_mutation_epoch(); bump_ioport_mutation_epoch();`)
  inside its `without_interrupts` + `CNODE_POOL` hold — unconditional,
  an over-approximation that stays cheap and keeps `CNode::drop` (the
  sole funnel) on-epoch. `insert`/`remove` keep the global bump on every
  slot mutation and add the IoPort bump only when the installed or
  evicted cap is an IoPort.
- **R-CLASS-REV-CORR-1-5 (nit) — closed.** Both bringup-self-tests-gated
  bypasses now route through `set_cspace`: sched/mod.rs installs the
  probe thread's root via `tcb.set_cspace(own_root)`, and the syscall
  self-test restore re-funnels `previous_root` through `set_cspace`
  (the `None` arm clears `cspace_root` and `allowed_io_ranges` together).
  The only remaining `.cspace_root =` writes are the funnel itself and
  that paired None-clear — census-pinned.
- **R-CLASS-REV-CORR-1-6 (nit) — recorded, not fixed.** Merge commit
  `4914feb9` leaves the tree red (verified at review: 39 compile
  errors); `ef139f7c` is the repair. Per the assignment this is a
  bisectability note only — history is not rewritten.

## Recount

`kernel/src` 246 .rs / 148,366 LoC / 571 unsafe / 135 `asm!` (+128 LoC
net over the reviewed lane's 148,238: syscall/mod +~95, cap/cnode +~15,
cap/space +~13, component/consumer +~12, sched/mod +~1); recount cells
re-derived and re-aimed tree-wide (`148_238 → 148_366`).

## Gates

See `kernel/logs/solo-integration/a-class-rrc-corr.cmd.txt`.
