# W12 — virtio-net device model for the Linux-guest leg

Lane `w12-virtio-net`, branch `feat/w12-virtio-net` off
`wave1/integration` + the `corr/w11-virtio-blk` chain (merged at
lane head — the named dependency below). Status: implemented
(device model + leg wiring + host pins); guest probe evidence
state recorded in `docs/tracku/W12_VIRTIO_NET.md`.

## Problem

The Alpine bzImage boots under `vmm_smoke/src/linux_leg.rs` to
`Calibrating delay loop` (w9) and, since the `w11-virtio-blk`
chain, sees a scratch block device — but no network device. The
LDD guest device table names virtio-net `34-K1 / N1` and the
roadmap's N1 net-provider milestone is deferred to Phase 34; the
guest-visible half — a §5.1 virtio-net NIC the kernel can
enumerate — was missing. The virtio PCI transport
(`vmm_smoke/src/virtio/pci.rs`), the split-virtqueue engine
(`queue.rs`), the `GuestMem` flat-slice accessor, the mechanism-1
CF8/CFC host bridge, and the flat guest-RAM window all exist on
the merged corr tip — the missing piece is the §5.1 device on top
plus its bus wiring.

## Decision

1. **`vmm_smoke/src/virtio/net.rs`** — a `VirtioNet<'a>` model in
   the exact `blk.rs`/`console.rs` pattern: it wraps
   `VirtioPciDevice<'a, 2>` (receiveq + transmitq; `VIRTIO_NET_F_MQ`
   is not offered) and adds the §5.1.6 packet state machine. No
   second virtqueue implementation — `pop_avail`/`complete`/
   `needs_irq` come from `queue.rs`, notify decode / MSI-X decision /
   NEEDS_RESET latching from `pci.rs`. `forbid(unsafe_code)`,
   `no_std`, no alloc.

2. **Guest-visible contract**:
   - PCI: vendor `0x1AF4`, device `0x1041` (`0x1040 + 1`), class
     `0x02 0x00 0x00` (network / ethernet — what QEMU's
     `virtio-net-pci` reports), non-transitional subsystem
     `0x0041` (transport-derived).
   - Virtio device id 1, non-transitional modern device
     (`VIRTIO_F_VERSION_1` in the offered transport set).
   - Offered device features: **`VIRTIO_NET_F_MAC` (bit 5) and
     `VIRTIO_NET_F_STATUS` (bit 16) only**. `CSUM`/`GUEST_CSUM`/
     `CTRL_GUEST_OFFLOADS`/`MTU`/`GUEST_TSO*`/`GUEST_UFO`/
     `HOST_TSO*`/`HOST_UFO`/`MRG_RXBUF`/`CTRL_VQ`/`CTRL_RX`/
     `CTRL_VLAN`/`GUEST_ANNOUNCE`/`MQ`/`CTRL_MAC_ADDR` and every
     hash/RSS/USO/RSC bit are not offered — and because
     `VIRTIO_F_VERSION_1` is mandatory on this transport
     (`FeaturesRejected` without it), the packet header is the
     12-byte `virtio_net_hdr_v1` (`flags`/`gso_type`/
     `hdr_len`/`gso_size`/`csum_start`/`csum_offset`/`num_buffers`,
     spec §5.1.6.2) — a legacy driver never reaches FEATURES_OK —
     and there is no controlq (`NUM_QUEUES` reads 2).
   - Device config = `virtio_net_config` reduced to the offered
     set (8 B, spec §5.1.4): `mac` (6 B) + `status` (2 B).
     `max_virtqueue_pairs`/`mtu`/`speed`/`duplex` are absent
     because their feature bits (`MQ`/`MTU`/`SPEED_DUPLEX`) are
     never offered — spec-conformant drivers read only
     negotiated fields.
   - MAC: `02:76:65:72:69:64` — locally administered
     (bit 1 of octet 0) unicast; the five payload octets spell
     ASCII `verid`.
   - `status`: **LINK_DOWN** (`0`). The link-status bit is the
     honest state — no wire exists on this VMM, so the guest sees
     a NIC with no carrier rather than a fabricated
     `VIRTIO_NET_S_LINK_UP`. `S_ANNOUNCE` is never set (feature
     not offered anyway).
   - Two queues: rxq (index 0) + txq (index 1), both depth-128
     max. No controlq.

