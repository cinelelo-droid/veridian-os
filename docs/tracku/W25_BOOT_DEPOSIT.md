# W25-BOOT-DEPOSIT -- relocatable kernel deposit (F-BOOT-1 fix-of-fix)

Lane `w25-boot-deposit` on branch `fix/w25-boot-deposit`, PR base
`wave1/integration`. Repairs the F-BOOT-1 remediation overshoot
that hard-blocked EVERY guest carrier run, implemented under the
dispatch's bootloader-src grant (`bootloader/src/main.rs` only).
Branched off `origin/wave1/integration` tip `8c83c7f95`.

## The regression

The w25-loader-harden lane (d15cb790f) closed F-BOOT-1 fail-closed:
the bootloader claims each page of the deposit span
`KERNEL_PHYS_LOAD = 0x200000 .. +kernel_pages * 4096` via per-page
`AllocateType::Address` and refuses to boot on any unclaimed page
("kernel deposit pages pre-owned"). On carrier VMs the panic fired
deterministically at 775/2325 pages -- identical count across runs
and identical to the pre-fix WARN count.

## Investigation: the deposit census falsified the suspected cause

A diagnostic build walked the UEFI memory map on the panic path and
logged, per unclaimed deposit page, its firmware MemoryType in
consecutive same-type runs. The captured census
(`kernel/logs/w25-boot-deposit/deposit-census.log`) shows:

- `kernel_data` buffer lands at ~0x2d76d000 -- the pool serves
  `AllocateAnyPages` HIGH, nowhere near the span. The suspected
  self-collision (our own LOADER_DATA Vec inside the deposit) never
  happens.
- The pre-owned pages inside the span are FOREIGN firmware
  structures: 2 + 240 `ACPI_NON_VOLATILE` pages at
  0x806000..0x900000 and a `BOOT_SERVICES_DATA` run starting at
  0x900000 (533 pages inside the real kernel's span; 733 inside the
  wider smoke span). 2 + 240 + 533 = 775 -- exactly the observed
  panic count.

Foreign-owned pages were allocated by the firmware BEFORE our image
ran; no claim ordering can evict them, so the reorder branch is
provably dead. The kernel's physical identity is link-fixed
(`kernel/linker.ld` `KERNEL_LMA = 0x200000`; `kernel/src/mm/pmm.rs`
`kernel_phys_range` hardcodes 0x200000; `boot_info.kernel_phys_start`
has no kernel-side consumer) -- but that fixes only the flat binary's
virtual identity. The PHYSICAL deposit base is already a parameter:
`paging::setup_page_tables(kernel_phys, ...)` takes it, and the PMM
imports nothing from LOADER_DATA-typed pages either way.

## The fix: relocatable deposit

`claim_deposit_span(kernel_pages, failed)` in
`bootloader/src/main.rs`:

1. Prefers `KERNEL_PHYS_LOAD` when `map_window_free` reports the
   entire span CONVENTIONAL -- on firmware that keeps the link-fixed
   window clean the deposit lands exactly where it historically did.
2. Otherwise relocates to the lowest free, 2 MiB-aligned, contiguous
   CONVENTIONAL span of `kernel_pages` under the identity window
   (0x1600000 on the carrier map).
3. Claims every candidate per-page with `AllocateType::Address`
   fail-loud -- the map scan only *selects* the span; the claims are
   what make it ours. A page that rejects its claim despite a free
   map entry is collected for the census and fails its candidate.
4. If no candidate claims cleanly, the census digest prints each
   refused run's memory-map type and the boot still refuses
   fail-closed:
   `[BOOT] {unclaimed}/{kernel_pages} kernel deposit pages pre-owned
   ({digest}) -- refusing to boot (F-BOOT-1 fail-closed)`.

The actual base feeds every consumer that used to hardwire
`KERNEL_PHYS_LOAD`: the copy dest, `PendingReservedSink::push` (the
pending-reserved push still shields the full deposited span),
`setup_page_tables`, and `boot_info.kernel_phys_start`.

F-BOOT-1's security property is preserved: the kernel is never
copied over pages the firmware map reports as owned. The historical
boot worked precisely BECAUSE the copy clobbered those pages --
242 ACPI NVS pages is real corruption the finding rightly refused;
the deposit now goes where the firmware says memory is free.

## Scope

Production bytes limited to `bootloader/src/main.rs` -- the
dispatch's grant. Everything else is records/test-domain: this pin
file (`kernel/tests/r01a-host/src/r_fix_boot_deposit.rs`), lib.rs
x3 admits (sorted MODS + sorted ROWS + END decl), TRACK-U END row,
this doc, the sidecar, .gitignore negations, and evidence under
`kernel/logs/w25-boot-deposit/` (`deposit-census.log`,
`carrier-release.host-smp1-m768.log`).

Expected-red collateral for the integrator: the sibling
`PendingReservedSink::push(KERNEL_PHYS_LOAD` and
`KERNEL_PHYS_LOAD as *mut u8` literal pins
(r_fix_loader_harden, r_boot_corr) are superseded by the relocated
base -- their fail-closed semantics are preserved, only the literal
moved.

## Gates

- Carrier boots to the guest on this branch:
  `kernel/logs/w25-boot-deposit/carrier-release.host-smp1-m768.log`
  (terminal marker `[vmm_smoke] exiting; teardown via
  SYS_PROCESS_EXIT` observed).
- Pin suite `kernel/tests/r01a-host/src/r_fix_boot_deposit.rs`
  green: deposit claim ordering + relocation + fail-closed panic
  carrying the map-type digest + scope guard + mega-line frozen +
  bookkeeping.
- `bash tools/check-abi-freeze.sh` PASS.
- `cargo check --manifest-path bootloader/Cargo.toml` clean;
  `cargo check -p init` + `cargo check -p veridian-kernel` clean.
- US-ASCII only in authored files.
