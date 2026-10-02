# W15-BLK-MOUNT -- the virtio-blk bind + block-I/O boundary for the Alpine guest: enumerated-but-never-written, transport status never touched, zero block chains -- the honest park is the PCI root-bus / function-driver stack, not the device model

Status: **IMPLEMENTED** on `feat/w15-blk-mount` (base
`origin/wave1/integration` @`892c9e006`). The lane walks the
Alpine guest's own path toward virtio-blk driver bind and block
I/O, instruments the negotiation boundary end-to-end, and names
the parked legs verbatim. Zero `kernel/src` + `shared/` bytes;
`vmm_smoke` is the test-domain vehicle crate.

## 1. The walk and the boundary census

The lane adds `W15BlkBind` (`vmm_smoke/src/linux_leg.rs`) -- a
bind-progression ledger on the virtio-pci transport's device
status byte, sampled on the same cadence as the sibling MSI-X
census (per serviced exit + each park service quantum, since
io-surface writes commit before the exit class lands). The
ledger answers the question chains-only accounting could not:
*where* on the spec negotiation path the guest stopped.

- `st`/`bits` -- final status and the OR-accumulated observed
  statuses (`bits == 0` = never probed; `0x3` = ACK|DRIVER then
  stalled; `0xF` = transport bound).
- `trans`/`resets` -- status transitions and observed
  transitions into 0; a write of 0 while the byte is already
  0 (including a first-write reset) produces no transition
  and is invisible to the census -- indistinguishable from
  untouched. `bits` covers every nonzero state.
- `fok`/`facc`/`offered` -- FEATURES_OK latch, guest-accepted
  and host-offered feature bitmaps.
- `vlines` -- guest serial lines carrying the virtio-blk
  evidence tokens, in the bounded forms the lane's own
  absence proof pins (`virtio_blk`, `virtio-pci`, `vda:`,
  `vda1`, `/dev/vda`).

`w15_blk_bind_print` emits the `w15 blk:` line at both census
sites (halt-arm + run-end), gated on device presence -- a
separate line so sibling pins asserting `w14 blk done:`'s
shape stay green.

## 2. The measured boundary (canonical run, verbatim)

Canonical run: `carrier cpu=host smp=1 mem=768 release`,
features
`r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor`,
committed log
`kernel/logs/w15-blk-mount/carrier-release.host-smp1-m768.log`
(cmd.txt sidecar sha256-pairs the run record).

The guest booted the full path prior lanes walked -- PCI init
lines, all initcalls, `Freeing unused kernel image (initmem)`,
`Kernel memory protection disabled.` (the `rodata=off`
route-around), `Run /init as init process`, ring-3 reached
(`w15 userspace: rip=0x402f02 @exit=30950`, `user_exits=43
init_exits=43`) -- then parked at the sibling
post-userspace bound (first user demand fault -> `error_entry`
on a user-VA entry stack -> #DF panic spin). Along the whole
walk, the blk boundary numbers landed:

```
[vmm_smoke] w13 pci done: cf8_wr=55 cf8_rd=2 cfc_wr=0 cfc_rd=52 hb=8 blk=5 net=4 rng=4 absent=31 dis=0 mal=0 ro=0
[vmm_smoke] w14 done: q_live=0 maps=0 bell=0 chains=0 empty=0 in=0 out=0 flush=0 getid=0 other=0 rsec=0 wsec=0 ok=0 ioerr=0 irq=0 held=0 serr=0 rxq=0 reset=0
[vmm_smoke] w15 blk: st=0x0 bits=0x0 trans=0 resets=0 fok=0 facc=0x0 offered=0x130000200 vlines=0
[vmm_smoke] w14 blk done: cfg=5,0 bar=0,0 capwr=0 en=0 fm=0 vec=0xffff,0xffff,0xffff vprog=0 tblwr=0 tblrd=0 pba=0 dec=0,0,0,0 msi=0,0,0,0,0,0
```

Reading it:

- **Five reads, zero writes.** `cfg=5,0` on the blk function
  and `cfc_wr=0` run-wide -- the conf1-class presence walk
  (`absent=31` is the empty-slot census) is the only config
  traffic the whole boot. No COMMAND enable, no BAR sizing
  write anywhere.
- **Transport never touched.** `st=0x0 bits=0x0 trans=0
  resets=0` -- the virtio status byte was never written: no
  ACK, no DRIVER. `fok=0 facc=0x0` -- FEATURES_OK never
  latched, zero accepted features against the host's
  `offered=0x130000200` bitmap. virtio-pci negotiation never
  started.
- **Zero guest virtio lines.** `vlines=0` -- the guest's own
  serial output carries no `virtio-pci`/`virtio_blk`/`vda`
  claim, matching the bus's silence (the guest also never
  printed a `PCI host bridge to bus` root-bus claim).
- **Zero block I/O.** `chains=0 in=0 out=0 rsec=0 wsec=0` --
  no queue, no doorbell, no sector ever moved.

The verdict is deeper than "transport probed, function driver
absent": the Alpine guest's PCI driver-binding never reached
the virtio functions at all.

## 3. The named bounds (parked verbatim, not fabricated)

