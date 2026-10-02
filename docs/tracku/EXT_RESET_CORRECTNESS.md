# Extended reset correctness

## Outcome

This lane joins a real Linux restart carrier to the F-DA-6 reset boundary.
The guest config selects SysRq-C when `CONFIG_MAGIC_SYSRQ=y`; otherwise its
minimal init issues `reboot(LINUX_REBOOT_CMD_RESTART)` directly. The init uses
only raw x86-64 syscalls, so it does not depend on a guest C runtime or shell.

The kernel-side implementation stopped at an architectural decision. The
frozen ABI has no VM reset operation, and ordinary register writes are not a
safe reset boundary. `kernel/logs/ext-reset-correctness/RESET-EPOCH-PROOF.md`
contains the source-bound counterexample, the immutable-pin contradiction,
three design choices, and the recommended atomic VM reset contract.

The final integration includes corr-clean-reboot's IF=1 seed and bounded
eight-entry drain. That reduces stale parks but does not establish an epoch
cut. A source-executed NMI-blocked witness survives the actual drain budget;
the recommended VM-wide transaction remains necessary. Kernel and ABI bytes
are unchanged in this lane.

The real SysRq-C carrier reached its panic and reboot timeout. It then stopped
at `RIP=0x9a03b` after 4,096 repeated exits, before any reset door request:
`reqs=0`, `commit=0`, one early boot. The verbatim bound and payload hashes are
in `kernel/logs/ext-reset-correctness/CARRIER-RESULT.md`. This is the allowed
A.4 bound; a successful restart/commit/second boot is not claimed.

## Evidence contract

`tools/build-ext-reset-initramfs.sh` refuses a missing built kernel config. It
records the config hash and relevant flags before compiling the trigger and
creating the minimal initramfs. The carrier record must then identify the
trigger marker, one reset door request, pending/commit markers, model rebuild,
`author_vcpu_entry`, and repeated early boot. If any stage fails, the carrier
record instead keeps the last reached stage, terminal marker, RIP, reset door
counters, and exact bound. Non-ASCII serial/diagnostic bytes use a reversible
ASCII encoding; raw and encoded hashes are retained.

## Gates

The sidecar records the paired host baseline/HEAD result, focused Rust format,
shell/assembly checks, kernel and workspace checks, manifest and ABI gates,
ASCII checks, graph-decision pins, and carrier result.
