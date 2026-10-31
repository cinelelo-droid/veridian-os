# W19 -- virtio-rng bound end-to-end (`w19-rng-bind`)

The virtio-rng path closes end-to-end on the Buildroot carrier:
the guest kernel binds `virtio-pci` to `00:04.0` (id `0x1044`),
binds `virtio_rng` on the virtio bus, registers the device with
the hwrng core (`virtio_rng.0` as `rng_current`), and a userspace
`read` on `/dev/hwrng` drains a 64-byte chain off the requestq --
whose completion interrupt arrives over MSI-X on vector 0x21/0x22
(the `w14 irq inject` prints). Canonical log:
`kernel/logs/w19-rng-bind/carrier-release.host-smp1-m768.log`.

## Root causes (three stacked)

The model presented the function and the guest enumerated it from
the first bring-up; three independent defects then stacked to keep
the driver from ever probing.

**F-W19RB-1 -- the `_CRS` MEM window overlapped System RAM.**
The PCI0 `DWordMemory` window claimed `[0x100000, 0x3fffffff]`
which collides with the e820 RAM/Reserved band, so the kernel
dropped the whole window (`acpi PNP0A03:00: ignoring host bridge
window ... conflicts with Reserved`) and every virtio MEM BAR
failed `can't assign; no space` -- `virtio-pci` refused to enable
any function. The window now covers `[0x40000000, 0xefffffff]`
(above the 256 MiB `GUEST_RAM_FLOOR`, below the LAPIC/IOAPIC/HPET
band) -- `vmm_smoke/src/boot/acpi.rs`. Root-bus resource + BAR
assignments land verbatim in the log.

Caveat (corr-w19-rng-bind, F-W19RB-REV-1): the conflict alone is
not the proven wedge mechanism -- a counterexample stands in the
committed `acb2fecc9`-era w17 log, which ran the identical
overlapping `_CRS` and still committed every BAR3 at 0x1000x000
(just above the 256 MiB RAM top) via the kernel's e820-derived
fallback windowing (`PCI: Using E820 reservations for host bridge
windows`). The wedge era therefore additionally lost the fallback
path (or another stage); no committed wedge-era log carries a
`can't assign` line or a dmesg replay to isolate it. The fix is
verified -- the valid window is accepted and every BAR assigns
inside it -- but it now bypasses the fallback path entirely, so
if the second trigger persists it is masked, not removed.

**F-W19RB-2 -- stack underflow on the BAR-touch path.** With BARs
assignable, the guest's first driver-probe walk produced an
EPT-exit storm deep enough to overflow the vmm_smoke domain's
8-page stack -- deterministic `[USERFAULT] thread 7` at
`cr2=0x7ffffffe7fc0`, one page+ below the stack base (uncommitted
bring-up citation: the failing run was never committed, so the
value is not verifiable from committed artifacts; the mechanism
follows the w14-userfault-thread7 precedent). The
vmm_smoke `domain_stack_pages` arm is re-aimed to 12 pages (48
KiB) and the `stage_span` limit re-aimed to match
(`init/src/loader.rs`; the measured-worst comment precedent from
w14-userfault-thread7). Merge-union outcome at the integration
tip: the arm returns 16 pages and `stage_span` is 3888..4001 --
the w19-second-boot re-aim carried by the merge union covers the
lane's measured 12-page bound.

**F-W19RB-3 -- zero-length `DEVICE_CFG` cap is invalid.** The
shared cap-chain builder emitted a `device_cfg` descriptor with
length field 0 for rng (virtio-rng has no device-specific config
-- blk and net both carry nonzero config). The kernel rejects it:
`virtio_pci: bad capability len 0 (>0 expected)`, `probe ...
error -22` (uncommitted bring-up citation: the rejection line is
from the pre-fix bring-up run, which was never committed; the
mechanism is verified against upstream
`vp_modern_map_capability`, which rejects `length <= start` with
that verbatim message, plus the post-fix bind). The spec-legal
fix omits the cap entirely when the
device config is empty -- the chain just ends at `isr`
(`vmm_smoke/src/virtio/pci.rs`).

## Guest side

