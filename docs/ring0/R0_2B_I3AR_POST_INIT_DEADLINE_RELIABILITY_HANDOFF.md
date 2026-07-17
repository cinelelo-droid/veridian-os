# R0.2B-I.3A-R — post-INIT architectural deadline reliability corrective

Status: **IMPLEMENTED — tracing (4cd4569) + Online transaction reorder (this chain)**

## Placement

I.3A-R is a corrective subordinate to I.3A. It is the sole current
prerequisite for reconsidering I.3B; it neither implements I.3B nor changes
the intended I.3B scope.

The modern dense list `1..legacy_boot_cpu_count` is intentional compatibility
debt from I.1. I.3B must later replace it with selected AP entries from
`FrozenCpuTopology`. Do not move that work into I.3A-R. The actual blocker is
the non-green modern post-INIT I.3A-F matrix.

## Evidence and objective

On WSL/Hyper-V/KVM with `-cpu host,migratable=off` and HPET-calibrated
invariant TSC: `smp=1` succeeds; `smp=2` reproducibly times out at
`PerCpuInitialized` after 250 ms and later reports `OnlinePublished`; `smp=4`
has the same first divergence at AP 1. The pre-INIT `calibration-unstable`
fault preserves verified restore and BSP-only behavior. The current
before-Online verifier is unsound because a broad `stage=Online` search can
accept late or unrelated text.

I.3A-R must explain and correct, or prove an external classification for, the
post-INIT behavior without weakening the temporal policy to make this backend
green.

## Fixed invariants

- Select invariant TSC before payload/attempt/INIT; keep CPUID priority and
  I.3A-F calibration unchanged.
- Restore HPET before first INIT. No HPET, PM Timer, PIT write or fixed-poll
  deadline is permitted.
- Preserve serial BSP ownership, one active attempt, I.2 slot/epoch/payload,
  logical/APIC identity, and pre-INIT BSP-only policy.
- Post-INIT failure is terminal: no retry, re-INIT/SIPI, slot reuse, or next AP.
- Keep `LogicalCpuId` as array/mask index and APIC identity at the ICR boundary.
- Do not alter frozen topology, dense target list, ICR target selection,
  INIT/SIPI values/order, or I.LC. Those are outside I.3A-R and belong to I.3B.

## Root-cause questions

### A. Deadline anchoring

Prove the start of every 250 ms stage window: attempt publication, SIPI, entry
to the stage wait, or observation of the preceding stage. Prove each stage has
its own checked deadline rather than an already-consumed budget. Source code
currently calls `deadline_after(duration)` in `wait_for_ap_stage`; runtime
evidence must confirm this ordering.

### B. Wait target

Record requested target, each Acquire-observed slot state, and timeout state.
Establish whether `PerCpuInitialized` is the failed target or stale diagnostic
progress. Later legal states must satisfy an active monotonic target; `Failed`
and `Quarantined` must never satisfy it. Prove each expected transition has one
publisher.

### C. Temporal arithmetic

For every wait record selected `frequency_hz`, `duration_us`, checked ticks,
start/deadline/final TSC, delta, and checked delta-to-microseconds. Host models
must cover overflow, rounding, positive duration becoming zero, bad frequency,
premature expiry, signed/unsigned comparison, and TSC ordering.

### D. Final Acquire race

Audit `last Acquire -> expiry -> AP progress -> terminal publication`. If
evidence requires it, perform exactly one final Acquire before terminal
publication. It may accept a state already satisfying the current target; it
must not renew 250 ms, revive a terminal attempt, or accept progress after
terminal publication.

### E. Late publication containment

Audit slot CAS, epoch validation, ready/online masks, TLB registration,
scheduler admission, and all Online markers after `fail_terminal`. The current
A.1 helper is suspect: it writes ready/online masks and emits
`OnlinePublished` before the AP performs its slot `SchedulerReady -> Online`
CAS. Do not assume that ordering is safe.

After terminal publication there must be no accepted Online, online-mask bit,
scheduler admission, accepted Online marker, slot reuse, or next AP. A late AP
may emit exact `late transition rejected` only after failed terminal/CAS check.

### F. Logging and KVM scheduling