- **Bound A -- PCI root-bus enumeration.** The vmm-authored
  DSDT is a 7-byte empty `Scope(\_SB_) {}` stub
  (`vmm_smoke/src/boot/acpi.rs`, `DSDT_AML`) -- no
  PNP0A03/PNP0A08 root-bridge object exists for the guest's
  ACPI PCI init to attach, so no pci_device is ever created
  for virtio-pci to bind. The guest's PCI prints
  (`PCI: Using host bridge windows from ACPI`,
  `PCI: Using ACPI for IRQ routing`, `PCI: CLS 0 bytes,
  default 64`) show subsystem init ran; the absence of a
  `PCI host bridge to bus` claim plus the read-only conf1
  walk is consistent with enumeration never completing to a
  claimable device. The five blk reads are provably the
  guest's own probe walk: every conf1-door exit in the
  committed log carries a guest-kernel-text RIP
  (`rip=0xffffffff8*`, 109/109), the early 0xCFB-write /
  0xCFE-read burst is the `pci_check_type1` sanity
  signature, the presence-walk burst's RIPs sit in
  `pci_direct_*` text, and the guest itself printed
  `PCI: Using configuration type 1 for base access`.
- **Bound B -- virtio_blk absence (downstream of A).** The
  committed Alpine 6.6.14-0-virt vmlinux carries the virtio
  core (`virtqueue`, `vring`, `virtio_dev_probe`) and the
  `virtio-pci` transport (modern + legacy paths present) but
  has zero `virtio_blk`/`virtblk` strings -- the driver is
  `=m` per the sibling lane's config record, and the
  initramfs ships ZERO kernel modules behind a static
  no-loader `/init` (the panic's `Modules linked in:` list is
  empty). Even a fully-enumerated bound transport has no
  function driver to claim it.
- **Bound C -- nothing to mount (downstream of B).** `W11Disk`
  is a 16,384-sector scratch image (the authored `0x55AA` MBR
  + tag, no filesystem) and the cmdline names no `root=`;
  `mount()` has no mountable target regardless of driver
  state.
- **Bound D -- the sibling post-userspace park (orthogonal).**
  The run's terminal class is unchanged: `traps: PANIC: double
  fault, error_code: 0x0` at `error_entry+0x14/0x140`,
  `RSP=0x7ffec8158000` (a user VA), `CR2=0x7ffec8157ff8` =
  rsp-8. PID 1 dies on its first demand fault -- before any
  mount-issuing code could run even with every blk leg green.
  Owned by the entry-path/IRQ-delivery frontier, not this
  lane.

The datapath itself is not the gap: w14-virtio-blk-e2e proved
the same model end-to-end with the LDD guest
(`CONFIG_VIRTIO_BLK=y` -- bound, requestq programmed, real
sector I/O served). This lane's committed evidence is the
Alpine payload's own boundary report.

## 4. The [DECISAO]-grade fork (reported, not decided)

Per the lane brief, the fork is reported here rather than
acted on unilaterally -- each arm is a payload/ACPI-level
decision with its own provenance:

1. Grow the DSDT with a real `\_SB_.PCI0` root bridge
   (`_HID`/`_CRS`/`_ADR`) -- a vmm_smoke-authorable model door
   (guest-visible hardware description, test-domain bytes
   only).
2. Make `virtio_blk` available to the Alpine guest --
   `CONFIG_VIRTIO_BLK=y` payload rebuild, or modules + an
   insmod-capable init in the cpio, or re-aim the carrier at
   the LDD payload already proven in w14.
3. Ship a mountable image (a real filesystem on the virtio
   disk or `root=`) -- `W11Disk` is scratch by design.
4. The entry-path frontier -- mount() cannot be reached while
   PID 1 dies on the first demand fault regardless of blk
   progress.

## 5. Reproduce

`tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu
host --smp 1 --memory 768 --release --run-root /tmp/<run>
--log kernel/logs/w15-blk-mount/carrier-release.host-smp1-m768.log`
(features
`r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor`;
needs staged `target/linux-guest/{bzImage,initramfs.cpio}` --
the committed `kernel/payloads/linux/` Alpine pair -- and
`chmod o+rw /dev/kvm`; timeout 300 s).

Canonical run log:
`kernel/logs/w15-blk-mount/carrier-release.host-smp1-m768.log`.

## Fuse note (wave1/integration -> this lane)

Fused the wave's w15-syscall-delivery + w15-exception-delivery
impl/rev (TRACK-U=616 at the fused head; union incoming-first +
own-last). Two wave facts reframe this lane's [DECISAO] without
changing its verbatim evidence: (1) the w15-exception-delivery
lane determined the Alpine 6.6.14-0-virt bzImage is a stale
`target/linux-guest/` artifact -- the committed payload recipe
(tools/linux-guest/build.sh, buildroot-2026.08 / linux 7.1.13 /
busybox-uClibc) carries CONFIG_VIRTIO_BLK=y and the direct
conf1-probe path that w14-virtio-blk-e2e bound on; (2) the
entry-path frontier has already advanced past this lane's park
site (LAPDIC-door fix, bound now a serial8250 quiet-halt). The
four bounds above remain the honest read of the Alpine-artifact
run; on the committed payload the mount question reduces to a
filesystem image + `root=`, plus the stale-artifact decision.
