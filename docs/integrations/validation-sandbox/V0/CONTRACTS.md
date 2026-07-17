# Contracts Catalog — V0.R2 (Evidence and Plan Consistency Closure)

> V0.R2 reconciliation on top of V0.R1 commit
> `0127c9df3d61235914b99dfadfaab4ec63f5d423` (which sits on top of V0
> commit `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2`).
>
> V0.R2 closes one contract-table blocker: the **VFS-I011** row now
> distinguishes the **unlocked** `test_rollback_move` from the
> **separately locked** fault-evidence leg in `tests/fault_rollback.rs`.
>
> This file replaces the V0 VFS-I table that used invented names. The 15
> invariants below are taken verbatim from upstream
> `/mnt/c/Users/leo1l/veridian-validation-v7.3r7-authoritative/INVARIANTS.md`
> at the canonical pin `e2cf8307c5d952d06d2a2f751511cf4a827b1779`.
>
> For every contract, this file records: exact definition, exact source path,
> exact test symbol **at `e2cf830`** (or "Not found at authoritative HEAD" if
> no proof exists), gate/failure criterion, pre-conditions, limitations, V7
> state, VeridianOS equivalent, integration decision.
>
> The 15 VFS invariants below are bound to the canonical sandbox. They are
> **self-tests of the reference validation framework**. They are **not**
> evidence that VeridianOS's live VFS implements the same invariants;
> that evidence is deferred to V2/V3 once the live VFS integration is
> imported (see `PLAN-V0-V7.md`).

---

## 1. Canonical Sandbox — VFS invariants

### 1.1 Per-contract table (verbatim names from upstream)

