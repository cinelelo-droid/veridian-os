# EXP-REVOKE-CDT: Deep CDT subtree revocation for `SYS_CNODE_REVOKE` — contents-drain cascade, generation-exact destroy wakes, bound-IRQ reap

- **Date:** 2026-09-30
- **Status:** RATIFIED — experimental autonomous lane `exp/cdt-revoke-cascade`
  off `wave1/integration` @ `73a3bcedf`.
- **Scope:** `kernel/src/cap/space.rs` (revoke/reclaim machinery),
  `kernel/src/ipc/notification.rs` (waiter pop), `kernel/src/sched/scheduler.rs`
  (destroy wake), `kernel/src/syscall/mod.rs` (dispatch arm),
  `kernel/tests/r01a-host/src/r_exp_revoke.rs` (pins), lane doc
  `docs/tracku/EXP_REVOKE_CDT.md`, sidecar
  `kernel/logs/solo-integration/exp-revoke.cmd.txt`.
- **Wire surface:** unchanged. ABI-FREEZE row 23 already contracts
  "CDT subtree invalidated; reclaim best-effort" — this lane makes the
  implementation actually honour that wording. No §8 amendment, no new
  error code, no manifest rebake (verified by `tools/check-abi-freeze.sh`).

## Problem (recon of the real current state)

The mandate premised that `SYS_CNODE_REVOKE` (row 23, `shared/src/
syscall_abi.rs:305` — *not* row 62) existed "only in limited form".
Recon shows the deep machinery is already present and already
contracted; what is missing is one object-level recursion, two typed-
discipline hardenings, and one door-level reap.

**What exists today (verified at `73a3bcedf`):**

1. `revoke_cap_in_slot` (`space.rs:10940`) — Phase A: gen-exact
   `cdt.is_valid_at(cdt_node, cdt_gen)` then `cdt.revoke(cdt_node)` under
   a single `CDT` guard. `CDT::revoke` (`cdt.rs`) walks the whole
   subtree post-order: every derived child edge, transitively, is freed
   children-before-parents; freed node ids recycle only with a bumped
   generation (`alloc_node`), `NODE_GEN_RETIRED` never recycles.
   CDT nodes are the (index,generation) anchor every staleable
   reference keys on.
2. Phase A.5 — total dead-edge sweep over **every** CNode in the
   registry (bounded 256 candidates; overflow counts retained +
   `mark_orphan_work`, never fails the revoke). Removed caps pass
   `note_swept_cap` (device-binding drop, `BROKER_FACING` anchor-death
   detection, VirtIO handoff-latch release).
3. Phase B — `reclaim_pass` (`space.rs:13106`): ranked frees
   Vcpu(1) → Vm(2) → DmaDomain(3) → GuestMemory(4) → residual
   CNode/Endpoint/Notification/Tcb/Frame/IoMem(5) → Untyped(6), each
   gated by gen-exact `slot_matches_handle` → `object_referenced*` →
   `reclaim_pins`; retentions are counted and flagged, never errors.
   `resolve_swept_claims` transitions fully-dead claims to `Revoked`
   (containment-confirmed) or `RevokeIndeterminate` (GCP-6), killing
   residual bound edges (`kill_claim_edges` + `unbind_irq_lines_for_claim`).
4. Destroy-drain (`free_residual_object`, `space.rs:13559`): an Endpoint
   being freed pops every queued sender/receiver and wakes it via
   `wake_with_object_destroyed`; Notification same via `pop_wait`.
   Woken waiters consume `ipc_object_destroyed` and return the typed
   `SYS_ERR_OBJECT_DESTROYED` (`u64::MAX-10`). Reply paths clear
   `reply_thread`/`pending_ipc` in `take_ipc_object_destroyed`.
5. Use-side liveness is gen-exact everywhere: `cap_usable` =
   `slot_matches_handle` + `cap_edge_valid` guards every stamped cap
   living outside a CNode (`tcb.cspace_root`, `tcb.fault_handler`,
   `BOUND_INTERRUPTS` entries — dead notification → ISR evicts/masks,
   MSI routes park via `orphan_msi_route`).

**What is missing (the defects this lane closes):**

