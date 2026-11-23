# F-BH2-5 — BootloaderReclaimable PMM integration

Date: 2026-11-23. Branch: `feat/five-agent-system-refresh-2026-11-23`.
Base: `8cbf93b780a727636dc5e2c29fdc61c4bae1ca94`.
Source correction inspected: `002341cb0e33ccb4cbec7a32e6f703e592d0c9bb`.

## Integrated behavior

`BuddyAllocator::reclaim_bootloader_regions` is a one-shot boot-time operation.
It coalesces overlapping `BootloaderReclaimable` descriptors, clips them against
the caller's boot reservations and every non-reclaimable memory-map class, and
adds only surviving page-aligned intervals to the buddy free lists.

All descriptor and reservation arithmetic is checked before mutation. Candidate
unions above 4 GiB of frames, invalid ranges, wrapping addresses, reservation
overflow, and total-frame overflow fail closed. A second call returns zero,
preventing duplicate free-list insertion. Kernel initialization panics on a
reclaim error or a failed post-reclaim reservation self-test.

The initial bitmap-based proposal was rejected because its 128 KiB stack
workspace was unsuitable for the boot path. The final interval implementation
uses bounded arrays derived from the existing 256-entry map and 64 caller
reservations, with no heap allocation.

## Verification

Focused host tests, run from `C:/Users/leo1l` to avoid the root freestanding
Cargo configuration:

```sh
RUST_MIN_STACK=16777216 cargo test \
  --manifest-path C:/Users/leo1l/Haze/repos/cinelelo-droid/veridian-os-five-agents-2026-11-23/kernel/tests/r01a-host/Cargo.toml \
  --locked pmm_bootloader_reclaim -- --test-threads=1
```

Result: **6 passed, 0 failed**. Coverage includes accounting and allocation
reality, reservation clipping, unsorted/overlapping/adjacent reservations,
unaligned bounds, overlapping descriptors, non-reclaimable exclusions,
sub-1MiB exclusion, idempotence, wrapping input and oversized-union refusal
without partial mutation.

The full `tools/validate-host.sh` gate passed on the integrated branch:
**960 host tests, 19 doctests, 8 shell tests and 12 KV-cache tests**, plus the
UEFI bootloader, kernel, component-manifest and init builds. Its result is
recorded in `2026-11-23-host-ci.md`.

## Limitations

- No QEMU/TCG, KVM, UEFI firmware, or physical-hardware boot was performed.
- The operation depends on accurate BootInfo reservations and map labels and
  must run before runtime allocation, as wired in `kernel/src/mm/mod.rs`.
- The existing PMM identity/direct-map access assumptions are unchanged.
- Reclaim is capped at 4 GiB of candidate frames; larger maps fail closed rather
  than risking unbounded boot-time work.
