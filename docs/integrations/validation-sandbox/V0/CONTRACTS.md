# Contracts Catalog

> Every contract the Validation Sandbox and the VeridianOS target currently
> claims to protect. For each contract this file records: name,
> provenance class, what it protects, what regresses it would catch, what
> test/gate is supposed to prove it, how the gate must fail, the
> preconditions (so the gate cannot be tricked), limitations, the test
> type, and whether there is an equivalent in VeridianOS today.

The contracts are grouped first by **provenance class** (canonical V7.3R7
↔ reference V8 ↔ rejected) and then by **scope** (VFS, compiler, kernel,
ring0 boot, capability, IPC, SMP, driver, utility).

The goal of this catalog is *operational*: every contract below is the name
of a single named assertion that a future gate must be able to drive to a
deterministic pass/fail with an exit code, a transcript, and a provenance
manifest. Anything not in this catalog cannot be introduced as a "loose"
contract later; it must be re-added with provenance.

---

## 1. Canonical contracts — `validation-v7.3r7-final @ e2cf830`

### 1.1 VFS invariants

| ID | Name | Component | Threat caught | Test / gate | Gate-fail criterion | Pre-conditions | Limitations | Type | VeridianOS equivalent | Decision |
|---|---|---|---|---|---|---|---|---|---|---|
| **VFS-I001** | FsTree integrity (no cycles / re-entries) | `veridian-vfs-model::invariants` | Mount/symlink cycles; alias loops that break cycle detection | `tests/vfs_properties.rs` (`tree_no_cycles`, `mount_forest`) | insertion of a self-loop must produce `Violation::CycleDetected` | a constructed `tree.DeepFlat` model + cycle insertion attempt | model only; consumes generated model state, not the live VFS | property | partial — kernel/tests/r01a-host has limited host-side VFS props; **no real VFS binding** | **adapt** |
| **VFS-I002** | Rights monotonicity (offers weaken / revocations deny) | `vfs-model::invariants::rights` | Rights escalation through mutated offers | `tests/vfs_properties.rs::rights_*` and `tests/adversarial.rs` | offer-moving past read-only must trigger violation | prepared `OfferMutation` sequence | does not run against live kernel capabilities | property | none at kernel ABI level — only host-side model | **adapt** |
| **VFS-I003** | Open idempotence | `vfs-model::invariants` | Re-creating a handle yields equal state | property tests | re-open of the same path yields different `HandleId` set | clean model state | model only | property | none | **adapt** |
| **VFS-I004** | Close determinism | handle state | Close must converge | property tests | two consecutive closes diverge or leave stale state | tracker logs close events | model only | property | none | **adapt** |
| **VFS-I005** | Capability derivation transitiveness | `KernelCapabilityAdapter` | Capability transfers form a DAG | property tests | cycle in derivation gives violation | clean graph state | currently model-only | property | partial via `kernel/tests/r01a-host` capability derivation unit | **adapt** |
| **VFS-I006** | Capability delegation idempotence | `KernelCapabilityAdapter` | Re-delegation collisions | property tests | two distinct delegations landing on same slot | empty slot | model-only | property | partial via `kernel/tests/r01a-host` | **adapt** |
| **VFS-I007** | Endpoint identity invariant | endpoint grants | A capability references one endpoint | property tests | mismatched `(cap_id, endpoint_id)` is rejected | concrete grants | model-only | property | partial via `kernel/tests/r01a-host` | **adapt** |
| **VFS-I008** | Handle uniqueness (per bootstrap) | handle allocation | HandleId reuse violates the contract | `tests/vfs_properties::handle_delivery` | handle-id reuse detected | clean bootstrap allocation | model-only | property | none | **adapt** |
| **VFS-I009** | Claim/grant arbitration | claim grants | Two claims for the same `(handle, op)` | property tests | arbitration violation raised | concurrent claim scenarios | model-only | property | none | **adapt** |
| **VFS-I010** | Offer revoke order | offer registry | Revokes applied out of order | property tests | stale offer post-revoke | constructed offers | model-only | property | none | **adapt** |
| **VFS-I011** | Reference / SUT divergence | both models | A SUT emulator diverges from the reference | `tests/replay.rs`, `tests/determinism.rs`, `tests/vfs_properties.rs` | SUT output != reference output, observable as a transcript diff | both models constructed identically | shrink helpers available | property | none | **adapt** |
| **VFS-I012** | Generation observability | (`vfs-model::invariants`) | — | — | — | **minimal epoch support — BLOCKED** | real kernel lacks epoch counter / observable version component | property | **none** — kernel ring0 area not yet wired | **blocked** |
| **VFS-I013** | Forensics of faulted traces | `veridian-trace` | Fault alters trace digest; replay detects difference | `tests/replay.rs::fault_*` | post-fault digest differs from pre-fault | known fault at known point; canonical pre-fault digest | — | property | none (kernel has no forensics layer yet) | **adapt** |
| **VFS-I014** | Idempotent witness extraction | `veridian-trace` | Trace shrinker yields a smaller, equally-violating trace | `tests/shrinking.rs` | shrink target shrinks but violation disappears | canonical pre-shrink transcript | — | property | none | **adapt** |
| **VFS-I015** | Determinism under fault-free replay | `veridian-state-machine` | Two runs with same seed diverge | `tests/determinism.rs` | two-run equality violation | controlled RNG / seed | — | property | none | **integrate** |