| ID | Name | Exact definition (upstream) | Exact source path | Exact test symbol @ `e2cf830` | Gate / failure criterion | Pre-conditions | Limitations | V7 state | VeridianOS equivalent | Integration decision |
|---|---|---|---|---|---|---|---|---|---|---|
| **VFS-I001** | Live delivery ID uniqueness | "Delivery IDs must be unique in the delivery table." | `crates/veridian-vfs-model/src/invariants.rs` (governs) and `INVARIANTS.md` | Not found at authoritative HEAD | A non-unique delivery ID is a model invariant violation; surface as `Violation::DuplicateDelivery` after construction | a fully constructed VFS reference model with two distinct delivery rows carrying the same `DeliveryId` | model-only; live VFS has no observable `DeliveryId` table at this commit | Active (still V7.3R7) — property not gated in `tests/vfs_properties.rs` | none | not_started |
| **VFS-I002** | Recipient authorization | "Claimed handle must belong to the destination process." | `INVARIANTS.md` + `tests/vfs_properties.rs` | `test_wrong_pid` in `tests/vfs_properties.rs` | Property test asserts that a claim whose destination PID does not own the handle yields the expected denial | constructed offer/claim pair with mismatched PID | model-only; assumes PID is an injected parameter | Active | none (acquisition tests live in `kernel/tests/r01a-host` for capability derivation, not for VFS-delivery-recipient authorization) | reference |
| **VFS-I003** | Single claim | "A delivery can only be claimed once." | `INVARIANTS.md` + `tests/vfs_properties.rs` | `test_double_claim` in `tests/vfs_properties.rs` | Property test asserts that a second claim attempt for the same delivery is rejected | offer + first successful claim | model-only | Active | none | reference |
| **VFS-I004** | Copy preserves source | "Source retains ownership of the original handle in a copy operation." | `INVARIANTS.md` + `tests/vfs_properties.rs` | `test_copy_preserves_source` in `tests/vfs_properties.rs` (this test is **not** in `LOCKED_TESTS.sha256`) | Property test asserts the source retains the handle post-copy | constructed source handle + copy operation | model-only | Active | none | adapt (unlocked property test) |
| **VFS-I005** | Move commits atomically | "Source handle is removed only upon claim, remaining intact while pending." | `INVARIANTS.md` + `tests/vfs_properties.rs` | `test_move_removes_source` in `tests/vfs_properties.rs` (unlocked) and `test_rollback_move` for the rollback leg | Property test asserts that between offer and claim, the source handle is still owned by source, and removed only after successful claim | offer + delayed claim | model-only | Active | none | adapt (unlocked property test, blocked under `veridian-vfs-model` re-anchor) |
| **VFS-I006** | Failed delivery is not partially visible | "Offer failures do not leave pending objects inserted." | `INVARIANTS.md` + (no direct test) | Not found at authoritative HEAD | A failure at offer must leave the delivery table empty for that offer | model with deliberate injection of offer failure | model-only | Active — only model-level coverage | none | reference |
| **VFS-I007** | Rights monotonicity | "Reclaimed rights cannot exceed offered or source/policy rights." | `INVARIANTS.md` + `tests/adversarial.rs` | `test_adversarial_rights_escalation` in `tests/adversarial.rs` (unlocked) | Property / adversarial test asserts reclamation cannot escalate rights | a constructed rights-elevation scenario | model-only | Active | partial via `kernel/tests/r01a-host` capability derivation | adapt |
| **VFS-I008** | Capacity bound | "Rejects new deliveries if the global maximum is exceeded." | `INVARIANTS.md` + `tests/vfs_properties.rs` | `test_capacity` in `tests/vfs_properties.rs` (unlocked) | Property test asserts that an offer beyond the configured maximum is rejected | configured capacity and a delivery that exceeds it | model-only; assumes configured capacity | Active | none (kernel/tests/r01a-host does not model delivery capacity) | adapt (unlocked property test) |
| **VFS-I009** | Process cleanup | "Process cleanup cancels deliveries where it is source or target." | `INVARIANTS.md` + `tests/vfs_properties.rs` | `test_process_cleanup_cancels_deliveries` in `tests/vfs_properties.rs` (unlocked) | Property test asserts cleanup cancels the relevant deliveries | source/target-bound pending deliveries | model-only; assumes cleanup is triggered | Active | kernel ring0 has not yet integrated per-process delivery cancellation | reference |
| **VFS-I010** | Security context liveness | "Delivery fails if source or target contexts are not active." | `INVARIANTS.md` + `tests/vfs_properties.rs` | `test_security_context_busy` in `tests/vfs_properties.rs` (unlocked) | Property test asserts a delivery with inactive source/target is rejected | mock security context marked inactive | model-only; assumes context liveness is observable | Active | kernel ring0 security-context live-state tracking is outside current evidence (per `KERNEL_INVARIANTS.md`) | blocked (out-of-scope for V0/V1) |
| **VFS-I011** | Rollback restores observable state | "Failures during offer/claim trigger a full rollback of intermediate states." | `INVARIANTS.md` + `tests/vfs_properties.rs` + `tests/fault_rollback.rs` | `test_rollback_move` in `tests/vfs_properties.rs` (**unlocked**); `tests/fault_rollback.rs` is the **separately locked fault/rollback evidence leg** (locked symbols: `setup_fault_base`, `fault_after_reservation_rolls_back`, `fault_after_target_insert_rolls_back`, `fault_after_move_source_mutation_rolls_back`, `after_commit_fault_vs_baseline`, `fault_controller_disabled_matches_normal_wrong_pid_real_did`) | Pre-fault snapshot equals post-fault snapshot after rollback | fault injected at documented point with canonical pre-fault digest | Locked sets cover the rollback *leg* via `tests/fault_rollback.rs` only; the cleaner `test_rollback_move` is **unlocked** and not in `LOCKED_TESTS.sha256` | Active (V7.3R7) | none | adapt (fault-anchor → live), preserve locked fault tests |
| **VFS-I012** | Stale handle rejection / generation observability | "Changes in context generation invalidate pending deliveries." (Blocked upstream) | `INVARIANTS.md` (VFS-I012 marked `Blocked`) | Not found at authoritative HEAD (VFS-I012 is blocked upstream; no test symbol exists in any `tests/*.rs`) | No gate — symbolic gate would be `Violation::StaleGeneration` after a generation-bump | a generation counter mounted in the model | upstream is explicit: minimal epoch support | **Blocked** | none (kernel ring0 generation counter is paused per `R0_2B_R0_2B_I3AR2_LINEARIZABLE_POST_INIT_ADMISSION_HANDOFF.md`) | blocked (carries forward into V3+) |
| **VFS-I013** | Terminal delivery cleanup | "Cancelled or claimed deliveries have their record removed/cleaned up." | `INVARIANTS.md` (no direct test symbol) | Not found at authoritative HEAD | Symbolic gate: after `claim` or `cancel`, the delivery row must not appear in the post-state trace | model with a cancel/claim path | model-only | Active | none | reference |
| **VFS-I014** | No cross-process aliasing without authority | "Handles cannot result in double aliasing of `OpenFileEntry` outside control." | `INVARIANTS.md` (no direct test symbol) | Not found at authoritative HEAD | Symbolic gate: cannot observe the same `OpenFileEntry` aliased into two distinct handles without an explicit handle derivation contract in evidence | constructed two-handle-aliasing scenario; `OpenFileEntry` identifier | model-only | Active | kernel has not yet mapped `OpenFileEntry` to a VeridianOS handle type | blocked |
| **VFS-I015** | Deterministic observable result | "Operations, snapshots, failures, and outcomes are deterministic based on inputs/seed." | `INVARIANTS.md` + `tests/determinism.rs` + `tests/replay.rs` | `test_determinism` in `tests/determinism.rs` (unlocked); **locked in `LOCKED_TESTS.sha256`** via `tests/replay.rs` (`generated_trace_replays`, `valid_trace`, `replay_detects_*` family) | Two-run equality on `StateMachineRunner` reports; locked-test replay check | a controlled RNG seed and a recorded pre-state digest | locked set covers the replay-anchor; harness-level determinism is unlocked | Active | kernel needs to provide a deterministic-source-of-truth before this is observable against live VFS | integrate (locked) |