Measure serial logging cost; do not remove evidence silently. Determine whether
the AP ran slowly or was descheduled for over 250 ms. Record KVM, WSL/Hyper-V,
QEMU command, CPU model, `-smp`, host load, repetitions, and concurrent work.
Backend starvation may classify unavailable Success evidence, but cannot relax
the kernel policy without architectural evidence.

## Feature-gated instrumentation

Define a diagnostic-only feature with a fixed-size static trace array, atomic
write index, no heap allocation, no I/O delay, and no synchronization role.
Record logical ID, APIC ID, topology/attempt epoch, event/stage, ordered TSC,
and bounded auxiliary data. Overflow must be recorded, never wrapped.

The BSP records clock selected, attempt published, INIT, both SIPIs, each wait
entry, each new observed state, deadline creation/expiry, final Acquire, and
terminal publication. The AP records trampoline, RustEntered,
PerCpuInitialized, SchedulerReady, attempted Online, accepted Online, and late
rejection. Dump in order only after Success or terminal classification.

## Strict verifier contract

Use exact typed markers and explicit ordering; no partial token, fault text,
expectation string, or `|| true` may satisfy an assertion.

Success requires, in order:

1. `AP transition accepted stage=OnlinePublished`;
2. `online mask updated logical=<id>` after that transition;
3. `AP progress deadline honored stage=Online` after both.

Before-Online fault requires selected clock, restore before INIT, correct
attempt/epoch, exact-stage timeout, and terminal `Failed/Quarantined`. After
terminal line reject accepted Online, online-mask update, scheduler admission,
AP-Online protocol marker, slot reuse, and next AP. A late AP is allowed only
with the exact rejected-transition marker.

Synthetic cases must cover Success; terminal then accepted Online; terminal
then rejected Online; `stage=Online` only in fault text; late mask update;
slot reuse; next AP; duplicate marker; inverted ordering; and partial token.
Every negative fixture must fail the verifier.

## Permitted surface

After approval only:

- `kernel/src/arch/x86_64/smp.rs` for observation, trace calls, terminal and
  AP publication ordering;
- `kernel/src/arch/x86_64/bootstrap_deadline.rs` for checked deadline and trace
  arithmetic;
- `kernel/src/arch/x86_64/bootstrap_slot.rs` only for terminal CAS/rejection;
- host models, I.3A/I.3A-F runners/verifiers, and I.3A-R documentation.

Forbidden: frozen topology target iteration, `legacy_boot_cpu_count`, ICR list,
INIT/SIPI values/order, trampoline/CR3 payload layout, scheduler policy, TLB
protocol, HPET calibration algorithm, PM Timer, PIT, I.LC, `Cargo.lock`,
x2APIC, hotplug, NUMA, and all I.3B implementation.

## Required host tests

- deadline strictly before, at, and after limit; final Acquire finding target,
  intermediate progress, or no progress;
- 250 ms checked conversion, min/max frequency, overflow, and stage anchoring;
- terminal before AP transition; late AP cannot advance slot, mask, scheduler,
  or accepted marker; marker only after accepted transition;
- stale epoch, terminal slot reuse, and next-AP-after-terminal rejection.

## Closure matrix

| Area | Required evidence |
| --- | --- |
| Success | I.3A-F `smp=1 ×3` (`0`, `0x1`), `smp=2 ×3` (`1`, `0x3`), `smp=4 ×3` (`3`, `0xf`), calibrated source, five stable samples, restore-before-INIT, no unexpected timeout/late Online |
| Pre-INIT | `calibration-unstable`: verified restore, BSP-only, zero slot/INIT/SIPI |
| Post-INIT | faults after SIPI, before RustEntered, before Online; strict verifier and zero accepted late Online/reuse/next AP |
| Production | R0.1C.2 `smp=4`; R0.1D normal `smp=4`; R0.1D timeout; R0.1E base boot, each reaches its own markers |
| Compile | host harness, debug/release, I.3A, I.3A-F, I.LC, bringup, VMX, SVM, IOMMU, clean diff, canonical lock |

Preserve every raw failure log, trace, command, environment, and hash; never
discard a pre-retry failure.

## I.3B authorization condition

Only after I.3A-R closes with green Success matrix, strict post-INIT faults,
and production regressions may I.3B be reviewed. Then, and only then, I.3B
implements its central goal: materialize selected AP targets from
`FrozenCpuTopology` and remove `1..legacy_boot_cpu_count` from the modern path.
