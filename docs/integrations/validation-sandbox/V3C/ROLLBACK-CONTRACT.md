# Rollback and Commit-Point Contract (normative companion to ROLLBACK-COMMIT-POINTS.tsv)

Governing rules: RAC-RB-01..RAC-RB-03. Machine-readable twin:
`ROLLBACK-COMMIT-POINTS.tsv` (twelve rows × twelve cells,
verifier-checked; no operation is left without a commit-point
classification).

## Commit classifications (exact enum — verifier C13)

- **C1-SINGLE-MUTATION-ATOMIC** — SetupProcess, RemoveSecurityContext,
  InsertHandle, CancelDelivery, BindProcessContext, SetProcessCreds,
  RevokeContextEpoch.
- **C2-MULTI-MUTATION-COMMIT-AT-RETURN** — CleanupProcess, ClaimDelivery.
- **C3-PAIRED-MUTATION-WITH-ROLLBACK** — SetupSecurityContext, OfferCopy,
  OfferMove.

## Rollback authority principle (RAC-RB-01, corrected in V3C.R1)

Rollback authority exists ONLY where the live public API or a named
future instrumented surface provides it. Synchronous execution alone
grants NO authority over live internals. Concretely:

- **SetupSecurityContext** — the public API (`security::create_context`,
  security.rs:506) exposes NO slot/counter rollback. The V3C draft claim
  that the adapter performs rollback "because the call is synchronous"
  was invalid and is removed. FP-VFS-003 rollback for this operation is
  REQUIRES-INSTRUMENTATION: the named future surface is a transactional
  `create_context` or a checkpoint/restore pair around the slot write and
  `next_id` advance (security.rs:512-520). The adapter MUST NOT access or
  restore `SecurityContextMap` internals. Until the instrumentation
  exists the point is not testable.
- **RevokeContextEpoch** — the public API exposes no epoch restore;
  rollback is REQUIRES-INSTRUMENTATION (future checkpoint/restore around
  `bump_epoch`, security.rs:623); the adapter MUST NOT write the epoch
  counter directly.
- **InsertHandle** — single commit step; no partial state observable; no
  rollback required; no fd-table internals access beyond the public
  client method.

## The five distinguished failure categories (RAC-RB-02)

1. **Semantic rejection before mutation** — admission failure; state
   untouched; maps to the model's rejection outcome (BEFORE-admission
   conditions only — never claimed for FP-VFS-002, see RAC-FLT-03).
2. **Partial mutation requiring rollback** — torn paired write; rollback
   mandatory via the instrumented surface and verified by
   `RollbackCheck::assert_rollback`; expected InternalError after
   successful rollback+retry, else infrastructure-terminal Violation.
3. **Committed mutation with lost response** — reconcile by post-commit
   snapshot observation (D3-IF-007) and deterministic request_id
   (D4-IF-007); NEVER blind replay of non-idempotent operations.
4. **Transport failure before admission** — excluded under the in-process
   transport (asserted never).
5. **Transport failure after commit** — same reconciliation as (3).

## Per-operation contract elements (all twelve present in every row)

pre-mutation state; first mutation; commit point; post-commit state;
rollback scope; irreversible effects; terminal records; response timing;
snapshot timing (after the response, FP-VFS-005); replay behavior after
interruption; commit classification.

## Replay governance (RAC-RB-03)

Non-idempotent operations MUST NOT be blindly replayed; reconciliation
uses terminal-record visibility (D3-IF-007) and the seeded request_id
(D4-IF-007). Idempotent operations (SetupProcess, SetProcessCreds) MAY
replay; InsertHandle replays legitimately reproduce AlreadyExists.
