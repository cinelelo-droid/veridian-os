# R0.2B-I.3A -- pre-IF SMP bootstrap deadline contract

I.3A replaces only the temporal backend of the I.2 serial bootstrap.  The
slot, payload, epochs, state machine, dense compatibility gate, double SIPI,
and fixed xAPIC destinations are unchanged.

## Clock selection and ordering

The BSP selects `BootstrapClock::InvariantTsc` before it copies the trampoline
or publishes an AP attempt. CPUID leaf 1 must advertise TSC and extended leaf
`0x80000007` must advertise invariant TSC. Frequency is checked from leaf
`0x15` (crystal * numerator / denominator) and/or leaf `0x16` (base MHz);
zero inputs, overflow, absent frequency, and disagreement are rejected.

`lfence; rdtsc` provides the ordered BSP timestamp. No AP TSC is used for
timeout decisions, so this contract makes no cross-CPU TSC synchronization
claim. Durations are integer microseconds and convert to ticks with checked
arithmetic; deadline addition also checks overflow, so wraparound is never
armed.

## Windows and stages

The retained compatibility windows are named `INIT_ASSERT_DURATION` (10 ms),
`INIT_TO_SIPI_DELAY` (200 us), and `SIPI_TO_SECOND_SIPI_DELAY` (1 ms). They
preserve the legacy sequence while replacing its port-80 loop with measured
time; they are implementation compatibility windows, not a claim of a new
hardware timing policy. Progress limits are 50 ms for trampoline/Rust entry
and 250 ms for per-CPU, scheduler, and Online.

The BSP observes `TrampolineEntered`, `RustEntered`, `PerCpuInitialized`,
`SchedulerReady`, and `Online` in order. Diagnostics identify clock kind,
logical/APIC IDs, attempt epoch, stage, and elapsed/deadline duration.

## Failure policy

No valid clock is a preflight result: BSP-only, no payload publication and no
INIT. Once INIT has been sent, an expired stage deadline invokes I.2 terminal
quarantine; no next AP, Online acknowledgement, or slot reuse is permitted.
Fault features cover unavailable/invalid clocks and post-SIPI, pre-Rust, and
pre-Online timeouts. HPET/PIT polling are deliberately not selected: they need
separate MMIO/global-state evidence and are outside I.3A.
