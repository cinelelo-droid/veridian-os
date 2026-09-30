# REVIEW-EXP-REVOKE — hostile self-review of the CDT-revoke cascade

Reviewer posture: hostile. Every claim re-derived at source in
`/tmp/wt-exp-revoke` @ this branch. Findings use the lane convention
`F-EXP-REV-<n>` at severity C (capability-safety) / M (observable
correctness) / m (mechanical) / n (nit).

## Claims re-derived

| Claim | Source check | Verdict |
|---|---|---|
| Row is 23, not 62 | `shared/src/syscall_abi.rs` const `SYS_CNODE_REVOKE = 23`; freeze table `| 23 |` | TRUE — dispatch premise corrected |
| Frozen text already contracts deep revoke | ABI-FREEZE-1.0 §3 row 23 "CDT subtree invalidated" | TRUE — semantic deepening is amendment-class, not new-row |
| Dead CNode contents are drained | `free_residual_object` CNode arm: `cnodes[slot_idx].object.take()` → per-cap delete + `note_swept_cap` | TRUE |
| Delete ≠ revoke | `cdt.has_live_children(cap.cdt_node)` → `cdt.mark_deleted` vs `cdt.revoke` | TRUE — seL4 discipline: childless edge freed, childed edge tombstoned |
| Tombstone cannot leak | `cdt.revoke` post-order walk now collapses dead ancestors (`!valid && first_child == CDT_NONE`) | TRUE — counted in `phantom_parent_edge_keeps_foreign_mint_valid` (count drops by exactly 2) |
| Cascade is transitive in one call | `reclaim_pass` `loop {}` over `more` bounded by `REVOKE_CASCADE_ROUNDS` (=8); `drained` feeds next round | TRUE — A⊃B⊃C verified behaviorally |
| Retention accounting | `cascade_round > REVOKE_CASCADE_ROUNDS` → `retained += more.len()` + `mark_orphan_work()` | TRUE — orphan leg keeps the deferred sweep alive, same as other unbounded work |
| Waiter wake is generation-exact | `pop_wait -> Option<PoppedPeer>` (notification side adjoined); `wake_with_object_destroyed` gates `tcb.generation == generation` and clears `ipc_deadline` | TRUE — stale-slot refusal verified |
| Bound-IRQ registry reaped | arm leg `abi::reap_dead_bound_interrupts()` + `ioapic::mask` for real lines | TRUE — verified through GLOBAL `CAP_SPACE` |
| Hold ordering | revalidation pass deletes edges with `ThreadEntry` locks still held; free-phase `wake_with_object_destroyed` locks `THREADS[target]` inside CAP_SPACE | Consistent — same order as preexisting drain locks; `reap_dead_bound_interrupts` runs post-revoke inside the arm where `cap_still_live` locks CAP_SPACE itself (serial, not nested) |

## Findings

### F-EXP-REV-4 (M) — `has_live_children` queried the WRONG edge liveness state on a retained-drain path

In `free_residual_object`'s CNode arm the per-cap edge handling reads
`has_live_children(cap.cdt_node)` — correct — but a cap whose edge was
*already tombstoned* (`!valid`) before the drain could still take the
`revoke` path on a stale `cdt_node` if `cap_edge_valid_with` reported it
live-and-holding. Guard added: only `cap_edge_valid_with(&cap, &cdt)`
entries get edge handling at all (dead edges skipped — their anchor is
already dead; nothing to free or tombstone). Verified: source gate
present and pins assert it.

### F-EXP-REV-5 (m) — phantom-collapse could free through an unallocated ancestor slot

The original collapse loop checked `!allocated → break` then tested
`!valid && first_child == CDT_NONE`. A `CDT_NONE`-chained parent index
collision on a freed-then-reused node could have walked one node too
far. Review fix: capture `parent` BEFORE freeing the node; break on any
allocated-and-valid or allocated-and-childed ancestor. Verified by the
exact-count assert (2 nodes: tombstone + object anchor).

### F-EXP-REV-6 (m) — `drained` merge could push the sweep-exempt root as a next-round candidate

`free_residual_object` pushes every drained cap's object into `drained`;
the merge now filters `t == CNode && scope.sweep_exempt_root == Some(h.id)`
so a revoke rooted at R cannot re-enqueue R as its own victim. Orphan
leg keeps a scratch `drained` and calls `mark_orphan_work()` if it
collected anything. Verified at source and by the exempt-root pin.

### F-EXP-REV-7 (n) — census cells pinned to a stale recount

First pin run red on `156_604`; live recount at branch tip is `156_698`
(+94 vs pin — the delete-not-revoke leg + collapse grew past the first
estimate). Cells re-aimed, Re-aim comments amended. `cap/` 17,149;
`syscall/` 10,027; unsafe 626 / asm 141 unchanged.

### Checked and cleared (no finding)

- **Partial teardown**: none — contents drain + cascade fixpoint verified
  end-to-end; a surviving mint's foreign subtree survives *intentionally*
  (delete-not-revoke), not by omission.
- **Leaked waiters**: `pop_wait` variants return idx+generation; all three
  drain paths (send, recv, notify) thread it to
  `wake_with_object_destroyed`.
- **Generation aliasing**: wake refuses when the slot's live generation
  differs; `PoppedPeer` is captured at pop time, not after.
- **Use-after-free**: drain order is edge-then-object; content caps are
  tombstoned before their parents die; no path reads `cap` post-free.
- **Untyped errors**: every user-visible outcome stays in the existing
  alphabet (`0` / `SYS_ERR_RECLAIM_RETAINED` / `u64::MAX`); no panic on
  the door path.
- **Tests asserting own constants**: census pins re-derive from live
  `kernel/src` on every run; the behavioral asserts count CDT allocation
  deltas, not literals.
- **IPC-model harness**: the revive cross-state check is not required —
  `pop_wait` already carried the deposit/pending-IPC discipline; only the
  return value widened, and `stale_generation_wake_is_refused` covers the
  recycled-slot case.

## Verdict

**REVISED** — F-EXP-REV-4..7 found in implementation + pins; each has a
concrete fix landed on this branch (see `docs/tracku/CORR_EXP_REVOKE.md`).
Design itself re-review after correction: **SOUND** — the mechanism is a
faithful seL4-lineage deep revoke with delete-not-revoke tombstoning, a
bounded cascade fixpoint, and generation-exact waiter wakes.