`tools/linux-guest/linux.fragment` grows `CONFIG_HW_RANDOM=y` +
`CONFIG_HW_RANDOM_VIRTIO=y` (stock upstream drivers; the payload
rebuilds via `tools/linux-guest/build.sh` -- no hand-edited
artifacts). The cmdline gains `rngprobe`, which arms a new
`/init` gate that runs `/usr/bin/rng-probe` -- a statically linked
helper staged by `post-build.sh`, placed BEFORE the `pfprobe`
block because pf-probe never yields the guest and shell `echo >
/dev/console` never reaches the carrier log. The probe emits on
raw COM1 (ioperm + LSR-poll + outb, same mechanism as pf-probe)
and reports the pci-->virtio-pci-->virtio-->virtio_rng bind chain from
sysfs, the hwrng registration, a 64-byte `/dev/hwrng` read, and a
filtered dmesg replay (loglevel=3 keeps the probe lines off the
console; klogctl reads them back). A bounded 25 s wait absorbs
the seconds-long emulated probe.

## Evidence (verbatim, sha256
`3c198836ffa5a13080092efdf173570a775ef59809922bc99a42699f958a0a7b`,
301,327 lines)

Bind chain, host-observable:

```
[guest] [rngprobe] pci 00:04.0 vendor=0x1af4 device=0x1044 driver=virtio-pci
[guest] [rngprobe] virtio virtio2 id=0x0004 status=0x0000000f driver=virtio_rng
[guest] [rngprobe] hwrng avail=virtio_rng.0 none cur=virtio_rng.0 name=
```

Entropy actually pulled -- a userspace `read` returned 64 bytes of
xorshift64* output:

```
[guest] [rngprobe] dd rc=64 bytes=64 hex=c78ba3cd9abd352b1093f67b0f0acb6d...
[vmm_smoke] w13 rng head=0 descs=1 bytes=64        (x4)
[vmm_smoke] w13 done: rng_present=1 rng_fills=4 rng_bytes=256 rng_needs_reset=0 rng_notify=1 req=4
```

Negotiation ledger + the MSI-X datapath (delivery, not just
queue servicing -- the inject trace plus the per-device and
APIC-side ledgers all count):

```
[vmm_smoke] w17 rng done: cfg=192,28 io=18,34 dfeat=12 acc=4 st=13 dok=1 fok=2 qpgm=19 qen=1 vecw=4 isr=0 dcfg=0 bell=1
[vmm_smoke] w14 rng done: cfg=192,28 bar=6,10 capwr=2 en=1 fm=0 vec=0x0,0x1,0xffff vprog=2 tblwr=10 tblrd=4 pba=0 dec=4,0,0,0 msi=4,0,0,0,0,0
[vmm_smoke] w14 irq inject addr=0xfee00000 data=0x21  (x4 rng + x1 blk)
[vmm_smoke] w14 done: msi_delivered=5 msi_seen=5 latched=5 nonapic=0 remote=0 undec=0 illegal=0 parked=0
```

`status=0x0000000f` on the virtio bus = ACKNOWLEDGE|DRIVER|
FEATURES_OK|DRIVER_OK; `dok=1`/`qen=1`/`bell=1` agree. Four
requestq chains drained, re-derived split (corr-w19-rng-bind,
F-W19RB-REV-2): two kernel-side pool fills at bind/boot (drains
1-2 precede `rngprobe begin`), one the gated `read`'s own service
(drain 3 lands between the `hwrng` and `dd` prints), and one
later kernel-side pull post-dating the completed read (drain 4,
~135k lines later inside the dmesg-replay window).

## Bounds

- **hwrng is demand-fed.** The kernel's hwrng core pulls into the
  entropy pool at bind and on demand; `/dev/hwrng` reads and
  `getrandom`/`/dev/random` pressure are the triggers. The gate's
  `read` is the userspace-visible demand event; the core's own
  pool feed produced the other three services -- two at
  registration/bind and one post-read pull.
- **virtio_net still unbound** -- its probe fails `-12` on the
  model's notify-cap sizing (`bad notification offset 1 (x 4096)
  for queue 1 > 4`: net programs three queues against a notify
  window that only fits one element). w19-net-traffic owns it.
- **`isr=0` / `dcfg=0`** -- completions land via MSI-X + used-ring
  read; the ISR byte and device-cfg region are never touched
  (rng has no device config -- the cap is absent by design).
- Legacy-path ledgers (`io=18,34`, `st=13`, `cfg=192,28`) are
  nonzero because the common-cfg registers still live in the IO
  BAR window the driver walks.
