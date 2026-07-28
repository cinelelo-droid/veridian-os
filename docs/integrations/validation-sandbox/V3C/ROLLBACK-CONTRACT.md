# Rollback and Commit-Point Contract (normative companion to ROLLBACK-COMMIT-POINTS.tsv)

Governing rules: RAC-RB-01..RAC-RB-03, RAC-TX-01, RAC-CLN-01.
Machine-readable twins: `ROLLBACK-COMMIT-POINTS.tsv` (twelve rows Ãƒâ€” twelve
cells) and `OPERATION-TRANSACTION-SURFACE.tsv` (mode-split rows).

## Commit classifications (exact enum Ã¢â‚¬â€ verifier C13/C20, corrected in V3C.R3)

- **C1-SINGLE-MUTATION-ATOMIC** Ã¢â‚¬â€ exactly one commit resource:
  SetupProcess, RemoveSecurityContext, BindProcessContext, SetProcessCreds,
  RevokeContextEpoch.
- **C2-MULTI-MUTATION-COMMIT-AT-RETURN** Ã¢â‚¬â€ CleanupProcess (multi-phase
  reclamation; per-delivery cancellations commit during phase 0B before
  the failure-barrier early `Ok(report)`, server.rs:3671-3778).
- **C3-PAIRED-MUTATION-WITH-ROLLBACK** Ã¢â‚¬â€ SetupSecurityContext (counter
  THEN slot, security.rs:506-526); OfferCopy (3 commits); OfferMove
  (2 commits); **ClaimDelivery Ã¢â‚¬â€ C3 for BOTH modes** (Copy 2 commits
  server.rs:3368-3490; Move 4 commits server.rs:3492-3610);
  **CancelDelivery Ã¢â‚¬â€ C3 for BOTH modes** (Copy 4 commits
  server.rs:3062-3157: driver close + target open-file removal +
  delegation removal + delivery cancellation; Move 3 commits
  server.rs:3198-3264: driver close + target open-file removal + terminal
  delivery transition); InsertHandle's frozen future four-stage surface.

CancelDelivery is NOT C1 (the V3C draft classification is removed):
multiple independent live resources commit in sequence and no
source-backed atomicity primitive exists today. It may return to C1 only
via a future transaction primitive that is itself explicitly marked
REQUIRES-INSTRUMENTATION. ClaimDelivery is C3 for the same reason.

## Rollback authority principle (RAC-RB-01, corrected in V3C.R3)

Rollback authority exists ONLY where the live public API or a named
future instrumented surface provides it. Synchronous execution alone
grants NO authority over live internals:

- **SetupSecurityContext** Ã¢â‚¬â€ the public API exposes NO slot/counter
  rollback; FP-VFS-003 rollback is REQUIRES-INSTRUMENTATION (future
  transactional `create_context` or checkpoint/restore around
  security.rs:506-526); the adapter MUST NOT access or restore
  `SecurityContextMap` internals.
- **RevokeContextEpoch** Ã¢â‚¬â€ no epoch restore in the public API;
  REQUIRES-INSTRUMENTATION checkpoint/restore around `bump_epoch`; the
  adapter MUST NOT write the epoch counter directly.
- **InsertHandle** Ã¢â‚¬â€ the frozen future surface
  (`ValidationVfsFixtureHarness::install_handle`) carries REQUIRES-INSTRUMENTATION
  rollback; `register_handle_as_fd` is test-only and is NOT this
  transaction.
- **Offer/Claim/Cancel** Ã¢â‚¬â€ every partial-state window is
  REQUIRES-INSTRUMENTATION with the named future surface
  (OPERATION-TRANSACTION-SURFACE.md); no live rollback primitive exists
  today.

## CleanupProcess semantics (RAC-CLN-01, source-exact)

Derived directly from server.rs:3671-3778:

- the function returns `Ok(CleanupReport)` Ã¢â‚¬â€ NO `ProcessNotBound` and NO
  `InternalError` return exists in the current body;
- delivery cancellations occur BEFORE namespace/security unbind;
- successful cancellations can commit before a later cancellation fails
  (phase 0B commits per delivery);
- `failed_delivery_cancellations != 0` causes an early `Ok(report)`
  (phase 0C failure barrier) with partial state already durable;
- namespace/security unbind failures become report booleans.

Frozen model policy: **complete-success precondition** Ã¢â‚¬â€ under conforming
model state `failed_delivery_cancellations` is 0; nonero is
FATAL-INFRASTRUCTURE with the early-return report as evidence; cleanup of
an unknown pid is a no-op Success (zero-count report, unbound flags
false). Report fields: `failed_delivery_cancellations` COMPARE==0,
`namespace_unbound`/`security_unbound` COMPARE vs the model expectation,
successful removal counts NORMALIZE vs the snapshot delta (RAC-CLN-01;
IGNORED-FIELDS rows IF-11/IF-18/IF-19/IF-20).

## The five distinguished failure categories (RAC-RB-02)

1. **Semantic rejection before mutation** Ã¢â‚¬â€ admission failure; state
   untouched (BEFORE-admission conditions only Ã¢â‚¬â€ never claimed for
   FP-VFS-002, see RAC-FLT-03).
2. **Partial mutation requiring rollback** Ã¢â‚¬â€ torn paired write; rollback
   mandatory via the instrumented surface and verified by
   `RollbackCheck::assert_rollback`; expected InternalError after
   successful rollback+retry, else infrastructure-terminal Violation.
3. **Committed mutation with lost response** Ã¢â‚¬â€ reconcile by post-commit
   snapshot observation (D3-IF-007) and deterministic request_id
   (D4-IF-007); NEVER blind replay of non-idempotent operations.
4. **Transport failure before admission** Ã¢â‚¬â€ excluded under the in-process
   transport (asserted never).
5. **Transport failure after commit** Ã¢â‚¬â€ same reconciliation as (3).

## Replay governance (RAC-RB-03, corrected in V3C.R3)

- Offer transport replay: same `(source_pid, request_id, identical
  payload)` returns the existing `delivery_id` with NO second mutation
  (find_offer, server.rs:2675-2683/2858-2866); same request_id with
  different payload Ã¢â€ â€™ InternalError/CONTRACT-VIOLATION; new request_id Ã¢â€ â€™
  new operation (RAC-REPLAY-01).
- Claim terminal replay: an already-Claimed record replayed by the
  correct target returns the existing `ClaimedHandleInfo`
  (replay_claimed_handle, read-only) Ã¢â‚¬â€ NOT a contract violation; wrong
  target Ã¢â€ â€™ NotFound; inconsistent cross-links Ã¢â€ â€™
  InternalError/FATAL-INFRASTRUCTURE.
- Cancel: second cancel surfaces NotFound-class (terminal record) Ã¢â‚¬â€ a
  natural outcome, not a violation.
- Idempotent administrative operations (SetupProcess rebind,
  SetProcessCreds overwrite) MAY replay; RevokeContextEpoch replays
  increment again Ã¢â€ â€™ CONTRACT-VIOLATION.
