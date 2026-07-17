# R0.2B-I.LD - legacy bootstrap deadline observation corrective

Status: **SUPERSEDED — do not implement this proposal**

This exploratory A+B observer proposal is superseded by the architecture
decision in `R0_2B_ILD_LEGACY_RUNTIME_POLICY_HANDOFF.md`. Its poll budget is
not a temporal source; final Acquire and progress renewal do not solve delayed
vCPU versus stopped-AP ambiguity. Do not implement any recommendation below,
reuse `bd1a903`, add port-I/O pacing, or increase the poll count.

## Placement and scope

I.LD is a separate corrective phase after the closed R0.2B-I.3A-F and before
any authorization of I.3B. It repairs only the historical post-INIT observer
used when `r02b-i3a-bootstrap-deadline` is absent. It is not a timing-source,
calibration, HPET, PM Timer, or PIT phase.

The exact historical runtime matrix is:

| Profile | Exact feature | SMP | APs / mask |
| --- | --- | ---: | --- |
| I.2 | `r02b-i2-bootstrap-slot` | 4 | 3 / `0xf` |
| I.1 | `r02b-i1-logical-topology` | 4 | 3 / `0xf` |
| R0.2A.1 | `r02a1-topology-reconcile` | 1 | 0 / `0x1` |
| R0.2A.1 | `r02a1-topology-reconcile` | 2 | 1 / `0x3` |
| R0.2A.1 | `r02a1-topology-reconcile` | 4 | 3 / `0xf` |

Every row excludes `r02b-i3a-bootstrap-deadline` and
`r02b-i3af-hpet-tsc-calibration`. Run every row three times. A composed feature
set is evidence for neither this phase nor the historical profile.

## What the current code proves

`kernel/src/arch/x86_64/smp.rs` constructs
`LegacyBootstrapDeadline::new(100_000)` after the second SIPI. For I.2 it
Acquire-loads `AP_BOOTSTRAP_CONTROL.state()` until it is `Online` or the budget
is exhausted; `wait_once()` is `spin_loop` plus saturating decrement. It then
does another state check and, if it is still non-Online with zero remaining,
calls `AP_BOOTSTRAP_CONTROL.fail_terminal(1)` and panics. Non-I.2 profiles use
the same facade with `AP_BOOT_READY` and SeqCst loads.

The WSL/KVM legacy logs show `InitSent`, `SipiSent`, Rust entry, and
`SchedulerReady`, followed by `[SMP] ERROR: Timeout booting AP Core 1!`, then
R0.2A.1 `OnlinePublished`. They do not contain `MissingFrequency`, bootstrap
clock-unavailable, HPET, PM Timer, or calibration markers. The first divergent
marker is therefore the legacy BSP timeout before the AP's Online publication.

Feature graph audit: `r02a1-topology-reconcile` ->
`r02b-i1-logical-topology` -> `r02b-i2-bootstrap-slot` ->
`r02b-i3a-bootstrap-deadline`; `r02b-i3af-hpet-tsc-calibration` adds both I.3A
and F.0E. The exact legacy profiles do not call `select_bootstrap_clock`; they
send their historical INIT/SIPI sequence without a `BootstrapClock` by design.
I.3A-F, in contrast, selects a clock before its first INIT. I.3A-F is thus not
a clock-provider-only add-on for historical regression proof.

The first available checkpoint containing `LegacyBootstrapDeadline` is
`fe95c025`; it is unchanged through `b0ec699..15c4483`. Earlier attribution is
not possible from the squashed checkpoint history.

## Existing BSP/AP timeline and ordering

The BSP freezes topology when enabled, builds the serial payload, and
Release-publishes payload/epoch before `Published -> InitSent`; it sends INIT,
then the two historical SIPIs, then observes completion. The AP
Acquire-observes the payload/epoch and performs the sole legal Release CAS
chain `SipiSent -> TrampolineEntered -> RustEntered -> PerCpuInitialized ->
SchedulerReady -> Online`. `ApBootstrapControl::state()` is an Acquire load;
`observed_epoch` is Release-published and Acquire-checked before the BSP's
success acknowledgement.

For A.1, `r02a1_publish_scheduler_ready` Release-updates READY and ONLINE
masks after its scheduler-ready stage, and `r02a1_masks()` uses Acquire loads.
Those masks remain diagnostics/reconciliation evidence; they are not a second
completion authority for the I.2 slot.

## Permitted files and symbols

May change only after model approval:

- `kernel/src/arch/x86_64/smp.rs`: `LegacyBootstrapDeadline`, a named legacy
  budget/renewal constant, the two legacy wait loops in `boot_aps`, and
  diagnostics confined to that observer;
- `kernel/tests/r01a-host/src/lib.rs`: pure legacy-observer model tests;
- `tools/verify-r02bi2-log.ps1`, `tools/verify-r02a1-log.ps1`, plus one new
  narrowly named legacy verifier if necessary;
- `kernel/Cargo.toml` only for a dedicated legacy-deadline fault feature that
  depends on no I.3A/F.0/F.0W/F.0E/I.3A-F feature;
- this handoff and roadmap/inventory/policy documentation.

Do not change:

