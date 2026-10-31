# W15-NET-BIND -- the honest virtio-net driver-bind e2e path: the LDD
guest's built-in virtio_net is sent at the enumerated `pci 00:03.0`
function, and the leg measures every leg of the bind with a
register-class transcript (`w15 cf8/cfg/io` prints + the `w15net
done:` census); the scripted wire's one ARP-reply frame arms at the
first rxq doorbell so a guest that posts buffers gets a real packet
delivered into its RAM with a used-ring completion and an MSI-X
InjectDecision. Verdict BOUNDED-ADVANCED: the driver is in the image
and the model serves every staged leg host-side; the run parks
verbatim at the platform bound (`cfc_wr=0` -- no BAR assignment) and
the upstream initcall dead-park.

## 1. What already existed (and this lane pins)

- `vmm_smoke/src/virtio/net.rs` (w12-virtio-net): `VirtioNet` over
  `VirtioPciDevice` with `Q_RX=0`/`Q_TX=1`, `NET_FEATURES` =
  MAC|STATUS (+ transport VERSION_1|INDIRECT|EVENT_IDX), the 8-byte
  devcfg (LEG_MAC `02:76:65:72:69:64` + status LINK_DOWN), the
  `NetBackend` wire surface (`tx_write`/`rx_len`/`rx_fill`),
  `service_tx`/`service_rx` chain service over the split-virtqueue
  engine with the 12-byte `virtio_net_hdr_v1`, used-ring
  completions, `NetChain` records, routed `NetError`s +
  NEEDS_RESET.
- `virtio/pci.rs` (w11): the common-cfg register file (feature
  selects/reads, status ladder, queue select/size/msix-vector/
  enable/notify-off/ring addrs), the `InjectDecision` door
  (`Inject{addr,data}`/`Masked`/`Unmapped`/`Disabled`), ISR at
  IO_BAR+0x38, devcfg at +0x40.
- The w14 MSI-X delivery chain: `Inject{addr,data}` routes through
  `w14_deliver` into `con::Lapic::msi_write` (the DMA-write window
  decode) -- the interrupt half of "packet delivered into guest".
- The leg's net function at PCI `00:03.0` + `w12_notify_map` for the
  BAR1 notify page (`page==nb2` rxq, `page==nb2+0x1000` txq) and the
  uart16550 arm-gated staged-input path (`queue_staged`; the w13
  `queue_input` single-producer stays 1).

## 2. What this lane adds

All edits are `vmm_smoke/src/linux_leg.rs` (test-domain; zero
`kernel/src` + `shared/` bytes):

- `W15NetCensus` -- one counter per staged bind leg: `cfr`/`cfw`
  config-space traffic on the net slot; `ior`/`iow` BAR0 io; the
  common-cfg classes `dfeat` (feature-select+read surface), `acc`
  (driver-feature dwords), `st` (status writes, with `dok`/`fok`
  DRIVER_OK/FEATURES_OK sightings), `qpgm` (queue programming),
  `qen` (nonzero queue-enable writes), `vecw` (MSI-X vector fields),
  `isr` (ISR reads), `dcfg` (devcfg window); the door legs `txk`/
  `rxk` (notify kicks), `rxp` (per-exit rx polls), `used` (served
  chains), `rxf`/`rxb` (frames/bytes into guest buffers), `serr`
  (named service errors), `scq` (staged-script bytes the uart
  accepted); `tr_c8`/`tr_cfg`/`tr_io` the bounded print budgets.
- Bounded traces: `w15 cf8 wr v= n=` (first 24 latch writes), `w15
  cfg rd|wr off= n= v=` (first 16 per direction on the net slot),
  `w15 io rd|wr off= n= v=` (first 24) via `w15_cfg_trace`/`w15_io` +
  the `w15_io_class` register classifier.
- `W12Wire` gains `rx_armed`/`rx_off` + the canned `W15_RX_FRAME`
  (a 42-byte ARP reply: gateway `52:55:0a:00:02:02`/`10.0.2.2` to
  the leg MAC/`10.0.2.15`): `rx_len` reports the frame only once
  armed, `rx_fill` offset-drains it; the first rxq doorbell (buffers
  posted) latches `rx_armed = true` -- kick-arms-the-wire.
