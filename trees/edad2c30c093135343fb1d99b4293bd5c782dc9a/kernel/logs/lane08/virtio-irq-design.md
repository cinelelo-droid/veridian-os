# Lane-08 design note: let the virtio-blk driver sleep on a notification until a used-ring commit

## Finding — the driver busy-polls `used.idx`

`crates/virtio-blk-driver/src/main.rs`:

- `read_sectors` (L301-315) and `write_sectors` (L395-408) both do:
  `virtio_notify` → spin up to `10_000_000` iterations reading the volatile
  `used_idx` at `OFF_USED+2`, calling `virtio_read_isr` every 1024 spins,
  `core::hint::spin_loop()` in between. `PollTimeout` past the cap.
- No interrupt/notification wait exists anywhere in the crate; the only
  waits are IPC `recv_words` timeouts for the D3b provider/client roles.

The kernel delivery machinery for an IRQ→notification path **already
exists end-to-end**, proven live by init's own IRQ-1 keyboard self-test:

- `SYS_INTERRUPT_BIND` (rdi=Interrupt cap, rsi=Notification cap WRITE,
  rdx=badge) — `syscall/mod.rs:3131-3240`: narrows the IRQ from the cap's
  `(end<<16)|start` range, `ioapic::irq_in_range` bounds it, stores
  `BoundInterrupt{irq, notification, badge}` in `BOUND_INTERRUPTS`
  (`abi.rs:292-300`), programs the IOAPIC RTE `vector = IRQ_BASE(32)+irq`
  masked.
- `interrupt_dispatch` vectors 33..=47 → `trigger_hardware_interrupt`
  (`mod.rs:6942`) → `notif.signal(badge)` → wakes a `BlockedOnNotification`
  waiter with `notification_bits` (`notification.rs:184-240`).
- `SYS_WAIT` on the notification: word non-zero → returns bits at once;
  zero → enqueues and blocks (`mod.rs:2461-2510`). **Latched — a signal
  that lands before the wait is never missed**, which is exactly the
  check-then-sleep race safety the driver needs.
- `SYS_IRQ_ACK` (rdi=Interrupt cap) → `ioapic::unmask` (`mod.rs:4915`).

## Why INTx is rejected (missing machinery)

- QEMU `virtio-blk-pci` device sits at `00:03.0`; PCI INTx on q35 routes
  to GSIs 16–23 → vectors 48–55 — **no IDT entries beyond 47 exist**
  (`idt.rs:255-303` installs ISRs only for 32–47 + IPIs), so those vectors
  cannot dispatch at all.
- `ioapic::configure_irq` hardcodes edge-triggered + active-high; PCI
  INTx is level/low — the RTE would fire inverted or never.
- No ACPI `_PRT` parser exists (`acpi/` = MADT/FADT/HPET/DMAR/IVRS only);
  the kernel's PCI probe does not even read interrupt pin/line — the GSI
  is unknowable without new routing code.
- RTE masking on dispatch + level-trigger needs device-ack ordering
  (ISR read before unmask) — another wrinkle INTx would force.

## Design: MSI-X into the existing IRQ→notification pipeline

MSI-X bypasses the IOAPIC entirely — the guest picks the vector, so pick
one inside the existing dispatch arm and the whole `BOUND_INTERRUPTS →
trigger_hardware_interrupt → notif.signal → SYS_WAIT` path works
unchanged. The fixed IRQ token is a bookkeeping key; the vector is what
actually reaches the CPU.

