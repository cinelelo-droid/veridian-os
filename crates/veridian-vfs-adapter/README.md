# veridian-vfs-adapter — Validation V3 Implementation Phase 1

RealVfsAdapter foundation: the structural skeleton satisfying the traits
and DTOs mandated by the frozen D2, D3 and D4 contracts.

- **D2**: `docs/integrations/validation-sandbox/V3C/REAL-VFS-ADAPTER-CONTRACT.tsv`
  (rules `RAC-*`) — operation/outcome vocabulary, exhaustive 40-variant
  live-error classification (RAC-OUT-01), C1/C2/C3 commit-point classes
  (RAC-RB-01), canonical fault-point catalogue FP-VFS-001..005 (RAC-FLT-01).
- **D3**: `docs/integrations/validation-sandbox/V3D/contracts/D3-SNAPSHOT-INTERFACE-SPEC.tsv`
  (`D3-IF-001..010`) — `VfsSnapshotProvider` trait and canonical
  `NormalizedVfsSnapshot` DTO with ascending section orders and a
  deterministic digest.
- **D4**: `docs/integrations/validation-sandbox/V3E/contracts/D4-*.tsv`
  (`D4-IF-001..010`, `D4-AGR-001..013`, `D4-SHM-001..022`,
  `D4-IDM-001..016`) — id-mapping registry traits, deterministic
  allocation logic, complete stale-handle translation catalogue.

## Environment policy

`#![no_std]` + `extern crate alloc` + `#![forbid(unsafe_code)]`, matching
`veridian-validation-core` and `veridian-vfs-proto`. No external
dependencies; no wall-clock, scheduling, pointer, unseeded-random or
hash-iteration-order dependence (RAC-DET-01): all maps are
`BTreeMap`/`BTreeSet`.

## Phase 1 scope

Implemented and unit-tested: D4 id-mapping registry (register/resolve,
rebind, injectivity, retirement, epoch tracking, fixture/live handle
partition, lowest-free fd allocation, strict-monotonic request ids, object
identity), the 22-row stale translation catalogue, canonical snapshot
encoding + digest, exhaustive outcome classification, commit-point and
fault-point tables, fixture identity constants, Generic Foundation
`SystemUnderTest` bridge types.

Scaffolded for Phase 2 (complete signatures, `todo!()` bodies):
`RealVfsAdapter::dispatch` (operational wiring through
`InProcessVfsTransport` per RAC-OP-01..12) and `VfsScenarioHarness::apply`.

## Invariants

VAL-INV-002 (based strictly on `837a0ae7`), VAL-INV-008/009 (Generic
Foundation and canonical VFS used read-only), VAL-INV-036 (no raw numeric
cast or positional index substitutes for the authoritative id-mapping
contract), VAL-INV-040 (5-tuple evidence under `logs/`).
