# W12 — virtio-net device model for the guest leg

Lane `w12-virtio-net`, branch `impl/w12-virtio-net` off `wave1/integration` @`149f2e06b`.
Status: implemented (device model + host pins); guest probe evidence state
recorded in `docs/tracku/W12_VIRTIO_NET.md`.

## Problem

The "OS utilizável" list names networking. The virtio PCI transport
(`vmm_smoke/src/virtio/pci.rs`), the split-virtqueue engine (`queue.rs`),
and `GuestMem` already exist and are exercised by the console/vsock/blk
models — the missing piece is the §5.1 device on top.

## Decision

1. **`vmm_smoke/src/virtio/net.rs`** — a `VirtioNet<'a>` model in the
   exact `console.rs` pattern: it wraps `VirtioPciDevice<'a, 2>`
   (receiveq + transmitq; `VIRTIO_NET_F_CTRL_VQ` is not offered) and
   adds §5.1.6 header framing. No second virtqueue implementation —
   `pop_avail`/`complete`/`needs_irq` come from `queue.rs`, notify
   decode / MSI-X decision / NEEDS_RESET latching from `pci.rs`.
   `forbid(unsafe_code)`, `no_std`, no alloc.

2. **Guest-visible contract**:
   - PCI: vendor `0x1AF4`, device `0x1041` (`0x1040 + 1`), class
     `0x02 0x00 0x00` (network / Ethernet — what QEMU's `virtio-net-pci`
     reports), subsystem device id `0x0041`.
   - Virtio device id 1, non-transitional modern device.
   - Offered device features: **`VIRTIO_NET_F_MAC` (bit 5) only**. Every
     other §5.1.3 feature is unoffered.
   - Device config = `virtio_net_config` (8 B): `mac` live, `status`
     constant 0 (STATUS unoffered).
   - RX: 12-byte zero header + staged payload into posted writable
     buffers; TX: header skipped, payload to the `NetSink` trait.

3. **Scope bounds (named, deliberate)**: no ARP/IP parsing (the device
   moves frames, the guest stack interprets), no controlq (CTRL_VQ
   unoffered), no offloads (all unoffered), no MRG_RXBUF (one
   header + payload run per chain), ingress staging is a fixed 8 KiB
   FIFO with typed overflow refusal.

4. **Reuse of the r31_2 host surface**: pins build on
   `r31_2::host::{ram, Geom, put_gdesc, post_avail, put_msix_entry}`
   exactly like `r_w11_virtio_blk` — no new harness machinery.

## Evidence

Host pins `kernel/tests/r01a-host/src/r_w12_virtio_net.rs` (15 tests,
all green). The guest `eth0`/DHCP probe leg is K-parked on the tick
bound (the guest cannot reach PCI enumeration before the timer tick —
w12-guest-clock's scope); nothing guest-visible is fabricated.
