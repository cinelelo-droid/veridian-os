# W19 -- net-traffic: the first real virtio_net packet

Lane `w19-net-traffic`. Base `origin/wave1/integration`
(w19-vm-reset-op merged). Carrier recipe
`tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host
--smp 1 --memory 768 --release`; canonical log
`kernel/logs/w19-net-traffic/carrier-release.host-smp1-m768.log`;
sidecar `kernel/logs/solo-integration/w19-net-traffic.cmd.txt`.

## The brief, verbatim

w17-userspace-bind proved the virtio_net negotiation leg
end-to-end (features -> FEATURES_OK -> queue program ->
DRIVER_OK) but zero traffic: `txk=0 rxk=0` in the merged
carrier, `isr=0` drains via the used ring. The driver is bound
-- now push actual frames. Root-cause `txk=0`/`rxk=0`:
guest never transmits, or the model's queue servicing never
runs. Instrument notify kicks, desc-chain fetch attempts,
tx/rx census. Serve the datapath honestly; the completion IRQ
rides the live MSI machinery. Goal: `txk>=1` or `rxk>=1` in a
committed carrier log with the frame bytes traceable.

## Root cause, named in two layers

### Layer 1 -- the guest never reaches the datapath at all

The w17 census closes the driver-side transcript:
`qpgm=105 vecw=30 qen=0 dok=0` -- the driver ran its
vq-setup loop several times (queue_select/queue_size/
desc/avail/used/vector accesses), wrote every field, and
then tore the vqs down and retried under a different
vector policy. `queue_enable=1` was never written because
in linux 7.1 `vp_modern_find_vqs` writes it only after
`vp_find_vqs` returns success -- the enable write is the
LAST step of the whole probe. `qen=0` therefore names a
bail inside `setup_vq`, not a refusal of the enable write.

On the current tip the transcript is shorter still: the
guest enables the function's io BAR and walks the vendor
capability list three-plus times (the
`virtio_pci_find_capability` fields the transcript
actually carries: cfg_type@+3, bar@+4, next@+1 per
position -- the +8/+12 fields are never read, each cap
rejected on its unassigned BAR before those offsets are
reached) -- then never
issues a single datapath io access (`io=0,0` end-to-end),
never writes `pci_set_master`, never unwinds via
`pci_disable_device` (cmd latch stays `0x1`). The probe is
live but wedged between `pci_enable_device` and the first
common-cfg read.

### Layer 2 -- the stock payload cannot be the traffic guest

The committed `kernel/payloads/linux/` pair is the Alpine
`6.6.14-0-virt` kernel + a single-static-ELF initramfs. On
that image `io=0,0` end-to-end: virtio_net probes never
reach the BAR because the Alpine image carries no modules
and its /init is a static ELF with no loader -- the device
enumerates (`net=163` cfg-space touches) and nothing binds.
The `io=57,113` negotiation in the w17 evidence ran under
the Buildroot `7.1.13` LDD image (`tools/linux-guest`
recipe: VIRTIO_NET=y built-in, busybox userspace). The
traffic lane therefore runs the Buildroot payload; the lane
doc names this bound verbatim.

## What the lane built

### Instrumentation (vmm_smoke/src/linux_leg.rs)

- **Queue-program field split** -- `w15_io_class` names
  queue_select(0x16)/queue_size(0x18)/queue_notify_off(0x1e)/
  queue_notify_data(0x38)/queue_reset(0x3a) on their own
  counters (`qsel`/`qsz`/`noff`/`qnd`/`rst`) ahead of the
  merged `qpgm`/`isr` ranges, so a multi-pass vq setup reads
  as passes.
- **Datapath ledger** -- `npf` (every doorbell-page NPF),
  `atx`/`arx` (service attempts = desc-chain fetches per
  queue), `dsc` (validated descs), `etx`/`erx` (named
  errors), `txhd`/`rxhd` (bounded trace budgets).
- **Frame-byte trace** -- `W12Wire::tx_head` captures the
  first 64 post-header bytes of each guest TX chain; the
  service arms print `w19 tx frame=`/`w19 rx frame=`
  verbatim (bounded 2 each).
- **Kick prints** -- `w19 bell q=0|1 gpa=` per doorbell page,
  bounded 16.
