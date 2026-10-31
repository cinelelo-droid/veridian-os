# Lane 08 — virtio-net round 2: MSI-X arm + IRQ-observed completions

Status: virtio-net runs MSI-X live on QEMU — table entry 0 → vector 44,
IRQ token 12, verified by an observed delivery through
`trigger_hardware_interrupt` (`[NET] irq wake path live` count=1). The
round-1 honest limitation (`queue_msix_vector = 0xFFFF`, polling only)
is closed for evidence purposes; the used-ring poll remains the
completion contract.

Gate row `virtio-net`: **PASS 18/18 ordered markers** (advisory row).

## What changed

Mirrors the blk stage-2 arm (`boot_selftest::program_msix_queue0`)
step-for-step, adapted to net's one-shot, consumer-less boot path:

- `shared/src/slot_layout.rs`: `VIRTIO_NET_IRQ_TOKEN = 12` — distinct
  from blk's 11; names no IOAPIC line, no `BOUND_INTERRUPTS` binding.
- `virtio/msix.rs`: `VIRTIO_NET_VECTOR = 44` (= `IRQ_BASE 32 + token
  12`); arm-time assert enforces the equality, same as blk.
- `virtio/net_boot.rs`: while the broker session is still Provisioned,
  the net path issues a bounded SECOND MMIO grant over the BAR that the
  capability's own `table_bir` names (QEMU: table+PBA in BAR1, register
  file in BAR4 — `table_grant_len` sizes the window from the probed BAR
  size via `bar_size_from_ecam`, now `pub(crate)`). Then:
  claim token 12 → write table entry 0 (BSP LAPIC, fixed delivery,
  unmasked) → `msix_config` = 0 → message-control RMW enable. Every
  refusal is fail-open with a `[NET] virtio msix SKIP reason=...` line
  and the queues keep the 0xFFFF sentinel (round-1 polling).
- `program_queue` now takes `msix_entry: Option<u8>`; both rx (queue 0)
  and tx (queue 1) route through armed entry 0 when armed — blk's
  shared-entry model including config-change notifications.
- `syscall/abi.rs`: per-token `MSIX_DISPATCH_HITS[16]` counters with
  `note_msix_dispatch` / `msix_dispatch_count` — the honest observable
  half of the wake path for a claimed-but-unbound token.
- `syscall/mod.rs::trigger_hardware_interrupt`: counts every delivery
  on a claimed MSI-X token at wake-path entry, before the binding
  lookup — net has no ring-3 consumer to bind, so the counter (plus
  the marker) IS the interrupt evidence, not a fabricated wait.
- IRQ window: `net_boot` runs at Phase 11a, before `init_interrupts`
  (Phase 10) and its canonical STI. With MSI-X armed it masks the PIC
  (idempotent; Phase 10 repeats it), software-enables the LAPIC via SVR,
  opens IF across the tx/rx polls, and `cli`s before every exit —
  timer/IOAPIC unarmed at this point, so the only deliverable sources
  are the two virtio MSI-X vectors plus LAPIC spurious 0xFF (logged
  benignly by `unhandled_interrupt`).

## QEMU virtio-net evidence

`target/ci/profile-virtio-net/boot-smoke.serial.log` (copied to
`virtio-net-msix.serial.log`; gate output `virtio-net-msix.gate.txt`,
matrix result `virtio-net-msix.result.json`):

```
[PHASE4] broker MMIO grant issued (msix) bar=1 base=0x81041000 len=0x1000
[PHASE4] virtio msix armed entry=0 vector=43 irq_token=11 table_bar=1
[NET] device found bdf=0000:00:03.0 vendor=1af4 device=1041
[NET] virtio-pci transport initialized
[NET] broker MMIO grant issued base=0x8000004000 len=0x10000
[NET] broker MMIO grant issued (msix) bar=1 base=0x81042000 len=0x1000
[NET] dma window hpa=0xa098000 iova=0x60000000 len=0x4000
[NET] virtio-net found mac=52:54:00:12:34:56
[NET] virtio msix armed entry=0 vector=44 irq_token=12 table_bar=1
[NET] device status DRIVER_OK queues=2 size=8
[NET] link status=1
[NET] rx buffers posted n=4
[NET] tx ok used=2
[NET] irq wake path live vector=44 irq_token=12 count=1
[NET] rx n=2 proto=0x0806 id=0 len=76 b0=0000
```

Notes:

- Two separate second-BAR grants coexist: blk's at 0x81041000, net's at
  0x81042000 — `MAX_MMIO_GRANTS_PER_DEVICE = 2` is per device, so both
  devices keep their own bounded pair.
- `count=1` is one observed delivery inside the window (tx completion);
  rx frames arrived during the drain and still landed through the same
  dispatch path before `cli`.
- `proto=0x0806` = the SLIRP ARP reply — rx proof unchanged (used-ring
  poll), now preceded by the IRQ-observation marker as the profile
  requires.
- Boot continues cleanly past the window: canonical `[KERN] Interrupts
  enabled (STI)` at Phase 10, Phase V userland reached.

## Regressions / negative evidence

- `storage-d3`: **PASS 33/33** (unchanged — blk arm path untouched,
  `bar_size_from_ecam` only widened to `pub(crate)`).
- Absent device (`virtio-net` feature, no net BDF; serial in
  `virtio-net-msix-skip.serial.log`):

  ```
  [NET] virtio-net device not present: SKIP
  ```

  prints verbatim and the boot continues — the SKIP path exits before
  all new code.

- Host suite `kernel/tests/r01a-host`: **1984 passed / 0 failed /
  19 ignored**, incl. new `net_token_claims_alongside_blk_and_vector_
  matches` and `msix_dispatch_counter_records_and_bounds`.
- Kernel check `--features virtio-net` (nightly-2026-09-02, -Zbuild-std):
  clean, no new warnings.

## Limitations (honest)

- No ring-3 consumer: interrupt evidence is dispatch-counter + marker,
  not a parked notification wait; there is no `irq_ack` contract for net
  (MSI-X needs none — the edge write is consumed by the LAPIC EOI).
- Single shared table entry across config/rx/tx (blk model): a config
  or tx delivery is indistinguishable from rx by vector alone.
- The IF window is bounded to the tx/rx polls; deliveries that would
  occur after `cli` are not counted. `count` is a floor, not a total.
- VT-d: MSI-X writes target the LAPIC range and are not second-level
  DMA; interrupt remapping remains off — same posture as blk.
