# ADR-0016: BootInfo initialization helper (ABI amendment marker)

ABI-FREEZE-1.0 section 8 amendment record for the shared helper introduced
by the Solo boot-initialization fix and retained when merging Solo into Wave.

## Surface touched

- `[fns shared/src/boot_info.rs]`: adds
  `BootInfo::const fn empty() -> Self`.

The constructor creates initialized, non-ready storage. The bootloader
writes it through `MaybeUninit` before taking a typed `BootInfo` reference,
then fills the handoff and publishes its magic. This replaces the Wave
bootloader's equivalent inline initialized value without reverting its
handoff stub, bounded identity allocations or strict handoff validation.

There is no field, layout, syscall number, return code or authority change.
The helper's dirty-firmware-storage and bounded-reservation tests remain
part of the merged source. The frozen manifest must be regenerated through
the amendment-gated path with this merge.
