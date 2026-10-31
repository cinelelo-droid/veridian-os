# FASE 19.6 — R-19-2 slice 2: ParentRef + rank-6 untyped (A-19-2)

## Summary

Closed F-2 and F-7 by implementing parentage-aware untyped reclamation and terminal rank-6 teardown.

- Parent references now live in registry slot headers and are populated by `retype_into_slot`.
- A `ParentRef::Untyped { index, generation }` pins the source untyped only when an exact (slot, generation) child is still live.
- Untyped objects are freed at rank 6 only after ranks 1–5 have cleared all child/objects.
- Foreign / device / framebuffer untypeds and any untyped with a surviving child are counted in `DestroyCspaceReport.untypeds_pinned`, never sent to `PMM::free`.
- `Frame` and `IoMem` in the shared `frames` table carry distinct `ParentRef` and are accounted separately (`frames` vs `iomems`).
- Directly-provisioned frames retain `pmm_order` and are freed with that exact recorded order.

## Key files

- `kernel/src/cap/space.rs` — `ParentRef`, registry slot parentage, `retype_into_slot`, rank-6 teardown loop, `test_untyped_has_live_child`, `test_slot_parent`.
- `kernel/tests/r01a-host/src/r19_untyped_a1.rs` — parent pin, stale generation, exact order, event ordering.
- `kernel/tests/r01a-host/src/r19_untyped_a2.rs` — provenance / `UntypedProvenance` (pre-existing, updated for `MemoryMap::empty()`).
- `kernel/tests/r01a-host/src/r19_untyped_a3.rs` — DMA-pinned frame and DmaDomain→Frame→Untyped rank sequence.
- `kernel/tests/r01a-host/src/r19_untyped_a4.rs` — IoMem residual rank, table sharing, foreign range.
- `kernel/tests/r01a-host/src/lib.rs` — `MemoryMap` with mutable region list for host tests.
- `kernel/tests/r01a-host/src/r05_vm_a4.rs` — event-log expectation updated for residual CNode.

## Verification

- `rustup run nightly-2026-09-02 cargo fmt --all -- --check` — OK.
- `rustup run nightly-2026-09-02 cargo check -p veridian-kernel` — OK (416 warnings, 0 errors).
- `r01a-host-invariants` — 1090 passed, 0 failed, 19 ignored.

## Commit hash

See git log for the final Phase 19.6 commit hash.
