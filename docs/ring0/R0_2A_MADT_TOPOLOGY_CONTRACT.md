# R0.2A MADT topology contract

## Scope

`r02a-madt-shadow` discovers ACPI `APIC` (MADT), validates it as bounded
firmware input, and emits a normalized read-only platform topology. It does
not change AP startup, LAPIC or IOAPIC MMIO access, interrupt routing, timer
configuration, x2APIC enablement, or scheduler/TLB sizing.

## Input and parser boundary

The parser accepts a complete checksummed MADT only. It checks the SDT
signature and declared length before walking records, rejects zero-length,
truncated and short known records, bounds every collection, and skips unknown
well-formed record types. It understands Local APIC, Local x2APIC, IOAPIC,
interrupt-source override, Local APIC NMI, Local x2APIC NMI, and Local APIC
address override records.

Malformed tables are diagnostic failures: they return a typed error and do not
panic, loop, map an address, or alter interrupt state. Parsing performs no heap
allocation and cannot retain a reference outside the already validated table
buffer.

## Normalized topology and selection policy

The model preserves firmware UID, APIC ID, xAPIC/x2APIC record kind, enabled,
online-capable or disabled state, IOAPIC descriptors, overrides, NMI records,
LAPIC address override, and the count of unknown records. It rejects duplicate
APIC IDs, duplicate firmware UIDs, duplicate IOAPIC IDs, incompatible type-0/
type-9 UID records, conflicting interrupt overrides, and conflicting LAPIC
address overrides.

The live BSP APIC ID is read only through CPUID topology leaves (with a legacy
fallback). The BSP must be present and enabled. Selection is deterministic:
the BSP is logical CPU 0, then the remaining enabled CPUs in ascending APIC ID
order, with at most four selected CPUs. Disabled and online-capable-only
records are reported but are not boot candidates. Firmware with more than four
enabled CPUs is parsed, but classified as unsupported for bootstrap policy.

## Shadow comparison

The existing fixed bootstrap target set remains `[1,2,3]`; scheduler queues
and the online-TLB limit remain four. The comparison reports one of:

- `Match`: the four selected APIC IDs and online mask match the fixed xAPIC
  assumptions.
- `CompatibleDifference`: topology is internally safe but does not match a
  fixed-bootstrap assumption, for example an `-smp 1` or `-smp 2` run.
- `UnsafeMismatch`: normalized state and current online state disagree.
- `UnsupportedTopology`: more than four enabled boot candidates were found.

`UnsafeMismatch` and `UnsupportedTopology` are blockers for R0.2B policy
consumption. No shadow result authorizes AP startup or interrupt routing.

## Evidence and non-goals

The isolated host harness exercises valid xAPIC/x2APIC/mixed tables, bounded
selection, disabled and online-capable records, BSP selection, unknown records,
I/O APIC and override parsing, duplicate/conflict rejection, deterministic
reordering, malformed prefixes and deterministic fuzz smoke. Runtime logs are
checked by `tools/verify-r02a-log.ps1`.

The temporary QEMU evidence is intentionally mixed: `-smp 1` produced
`CompatibleDifference` with online mask `0x1`; `-smp 2` and `-smp 4` parsed
their complete MADTs but produced `UnsafeMismatch` because the observed online
TLB mask remained `0x1`. This proves discovery and mismatch detection, not AP
bring-up. The latter two outcomes are the documented R0.2B blocker.

R0.2A is not a generic SMP, hotplug, NUMA, timer, interrupt-remapping, x2APIC,
MSI/MSI-X or AP-startup implementation. Those require separate policy and
runtime phases.

## R0.2A.1 temporal reconciliation

The original R0.2A read happened before `init_interrupts()` called the existing
fixed AP bootstrap, so its `ONLINE_TLB_CPUS=0x1` result was pre-SMP. The
feature-gated R0.2A.1 barrier instead compares logical selected, ready and
online masks after AP scheduler-ready publication. It observes `0x1`, `0x3`,
and `0xf` for temporary QEMU `-smp 1`, `-smp 2`, and `-smp 4`; see
`R0_2A_1_TOPOLOGY_RECONCILIATION.md` for the complete temporal contract.
