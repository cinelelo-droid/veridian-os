# Contracts Catalog — V0.R4 (Decision-Matrix and Exact-Import Closure)

> V0.R4 reconciliation on top of V0.R3 commit
> `43e55ed1e47502ca47fbc44735d18e9100636866` (which sits on top of
> V0.R2 `d72e6deb`, V0.R1 `0127c9df`, V0 `e14bff2f`, master
> `c63927e9c89fafd6459b513454129693ce4eff02`).
>
> V0.R4 introduces a **two-dimensional decision taxonomy** and
> recalculates the 21-contract matrix:
>
> | Dimension | Allowed values |
> |---|---|
> | **Current decision** | `integrate`, `reference`, `blocked`, `not_started`, `exclude` |
> | **Future action** | `none`, `adapt after Plane B`, `re-audit in V<n>` |
>
> `adapt` is **no longer a current-decision value**. The four contracts
> formerly labelled `adapt` (VFS-I004, VFS-I005, VFS-I007, VFS-I008)
> become **`reference` with future action `adapt after Plane B`**.
> `future-adapt` ceases to appear as a classification. The 21-contract
> distribution is recalculated below.

---

## Execution taxonomy (V0.R4 locked)

| Current decision | Meaning |
|---|---|
| `integrate` | portable **now**, with no blocked dependency |
| `reference` | preserved as an immutable external reference; not ported |
| `blocked` | cannot be ported until named blocker clears |
| `not_started` | recorded; no test or symbol exists; do not invent |
| `exclude` | never considered |

| Future action | Meaning |
|---|---|
| `none` | no future action planned at this time |
| `adapt after Plane B` | test or contract may be adapted once Plane B's four conditions hold |
| `re-audit in V<n>` | component requires a full re-audit in the named phase |

A **current decision** is the state of the contract/component **now**.
A **future action** is an advisory forward note; it does **not** alter
the current decision and cannot itself be a portable state.

---

## 1. Canonical Sandbox — VFS invariants

### 1.1 Per-contract table (verbatim names from upstream)

| ID | Name | Exact source path | Exact test symbol @ `e2cf830` | Gate/failure criterion | Limitations | Current decision | Future action |
|---|---|---|---|---|---|---|---|
| **VFS-I001** | Live delivery ID uniqueness | `crates/veridian-vfs-model/src/invariants.rs` and `INVARIANTS.md` | Not found at authoritative HEAD | non-unique delivery ID → `Violation::DuplicateDelivery` | model-only; no observable `DeliveryId` table | **not_started** | `none` |
| **VFS-I002** | Recipient authorization | `INVARIANTS.md` + `tests/vfs_properties.rs` | `test_wrong_pid` | PID-mismatched claim → denial | model-only; PID is an injected parameter | **reference** | `none` |
| **VFS-I003** | Single claim | `INVARIANTS.md` + `tests/vfs_properties.rs` | `test_double_claim` | double claim → rejection | model-only | **reference** | `none` |
| **VFS-I004** | Copy preserves source | `INVARIANTS.md` + `tests/vfs_properties.rs` | `test_copy_preserves_source` (unlocked) | source retains handle post-copy | model-only | **reference** | `adapt after Plane B` |
| **VFS-I005** | Move commits atomically | `INVARIANTS.md` + `tests/vfs_properties.rs` | `test_move_removes_source`, `test_rollback_move` (unlocked) | source handle removed only after successful claim | model-only | **reference** | `adapt after Plane B` |
| **VFS-I006** | Failed delivery is not partially visible | `INVARIANTS.md` (no test) | Not found at authoritative HEAD | offer failure → delivery table empty | model-only | **reference** | `none` |
| **VFS-I007** | Rights monotonicity | `INVARIANTS.md` + `tests/adversarial.rs` | `test_adversarial_rights_escalation` (unlocked) | reclamation → no rights escalation | model-only | **reference** | `adapt after Plane B` |
| **VFS-I008** | Capacity bound | `INVARIANTS.md` + `tests/vfs_properties.rs` | `test_capacity` (unlocked) | offer beyond max → rejection | model-only; assumes configured capacity | **reference** | `adapt after Plane B` |
| **VFS-I009** | Process cleanup | `INVARIANTS.md` + `tests/vfs_properties.rs` | `test_process_cleanup_cancels_deliveries` (unlocked) | cleanup → cancels relevant deliveries | model-only; assumes cleanup is triggered | **reference** | `none` |
| **VFS-I010** | Security context liveness | `INVARIANTS.md` + `tests/vfs_properties.rs` | `test_security_context_busy` (unlocked) | inactive source/target → rejection | model-only; context liveness assumed observable | **blocked** | `adapt after Plane B` |
| **VFS-I011** | Rollback restores observable state | `INVARIANTS.md` + `tests/vfs_properties.rs` + `tests/fault_rollback.rs` | `test_rollback_move` (unlocked); locked symbols in `tests/fault_rollback.rs` are VFS-coupled (line 3 `use veridian_vfs_model::{…}`) | pre-fault snapshot equals post-fault after rollback | locked leg in `tests/fault_rollback.rs` is VFS-coupled; not portable | **reference** | `adapt after Plane B` |
| **VFS-I012** | Stale handle rejection / generation observability | `INVARIANTS.md` (Blocked) | Not found at authoritative HEAD | symbolic gate: `Violation::StaleGeneration` after generation-bump | upstream explicit: minimal epoch support | **blocked** | `adapt after Plane B` |
| **VFS-I013** | Terminal delivery cleanup | `INVARIANTS.md` (no test) | Not found at authoritative HEAD | after claim/cancel → delivery row absent | model-only | **reference** | `none` |
| **VFS-I014** | No cross-process aliasing without authority | `INVARIANTS.md` (no test) | Not found at authoritative HEAD | symbolic gate: no `OpenFileEntry` aliased without explicit handle derivation | model-only; kernel has not mapped `OpenFileEntry` to VOS handle | **blocked** | `adapt after Plane B` |
| **VFS-I015** | Deterministic observable result | `INVARIANTS.md` + `tests/determinism.rs` + `tests/replay.rs` | `test_determinism` (unlocked); locked symbols in `tests/replay.rs` are VFS-coupled (line 6 `use veridian_vfs_model::{…}`) | two-run equality on `StateMachineRunner`; locked replay check | locked leg in `tests/replay.rs` is VFS-coupled; not portable | **reference** | `adapt after Plane B` |

