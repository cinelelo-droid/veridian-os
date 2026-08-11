# PLAN.md — R0.2B-I.3B Logical Topology Bootstrap Targets

Status: **COMPLETE (code-level)** — C1-C4 implemented and committed
(ad8789e, c31e5f8, 0170787, aa3a19c); reviewer ultrathink APPROVED (no bugs);
validation 226/226 host invariants, 4/4 profile builds, fmt/scan clean.
Boot-gate execution excluded this session by directive (next session).
Evidence: kernel/logs/r02bi3b/MANIFEST.md; seal ref refs/seals/r02b-i3b-head.
Final C5 commit below records reviewer fixes + PLAN/REVIEW/manifest.
Branch: `r02b-i3b-logical-topology`
Baseline: `552c5e7dcd6f4e88de99d3313360ad5a4e56df1f` (sealed R0.2B-I.3A-R2 evidence bundle)

## 1. Objective

Replace every fixed logical/APIC bootstrap-target assumption in the modern SMP
path with firmware-derived logical identities from the frozen MADT topology,
per the I.3B entry-gate review (`docs/ring0/R0_2B_I3B_ENTRY_GATE_REVIEW.md`,
section 3: *"This is the central intended implementation scope of I.3B"*).

## 2. Mandatory implementation properties (from session scope)

1. Firmware-derived logical identities replace fixed APIC target assumptions.
2. Strict topology-epoch validation on AP bootstrap CAS observation.
3. Rejection of inconsistent MADT CPU entries.
4. Explicit smp=1 semantics: `BspOnly`, `selected_mask=0x1`, zero AP targets.
5. MADT boot-candidate cardinality used during topology freezing.
6. Scheduler/TLB publication ordering contract preserved (R2 commit chain:
   `OnlineAuthorized -> A1EffectsPublished -> TlbEffectsPublished -> OnlineCommitted`).
7. parser -> normalize -> freeze regression coverage (host + inline tests).
8. Host harness path anchors for every new model function.
9. Removal of all fixed `[1,2,3]` / `1..legacy_boot_cpu_count` bootstrap references.
10. No `AP_ONLINE_TIMEOUT` change; no heap allocation in bootstrap paths.

## 3. Forbidden

- No change to `AP_ONLINE_TIMEOUT` / any I.3A deadline.
- No modification of sealed R2 evidence (`552c5e7` tree or `refs/seals/*`).
- No merge into the sealed baseline branch in this session.
- No hardcoded APIC ID arrays; no fake fuzzing; no model-only claims of boot
  gate success (boot-gate execution is explicitly excluded this session).
- No changes to the legacy (non-R2, non-I.1) payload/`observe_ap` contracts.

## 4. Design

### 4.1 Model (kernel/src/arch/x86_64/smp_bootstrap_model.rs) — additive only

- `ModelError::CardinalityMismatch` (new variant).
- `BootstrapTopologyPlan::is_bsp_only()`: selected_count == 1 and
  selected_mask == BSP bit (0x1).
- `FrozenCpuTopology::is_bsp_only()`: same predicate on the frozen value.
- `FrozenCpuTopology::freeze_with_cardinality(plan, cardinality)`:
  plain `freeze` then require `selected_count == min(cardinality, MAX_CPUS)`
  and `cardinality >= 1`; mismatch -> `CardinalityMismatch`.
- `frozen_ap_targets(topology) -> Result<SelectedApTargets, SelectedTargetError>`:
  materializes the AP-target list from the frozen topology's selected mask and
  per-identity firmware APIC IDs (reuses the I.LC `selected_ap_targets` builder;
  unselected slots are sentinel-filled and ignored). smp=1 -> empty target list.
- `ap_cas_topology_epoch_valid(payload_epoch, frozen)`: payload_epoch != 0 &&
  payload_epoch == frozen.epoch().
- `select_bootstrap_topology`: reject any `MadtCpuAvailability::Inconsistent`
  entry up front -> `FallbackBspOnly(InvalidTopology)` (fail-closed).

### 4.2 MADT parser (kernel/src/acpi/madt.rs)

- `MadtError::InconsistentCpuEntry { apic_id }` (new variant).
- `normalize` rejects any CPU entry whose flags classify as `Inconsistent`
  (bits outside `0b11`), fail-closed before selection.
- Inline test: inconsistent flags entry -> `Err(InconsistentCpuEntry)`.

### 4.3 Runtime (kernel/src/arch/x86_64/smp.rs)

- **R2 `boot_aps`**: drop the `legacy_boot_cpu_count` / `legacy_bootstrap_compatibility`
  gate + dense `1..count` list. Materialize `frozen_ap_targets(r02bi1_topology())`.
  Empty list -> explicit smp=1 log (`BspOnly mask=0x1 zero AP targets`) and
  return with zero AP attempts. Boot loop unchanged (payload/ICR already use
  `topology.logical_to_apic`).
- **R2 `ap_start_64_rust`**: before the first AP CAS, require
  `ap_cas_topology_epoch_valid(payload.topology_epoch, frozen_topology)`;
  failure -> existing `r2_ap_late_reject` (no effects).
- **non-R2 `boot_aps`**: I.1 branch converts to `frozen_ap_targets` (same as R2).
  A.1-only branch unchanged (already sparse). Bare branch (no I.1, no A.1):
  fixed `1..4` fallback replaced by explicit BSP-only (no topology source =
  no targets). This is the mandated removal of the last fixed-target reference
  and is fail-closed (documented deviation for pre-I profiles only).

### 4.4 Freeze call site (kernel/src/main.rs)

- `r02bi1_freeze_topology` passes `topology.boot_candidate_count` to
  `freeze_with_cardinality`; logs cardinality, selected mask/count, epoch;
  emits explicit smp=1 `BspOnly` marker; cardinality mismatch -> BSP-only.

## 5. Validation (code-level only; boot gate excluded this session)

1. Host invariant suite `r01a-host-invariants` >= baseline (217/217 at seal).
2. New model + madt tests pass (subset runs by name).
3. `cargo fmt --check` clean on changed files.
4. Forbidden fixed-target scan: grep for `1..legacy_boot_cpu_count`,
   `[1, 2, 3]` bootstrap lists, fixed `(cpu_id, cpu_id)` tuples -> zero hits
   in `smp.rs`.
5. Kernel builds: `r02b-i3ar2-linearizable` and `r02b-i3af-hpet-tsc-calibration`
   profiles compile for `x86_64-unknown-none`.
6. Regression diff vs sealed baseline restricted to the four changed files
   (+ tests/docs/evidence).

## 6. Commit plan (one commit per step)

- C1: model additive changes + host anchors/tests (`smp_bootstrap_model.rs`,
  `kernel/tests/r01a-host/src/lib.rs`).
- C2: MADT inconsistent-entry rejection + inline tests (`madt.rs`).
- C3: runtime target materialization + AP topology-epoch CAS validation
  (`smp.rs`).
- C4: freeze cardinality + smp=1 semantics logging (`main.rs`).
- C5: validation evidence, forbidden-scan record, evidence manifest, REVIEW.md.

## 7. Evidence manifest

`kernel/logs/r02bi3b/MANIFEST.md`: I3B_HEAD, full diff stat, host suite log
+ count, build logs + hashes, fmt result, forbidden-scan result, regression
summary vs `552c5e7`.
