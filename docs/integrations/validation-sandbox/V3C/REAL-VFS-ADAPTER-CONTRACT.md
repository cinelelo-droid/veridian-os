# REAL-VFS-ADAPTER-CONTRACT — Authoritative D2 Contract (FROZEN, UNIMPLEMENTED)

**Status:** normative contract definition ONLY. This contract is
authoritative within the Validation integration and is UNIMPLEMENTED. It
authorizes no implementation. D3 and D4 remain separate, unresolved gates.

Machine-readable twin: `REAL-VFS-ADAPTER-CONTRACT.tsv` (same rules; the
TSV and this document MUST agree — verifier check C10). Normative terms
(MUST, MUST NOT, SHALL, SHALL NOT, MAY) follow RFC-2119 usage.

## Pinned surfaces

- live VFS: `crates/veridian-vfs-core` (package `veridian-vfs-proto`) at
  checkpoint `7d459be6b6fc12d21cf55dab697d3dff1cd805b2`, canonical
  17-file crate from source-freeze `c04034e…`;
- canonical model: `veridian-vfs-model` at `e2cf8307…` (canonical
  validation source; NOT the dirty detached sandbox, NOT rejected master).

## 1. Scope rules

- **RAC-SCOPE-01** — This document is the authoritative RealVfsAdapter
  contract; it is frozen at V3C; it is unimplemented.
- **RAC-SCOPE-02** — The adapter SHALL emit only `OfferHandle`,
  `ClaimHandle`, `CancelHandle` as model-mapped opcodes. The twelve file
  opcodes (Open…Rmdir) are FORBIDDEN-DURING-DIFFERENTIAL-RUN;
  `ObserveHandleMove` is OBSERVATION-ONLY; `AcknowledgeHandleMove` and
  `AcknowledgeHandleClaim` are ADAPTER-INTERNAL (per
  `LIVE-ONLY-OPCODE-POLICY.tsv`). Emission of any other opcode is a
  CONTRACT-VIOLATION.
- **RAC-SCOPE-03** — The adapter SHALL use only the canonical in-process
  transport (`InProcessVfsTransport`, `inprocess_transport.rs:50`).
  Real/kernel transport remains separately gated and out of scope.

## 2. Operation mapping rules (see OPERATION-MAPPING.md/.tsv)

Each rule binds one model operation to its exact live entry point,
request fields, actor/rights/epoch preconditions, outcome mapping,
idempotency, commit point, rollback boundary, fault points, snapshot
effects and ID dependencies:

- **RAC-OP-01** SetupProcess → `ProcessNamespaceMap::bind_process` (administrative, idempotent).
- **RAC-OP-02** CleanupProcess → `VfsServer::cleanup_process` (server.rs:3671-3778; the body
  returns Ok(CleanupReport) and produces NO ProcessNotBound/InternalError; complete-success
  precondition, RAC-CLN-01).
- **RAC-OP-03** SetupSecurityContext → `security::create_context`
  (security.rs:506-526; live-allocated id recorded via D4-IF-002;
  verified write order next_id THEN entries; the public API exposes NO
  slot/counter rollback — FP-VFS-003 rollback is
  REQUIRES-INSTRUMENTATION; the adapter MUST NOT access
  SecurityContextMap internals).
- **RAC-OP-05** InsertHandle → FROZEN FUTURE SURFACE
  `install_validation_fixture` (BLOCKED-ON-LIVE-SURFACE); the
  `#[cfg(test)]` `register_handle_as_fd` MUST NOT be used as the
  complete live operation (RAC-LIVE-01).
- **RAC-OP-08, RAC-OP-09** ClaimDelivery/CancelDelivery are C3 for BOTH modes
  with separate Copy/Move transaction rows; ClaimDelivery terminal
  replay is idempotent (not a violation); second CancelDelivery
  surfaces NotFound-class as a natural outcome.
- **RAC-OP-04** RemoveSecurityContext → `VfsServer::remove_security_context` (Busy is a model outcome here).
- **RAC-OP-06** OfferCopy → `handle_offer_handle` (COPY) → `offer_delegated_handle_with_request`
  (find_offer replay dedup; three commits; RAC-REPLAY-01, RAC-TX-01).
- **RAC-OP-07** OfferMove → `handle_offer_handle` (MOVE) → `offer_moved_handle_with_request`
  (`has_pending_move_source → AlreadyExists`; two commits).
- **RAC-OP-10** BindProcessContext → `security::bind_process_context`.
- **RAC-OP-11** SetProcessCreds → `VfsServer::update_process_credentials` (idempotent overwrite).
- **RAC-OP-12** RevokeContextEpoch → `security::bump_epoch`.

No operation row contains placeholders; rows blocked on D3/D4 name the
exact dependency (InsertHandle/object → D4-IF-010).

## 3. Outcome and error rules (see OUTCOME-ERROR-MAPPING.md/.tsv)

- **RAC-OUT-01** — All 40 live `VfsError` variants are classified exactly
  once; no catch-all exists.