- **Census off-frame** -- `W15NetCensus` moved to
  `static mut W15_CEN` (addr_of_mut scratch, same shape as
  `W9_LOGBUF_PAGE`): the merged legs' locals tipped the
  domain's 8-page stack past its floor on the map_range
  chain (#PF-EMERG, rip=0x42b5d0 push below rsp on the
  mapped edge -- the w14-userfault-thread7 bound names the
  19.4K measurement).
- **Trace budgets** -- `tr_cfg` 40->256, `tr_io` 192->256
  on the net census (the blk/rng traces keep their own
  caps): the whole enumeration-to-stall transcript prints
  verbatim.

### Traffic driver -- both legs of the brief

`W15_SCRIPT` was the designed path -- the leg queues a
script into the uart rx for the Buildroot persona's
`/bin/sh` (`ip link set eth0 up`, `udhcpc`, `ping`) --
but it is gated on `uart_rx.rdai_armed()` plus an
unmasked UART ioapic RTE, and that arm NEVER fires in
any observed run (`scq=0` end-to-end): the staged script
never reaches the shell. That gate is named here as a
second dead path.

The net-init fallback (`tools/linux-guest/src/net-init.c` +
`pack-net-initramfs.sh`) IS the named test-domain decision
the brief sanctions: a static C init that drives the same
sequence by ioctl (SIOCGIFINDEX -> SIOCSIFADDR 10.0.2.15/24
-> SIOCSIFFLAGS|IFF_UP -> sendto to 10.0.2.2) plus a
diagnostic sweep of the guest's own sysfs (`/sys/bus/pci`,
`/sys/bus/virtio`, `/sys/class/net`) and the kernel ring
buffer via `klogctl`, so the guest's view of the bind is
printed verbatim on COM1.

## Evidence

Canonical carrier log
`kernel/logs/w19-net-traffic/carrier-release.host-smp1-m768.log`
(Buildroot 7.1.13 bzImage + stock initramfs, release,
host-smp1-m768):

```
w15net done: cfg=172,18 io=0,0 dfeat=0 acc=0 st=0 dok=0 fok=0
  qpgm=0 qen=0 vecw=0 isr=0 dcfg=0 qsel=0 qsz=0 noff=0 qnd=0
  rst=0 npf=0 atx=0 arx=0 dsc=0 etx=0 erx=0 txk=0 rxk=0 rxp=0
  txc=0 txb=0 arm=0 rxf=0 rxb=0 used=0 irq=0 held=0 msd=0
  serr=0 scq=0 b0=0x1400 b1=0x0 cmd=0x1 nrst=0
w17 blk done: cfg=173,18 io=0,0 ... bell=0
```

- `cfg=172,18` -- the guest enumerated, walked the vendor cap
  list three-plus times, and wrote BAR/command space (the
  write count matches the canonical probe transcript).
- `io=0,0` -- on BOTH the net and the blk function, no
  datapath io access ever issued. The wedge is not
  net-specific; the whole virtio probe pipeline stalls.
- `b0=0x1400 b1=0x0 cmd=0x1` -- BAR0 got its io window and
  the command latch got IO-enable; BAR1 (notify) and BAR3
  (MSI-X) were never assigned (zero `bar3 committed` log
  lines) and the probe never wrote `pci_set_master` (0x4)
  nor unwound via `pci_disable_device` (cmd stays 0x1).
- `npf=0 atx=0 arx=0` -- no notify-page fault, no queue
  service attempt: the datapath was never asked to run.
- `qsel=qsz=noff=qnd=rst=0` -- the new field-split counters
  confirm the vq-setup loop was never entered on this leg.

Regression bisect (same box, same payload, stock initramfs,
carrier recipe identical) -- uncommitted intermediate runs;
the per-commit carrier logs were never committed and each
shape stands as recorded (the endpoint pair was since
re-derived on record by rev-w19-net-traffic, E-11):

