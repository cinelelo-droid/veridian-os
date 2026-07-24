# Rollback and Commit-Point Contract (normative companion to ROLLBACK-COMMIT-POINTS.tsv)

Governing rules: RAC-RB-01..RAC-RB-03. Machine-readable twin:
`ROLLBACK-COMMIT-POINTS.tsv` (12 rows — one per model operation; no
operation is left without a commit-point classification).

## Commit classifications (every operation carries one)

- **C1-SINGLE-MUTATION-ATOMIC** — SetupProcess, RemoveSecurityContext,
  InsertHandle, CancelDelivery, BindProcessContext, SetProcessCreds,
  RevokeContextEpoch: a single state cell (or a logically atomic
  transition) is the commit; rollback, where applicable, restores that
  cell (REQUIRES-INSTRUMENTATION where the live mutation is internal).
- **C2-MULTI-MUTATION-COMMIT-AT-RETURN** — CleanupProcess, ClaimDelivery:
  several resources change; the synchronous return is the commit point;
  intra-operation rollback is REQUIRES-INSTRUMENTATION; after commit,
  effects are terminal.
- **C3-PAIRED-MUTATION-WITH-ROLLBACK** — SetupSecurityContext, OfferCopy,
  OfferMove: two paired cells (slot+counter; record+id-advance;
  record+source-handle-mark); pre-commit rollback = release first cell
  and restore the second; post-commit = irreversible except via model
  operations (CancelDelivery/CleanupProcess).

## The five distinguished failure categories (RAC-RB-02)

1. **Semantic rejection before mutation** — admission failure; state
   untouched; maps to the model's rejection outcome (FP-VFS-002 window).
2. **Partial mutation requiring rollback** — torn paired write; rollback
   mandatory; expected InternalError or FATAL-INFRASTRUCTURE
   (FP-VFS-003 window).
3. **Committed mutation with lost response** — state committed, response
   lost; reconcile by post-commit snapshot observation (D3-IF-007) and
   deterministic request_id (D4-IF-007); NEVER blind replay of
   non-idempotent operations (FP-VFS-004 window).
4. **Transport failure before admission** — excluded under the
   in-process transport (asserted never; IGNORED-NONDETERMINISTIC-
   TRANSPORT classes).
5. **Transport failure after commit** — same reconciliation as (3).

## Per-operation contract elements (all present in every row)

pre-mutation state; first mutation; commit point; post-commit state;
rollback scope; irreversible effects; terminal records; response timing;
snapshot timing (always after the response, per FP-VFS-005); replay
behavior after interruption; commit classification.

## Replay governance (RAC-RB-03)

Non-idempotent operations (offers, claims, cancels, context removal,
epoch revocation) MUST NOT be blindly replayed after interruption; the
adapter reconciles via terminal-record visibility (D3-IF-007) and the
seeded request_id (D4-IF-007). Idempotent operations (SetupProcess,
SetProcessCreds) MAY replay; InsertHandle replays legitimately reproduce
AlreadyExists, which is the model outcome.