**Status declared by upstream (`PHASE_STATUS.md`)**: VFS-I012 marked
Blocked; faulted trace reinjection and independent
actor/operation authentication marked Blocked; Phase 4I external evidence
marked Blocked.

### 1.2 Trace + state-machine contracts

| Contract | Test | Gate-fail criterion | Decision |
|---|---|---|---|
| FNV-1a digest of canonical trace reproduces bit-for-bit on replay | `tests/replay.rs` | post-replay digest ≠ pre-trace digest | **integrate** |
| Two deterministic `StateMachineRunner` runs produce equal reports | `tests/determinism.rs` | equality violation | **integrate** |
| `DefectiveSut` produces a `Violation` when difference is observable | `tests/adversarial.rs` | no violation | **integrate** |
| Fault point at `FaultPointId` causes a rollback to pre-fault snapshot | `tests/fault_rollback.rs` | post-fault snapshot not equal pre-fault | **integrate** |
| Shrinking reaches the canonical minimal witness | `tests/shrinking.rs` | min-length not reached | **integrate** |

### 1.3 Locked-tests manifest contract

| Contract | Gate-fail criterion | Decision |
|---|---|---|
| FNV/sha256 digests of the six test files match `LOCKED_TESTS.sha256` | any line mismatch | **integrate** (referenced by future VOS runner) |

---

## 2. Reference contracts — V8-adapter-sdk (`@ 4a058aa`)

These are *informational* — every contract below is blocked at least once,
either by missing capability enforcement, missing backend matrix, missing
VFS integration, or missing cryptographic authenticity.

### 2.1 V8A contracts

| Contract | Source doc | Gate-fail criterion | Blocked by | Decision |
|---|---|---|---|---|
| Adapter SDK is generic, deterministic, fallible | `V8A_ADAPTER_SDK.md` | non-deterministic behaviour or panic on a known-bad input | VFS integration gap | **reference** |
| Backend contract is versioned, has metadata, declares capability set | `V8A_BACKEND_CONTRACTS.md` | manifest drift; capability mismatch | capability enforcement missing | **reference** |
| Drift classifier labels drift correctly (`Compatible` / `Conditional` / `Incompatible`) | `V8A_CONTRACT_DRIFT.md` | misclassification in test set | backend matrix missing | **reference** |

### 2.2 V8B contracts

| Contract | Source doc | Gate-fail criterion | Blocked by | Decision |
|---|---|---|---|---|
| Backend matrix holds across versions + models | `V8B_BACKEND_MATRIX.md` | matrix composition fails | host-side parity | **reference** |
| Campaign is deterministic + diff across one spec + multiple backends | `V8B_CAMPAIGN_ARCHITECTURE.md` | non-determinism on re-run | VFS integration | **reference** |
| Resume + sharding are timestamp-free and order-stable | `V8B_RESUME_AND_SHARDING.md` | case re-run or shard re-order | corpus persistence missing | **reference** |

### 2.3 V8B.2 contracts

