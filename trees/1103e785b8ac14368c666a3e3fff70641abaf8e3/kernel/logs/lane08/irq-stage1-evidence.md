# Lane 08 — IRQ-driven completion path, stage 1 (MSI-X + notification wait)

Status: code landed + host-verified. QEMU evidence line at bottom reflects
the actual run for this commit.

## What landed

### Shared ABI (`veridian-shared`)
- `shared/src/slot_layout.rs` — `VIRTIO_BLK_IRQ_TOKEN = 11` (the fixed
  bookkeeping token; dispatch recovers it as `vector - IRQ_BASE` =
  `43 - 32`), `CHILD_CSPACE_VIRTIO_IRQ_NOTIF_SLOT = 6`,
  `CHILD_CSPACE_VIRTIO_IRQ_CAP_SLOT = 7`.
- `shared/src/virtio_irq_wait.rs` — the drain-then-ack bounded wait
  ladder (`wait_for_used_idx`) shared verbatim between the ring-3
  driver and the host test suite: fast-path drain -> bounded
  `SYS_WAIT` loop (drain, then ack, per wake) -> `FallBackToPoll` on
  timeout/error/max-waits so a dead line can never wedge the driver.
- `shared/src/syscall_abi.rs` — `SYS_WAIT` r15 = timeout in
  microseconds (0 = indefinite, unchanged), and the new syscall
  numbers for `SYS_INTERRUPT_BIND`/`SYS_IRQ_ACK` wrappers.

### libveridian
- `interrupt_bind(irq_cap, notif, badge)`, `irq_ack(irq_cap)`,
  `wait_timeout(notif, mask, timeout_us)` wrappers; re-exports of the
  new slot constants in `types.rs`.

### Kernel
- `kernel/src/virtio/msix.rs` (new, pure): MSI-X capability decode
  (table/PBA BIR+offset, message-control table size), table-entry
  encode (`0xFEE0_0000 | apic<<12` address, vector data, unmasked
  control), `table_entry_in_grant` bounds check — every table/PBA
  access is validated against the broker-granted BAR extent, never
  trusted from the device's BIR fields.
- `kernel/src/virtio/transport.rs` — `VirtioPciDevice.msix: Option<MsixCap>`
  parsed alongside the vendor caps (missing/truncated cap -> `None`,
  device stays pollable); `setup_queue`/`clear_queue` carry the queue
  MSI-X vector (`0xFFFF` unmaps on clear).
- `kernel/src/virtio/boot_selftest.rs` — `program_msix_queue0`:
  writes common-cfg `msix_config` = entry 0, programs table entry 0
  inside the granted BAR, enables MSI-X in the config-space message
  control, claims IRQ token 11, and stamps `msix_queue_vector` on the
  handoff entry. Fail-open: any refusal logs `[PHASE4] virtio msix
  SKIP reason=...` and leaves the driver on bounded polling.
- `kernel/src/virtio/handoff.rs` — `msix_queue_vector: Option<u8>` on
  `VirtioDeviceEntry` + `set_msix_queue_vector`.
- `kernel/src/syscall/abi.rs` — `IrqDelivery::{IoApic, Msix}`,
  `BoundInterrupt.delivery`, `MSIX_IRQ_TOKENS` claim registry
  (refuses out-of-dispatch-arm tokens and tokens already bound),
  delivery-aware masking in `sweep_dead_irq_bindings` /
  `unbind_irq_if_dead` (MSI-X bindings never touch the IOAPIC).
- `kernel/src/syscall/mod.rs` — `SYS_INTERRUPT_BIND` marks
  claimed-token bindings `IrqDelivery::Msix` and skips IOAPIC
  programming for them; `SYS_IRQ_ACK` skips the unmask for MSI-X;
  `SYS_WAIT` honours the r15 timeout (0 = indefinite);
  `SYS_VIRTIO_SETUP_QUEUE` propagates the queue MSI-X vector.
- `kernel/src/arch/x86_64/idt.rs` — dispatch masks the IOAPIC line
  only for `IrqDelivery::IoApic`; MSI-X still delivers the
  notification + LAPIC EOI.
- `kernel/src/sched/scheduler.rs` — `BlockedOnNotification` threads
  participate in the timeout sweep so a bounded `SYS_WAIT` wakes.

### init (`init/src/loader.rs`)
- Retypes a Notification into child slot 6 and mints a narrowed
  Interrupt cap (token 11, badge `0xB1`) into child slot 7 via
  `cnode_mint` before spawning `virtio_blk_driver.elf`.

