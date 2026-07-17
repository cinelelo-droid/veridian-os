# R0.2B-ILD — Legacy Bootstrap Deadline Observation Contract

Status: **IMPLEMENTED (pending Codex review)**

## Scope

Corrects the historical post-INIT poll observer used when
`r02b-i3a-bootstrap-deadline` is **absent**. This phase does **not** introduce
TSC, HPET, ACPI PM Timer, PIT, LAPIC timer, scheduler ticks, IRQ sleep, or any
I.3A / I.3A-F clock selection.

Exact historical feature sets (no composition with I.3A/F):

| Profile | Exact feature | SMP | APs / mask |
| --- | --- | ---: | --- |
| I.2 | `r02b-i2-bootstrap-slot` | 4 | 3 / `0xf` |
| I.1 | `r02b-i1-logical-topology` | 4 | 3 / `0xf` |
| R0.2A.1 | `r02a1-topology-reconcile` | 1 / 2 / 4 | 0/`0x1`, 1/`0x3`, 3/`0xf` |

## Root cause

`LegacyBootstrapDeadline` was a pure saturating poll counter (`100_000`) with no
progress awareness. On slow WSL/KVM hosts the AP legally advanced through
`TrampolineEntered` → `RustEntered` → `PerCpuInitialized` → `SchedulerReady` →
`Online` (or the A.1 ready path) while the BSP burned the entire budget on a
single long stage. The BSP then classified a terminal timeout, called
`fail_terminal`, and raced the AP’s late `Online` / ready publication →
`WrongState`.

This is **not** MissingFrequency, CPUID, HPET, or an I.3A-F defect.

Timeline (pre-corrective):

```text
attempt published → INIT → SIPI → BSP wait
→ AP TrampolineEntered → RustEntered → SchedulerReady → OnlinePublished
→ BSP budget exhausted → timeout classification → late observation / WrongState
```

Race window: **budget exhausted while legitimate AP progress was ongoing**,
often between the last no-progress poll and the terminal decision, with Online
arriving after `fail_terminal`.

## Correction (A + B)

### Budget

```text
LEGACY_POLL_BUDGET = 100_000
```

The budget is a count of **observations without monotonic progress**, not wall
time. The base value is unchanged. Each observation unit is `spin_loop` plus one
legacy ISA POST-port (`out 0x80`) delay — the same primitive already used by
`delay_us` on the historical INIT/SIPI path — so the count retains non-zero host
cost on modern KVM without introducing TSC/HPET/PIT/PM as a deadline source.

### A — mandatory final Acquire

When the budget reaches zero the observer performs **exactly one** final
Acquire load of the authoritative publication (`ApBootstrapControl::state()`
Acquire, or `AP_BOOT_READY` SeqCst which is stronger than Acquire). It does not
reuse a cached snapshot. Classification uses the same model as normal polls.

### B — finite progress renewal

On a strict legal monotonic advance (`new_stage > last_observed_stage`):

1. update `last_observed_stage`;
2. restore budget to the base value once;
3. increment `progress_renewals`;
4. continue.

No renewal on equal state, oscillation, regression, invalid values, or pure log
markers. Maximum renewals are bounded by the number of legal intermediate
stages (`LEGAL_PROGRESS_STAGES_BEFORE_ONLINE = 4` for the I.2 slot chain;
`LEGAL_A1_PROGRESS_STAGES = 7` for A.1 stage atomics on the ready path).

### Success

- I.2: only `ApBootstrapState::Online` (raw 9). `OnlinePublished` is an A.1
  diagnostic stage, **not** I.2 Online. Quarantined/Failed are terminal failure.
- Pre-I.2: only `AP_BOOT_READY == true`. A.1 stage progress may renew the
  budget but never substitutes for ready.

### Timeout semantics (must remain terminal)

An AP that never advances, stalls before Online/ready for the full budget after
the last progress credit, regresses, or publishes invalid state still times out.
Real timeouts are not converted into success.

## Ordering

- AP slot stores: `Release` CAS in `advance_ap` / ready `SeqCst` store.
- BSP observations: `Acquire` via `state()`; ready path `SeqCst` load.
- Final observation is a fresh load, establishing happens-before with the AP’s
  Release publication when Online/ready is set.

## Module surface

- `kernel/src/arch/x86_64/legacy_bootstrap_deadline.rs` — pure model.
- `kernel/src/arch/x86_64/smp.rs` — legacy wait loops only (cfg without I.3A).
- Host tests in `kernel/tests/r01a-host`.
- `tools/verify-r02b-ild-log.sh`, `tools/test-verify-r02b-ild-log.sh`,
  `tools/run-r02b-ild-kvm.sh`.

Forbidden: changes to `bootstrap_deadline.rs`, calibration, HPET/PM timer, slot
state machine, trampoline, INIT/SIPI ICR, scheduler, `Cargo.lock`.

## Runtime markers (`[R02BILD]`)

Emitted only on the legacy path (`not(r02b-i3a-bootstrap-deadline)`):

- `legacy wait entered target=... budget=...`
- `AP progress observed from=... to=... renewal=... budget=...`
- `final Acquire observation target=... observed=...`
- `target observed at final Acquire`
- `legacy wait passed target=...`
- `legacy timeout target=... last_stage=... renewals=...`
- `wrong state target=... previous=... observed=...`
- `corrective protocol passed`

Markers are not synchronization.

## Separation from I.3A-F

I.3A-F remains CLOSED and green on its own matrix. Historical ILD runs must not
enable `r02b-i3a-bootstrap-deadline` or `r02b-i3af-hpet-tsc-calibration`. The
ILD verifier rejects I.3A/I.3A-F markers in historical logs.

## Authorization of I.3B

I.3B stays NOT STARTED until this independent close-out is accepted and I.3A-F
remains green on its accepted matrix.

## Host / fault model coverage

Injectable small budgets prove: first/last/final-window Online, no-progress
timeout, zero budget reject, monotonic renewals, repeated/regression/oscillation
rejection, finite renewal cap, stall-before each stage, final-window success,
Release/Acquire final freshness, and ready-path progress/timeout.
