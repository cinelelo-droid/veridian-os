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

## Verdict path

`F.0E APPROVED` only after host + KVM success matrix; then I.3A-F may be reviewed.
I.3B remains blocked.