- `W15_SCRIPT` -- the guest's real work over the same `queue_staged`
  feed as w14: `echo w15-net`, `ip link set eth0 up`, `ip addr add
  10.0.2.15/24 dev eth0`, `cat /sys/class/net/eth0/address
  /sys/class/net/eth0/operstate`, `udhcpc -n -q -i eth0`, `ping -c1
  -W2 10.0.2.2`, `echo w15-done`; fed on the same RDAI+RTE[4] arm
  gate, counted in `scq`, plumbed through the w15 park service too.
- `w15net_done` prints the whole transcript at the halt waypoint
  (before `w9_halt_census`, which overflows the domain stack) and
  again at the teardown tail: `cfg=`, `io=`, the class counters,
  `txk`/`rxk`/`rxp`, the wire's `txc`/`txb`, `arm`, `rxf`/`rxb`,
  `used`, the inject-door `irq`/`held` off `w14_net`, `serr`, `scq`,
  `nrst` off `transport().needs_reset()`.

## 3. Host pins -- `kernel/tests/r01a-host/src/r_w15_net_bind.rs`

Ten tests (all green post-artifacts):

- `negotiation_reaches_driver_ok` -- the spec 3.1.1 sequence on the real
  `VirtioNet`: offered mask, `0x0F` status readback, `features_ok`,
  `MAC` accepted, two queues, the devcfg MAC bytes, the 0x38/0x40
  region bounds.
- `tx_chain_reaches_model_door` -- a staged guest ARP who-has in a
  one-desc chain: `NetChain{descs:1, qid:Q_TX, bytes:42}`, the wire
  ledger `tx_chunks=1 tx_bytes=42`, used `{0,0,1}`.
- `rx_delivery_into_the_guest` -- the armed scripted frame fills a
  posted writable chain: device-written header (`num_buffers=1`),
  frame byte-true at +12, `used.len=12+42`, `Inject{0xFEE0_0000,
  0x42}` then `Masked` on the masked entry.
- `rx_buffers_hold_until_wire_armed` -- the unarmed wire reports 0
  and posted buffers are HELD (no pop, no used); armed, the same
  chain fills -- the leg's kick-arms-the-wire latch.
- `wire_frame_and_arm_source_anchors` + `census_dispatch_and_done_
  anchors` + `script_is_real_guest_work` -- leg source needles (the
  wire arm, the frame's byte runs, the census/dispatch/print tokens,
  the script contents + `queue_input` single-producer count).
- `guest_config_carries_the_driver` -- stage (a): the recipe's
  `linux.fragment` carries `CONFIG_VIRTIO_NET=y` + `VIRTIO_PCI=y` +
  `PCI_MSI=y` + `INET=y`.
- `carrier_log_verbatim` + `evidence_and_bookkeeping` -- the
  committed log's landed evidence (device-present print, cf8/cfg
  traces, the census line, `Linux version 7.1.13`, the terminal
  marker) + END row/END decl/gitignore negation/sidecar fields.

## 4. Carrier evidence --
`kernel/logs/w15-net-bind/carrier-release.host-smp1-m768.log`

Runner: `tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu
host --smp 1 --memory 768 --release --run-root /tmp/w15nb-run --log
kernel/logs/w15-net-bind/carrier-release.host-smp1-m768.log`; the
LDD payload (buildroot-2026.08, linux 7.1.13, bzImage 14,513,152 B +
initramfs 1,881,600 B). Log sha256
`82a28f70a063e706bfbb5b9506c13cc26c26241c20e822470435d7cb13035ec2`.

Verbatim evidence:

