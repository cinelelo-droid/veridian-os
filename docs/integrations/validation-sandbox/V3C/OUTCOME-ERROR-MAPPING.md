# Outcome and Error Mapping (normative companion to OUTCOME-ERROR-MAPPING.tsv)

Governing rules: RAC-OUT-01..RAC-OUT-05. Machine-readable twin:
`OUTCOME-ERROR-MAPPING.tsv` (45 rows: all 40 live `VfsError` variants at
`error.rs:68-146` + 5 live success forms).

## Classification vocabulary (exactly five)

1. **MODEL-OUTCOME** — maps to exactly one model `VfsOutcome` variant in
   the stated operation scope.
2. **CONTRACT-VIOLATION** — cannot be produced by a conforming model
   sequence; occurrence fails the differential run as an adapter/
   sequencing defect.
3. **IGNORED-NONDETERMINISTIC-TRANSPORT** — transport-level class excluded
   from semantic comparison; asserted never to occur under the contracted
   in-process transport (a future real-transport phase must reclassify).
4. **UNREACHABLE** — impossible under stated preconditions (e.g. forbidden
   file opcodes); asserted never to appear.
5. **FATAL-INFRASTRUCTURE** — SUT-internal or scenario-bound failure that
   aborts the run without being compared as a semantic result.

No catch-all "other" classification exists (RAC-OUT-01).

## MODEL-OUTCOME rows (scope-qualified)

- `NotFound` (−1) → NotFound in the eight model arms that return it
  (InsertHandle, OfferCopy/Move, ClaimDelivery, CancelDelivery,
  BindProcessContext, SetProcessCreds, RevokeContextEpoch).
- `PermissionDenied` (−2) → PermissionDenied (rights/ownership scopes).
- `AlreadyExists` (−3) → AlreadyExists at InsertHandle and OfferMove;
  CONTRACT-VIOLATION elsewhere.
- `BadHandle` (−17) → BadHandle at offer scopes; CONTRACT-VIOLATION at
  claim scope.
- `TooManyOpenFilesGlobal` (−38) → TooManyOpenFilesGlobal (both sides
  share the VFS_MAX_HANDLE_DELIVERIES = 128 boundary).
- `InternalError` (−99) → InternalError at offer scopes (model arms
  include it); FATAL-INFRASTRUCTURE elsewhere.
- `Busy` (−42) → Busy at RemoveSecurityContext; CONTRACT-VIOLATION at
  delivery two-phase collisions (RAC-OUT-05).
- `ProcessNotBound` (−39) → Success at CleanupProcess (idempotent
  cleanup); NotFound in process-requiring operation scopes.
- `Revoked` (−43) → Revoked at ClaimDelivery after RevokeContextEpoch
  (RAC-OUT-04: distinguished from PermissionDenied).
- Success forms: header-only ok → Success; `OfferHandleResponse` →
  DeliveryCreated; `ClaimHandleResponse` → HandleClaimed; administrative
  Ok payloads → Success; file-operation responses → UNREACHABLE.

## Unused model outcome

`Unsupported` is a model outcome unused by the reference semantics; the
live `Unsupported` error is CONTRACT-VIOLATION, and the harness asserts
the model outcome `Unsupported` is never produced by comparison
(RAC-OUT-02, tests UUS-1/UUS-2).

## Transport vs semantic distinction (RAC-OUT-03)

`BrokenPipe`/`Interrupted`/`WouldBlock` are transport classes, excluded
from semantic comparison and asserted absent under the synchronous
in-process transport. All other errors are semantic VFS errors with the
classifications above.

## Stale-generation vs permission distinction (RAC-OUT-04)

`Revoked` signals stale epoch/generation and maps to model `Revoked`;
`PermissionDenied` signals rights/ownership failure and maps to model
`PermissionDenied`. The two are never conflated; the full stale-error
catalogue for other scopes is the named D4 requirement D4-IF-003.

## Replay/idempotency errors (RAC-OUT-05)

`AlreadyExists` and `Busy` carry explicit per-scope replay semantics
(legitimate model outcome where the model arm admits it; CONTRACT-
VIOLATION where a serialized model schedule cannot produce the collision).

Verifier check C3 asserts all 40 variants exactly once; C4 asserts all 12
model outcomes covered.