- `bootstrap_deadline.rs`, `pre_if_hpet.rs`, `pre_if_pm_timer.rs`, ACPI HPET or
  FADT parsing, PIT/timer code, or any I.3A-F state machine;
- `bootstrap_slot.rs` state enum, payload, slots, epochs, state transitions,
  CAS orderings, `fail_terminal`, or the success epoch check;
- `smp_bootstrap_model.rs` `LogicalCpuId`, topology/APIC mapping, and topology
  epoch rules;
- trampoline assembly, INIT/SIPI ICR values/order, scheduler/TLB setup,
  R0.2A.1 barrier/masks, interrupt enable ordering, or unrelated faults.

No MMIO, HPET, PM Timer, PIT, TSC, IRQ, scheduler sleep, feature composition,
slot write, epoch write, AP retry, re-INIT/SIPI, or clock selection is allowed.

## Candidate mechanisms and decision gate

Evaluate the following in a pure model before editing runtime code.

1. **A - mandatory final Acquire.** After budget exhaustion, do exactly one
   final `AP_BOOTSTRAP_CONTROL.state()` Acquire observation. `Online` wins over
   terminal classification and proceeds through the unchanged epoch check.
2. **B - bounded progress-sensitive renewal.** Retain a finite initial budget
   and finite total cap. Renew only after an Acquire-observed strict legal
   advance of the authoritative slot state; never renew on a repeated state,
   A.1 marker, diagnostic flag, or unrelated event.
3. **C - fixed increase only.** Rejected as a sole fix: it only shifts a
   scheduler-dependent count and proves neither final observation nor progress.
4. **D - old-contract mechanism.** Admissible only if it is demonstrably this
   same legacy observer and preserves the stated ordering; importing
   `BootstrapClock` is prohibited.
5. **E - actual transition/ordering bug.** If the final Acquire remains
   non-Online or a legal transition fails, stop I.LD and create a separate
   state-machine corrective. Do not broaden this phase.

Recommended contract: **A plus B**, with A mandatory. B may be implemented
only with an explicit checked renewal cap, one credit per strict forward stage,
and a terminal no-progress proof. C alone is forbidden.

## Required observer state machine

Model `Waiting { remaining, renewals_left, last_observed }` and terminal
`Completed`, `TimedOut`, `InvalidObservation` results:

1. Acquire-observe the authoritative state.
2. Return `Completed` only for `Online`.
3. For one strict legal advance, consume at most one renewal credit and restore
   no more than the named bounded budget.
4. `spin_loop`, decrement the active finite budget, repeat.
5. On exhaustion, make exactly one final Acquire observation. Online succeeds;
   otherwise terminal classification follows the existing policy.

No retry after terminal timeout, no re-enable, no second bootstrap attempt, no
slot reset, no unbounded renewal, and no synthetic state advance are allowed.
Invalid/non-monotonic observations cannot renew.

## Host models and fault tests

Add deterministic host tests for Online before first poll, Online within the
base budget, Online on the final Acquire, Online after the exhausted loop but
before final Acquire, no progress terminal, repeated state/no renewal, each
strict legal stage advance, renewal-cap exhaustion, backwards/invalid state/no
renewal, and stale epoch retaining the existing terminal path. Exercise the
exact `100_000` baseline and checked budget arithmetic; the count must never be
presented as physical time.

A dedicated legacy fault may delay Online after `SchedulerReady`. It must prove
both the final-Acquire success and bounded no-progress terminal paths. Existing
I.2 stale-epoch, APIC-mismatch, invalid-version, and timeout fixtures remain
unchanged. Do not use I.3A post-INIT faults as I.LD proof.

## Runtime markers and verifiers

The I.2 verifier must retain exact counts for payload validated, attempt
published, integral CR3 validated, identity/epoch validated, scheduler-ready
published, online acknowledged, and protocol passed. I.1 must retain frozen
topology and logical/APIC identity markers. A.1 must retain observe-before-SMP,
stage, barrier, mapping, reconciliation, and exact selected/ready/online masks.
All reject panic, legacy timeout, quarantine, wrong state, duplicate IDs, and
mismatched AP counts.

Add a legacy-deadline marker containing final Acquire result and, if B is used,
stage/renewal count/cap. The verifier must reject every `[R02BI3A]`,
`[R02BI3AF]`, `hpet-calibrated`, HPET restore, PM Timer, or clock-selected
marker. Their presence proves a forbidden modern composition. It must also
prove no historical INIT/SIPI or slot/epoch marker changed syntax or order.

## Evidence and closure

For each run store environment, exact feature list, QEMU command, raw log,
verifier output, manifest, hashes, Git `Cargo.lock` blob and SHA-1, and a
summary. Include before/after first divergent marker, AP count/mask, final
Acquire state, renewal count/cap, and an explicit no-I.3A-F certification.

I.LD closes only with clean diff and canonical `Cargo.lock`, pure-model tests,
exact-feature builds, all five matrix rows three times, both final-Acquire and
bounded-no-progress fault evidence, exact verifier output, and differential
logs. The closed I.3A-F host/KVM matrix must remain green unchanged. I.3B stays
NOT STARTED until this independent close-out is accepted.