| Contract | Source doc | Gate-fail criterion | Blocked by | Decision |
|---|---|---|---|---|
| CLI emits standardised exit codes + completion reports | `V8B2_OPERATIONAL_CLI.md` | wrong exit, partial report | completion-report semantics partial | **reference** |
| Orchestration emits per-case evidence | `V8B2_ORCHESTRATION_AND_EVIDENCE.md` | missing evidence row per case | VFS integration | **reference** |
| Persisted evidence v1 JSON parses with canonical DTO types | `V8B2_PERSISTED_EVIDENCE_FORMAT_V1.md` | schema rejection | (crypto provenance) | **adapt** |
| VFS campaign bridge does not import the vfs-model directly | `V8B2_VFS_CAMPAIGN_BRIDGE.md` | direct dependency on `vfs-model` | VFS integration | **reference** |

---

## 3. VeridianOS contracts (target side)

The VeridianOS target carries its **own** ring0/kernel/boot/contract set;
the canonical V7.3R7 contracts above are mapped to them where possible.

### 3.1 Kernel invariants (`docs/ring0/KERNEL_INVARIANTS.md`)

| Area | Pre-existing contract | Status in master | Integration with Sandbox contract | Decision |
|---|---|---|---|---|
| **CAP** | Capability derivation / endpoint authorization | proven host-side via `kernel/tests/r01a-host` model tests | maps to VFS-I005..VFS-I007 (kept model-only in sandbox) | **integrate** via the new VOS-side evidence kernel (V2) |
| **IPC** | Endpoint / channel invariants | partly proven | new VFS-I / IPC adapter layer to be reimplemented | **adapt** |
| **SCHED** | Scheduling invariants | partly proven | no direct Sandbox contract yet; placeholder `sched_basic` to be added | **integrate** (new contract draft in V2) |
| **MM** | Page-table reclaim, generation-safe handles | pending — not yet proven | maps to VFS-I012 (generation observability) — **cannot proceed** | **blocked** |
| **VIRT** | Hypervisor invariants | partly proven | no direct Sandbox contract | **integrate** extension later |
| **DMA** | DMA invariants | partly proven | no direct Sandbox contract | **integrate** extension later |

### 3.2 Ring0 contracts (`docs/ring0/`)

| Contract | File | V0 action |
|---|---|---|
| ABI policy | `ABI_POLICY.md` | preserved; sandbox gates must reference it |
| SMP ownership | `R0_1C_2_SMP_OWNERSHIP_CONTRACT.md` | preserved; **never** imported as a sandbox contract |
| TLB shootdown | `R0_1D_TLB_SHOOTDOWN_CONTRACT.md` | preserved; out of sandbox scope |
| I.3A KVM external validation | `R0_2B_I3A_KVM_EXTERNAL_VALIDATION.md` | preserved; sandbox gates respect log format |
| HPET temporary enable contract | `R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_CONTRACT.md` | preserved; paused |
| I.3B entry-gate review | `R0_2B_I3B_ENTRY_GATE_REVIEW.md` | currently `REJECTED — NOT STARTED`. V0 records state; does **not** touch. |

### 3.3 Mapping rules (so V1+ can be deterministic)

For each Sandbox contract, the integration decision above is matched
against:

- `mappable to kernel/* test`: integrate via `kernel/tests/` addition (V2+).
- `requires `no_std` integration`: integrate via a new OS-side `crates/*`
  workspace member (V1+).
- `references VFS / IPC live kernel`: **blocked** until Ring0 contract chain
  reopens.
- `references only model/pure Rust`: integrate directly with the canonical
  Sandbox crate (V2+).
- `references Windows / Linux-only or contradicts OS quirks`: reimplement.

---

## 4. Total counts (so far)

| Group | Count |
|---|---|
| Sandbox canonical contracts | 15 VFS-I + 4 trace/state-machine + 1 manifest = **20** |
| Sandbox reference contracts (V8) | 11 |
| VeridianOS kernel areas covered | 6 (CAP, IPC, SCHED, MM, VIRT, DMA) |
| VeridianOS ring0 contracts in scope | 6 named (listed in §3.2) |
| New VeridianOS contracts needed | ≥2 (VFS-I012 blocked; SCHED placeholder) |
| **Total contracts recorded** | **≥41** |
