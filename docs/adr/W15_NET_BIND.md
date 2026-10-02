# W15 -- virtio-net driver bind + first packet e2e path

Lane `w15-net-bind`, branch `feat/w15-net-bind` off
`wave1/integration` @`892c9e006`. Status: implemented (leg census +
register-class traces + scripted wire + staged guest script + host
pins); carrier evidence recorded in `docs/tracku/W15_NET_BIND.md`.
Verdict: BOUNDED-ADVANCED -- stage (a) is closed (the driver is in
the image), stages (b)-(d) park UPSTREAM of the net model with every
bound measured verbatim in the committed log.

## Problem

The virtio-net device model merged with `w12-virtio-net`
(`vmm_smoke/src/virtio/net.rs` over the 31.1 transport
`virtio/pci.rs` + split-virtqueue engine `virtio/queue.rs`, with the
w14 MSI-X door + `msi_write` dest-decode behind it), and the leg
enumerates it at PCI `00:03.0` (`id 0x1041`) -- but nothing had ever
driven the bind path end-to-end: no guest negotiation, no queue
programming, no Tx descriptor chain through the model door, no Rx
packet delivered into guest memory. The staged questions this lane
was sent to answer honestly:

(a) does the guest .config carry `virtio_net` at all;
(b) does the driver negotiate features and set DRIVER_OK;
(c) does a Tx descriptor chain reach the model door;
(d) can the model deliver an Rx packet INTO the guest (used-ring
    completion + interrupt door).

The w14 blk e2e lane had already measured the standing upstream
frontier: the LDD guest dead-parks mid-initcall (its last line is
`Serial: 8250/16550 driver, 4 ports`) because kernel_init sleeps on
a wait whose tick never arrives -- interrupt delivery is still a
sibling-lane bound, not net-model territory.

## Decision

1. **No new device-model code.** The merged `net.rs` already is the
   spec surface a bind needs: two queues (`Q_RX=0`, `Q_TX=1`),
   `NET_FEATURES` = MAC|STATUS over the transport's
   VERSION_1|INDIRECT|EVENT_IDX, the 8-byte devcfg (leg MAC
   `02:76:65:72:69:64`, LINK_DOWN), `service_tx`/`service_rx` over
   the 12-byte `virtio_net_hdr_v1`, used-ring completion, and the
   `InjectDecision` door. The lane's model contribution is *proof*,
   not code: the `r_w15_net_bind` pins drive the real `VirtioNet`
   through the exact register sequence a Linux driver performs --
   BARs, the status ladder, feature ack, queue programming, enable
   -- and assert `DRIVER_OK` readback, the ARP frame through
   `tx_write`, the device-written header + used entry + `Inject`
   decision on rx.

2. **Guest vehicle: the LDD (Buildroot) guest -- the only payload
   where bind is possible.** `tools/linux-guest/build.sh` (pinned
   buildroot-2026.08) produces
   `target/linux-guest/{bzImage,initramfs.cpio}`: linux 7.1.13 with
   `CONFIG_VIRTIO_NET=y` + `CONFIG_VIRTIO_PCI=y` built in and a
   busybox initramfs carrying `ip`/`udhcpc`/`ping`. Alpine stays the
   named park: `CONFIG_VIRTIO_NET=m` + a static-init initramfs with
   no module loader = no bind, ever (the same ruling w14 made for
   `CONFIG_VIRTIO_BLK=m`).

3. **Evidence = the register-class transcript, not assertions.**
   The leg instruments the net function end-to-end: every 0xcf8
   latch write prints `w15 cf8 wr v= n=` (first 24); every cfg
   read/write routed to the slot prints `w15 cfg rd|wr off= n= v=`
   (first 16 each); every BAR0 io access prints `w15 io rd|wr
   off= n= v=` (first 24) and lands in the `W15NetCensus` register
   classes -- `dfeat` the device-feature surface, `acc` the driver-
   feature dwords, `st` the status byte with `dok`/`fok` the
   DRIVER_OK/FEATURES_OK write sightings, `qpgm` queue programming
   and `qen` nonzero queue-enable writes, `vecw` MSI-X vector
   fields, `isr` ISR reads, `dcfg` the devcfg window. The notify
   path counts `txk`/`rxk` doorbell kicks and `rxp` per-exit rx
   polls; `txc`/`txb` read the wire's own counters; `arm` is the
   scripted-frame latch; `rxf`/`rxb` count frames/bytes delivered
   into guest buffers; `used` counts completions across both queues;
   `irq`/`held` read the inject-door dispositions off `w14_net`;
   `serr` named service errors; `scq` the staged-script bytes the
   uart accepted; `nrst` the NEEDS_RESET latch. One `w15net done:`
   line at the halt waypoint and again at the teardown tail is the
   whole transcript.

