# w22-virtio-console -- a second virtio device class end-to-end

Successor lane dispatched on `feat/w22-virtio-console` off
`wave1/integration`. Goal: virtio-console (virtio 1.x legacy,
device id 3 / transitional pci id `0x1003`) working end-to-end in
the guest -- probe PCI fn `00:05.0`, negotiate
FEATURES_OK+DRIVER_OK, open `/dev/hvc0`, and run a real byte
exchange to a named host-side sink. The lane exercises the
multi-device path (a fourth virtio fn binding alongside
blk+net+rng) and a new device class's config/interrupt plumbing.
All work is model-side + guest-observable; zero kernel/src bytes.

## Mechanism

Model side (`vmm_smoke`, all behind `w22-virtio-console`; the
feature-off build is byte-identical to the parent):

- `vmm_smoke/src/virtio/console.rs` (phase 31.3): `VirtioConsole`
  over `VirtioPciDevice<'a, 2>` -- the sec 5.3 two-queue device,
  `Q_RX`/`Q_TX`, `CONSOLE_PCI_ID = 0x1043`, the 12-byte device
  config (cols/rows), `push_rx` staging into a 4 KiB FIFO, and
  the `ConsoleSink` emit door the host log rides on. This lane
  adds the siblings' `MemGap` ruling verbatim (`set_mem_gap`, the
  overlap check inside both service paths) -- a descriptor
  reaching the leg-injected unbacked hole fails routed, never
  copies a scratch stand-in.
- `vmm_smoke/src/boot/pcihost.rs`: `DEV_VIRTIO_CONSOLE = 5` (pci
  `00:05.0`), `PciFunc::VirtioConsole`, the route arm, and the
  `PciCensus::con` field -- all cfg-gated, so a feature-off bus
  still decodes exactly three virtio functions.
- `vmm_smoke/src/linux_leg.rs`: cfg-decode slot `4` in
  `w11_cfg_decode`; `W12PciDev::Con` + the cfg read/write
  dispatch arms; `w13_pci_census`'s `con=` print; the io-BAR hit
  chains on both the read and write paths (`con_hit` after
  blk/net/rng, inside the final `else` so `#[cfg]` can sit on it);
  two notify-BAR doorbell pages (`NOTIFY_MULTIPLIER = 0x1000`,
  q0 RX + q1 TX) with NPF -> lazy gmem map -> `w22 bell q=N`
  service; per-doorbell and serviced-exit/park drains; and the
  `w22con done:` census.
- The byte exchange, honest both directions:
  - host->guest: `W22_RX_GREET` = `w22-con-rx e2e-mark-0x022\n`
    (26 bytes) is `push_rx`-staged at construction; the guest's
    first posted RX chain takes it (`w22 rx head=0 bytes=26`).
  - guest->host: the persona's hvc0 writes drain `TX_CHUNK`-wise
    through `w22_service_tx` into `W22ConSink`, which assembles
    one `[VMM][hvc0] <line>` per guest text line and counts bytes
    and lines.
- The ~4.3 KiB model + cfg live in `static mut` `MaybeUninit`
  pairs (`W22_CFG`/`W22_CON`, `addr_of_mut!` writes) -- the
  `W12_WIRE`/`W15_CEN` off-stack convention the halt-path census
  asserts against; `ConsoleDeviceCfg::new` is not const.

Guest side (`tools/linux-guest/src/w22-con-init.c`, static /init;
packed by `pack-w22-con-initramfs.sh` with dev/console, dev/null,
dev/ttyS0, dev/hvc0):

- com1_raw + mark output; devtmpfs/proc/sysfs/tmpfs mounts; the
  virtio-bus + pci `00:05.0` driver/enable sysfs diag plus a
  virtio|hvc|pci dmesg dump.
- A bounded `/dev/hvc0` wait (600 x 100 ms), a staged-RX read
  (300 tries), then the TX marker `w22-con-tx e2e-mark-0x022`,
  then park -- mirroring the net-init persona's structure.

## Evidence -- complete e2e

