# W17 -- userspace-bind: the first virtio bind is closed

Lane `w17-userspace-bind`. Base `origin/wave1/integration`
(w17-cfg-decode-garbage merged). Carrier recipe
`tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host
--smp 1 --memory 768 --release`; canonical log
`kernel/logs/w17-userspace-bind/carrier-release.host-smp1-m768.log`;
sidecar `kernel/logs/solo-integration/w17-userspace-bind.cmd.txt`.

## The brief, verbatim

The guest reaches real userspace (963 user exits, pfprobe payload
completes, w4 run done at exits=14012) and the PCI legs enumerate
the virtio devices -- but the in-kernel virtio drivers never bind.
PCI-side decode is proven honest (PR #234); config reads/writes
work. The failure is userspace/driver-core-side. Find the concrete
mechanism and close the FIRST bind, or name the exact boundary
verbatim.

## What was actually wrong -- TWO defects, both test-domain

### F-W17UB-1 (enumeration): the DSDT had no root bridge

With `CONFIG_ACPI=y` in the guest fragment, `pci_acpi_init()`
returns 0 and the legacy fallback never runs: `pci_legacy_init()`
and `pcibios_scan_root()` sit behind the ACPI probe's failure path
(`arch/x86/pci/acpi.c` + `init.c`). The lane's old DSDT was a bare
`Scope(\_SB_)` with no devices, so `acpi_pci_root` had no PCI0
host-bridge object to attach -- **zero pci_dev ever registered**,
and the pre-fix "enumeration" census traffic was the guest's
ID-only probe (`pci_direct_probe` sanity reads) against thin air:
drivers/built-in virtio-pci had nothing to claim.

The fix grows the DSDT with an iasl-compiled `Device(PCI0)`:

- `_HID` = `EisaId("PNP0A03")` -- the no-ECAM host bridge
  (PNP0A08 would promise an MCFG window the model does not
  serve);
- `_UID`/`_BBN`/`_SEG` = 0;
- `_CRS`: `WordBusNumber` producer [0, 0xFF], `WordIO` [0,0xCF7]
  + [0xD00,0xFFFF], `DWordMemory` [0xA0000,0xBFFFF] +
  [0x100000,0x3FFFFFFF];
- `_PRT` deliberately absent -- the virtio functions advertise
  INTx pin 0; claiming an INTx routing table would describe
  hardware nobody serves.

The door is sanctioned: `docs/tracku/W15_BLK_MOUNT.md` and
`docs/adr/W15_BLK_MOUNT.md` name exactly this grow
("a real `\_SB_.PCI0` root bridge (`_HID`/`_CRS`/`_ADR`) -- a
vmm_smoke-authorable, guest-visible-hardware-description door")
as the lane-worthy change. 155 AML bytes, `DSDT_LEN` = 191, fits
the 0x500..0x600 slot ahead of HPET; `iasl -d` round-trips.

Post-fix the conf1 scan runs for real: `pci_setup_device`
capability walks, BAR probes + base commits, and COMMAND enables
land on all three virtio functions -- `w13 pci done:
cf8_wr=908 cf8_rd=2 cfc_wr=109 cfc_rd=796 hb=85 blk=237 net=268
rng=223`.

### F-W17UB-2 (starvation): the inject-door pick order

With enumeration live, virtio_blk negotiated the whole protocol:
reset -> ACK -> DRIVER -> device-feature reads (4 pages, offered
`0x130000200`) -> driver-feature writes -> `FEATURES_OK` -> queue
program (`qpgm=19`, `qen=1`, MSI-X vector writes `vecw=4`,
`msix_config=0x0`, q0 vector `0x1`) -> `DRIVER_OK` (`w15 blk:
st=0xf`) -- then the doorbell kicked a 4KiB REQ_IN chain the
model drained (`w11 svc type=0 sector=0x0 bytes=4096 status=0`,
`chains=1 rsec=8 ok=1`) and the completion interrupt decision was
`Inject`: `w14 irq inject addr=0xfee00000 data=0x20` -- a
fixed-mode, physical-BSP MSI carrying vector 0x20 -- latched into
`Lapic::ipi` (`msi=1`).

But the vector never reached the guest. The `want_vector` pick in
`vmm_smoke/src/linux_leg.rs` ordered `lapic.peek_due()` (the LAPIC
timer fire latch) ahead of `lapic.pending_ipi()`. In the idle
park the ONLY IF=1 exits are `hlt` exits -- and each one coincides
with a fresh deadline fire, so `due` is armed at every IF=1
window: the model committed a duplicate `vec=0xec` tick per exit
(deliveries past the `w16 del` 64-print budget run silent), and
the single-shot `ipi=0x20` latch was never offered. The RDMSR
exits in between ran at IF=0 -- `w17 door ipi=0x0x20 held if=0`
x4 -- the gate correctly refusing there. The guest parked inside
virtblk's partition-scan `wait_for_completion`: an interrupt it
owns was held one arbitration hop away forever.

The fix flips the tie order: `pending_ipi` is offered before
`peek_due` inside the IF gate, and the consume chain mirrors it
(`take_ipi_kind` ahead of `take_due`). A latched message edge
cannot be re-generated if it waits; the recurring `due` re-arms
on the very next deadline fire and only ever waits one window.
NMI stays first and ungated -- unchanged.

This is a different starvation than `w17-inject-starvation`
closed: that lane's fix lives in `kernel/src` (the single
`staged_inject` slot's demote/starvation-bound for
`InjectOccupied` refusals). This one is the LAPIC-model latch
arbitration in `vmm_smoke` -- the door was never even attempted;
nothing refused.

Post-fix verbatim: `msi_delivered=1` in `w14 done:` -- the 0x20
MSI committed to the guest -- and the run unparks: init runs,
`user_exits=961 init_exits=961`, the pfprobe payload completes
(`pfprobe begin` -> `continued`), and the run closes at
`w4 run done: exits=16108` -- past the w17-cfg-decode canonical's
14012.

## The closed chain, verbatim

```
w17 blk cfg rd off=0  n=4 v=0x10421af4        # pci id probe
w17 blk cfg rd off=10 n=2 v=0x100             # revision/class
w17 blk cfg rd off=14 n=1 v=0x0               # header type
w17 blk io wr off=8   n=4 v=0x0               # driver_feature_select=0
w17 blk io wr off=12  n=4 v=0x30000200        # driver_feature (page0)
w17 blk io wr off=8/12 ...                    # pages 1..3
w17 blk io rd off=20  n=1 v=0x3               # status: ACK|DRIVER
w17 blk io wr off=20  n=1 v=0xb               # FEATURES_OK
... queue program, msix vectors (vecw=4), status 0xf (DRIVER_OK)
w14 irq inject addr=0xfee00000 data=0x20      # completion MSI
w11 svc type=0 sector=0x0 bytes=4096 status=0 # chain drained
w11 notify page gmem gpa=0x10002000           # doorbell
```

Final census:

```
w17 blk done: cfg=209,28 io=21,34 dfeat=12 acc=4 st=14 dok=1
              fok=2 qpgm=19 qen=1 vecw=4 isr=0 dcfg=2 bell=1
w14 blk done: cfg=209,28 bar=6,10 capwr=2 en=1 fm=0
              vec=0x0,0x1,0xffff vprog=2 tblwr=10 tblrd=1 pba=0
              dec=1,0,0,0 msi=1,0,0,0,0,0
w14 done: msi_delivered=1 msi_seen=1 latched=1 nonapic=0
              remote=0 undec=0 illegal=0 parked=0
w4  run done: exits=16108 guest_bytes=1625 unsupported_msrs=0
w15 done: kernel_hi=1 user_exits=961 init_exits=961
```

## Named bounds still open

* **virtio_rng never probes** -- `# CONFIG_HW_RANDOM_VIRTIO is not
  set` in the guest `.config`: there is no function driver to
  bind. `w17 rng done: cfg=200,23 io=0,0` (enumeration + BAR work
  only) is the expected shape; a probe needs the config grown.
* **virtio_net negotiated but carried no traffic** --
  `w15net done: cfg=228,40 io=57,113 dfeat=12 acc=4 st=13 fok=2
  qpgm=105 vecw=30 dcfg=6`: features negotiated, MSI-X table
  programmed, MAC/device cfg read; `txk=0 rxk=0` -- nothing to
  move (no wire work staged for it).
* **`isr=0` everywhere** -- the completion drained via the used
  ring, not the ISR status byte; the modern common-cfg ISR read
  path was never exercised this run.
* The `No irq handler for 0.64/0.32/0.48` guest prints at
  t=3.4..9.5s are early unhandled LAPIC/ioapic deliveries before
  drivers request vectors -- noise, not the stall.

## Scope

`vmm_smoke/src/boot/acpi.rs` (DSDT_AML blob + comment),
`vmm_smoke/src/linux_leg.rs` (W17IoCensus + w17 traces + w14 irq
decision trace + held-if0 door print + pick/consume order).
`tools/` untouched; `kernel/src`, `shared/` zero bytes --
test-domain only.
