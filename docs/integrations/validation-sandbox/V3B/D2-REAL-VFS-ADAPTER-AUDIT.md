# D2 — Exact RealVfsAdapter Contract Re-Audit

**Condition:** Does an exact RealVfsAdapter contract now exist —
authoritative enough to implement without inventing operation mapping,
outcome/error mapping, fault-injection placement, rollback semantics,
snapshot access, generation/epoch access, determinism rules and
ignored-field policy?

**Verdict: FAIL (BLOCKED).** Machine-readable: `D2-ADAPTER-SURFACE.tsv`
(surfaces extracted by `tools/surface-scan.py` + classified by
`tools/surface-tables.py`; captures `logs/v3b-surface-scan.*`,
`logs/v3b-surface-tables.*`).

## What exists

1. **Canonical validation source only** (`e2cf8307`,
   `crates/veridian-adapters/src/lib.rs`, 424 lines):
   - generic `SystemAdapter` trait (line 11) with `map_operation` (19),
     `map_outcome` (20), `map_snapshot` (21), `ignored_fields` (22,
     default returns an empty `Vec`);
   - `pub trait RealVfsAdapterContract: SystemAdapter {}` — **an EMPTY
     MARKER TRAIT** (line 33), plus four sibling markers
     (KernelCapability/KernelIpc/Allocator/ProcessCleanup, lines 39–57);
   - a generic `DiffTester<Model, Real, Adapter>` (61) and
     `DiffMismatch` (68);
   - three `impl SystemAdapter for …` blocks — ALL test-only mocks
     (`MockAdapter` ~204, `BadOutcomeAdapter` ~269, plus one more),
     mapping `MockOp(u64)` ↔ `u64`/`u32` by CAST. No impl binds any real
     VFS type.
2. **Integrated target @ 7d459be: ZERO adapter symbols.**
   `crates/veridian-adapters` is NOT a workspace member; no
   `RealVfsAdapterContract`, `SystemAdapter`, `map_*`, `ignored_fields`,
   `VfsAdapter`, `VfsOperation`, `VfsOutcome` or `VfsState` symbol exists
   anywhere under `crates/`, `kernel/`, `libveridian/` or `tests/`.

## Why each required element is missing (exact gaps)

| required element | state | evidence |
|---|---|---|
| operation mapping | MISSING — model has 12 operations (`operations.rs:4`; SetupProcess…RevokeContextEpoch) vs 18 live opcodes (`ipc.rs:110–129`); the 12 file-object opcodes (Open…Rmdir) plus ObserveHandleMove/AcknowledgeHandleMove/AcknowledgeHandleClaim have NO model operation; the 12 existing correspondences are informal (D2-ADAPTER-SURFACE.tsv), not contracted | D2-ADAPTER-SURFACE.tsv rows |
| outcome/error mapping | MISSING — model `VfsOutcome` (12 variants, `operations.rs:51`) vs live `VfsError` (40 variants, `error.rs`); no authoritative code↔outcome table; `is_success` grouping exists model-side only | surfaces.json live.errors (40) |
| fault-injection placement | MISSING — `FaultController`/`FaultPointId` (`veridian-fault-injection/src/lib.rs:19,65`) are generic; zero VFS-specific fault points defined in either tree | surfaces.json fault.vfs_fault_points_defined = [] |
| rollback semantics | MISSING — `RollbackCheck<S>` trait is generic (fault-injection lib.rs:107); no per-operation rollback boundary bound to live VFS mutations | D2 rows: UNDEFINED |
| snapshot access | MISSING — `map_snapshot`'s `RealSnapshot` associated type is unbound; no live→model snapshot extraction exists (see D3) | adapters lib.rs:21 |
| generation/epoch access | MISSING — live `SecurityEpoch`/`bump_epoch` (security.rs:86/623) and model `context_epochs` coexist without correspondence rules | D4-ID-DOMAINS.tsv |
| determinism rules | MISSING — `request_id` is client-pinnable (`set_next_request_id`, client.rs:925) but no determinism contract binds transport IDs to the model run | D4 request_id row |
| ignored-field policy | MISSING — `ignored_fields()` default is an empty `Vec` (adapters lib.rs:22); no authoritative ignore list against live state | adapters lib.rs:22 |

## Decision-rule application

Per V3B rules: "A marker trait, old audit proposal or compatibility table
without an authoritative contract is insufficient." `RealVfsAdapterContract`
is literally `trait … {}` — a marker. Even in the canonical source it is
not an authoritative contract, and it is not integrated into VeridianOS.
The informal model↔live correspondences recorded in
`D2-ADAPTER-SURFACE.tsv` are audit findings, NOT a contract.

**D2 = FAIL.**

## PROPOSED — NOT AUTHORITATIVE

A future contract-definition phase would need to author, at minimum: a
concrete `RealVfsAdapter` binding `ModelOp = VfsOperation`,
`RealOp = (VfsOpcode, request struct)` against `VfsClient`/`VfsServer` at
this checkpoint; a 12-outcome × 40-error mapping table; model operations
(or explicit out-of-scope exclusion) for the 15 live-only opcodes; VFS
fault-point catalog with pre/post-commit placement per operation; rollback
boundaries per live mutation; a normalized-snapshot extraction (D3);
epoch/request-id determinism rules (D4); and the authoritative
ignored-fields list. V3B defines none of this.
