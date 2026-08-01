# veridian-vfs-adapter — Validation V3 Implementation (Phase 1 + Phase 2)

RealVfsAdapter: the structural skeleton (Phase 1) plus the operational
wiring (Phase 2) mandated by the frozen D2, D3 and D4 contracts.

- **D2**: `docs/integrations/validation-sandbox/V3C/REAL-VFS-ADAPTER-CONTRACT.tsv`
  (rules `RAC-*`) — operation/outcome vocabulary, exhaustive 40-variant
  live-error classification (RAC-OUT-01), C1/C2/C3 commit-point classes
  (RAC-RB-01), canonical fault-point catalogue FP-VFS-001..005 (RAC-FLT-01),
  in-process transport scope (RAC-SCOPE-03).
- **D3**: `docs/integrations/validation-sandbox/V3D/contracts/D3-SNAPSHOT-INTERFACE-SPEC.tsv`
  (`D3-IF-001..010`) and `SNAPSHOT-OBSERVATION-POINTS.tsv`
  (`SOP-001..010`) — `VfsSnapshotProvider` trait, canonical
  `NormalizedVfsSnapshot` DTO with ascending section orders and a
  deterministic digest, and the snapshot observation points.
- **D4**: `docs/integrations/validation-sandbox/V3E/contracts/D4-*.tsv`
  (`D4-IF-001..010`, `D4-AGR-001..013`, `D4-SHM-001..022`,
  `D4-IDM-001..016`) — id-mapping registry traits, deterministic
  allocation logic, complete stale-handle translation catalogue.

## Environment policy

`#![no_std]` + `extern crate alloc` + `#![forbid(unsafe_code)]`, matching
`veridian-validation-core` and `veridian-vfs-proto`. No wall-clock,
scheduling, pointer, unseeded-random or hash-iteration-order dependence
(RAC-DET-01): all maps are `BTreeMap`/`BTreeSet`.

## Phase 1 scope (baseline `837a0ae7`, branch history)

D4 id-mapping registry (register/resolve, rebind, injectivity, retirement,
epoch tracking, fixture/live handle partition with tombstones, lowest-free
fd allocation, strict-monotonic request ids, object identity), the 22-row
stale translation catalogue, canonical snapshot encoding + digest,
exhaustive outcome classification, commit-point and fault-point tables,
fixture identity constants, Generic Foundation `SystemUnderTest` bridge
types.

## Phase 2 scope (baseline `d3d61613`)

Operational wiring, implemented and integration-tested:

- `RealVfsAdapter::dispatch` / `dispatch_with_faults`: the twelve model
  operations (RAC-OP-01..12) translated through the D4 registry into live
  ids and driven through the `InProcessVfsTransport` — administrative
  operations via the canonical server entry points (LE-01..04/10..12) and
  the delivery operations via the wire handlers
  (`handle_offer_handle` / `handle_claim_handle` / `handle_cancel_handle`,
  LE-06..09) with adapter-constructed headers carrying the deterministic
  D4-IF-007 request id and the mapped actor pid (RAC-ACT-01).
- Response handling per `OUTCOME-ERROR-MAPPING.tsv`: model-outcome rows
  mapped to `VfsModelOutcome` (scope-aware: InternalError is a model arm
  only in offer scopes, IER-2), SHM stale translations for retired/unknown
  references (D4-STALE-HANDLE-MAP), reply-identity verification (SHM-012),
  and failing-the-run semantics for CONTRACT-VIOLATION / UNREACHABLE /
  FATAL-INFRASTRUCTURE rows.
- InsertHandle fixture installation through public production primitives
  (driver create/open + OFT allocation) with consistent flags across the
  driver handle state and the OFT entry; the canonical
  `ValidationVfsFixtureHarness` surface remains BLOCKED-ON-LIVE-SURFACE
  (LE-05-R3) and is not simulated.
