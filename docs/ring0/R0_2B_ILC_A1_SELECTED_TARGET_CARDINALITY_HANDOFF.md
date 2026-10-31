# R0.2B-I.LC - A.1 selected-target cardinality corrective

Status: **CLOSED — integrated as `e6862461744715cab081943aabec8375d27933e8`**

## Disposition

This handoff is retained as the implementation record. Codex independently
reproduced the host harness (187/187) and the synthetic verifier (15/15), then
integrated the clean commit. The formal result is:

```text
R0.2B-I.LC implementation: CLOSED
A.1 selected-target cardinality: CLOSED
A.1 exact historical smp=4 runtime: VALIDATION-ENVIRONMENT-LIMITATION under
I.LD.2; not a production blocker
```

## Scope and diagnosis

This phase corrects only the exact `r02a1-topology-reconcile` bootstrap
cardinality. It is independent of R0.2B-I.LD, I.3A, and I.3A-F.

In `kernel/src/arch/x86_64/smp.rs`, `boot_aps` currently selects
`legacy_boot_cpu_count = 4` whenever `r02b-i1-logical-topology` is absent, then
uses `for cpu_id in 1..legacy_boot_cpu_count`. The exact A.1 feature does not
enable I.1, so its valid `-smp 1` selected mask `0x1` still sends INIT/SIPI to
logical target 1, and valid `-smp 2` mask `0x3` subsequently targets 2. The
resulting post-INIT timeout is a nonexistent target, not an I.LD observer
failure.

## Authority decision

The runtime authority for this exact feature is the A.1 configured target
snapshot, not a raw MADT list and not `selected_mask.count_ones()`:

- `main.rs:r02a1_observe_before_smp` normalizes MADT and calls
  `smp::r02a1_configure(&[(LogicalCpuId, apic_id)])` before `boot_aps`.
- `smp.rs:r02a1_configure` Release-publishes `R02A1_SELECTED_MASK` and its
  corresponding `R02A1_APIC_IDS`; `r02a1_masks()` already Acquire-observes the
  mask for reconciliation.
- The phase must add a small immutable/snapshot accessor for the selected
  `(LogicalCpuId, apic_id)` entries, using Acquire loads and rejecting an unset
  APIC sentinel. `FrozenCpuTopology` is not available in A.1-only builds, so
  it cannot be the immediate runtime source.

`BootstrapTopologyPlan`/`FrozenCpuTopology` normally assigns dense logical IDs
in current production normalization, but density is not an iteration license:
`r02a1_configure` can represent a sparse selected mask. Iterate logical values
`1..R02A1_MAX_CPUS`, test the selected bit, then resolve that exact target's
APIC identity. Do not use `1..selected_mask.count_ones()` and do not infer APIC
ID from a population count. This remains correct if a future normalized profile
permits holes.

## Required implementation boundary

May change, after an approved design:

- `kernel/src/arch/x86_64/smp.rs`: an A.1-only selected-target snapshot type
  and accessor, plus the A.1 branch of `boot_aps` that iterates its entries;
- `kernel/src/main.rs` only if publication requires an explicit freeze point;
- `kernel/src/arch/x86_64/smp_bootstrap_model.rs` and
  `kernel/tests/r01a-host/src/lib.rs` for pure selected-target iteration and
  sparse-mask tests;
- A.1 runner/verifier and documentation.

Do not change the A.1 feature set, BSP logical ID 0, MADT normalization policy,
maximum four CPUs, APIC identity mapping, trampoline payload layout, I.2 slots
or epochs, INIT/SIPI values/order, reconciliation stages, masks, I.LD observer,
I.3A/F timing, HPET/PM Timer/PIT, scheduler, TLB, or interrupt ordering.

## Preconditions and ordering

1. `r02a1_configure` completes before the BSP calls `boot_aps`.
2. The snapshot Acquire-loads the selected mask and selected APIC IDs after
   their Release publication; it validates logical 0 as the BSP and omits it
   from AP targets.
3. Each chosen logical target is selected and has exactly one non-sentinel,
   xAPIC-compatible APIC identity before any payload write or INIT.
4. For each selected AP, retain the historical serial sequence: prepare
   resources/payload, then INIT, then two SIPIs, then the existing completion
   and A.1 reconciliation path.
5. No unselected logical CPU can reach payload preparation, INIT, SIPI, an AP
   attempt marker, a timeout, or an online mask bit.

If the snapshot is inconsistent, missing, includes an unselected APIC, lacks
logical 0, or exceeds four CPUs, remain BSP-only before any AP attempt. Do not
fall back to the literal count four.

## Host-model requirements

Add pure tests for selected masks `0x1`, `0x3`, and `0xf`, producing target
lists `[]`, `[1]`, and `[1,2,3]` respectively with their stored APIC IDs. Add a
sparse fixture (for example logical bits 0 and 2) if the model accepts it:
iteration must produce only logical 2, never logical 1. Test missing/sentinel
APIC IDs, duplicated APIC IDs, missing BSP, target capacity, and snapshot
ordering classification. Assert that selected cardinality is metadata only and
cannot determine the iteration range.

## Runtime matrix and verifier

Use only `r02a1-topology-reconcile`; reject I.1, I.2, I.3A, I.3A-F, HPET,
PM Timer, bootstrap-clock, and I.LD markers in the cardinality verifier.

| Run | Repetitions | Required result |
| --- | ---: | --- |
| A.1 `-smp 1` | 3 | zero AP attempts, mask `0x1` |
| A.1 `-smp 2` | 3 | one AP attempt, mask `0x3` |
| A.1 `-smp 4` | 3 | three AP attempts, mask `0xf` |

Require the existing A.1 topology, stage, barrier, mapping, and reconciliation
markers; require exact AP attempt count and selected/ready/online masks. Reject
`[SMP] ERROR: Timeout booting AP Core`, `KERNEL PANIC`, an attempt for an
unselected logical ID, a missing selected AP, and any changed INIT/SIPI marker
order. Include a synthetic sparse-target verifier/model case. For `-smp 1`,
the absence of all AP payload/INIT/SIPI markers is positive proof.

## Closure and evidence

Close I.LC only with host-model evidence, exact build feature audit, each
runtime row above three times, raw logs, verifier output, command lines,
selected-target snapshots, AP attempt counts, masks, hashes, and canonical
`Cargo.lock` verification. The report must prove zero attempt for every
unselected CPU and preserve the A.1 temporal reconciliation contract. I.3B
remains not authorized until I.LD is separately corrected and accepted, I.LC is
closed, I.3A-F remains green, and the required R0.1C.2/R0.1D/R0.1E runtime
regressions are completed.