3. **Packet service**:
   - **Transmit** (`Q_TX`): pop one chain → all descriptors must
     be device-readable, the first must hold the 12-byte header
     (`TxHeaderBad`), `flags == 0` and `gso_type ==
     VIRTIO_NET_HDR_GSO_NONE` (any offload bit is an
     unnegotiated-feature violation `TxFeatureNotNegotiated`) —
     then `backend.tx(frame)` over the post-header bytes
     (copied out through `GuestMem` in desc-bounded chunks), the
     chain completes with `used.len = 0` (the device writes
     nothing guest-side on transmit), and the queue's interrupt
     decision is evaluated. The default leg backend is
     **`W12Wire` — a null sink**: transmit succeeds and counts;
     bytes never leave the VMM (there is no datapath to put
     them on — R-5's named bound holds: this model grows the
     virtio *control* surface, not a network datapath).
   - **Receive** (`Q_RX`): posted buffers are *held*, not
     consumed, while the backend reports no packet
     (`rx_len() == 0`) — spec-faithful: the device fills posted
     buffers when packets arrive, and a device with link down
     delivers none. When the backend has a packet, one pop
     writes the 12-byte VERSION_1 header (`flags=0`,
     `gso_type=NONE`, `hdr_len=0` — nothing negotiated — and
     `num_buffers=1`: every packet lands in one buffer,
     MRG_RXBUF never offered) plus the frame into the
     writable descs (packet truncated at offered space —
     `RxPacketTruncated` counts in `NetStep`), `used.len =
     12 + filled`. All descs device-writable is a routed
     requirement (`RxDescNotWritable`).
   - No config-change interrupts: `status` is fixed LINK_DOWN
     for the device's life; the transport's
     `bump_config_generation` door exists unused.

4. **Backing: `NetBackend` trait** — `tx(&mut self, frame:
   &[u8]) -> Result<(), ()>`, `rx_len(&self) -> usize` (0 = no
   packet pending), `rx_fill(&mut self, dst: &mut [u8]) -> usize`
   (bytes delivered, ≤ `dst.len()`). The K leg binds `W12Wire`
   (null sink / empty source — a device-present probe leg, not a
   datapath). Host pins bind a scripted backend.

