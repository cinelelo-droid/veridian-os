# U50: Scheduler timer progress

Repeated cooperative yields could continuously reload the local APIC
one-shot timer. The clock and thread budgets advance on timer interrupts;
postponing the interrupt could therefore starve processes and IPC deadlines.
This prevented native program launch from completing in the U49 session.

The x86 timer controller now preserves an outstanding arm when a request
would fire at the same or later instant. It compares the calibrated request
count with the actual remaining hardware count. Preserving an arm writes
neither the LAPIC nor its elapsed-interval accounting shadow. Earlier
requests still reprogram the timer, and zero still disables it.

Each of the existing four CPU slots tracks whether its arm is pending.
The timer IRQ consumes that flag before invoking the scheduler, allowing
a fresh arm and the existing ten-microsecond contended-queue retry. The
fired interval remains available to scheduler accounting. Comparison,
programming and publication are locally IRQ atomic; the previous interrupt
enable state is restored on both the skip and programming paths.

No wire or syscall change. Timer vector, calibration, fixed CPU capacity,
queue policy, process authority and memory-reclamation policy remain.
The unrelated parked table-retention work remains parked.

The [host runner](../../tools/check-u50-host.py) executes the production
x86 controller, LAPIC count/rearm bodies and timer IRQ frontend with
low-level MMIO, interrupt-state and scheduler-callback hooks. The same
tests reproduce failures against the pre-U50 sources. The
[TCG runner](../../tools/run-u50-tcg.py) requires real native child status,
cooperative clock progress, RAM-file creation/readback/checksum/removal
and bounded process control. Validation and remaining limits are recorded
in the [sidecar](../../kernel/logs/solo-integration/u50.cmd.txt).