- **F-EXP-REV-1 — a CNode object freed in Phase B drops its contents
  wholesale.** `free_residual_object`'s `CapType::CNode` arm is
  `self.cnodes[slot_idx].object = None` — the caps *inside* the dying
  container are never swept: their CDT edges stay `valid`+`allocated`
  (arena leak), their `bindings_of(edge)` claim rows stay bound (the
  claim can never resolve — permanent device exclusivity), their
  VirtIO handoff latches stay latched, their `IoPort` deaths never set
  `removed_ioport` (stale `allowed_io_ranges`), and — the seL4
  violation — caps minted *from* them into foreign CNodes stay live:
  a child survives its parent's implicit deletion. The fix is the
  drain-and-cascade described below.
- **F-EXP-REV-2 — destroy wakes discard the generation.**
  `pop_send`/`pop_recv` return `PoppedPeer { idx, generation }` but the
  drains pass only `peer.idx` to `wake_with_object_destroyed`, and
  `Notification::pop_wait` discards generation entirely. Between pop
  and wake a cross-CPU `delete_thread`+`create_thread` can reoccupy
  `idx`; the recycled thread then carries a spurious
  `ipc_object_destroyed` into its next wait. Asymmetric with the T4c
  discipline (`commit_pending_ipc` revalidates generation inside the
  `THREADS` hold).
- **F-EXP-REV-3 — no bound-IRQ reap on the revoke door.**
  `reap_dead_bound_interrupts` runs only on the bind doors
  (`mod.rs:3319`, `:6892`) and lazily in the ISR on delivery. A revoked
  notification's binding wedges a `BOUND_INTERRUPTS` slot (cap 16)
  until an unrelated bind or a firing IRQ evicts it.

## Decision

1. **Revocation recurses the full CDT subtree — but a *deleted* cap's
   edge is not revoked.** Two different operations must not be
   conflated (seL4-lineage discipline): `revoke` on a cap kills its
   whole derived subtree; a *container's death deletes* the caps inside
   it — and a deleted cap's edge dies only when childless. A mint or
   copy of a dead CNode's content cap parked in another cnode is a
   foreign subtree: it survives the container's death because its
   parent edge is the cap it was minted *from*, not the dead container's
   own edge. Freeing that edge anyway would stale a live, legally-held
   capability — silent aliasing of its node id at best, live-cap death
   at worst (the r19 reclaim suite caught exactly this on the first
   implementation pass). Implementation: `free_residual_object`'s CNode
   arm drains contents before the slot clears — per cap:
   `note_swept_cap` (bindings/latches) → `cdt.revoke(cap.cdt_node)` only
   when the edge is still valid AND `cdt.has_live_children` is false;
   a childed edge is `cdt.mark_deleted` — allocated-but-invalid, a
   *phantom parent* anchoring its surviving children and dead to every
   (index,generation) lookup, reclaimed by `revoke`'s phantom-collapse
   walk once its last child dies (dead ancestors chain-collapse
   upward; no permanent leak) → drained `IoPort` sets
   `report.removed_ioport`. Collected claims
   resolve through `resolve_swept_claims` immediately (idempotent per
   claim — `bindings_remaining` is re-derived live, so a partially-dead
   claim stays `Live` until its last edge dies).

2. **Bounded cascade inside `reclaim_pass`.** A drained cap's foreign
   children are fresh corpses whose objects were not in this pass's
   worklist. After the ranked free pass, `reclaim_pass` re-runs the
   dead-edge sweep → pushes their objects as candidates → re-runs the
   ranked pass, iterating to fixpoint under `REVOKE_CASCADE_MAX_ROUNDS`
   (= 8 — each productive round frees ≥1 container, so chains deeper
   than the bound are exceptional). Truncation counts retained +
   `mark_orphan_work` — deferred convergence through the orphan sweep,
   corpses inert meanwhile (typed at every use). Both triggers benefit:
   the destroy path's Phase-2b already drains tree CNnodes up-front, so
   its cascade fires only for *foreign* corpse CNnodes freed in Phase 3.
   The `sweep_exempt_root` scope field preserves the revoke trigger's
   "never candidate the caller's root CNode" exclusion across cascade
   rounds (the `CspaceRoot` pin is the second mechanism regardless).

3. **Generation-exact destroy wakes.** `wake_with_object_destroyed(idx,
   generation)` sets `ipc_object_destroyed` + disarms the deadline +
   unblocks only when `entry.tcb.generation == generation` under the
   same `THREADS[idx]` hold — a recycled slot observes nothing. Endpoint
   drains pass `peer.generation`; `Notification::pop_wait` now returns
   `PoppedPeer` so the notification drain is generation-exact too.
   Hold discipline unchanged: `CAP_SPACE` → `THREADS[i]` — the wake is
   a leaf over THREADS, same as today.

