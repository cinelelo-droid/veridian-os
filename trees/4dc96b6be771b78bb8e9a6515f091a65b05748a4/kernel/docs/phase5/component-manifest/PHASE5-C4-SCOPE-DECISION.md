# Phase 5 / C4 - Scope Decision: Option B

**Decided by:** architect. **Date:** 2026-09-01.
**Status:** Phase 5 / C4 closes under Option B, gated on the four conditions below.

## Decision

`kernel/src/component/validator.rs` is **Phase-6 preparation**, not Phase-5
enforcement. Phase 5 closes with the subsystem inert and the debt declared.

## Why not Option A (wire the invariants in Phase 5)

The eight policy invariants of DESIGN.md §5.2 are **not unwired - they are
unconstructible**. `validate_root_task_uniqueness(&[bool], &[u32])`,
`validate_acyclic(&[&[usize]])`, `validate_memory_quota(&[u64], u64)`,
`validate_name_uniqueness(&[&[u8]])` and
`validate_ipc_allowlist_consistency()` all presuppose a multi-component set
with dependency edges. The parser yields only
`ParsedSourceManifest::{V1,V2,V3}`, each a single manifest, and the data model
of DESIGN.md §3 (`Identity`, `CapGrantSet`, `RuntimeSpec`,
`IsolationPolicy`, `BootSpec`) does not exist in the tree.

Wiring today would mean building five new types plus multi-manifest
aggregation - new scope, exercisable only against hand-built slices until
Phase 6 supplies initramfs, real spawn and multi-component manifests. Option A
buys a true `ENFORCED` at the cost of reopening a closed phase to produce
unexercisable code, and forces a rushed resolution of F-16.

## Mandatory closure conditions

1. **INVARIANT-MAP Status column repaired.** `APPLIED` for invariant 8;
   `IMPLEMENTED - NOT WIRED` for 2 and 5; `NOT YET CONSTRUCTIBLE` for
   1, 3, 4, 6, 7. Step 4c clarified as manifest-local semantic validation
   only. `ENFORCED` is reserved for invariants applied on the `consume()` 
   path.
2. **F-17a corrected in isolation** (`consumer.rs:167,171` previously collapsed every
   semantic rejection into `InternalInvariant`, documented in
   `validator.rs:74` as "should never happen") with the host battery re-run.
   **DONE 2026-09-01 (shard REP08):** two new unit variants
   (`ServiceDependencyRejected`, `CapabilityRequestRejected`); V3 mapped by
   wildcard-free exhaustive `match`. Battery: 232 + 453 = 685, 0 failures.
3. **This debt table**, dated, per invariant, with the Phase-6 trigger.
4. **F-16 recorded** as a Phase-6 prerequisite with the architect's analysis.

## Debt table (as of 2026-09-01)

| # | Invariant | Function | State | Phase-6 trigger |
|---|-----------|----------|-------|-----------------|
| 1 | Name uniqueness | `validate_name_uniqueness` | not constructible | multi-component manifest support |
| 2 | Hash coverage | `verify_hash_match` | implemented, not wired | initramfs + ELF slice hashing |
| 3 | Acyclic dependencies | `validate_acyclic` | not constructible | multi-component manifest support |
| 4 | Single root task | `validate_root_task_uniqueness` | not constructible | multi-component manifest support |
| 5 | Grant closure | `validate_rights_subset` | implemented, not wired | spawn-time closure + F-16 resolution |
| 6 | Quota feasibility | `validate_memory_quota` | not constructible | multi-component manifest support |
| 7 | IPC allowlist consistency | `validate_ipc_allowlist_consistency` | not constructible | multi-component manifest support |
| 8 | Boundedness | `validate_component_count` + `validate_bounded_count` | applied | none |

Verified state at closure: port is clean (42 files, `use`-path renames only);
685 host tests pass (232 lib + 453 integration, 0 failures) against the
production tree, which the test crate compiles via
`#[path = "../../../src/component/mod.rs"]`; `cargo check` for
`x86_64-unknown-none` is green on both feature branches. There is no execution
defect. The subsystem is inert, not wrong.

## F-16 - Phase-6 prerequisite: mint masking vs. subset rejection

Two independent implementations of one declared rule, with different
semantics, both unit-tested, one of them dead:

- `Capability::mint` (`kernel/src/cap/capability.rs:223-224`) refuses without
  `GRANT` and then **masks**: `rights: self.rights.mask(new_rights)`.
- `validate_rights_subset` (`kernel/src/component/validator.rs:245`)
  **rejects** with `RightsNotSubset`.
- DESIGN.md §5.3:280 prescribes rejection.

**Architect's guidance.** Masking is the existing primitive and is
least-privilege-safe: it never grants more than the parent holds, so the
invariant "rights subset of parent" is satisfied by the mask itself. The
rejection in `validate_rights_subset` is a stricter manifest policy than
safety requires. Final semantics - keep the mask as the primitive and treat
rejection as an optional manifest lint, or adopt fail-closed rejection - is a
Phase-6 decision taken with full context, recorded now so it is not settled
hastily under closure pressure.

**Audit note.** Masking is safe but not silent-free: a manifest declaring
rights the parent does not hold is quietly reduced rather than reported, so
declared intent is not honoured and no error surfaces. That is a different
failure mode from unsafe, and it is the distinction Phase 6 must weigh.

## Locked invariants

No phase closes with `ENFORCED` asserted for an unapplied invariant. Debt must
be visible, dated and trigger-defined before closure. Port integrity is
preserved - no re-port. The subsystem stays inert until Phase-6 wiring.

## Provenance

Findings F-01 to F-20, defects D-1 to D-3 and rules R-P1 to R-P14 are recorded
in the audit ledger `phase5-audit-out/ledgers/ADJ01-adjudicacao.jsonl`, with
raw evidence in `P02-raw.txt`, `T5-raw.txt`, `REP02-raw.txt`, `REP03-raw.txt`,
`REP04-raw.txt`. Files named `*-reconstruido.txt` are manual transcriptions,
not tool captures, and are not citable.


## Addendum 2026-09-01 - closure conditions satisfied

All four closure conditions are materially satisfied:
1. INVARIANT-MAP Status column repaired (REP04).
2. F-17a corrected (REP08): `InternalInvariant` no longer produced by `consumer.rs`.
3. Debt table dated, per invariant, with Phase-6 trigger (this document).
4. F-16 recorded as Phase-6 prerequisite (this document).

D-6 (truncated sentence in LEDGER.md) and D-7 (factually false F-19b paragraph)
repaired by shard REP10. Phase 5 / C4 closes under Option B.