- **RAC-OUT-02** — All 12 model `VfsOutcome` variants are covered; the
  unused variant `Unsupported` is contracted as never-produced with an
  assertion obligation.
- **RAC-OUT-03** — Transport error classes (BrokenPipe/Interrupted/
  WouldBlock) are distinguished from semantic VFS errors
  (IGNORED-NONDETERMINISTIC-TRANSPORT, asserted absent under the
  in-process transport).
- **RAC-OUT-04** — Stale generation/epoch errors (Revoked) are mapped
  separately from permission errors (PermissionDenied); conflation is a
  contract violation.
- **RAC-OUT-05** — Replay/idempotency errors (Busy, AlreadyExists) are
  mapped explicitly per operation scope.

## 4. Actor, rights and security-context rules (see ACTOR-RIGHTS-CONTRACT.md/.tsv)

- **RAC-ACT-01** — Every request SHALL carry an explicitly mapped actor;
  ambient/default/thread-local/inherited identity is FORBIDDEN.
- **RAC-ACT-02** — Actor lookup precedes rights evaluation precedes
  request construction (failure priority NotFound before PermissionDenied).
- **RAC-ACT-03** — Values snapshotted at offer/claim (pids, contexts,
  epochs, rights, mode, flags) are COMPARE fields.
- **RAC-ACT-04** — Live epochs are authoritative; auto-refresh is
  FORBIDDEN; stale holders observe Revoked at claim scope; the full
  stale-error catalogue is the named requirement D4-IF-003 (not invented).
- **RAC-ACT-05** — Rights compare bitwise with the DELEGATE_HANDLE
  precondition and DELEGABLE_HANDLE_RIGHTS mask, identically on both sides.

## 5. Fault-point rules (see VFS-FAULT-CONTRACT.md, VFS-FAULT-POINTS.tsv)

- **RAC-FLT-01** — The five canonical points FP-VFS-001..005
  (BEFORE_REQUEST; AFTER_ADMISSION_BEFORE_MUTATION;
  AFTER_FIRST_MUTATION_BEFORE_COMMIT; AFTER_COMMIT_BEFORE_RESPONSE;
  AFTER_RESPONSE_BEFORE_SNAPSHOT) are the exhaustive catalogue; every
  operation names zero or more of exactly these points.
- **RAC-FLT-02** — FP-VFS-002/003 (and FP-VFS-004 for wire responses) are
  REQUIRES-INSTRUMENTATION: no live hook exists today; the future
  integration surface is named per point; they MUST NOT be claimed
  testable until that surface exists. FP-VFS-001 and FP-VFS-005 are
  implementable at the adapter layer. FP-VFS-002 is grounded in the
  canonical fault controller: an injection there is `FaultDecision::Fail`
  at a `PreCommitRollbackRequired` `FaultPointId` with zero mutations —
  the classification **INJECTED-FAULT-NO-MUTATION**, compared as
  `InjectedFault` metadata (veridian-fault-injection/src/lib.rs:13/25/48),
  never as a `VfsOutcome`.
- **RAC-FLT-03** — after-admission invariant (verifier C16): an injection
  at FP-VFS-002 (after admission genuinely PASSED, before mutation) MUST
  NOT be represented as a natural admission failure. No `VfsOutcome` of
  `NotFound`, `PermissionDenied` or `Revoked` may be produced or compared
  for such an injection; the model action is unapplied and the pre-state
  is unchanged. Natural semantic rejections belong to BEFORE-admission
  paths only.

## 6. Rollback and commit-point rules (see ROLLBACK-CONTRACT.md, ROLLBACK-COMMIT-POINTS.tsv)

- **RAC-RB-01** — Every model operation has a commit classification
  (C1 single-mutation atomic / C2 multi-mutation commit-at-return /
  C3 paired-mutation with pre-commit rollback) with all ten required
  properties defined. Rollback authority exists ONLY where the live API
  or a named future instrumented surface provides it — synchronous
  execution alone grants NO authority over live internals.
- **RAC-RB-02** — The contract distinguishes the five failure categories:
  semantic rejection before mutation; partial mutation requiring
  rollback; committed mutation with lost response; transport failure
  before admission; transport failure after commit.
- **RAC-RB-03** — Blind replay of non-idempotent operations is FORBIDDEN;
  reconciliation uses snapshot observation (D3-IF-007) and deterministic
  request_ids (D4-IF-007).

## 7. Determinism rules (see ADAPTER-DETERMINISM.md/.tsv)

- **RAC-DET-01** — No dependence on wall-clock time, host thread
  scheduling, pointer/address values, HashMap iteration order, unseeded
  randomness or ambient process identity.
- **RAC-DET-02** — request_ids come from a single scenario-seeded
  monotonic counter (`set_next_request_id`, `client.rs:925`); reuse and
  overflow are FORBIDDEN (overflow error class named via D4-IF-007).
- **RAC-DET-03** — Strictly sequential synchronous transport on a single
  client.
