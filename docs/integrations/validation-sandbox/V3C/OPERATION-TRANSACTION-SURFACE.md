# Operation Transaction Surface (normative companion to OPERATION-TRANSACTION-SURFACE.tsv)

Governing rule: RAC-TX-01. Machine-readable twin:
`OPERATION-TRANSACTION-SURFACE.tsv` (14 rows — mode-specific rows where
the mode changes the write sequence: `ClaimDelivery.Copy`,
`ClaimDelivery.Move`, `CancelDelivery.Copy`, `CancelDelivery.Move`).

## Classification rule (source-backed)

Atomicity is NEVER inferred from a synchronous function call. A row's
commit classification follows its ordered writes:

- **C1-SINGLE-MUTATION-ATOMIC** — exactly one commit resource:
  SetupProcess (slot write), RemoveSecurityContext (single removal),
  BindProcessContext (single binding write), SetProcessCreds (single
  overwrite), RevokeContextEpoch (single counter write).
- **C2-MULTI-MUTATION-COMMIT-AT-RETURN** — CleanupProcess: multi-phase
  reclamation with a failure barrier; per-delivery cancellations commit
  during phase 0B before the early `Ok(report)` barrier
  (server.rs:3671-3778).
- **C3-PAIRED-MUTATION-WITH-ROLLBACK** — SetupSecurityContext
  (next_id THEN entries, security.rs:506-526); OfferCopy (prepare ×3 +
  driver duplicate + three commits); OfferMove (prepare ×2 + duplicate +
  two commits); ClaimDelivery.Copy (2 commits) / .Move (4 commits);
  CancelDelivery.Copy (4 commits) / .Move (3 commits); InsertHandle's
  frozen future four-stage surface.

Multi-resource rows (ordered_write_2 non-empty) MUST NOT be classified
C1 (verifier C20). CancelDelivery is C3 for BOTH modes — it may return to
C1 only via a source-backed future transaction primitive that is itself
marked REQUIRES-INSTRUMENTATION.

## Exact commit sequences (canonical source)

- **OfferCopy** (server.rs:2660-2823): VALIDATE (incl. find_offer dedup)
  → PREPARE open_files/delegation/delivery previews → LAST FALLIBLE
  `driver.duplicate_handle` → COMMIT open_files (target entry
  PendingDelivery) + delegation (Active) + delivery record
  (`commit_prepared_allocation`: `records[idx]` insert THEN `next_id`
  advance, server.rs:1870-1880).
- **OfferMove** (server.rs:2848-2959): same minus the delegation table;
  plus `has_pending_move_source → AlreadyExists` admission.
- **ClaimDelivery.Copy** (3368-3490): epoch/rights/delegation admission
  → LAST FALLIBLE driver-state check → COMMIT activation (target Active)
  + claim (record Claimed).
- **ClaimDelivery.Move** (3492-3610): admission + source-removal
  validation + cross-links → LAST FALLIBLE source `prepare_close` →
  COMMIT driver close + source removal + target activation +
  `commit_move_terminal`.
- **CancelDelivery.Copy** (3062-3157): prepare stages + cross-link
  validation → COMMIT driver close + target open-file removal +
  delegation removal + delivery cancellation.
- **CancelDelivery.Move** (3198-3264): prepare stages + source
  validation + cross-links → COMMIT driver close + pending target removal
  + terminal delivery transition.
- **CleanupProcess** (3671-3778): phase 0A pending snapshot → 0B
  per-delivery cancellations (independent commits) → 0C failure barrier
  (early `Ok(report)` if `failed_delivery_cancellations != 0`) → terminal
  receipt cleanup → phase 1 source-delegation revoke → phase 2
  target-delegation removal → phase 3 handle+driver close → namespace
  unbind (report boolean) → security unbind (report boolean) → private
  context reclaim → `Ok(report)`.

## Delivery-allocation reference (corrected)

Delivery-record allocation is cited as
`HandleDeliveryTable::commit_prepared_allocation` (server.rs:1870-1880,
`records[idx]` insertion BEFORE `next_id` update). `security.rs:512-520`
is NOT used as the delivery-allocation reference anywhere; the
context-slot/counter pair is cited as `create_context` (security.rs:506-526,
`next_id` advance BEFORE `entries[idx]` insertion).

## Rollback surfaces

Every partial-state window is REQUIRES-INSTRUMENTATION with a named
future surface; no live rollback primitive exists today; the adapter
MUST NOT reach into the internals. See ROLLBACK-CONTRACT.md and the
`rollback_surface` column.
