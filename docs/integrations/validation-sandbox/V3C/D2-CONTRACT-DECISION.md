# D2 Contract Decision (regenerated at V3C.R2)

**D2 contract definition: CONTRACT-COMPLETE.**
**D2 implementation: NOT AUTHORIZED** — BLOCKED-ON-D3 + BLOCKED-ON-D4 +
BLOCKED-ON-LIVE-SURFACE/INSTRUMENTATION.

## Why the contract is now complete

V3C.R2 repaired every semantic defect in the V3C contract and bound it to
the canonical live source at `7d459be…`:

- **All 12 model operations** map to exact live entry points verified
  from the committed `SOURCE-SURFACE.json` (27 marker-validated entry
  points: path/lines/visibility/cfg/signature/success/error forms/ordered
  writes/replay branches/blob) — LIVE-ENTRY-POINT-SURFACE.tsv.
- **No test-only surface is a production API**: `register_handle_as_fd`
  and `set_next_request_id` are `#[cfg(test)]` with
  `production_available = false`, verifier-enforced (C18).
- **InsertHandle**: frozen future production fixture transaction
  `install_validation_fixture` (Option A), `implementation_dependency =
  BLOCKED-ON-LIVE-SURFACE`; the test-only client FD method is forbidden
  as the complete operation.
- **Request-ID**: D4-IF-007 freezes the production-visible future
  interface (adapter-owned allocation, constructor/transport
  configuration seeding, exact transport-replay preservation, monotonic
  advance, overflow guard); the `#[cfg(test)]` setter is explicitly NOT
  that interface.
- **Fault sets agree exactly** across all four normative surfaces
  (OPERATION-FAULT-BINDING.tsv, VFS-FAULT-POINTS.tsv operations_applicable,
  OPERATION-MAPPING.tsv fault_points, REAL contract RAC-OP fault_boundary)
  — C17; canonical labels exact (FP-VFS-001..005) — the mislabels are
  gone; FP-VFS-002 semantics resolved (INJECTED-FAULT-NO-MUTATION,
  grounded in the canonical fault controller; invariant RAC-FLT-03/C16);
  FP-VFS-004 applicability follows one source-backed rule (wire opcodes
  only; synchronous admin collapses into FP-VFS-005).
- **Replay rules match live code**: find_offer dedup (server.rs:2675-2683
  Copy / 2858-2866 Move — identical payload → existing delivery_id, no
  second mutation; mismatched payload → InternalError/CONTRACT-VIOLATION;
  new request_id → new operation); idempotent terminal claim replay
  (replay_claimed_handle, server.rs:3295-3366 — NOT a violation);
  second cancel → NotFound-class natural outcome — C19.
- **Transaction classifications match ordered writes**: C1 rows have one
  commit resource; ClaimDelivery and CancelDelivery are C3 for BOTH modes
  (Copy/Move rows separate; CancelDelivery Copy = 4 commits
  server.rs:3062-3157, Move = 3 commits server.rs:3198-3264); multi-
  resource rows are never C1; rollback authority is never inferred from a
  synchronous call; delivery allocation cited as
  `commit_prepared_allocation` (server.rs:1870-1880), NOT
  security.rs:512-520 — C20.
- **CleanupProcess is source-exact** (server.rs:3671-3778): always
  Ok(CleanupReport); no ProcessNotBound/InternalError returns; failure
  barrier with per-delivery commits; complete-success precondition;
  CleanupReport fields classified separately (failed_delivery_cancellations
  COMPARE==0; namespace_unbound/security_unbound COMPARE; success counts
  NORMALIZE) — C21.
- **Critical source references** verified by symbol/span identity from
  SOURCE-SURFACE — C22.

## Verification evidence

- Strict verifier: **positive PASS 22/22** (C1–C22),
  `logs/v3c-r2-verify-positive`, exit 0.
- **29/29 negative controls reject** (16 retained from V3C.R1 + 13 new):
  FP-VFS-004↔005 label swap → C17; FP-VFS-003↔004 label swap → C17;
  missing catalogue fault → C17; extra fault → C17;
  register_handle_as_fd marked production → C18; test-only setter as
  production interface → C19; OfferCopy non-idempotent → C19; claim
  replay as violation → C19; CancelDelivery.Copy → C1 → C20;
  CancelDelivery.Move writes gutted → C20; CleanupProcess
  ProcessNotBound → C21; failed_delivery_cancellations
  IGNORE-WITH-PROOF → C21; stale security.rs:512-520 reference → C22
  (plus the 16 original controls → C1/C2/C3/C8/C9/C12/C13/C14/C15/C16).

## What remains blocked and why

- **D3 = FAIL** — D3-IF-001..010 specify the required interface; no
  authoritative normalized snapshot contract exists; test helpers, debug
  dumps and trace DTOs are insufficient.
- **D4 = FAIL** — D4-IF-001..010 specify the required interface; no
  authoritative deterministic ID-mapping contract exists; equal
  widths/casts are insufficient; D4-IF-010 (object-id class) unresolved.
- **Plane B = BLOCKED** (requires all four PASS).
- **Validation V3 implementation = NOT AUTHORIZED.**

## Authorization boundary after V3C.R2

Next authorized phase: **D3 normalized snapshot contract definition**.
Explicitly NOT authorized: RealVfsAdapter implementation, model import,
root tests, validation CLI, ABI checker, V8, real/kernel transport,
marking Plane B passed, beginning D3 implementation within V3C.R2.