### 1.2 Per-contract decision summary (V0.R4)

| Contract | Current decision | Future action |
|---|---|---|
| VFS-I001 | **not_started** | `none` |
| VFS-I002 | **reference** | `none` |
| VFS-I003 | **reference** | `none` |
| VFS-I004 | **reference** | `adapt after Plane B` |
| VFS-I005 | **reference** | `adapt after Plane B` |
| VFS-I006 | **reference** | `none` |
| VFS-I007 | **reference** | `adapt after Plane B` |
| VFS-I008 | **reference** | `adapt after Plane B` |
| VFS-I009 | **reference** | `none` |
| VFS-I010 | **blocked** | `adapt after Plane B` |
| VFS-I011 | **reference** | `adapt after Plane B` |
| VFS-I012 | **blocked** | `adapt after Plane B` |
| VFS-I013 | **reference** | `none` |
| VFS-I014 | **blocked** | `adapt after Plane B` |
| VFS-I015 | **reference** | `adapt after Plane B` |

### 1.3 VFS-I distribution (V0.R4)

| Current decision | Count |
|---|---|
| `integrate` | 0 |
| `reference` | 11 |
| `blocked` | 3 |
| `not_started` | 1 |
| **Total** | **15** |

---

## 2. Canonical Sandbox — non-VFS contracts

### 2.1 Trace + state-machine contracts

| Contract | Test (verified at `e2cf830`) | Current decision | Future action |
|---|---|---|---|
| Two-run equality on `StateMachineRunner` | `test_determinism` (`tests/determinism.rs`; VFS-coupled) | **reference** | `adapt after Plane B` |
| Replay equality via digest | `tests/replay.rs` (locked; VFS-coupled) | **reference** | `adapt after Plane B` |
| Fault point causes rollback | `tests/fault_rollback.rs` (locked; VFS-coupled) | **reference** | `adapt after Plane B` |
| Shrinking reaches canonical minimal witness | `tests/shrinking.rs` (locked; VFS-coupled) | **reference** | `adapt after Plane B` |
| Adversarial scenario defect detection | `tests/adversarial.rs` (VFS-coupled) | **reference** | `adapt after Plane B` |

All five hosted tests are VFS-coupled (each has a direct `use veridian_vfs_model::…` import at top-level, verified at `e2cf830`). They remain `reference` until Plane B unblocks.

### 2.2 Locked-tests manifest contract

| Anchor | Current decision | Future action |
|---|---|---|
| `LOCKED_TESTS.sha256` (immutable upstream provenance) | **reference** | `none` |

---

## 3. Reference contracts — V8-adapter-sdk (reference-only)

Informational; no V8 component is authorized for direct import by V0.

---

## 4. VeridianOS contracts (target side)

### 4.1 Kernel invariants

| Area | Decision |
|---|---|
| CAP | reference until source-audit gate clears (V1) |
| IPC | reference until source-audit |
| SCHED | reference until source-audit |
| MM | blocked |
| VIRT | reference until source-audit |
| DMA | reference until source-audit |

---

## 5. Counts (V0.R4 — 21-contract matrix closed)

### 5.1 Current-decision distribution

| Current decision | Count | Contract rows |
|---|---|---|
| `integrate` | **0** | — |
| `reference` | **17** | VFS-I002..VFS-I009, VFS-I011, VFS-I013, VFS-I015 (11) + trace/state (5) + manifest (1) |
| `blocked` | **3** | VFS-I010, VFS-I012, VFS-I014 |
| `not_started` | **1** | VFS-I001 |
| `exclude` | **0** | — |
| **Total (must equal 21)** | **21** | ✓ |

### 5.2 Mathematical row-sum closure

```
11 (reference VFS-I)
 + 5 (reference trace/state)
 + 1 (reference manifest)
 + 3 (blocked)
 + 1 (not_started)
 + 0 (integrate)
 + 0 (exclude)
────────────────
= 21 ✓
```

No V8 reference contracts are counted in the canonical 21. The
four-table non-summing regime from V0.R3 remains; the 21-contract
matrix is a distinct count within the B (contract rows) category.