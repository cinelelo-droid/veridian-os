# R0.2B-I.LC — A.1 selected-target cardinality contract

Status: **CLOSED**

## Scope

Corrects the exact `r02a1-topology-reconcile` bootstrap target list so that
`boot_aps` only INIT/SIPIs logical CPUs that appear in the A.1 selected
snapshot. Independent of I.LD, I.3A, and I.3A-F. Does **not** alter
`LegacyBootstrapDeadline`, introduce I/O delays, or change INIT/SIPI values.

## Root cause

Without I.1, `boot_aps` used `legacy_boot_cpu_count = 4` and
`for cpu_id in 1..4`, ignoring `R02A1_SELECTED_MASK`. Valid `-smp 1` (`0x1`)
still attempted logical 1; valid `-smp 2` (`0x3`) still attempted 2 and 3.

## Authority

Runtime authority is the snapshot published by `r02a1_configure` before
`boot_aps`:

1. For each selected CPU: `R02A1_APIC_IDS[logical].store(..., Release)` then
   `R02A1_SELECTED_MASK.fetch_or(bit, Release)`.
2. Snapshot: `Acquire` load of the mask, then `Acquire` load of each selected
   APIC ID.
3. Pure model `selected_ap_targets(mask, apic_ids)` validates and returns the
   AP list.

Iteration is by logical bit test over `0..R02A1_MAX_CPUS`, never by
`1..count_ones()`. Logical 0 is required as BSP and is never an AP target.

## Results

| selected_mask | AP targets |
| ---: | --- |
| `0x1` | `[]` |
| `0x3` | `[1]` |
| `0xf` | `[1,2,3]` |
| sparse `0x5` | `[2]` (never logical 1) |

Invalid snapshot → BSP-only before any AP attempt (no payload/INIT/SIPI).

## Separation from I.LD

I.LC proves the **target list**. A selected AP may still fail later in the
historical poll wait (I.LD). That is reported as:

```text
I.LC target selection passed
full A.1 runtime close-out pending I.LD
```

never as a cardinality failure.

## Accepted evidence

Integrated commit: `e6862461744715cab081943aabec8375d27933e8`.

The host invariant harness reproduced with **187/187** tests passing, including
the I.LC selected-target cases; the synthetic I.LC verifier reproduced
**15/15**. The clean KVM evidence proves the selected snapshots below. A fresh
audit reproduced the `-smp 1` BSP-only Success path and confirmed that an
`-smp 2` selected AP reaches `OnlinePublished` before the separate historical
observer times out. Thus that timeout is not evidence against target selection.

The closed scope is target cardinality only. The exact historical A.1 runtime
at `-smp 4` is **VALIDATION-ENVIRONMENT-LIMITATION** under I.LD.2 when its
legacy observer times out after legal progress; it is not a production blocker
and does not reopen selected-target cardinality.

## Markers

```text
[R02BILC] A.1 selected-target snapshot mask=... target_count=...
[R02BILC] selected AP target logical=... apic=...
[R02BILC] no AP targets selected; BSP-only topology
[R02BILC] target iteration complete attempts=...
[R02BILC] selected-target protocol passed
[R02BILC] selected-target snapshot rejected reason=...; BSP-only before AP attempt
```

## Matrix

Feature set: **exactly** `r02a1-topology-reconcile`.

| smp | reps | selection proof |
| ---: | ---: | --- |
| 1 | ×3 | zero AP targets/attempts/INIT/SIPI; mask `0x1` |
| 2 | ×3 | only logical 1; mask `0x3` |
| 4 | ×3 | logicals 1,2,3; mask `0xf` |
