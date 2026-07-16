# R0.2B-I.3A-F.0 — HPET prerequisite contract

Status: **implemented in isolated worktree `r02bi3af0-hpet-prereq`**

Decision authority: `R0_2B_I3A_F_PRE_IF_TSC_CALIBRATION_HANDOFF.md`  
Normative decision: **B — calibration requires a separate prerequisite phase.**

## Goal

Create a **safe, read-only HPET calibration source candidate** before any TSC
frequency calibration (I.3A-F). F.0 does **not** compute TSC Hz.

## Path

```text
ACPI XSDT/RSDT
  → locate HPET signature
  → validate table (length, checksum, revision, Event Timer Block ID, GAS)
  → freeze immutable HpetDescriptor
  → map only the F.0 register window (capabilities / config / main counter)
  → read-only capability + config + counter
  → require firmware-enabled main counter
  → observe modular progression (diagnostic-bounded)
  → CandidateReady | PreInitRejected
```

## Immutable non-goals

- No `HpetClock`
- No TSC sampling, rounding, or Hz result
- No PIT
- No HPET writes (config, counter, comparators, IRQ, legacy replacement)
- No INIT/SIPI, slot, epoch, or AP attempt side effects
- Never assume fixed base `0xfed00000`

## Parser (`kernel/src/acpi/hpet.rs`)

Validates:

| Field | Rule |
| --- | --- |
| Signature | `HPET` |
| Length | ≥ 56; equals buffer; no overflow |
| Checksum | ACPI sum == 0 |
| Revision | non-zero |
| Hardware rev / vendor | non-zero |
| Comparator count | from Event Timer Block ID |
| Counter size / legacy cap | recorded from ID bits |
| GAS space | **SystemMemory only** |
| Bit width | 0 / 32 / 64 |
| Bit offset | 0 |
| Access size | 0–4 |
| Address | non-zero, 8-byte aligned, phys-width safe |
| MMIO end | `base + 0xF8` checked |

Rejected spaces: SystemIO, PCI config, EC, SMBus, PCC, other.

The parser never maps or touches hardware.

## Descriptor

`HpetDescriptor` is `Copy`, heap-free, and retains no ACPI table reference after
parse. Geometry helpers compute page start/count with checked arithmetic
(1 page typical; 2 if the 0xF8 window crosses a page boundary).

## MMIO mapping

`mm::map_hpet_mmio_pages` + `pre_if_hpet::map_hpet_mmio`:

1. Receive validated physical address from ACPI only  
2. Map minimal pages at `DIRECT_MAP_OFFSET + phys`  
3. Flags: `PRESENT | WRITABLE | NO_CACHE | WRITE_THROUGH | NO_EXECUTE`  
4. Supervisor-only (`USER` clear)  
5. Explicit `invlpg` before first read  
6. No RAM direct-map expansion, no identity map  

**Writable limitation:** the page-table mapper API currently cannot express
read-only MMIO. F.0 sets `WRITABLE` solely for that API; **no HPET store is
executed**.

## Registers (read-only)

| Offset | Register |
| --- | --- |
| 0x00 | General Capabilities and ID |
| 0x10 | General Configuration |
| 0xF0 | Main Counter Value |

Volatile loads only; bounded offsets; lifetime tied to mapping; `SAFETY`
comments; no mutable MMIO alias.

## Capabilities and config

From capabilities:

- `counter_period_fs` must be non-zero and ≤ `MAX_COUNTER_PERIOD_FS`
- Counter width 32 or 64 bits
- Vendor/revision diagnostic only

From configuration:

- `ENABLE_CNF` must be set by firmware  
- Disabled counter → **reject**  
- F.0 never writes to enable it  

## Liveness contract (honest limits)

F.0 has no independent calibrated time base (that is the purpose of I.3A-F).
Therefore:

1. Modular observation of ordered samples is defined and tested  
   (`Progressed`, `Stalled`, `ValidWrap`, `Backwards` reserved)  
2. Runtime uses a **diagnostic** read budget  
   (`DIAGNOSTIC_OBSERVATION_READ_BUDGET`) only to prevent infinite spin  
3. That budget is **not** a normative hardware deadline and must not be cited
   as architectural liveness proof  
4. Observing progression is sufficient for `CandidateReady`  
5. Persistent stall within the diagnostic bound → `PreInitRejected`  

Future I.3A-F must measure windows in HPET ticks, not fixed poll counts.

## Interface for I.3A-F

```text
HpetCounterSource { counter_period_fs, counter_bits, read_counter }
PreIfHpet { descriptor, mapped_base, capabilities }
FakeHpetCounter  // host tests
```

No TSC fields.

## State machine

```text
Uninitialized
  → TableDiscovered → TableValidated → DescriptorFrozen
  → MmioMapped → CapabilitiesValidated
  → CounterConfiguredByFirmware → CounterObserved → CandidateReady

any failure → PreInitRejected (terminal; no implicit retry)
```

Rules: no skips, no regression, `CandidateReady` requires enabled counter,
mapping failure leaves no usable pointer, descriptor immutable after freeze,
no F.0 state touches AP slots.

## Fault features (non-default)

| Feature | Effect |
| --- | --- |
| `r02b-i3af0-hpet` | Enable F.0 path |
| `…-hpet-absent` | Reject missing |
| `…-hpet-table-invalid` | Reject table |
| `…-hpet-mmio-map-failed` | Reject map |
| `…-hpet-disabled` | Reject disabled counter |
| `…-hpet-counter-stalled` | Reject stall |
| `…-hpet-period-zero` | Reject zero period |

Each fault must show: zero INIT, zero SIPI, zero AP attempt published, zero new
Online, pre-init rejection / BSP-only markers.

## Runtime markers

```text
[R02BI3AF0] HPET table discovered
[R02BI3AF0] HPET descriptor validated
[R02BI3AF0] HPET MMIO mapped
[R02BI3AF0] HPET capabilities validated
[R02BI3AF0] HPET counter observed
[R02BI3AF0] HPET calibration candidate ready …
[R02BI3AF0] HPET prerequisite protocol passed
[R02BI3AF0] HPET prerequisite rejected reason=…
[R02BI3AF0] BSP-only before INIT
```

## Authorization of I.3A-F

I.3A-F may begin only after F.0 reports:

```text
F.0 APPROVED — I.3A-F calibration may begin
```

If the runtime environment rejects HPET (absent, disabled, stalled, map fail),
report:

```text
F.0 BLOCKED — <exact reason>
```

Do not write HPET to force success. Do not implement calibration in F.0.

## KVM WSL evidence (2026-07-16)

Profile: `-accel kvm -cpu host,migratable=off -machine q35` + OVMF, `-smp 1`.

Observed:

| Step | Result |
| --- | --- |
| ACPI HPET table | present (`phys` table @ firmware RSDT entry; base `0xfed00000`) |
| Descriptor | frozen (`vendor=0x8086`, rev=1) |
| MMIO map | success (narrow DIRECT_MAP pages, invlpg) |
| Capabilities | `period_fs=10000000`, `bits=64` |
| Config | `config=0x0`, `ENABLE_CNF=0` |
| Outcome | **`hpet-disabled` → PreInitRejected / BSP-only** |

This is a **valid F.0 rejection**. The hardware is readable; firmware left the main
counter disabled. F.0 must not write ENABLE_CNF to force CandidateReady.

```text
F.0 BLOCKED — hpet-disabled
```

I.3A-F remains unauthorized on this profile until a firmware/QEMU configuration
presents ENABLE_CNF=1 without a kernel HPET write, or a later Ring-0 policy
explicitly reopens enable ownership (out of F.0 scope).
