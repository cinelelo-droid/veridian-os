# R0.2A.1 topology reconciliation

## Cause and temporal boundary

The original R0.2A comparison ran immediately after `mm::init`. At that point
only the BSP had called `register_online_cpu(0, ...)`. AP startup happens later:
after scheduler initialization, `init_interrupts()` calibrates the BSP timer and
then calls the unchanged fixed-target `smp::boot_aps()`. Therefore the old
`online_mask=0x1` on `-smp 2` and `-smp 4` was a pre-SMP observation, not proof
that APs failed.

## Mask inventory

| State | Symbol | Meaning | ID | Writer / reader | Ordering |
| --- | --- | --- | --- | --- | --- |
| TLB online | `ONLINE_TLB_CPUS` | CPUs eligible for fixed TLB IPI | current fixed CPU/APIC index | `register_online_cpu` / TLB coordinator | Release / Acquire |
| active CR3 | `ACTIVE_VSPACES` | CR3 currently used by a tracked CPU | fixed CPU index | CR3 publication / TLB coordinator | Release / Acquire |
| pending CR3 | `PENDING_VSPACES` | CR3 announced before a switch | fixed CPU index | scheduler / TLB coordinator | Release / Acquire |
| reconcile selected | `R02A1_SELECTED_MASK` | MADT CPUs selected by current four-CPU policy | logical ID | R0.2A.1 BSP setup / barrier | Release / Acquire |
| reconcile started | `R02A1_STARTED_MASK` | BSP ready or INIT sent to selected AP | logical ID | R0.2A.1 trace / barrier | Release / Acquire |
| reconcile ready | `R02A1_READY_MASK` | AP completed local scheduler initialization | logical ID | AP / barrier | Release / Acquire |
| reconcile online | `R02A1_ONLINE_MASK` | R0.2A.1 stable-online publication | logical ID | AP / barrier | Release / Acquire |

`ONLINE_TLB_CPUS` remains unchanged and is diagnostic evidence only for this
phase. It is published earlier in AP Rust entry; R0.2A.1 does not reinterpret
or change its protocol.

## Stages and barrier

The feature `r02a1-topology-reconcile` records `Discovered`, `Selected`,
`InitSent`, `SipiSent`, `TrampolineEntered`, `LongModeEntered`, `RustEntry`,
`PerCpuInitialized`, `LapicInitialized`, `SchedulerReady`, and
`OnlinePublished`. Assembly-only stages are emitted only after safe Rust entry
proves they were traversed; no serial logging is added to the trampoline.

After scheduler-ready initialization, each AP Release-publishes its logical
ready and online bits. The BSP performs Acquire reads in a bounded spin barrier
and completes only when both masks equal the selected mask. A missing selected
CPU produces an explicit timeout/mismatch after the barrier; before it, the
only valid classification is `PendingBringup`.

## Logical versus APIC IDs

MADT APIC IDs remain firmware identifiers. R0.2A.1 stores an explicit
logical-to-APIC mapping and converts observed APIC IDs through it before forming
a bit mask. APIC ID 8 mapped to logical CPU 1 therefore contributes `0x2`, not
`0x100`. No AP startup target selection changes in this phase.

## Runtime evidence

Temporary QEMU runs with the dedicated feature reached the stable barrier:

| QEMU | stable logical mask | classification |
| --- | --- | --- |
| `-smp 1` | `0x1` | `CompatibleDifference` |
| `-smp 2` | `0x3` | `CompatibleDifference` |
| `-smp 4` | `0xf` | `Match` |

## Profile comparison

| Profile | comparison/fixture point | result |
| --- | --- | --- |
| original `r02a-madt-shadow` | immediately after `mm::init`, before scheduler and `init_interrupts()` | BSP-only pre-SMP observation |
| `r02a1-topology-reconcile` | after `boot_aps()` and the ready/online barrier, before userland | stable `0x1/0x3/0xf` |
| `r01c2-smp-migration` plus R0.2A.1 | after the same barrier; ownership fixture runs after user processes start | AP3 migrations pass with `0xf` |
| `r01d-tlb-ack-runtime` plus R0.2A.1 | after the same barrier; TLB fixture runs before its controlled halt | remote ACK fixture passes with `0xf` |

No R0.2A.1 path has an early exit before the barrier. R0.2B may begin only
after this bounded contract remains green; it must still separately design
MADT-driven targets and routing.
