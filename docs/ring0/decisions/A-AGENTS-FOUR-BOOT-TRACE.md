# A-AGENTS-FOUR — boot producer initialization and IPC trace correction

Record-class correction for F-BH2-7 and F-GC-1. No syscall number, error
alphabet, capability kind, boot field, discriminant or wire layout changes.

## Surface touched

- `shared/src/boot_info.rs`: BootInfo::const fn empty() and
  BootInfo::fn initialize_in(storage: &mut core::mem::MaybeUninit<Self>) -> &mut Self.
  Additive producer helpers, adapted from the existing solo correction.
  Initialization writes a complete typed value before exposing a BootInfo
  reference. Padding and inactive Option payload bytes are not serialized.
- `kernel/src/syscall/mod.rs`: body SYS_SEND. Remove the second identical
  PENDING_AFTER_SET causal trace call. Retain the first event after the
  transfer commit and before the existing generation-checked receiver wake.
  Delivery, authority checks, results and feature gates retain their contracts.

The companion loader fixes bound image admission and release pages obtained
by failed deposit candidates. The frozen BootInfo representation remains
unchanged. Optional diagnostic features do not extend the served ABI.