5. **Leg wiring** (`linux_leg.rs`) — the second device rides the
   w11 chain's plumbing, generalized the minimum amount:
   - The device sits at **bus 0 dev 3 fn 0** — the next
     virtio-pci function slot after blk's 00:02.0 in the QEMU
     check-boot-smoke topology. `w11_cfg_decode` keeps its name
     and shape but now decodes the dev field into a slot index
     (`0` = blk, `1` = net, dead-bus otherwise) so both devices
     share the CF8/CFC mechanism.
   - The BAR3 (MSI-X) shadow/pin machinery and the cfg
     read/write helpers generalize into device-generic
     `w12_cfg_*` helpers over a `W12PciDev` view
     (`Blk`/`Net` arms forwarding to each model's transport);
     the pinned names `w11_cfg_write`/`w11_cfg_read`/
     `w11_bar3_span` remain as the blk call-site wrappers —
     one code path serves both devices, and the lane-indexed
     splices the corr suite pins are unmodified.
   - **BAR3 pin**: blk keeps `ram_size`; net's internal BAR3 is
     pinned at `ram_size + 0x1000` — one more page inside the
     flat window's coverage (`win_len` reaches `ram_size +
     0x2000` when both commit). Same eager gmem-commit +
     shadow-echo semantics, per-device state (`W12Bar3Leg`).
   - **Notify BAR**: net's notify window is two pages
     (`NOTIFY_MULTIPLIER`-strided per-queue doorbells); the NPF
     arm maps the touched doorbell page by page and services
     the matching queue — the txq page drains `service_tx`, the
     rxq page routes `service_rx` (the kick means "buffers
     posted"; the model's unconfigured-queue routed check and
     a real backend's fill path are reachable from the
     hardware arm — under `W12Wire` the service idles and
     buffers stay held).
   - **Per-exit poll**: the txq drains on every serviced exit
     (doorbell advisory) gated on `queue_engine(Q_TX)` live and
     `!needs_reset` — a missed kick can never stall transmits.
   - The flat window's index-0 `KERNEL_GPA` hole is declared to
     the model the same way (`set_mem_gap`): a descriptor
     overlapping it fails `NetError::MemGap`, never serves the
     scratch stand-in.

6. **Error rulings** (the same two-class split the hostile suite
   pins on console/vsock/blk): every *routed* guest protocol
   violation is a named `NetError` plus `DEVICE_NEEDS_RESET` —
   writable desc on the txq, readable desc on the rxq, header
   desc shorter than 12 bytes or not device-readable, offload
   flags/`gso_type` used without negotiation, descriptor
   overlapping the unbacked window hole, and the transport's own
   notify/queue violations passed through as
   `Transport(..)`. *Execution* outcomes stay completions —
   a backend `tx` failure completes the chain silently
   (transmit is fire-and-forget; there is no status byte in the
   net shape) and `rx_len()==0` simply yields no service.
   Unroutable accesses (decode gated off, GPA outside the notify
   window) pass through as transport errors with the device
   clean.

## Rejected alternatives

- **virtio-mmio (no PCI)** — `queue.rs`'s `GuestMem` needs the
  flat VA window and the mmio trap-and-emulate path would be a
  second, parallel doorbell/BAR story duplicating the w11
  chain's reviewed plumbing. Rejected: strictly more machinery,
  and the review-praised constraint ("no second virtqueue
  implementation") argues for the same transport too.
- **e1000e/e1000 emulation** — QEMU's boot-smoke NIC: register
  surface is ~10× the virtio transport's (descriptor rings,
  MAC/PHY state, auto-negotiation, checksum offloads) and it is
  a native datapath by definition. Rejected: larger device
  surface for the same guest-visible enumeration, plus R-5's
  "no native net datapath" bound is cleaner satisfied by a
  virtio model with a null backend.
- **Link-up status** — `VIRTIO_NET_S_LINK_UP` would let the
  driver claim carrier and open TX/RX "traffic". Rejected:
  dishonest — nothing delivers the frames; LINK_DOWN is the
  truthful register state and the driver still binds the
  device.
- **Kernel-side device** — same ruling as w11-blk: `vmm_smoke`
  is test-domain; zero frozen-ABI change is a lane gate.
- **Doorbell-driven service** — same ruling as w11-blk:
  per-exit `pending_avail` poll on the txq makes kicks
  advisory.
- **Consume-and-complete RX buffers when no packet exists** —
  completing an rx chain with `used.len = 0` would fabricate a
  "no packet" semantic the spec never assigns and burn the
  driver's buffer pool. Rejected: held buffers match real NIC
  behavior with link down.

## Remaining bounds (stated, not hidden)

- **No datapath** — `W12Wire` is a null sink/source by design:
  transmitted frames are counted and dropped, no packet is ever
  received. The virtio control path (negotiation, queues,
  interrupts) is real; the wire is not — R-5's "native net
  datapath never grows a datapath" holds.
- **LINK_DOWN is permanent** — status never flips; a future
  datapath lane would plumb `rx_len`/`rx_fill` and bump
  `status`+config generation through the transport's doors.
- **INTx interrupts undeliverable** — no PIC/IO-APIC-as-PCI-IRQ
  model exists (the ioapic_guest model services HPET pins only).
  MSI-X-armed `Inject{addr,data}` only; `Masked`/`Unmapped`/
  `Disabled` complete chains silently per spec (ISR bit still
  sets).
- **BAR3 probe-lookalike wedge** — the shared helper inherits
  the blk chain's named bound: a *real* base write whose address
  bits are all-ones-in-mask (`0xFFFF_F000`) classifies as a
  size-probe → no commit → MSI-X NPF wedge while queue service
  continues. Reachable only for a `0xFFFFFxxx` base — the
  ROM-space pattern no real allocator picks.
- **BAR3 rewrite can never remap** — a second base write retries
  the window map at the already-occupied pin VA
  (`SYS_VSPACE_MAP_FRAME` refuses occupied VAs), fails the named
  log, and the first committed GPA stands while cfg read-back
  still echoes the new shadow base. One-shot BAR semantics — a
  conformant enumeration writes a BAR once.
- **Dead `eager map failed` NPF arm** — the BAR3 NPF guard is
  unreachable code (the committed-gpa latch is only assigned in
  the success branch); the real failure mode (NPF on a base that
  failed to map) falls through to the generic ept-repeat bound.
  Harmless — stated, not removed (carried from the blk chain's
  ADR verbatim).
- **RX doorbell runs `service_rx`, which idles under the null
  wire** — a kick on qid 0 means "buffers posted"; the leg
  routes the model's service (its unconfigured-queue routed
  check is reachable), and with `W12Wire` there is never a
  packet to fill them — `rx_len() == 0` yields an idle step.
  Held, never silently consumed. The rxq is deliberately not
  added to the per-exit poll — the doorbell is its arm, and an
  idle poll burns exits for nothing.
- **TX header must lead the chain** — the first real descriptor
  must cover the 12-byte header (`TxHeaderBad` below that);
  spec-conformant drivers (Linux virtio_net included) build the
  header at the chain head — a header split across descriptors
  is ruled a violation rather than silently reassembled.
- **Guest probe bound** — Alpine's `linux-virt` builds
  `CONFIG_VIRTIO_NET=m` (module, same as `VIRTIO_BLK`); with no
  initramfs/module loader in this guest, no `ethN` can appear
  even after the tick unblocks PCI enumeration. Device presence
  is proven VMM-side (the PCI function responds, the transport
  negotiates); the `virtio_net` bind line is parked with the
  named blocker in `docs/tracku/W12_VIRTIO_NET.md` — never
  fabricated.
