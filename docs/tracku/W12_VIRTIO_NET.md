# W12-VIRTIO-NET — a virtio-net device for the Alpine guest: §5.1 device model on the 31.1 transport, second function on the CF8/CFC bridge, null-wire backend; guest `virtio_net`/`ethN` probe leg attempted verbatim (or named-bound parked)

Status: **IMPLEMENTED** on `feat/w12-virtio-net` (base
`origin/wave1/integration` + the `corr/w11-virtio-blk` chain,
merged at lane head). The lane gives the Alpine Linux guest a
second PCI virtio function — a network device it can enumerate —
on top of the same transport, engine, flat window, and host
bridge the blk chain landed. Nothing in the frozen ABI changed:
`vmm_smoke` is the test-domain vehicle crate.

## 1. The device — `vmm_smoke/src/virtio/net.rs`

- Two queues (`NET_NQ == 2`): rxq (index 0) + transmitq (index 1);
  `VIRTIO_NET_F_MQ`/`CTRL_VQ` are never offered — `NUM_QUEUES`
  reads 2 and there is no controlq.
- §5.1.4 config image reduced to the offered set, 8 bytes: `mac`
  (6 B, `02:76:65:72:69:64` — locally administered, ASCII
  "verid") + `status` (2 B, permanently `0` = LINK_DOWN — the
  honest register state for a NIC with no wire; `S_ANNOUNCE`
  never set, its feature unoffered).
- Offered feature set: `TRANSPORT | VIRTIO_NET_F_MAC |
  VIRTIO_NET_F_STATUS` exactly. CSUM/GUEST_CSUM/MTU/GUEST_TSO*/
  MRG_RXBUF/CTRL_* and every hash/RSS bit are not offered; and
  `VIRTIO_F_VERSION_1` is transport-mandatory, so the packet
  header is the 12-byte `virtio_net_hdr_v1` (`num_buffers`
  present, spec §5.1.6.2).
- Transmit (§5.1.6.3.1): pop one chain → every desc must be
  device-readable (`TxDescNotReadable`), the first must hold the
  12-byte header (`TxHeaderBad`), `flags == 0` and `gso_type ==
  NONE` (`TxFeatureNotNegotiated`) — all checked before a byte
  moves — then the post-header frame streams to
  `backend.tx_write` in ≤1518-byte chunks through a stack bounce
  buffer, the chain completes with `used.len = 0`, and the
  queue's interrupt decision is evaluated.
- Receive (§5.1.6.3.2): while `rx_len() == 0` the service is an
  idle step — posted buffers are **held**, never consumed, never
  zero-completed (the spec assigns no "no packet" completion).
  With a packet pending: all-writable chain (`RxDescNotWritable`,
  `RxHeaderBad`), the 12-byte VERSION_1 header (zeroed fields,
  `num_buffers = 1`) + `rx_fill` bytes into
  the desc space, `used.len = 12 + filled`, `NetChain.truncated`
  flags `filled < want` (`want` captured before the fill drains
  the backend — the pin suite's truncation leg depends on it).
- Two-class error split, same as console/vsock/blk: routed
  violations → named `NetError` + `DEVICE_NEEDS_RESET`; a backend
  `tx` failure completes the chain silently (net has no status
  byte). Engine/notify failures pass through as
  `NetError::Transport(..)` with the transport's own latching.
- `NetBackend` trait: `tx_write()`/`rx_len()`/`rx_fill()` — the
  wire itself is the caller's. The K leg binds `W12Wire` (a null
  sink/source — the device-present probe leg; R-5's "no native
  net datapath" bound holds: this model grows the virtio control
  surface, not a datapath). Host pins bind a scripted backend.
- `set_mem_gap(lo, hi)` — the leg declares the flat window's
  index-0 `KERNEL_GPA` hole; a descriptor overlapping it fails
  `NetError::MemGap`, never serves the scratch stand-in.
- `forbid(unsafe_code)`, `no_std`, no alloc.