Canonical log:
`kernel/logs/w22-virtio-console/carrier-release.host-smp1-m768.log`
(release build, `--cpu host --smp 1 --memory 768`; command
verbatim in the sidecar). 252,531 lines, clean teardown via
`SYS_PROCESS_EXIT`.

**Outcome: the bound is MET on this host -- no wedge.** The w21
environment stall (probes parking at status `0x1`) does not
reproduce here; all four virtio functions negotiate to DRIVER_OK
and the console fn's byte exchange completes both directions.

Verbatim landmarks, in order:

1. `[vmm_smoke] w22 virtio-console present: pci 00:05.0 id
   0x1043` -- the census-observed fn bound.
2. `w17 con cfg rd off=0 n=4 v=0x10431af4` -- the guest's own
   enumerate read on fn 5 (vendor:device = 1af4:1043).
3. `w22 bar3 committed gpa=0x10009000` -- the BAR window commit.
4. The io-trace handshake: `w17 con io wr off=20 n=1 v=0x0` ->
   `v=0x1` -> `v=0x3` -> `v=0xb` (reset, ACKNOWLEDGE, DRIVER,
   FEATURES_OK). The DRIVER_OK write itself lands **past the
   per-slot 24-line `w17` trace bound**; it is pinned through the
   io census instead (`w17 con done: ... st=13 dok=1 fok=2
   qpgm=38 qen=2 vecw=6` -- same `dok=1 fok=2` shape the net slot
   records).
5. `w22 rx head=0 bytes=26` + `w22 bell q=0 gpa=0x10002000` --
   the staged greeting filled into the guest's posted RX buffer
   and the q0 doorbell recorded.
6. `w22 bell q=1 gpa=0x10003000` + per-byte `w22 tx head=0
   bytes=1` chains -- the guest's hvc0 writes hitting the
   transmitq.
7. `[VMM][hvc0] w22-con-rx e2e-mark-0x022` -- the guest's hvc0
   read of the staged greeting echoed back (proof the read
   landed); `[VMM][hvc0] w22-con-tx e2e-mark-0x022` -- the TX
   marker at the named sink.
8. `w14 con done: ... en=1 vec=0x0,0x1,0x2 vprog=3 tblwr=15` --
   MSI-X enabled with three vectors programmed -- the new device
   class's interrupt plumbing exercised.
9. Closing `w22con done: present=1 bell=2 txk=1 rxk=1 txc=28
   txb=54 rxc=1 rxb=26 used=29 rxst=26 rxpend=0 lines=2 serr=0
   nrst=0` -- both doorbells, both directions counted, the
   staging FIFO fully drained, zero service errors, NEEDS_RESET
   unlatched.

Honesty: the guest's own serial text (com1_raw + the kernel's
logbuf writers) interleaves mid-line on the shared serial port --
`ve-ridivan-lded gurest:`-class garbling -- so guest marker text
is pinned via the leg-side `[vmm_smoke]`/`[VMM]` lines, which
print atomically. The `[VMM][hvc0]` lines are the named sink the
contract names; the byte content is the guest's own hvc0 write
payload verbatim.

## Expected-red

None owned by this lane. Sibling census drift (line-count /
counter mirrors in `r_w*` files that assert shared-file literals
such as the loader census) is listed in the sidecar, not fixed --
integrator-owned class per the standing convention.

## Scope

`vmm_smoke/src/virtio/console.rs` (MemGap ruling) +
`vmm_smoke/src/boot/pcihost.rs` (fn 5 admits) +
`vmm_smoke/src/linux_leg.rs` (decode/dispatch/doorbells/drains/
census) + `vmm_smoke/Cargo.toml` (feature flag) +
`init/src/loader.rs` (stage_span re-aim for the union ELF's grown
staging demand -- the sanctioned class) +
`tools/linux-guest/src/w22-con-init.c` +
`tools/linux-guest/pack-w22-con-initramfs.sh` + pin/doc/bookkeeping
files. Zero kernel/src bytes.
