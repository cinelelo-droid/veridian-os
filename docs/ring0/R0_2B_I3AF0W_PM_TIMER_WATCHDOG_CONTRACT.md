# R0.2B-I.3A-F.0W — ACPI PM Timer pre-IF watchdog

Status: **implemented in isolated branch `r02bi3af0w-pm-timer`**

Authority: `R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_HANDOFF.md`  
Decision: **D — separate prerequisite F.0W before any HPET temporary enable (F.0E).**

## Goal

Provide an independent, **read-only** time base usable as a pre-IF watchdog for
the future F.0E HPET temporary-enable transaction. F.0W:

- never enables or writes HPET
- never writes the PM Timer
- never reprograms PIT / port `0x61`
- never uses TSC, LAPIC, scheduler ticks, or IF as the watchdog
- never arms INIT/SIPI or AP slots

## Frequency

```text
ACPI_PM_TIMER_FREQUENCY_HZ = 3_579_545
```

Architectural constant from the ACPI Power Management Timer specification
(3.579545 MHz). Integer only; no floats.

## FADT parsing (`kernel/src/acpi/fadt.rs`)

Signature `FACP`. Validates length/checksum/revision, then selects:

1. `X_PM_TMR_BLK` when present and valid  
2. else legacy `PM_TMR_BLK`  
3. both present ⇒ consistency check; conflict ⇒ typed error  

Address spaces accepted: **SystemIO**, **SystemMemory** only.

Width from FADT Flags `TMR_VAL_EXT` (bit 8): 32-bit if set, else 24-bit.
Explicit GAS bit_width must agree when non-zero.

## Access

| Space | Access |
| --- | --- |
| SystemIO | `inl` 32-bit read on validated port ≤ `u16` |
| SystemMemory | narrow DIRECT_MAP pages, NX/supervisor/UC+WT, volatile read |

No stores. Mapping reuses the F.0 narrow MMIO helper (writable PTE flag is
mapper API limitation only).

## Deadlines and wrap

- Mask: `0x00FF_FFFF` (24) or `0xFFFF_FFFF` (32)  
- Modular `elapsed_ticks`  
- Max safe deadline: half modulus − 1 (avoids ambiguity)  
- Zero ticks / over-max / conversion overflow ⇒ error  

After progress is observed, **normative** waits use PM Timer tick deltas only.

## Liveness

F.0W has no second independent clock. Preflight uses a **diagnostic** ordered
read budget solely to reject obvious stalls. That budget is **not** a hardware
deadline. External QEMU timeouts protect the runner only.

If the PM Timer never advances under real MMIO/I/O reads:

```text
F.0W BLOCKED — pm-stalled
```

## State machine

```text
Uninitialized → FadtDiscovered → FadtValidated → TimerDescriptorFrozen
  → AccessPrepared → WidthValidated → FrequencyEstablished
  → ProgressObserved → WatchdogReady

any failure → PreInitRejected (terminal)
```

## Fault features

`r02b-i3af0w-pm-timer` plus:
`fadt-absent`, `fadt-invalid`, `pm-address-invalid`, `pm-unsupported-space`,
`pm-map-failed`, `pm-stalled`, `pm-width-invalid`, `pm-conflict`.

Each must show: zero HPET writes, zero INIT/SIPI, zero AP slot/Online, BSP-only.

## Markers

```text
[R02BI3AF0W] FADT validated
[R02BI3AF0W] PM timer descriptor validated …
[R02BI3AF0W] PM timer access prepared
[R02BI3AF0W] PM timer width validated
[R02BI3AF0W] PM timer progress observed
[R02BI3AF0W] PM timer watchdog ready …
[R02BI3AF0W] prerequisite protocol passed
[R02BI3AF0W] watchdog rejected reason=…
[R02BI3AF0W] BSP-only before INIT
```

## Authorization of F.0E

F.0E may begin only after:

```text
F.0W APPROVED — F.0E may begin after Codex review
```

and after a clean F.0 integration. F.0E is not implemented in this phase.

## Relation to F.0

F.0 remains blocked on this QEMU profile by `hpet-disabled`. F.0W does not
attempt to clear that blocker; it only supplies the watchdog required before
any temporary HPET enable transaction.
