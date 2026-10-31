# R0.2B-I.2 -- serial bootstrap slot contract

`r02b-i2-bootstrap-slot` replaces the legacy ready boolean with one bounded
attempt slot. `ApBootstrapPayload` is an 80-byte, 8-byte-aligned `repr(C)`
object copied with the trampoline. Its fixed offsets are host-tested; it holds
magic/version/size, topology and attempt epochs, logical/APIC identity, and
full-width CR3, stack, Rust entry and per-CPU pointer.

The BSP writes and validates the immutable payload, then Release-publishes its
epoch and `Published` state before the unchanged legacy INIT/SIPI sequence.
The AP Acquire-observes the publication, validates every identity and observed
CR3, and advances monotically through `TrampolineEntered`, `RustEntered`,
`PerCpuInitialized`, `SchedulerReady` and `Online`. The BSP accepts Online only
for the matching attempt epoch. A post-INIT timeout or validation failure
quarantines the slot and terminates boot; it is never reused.

32-bit transition code still requires a low-addressable transition root. Once
long mode is active, the trampoline reloads CR3 from the integral u64 payload;
there is no `u64 -> u32` transport field. The fixed destinations, double SIPI,
serial ordering and I.1 compatibility gate are unchanged. The current bounded
polling backend is explicitly legacy, not a final pre-IF deadline contract.
