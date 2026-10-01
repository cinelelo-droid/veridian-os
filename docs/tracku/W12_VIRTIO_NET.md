# W12-VIRTIO-NET — a virtio-net device for the guest: §5.1 model on the 31.1 transport, header-framed frame mover with MAC cfg

Status: **IMPLEMENTED** on `impl/w12-virtio-net` (base `origin/wave1/integration` @`149f2e06b` — the virtio-blk sweep tip). Gives the guest a network device it can see — the networking item of the "OS utilizável" list, same shape as w11-virtio-blk gave storage. Nothing in the frozen ABI changed: `vmm_smoke` is the test-domain vehicle crate.

## 1. The device — `vmm_smoke/src/virtio/net.rs`

- Two queues: queue 0 = **receiveq** (device fills guest-posted writable buffers with staged ingress), queue 1 = **transmitq** (guest egress). `VIRTIO_NET_F_CTRL_VQ` is never offered — no controlq exists.
- §5.1.4 config image, 8 bytes: `mac` (6 bytes, live) + `status` (2 bytes, constant zero — `VIRTIO_NET_F_STATUS` never offered).
- Offered feature set: `VIRTIO_NET_F_MAC` exactly. `MRG_RXBUF`, `STATUS`, `CTRL_VQ`, `MQ`, `CSUM`, `GUEST_CSUM`, the TSO/UFO families, `CTRL_RX`, `CTRL_VLAN`, `GUEST_ANNOUNCE`, `CTRL_MAC_ADDR`, `VLAN_FILTER`, `MTU`, `RSS`, `HASH_REPORT`, `STANDBY`, `SPEED_DUPLEX`, `NOTIFICATION_DATA`, `VNET_HDR` negotiation variants — all unoffered; a driver asking for one draws the transport's `FeaturesRejected` (spec subset check, device clean).
- Packet framing is §5.1.6: a 12-byte `virtio_net_hdr` (all-zero on RX fill and skipped on TX emit — no offloads are negotiated, so every header field is legitimately zero) followed by raw Ethernet payload bytes.
- Request mechanics per the console/blk doctrine: direction gates (`RxDescNotWritable`/`TxDescWritable`), length gates (`Rx/TxChainTooShort` — a chain must hold at least the header), engine violations pass through as `Transport(Queue(..))` + `DEVICE_NEEDS_RESET`, payload copy failures `Payload`. Well-formed races complete silently.
- RX: staged host→guest ingress (a `push_rx` FIFO, 8 KiB, typed `RxPendingFull` refusal on overflow — never a silent drop) is written into posted buffers as zero-header + payload in order; partial drain across chains keeps the FIFO remainder.
- TX: the header is skipped and payload bytes reach the [`NetSink`] trait verbatim (the K leg binds a pcap-tap recorder; host pins bind a capture vec). Used len 0 — the device writes nothing back.
- `forbid(unsafe_code)`, `no_std`, no alloc — TX chunks through a 512-byte stack buffer; nothing here prints.

## 2. What this model is and is not

The model is a **frame mover**, not a network stack: no ARP/NDP/IP parsing, no checksum, no offloads (all unoffered), no controlq (promiscuous/multicast filters do not exist — the model serves everything staged). That is exactly the virtio contract: the device moves frames; the guest stack interprets them. The K leg's DHCP/ping exchange rides this surface once the guest reaches PCI enumeration (the tick bound, below).

## 3. Evidence

- Host pins: `kernel/tests/r01a-host/src/r_w12_virtio_net.rs` — 15 `#[test]` fns, all green at branch tip: identity/devcfg (PCI id `0x1041`, network class, subsys `0x0041`, 2 queues, mac live/status zero, straddle zeros, cfg-write no-op), feature set + `FeaturesRejected` on unoffered bits, RX fill + partial drain + idle both ways, TX header-strip + idle, every routed violation (direction ×2, short chain ×2, engine passthrough, staging-full), MSI-X Inject/Masked, reset recovery (drops staged ingress, re-serves).
- K leg: **parked**, blocker verbatim — the guest needs the timer tick to advance past delay calibration into PCI bus enumeration before any `virtio_net`/`eth0` probe line can exist; the device-model half is proven host-side, nothing guest-visible is fabricated. The w12-guest-clock lane (pushed) carries the tick source.