### 1.2 Per-contract decision summary

| Contract | Test present? | In LOCKED_TESTS.sha256? | Decision |
|---|---|---|---|
| VFS-I001 | no | no | **not_started** (no contract evidence at `e2cf830`) |
| VFS-I002 | yes (`test_wrong_pid`) | no | **reference** |
| VFS-I003 | yes (`test_double_claim`) | no | **reference** |
| VFS-I004 | yes (`test_copy_preserves_source`) | no | **adapt** (unlocked property test) |
| VFS-I005 | yes (`test_move_removes_source`, `test_rollback_move`) | no | **adapt** (unlocked property test) |
| VFS-I006 | no | no | **reference** |
| VFS-I007 | yes (`test_adversarial_rights_escalation`) | no | **adapt** |
| VFS-I008 | yes (`test_capacity`) | no | **adapt** (unlocked property test) |
| VFS-I009 | yes (`test_process_cleanup_cancels_deliveries`) | no | **reference** |
| VFS-I010 | yes (`test_security_context_busy`) | no | **blocked** |
| VFS-I011 | yes — `test_rollback_move` **unlocked** in `tests/vfs_properties.rs`; locked leg in `tests/fault_rollback.rs` | **yes** (fault-side locked only; `test_rollback_move` is **not** in `LOCKED_TESTS.sha256`) | **adapt** locked leg; the **unlocked** `test_rollback_move` follows the same adapt rule as the other unlocked property tests |
| VFS-I012 | no (Blocked upstream) | no | **blocked** (carries forward into V3+) |
| VFS-I013 | no | no | **reference** |
| VFS-I014 | no | no | **blocked** |
| VFS-I015 | yes (`test_determinism`, locked `generated_trace_replays` + `replay_detects_*`) | **yes** (replay-side locked) | **integrate** locked leg |

### 1.3 Execution rules per decision

- **integrate**: wire into the VeridianOS workspace such that it can be executed from the in-tree `cargo test` (the locked leg of VFS-I011/VFS-I015).
- **adapt**: bring the unlocked test into the VeridianOS workspace but only after the necessary substrate (e.g., `veridian-vfs-model` re-anchor or capability path) exists.
- **reference**: keep the contract and test in `INVENTORY-SANDBOX.md` for traceability; do not port yet.
- **blocked**: do not move this contract out of `RISKS-AND-BLOCKERS.md` until the recorded blocker is unblocked.
- **not_started**: keep recorded; do not invent tests or symbols.

---

## 2. Canonical Sandbox — non-VFS contracts

### 2.1 Trace + state-machine contracts