### Driver (`crates/virtio-blk-driver/src/main.rs`)
- `irq_armed` state; `interrupt_bind` once during init — refused bind
  (unprovisioned spawn, unclaimed token, full registry) leaves the
  driver on the unchanged bounded poll.
- `await_completion` runs the shared ladder: drain used ring ->
  bounded `wait_timeout` (2 s) -> drain+ack per wake -> after 8
  bounded waits or any wait/ack failure, `irq_armed = false` and the
  request completes via the original bounded poll. The queue is
  armed before the bind (MSI-X vector programmed inside
  `SYS_VIRTIO_SETUP_QUEUE`), so the first notify can deliver.

### Host tests (`kernel/tests/r01a-host`)
- New `src/virtio_irq.rs` (19 tests): MSI-X cap decode incl.
  absent/truncated -> `None`; entry encode; table-in-grant bounds
  failures; queue-word sentinel mapping; enable-bit write; token
  claim/duplicate/registry bounds; claim refused over a live IOAPIC
  binding; sweep masks only IOAPIC lines; live MSI-X binding survives
  sweep; the full wait ladder incl. fast-path no-wait, drain-before-
  ack ordering, spurious-wake re-wait bounded by `max_waits`, and
  timeout/failure -> `FallBackToPoll`; notification latch semantics
  (signal-before-wait consumed by the next wait — the race the
  check-then-sleep ordering relies on).
- `src/sec13_vspace_hygiene.rs` — five `BoundInterrupt` literals
  gained `delivery: IrqDelivery::IoApic` (those tests exercise real
  lines).

## Verification

| Step | Result |
|---|---|
| `cargo check -p veridian-shared` | clean |
| `cargo check -p veridian-kernel` (default) | clean (pre-existing warnings) |
| `cargo check -p veridian-kernel --features storage-d1` | clean (pre-existing warnings) |
| `cargo check -p virtio-blk-driver` (+ `--features storage-d1`) | clean |
| `cargo check -p libveridian` / `-p init` | clean |
| `r01a-host` suite (`--features iommu-program`) | **1799 passed / 0 failed**; all 19 `virtio_irq` tests green |

## Ordering arguments the design relies on

1. **claim-before-bind**: `claim_msix_token(11)` runs in
   `run_boot_test` before STI/userspace; the driver's later
   `SYS_INTERRUPT_BIND` therefore records `IrqDelivery::Msix` instead
   of programming a stray masked RTE for a GSI that never fires.
2. **drain-then-ack**: the used ring is re-read before every
   `SYS_IRQ_ACK`, so a completion racing the ack is still observed.
3. **latched notification**: a signal landing between the last drain
   and `SYS_WAIT` entry is latched by `Notification::wait` — the
   check-then-sleep ordering cannot lose the wake.
4. **bounded wait**: r15 timeout turns a dead line into
   `FallBackToPoll`; `irq_armed` latches off permanently on any
   wait/ack failure.
5. **no IOAPIC for MSI-X**: dispatch/ack/sweep all gate IOAPIC
   masking on `delivery == IoApic`.

## Runtime evidence

- storage-d3 QEMU run: **PASS 33/33** — see `irq-stage1-d3.serial.log`
  and `irq-stage1-d3.gate.txt` in this directory.
- `[PHASE4] virtio msix SKIP reason=TableBarNotGranted table_bir=1
  table_off=0x0 pba_bir=1 pba_off=0x800 grant_bar=Ok(4)` — QEMU's
  virtio-blk-pci keeps its MSI-X table in a dedicated BAR1; the broker
  grant covers only BAR4. The fail-closed refusal is correct — this is
  the documented missing seam: MSI-X requires the broker to grant the
  device's MSI-X BAR (a second-BAR grant model).
- The token was therefore never claimed, and the driver's
  `SYS_INTERRUPT_BIND` took the IOAPIC arm (`Bound IRQ 11 (IoApic)`).
  Q35 routes slot-3 INTA to GSI 11, so real INTx interrupts deliver.
- `[BLK] irq wake path live` — a parked wait was woken by the IRQ:
  the interrupt → notification → blocked-thread → drain/ack path is
  exercised end-to-end at runtime. No `irq path disabled` line
  appeared; IRQ mode never fell back.
- Two earlier runs this session stalled at marker 20/33 because
  vfs_server's 512-round `blk` lookup could expire before the driver
  finished its evidence sequence (registration is deliberately last).
  Both lookup bounds were raised to 65536 — the site comment always
  required the rendezvous to outlast the partner's init.