**IRQ token: 11 → vector 43** (in the 33..=47 arm; unclaimed by any
existing bind — IRQ 1 stays with init's keyboard test).

### Kernel (new code — the missing piece)

1. `virtio/transport.rs`: extend `parse_capabilities` to also capture the
   PCI **MSI-X capability** (id `0x11`): record cap offset, Message
   Control, Table BIR+offset, PBA BIR+offset (structure: control @+2,
   table @+4, pba @+8).
2. At provisioning (`register_device` path / `SYS_VIRTIO_SETUP_QUEUE`):
   - resolve the MSI-X table BAR phys via `ecam` BAR read (QEMU modern
     virtio: table in the same 64 KiB BAR4 grant `0x8000000000` seen in
     the storage serial log);
   - write table entry 0: `msg_addr = 0xFEE0_0000 | (bsp_apic_id<<12)`,
     `msg_addr_hi=0`, `msg_data = 43`, `vector_control = 0` (unmasked);
   - set Message Control bit 15 (MSI-X enable), clear bit 14 (function
     mask);
   - `common_cfg.msix_config` (common+0x10) = 0;
   - in `setup_queue`: `queue_msix_vector` (common+0x1A) = 0 before
     `queue_enable`.
   - device lacks MSI-X / BIR BAR outside the grant → leave vector
     `0xFFFF` and the driver falls back to today's poll (fail-open,
     the poll path stays correct).
   - vIOMMU note: the gate uses `intel-iommu,dma-translation=on` — no
     interrupt remapping — MSI writes target the LAPIC directly; do NOT
     translate the MSI address through the guest IOMMU.

### Contract + init provisioning (new — also missing)

- `shared/src/slot_layout.rs` (frozen ABI — additive, needs policy note):
  `CHILD_CSPACE_VIRTIO_IRQ_NOTIF_SLOT = 6`,
  `CHILD_CSPACE_VIRTIO_IRQ_CAP_SLOT = 7`,
  plus `VIRTIO_BLK_IRQ_TOKEN = 11` (contract constant).
- `init/src/loader.rs::spawn_virtio_driver` (L419-589, same shape as the
  existing endpoint/TCB provisioning): retype a Notification into an init
  slot + `cnode_mint` it to child slot 6; `cnode_mint` a narrowed
  Interrupt cap (range `11..11`, badge `0x000B_000B`) from
  `CSPACE_INTERRUPT_SLOT` to child slot 7 — mirroring the IRQ-1 mint at
  `init/src/main.rs:3057-3069`.

### libveridian (2 trivial wrappers)

`interrupt_bind(irq_cptr, notif_cptr, badge)` → `SYS_INTERRUPT_BIND`;
`irq_ack(irq_cptr)` → `SYS_IRQ_ACK`. (`wait`/`signal` already exist,
syscalls.rs:323/329.)

### Driver (`main.rs`)

```
submit → virtio_notify
first read used.idx; if advanced → done            # fast path, zero syscalls
else:
    interrupt_bind(IRQ_CAP_SLOT, IRQ_NOTIF_SLOT, 0xB1)   # once, at init
    loop N:
        sys_wait(IRQ_NOTIF_SLOT)                        # BlockedOnNotification
        virtio_read_isr(cap)                            # device ack
        irq_ack(IRQ_CAP_SLOT)                           # bookkeeping parity
        if used.idx advanced → done
    → PollTimeout
```

Race safety: `avail_flags` stays 0 (`main.rs:34,91`) → device raises
MSI-X per used commit; commit-before-wait latches notification `word`
→ `SYS_WAIT` returns immediately. Spurious wakes re-check `used.idx` —
harmless. Single in-flight request per `&mut VirtioBlkDriver` and only
the provider thread touches the device post-D3b → single-waiter is safe.

## Open hardening (optional, small)

`SYS_WAIT` has no timeout — the IPC-timeout arm in
`scheduler.rs:2200-2203` matches only `BlockedOnSend/BlockedOnReceive`.
Adding `BlockedOnNotification` to that `matches!` + arming
`arm_ipc_timeout_from_frame` in the SYS_WAIT block path would let the
driver bound each wait (e.g. 5 s) and converge back to `PollTimeout`
instead of parking silently forever on a lost interrupt.

## Verdict

Not implemented here: the kernel's wait-side machinery exists, but the
device-side pieces (MSI-X programming + IRQ-token surfacing) and the
driver's provisioned caps do not — this note is the deliverable.
