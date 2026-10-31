# R0.2B-I.3A-F.0E — HPET temporary enable ownership

Status: **implemented** (feature `r02b-i3af0e-hpet-temp-enable`)

Authority: handoff `R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_HANDOFF.md` (Codex authorized).

## Goal

BSP-only, pre-IF, pre-INIT transaction that:

1. Snapshots General Configuration (`0x10`)
2. Requires `ENABLE_CNF=0`, `LEG_RT_CNF=0`, all timers `TN_INT_ENB_CNF=0`
3. Requires F.0W `WatchdogReady`
4. Writes exactly `config_before | ENABLE_CNF`
5. Readback-equals enable value
6. Observes HPET main-counter progress under a **PM Timer tick deadline**
7. Writes exactly `config_before`
8. Readback-equals snapshot → `Restored`

No TSC frequency is published. At most two HPET stores, both to offset `0x10`.

## Central restore helper

After the first enable store (`EnableWritten`), every failure and the success
restore path must go through a single helper (`restore_once_and_verify` /
`f0e_restore_once` / host `restore_once_on_fake`):

1. confirm enable store already occurred
2. confirm restore not yet attempted
3. write exactly `config_before` at offset `0x10`
4. mark `RestoreWritten`
5. read full offset `0x10`
6. compare bit-for-bit with `config_before`
7. mark `RestoreReadbackPassed` only if equal
8. terminate with zero retries / no second restore / no re-enable

No direct restore store outside that helper. No `Drop` recovery. No INIT/SIPI.

## Terminal states

| Outcome | State | Meaning |
| --- | --- | --- |
| Failure before enable store | `PreInitRejectedNoWrite` | No HPET write performed |
| Failure after enable + restore proven | `PreInitRejectedRestored` | Transaction rejected; HPET restored and verified |
| Failure after enable + restore not proven | `PreInitRejectedRestoreUnproven` | HPET may be altered; restore equality not proven |
| Full success | `Restored` | Enable → progress → restore verified |

`RestoreUnproven` dominates any operational error when restore equality is not
proven. A verified restore after an operational failure is still a pre-INIT
rejection (`PreInitRejectedRestored`), never a phase success (`Restored`).

## Isolation

After success or terminal rejection the F.0E validation profile **halts BSP-only**
and never calls `boot_aps` / INIT / SIPI, isolating from legacy I.2 AP timeouts.

## Watchdog

Termination of the progress wait is determined solely by ACPI PM Timer ticks
(`deadline_after_ticks` / `expired`). `spin_loop` may yield the CPU but does not
define the timeout. Fixed poll counts are non-normative.

## Faults

Feature-gated: watchdog-unavailable, legacy-replacement-active, comparator-enabled,
enable-write-ignored, enable-readback-mismatch, hpet-counter-stalled,
restore-write-ignored, restore-readback-mismatch.

Host models also cover post-enable deadline conversion/creation failures,
`CounterObservation::Backwards`, and second-restore rejection using the same
transaction / restore helper as production.

## Markers

- Success: `HPET restore readback passed` + `temporary enable protocol passed`
- Rejected restored: `HPET restore readback passed` + `transaction rejected after verified restore reason=...` + `BSP-only before INIT` (never `restore unproven`)
- Restore unproven: `restore unproven original_reason=... restore_reason=...` + `BSP-only before INIT`

## Verdict path

`F.0E APPROVED` only after host + KVM success matrix and Codex review of restore
semantics; then I.3A-F may be reviewed. I.3B remains blocked.
