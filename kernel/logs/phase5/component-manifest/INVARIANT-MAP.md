# Phase 5 / C4 — Policy Invariant Mapping (CLARIFICATION 3)

DESIGN.md §5.2 defines 8 policy invariants. This document maps each
invariant to its implementing function in `validator.rs` and records
whether that invariant is applied on the `consume()` path.

## 8 Policy Invariants — Enforcement Map

**Status vocabulary.** `APPLIED` is reserved for invariants actually
enforced on the `consume()` path. `IMPLEMENTED - NOT WIRED` means the
function exists and passes its unit tests but has no caller. `NOT YET
CONSTRUCTIBLE` means the schema cannot express the function's inputs in
Phase 5. See PHASE5-C4-SCOPE-DECISION.md (Option B, 2026-09-01).

| # | Invariant | Validator function | ManifestError | Status |
|---|-----------|-------------------|---------------|--------|
| 1 | **Uniqueness:** component names unique | `validate_name_uniqueness()` | `DuplicateComponentName` | NOT YET CONSTRUCTIBLE (no multi-component model in schema; deferred to Phase 6) |
| 2 | **Hash coverage:** content_hash matches ELF | `verify_hash_match()` | `HashMismatch` / `ComponentHashMismatch` | IMPLEMENTED - NOT WIRED (function ready; not called by `consume()`; full ELF hash requires Phase 6 initramfs) |
| 3 | **Acyclic dependencies:** DAG, no cycles | `validate_acyclic()` | `DependencyCycle` | NOT YET CONSTRUCTIBLE (no multi-component model in schema; deferred to Phase 6) |
| 4 | **Single root task:** exactly one, lowest order | `validate_root_task_uniqueness()` | `RootTaskCountInvalid` / `RootTaskNotLowestOrder` | NOT YET CONSTRUCTIBLE (no multi-component model in schema; deferred to Phase 6) |
| 5 | **Grant closure:** DeriveFrom parent resolves + GRANT | `validate_rights_subset()` + `DanglingGrant`/`ParentLacksGrant` errors | `DanglingGrant` / `ParentLacksGrant` / `RightsNotSubset` | IMPLEMENTED - NOT WIRED (function ready; spawn-time closure requires Phase 6); see F-16 in PHASE5-C4-SCOPE-DECISION.md |
| 6 | **Quota feasibility:** no memory over-commit | `validate_memory_quota()` | `MemoryQuotaOverCommit` | NOT YET CONSTRUCTIBLE (no multi-component model in schema; deferred to Phase 6) |
| 7 | **IPC allowlist consistency:** allowlist ⊆ granted | `validate_ipc_allowlist_consistency()` | `DanglingGrant` | NOT YET CONSTRUCTIBLE (no multi-component model in schema; deferred to Phase 6) |
| 8 | **Boundedness:** all counts ≤ compile-time MAX_* | `validate_component_count()` + `validate_bounded_count()` | `CountOverflow` / `ArrayOverflow` | APPLIED (inherent to bounded parsing; on the `consume()` path) |

## Additional §5.3 negative checks

| Check | Validator function | ManifestError |
|-------|-------------------|---------------|
| Missing manifest | `consume()` step 1 | `ManifestMissing` |
| Truncated manifest | `consume()` step 3 + `validate_magic()` | `ManifestTruncated` |
| Bad magic | `validate_magic()` | `BadMagic` |
| Unsupported version | `validate_manifest_version()` | `UnsupportedVersion` |
| Invalid component name (non-UTF-8, too long) | `validate_component_name()` | `InvalidComponentName` |
| Malformed USTAR header | (Phase 6: initramfs parsing) | `MalformedUstarHeader` |
| Initramfs file absent | (Phase 6: initramfs resolution) | `InitramfsFileAbsent` |

## consume() fail-closed proof

`consume()` is a **pure function** over `EmbeddedManifest`. It:

1. Holds no mutable global state (no `static`, no `AtomicUsize`).
2. Does not call `cap::space::create_process_root_cspace`,
   `cap::untyped::retype`, `loader::elf::load_elf`, or
   `sched::scheduler::create_user_thread`.
3. Returns `Err` **before** any spawn-pipeline step. Every `?` is an
   early return; `Ok(BootSet::new())` is the only success path and
   installs nothing (empty BootSet).

**Therefore:** when `consume()` returns `Err`, zero capabilities are
minted, zero threads created, zero VSpaces allocated, zero ELF segments
mapped. Kernel state is identical to before the call.

## Deferral boundary

| Step | DESIGN.md §4.2 | Status |
|------|----------------|--------|
| 1. Locate manifest bytes | Embedded blob (Q1) | DONE |
| 2. Parse (bounded, no alloc) | `parse_manifest_document_default` | DONE |
| 3a. Verify manifest framing | `validate_magic` + `validate_manifest_version` | DONE |
| 3b. Recompute SHA-256 over manifest body, compare to `manifest_hash` | `verify_hash_match()` — implemented and unit-tested, **not called by `consume()`** | DEFERRED |
| 4c. Validate manifest-local semantics | `validate_manifest_v2`/`v3` | DONE (local semantic validation only; the 8 policy invariants of DESIGN.md §5.2 are deferred - see Enforcement Map) |
| 4a. Resolve BinaryRef in initramfs (USTAR) | Phase 6 | DEFERRED |
| 4b. Recompute SHA-256 of ELF slice | Phase 6 | DEFERRED |
| 4d. Allocate VSpace + CSpace root | Phase 6 | DEFERRED |
| 4e. Load ELF | Phase 6 | DEFERRED |
| 4f. Mint CapGrantSet | Phase 6 | DEFERRED |
| 4g. create_user_thread | Phase 6 | DEFERRED |
| 4h. Record in BootSet | Phase 6 | DEFERRED |

> **Integrity status (Phase 5).** DESIGN.md §1 describes manifests as
> "hash-verified" and §3 refers to the manifest hash as an "integrity
> anchor". Neither holds on any executable path in Phase 5:
> `verify_hash_match()` exists and passes its unit tests
> (`verify_hash_match_accepts_equal` / `rejects_unequal`) but has no
> caller. `consume()` performs framing checks only.

This deferral is consistent with DESIGN.md §4.3 ("embedded blob…
available before initramfs parsing") and §4.4 ("consumer calls into
existing loader::elf::load_elf, cap::space…" — Phase 6 subsystems).
