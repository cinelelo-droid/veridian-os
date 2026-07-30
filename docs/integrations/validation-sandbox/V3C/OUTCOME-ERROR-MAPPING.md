# Outcome and Error Mapping (normative companion to OUTCOME-ERROR-MAPPING.tsv)

Governing rules: RAC-OUT-01..RAC-OUT-05. Machine-readable twin:
`OUTCOME-ERROR-MAPPING.tsv` (45 rows: all 40 live `VfsError` variants at
`error.rs:68-146` + 5 live success forms).

## Classification vocabulary (exactly five)

1. **MODEL-OUTCOME** â€” maps to exactly one model `VfsOutcome` variant in
   the stated operation scope.
2. **CONTRACT-VIOLATION** â€” cannot be produced by a conforming model
   sequence; occurrence fails the differential run as an adapter/
   sequencing defect.
3. **IGNORED-NONDETERMINISTIC-TRANSPORT** â€” transport-level class excluded
   from semantic comparison; asserted never to occur under the contracted
   in-process transport (a future real-transport phase must reclassify).
4. **UNREACHABLE** â€” impossible under stated preconditions (e.g. forbidden
   file opcodes); asserted never to appear.
5. **FATAL-INFRASTRUCTURE** â€” SUT-internal or scenario-bound failure that
   aborts the run without being compared as a semantic result.

No catch-all "other" classification exists (RAC-OUT-01).

## MODEL-OUTCOME rows (scope-qualified)

- `NotFound` (âˆ’1) â†’ NotFound in the eight model arms that return it
  (InsertHandle, OfferCopy/Move, ClaimDelivery, CancelDelivery,
  BindProcessContext, SetProcessCreds, RevokeContextEpoch).
- `PermissionDenied` (âˆ’2) â†’ PermissionDenied (rights/ownership scopes).
- `AlreadyExists` (âˆ’3) â†’ AlreadyExists at InsertHandle and OfferMove;
  CONTRACT-VIOLATION elsewhere.
- `BadHandle` (âˆ’17) â†’ BadHandle at offer scopes; CONTRACT-VIOLATION at
  claim scope.
- `TooManyOpenFilesGlobal` (âˆ’38) â†’ TooManyOpenFilesGlobal (both sides
  share the VFS_MAX_HANDLE_DELIVERIES = 128 boundary).
- `InternalError` (âˆ’99) â†’ InternalError at offer scopes (model arms
  include it); FATAL-INFRASTRUCTURE elsewhere.
- `Busy` (âˆ’42) â†’ Busy at RemoveSecurityContext; CONTRACT-VIOLATION at
  delivery two-phase collisions (RAC-OUT-05).
- `ProcessNotBound` (âˆ’39) â†’ Success at CleanupProcess (idempotent
  cleanup); NotFound in process-requiring operation scopes.
- `Revoked` (âˆ’43) â†’ Revoked at ClaimDelivery after RevokeContextEpoch
  (RAC-OUT-04: distinguished from PermissionDenied).
- Success forms: header-only ok â†’ Success; `OfferHandleResponse` â†’
  DeliveryCreated; `ClaimHandleResponse` â†’ HandleClaimed; administrative
  Ok payloads â†’ Success; file-operation responses â†’ UNREACHABLE.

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

## Replay/idempotency errors (RAC-OUT-05, corrected in V3C.R3)

`AlreadyExists` and `Busy` carry explicit per-scope replay semantics
(legitimate model outcome where the model arm admits it; CONTRACT-
VIOLATION where a serialized model schedule cannot produce the
collision). Transport replay vs semantic re-execution is distinguished
exactly (RAC-REPLAY-01): offer with same (source_pid, request_id,
identical payload) returns the existing delivery_id with no second
mutation (find_offer, server.rs:2675-2683 Copy / 2858-2866 Move); same
request_id with a different payload is InternalError / CONTRACT-VIOLATION;
a new request_id is a new operation. A terminal Claimed record replayed
by the correct target returns the existing ClaimedHandleInfo via
replay_claimed_handle (server.rs:3295-3366) â€” IDEMPOTENT, NOT a contract
violation; wrong target â†’ NotFound; inconsistent terminal cross-links â†’
InternalError / FATAL-INFRASTRUCTURE. A second CancelDelivery surfaces
NotFound-class as a natural live outcome, not a violation.

## CleanupProcess mapping (RAC-CLN-01)

The live body (server.rs:3671-3778) returns Ok(CleanupReport) and
produces NO ProcessNotBound and NO InternalError returns. Frozen policy:
complete-success precondition â€” failed_delivery_cancellations MUST be 0
under conforming model state (nonero â†’ FATAL-INFRASTRUCTURE via the
early-return barrier); cleanup of an unknown pid is a no-op Success with
a zero-count report and unbound flags false. CleanupReport fields are
NOT wholly ignored: failed_delivery_cancellations COMPARE==0,
namespace_unbound/security_unbound COMPARE vs the model expectation,
successful removal counts NORMALIZE vs the pre/post snapshot delta.

Verifier check C3 asserts all 40 variants exactly once; C4 asserts all 12
model outcomes covered.
