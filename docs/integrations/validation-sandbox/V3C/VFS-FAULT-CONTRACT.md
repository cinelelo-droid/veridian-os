# VFS Fault-Point Catalogue (normative companion to VFS-FAULT-POINTS.tsv)

Governing rules: RAC-FLT-01, RAC-FLT-02, RAC-FLT-03. Machine-readable
twin: `VFS-FAULT-POINTS.tsv` (five rows × twelve cells, verifier-checked
against CONTRACT-SCHEMAS.json). The V3B audit found NO VFS-specific fault
points; this catalogue defines them authoritatively at adapter level
WITHOUT implementing them.

## The five canonical points (exhaustive — RAC-FLT-01)

| ID | point | implementable today? | terminal class |
|---|---|---|---|
| FP-VFS-001 | BEFORE_REQUEST | YES — adapter layer | non-terminal |
| FP-VFS-002 | AFTER_ADMISSION_BEFORE_MUTATION | REQUIRES-INSTRUMENTATION | non-terminal |
| FP-VFS-003 | AFTER_FIRST_MUTATION_BEFORE_COMMIT | REQUIRES-INSTRUMENTATION | non-terminal |
| FP-VFS-004 | AFTER_COMMIT_BEFORE_RESPONSE | REQUIRES-INSTRUMENTATION (collapses into FP-VFS-005 for single-mutation administrative ops) | terminal |
| FP-VFS-005 | AFTER_RESPONSE_BEFORE_SNAPSHOT | YES — adapter layer | terminal-observation |

Every model operation names zero or more of exactly these five points
(verifier checks C5/C14; no sixth point exists and none may be added
without updating all rules, operation rows, verifier counts, negative
controls and the exhaustive-catalogue claim).

## FP-VFS-002 semantics — Resolution A (INJECTED-FAULT-NO-MUTATION)

The V3C draft contradicted itself: the point was defined as
after-admission but expected the natural admission-failure outcomes
(NotFound/PermissionDenied/Revoked), pretending a completed admission
check had failed. That is forbidden (invariant RAC-FLT-03, verifier C16).

V3C.R1 adopts Resolution A, grounded in the canonical fault controller
(foundation crate `veridian-fault-injection`, byte-identical to
`e2cf8307`; facts pinned in SOURCE-SURFACE.json):

- `FaultDecision {Continue, Fail}` (lib.rs:48) — the canonical
  fault-controller result;
- `FaultPhase {PreCommitRollbackRequired, PostCommitStateCommitted}`
  (lib.rs:13) — FP-VFS-002 carries `PreCommitRollbackRequired`;
- `InjectedFault {point, occurrence, phase}` recorded in
  `FaultController.injected_faults` (lib.rs:25-31) — fault-controller
  metadata;
- `RollbackCheck::assert_rollback(state_before, state_after)` (lib.rs:107)
  — the canonical rollback assertion, vacuously true at a pre-mutation
  point;
- `FaultConfig::FailAtOccurrence` (lib.rs:54-63) — the deterministic
  schedule semantics driving the exact retry.

**INJECTED-FAULT-NO-MUTATION** means, exactly:

1. no `VfsOutcome` is fabricated (the action produces no semantic result);
2. the model action is not applied;
3. the live pre-state remains unchanged (`assert_rollback` true);
4. the fault event is compared as fault-controller metadata
   (`InjectedFault` + `observed_points`);
5. retry is exact: the action is re-issued once with identical inputs and
   observes `occurrence+1` at the same point, proceeding.

A natural NotFound/PermissionDenied/Revoked requires a distinct
before/during-admission condition, never this point.

## Instrumentation gaps (RAC-FLT-02)

The live typed handlers (`server.rs:3847-5068`) and allocation routines
(`security.rs:506-623`) expose NO hook between admission and mutation,
between first mutation and commit, or between commit and response:

- **FP-VFS-002** future surface: a per-handler checkpoint in
  `crates/veridian-vfs-core/src/server.rs` handlers invoked after all
  admission checks return success and immediately before the first state
  write. Until it exists the point is not testable.
- **FP-VFS-003** future surface: checkpoints between the paired writes
  named per operation in `ROLLBACK-COMMIT-POINTS.tsv` (delivery-record
  insert vs id advance at security.rs:512-520; record insert vs
  source-handle mark; state transition vs handle installation at
  server.rs:4958; state transition vs Move restore at server.rs:1799-1813).
  Rollback is MANDATORY (`FaultPhase::PreCommitRollbackRequired`) and
  verified by `RollbackCheck::assert_rollback`; an incomplete rollback is
  an infrastructure-terminal Violation. The adapter MUST NOT reach into
  the internals itself.
- **FP-VFS-004** future surface: response-assembly checkpoints after the
  commit; handling = committed-mutation-with-lost-response per
  ROLLBACK-CONTRACT.md category C3.

These points MUST NOT be claimed implementable or testable until the
named surfaces exist.

## Rollback authority principle

Rollback authority exists ONLY where the live public API or a named
future instrumented surface provides it. Synchronous execution alone
grants NO authority over live internals — in particular the adapter has
no slot/counter rollback for `create_context` (see SetupSecurityContext
in OPERATION-MAPPING.md and ROLLBACK-COMMIT-POINTS.tsv).
