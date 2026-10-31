# Lane 08 — IRQ stage 2: broker multi-BAR grant → MSI-X activated

Status: MSI-X programmed AND delivering on QEMU storage-d3. The
stage-1 blocker (`virtio msix SKIP reason=TableBarNotGranted`, QEMU
keeps the MSI-X table+PBA in BAR1 while BAR4 holds the register file)
is resolved by a bounded second broker MMIO grant.

## Grant-model change

The stage-1 limitation was a per-session/per-device single-MMIO-slot
design, not a global capacity limit — the broker ledger was already a
bounded multi-entry table (`MAX_ISSUED_MMIO = 64`).

- `platform/broker/resource.rs`: `MAX_MMIO_GRANTS_PER_DEVICE = 2`;
  `ResourceBundle.mmio` is now `[Option<MMIOGrant>; 2]` with
  `mmio()` = first-delivered window (register BAR, unchanged for old
  consumers) and `mmio_grants()` = all windows in delivery order.
- `platform/broker/session.rs`: `receive_mmio` matches device +
  generation, rejects re-receiving an already-carried grant
  (duplicate delivery), fills the first free slot, and refuses once
  both slots are occupied.
- `platform/broker/broker.rs`: `deliver_mmio` keeps every stage-1
  gate — lifecycle (Provisioned sessions only), page-aligned base,
  non-zero page-multiple length, overflow/beyond-phys rejection —
  and the overlap sweep now also covers the device's OWN earlier
  grants (a second grant is a different window, never a double
  grant). Per-device issuance stops at
  `MAX_MMIO_GRANTS_PER_DEVICE` with `ResourceAlreadyDelivered`;
  the global ledger bound is unchanged. `release_provisioned` /
  `revoke_device` sweep every ledger entry owned by the device, so
  revocation covers both grants with no new code.
- IRQ grants stay single-slot (`ResourceAlreadyDelivered` on second
  delivery) — only MMIO widened.

## MSI-X activation path (`virtio/boot_selftest.rs`)

While the session is still Provisioned (deliver_mmio's lifecycle
gate), the boot path now:

1. reads `msix.table_bir` from the capability already decoded by
   `transport.rs` (QEMU virtio-blk-pci: `table_bir=1 table_off=0x0
   pba_bir=1 pba_off=0x800`);
2. resolves that BAR's physical base from the config dump and probes
   its decode size through ECAM (`bar_size_from_ecam` — write
   all-ones, read mask, restore; PCI §6.2.5.1). BAR base/size are
   probed live from hardware, never trusted from a table;
3. sizes the request with `msix::table_grant_len` — the table's span
   (offset + entries*16) page-rounded up, refused if it can't fit the
   BAR or the BAR isn't a page multiple;
4. `broker.deliver_mmio(broker_device_id, bar1_phys, grant_len)` →
   second bounded grant; `broker_session.receive_mmio` places it in
   slot 1; `map_mmio_region` wires the pages (same contract as BAR4);
5. `program_msix_queue0` now takes `table_grant` separately from the
   register-BAR phys: `table_entry_in_grant(&cap, table_bar,
   grant.len(), 0)` re-proves the entry lives inside the second grant
   (BIR must equal the granted BAR index — still fail-closed), then
   the stage-1 order is unchanged: claim IRQ token 11 → write table
   entry 0 through the table grant's base → `msix_config`=0 on the
   register BAR → message-control RMW → stamp `msix_queue_vector=0`.

Every step remains fail-open: any refusal logs a
`[PHASE4] virtio msix SKIP reason=...` line and the ring-3 driver
stays on its bounded polling ladder.

