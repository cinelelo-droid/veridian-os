# R0.2B-I.3B entry-gate review

Status: **REJECTED — I.3B remains NOT STARTED**

This is a gate review only. It neither implements nor authorizes I.3B.

## 1. Baseline

`master` at `0de6d3662516b08ec188c3b001cf8f6c4222effe`; `Cargo.lock` Git
blob is `5149b7970df5edac241e01e4471823c911858c56` and raw SHA-1 is
`d291d35ef35e085433ab5c6cdf1d147ab817bc6f`. The pre-existing modified
`.cargo/config.toml` and untracked F.0E handoff were preserved.

## 2. Documentation status reconciliation

```text
R0.2B-I.3A-F: CLOSED
R0.2B-I.3A: CLOSED via I.3A-F on this backend
I.3A CPUID-only: BLOCKED-EXTERNAL on this backend
R0.2B-I.LC: CLOSED
R0.2B-I.LD.2: ARCHITECTURE CLOSED
R0.2B-I.3B: NOT STARTED
```

I.1 and I.2 are closed in the modern MADT/SMP path. Exact historical I.1/I.2
profiles are validation-only under I.LD.2. A.1 historical `-smp 4` is
`VALIDATION-ENVIRONMENT-LIMITATION`, not Success and not a production blocker.
The policy still prohibits silent composition, `bd1a903`, `out 0x80`, and
poll-count increases.

## 3. Production feature graph

```text
r02b-i3af-hpet-tsc-calibration
  -> r02b-i3a-bootstrap-deadline
     -> r02b-i2-bootstrap-slot
        -> r02b-i1-logical-topology
           -> r02a1-topology-reconcile -> r02a-madt-shadow -> acpi
  -> r02b-i3af0e-hpet-temp-enable
     -> r02b-i3af0-hpet -> acpi
     -> r02b-i3af0w-pm-timer -> acpi
```

This root supplies selected MADT topology, `LogicalCpuId`, slot/epoch,
full-width payload, architectural deadlines, and calibrated invariant TSC. It
selects the clock before an attempt and restores HPET before INIT.

The current implementation intentionally retains I.1 compatibility debt. In
`smp.rs`, the I.1 branch computes `legacy_boot_cpu_count` and materializes a dense
`for cpu_id in 1..legacy_boot_cpu_count` list. APIC identity is only resolved
from `FrozenCpuTopology` later at the payload/ICR boundary. Therefore the
modern path retains fixed logical targets `1,2,3`; I.LC does not affect it
because I.LC is cfg-limited to A.1-only builds. This is the central intended
implementation scope of I.3B, not an I.3B entry prerequisite and not a reason
to create a separate target-list phase.

## 4. I.3A-F representative matrix

Artifacts were placed under `C:\Users\leo1l\AppData\Local\Temp\veridian-i3b-gate-*`.

| SMP | Result |
| ---: | --- |
| 1 | PASS: verifier reports `aps=0`, `mask=0x1`; HPET calibration and restore before INIT pass. |
| 2 | FAIL twice: timeout at `PerCpuInitialized` after 250 ms; AP later emits `OnlinePublished`. |
| 4 | FAIL: the same first divergence occurs for AP 1. |

The two `-smp 2` logs are preserved as `r02bi3af-smp2-flake1.log` and
`r02bi3af-smp2.log`. This is reproducible, not an isolated flake. The 250 ms
deadline was not changed.

## 5. Pre/post-INIT faults

`r02b-i3af-calibration-unstable` passes: verified restore, BSP-only, zero AP
attempt, INIT, and SIPI. The combined `timeout-before-online` run was not
credited: it later emits Online and the verifier's broad `stage=Online` search
accepts that late marker. It is insufficient to prove zero late Online or zero
slot reuse.

## 6–8. Production regressions

R0.1C.2, R0.1D normal, R0.1D timeout, and R0.1E were each executed as a
current-tip `-smp 4` composition with I.3A-F. None is credited: each stops at
the same production bootstrap timeout on AP 1 before reaching its fixture
markers. Historical evidence is not substituted for these current production
executions.

## 9. I.LC interaction

I.LC affects only the A.1-only cfg branch; it does not alter frozen topology,
modern slot/epoch behavior, modern INIT/SIPI ordering, or I.1/I.2/I.3A-F.
The current-tip A.1 `-smp 1` runner and verifier passed with zero selected AP
targets and zero AP attempts.

## 10. Cargo.lock/artifacts

The lock remains canonical; no cached lock diff exists; `git diff --check` is
clean. No functional source code was changed.

## 11. I.3B gate decision

**B — R0.2B-I.3B remains blocked.**

| Field | Finding |
| --- | --- |
| Profile | Modern I.3A-F, `-smp 2` twice and `-smp 4` |
| First divergent marker | `bootstrap timeout classified ... stage=PerCpuInitialized ... deadline_us=250000` |
| Classification | Reproducible production bootstrap timeout, not an I.LD historical timeout. |
| Actual blocker | Reproducible modern I.3A-F post-INIT timeout and insufficient late-Online containment evidence. |
| Corrective prerequisite | Close I.3A-R with stable production I.3A-F/fault matrix. Do not increase 250 ms to mask this result. |

## 12. I.3B handoff

No I.3B handoff was created because decision A was not reached. A future review
must pass I.3A-R: I.3A-F `-smp 1/2/4`, strict no-late-Online post-INIT faults,
and R0.1C.2/R0.1D/R0.1E production runs. The frozen-topology target list then
becomes the implementation objective of I.3B rather than a pre-entry gate.