- **RAC-DET-04** — Fault schedule and ADAPTER-INTERNAL emissions are a
  pure function of seed and operation index.
- **RAC-DET-05** — Digests use the canonical ordering of D3-IF-010.

## 8. Snapshot dependency boundary (D3)

- **RAC-D3-01** (BLOCKED-ON-D3) — The adapter SHALL obtain all compared
  state exclusively through the interface `D3-IF-001..D3-IF-010` defined
  in `D3-REQUIRED-SNAPSHOT-INTERFACE.tsv`. This contract defines the
  interface the adapter REQUIRES; it does NOT define the normalized
  snapshot itself. **D2 implementation cannot begin until D3 supplies
  this interface authoritatively.** D3 is NOT passed by V3C.

## 9. ID-mapping dependency boundary (D4)

- **RAC-D4-01** (BLOCKED-ON-D4) — Every ID class resolves through
  `D4-IF-001..D4-IF-010` in `D4-REQUIRED-ID-INTERFACE.tsv`; numeric casts
  and positional indexes are FORBIDDEN. **D2 implementation cannot begin
  until D4 supplies this interface authoritatively.** D4 is NOT passed by
  V3C.
- **RAC-D4-02** (BLOCKED-ON-D4) — The model `InsertHandle.object` field
  has no live counterpart; D4-IF-010 is the named unresolved interface;
  the adapter MUST NOT invent a mapping (handled by IGNORED-FIELDS
  IF-OBJECT with proof until resolved).

## 10. Ignored-field rules (see IGNORED-FIELDS.md/.tsv)

- **RAC-IGN-01** — The exclusion set is exactly IGNORED-FIELDS.tsv: 16
  grouped rows, 32 atomic fields (per-row `atomic_field_count`; two counts
  derived from SOURCE-SURFACE.json — CleanupReport 7, SnapshotDto 10), 17
  distinct IF-NN verification obligations; the default set is empty;
  every IGNORE-WITH-PROOF row carries rationale,
  cannot-affect-later-behavior proof, verification obligation and source
  evidence; D3/D4-DEPENDENT rows resolve only through named interface ids.
- **RAC-IGN-02** — Reserved wire fields are zero-filled and COMPAREd as
  zero; they are never ignored on the wire.

## 10b. Live-surface, replay, transaction and cleanup rules (V3C.R2)

- **RAC-LIVE-01** — every model operation maps to exactly one
  authoritative live entry point verified from SOURCE-SURFACE.json
  (path/lines/visibility/cfg/signature); no `#[cfg(test)]` method
  (`register_handle_as_fd`, `set_next_request_id`) may be presented as a
  production-available adapter surface; InsertHandle is frozen as a
  future production-compiled fixture transaction
  (implementation_dependency = BLOCKED-ON-LIVE-SURFACE). Verifier C18.
- **RAC-REPLAY-01** — transport replay vs semantic re-execution is
  distinguished exactly: offer same `(source_pid, request_id, identical
  payload)` → existing `delivery_id`, no second mutation (find_offer);
  same request_id + different payload → InternalError/CONTRACT-VIOLATION;
  new request_id → new operation; terminal Claimed replay by the correct
  target → existing `ClaimedHandleInfo` (idempotent, NOT a violation);
  wrong target → NotFound; inconsistent cross-links →
  InternalError/FATAL-INFRASTRUCTURE; request_id allocation follows
  D4-IF-007's production-visible future interface (the `#[cfg(test)]`
  setter is not that interface). Verifier C19.
- **RAC-TX-01** — transaction classifications follow ordered writes:
  C1 rows have exactly one commit resource; multi-resource operations are
  C3 (CleanupProcess C2); mode-specific rows where the mode changes the
  write sequence; CancelDelivery C3 for both modes (never C1 without a
  source-backed future atomic primitive, itself REQUIRES-INSTRUMENTATION);
  rollback authority is never inferred from a synchronous call; delivery
  allocation is cited as `commit_prepared_allocation` (server.rs:1870-1880),
  NOT security.rs:512-520. Verifier C20.
- **RAC-CLN-01** — CleanupProcess records the actual live behavior
  (server.rs:3671-3778): always `Ok(CleanupReport)`; no
  ProcessNotBound/InternalError returns; cancellations before unbind;
  per-delivery commits before the failure barrier; unbind failures as
  report booleans; complete-success precondition with nonzero
  `failed_delivery_cancellations` as FATAL-INFRASTRUCTURE; CleanupReport
  fields classified separately (NOT wholly IGNORE-WITH-PROOF). Verifier C21.

## 11. Status

- **RAC-STA-01** — Contract completion (verifier pass + all negative
  controls rejecting) is distinct from implementation completion. After
  V3C: RealVfsAdapter implementation remains NOT AUTHORIZED; D3 remains
  FAIL; D4 remains FAIL; Plane B remains BLOCKED; the next authorized
  phase is the D3 normalized snapshot contract-definition phase only.
