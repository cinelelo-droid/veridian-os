# a-class-rev-corr — corrective for `docs/rev-class-1.md`'s filed residuals

Lane: `corr/class-rev-1` cut from `rev/class-1` @ `90dcda0d`. Source
review: the adversarial verification of `a-class-corr`, verdict
`findings-filed` **0c/0M/2m/0n**. ONE commit `corr class-rev-1: ×1`.

## Scope

Both filed findings, R-CLASS-REV-1-1 and R-CLASS-REV-1-2, in
`kernel/src/{syscall/mod,cap/space,cap/cnode,sched/tcb}.rs`. The
review's residual pins in `kernel/tests/r01a-host/src/r_class_rev1.rs`
flip to closure pins (`// Re-aim (a-class-rev-corr)`); prior-lane pins
tripped by the fixes were re-aimed equal-or-greater with the same
marker. No dispatch body text changed — no ABI §13 row.

## Closures — 2/2

- **R-CLASS-REV-1-1 (minor) — closed.** A same-generation root swap
  can no longer let a Phase-1 capture stamp the old root's ranges onto
  the new root, on two independent layers:
  - `Tcb::set_cspace` clears `allowed_io_ranges` when the installed
    root's `object_handle()` differs from the one being set: ranges
    are minted only from the current root's grants, so a root-identity
    change invalidates the derived set at the swap itself. Same-root
    re-install keeps the ranges (idempotent arm).
  - `recompute_ioport_ranges` Phase 3 stamps only when the thread's
    live `cspace_root` handle still equals the Phase-1 capture —
    incarnation AND root identity, both revalidated under `THREADS`.
  Generation is deliberately not bumped: the `Tcb::new` incarnation
  rule stays a slot-recycling rule, and the root handle is the exact
  identity Phase 2 keyed on.
- **R-CLASS-REV-1-2 (nit) — closed.** A capability-content mutation
  epoch (`cap::space::CAP_MUTATION_EPOCH`) is sealed by
  `CNode::insert`/`CNode::remove` — the only paths that install or
  retire a capability in a CNode — under the `CAP_SPACE` hold with
  Release ordering, and read by the sweep with Acquire ordering:
  - Phase 2 reads the epoch inside its `CAP_SPACE` hold, so the
    computed `distinct` table corresponds to exactly that epoch.
  - Phase 3 gates each stamp on the epoch still matching, and the
    sweep re-runs (bounded at `IOPORT_RECOMPUTE_ATTEMPTS = 4`) while
    the epoch moved during the compute→stamp window — each attempt
    restarts from a fresh Phase-1 capture and a fresh `CAP_SPACE`
    snapshot, so a racing mutation is picked up whole.
  - When every attempt straddles a mutation the final one still
    stamps: its `distinct` table is a consistent in-hold snapshot,
    strictly fresher than the pre-sweep state, and each racing
    mutation is sealed by the epoch for its own door's recompute —
    convergence follows the last writer. Lock order unchanged
    (`THREADS → CAP_SPACE → THREADS`); the atomic adds no lock and no
    new nesting.

## Recount

`kernel/src` 246 .rs / 148,238 LoC / 571 unsafe / 135 `asm!` (+72 LoC:
syscall/mod +45, cap/space +20, sched/tcb +8, cap/cnode −1 net shape
change +7); recount cells re-derived and re-aimed tree-wide
(`148_166 → 148_238`).

## Gates

See `kernel/logs/solo-integration/a-class-rev-corr.cmd.txt`.
