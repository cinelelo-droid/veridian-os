# CORR-W25-PLATFORM -- corrective leg

Lane `corr-w25-platform` (branch `corr/w25-platform`), forked at
`wave1-integration` tip `c65a3bfff`, healing the five OPEN findings
minted by `w25-audit-platform` (PR #870, merge `605c10c86`) on
`kernel/src/platform/`. PR base `wave1-integration`.

## Closures

| id | severity | closure |
|----|----------|---------|
| F-PLT-1 | M | CLOSED -- `deliver_mmio` resolves the manifest device and requires some declared `mmio_windows()` window to cover `[base, end)`; otherwise it returns the new `BrokerError::MmioNotDeclared` (`kernel/src/platform/broker/error.rs`), the MMIO counterpart of `IrqNotDeclared`. An undeclared physical range (kernel RAM, firmware regions, another device's declared-but-ungranted BAR) can no longer be issued a broker-validated MMIOGrant. Callers that built manifests without declared windows were updated to declare them: `phase2_tests/broker_delivery.rs` and `virtio_tests/handoff.rs` fixtures plus both broker manifests in `kernel/src/virtio/boot_selftest.rs` (the cfg-dump BAR `0x1_0000` grant and the inventory-record-derived `bar_len` grant) via `try_with_mmio_window`. |
| F-PLT-2 | m | CLOSED -- `deliver_irq`'s declared-source gate now accepts a non-synthetic primary OR any non-synthetic `resources().irq_sources()` entry with `entry.source() == source`; the join's authored `LegacyIsaLine{gsi}` is deliverable where the record's primary stays the synthetic `PciMsi{bdf,0}` placeholder. The synthetic-primary refusal and the `IrqNotDeclared` error are unchanged. |
| F-PLT-3 | m | CLOSED -- `revoke_device` computes `next_epoch` via `attachment_epoch[index].checked_add(1)` (defuse + `Err(DeviceCapacityExceeded)` on overflow) BEFORE `states[index] = Revoked` and the `issued_dma`/`issued_irq`/`attachment_issued`/`attachment_domain` clears -- the `clear_dma_attachment` compute-then-commit convention. A refused revoke commits nothing and the `issued_mmio` scrub is never skipped on the error arm; all five `session.bomb.defuse();` sites are unchanged. |
| F-PLT-4 | m | CLOSED -- `DeviceBindingTable::rebind`'s unwind now drops only the entries the call itself inserted: each successful `bind` pushes `(device, claim_gen)` onto a `heapless::Vec`, and the error arm sweeps exactly those records (`self.count -= 1` per entry). A mid-loop failure can no longer delete pre-existing bindings the operation never touched. |
| F-PLT-5 | n | CLOSED -- `release_provisioned`'s epoch bump is `let next_epoch = self.attachment_epoch[index].checked_add(1); debug_assert!(next_epoch.is_some(), "attachment epoch exhausted"); self.attachment_epoch[index] = next_epoch.unwrap_or(u64::MAX);` -- a debug-visible assertion plus a saturating store so the epoch can never rewind; the bare `let _ =` discard is gone. |

## Discipline kept

- Minimal production heals on `kernel/src/platform/broker/broker.rs`,
  `kernel/src/platform/broker/error.rs` and
  `kernel/src/platform/ownership.rs` plus the two caller-manifest
  updates in `kernel/src/virtio/boot_selftest.rs` the F-PLT-1 gate
  requires; no speculative refactors; every heal is the shape the
  armed defect pin names (verified: all five `defect_plt*` flip
  GREEN via real literals).
- Frozen surfaces verbatim: the `defect_plt*` fn bodies in
  `r_audit_platform.rs`, every other corr/rev/audit pin file, and all
  prior finding texts are byte-untouched. Sanctioned
  `Re-aim (corr-w25-platform)` edits: the audit pin's
  `defective_sites_verbatim_at_pin` (healed-site literals),
  `lexical_spine_recount` and `census_re_derived_at_pin_point`
  (live counts); three third-party pins whose needles asserted the
  pre-heal shape -- `r_plat_rev1.rs` + `r_comp_audit1.rs` (the
  flattened `deliver_irq` gate) and `r_plat_audit1.rs` (the
  `!irq_sources` absence, which its own message pre-authorized).
- Ledger: the five `| F-PLT-* |` rows flipped
  `| fix lane pending | OPEN |` -> `| corr-w25-platform | MERGED |`
  (assignee + status cells only).
- Audit doc closes append-only via `## Corrective addendum
  (corr-w25-platform)` in `docs/tracku/AUDIT_PLATFORM.md`.
- Residual disclosed: ambient live-census cells asserting
  `dir_loc(kernel/src) = 175_763` / `dir_loc(kernel/src/platform) =
  42_794` in sibling pins (`r_corr_cvrev`, `r_corr_w25_acrev`,
  `r_rev_corr_acrev`, `r_rev_corr_component`, `r_rev_corr_cvrev`,
  `r_rev_corr_lsr_doccell`, `r_rev_corr_virtio`) read stale under the
  heal (+63 kernel/src / +56 platform lines) -- per lane convention
  those ambient cells are re-aimed by the integrator at merge, not by
  this lane.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo
  test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib
  r_corr_w25_platform` -- 8/8 GREEN.
- `cargo test --lib r_audit_platform` -- defect_plt1..5 GREEN; all
  non-defect pins green after the sanctioned re-aims.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021` on the own pin file only.
- Marker scan + US-ASCII on every authored surface.