`msix.rs` gained pure helpers `table_bytes_needed` / `table_grant_len`
plus updated docs; `table_entry_in_grant` itself is unchanged (it
already took the grant's BAR index + length as parameters).

## QEMU storage-d3 evidence — MSI-X delivers

`target/ci/profile-storage-d3/boot-smoke.serial.log` (copied to
`msix-stage2-d3.serial.log`; gate output in `msix-stage2-d3.gate.txt`):

```
[PHASE4] broker MMIO grant issued base=0x8000000000 len=0x10000
[PHASE4] broker MMIO grant issued (msix) bar=1 base=0x81085000 len=0x1000
[PHASE4] virtio msix armed entry=0 vector=43 irq_token=11 table_bar=1
[SYSCALL] SYS_INTERRUPT_BIND: Bound IRQ 11 (Msix) to Notification 5 with badge 0xb1
[BLK] irq wake path live
```

- No `virtio msix SKIP` line anywhere — `TableBarNotGranted` is gone.
- `msix armed` proves steps claim→table-write→msix_config→enable all
  completed; `(msix) bar=1` proves the second grant issued.
- `Bound IRQ 11 (Msix)` — the driver's bind recorded an
  `IrqDelivery::Msix` binding; dispatch/ack/sweep all bypass the
  IOAPIC for it.
- `[BLK] irq wake path live` prints only from the wait-ladder's
  delivered arm (a notification wait that actually WOKE with the
  completion visible) — i.e. a real MSI-X write to 0xFEE0_0000
  raised vector 43, dispatch minted token 11, and the notification
  woke the driver. With `intel-iommu,dma-translation=on` and no
  intremap, QEMU passes the MSI write through untranslated, as the
  stage-1 design expected.
- The line appears once (one-shot evidence print) and the run then
  completes all 33 markers — every subsequent completion also rides
  the armed path (12× write/sync/unmount/remount/readback churn would
  otherwise have latched `irq_armed` off after one 2 s timeout; boot
  window was 31.1 s, far below any timeout-storm signature).

Gate: `storage-d3` PASS **33/33 ordered markers**, row exitcode 0
(build 19.7 s + boot 31.1 s; 185 s lock wait was shared-machine
contention while lane04 held `.lck-qemu`).

## Host coverage added

`phase2_tests/broker_delivery.rs` (+3):
- `s6_second_mmio_grant_for_same_device_is_bounded` — two disjoint
  windows land, `mmio()` yields the first, `mmio_grants()` both;
  third issuance refused; same-device overlap and cross-device
  overlap still `MmioRangeConflict`.
- `s6_session_mmio_slots_dedup_and_bound` — re-receiving the same
  grant is a duplicate delivery; the session slot bound is
  unreachable-by-flow because deliver_mmio bounds issuance.
- `s6_revocation_sweeps_every_mmio_grant` — Bound+Active device with
  both grants revoked, then a re-provisioned generation re-delivers
  both windows with no bogus conflict (ledger swept clean).

`virtio_irq.rs` (+2):
- `msix_table_reachable_through_second_bar_grant` — QEMU shape
  (table_bir=1, table_off=0, pba_off=0x800) against a BAR1 grant:
  entries land, out-of-range/spill refused, and passing the register
  BAR still yields `TableBarNotGranted`.
- `msix_table_grant_len_sizes_to_probed_bar` — sizing: span →
  page-rounded grant, clamped by probed BAR size; oversized table,
  zero size, and non-page-multiple size all refuse.

## Verification results

- `cargo check -p veridian-kernel` — clean (exit 0; pre-existing
  edition/unsafe warnings only).
- `cargo check -p veridian-kernel --features storage-d1` — clean.
- `cargo check -p virtio-blk-driver` (+ `storage-d1`) — clean.
- `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml` from
  neutral cwd, `RUST_MIN_STACK=16777216`:
  **1796 passed / 0 failed / 19 ignored** (+5 tests vs HEAD: 3 broker
  + 2 virtio_irq) + doctests 19 passed / 1 ignored.
- QEMU `storage-d3`: **PASS 33/33** with MSI-X evidence above.

## Residuals / next

- Device `reset` bookkeeping: `msix_queue_vector` survives a device
  reset; if a platform clears the MSI-X enable bit on virtio reset the
  driver would time out once and latch back to polling (fail-closed,
  never a wedge). Not observed on QEMU.
- PBA remains mapped-but-unread by design (no masking path exists);
  the grant covers the table span — on QEMU's 4 KiB BAR1 that is the
  whole BAR including the PBA at 0x800.
- The model admits exactly 2 windows; a future device needing a third
  BAR would need `MAX_MMIO_GRANTS_PER_DEVICE` raised plus the session
  array widening — deliberately not generalized beyond need.