## 2. The leg glue — `vmm_smoke/src/linux_leg.rs`

- **Second PCI function**: net sits at bus 0 dev 3 fn 0 — the
  next virtio-pci slot after blk's 00:02.0. `w11_cfg_decode`
  keeps its name/shape but decodes the dev field to a slot index
  (0 = blk, 1 = net, dead-bus otherwise) so both share the
  CF8/CFC mechanism.
- **Device-generic cfg machinery**: `w12_cfg_write`/`w12_cfg_read`
  run the BAR3 shadow+pin leg over a `W12PciDev::{Blk,Net}` view;
  `w11_cfg_write`/`w11_cfg_read` remain as the pinned blk call
  sites — one code path serves both devices and the corr suite's
  lane-indexed splices (`sh[lane] = val.to_le_bytes()[i]`,
  `eff[i] = pin[lane]`, `bytes[i] = sh[lane]`) are preserved
  verbatim.
- **BAR3 pin**: net's internal MSI-X page is pinned at
  `ram_size + W12_BAR3_PIN_OFF` (`+0x1000` — one page above
  blk's); `win_len` reaches `ram_size + 0x2000` when both commit.
  Same eager gmem-commit + shadow-echo semantics, per-device
  state (`w12_bar3_*`). The inherited bounds (probe-lookalike
  `0xFFFF_F000` wedge, rewrite-never-remaps, dead `eager map
  failed` NPF arm) are named in the ADR verbatim.
- **Notify BAR**: two pages (`NOTIFY_MULTIPLIER` per queue);
  the NPF arm maps each doorbell page on first touch and tracks
  them in a bitmask (`w12_notify_map`, re-keyed to a moved base
  via `w12_notify_base`) — a single "currently mapped" cursor
  would re-map an already-mapped page and trip the map-failure
  bound. A txq-page hit runs `w12_service`; an rxq-page hit
  routes `w12_service_rx` — the kick posts buffers, so the
  model's `service_rx` runs (its unconfigured-queue routed
  check is reachable); under the null wire the service idles
  and buffers stay held.
- **Per-exit poll**: the txq drains on every serviced exit
  gated on `queue_engine(Q_TX)` live + `!needs_reset` — kicks
  are advisory under this harness, a missed kick can never
  stall transmits.
- **Census**: `w12 done: present= tx_chunks= tx_bytes=
  needs_reset= notify_pages=` closes the run.

## 3. Device present, guest bind parked — the honest evidence line

`linux_leg` prints `[vmm_smoke] w12 virtio-net present: pci
00:03.0 id 0x1041` when the flat window committed (the device
needs no scratch image — the wire is null by design). The
guest-side `virtio_net`/`ethN` bind is **parked** with two named
blockers: (a) the guest still needs the timer tick to advance
past `Calibrating delay loop` into PCI enumeration — the
w10-guest-tick lane's live scope; (b) Alpine's `linux-virt`
builds `CONFIG_VIRTIO_NET=m`, so even enumerated, no module can
bind without an initramfs/module loader. Device presence is
proven VMM-side — the PCI function responds, the transport
negotiates. Never fabricated.

## 4. Gates + bookkeeping

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<repo> cargo test --manifest-path
  <repo>/kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh` — zero `kernel/src`/`shared`
  bytes.
- `cargo check -p veridian-kernel -p vmm_smoke --target
  x86_64-unknown-none`.
- `init/src/loader.rs` `stage_span` re-measured on the union
  ELF: 70 PT_LOAD pages + 4 stack + DDENV = demand 75, band
  `3888..3963` inside the same fence headroom.
- KVM carrier leg: `tools/run-w3-linux-guest-r2.sh
  --linux-guest-carrier --cpu host --smp 1 --memory 512
  --release` — verbatim tails in
  `kernel/logs/solo-integration/w12-virtio-net.cmd.txt`.
- TRACK-U END row `| w12-virtio-net |`; lib.rs sorted
  MODS/ROWS admits + END `pub mod r_w12_virtio_net;`.