4. **Bound-IRQ reap on the revoke door.** The dispatch arm calls
   `abi::reap_dead_bound_interrupts()` after `revoke_cap_in_slot`
   returns — post-`CAP_SPACE`-drop (`cap_still_live` takes CAP_SPACE
   internally; the bind doors run the identical post-hold reap). Dead
   notification bindings + orphaned MSI routes evict deterministically
   instead of wedging until a lazy ISR pass.

5. **`removed_ioport` propagation through Phase B.** Drained and
   cascade-swept `IoPort` caps accumulate into
   `DestroyCspaceReport.removed_ioport`; `revoke_cap_in_slot` ORs the
   pass report into its return so the dispatch arm's all-threads
   `recompute_ioport_ranges()` covers container-buried port grants.

6. **Error surface: unchanged — no new code.** Waiters on destroyed
   endpoints/notifications return `SYS_ERR_OBJECT_DESTROYED` (contract
   already lists it); the revoke caller sees `0` /
   `SYS_ERR_RECLAIM_RETAINED` / `u64::MAX` per A-19-5 + the R-19-1
   deliberate indistinguishability. Row 23's frozen text ("CDT subtree
   invalidated; reclaim best-effort") already contracts deep semantics —
   a §8 amendment would be noise, not truth.

7. **IPC model: no change required.** `kernel/tests/ipc-model` already
   models `Action::Destroy`/`DrainWait`, `WaitState::Destroyed`, and the
   linked-waits-on-destroy invariants. The generation-gated wake is a
   refinement of an existing transition, not a new wait state.

## Lock discipline (multi-object teardown)

- `CAP_SPACE` is held across all of Phase A, the sweep, and Phase B —
  the whole `revoke_cap_in_slot` call. `CDT` is re-taken per critical
  section (never `CDT` → latch: `reclaim_pass` runs after the sweep's
  guard drops, `free_residual_object` re-locks CDT for the drain).
- Order preserved: `CAP_SPACE` → `CDT`, `CAP_SPACE` → `THREADS[i]`,
  `CAP_SPACE` → vCPU latch. New hold added: none — the drain's wake
  calls go through the same `with_tcb_mut`/`unblock_thread` leaves as
  the existing drain.
- `reap_dead_bound_interrupts` runs strictly *after* the `CAP_SPACE`
  hold ends (in the dispatch arm) — `cap_still_live` internally takes
  `CAP_SPACE`, so calling it inside would self-deadlock/invert.

## Rejected alternatives

- **`SYS_ERR_CAPABILITY_REVOKED` (new error code).** Rejected: row 23's
  contract already names subtree invalidation; `OBJECT_DESTROYED` +
  `RECLAIM_RETAINED` + the R-19-1 `u64::MAX` indistinguishability cover
  every class. A new code is pure ABI surface for zero information.
- **Multi-level cptr decode in `revoke_cap_in_slot`.** Rejected: the
  contract scopes the target to "any valid cptr in caller root"; every
  `CNode::new` in the tree is `guard=0, guard_bits=0` so a root cptr is
  the raw slot index — the current `usize::try_from` is exact. `lookup_
  slot_cap`'s guard/radix walk exists for doors that genuinely accept
  nested cptrs; revoke is not one.
- **Tombstone the CNode and defer the contents drain.** Rejected: a
  dead container holding live edges would sit between "swept" and
  "resolved" indefinitely — bindings stay bound, foreign children keep
  working — precisely the silent partial teardown this lane exists to
  remove. Drain-on-free is unconditional.
- **Unbounded cascade.** Rejected: the cascade iterates a registry
  scan + ranked frees reachable from userland; a bound with
  `mark_orphan_work` fallback keeps the door's worst case finite and
  honest (doctrine: bounded visible residue, never silent).
- **Reap bound IRQs inside the `CAP_SPACE` hold.** Rejected:
  `cap_still_live` acquires `CAP_SPACE` — a nested acquisition is a
  lock-ordering inversion; the arm-level post-hold reap mirrors the
  bind doors.
- **Bump the freed CNode's *slot* generations eagerly.** Rejected: cnode
  slots are positional and caps carry their own (edge,gen); the
  generation that must be authoritative is the CDT node generation
  (bumped on reuse) and the registry slot generation (bumped on
  re-alloc) — both already correct.
