# R0.2B-I.LD.2 — legacy runtime policy disposition

Status: **ARCHITECTURE CLOSED — no runtime implementation authorized**

## Decision

**C — historical profiles cease to be a production gate; retain them as
validation-only profiles.**

This is not an approval to compose `r02b-i3af-hpet-tsc-calibration` into an
old profile, nor an assertion that its exact feature set passed. It is a scope
decision: production time-bound SMP admission is supplied by the accepted
modern I.3A-F path. The historical feature sets continue to exercise their own
state, topology, slot, and reconciliation contracts, but their fixed-poll
observer is not evidence of elapsed time on this backend.

## Established facts

`LegacyBootstrapDeadline::new(100_000)` in
`kernel/src/arch/x86_64/smp.rs` is a spin/poll budget. It performs an Acquire
state observation, `spin_loop`, and a saturating decrement; its final Acquire
plus progress renewal were insufficient to make it temporal. The budget can
be consumed on the BSP while KVM has not yet scheduled the AP. A trace can
therefore show `SchedulerReady`/`OnlinePublished` on the AP immediately after
the BSP already classified timeout. That is exactly what the audited A.1
`-smp 2` and `-smp 4` runs show after their correct selected target and
INIT/SIPI markers.

No CPUID `0x15/0x16` is required or consulted by these exact profiles. The
first divergence is after INIT, not clock selection. I.LC has independently
closed the separate A.1 cardinality defect:

```text
R0.2B-I.LC implementation: CLOSED
A.1 selected-target cardinality: CLOSED
A.1 exact full runtime smp=4: pending I.LD disposition
```

## Options assessed

| Option | Finding | Disposition |
| --- | --- | --- |
| A — independent temporal legacy deadline | A genuine deadline requires a separately owned, universally available pre-INIT clock and new lifecycle/feature proof. F.0W's PM Timer is intentionally scoped to the modern HPET transaction; importing it changes an exact legacy profile. | Valid only as a new prerequisite phase, not I.LD.2. |
| B — no internal legacy timeout | It avoids a false temporal claim but loses deterministic in-kernel stall classification. It cannot be a production safety policy. | Not selected for production. |
| C — validation-only historical profiles | Preserves exact legacy feature sets and their functional checks without claiming that a poll count measures real time. Modern I.3A-F already carries the production temporal contract. | **Selected.** |
| D — cooperative bounded runtime | Without an independently advancing source or external cooperation, a real delayed vCPU and a stopped AP are indistinguishable. Artificial port I/O or larger counts only perturb scheduling. | Rejected. |

## Non-negotiable boundaries

Do not resurrect rejected commit `bd1a903`, add `out 0x80`, increase the
poll count, or treat a poll iteration as a time unit. Do not alter slots,
epochs, APIC/logical identity, INIT/SIPI values or ordering, barriers,
reconciliation masks, scheduler, TLB, HPET, PM Timer, PIT, or the I.3A-F state
machine under this disposition. No legacy profile may silently enable I.3A,
F.0, F.0W, F.0E, or I.3A-F.

## Validation contract

Exact profiles remain exact:

| Profile | Feature set | Required validation |
| --- | --- | --- |
| I.2 | `r02b-i2-bootstrap-slot` | slot/epoch/state-machine host tests and exact KVM markers |
| I.1 | `r02b-i1-logical-topology` | frozen topology and logical/APIC identity checks |
| A.1 | `r02a1-topology-reconcile` | selected masks, I.LC target set, stage/barrier/reconciliation checks |

For a runtime execution, record the raw log, exact features, QEMU command,
backend, host CPU/Hyper-V facts, `Cargo.lock` Git blob and SHA-1, verifier
output, selected/online masks, AP count, first divergent marker, and whether a
process-level runner deadline fired. A legacy run that times out after a legal
AP progression is **VALIDATION-ENVIRONMENT-LIMITATION**, not Success and not a
product temporal proof. A non-temporal functional mismatch (wrong target,
epoch, identity, transition, mask, or IPI ordering) remains a defect.

Use an external QEMU timeout solely to bound the test process. It classifies a
hang for evidence collection; it does not make the kernel's poll budget a
deadline. Existing deterministic host fault models remain useful for state
machine correctness, but cannot prove wall-clock detection of a real stopped
AP in an exact legacy build.

## Production and I.3B gate

Production SMP temporal safety is tested by the modern
`r02b-i3af-hpet-tsc-calibration` path: pre-INIT clock selection, checked
absolute deadlines, post-INIT terminal behavior, and its accepted fault and
KVM matrix. Real stalled APs must continue to be tested there. The legacy
validation rows must never be replaced by composed I.3A-F rows, because a
composition would not prove the historical feature set.

I.LD is therefore **not a blocker by itself for I.3B**. I.3B nevertheless
remains **NOT STARTED / not authorized in this handoff** until the maintainer
explicitly confirms the remaining production regression gate and accepts the
I.3A-F evidence for the intended integration point. This handoff changes no
runtime code and authorizes no I.3B implementation.

## If a future legacy temporal contract is required

Open a new prerequisite phase, rather than modifying I.LD. It must first
select and own an architectural timer independently of I.3A-F, specify
pre-INIT availability and restoration/interrupt effects, use checked elapsed
time arithmetic, retain the existing post-INIT terminal semantics, and prove
real delayed-versus-stalled behavior on hardware or coordinated virtual-time
support. Its matrix must include normal and stalled APs for I.2, I.1, and A.1,
with no I/O pacing and no fixed polling deadline. Until then, no code change is
permitted under I.LD.2.
