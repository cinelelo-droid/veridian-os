# a-mm-rev-corr — corrective for `docs/mm-rev-1.md`

Lane: `corr/mm-rev-1` cut from `rev/mm-1` @ `514f20f2`.
Source review: the adversarial re-derivation of the `a-mm-corr`
corrective at merged HEAD — verdict `findings-filed` **0c/0M/1m/1n**.
ONE commit `corr mm-rev-1: ×1`.

## Scope

Both filed findings, R-MM-REV-1-1 and R-MM-REV-1-2, in
`kernel/src/mm/vmm.rs`, `kernel/src/pci/ecam.rs`,
`kernel/src/virtio/boot_selftest.rs`. The review lane's finding pins
in `kernel/tests/r01a-host/src/r_mm_rev1.rs` are flipped to closure
pins (`// Re-aim (a-mm-rev-corr)`); a census test pins every
`map_page_no_flush` call site with its invalidation contract. Prior
lane pins tripped by the new ledger row were re-aimed
equal-or-greater.

## Closures — 2/2

- **R-MM-REV-1-1 (minor) — closed.** `map_ecam_page` ran
  `map_page_no_flush` on every PCI config access with zero TLB
  invalidation — the F-MM-1-2 mechanism surviving on a site the
  original corrective's caller census missed. The per-access map is
  now gated on the leaf: `PageTableManager::leaf_differs` walks the
  ACTIVE PML4 via `inspect_page` and compares the current leaf against
  the desired PTE verbatim (phys bits under `PTE_ADDR_MASK` plus
  `flags.bits()`), so an identical re-install — the steady state for a
  stable MCFG window — writes nothing and pays no shootdown. When the
  leaf actually changes (first install, absent, a huge leaf, or a
  mismatched phys/flags), the new entry is installed under `VMM.lock`
  and then flushed by ONE acknowledged
  `tlb::flush_kernel_mappings_batched` labelled with the kernel
  manager's own root via the new `pub(crate) fn root_phys` — the
  direct-map upper half is shared by every VSpace, so the stale set is
  every online tracked CPU, not a CR3-matched subset (a config door on
  a CPU running a process vspace cannot substitute `active_pml4()` —
  that would label the kernel mapping under the process's CR3). The
  VMM guard is dropped before the shootdown so a remote walker never
  blocks on the install. A timed-out shootdown is fail-closed: the
  leaf is rolled back (`unmap_page_no_flush`, now `pub(crate)`),
  `invlpg`'d locally, and `Err(PciError::EcamOverflow)` propagates out
  of `read_dword_phys`/`write_dword_phys` — the F-20-9
  roll-back-and-refuse arm verbatim. Census re-derived: the tree-wide
  `map_page_no_flush` call sites are pinned by
  `r_mm_rev1::census_map_page_no_flush_sites` — eight receiver-
  qualified calls, each carrying its invalidation contract:
  `map_page` (edit lock + `flush_vspace_invalidations_batched` +
  rollback), `map_mmio_region` (chunked acknowledged kernel-half
  shootdown + rollback), the three `mm/mod.rs` boot installs (LAPIC,
  IOAPIC, HPET — single-CPU windows where a first install has no stale
  translation), the two IOMMU windows (per-page local `invlpg`,
  F-IOMMU-1-15: only the mapping core dereferences the window), and
  this ECAM site. A ninth caller or a dropped contract fails the pin.

- **R-MM-REV-1-2 (nit) — closed.** `map_mmio_region` no longer
  `.expect`s its shootdown: the signature is now
  `Result<(), &'static str>` and every failure is a refusal. Malformed
  regions (overflowed end, unrepresentable phys) return `Err` instead
  of a silent `return`; a failed leaf install or a timed-out
  `flush_kernel_mappings_batched` walks the chunk's installed leaves
  back (`unmap_page_no_flush` + local `invlpg` each) and returns
  `Err("map_mmio_region: TLB shootdown failed; chunk rolled back")` —
  the `map_page`/`map_huge_page` F-20-9 shape at chunk granularity.
  Both callers propagate: `run_boot_test` refuses to provision the
  virtio transport on `Err`; `register_claim_facing_virtio` skips the
  entry (`continue`) rather than recording MMIO on an unwired window.

## Re-aims

- `r_mm_rev1.rs` (ix) `finding_1_1_ecam_uninvalidated` and (x)
  `finding_1_2_expect_parity` inverted to closure pins, and (iv)'s
  `fn_body` needle widened past the new `-> Result` return type —
  each marked `// Re-aim (a-mm-rev-corr)`, equal-or-greater (the
  asserts are strictly stronger than the residual pins they replace).
- The `| a-mm-rev-corr |` ledger row lands at END; every
  `starts_with("| mm-rev-1 |")` last-row pin gained a disjunct
  admitting it.
- `r_pci_audit1.rs`'s A-4 pin asserted the verbatim
  `.expect("[ECAM] page table OOM during MMIO mapping")` — re-aimed to
  admit the refusal (`map_err(|_| PciError::EcamOverflow)`); the OOM
  outcome still refuses, now as `Err` instead of a panic.

## ABI

`tools/check-abi-freeze.sh` reports the frozen surface identical to
the committed manifest — neither `map_mmio_region` nor
`map_ecam_page` participates in the §8 frozen row set, so no §13 row
was required and no manifest regeneration happened.

## Gates

- host suite from `/tmp`: `cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml --lib` (see sidecar).
- `bash tools/check-abi-freeze.sh` — PASS, identical.
- `cargo check -p veridian-kernel` — clean (0 errors).
- `cargo check -p veridian-kernel --features virtio` — clean (0
  errors); the virtio callers were touched.