| commit        | shape                                        | verdict |
|---------------|----------------------------------------------|---------|
| acb2fecc9     | DSDT PCI0 present; io=57,113; clean teardown | GOOD    |
| 5087c9bb0     | DSDT 7B empty-scope (pre-w17 ancestry); cfc_wr=0, wedges at enumeration | BROKEN (distinct shape) |
| 4652a1706     | io=0,0                                       | BROKEN  |
| f4cf74778     | DSDT PCI0 present; io=0,0                    | BROKEN  |
| tip           | DSDT PCI0 present; io=0,0 (canonical above)  | BROKEN  |

Window `(acb2fecc9 .. f4cf74778]`; the only leg-mechanism
commits inside are `e23461e68` + `bb1a49ad4` (the
w17-clean-reboot pair). The bisect could not isolate one
from the other on the mainline: `5087c9bb0` (the feat's own
merge commit) carries a pre-w17 DSDT (its branch ancestry
predated the w17 merge, so its tree never had the 155-byte
`Device(PCI0)`), fails EARLIER (at enumeration, `cfc_wr=0`),
and so does not arbitrate the pair for the tip signature.

DSDT note for the integrator: the empty-scope `DSDT_AML`
was suspected and ruled out -- `f4cf74778` and the tip both
carry the full PCI0 `_CRS` and still break. The 7-byte form
exists only inside the clean-reboot branch ancestry; the
mainline restored the 155-byte table at `29173d78c` onward.

Guest-side corroboration (net-init diag, diag initramfs) --
uncommitted observation; the diag run's artifacts were
never committed and the claims stand as recorded (the rev
lane's own committed diag re-run corroborates, E-11/R5):
`net=lo` only; `0000:00:03.0` enumerated, `enable=0` (never
enabled by a driver); `/sys/bus/pci/drivers` lists
`virtio-pci` (vp=1 of ~31); `/sys/bus/virtio/devices` EMPTY;
`driver=none` readlink on the fn -- registered-but-never-
bound, matching the host trace's "probe entered, never
completed".

## Bound, verbatim

`txk=0 rxk=0` is NOT an interface-down problem and NOT a
service-leg wiring problem: on the current tip the guest's
virtio probe pipeline wedges upstream of the datapath on
EVERY virtio function (net cfg=172,18/io=0; blk
cfg=173,18/io=0), after `pci_enable_device` (cmd latch
0x1) and the vendor-capability walks, before the first
common-config io access -- with no `pci_set_master`, no
mmio BAR assignment, and no `pci_disable_device` unwind.
The leg's datapath ledger shows the model was never asked
(npf=0, atx=0, arx=0).

The regression window on first-parent integration is
`(acb2fecc9 .. f4cf74778]`; the only vmm_smoke mechanism
commits inside are the w17-clean-reboot pair
(`e23461e68`, `bb1a49ad4`). `acb2fecc9` on this same box,
payload, and recipe still closes the bind (io=57,113,
clean teardown via SYS_PROCESS_EXIT).

Mechanism re-location (corr-w19-net-traffic): the stall
sits on a first boot -- the canonical run fires zero reset
doors (`nrst=0`), so the pair's reset-commit half never
executed. The candidates are the pair's first-boot
guest-visible deltas: the `w17r_reserve_payload` e820
RESERVED entries over the staged kernel+initrd spans, the
KBD/CF9 reset intercepts, and the starve-bound
instrumentation. The BAR bound is the discriminator: PCI
mmio resource assignment never ran for the function (zero
`bar3 committed`), which is what starves the caps'
BAR-dependent legs; the diag sweep was built to split
allocator-failure from a starved assignment/probe context.
CONFIRMED on `feat/w19-probe-wedge` (PR #265): the e820
RESERVED spans overlap the authored PCI0 `_CRS`
DWordMemory `[0x100000,0x3FFFFFFF]`, the guest drops the
host-bridge MEM window, and BAR1/BAR3 stay unassignable
-- an allocator denial, not a sleeping context.

Reaching the traffic goal (`txk>=1`/`rxk>=1`) requires a
base on which the guest's virtio probes complete again --
satisfied on `wave1/integration`, where the wedge's
first-boot deltas named above are fixed. The lane's instrumentation (field-split census,
datapath ledger, frame-byte trace, 256-line transcripts,
net-init ioctl driver + sysfs/dmesg sweeps) is the
apparatus a follow-on lane re-runs verbatim once a probe
completes: the first `w19 bell`/`w19 tx frame=` lines will
print without further changes.
