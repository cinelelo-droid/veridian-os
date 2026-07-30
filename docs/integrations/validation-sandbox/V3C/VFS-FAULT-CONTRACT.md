# VFS Fault-Point Catalogue (normative companion to VFS-FAULT-POINTS.tsv)

Governing rules: RAC-FLT-01, RAC-FLT-02, RAC-FLT-03, RAC-TX-01.
Machine-readable twins: `VFS-FAULT-POINTS.tsv` (five rows Ã— twelve cells)
and `OPERATION-FAULT-BINDING.tsv` (twelve operations Ã— five points). The
V3B audit found NO VFS-specific fault points; this catalogue defines them
authoritatively at adapter level WITHOUT implementing them.

## Canonical labels (exact â€” verifier C17)

| ID | canonical point |
|---|---|
| FP-VFS-001 | BEFORE_REQUEST |
| FP-VFS-002 | AFTER_ADMISSION_BEFORE_MUTATION |
| FP-VFS-003 | AFTER_FIRST_MUTATION_BEFORE_COMMIT |
| FP-VFS-004 | AFTER_COMMIT_BEFORE_RESPONSE |
| FP-VFS-005 | AFTER_RESPONSE_BEFORE_SNAPSHOT |

Every occurrence of a fault ID with a textual point name in any normative
document matches this table exactly. (The V3C draft's mislabels â€”
"FP-VFS-004 AFTER_RESPONSE_BEFORE_SNAPSHOT" and "FP-VFS-003
AFTER_COMMIT_BEFORE_RESPONSE" â€” are removed.)

## FP-VFS-002 semantics â€” Resolution A (INJECTED-FAULT-NO-MUTATION)

The V3C draft contradicted itself: the point was defined as
after-admission but expected the natural admission-failure outcomes
(NotFound/PermissionDenied/Revoked), pretending a completed admission
check had failed. Forbidden (invariant RAC-FLT-03, verifier C16).

V3C.R3 adopts Resolution A, grounded in the canonical fault controller
(foundation crate `veridian-fault-injection`, byte-identical to
`e2cf8307`; pinned in SOURCE-SURFACE.json):

- `FaultDecision {Continue, Fail}` (lib.rs:48) â€” the canonical
  fault-controller result;
- `FaultPhase {PreCommitRollbackRequired, PostCommitStateCommitted}`
  (lib.rs:13) â€” FP-VFS-002 carries `PreCommitRollbackRequired`;
- `InjectedFault {point, occurrence, phase}` recorded in
  `FaultController.injected_faults` (lib.rs:25-31) â€” fault-controller
  metadata;
- `RollbackCheck::assert_rollback(before, after)` (lib.rs:107) â€” vacuously
  true at a pre-mutation point;
- `FaultConfig::FailAtOccurrence` (lib.rs:54-63) â€” the deterministic
  schedule driving the exact retry.

**INJECTED-FAULT-NO-MUTATION** means exactly: (1) no `VfsOutcome` is
fabricated; (2) the model action is not applied; (3) the live pre-state
remains unchanged (`assert_rollback` true); (4) the fault event is
compared as fault-controller metadata; (5) the retry is exact â€” re-issue
once with identical inputs, observing `occurrence+1`. Natural
NotFound/PermissionDenied/Revoked require a distinct before/during-
admission condition, never this point.

## FP-VFS-004 applicability â€” one exact rule (V3C.R3)

FP-VFS-004 is a distinct future hook between the final commit write and
the wire-response construction of the WIRE opcode handlers
(`handle_offer_handle`/`handle_claim_handle`/`handle_cancel_handle`,
server.rs:4915-5005; response construction at ipc.rs:275+). Synchronous
administrative calls have NO observable commit-to-response window because
commit coincides with the synchronous return â€” for them FP-VFS-004
COLLAPSES into FP-VFS-005. One source-backed rule applied consistently to
ALL synchronous administrative operations (never chosen per operation):
FP-VFS-004 `operations_applicable` = OfferCopy; OfferMove; ClaimDelivery;
CancelDelivery only.

## Exact fault-binding matrix (OPERATION-FAULT-BINDING.tsv)

Inclusion = APPLICABLE or REQUIRES-INSTRUMENTATION; exclusion =
NOT-APPLICABLE or COLLAPSES-INTO-OTHER-POINT. The four normative surfaces
(this TSV's `operations_applicable`, OPERATION-FAULT-BINDING.tsv,
OPERATION-MAPPING.tsv `fault_points`, REAL-VFS-ADAPTER-CONTRACT.tsv
RAC-OP-* `fault_boundary`) agree exactly (verifier C17):

| operation | 001 | 002 | 003 | 004 | 005 |
|---|---|---|---|---|---|
| SetupProcess | A | â€“ | â€“ | Câ†’005 | A |
| CleanupProcess | A | â€“ | R-I | Câ†’005 | A |
| SetupSecurityContext | A | â€“ | R-I | Câ†’005 | A |
| RemoveSecurityContext | A | R-I | â€“ | Câ†’005 | A |
| InsertHandle (frozen surface) | A | R-I | R-I | Câ†’005 | A |
| OfferCopy | A | R-I | R-I | R-I | A |
| OfferMove | A | R-I | R-I | R-I | A |
| ClaimDelivery | A | R-I | R-I | R-I | A |
| CancelDelivery | A | R-I | R-I | R-I | A |
| BindProcessContext | A | â€“ | â€“ | Câ†’005 | A |
| SetProcessCreds | A | â€“ | â€“ | Câ†’005 | A |
| RevokeContextEpoch | A | â€“ | â€“ | Câ†’005 | A |

(A = APPLICABLE; R-I = REQUIRES-INSTRUMENTATION; â€“ = NOT-APPLICABLE;
Câ†’005 = COLLAPSES-INTO-OTHER-POINT into FP-VFS-005.)

## Instrumentation gaps (RAC-FLT-02)

The live typed handlers (`server.rs:3847-5068`) and allocation routines
(`security.rs:506-639`) expose NO hook between admission and mutation,
between first mutation and commit, or between commit and response:

- **FP-VFS-002** future surface: a per-handler checkpoint invoked after
  all admission checks return success and immediately before the first
  state write (server.rs handlers; administrative checks in
  security.rs:506-694).
- **FP-VFS-003** future surface: checkpoints between the paired writes
  named in ROLLBACK-COMMIT-POINTS.tsv / OPERATION-TRANSACTION-SURFACE.tsv
  â€” delivery-record insert vs delivery next-id advance
  (`HandleDeliveryTable::commit_prepared_allocation`,
  **server.rs:1870-1880**); context counter vs slot
  (`create_context`, **security.rs:506-526**); offer prepare/duplicate/
  commit stages (server.rs:2660-2823, 2848-2959); claim commits
  (server.rs:3368-3490, 3492-3610); cancel commit sequences
  (server.rs:3062-3157, 3198-3264). `security.rs:512-520` is NOT used as
  the delivery-record allocation reference.
- **FP-VFS-004** future surface: response-assembly checkpoints inside the
  wire handlers after the commit writes (ipc.rs:275+).

These points MUST NOT be claimed implementable or testable until the
named surfaces exist. Rollback authority exists only where the live API
or a named future instrumented surface provides it â€” never inferred from
a synchronous call; the adapter MUST NOT reach into the internals.