```
[vmm_smoke] w12 virtio-net present: pci 00:03.0 id 0x1041
[vmm_smoke] w15 cf8 wr v=0x80001000 n=4            (dev2 -- the blk)
[vmm_smoke] w15 cf8 wr v=0x80001800 n=4            (dev3 -- the net)
... 24 bounded latch prints across the BDF sweep ...
[vmm_smoke] w15 cfg rd off=0 n=4 v=0x10411af4      (vendor:device)
[vmm_smoke] w15 cfg rd off=10 n=2 v=0x200          (0x0A class-code word: net/eth)
[vmm_smoke] w15 cfg rd off=0 n=2 v=0x1af4          (vendor)
[vmm_smoke] w15 cfg rd off=2 n=2 v=0x1041          (device)
[vmm_smoke] w15 cfg rd off=14 n=1 v=0x0            (0x0E header-type byte)
[guest] [  201.681498] Serial: 8250/16550 driver, 4 ports, IRQ sharing enabled
[vmm_smoke] w4 guest halt after exits=33856
[vmm_smoke] w13 pci done: cf8_wr=87 cf8_rd=2 cfc_wr=0 cfc_rd=84 hb=9 blk=6 net=5 rng=5 absent=59 dis=0 mal=0 ro=0
[vmm_smoke] w15 done: kernel_hi=1 user_exits=0 init_exits=0 first_rip=0xffffffffffffffff @exit=0 last_rip=0x0
[vmm_smoke] w15net done: cfg=5,0 io=0,0 dfeat=0 acc=0 st=0 dok=0 fok=0 qpgm=0 qen=0 vecw=0 isr=0 dcfg=0 txk=0 rxk=0 rxp=0 txc=0 txb=0 arm=0 rxf=0 rxb=0 used=0 irq=0 held=0 serr=0 scq=0 nrst=0
[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
```

## 5. Parked items (named, verbatim)

- **Stage (b) -- negotiation to DRIVER_OK: PARKED upstream of the
  net model, twice-bound.** (i) The guest's enumeration probed the
  function (the five `w15 cfg rd` reads above, `net=5`) but the run
  records `cfc_wr=0` -- zero config-space writes, so BARs are never
  assigned; `io=0,0` and every common-cfg class counter is zero.
  The identical `cfc_wr=0` holds on the committed Alpine carrier,
  and the log records `PCI: Using host bridge windows from ACPI`
  -- windows consumed, not absent; the park in (ii) precedes any
  cfg write on ANY function, so `cfc_wr=0` is explained by the
  pre-write-phase park and host-bridge window usability is
  untested on this run -- not the driver or the model.
  (ii) The guest then dead-parked mid-initcall at `Serial: 8250/16550
  driver, 4 ports` -- the same `pv_native_safe_halt`-class bound
  w14-virtio-blk-e2e named (kernel_init's wait needs a tick;
  interrupt delivery is upstream) -- `user_exits=0`, `Run /init`
  never printed, `scq=0`.
- **Stage (c) -- a Tx chain to the model door: PARKED at (b).**
  `txk=0 txc=0 txb=0`.
- **Stage (d) -- Rx delivery into the guest: PARKED at (b).**
  `rxk=0 rxp=0 arm=0 rxf=0 rxb=0 used=0 irq=0 held=0` -- the wire
  never armed, no completion ran.
- **Alpine virtio_net bind** -- `CONFIG_VIRTIO_NET=m` + static-init
  initramfs (no module loader): impossible on this VMM; named park.
- **`W15_RX_FRAME` single-frame wire** -- one frame drained once per
  arm; multi-packet semantics out of scope.
- **Trace budgets** -- cf8 first-24, cfg first-16/direction, io
  first-24/direction; census counters stay exact past the caps.

## 6. Gates + sidecar

- Serial suite (own pins green), `bash tools/check-abi-freeze.sh`,
  `cargo check -p veridian-kernel --target x86_64-unknown-none` +
  `cargo +nightly-2026-09-02 check -p vmm_smoke --target
  x86_64-unknown-none`, rustfmt on the files this lane
  authored/edited, US-ASCII on authored lines. Verbatim tails +
  EXPECTED-RED classification:
  `kernel/logs/solo-integration/w15-net-bind.cmd.txt`.
- TRACK-U +1 END row (611->612); lib.rs x3 admits (sorted MODS
  insert after `r_w15_initramfs_console`, sorted ROWS insert after
  `| w15-initramfs-console |`, END decl `pub mod r_w15_net_bind;`).
