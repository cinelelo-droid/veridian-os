# ADDENDUM-PHASE1-MEM — latent Phase 1 memory-management defect + Phase 2 fix

Cross-referenced from LEDGER-PHASE2.md (the sealed Phase 1 ledger stays
untouched — LEDGER-HYGIENE-1 discipline).

## Defect (latent in sealed Phase 1)

Two independent landmines that Phase 1 boots never triggered because the
sealed boot paths never stacked deep enough or allocated in the affected
frames:

1. **PMM free pool included live bootloader allocations.** The UEFI memory map
   handed to the kernel labels some LOADER_DATA pages (boot stack observed:
   0xc1e5000-0xc225000 inside a Usable region ending 0xc1ee000) as Usable.
   The Phase 1 PMM trusted Usable labels alone, so `alloc_zeroed_table` could
   hand those frames to the VMM for page tables; any write to the live
   allocation (deep boot-stack usage) then destroyed live PTEs → delayed
   #PF storms (LAPIC 0xFEE00020 reads, fb draw_glyph writes). First observed
   deterministically when Phase 2 S7 staged a ~37 KiB platform-manifest state
   on the boot stack (bisect ledger: kernel/logs/phase2/s7/S7-BLOCKER.md).
2. **BSP boot stack under-provisioned for deep no-heap boot work.** 256 KiB
   (bootloader KERNEL_STACK_SIZE). The S7 wiring (builder + graph + snapshot
   + 512-slot device tree + state staging) peaks beyond that combined with
   existing depth: observed RSP 0xc1d7f78 vs stack base 0xc1e3000 (smp2 run,
   S7a-5 G3 attempt 1) — a genuine overflow (~307 KiB used), which pre-fix
   smashed PMM-owned frames and post-fix still ran off the stack.

## Fix (Phase 2 S7a, commits acb61ac, c6fa795, 9222d5a, + S7a-5)

- **S7a-2** BootInfo now carries explicit `reserved_ranges[24]` populated at
  every bootloader allocation site (initrd, initramfs, boot stack, BootInfo
  frame, all boot page-table frames, exit-boot-services map buffer).
- **S7a-3** PMM `init_with_reservations`: kernel image + every explicit
  reserved range + **map-label subtraction** (any frame inside ANY non-Usable
  map entry is excluded regardless of a contradictory Usable entry).
  Boot-time `verify_reservations()` self-test walks all color x order free
  lists (intrusive, via flag-aware `phys_to_ptr`) asserting no
  reserved-intersection, no cycles, color correctness, frame accounting.
- **S7a-4** Double-allocation audit: `allocate_with_color` pops exactly one
  block per pop and re-pushes exactly the split sibling; the host synthetic
  test (production pmm.rs by #[path], identity mode, field failure shape)
  proves by exhaustive allocation: zero duplicates, zero reserved hits, exact
  conservation (kernel/tests/r01a-host/src/phase2_tests/pmm_reservation.rs).
- **S7a-5** (this step) `install_from_madt` (no by-value state staging —
  halves peak stack) and bootloader `KERNEL_STACK_SIZE` 256 KiB → 1 MiB
  (capacity provisioning for deep no-heap boot paths; not footprint
  reduction — the reservation fix above is the class cure).

## Blast-radius control

- No AP_ONLINE_TIMEOUT / seals / frozen-branch / sealed-evidence changes.
- PMM behavior change is strictly subtractive (fewer frames in the free
  pool); deterministic, bounded, heapless. Host suite + both no_std builds +
  WS4-CANON-1 boots re-proven at S7a-5 gates (G1-G4) and, at S10, by the
  full 23-run matrix (which thereby doubles as the post-fix Phase 1
  regression re-proof, per the operator directive).