- `src/bridge.rs`: the hook bridge implementing the vfs-core
  `ValidationHooks` boundary, routing every checkpoint through the
  canonical `veridian-fault-injection` `FaultController`
  (`FaultConfig::FailAtOccurrence` occurrence semantics; canonical
  `FaultPointId` names `BEFORE_REQUEST`, `AFTER_ADMISSION_BEFORE_MUTATION`,
  `AFTER_FIRST_MUTATION_BEFORE_COMMIT`, `AFTER_COMMIT_BEFORE_RESPONSE`,
  `AFTER_RESPONSE_BEFORE_SNAPSHOT`).
- `FaultInjectableSystem` for `VfsScenarioHarness`
  (VAL-INV-037): the canonical `FaultCampaign` runs directly against the
  wired harness — every occurrence of every observed point is
  systematically failed and checked (pre-commit points: exact
  post-rollback snapshot equality; post-commit points: committed-baseline
  equality).

### Canonical VFS instrumentation (`veridian-vfs-proto`, `validation` feature)

Strictly insertional, cfg-gated hook surface — off by default, dependency
free, zero production footprint (production builds contain no hook fields,
checkpoints or observations; the crate's own 1160+ test suite passes
identically without the feature):

- FP-VFS-002 after-admission checkpoints: `remove_security_context`,
  `offer_delegated/moved_handle_with_request`, `claim_copied/moved_handle`,
  `cancel_handle_delivery`, `cancel_moved_handle`.
- FP-VFS-003 after-first-mutation checkpoints with rollback obligations:
  `HandleDeliveryTable::commit_prepared_allocation` (between the record
  insertion and the next-id advance) with caller-level unwind,
  `SecurityContextTable::create_context` (between the counter advance and
  the slot insertion) with counter restore, and inter-commit checkpoints
  with full state restoration across the claim/cancel commit sequences and
  the `cleanup_process` phase-0B cancellation window (SOP-008).
- FP-VFS-004 after-commit checkpoints in the three wire handlers
  (response-drop transport-loss class, reconciled via the post-commit
  snapshot observation).
- SOP-006/007 pre-/post-delete observations in
  `acknowledge_source_move`, `acknowledge_target_claim` and
  `cleanup_terminal_receipts`; SOP-009 cleanup-barrier observation with
  the report-domain view.
- FP-VFS-001/005/010 are adapter-layer points (no live instrumentation,
  per VFS-FAULT-POINTS `implementable` column).

## Evidence

`logs/` holds VAL-INV-040 5-tuples (`.command.txt`, `.cwd.txt`,
`.environment.txt`, `.raw.log`, `.exit`) for the Phase 1 (`v3impl1-*`) and
Phase 2 (`v3impl2-*`) executions: preflight, `cargo check` (adapter;
vfs-core production; vfs-core with the `validation` feature), `cargo test`
(adapter; vfs-core production lib suite; vfs-core validation-feature lib
suite) and `cargo fmt --check`.

Documented harness notes (pre-existing environment artifacts, verified at
the baseline commit): two `inprocess_transport` tests stack-overflow under
the build-std/panic-abort test harness, the vfs-core doctest target hits
the E0152 sysroot conflict of this harness (evidence commands scope to
`--lib`), and `test_phase4ia2_footprints` asserts production struct sizes
whose by-design delta under the `validation` feature is the +32-byte
`HandleDeliveryTable` hook slot.

## Invariants

VAL-INV-002 (Phase 2 based strictly on `d3d61613`), VAL-INV-008 (Generic
Foundation untouched), VAL-INV-009 (canonical VFS Stage 7G.R1 behavior
authoritative — functional paths unmodified; the validation feature is
insertional instrumentation only, VAL-INV-010), VAL-INV-036 (every
cross-side identity transition is an explicit registry lookup between
distinct newtypes), VAL-INV-037 (verifier suites reachable:
`FaultCampaign`/`RollbackCheck` run against the harness), VAL-INV-040
(5-tuple evidence under `logs/`).