| Contract | Test (verified at `e2cf830`) | In `LOCKED_TESTS.sha256`? | Gate-fail criterion | Decision |
|---|---|---|---|---|
| Two-run equality on `StateMachineRunner` | `test_determinism` (`tests/determinism.rs`) | no (V7.3R7 doesn't deterministic-lock) | two-run equality violation | integrate (V2) |
| Replay equality via digest | `generated_trace_replays`, `valid_trace`, `replay_rejects_unknown_digest_algorithm`, `replay_detects_*` family in `tests/replay.rs` | **yes** (`tests/replay.rs` locked) | post-replay digest ≠ pre-trace digest; or `replay_rejects_unknown_digest_algorithm` rejects invalid algorithms | integrate (V2, locked leg) |
| Fault point causes rollback to pre-fault snapshot | `setup_fault_base`, `fault_after_reservation_rolls_back`, `fault_after_target_insert_rolls_back`, `fault_after_move_source_mutation_rolls_back`, `after_commit_fault_vs_baseline`, `fault_controller_disabled_matches_normal_wrong_pid_real_did` in `tests/fault_rollback.rs` | **yes** (`tests/fault_rollback.rs` locked) | post-fault snapshot not equal pre-fault | integrate (V2, locked leg) |
| Shrinking reaches the canonical minimal witness | `test_shrinking`, `strict_real_shrink_replay` in `tests/shrinking.rs` | **yes** (`tests/shrinking.rs` locked) | min-length not reached | integrate (V2, locked leg) |
| Adversarial scenario defect detection | `check_defect`, `test_adversarial_wrong_error`, `test_adversarial_source_removal_too_early`, `test_adversarial_target_activation_too_early`, `test_adversarial_rights_escalation`, `test_adversarial_leaked_delivery`, `reference_detects_snapshot_only_defect` in `tests/adversarial.rs` | no | no violation when expected | integrate (V2) |

### 2.2 Locked-tests manifest contract (immutable upstream provenance)

The authoritative `LOCKED_TESTS.sha256` at `e2cf830` is a constraint surface, not
a behaviour contract in itself.

| Anchor | State |
|---|---|
| Source path | `LOCKED_TESTS.sha256` |
| Cumulative file SHA-256 | `55517085ed9e4ff06f0e1eda41b48c38e07ab682f4cd75e803d2215aa5a1aeac` |
| Format | UTF-8 BOM (`\xef\xbb\xbf`) on line 1 only; subsequent lines have no BOM; single-space separator between path and hash |
| Locked files (exactly three) | `tests/replay.rs`, `tests/shrinking.rs`, `tests/fault_rollback.rs` |
| Unlocked among the six root integration tests | `tests/adversarial.rs`, `tests/determinism.rs`, `tests/vfs_properties.rs` |
| **Reason for the three-versus-six split** | **The authoritative source does not state the reason for the three-versus-six split.** V0 did not invent a hypothesis. |
| Immutability | The upstream `LOCKED_TESTS.sha256` remains an immutable, commit-pinned provenance reference at `e2cf830`. VOS may create separate adapted-source hash manifests; these never replace or impersonate the upstream manifest. |

---

## 3. Reference contracts — V8-adapter-sdk (reference-only)

These are **informational**. Every entry below is blocked at least once. None are imported into the V0.R2 audit; their introducing commits and the 9 attributes live in `INVENTORY-SANDBOX.md §5`. They are not counted in the canonical contract total of §1 below.

---

## 4. VeridianOS contracts (target side)

The VeridianOS target carries its own ring0/kernel/boot/contract set;
the canonical V7.3R7 contracts above are mapped to them where possible.

### 4.1 Kernel invariants (`docs/ring0/KERNEL_INVARIANTS.md`)

| Area | Pre-existing contract | Status in master | Integration with Sandbox contract | Decision |
|---|---|---|---|---|
| CAP | Capability derivation / endpoint authorization | proven host-side in `kernel/tests/r01a-host` | maps to VFS-I007 | reference until source-audit gate clears (V1) |
| IPC | Endpoint / channel invariants | partly proven (host-side only) | new IPC adapter layer required | reference until source-audit |
| SCHED | Scheduling invariants | partly proven | no direct Sandbox contract yet; placeholder | reference until source-audit |
| MM | Page-table reclaim, generation-safe handles | pending — not yet proven | maps to VFS-I012 (Blocked) | blocked |
| VIRT | Hypervisor invariants | partly proven | no direct Sandbox contract | reference until source-audit |
| DMA | DMA invariants | partly proven | no direct Sandbox contract | reference until source-audit |

### 4.2 Ring0 contracts (`docs/ring0/`)

The 6 named ring0 contracts reproduced from the working tree at `c63927e`:
`ABI_POLICY.md`, `R0_1C_2_SMP_OWNERSHIP_CONTRACT.md`,
`R0_1D_TLB_SHOOTDOWN_CONTRACT.md`, `R0_2B_I3A_KVM_EXTERNAL_VALIDATION.md`,
`R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_CONTRACT.md`, and
`R0_2B_I3B_ENTRY_GATE_REVIEW.md` (status `REJECTED — NOT STARTED`).
None of these are touched by the validation integration.

---

## 5. Counts (V0.R2 — exact, total = 33)

| Group | Count |
|---|---|
| Sandbox canonical VFS invariants (VFS-I001..VFS-I015) | **15** |
| Sandbox trace + state-machine contracts (§2.1) | **5** |
| Manifest contract (§2.2) | **1** (treated as a single contract due to its role as canonical-locked surface) |
| V8 reference contracts | **0** (counted separately as informational/reference only) |
| **Sandbox canonical total (§1 + §2)** | **21** (= 15 + 5 + 1) |
| VeridianOS kernel areas covered (CAP/IPC/SCHED/MM/VIRT/DMA) | **6** |
| Ring0 named contracts (linked from §4.2) | **6** |
| **Total named catalog entries** | **33** (= 21 sandbox canonical + 6 VeridianOS kernel invariant areas + 6 ring0 named contracts) |

Decomposition (exact, reproducible):

```
15 (VFS-I) + 6 (trace/state/manifest) + 6 (VOS kernel) + 6 (ring0) = 33
```

No `≥`, no `approximately`, no `likely present`, no `and others` patterns
remain. The V0.R1 total of `27` (= 15 + 6 + 6) is replaced by the V0.R2
total of `33` (= 15 + 6 + 6 + 6).