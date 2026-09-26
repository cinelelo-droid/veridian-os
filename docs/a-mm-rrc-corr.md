# a-mm-rrc-corr — corrective for `docs/mm-rrc-rev-1.md`

Lane: `corr/mm-rrc` cut from `rev/mm-rrc` @ `a18de3e5`.
Source review: the adversarial re-derivation of the `a-mm-rev-corr`
corrective — verdict `findings-filed` **0c/0M/1m/3n**.
ONE commit `corr mm-rrc: ×1`.

## Scope

All four filed findings, R-MM-RRC-1-1..4, in
`kernel/src/mm/vmm.rs`, `kernel/src/pci/ecam.rs`,
`kernel/src/pci/mod.rs`, `kernel/src/pci/capchain.rs`,
`kernel/src/cap/space.rs`, `kernel/src/virtio/boot_selftest.rs`,
`kernel/src/main.rs`. The review lane's pins in
`kernel/tests/r01a-host/src/r_mm_rrc_rev1.rs` are flipped to closure
pins (`// Re-aim (a-mm-rrc-corr)`); every prior-lane pin tripped by
the new kernel/src lines, the new ledger row, or a re-shaped needle
was re-aimed equal-or-greater with the same marker. kernel/src
recount re-derived: **246 files / 148,430 LoC / 574 unsafe / 138
asm!** (+78 LoC; unsafe and asm! unchanged — the inline rollback legs
moved into `rollback_mmio_installs`, netting zero).

## Closures — 4/4

- **R-MM-RRC-1-1 (minor) — closed.** `leaf_differs` compared the raw
  leaf bits to `phys | flags` while hardware sets ACCESSED (and DIRTY
  on write) on every use of the leaf — the "identical re-install pays
  no shootdown" steady state was unreachable. Both sides of the
  compare are now masked with `!(ACCESSED | DIRTY)` — the only
  hardware-settable PTE bits in the tree's `PageFlags` vocabulary —
  before the equality check, so a used-but-identical leaf is a real
  no-op and a genuine change still takes the shootdown.

- **R-MM-RRC-1-2 (nit) — closed by mechanism, not documentation.**
  `map_ecam_page` now holds `PAGE_TABLE_EDIT_LOCK` end-to-end:
  `VMM.lock()` first, then the edit lock, through gate, install, the
  acknowledged `flush_kernel_mappings_batched` shootdown, and the
  timeout rollback — exactly `map_page`'s hold order (VMM → EDIT) and
  duration. The IPI-ack deadlock the finding worried about cannot
  arise: the remote handler is lock-free (`mov cr3, cr3` + ack), and
  the coordinator's spin is bounded by `TLB_ACK_SPIN_LIMIT`. Two
  same-VA callers can no longer interleave install/rollback; the
  CAP_SPACE-door ambient serialization is now belt-and-braces.

- **R-MM-RRC-1-3 (nit) — closed.** `PciError` is split:
  `EcamOverflow` (the address-overflow arm — BDF/offset out of the
  MCFG window) is distinct from the new `EcamTransient` (page-table
  OOM or a timed-out shootdown — retryable, and never to be read as
  "cap/device absent"). `read_config_dump` returns
  `Result<[u8; 256], PciError>` — the `Err(_) => continue` that
  zero-filled mid-dump is gone, and its three callers decide
  explicitly: `capchain::probe_endpoint` still maps `Err` to
  `None` = unprobed (the correct pre-existing shape), `capchain`'s
  parent walk breaks the chain with `ChainVerdict::ChainBreak`,
  `boot_selftest` prints `reason=ecam-dump-refused` and returns, and
  `main`'s device loop `continue`s with a logged refusal rather than
  inventing an absent device. `door_msix_cap_offset` returns
  `Result<Option<u16>, PciError>` — a transient refusal propagates
  (the space.rs door maps it to `ClaimError::Unknown`), while only a
  genuine absent-capability walk returns `Ok(None)`.
  `enumerate_into` propagates `Err` to `main`, which logs the
  transient and returns the probes gathered so far — a mid-bus
  timeout no longer masquerades as a short bus.
  `config_phys` keeps `EcamOverflow`.

- **R-MM-RRC-1-4 (nit) — closed.** `map_mmio_region` rolls back
  every installed page on `Err`: the new
  `rollback_mmio_installs(first, chunk_start, &batch[..n])` helper
  unmaps + `invlpg`s the full contiguous range `[first, chunk_start)`
  (all completed chunks) plus the current chunk's `batch[..n]`, under
  the install loop's invariant that `page` only advances past a page
  once that page is installed (a `checked_add` overflow leaves the
  installed-but-unadvanced page covered by `batch[..n]`). Both the
  install-error arm and the shootdown-timeout arm run the full
  rollback; the timeout arm reports
  `Err("map_mmio_region: TLB shootdown failed; rolled back")`. No
  partial install survives — C6 closed, F-20-9 parity at region
  granularity.

## Re-aims

- `r_mm_rrc_rev1.rs` — all eight finding/verdict pins flipped in
  place to closure pins (`// Re-aim (a-mm-rrc-corr)`): the masked
  `leaf_differs` compare, the end-to-end edit lock in
  `map_ecam_page`, the `EcamTransient`/`EcamOverflow` split with the
  no-fold caller obligations, the full-rollback helper and its two
  call arms, plus the report/ledger/sidecar cells. No new module —
  `r_mm_rrc_rev1` stays the lib.rs END.
- `r_mm_rev1.rs` — the closed finding needles re-aimed to the new
  shapes: `Err(PciError::EcamTransient)` and the two-arm
  `rollback_mmio_installs(first, chunk_start, &batch[..n])` census
  with the helper's `unmap_page_no_flush` + `invlpg` body.
- `r_pci_audit1.rs` A-4, `r_pci_rev1.rs` (the `?`-propagated status
  read), `r36_4.rs` (Result-shaped `Ok(Some(..))`/`Ok(None)`
  asserts), the lib.rs `PciError` mirror, and every
  `last_row`/END-admission pin (~109 sites) gained a
  `|| X.starts_with("| a-mm-rrc-corr |")` disjunct — all
  equal-or-greater.
- Recount cells re-derived to 148,430 LoC: `r42_2`, `r42_6`,
  `r_mm_audit1` (vmm 2,093→2,123, mm/ 5,840→5,870, space
  10,821→10,827), `r_cnode_audit1`, `r_cnode_rev1`, the `r_llm_*`
  family, `r_plat_wire2_rev`, and the §2/§3 tables of
  `docs/ring0/R0_14_TCB_STATEMENT.md` (hop xli recorded).

## ABI

`tools/check-abi-freeze.sh` reports the frozen surface identical to
the committed manifest — none of the touched functions participates
in the §8 frozen row set, so no §13 row was required and no manifest
regeneration happened.

## Gates

- host suite from `/tmp`: `cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml --lib` (see sidecar).
- `bash tools/check-abi-freeze.sh` — PASS, identical.
- `cargo check -p veridian-kernel` — clean (0 errors).
- `cargo check -p veridian-kernel --features virtio` — clean (0
  errors); the virtio callers were touched.
