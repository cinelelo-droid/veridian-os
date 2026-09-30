# A-23-1: `SYS_CNODE_REVOKE` deep CDT-subtree revocation (exp-revoke)

- **Date:** 2026-09-30
- **Status:** **RECORDED** — ABI-FREEZE-1.0 §8 amendment. A *semantic
  deepening* on already-frozen served row **23** (`SYS_CNODE_REVOKE`):
  the frozen row text already contracts "CDT subtree invalidated", so
  the register map, return contract (`0` / `SYS_ERR_RECLAIM_RETAINED` /
  `u64::MAX`), error alphabet, and cap-side gate battery are unchanged;
  what moves is how faithfully the implementation honors that contract —
  shallow slot reclamation becomes a transitive deep-subtree teardown.
  No new rows, no new codes, no reserved-row consumption. The dispatch
  arm's body hash and tail marker drift (the arm now ends `let result =
  match … ; <reap>; result`) — that is the mechanical signature of this
  amendment, not a wire change.

## Context

`SYS_CNODE_REVOKE` was implemented shallowly: `revoke_cap_in_slot`
reclaimed the named slot's Phase A authority and queued the object for
the reclaim thread, but a freed CNode's *contents* were never drained —
capabilities inside a dead container stayed live, so a subtree could
survive revocation of its root, and a destroy could strand live caps
whose parents were gone. PROCESS_EXIT teardown (`destroy_cspace_with`)
had the same gap. The frozen contract names subtree invalidation; the
implementation did not deliver it. F-EXP-REV-1..3 close the gap.

## Semantics (unchanged cells stated for the record)

- Row **23**, RDI = target cap CPtr in the caller's root CNode, RSI/RDX
  reserved. RAX = `0` on full teardown, `SYS_ERR_RECLAIM_RETAINED` when
  Phase B objects are retained (e.g. drain overflow or cascade-round
  exhaustion), `u64::MAX` on typed refusal — the A-19-5
  success-with-information convention already on this row.
- New observable semantics now matching the contract: revoking a cap
  removes it AND every derived child transitively. A destroyed CNode's
  contents are drained in-place — each content cap is deleted with its
  claim/latch/IoPort hygiene — and each content cap's CDT edge is freed
  when childless or tombstoned (`mark_deleted`) when live children
  anchor on it (**delete ≠ revoke**: killing a container never kills a
  foreign mint's subtree; the phantom parent is reclaimed by `revoke`'s
  dead-ancestor collapse). The ranked reclaim pass iterates to a
  `REVOKE_CASCADE_ROUNDS`-bounded fixpoint so dead containers' containers
  fall in one call. Waiters blocked on drained endpoints/notifications
  are woken generation-exact with the object-destroyed class; bound IRQ
  registry entries whose notification died are reaped (real IOAPIC lines
  masked) inside the same dispatch arm.

## Rejected alternatives

- **Amendment-free claim** ("the contract already said subtree"): the
  observable behavior change (children that stayed live now die) is
  exactly what §8 exists to record — the freeze tracks observable
  semantics, not just wire bytes.
- **New error class** (`SYS_ERR_CAPABILITY_REVOKED`): refused — the
  destroy/wake contract already resolves stale references to the typed
  object-destroyed class through generation checks; a new code would
  widen the wire for zero information.

## Sweep-through amendments

`docs/adr/EXP-REVOKE-CDT.md` (the lane decision), this file, the §13
record row, and the manifest rebake (arm-body sha + tail-marker drift
named here) land together.