4. **The scripted wire arms at the first rxq doorbell** -- the
   honest model of a NIC whose host side delivers when the guest
   posts receive buffers. `W12Wire` gains `rx_armed`/`rx_off`; the
   first rxq kick (buffers posted = the guest's receive path up)
   latches the wire live, and `rx_len`/`rx_fill` then drain the
   canned `W15_RX_FRAME` -- a 42-byte ARP reply, gateway
   `52:55:0a:00:02:02`/`10.0.2.2` answering `02:76:65:72:69:64`/
   `10.0.2.15` -- exactly once; the second packet is the named
   bound.

5. **The staged script is real console work** -- `W15_SCRIPT` rides
   the same arm-gated `queue_staged` feed as w13/w14 (the w13
   `queue_input` single-producer count stays 1):
   `ip link set eth0 up` -> `ip addr add 10.0.2.15/24` -> `cat` the
   driver's `address`/`operstate` sysfs -> `udhcpc -n -q` ->
   `ping -c1 -W2 10.0.2.2`, bracketed by `w15-net`/`w15-done`
   markers. `scq` reports the bytes the uart accepted; a guest that
   dies before `/init` honestly yields `scq=0`.

## The measured run -- `kernel/logs/w15-net-bind/carrier-release.host-smp1-m768.log`

Stage answers, verbatim:

- **(a) driver present: YES.** `linux.fragment` carries
  `CONFIG_VIRTIO_NET=y`, `CONFIG_VIRTIO_PCI=y`, `CONFIG_PCI_MSI=y`,
  `CONFIG_INET=y` (pinned host-side).
- **(b) negotiation: PARKED upstream of the model, twice-bound.**
  The guest's enumeration probed the function -- the committed `w15
  cfg rd` transcript prints DECIMAL offsets (`print_u64` is
  base-10): `off=0 n=4 v=0x10411af4` (the vendor:device dword),
  `off=10 n=2 v=0x200` (cfg byte 0x0A -- the class-code word:
  class 0x02 network / subclass 0x00 ethernet), `off=0 n=2
  v=0x1af4`, `off=2 n=2 v=0x1041`, `off=14 n=1 v=0x0` (cfg byte
  0x0E -- the header-type byte) (`w13 pci done: ... net=5`). An
  ID-only probe -- vendor:device dword, class word, vendor word,
  device word, header byte; enumeration stopped before BAR space
  was ever read -- but the whole cfg ledger closes `cfc_wr=0`: no
  guest config-space write of any kind landed, so BARs were never
  assigned and the common-cfg io surface is untouched (`io=0,0`;
  `dfeat=0 acc=0
  st=0 dok=0 fok=0 qpgm=0 qen=0 vecw=0 isr=0 dcfg=0`). The same
  `cfc_wr=0` shape holds in the committed Alpine run, and the log
  records windows consumed (`PCI: Using host bridge windows from
  ACPI` + `PCI: Using E820 reservations for host bridge
  windows`), not absent. Deeper still: the guest dead-parked
  mid-initcall at `Serial: 8250/16550 driver, 4 ports` (`w4
  guest halt after exits=33856`, `user_exits=0`) -- the same
  `pv_native_safe_halt` bound w14 named -- before ANY config-space
  write ran on ANY function: `cfc_wr=0` is fully explained by the
  park before the write phase; whether the host-bridge windows
  could have assigned is untested on this run -- so even an
  assigned BAR could not have reached the script.
- **(c) Tx chain: PARKED at (b).** `txk=0 txc=0 txb=0` -- no queue
  programming, no doorbell, no frame.
- **(d) Rx delivery: PARKED at (b).** `rxk=0 rxp=0 arm=0 rxf=0
  rxb=0 used=0 irq=0 held=0` -- the wire never armed, nothing was
  delivered, no inject decision was ever consulted.

Both parks are honest: every counter is a real class-then-print arm
on the live dispatch (nothing synthesizes a nonzero), and the host
pins prove the model serves each leg the moment a guest reaches it
-- negotiation to `DRIVER_OK`, the ARP-request bytes through
`tx_write`, the scripted frame into guest RAM with the
`num_buffers=1` header, `used.len=12+42`, `Inject{0xFEE0_0000,
0x42}`. The bound is attributable to the guest side, not the device.

## Rejected alternatives

- **Drive the bind host-side and call the lane done.** The w12 pins
  already prove model obedience; this lane exists to measure where
  the REAL guest's bind stalls. The transcript is the contribution.
- **Inject the frame unconditionally.** A wire that fills before
  the guest posts buffers would fabricate a delivered record for a
  driver that never asked; the arm-on-first-kick latch keeps
  `arm=0 rxf=0` the honest bound.
- **Feed `queue_input` directly.** The w13 ruling: the arm is
  single-producer; `queue_staged` is the park-safe feed, counted via
  `scq`.
- **Change kernel/ACPI to publish windows, or splice a BAR.** Zero
  `kernel/src` bytes on this lane (vmm_smoke is test-domain); the
  resource-window leg belongs to the irq/ACPI lanes -- named, not
  hacked.

## Remaining bounds (stated, not hidden)

- BAR assignment + the whole common-cfg negotiation: bound at
  `cfc_wr=0` (zero guest cfg writes under both payload worlds);
  `io=0,0` and every class counter zero are the verbatim record.
- Guest mid-initcall dead-park at `Serial: 8250` (`w4 guest halt
  after exits=33856`, `user_exits=0`) -- the interrupt-delivery
  frontier upstream of `/init`; the staged script unfed (`scq=0`).
- `W15_RX_FRAME` is one frame, drained once per arm; multi-packet
  wire semantics are out of scope by design.
- `irq`/`held` count inject-door dispositions only on completions --
  zero is the honest count when no completion ran.
- The cf8/cfg/io prints are bounded traces (24/16/24); the census
  counters stay exact past the print caps.
