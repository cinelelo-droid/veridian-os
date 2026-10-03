# W19-PROBE-WEDGE -- the virtio-pci probe wedge, root-caused + fixed

Lane: `feat/w19-probe-wedge` (base `wave1/integration`).
Canonical carrier log:
`kernel/logs/w19-probe-wedge/carrier-release.host-smp1-m768.log`.

## Verdict

**F-W19PW-1 -- the wedge is a resource-window defect, not a sleeping
context.** e23461e68's `w17r_reserve_payload` publishes the staged
payload spans (kernel image + initrd) as e820 `RESERVED` entries so a
clean-reboot's second boot re-reads pristine bytes -- but the authored
`Device(PCI0)` `_CRS` still declared the whole low aperture
`DWordMemory[0x100000,0x3FFFFFFF]`. The reserves overlap that window,
and Linux drops any host-bridge window that conflicts with a
`Reserved` iomem entry -- the whole MEM window vanished, virtio BAR1/
BAR3 could never be assigned, and `virtio_pci_modern_probe` bailed
upstream of the cap map. The probe did not sleep; it errored. The
"live-wedge" was the post-error guest parking idle with no virtio
devices to drive.

## Mechanism, instruction level

1. `w17r_reserve_payload` (vmm_smoke/src/linux_leg.rs, added by
   e23461e68) writes e820 RESERVED over `[0x100000,kernel_end)` and
   `[initrd_gpa,ram_size)`; `zeropage::build`'s stock table carries
   the entries verbatim (`e820_entries=4`).

2. Guest `e820__reserve_resources` inserts them as busy `Reserved`
   children of `iomem_resource` (the kernel span merges with the ACPI
   band into one `Reserved [0xf0000-0xed2fff]`).

3. `acpi PNP0A03:00` evaluation (`acpi_dev_filter_resource_type` /
   `acpi_check_resource_conflict`, drivers/acpi/resource.c) sees the
   `_CRS` `DWordMemory[0x100000,0x3FFFFFFF]` window overlap that
   Reserved span and drops the whole window:
   `acpi PNP0A03:00: ignoring host bridge window [mem
   0x00100000-0x3fffffff window] (conflicts with Reserved [mem
   0x000f0000-0x00ed2fff])` -- the upstream
   `acpi_check_resource_conflict` drop message for this exact
   conflict (drivers/acpi/resource.c). The verbatim guest line is
   on committed record: the rev-w19-net-traffic lane's committed
   diag re-run carries `acpi PNP0A03:00: ignoring host bridge
   window [mem 0x00100000-0x3fffffff window] (conflicts with
   Reserved [mem 0x000f0000-0x00ad9fff]` in the `veridian-ldd`
   guest ring at
   `kernel/logs/rev-w19-net-traffic/carrier-f4cf74778-netdiag.log`.
   On this lane's wedged guest the drop is corroborated by
   committed bytes in the canonical log: the quoted Reserved span
   matches the wedged log's e820 print byte-for-byte, and the
   zero-BAR3 / io=0,0 census is precisely the dropped-window
   shape. (This lane's own w19p diag ring print was
   never committed -- the message itself is.)

4. Root bus resources degrade to `io [0-0xcf7]`, `io [0xd00-0xffff]`,
   `mem [0xa0000-0xbffff]` (VGA) -- **no MEM window for PCI BARs**.

5. `pci_assign_unassigned_resources` finds no containing window for
   BAR1/BAR3 (`mem`, 4 KiB/8 KiB) -- they stay unassigned. Per-fn sysfs
   resource rows (diag): `res0=io 0x1400/0x1800/0x1000`, res1..res5
   all-zero on all three functions.

6. `virtio_pci_modern_probe` -> `pci_enable_device` /
   `pci_request_selected_regions` / `pci_iomap` hit the unassigned
   BAR1 -> `-EINVAL`/`-ENXIO` -> the probe returns before
   `vp_modern_map_capability` -- driver never binds; `/sys/bus/virtio/
   devices` stays empty. Leg census on the wedge tip read `cfg=172,18
   io=0,0 ... b1=0x0 cmd=0x1` with zero `bar3 committed` lines.

The earlier "context slept and never woke" hypothesis is disproven:
guest pid1's hrtimer park is an idle post-failure system, not the
wedge; every vec-14 inject already succeeded on the wedged tip
(`w16 inj v=0xe` x48, zero `w16 ref`), and the 0x40 contract-probe arm
defers identically on the good baseline. The sleeping-context class
(the w17 drain parks) never fires either -- the wedge log carries
zero `w17r` census lines of any kind (it parked at the w4 halt
before that census point), and the post-fix log's `w17r done:
reqs=0` says the same thing: no reset door ever latched.

## The fix

vmm_smoke/src/boot/acpi.rs: `emit_dsdt`/`emit_all` take the plan's
`ram_size` (`crs_mem_min`) and patch the last DWordMemory descriptor's
`_MIN`/`_LEN`/`_MAX` so the declared PCI aperture is `[ram_size,
0x3FFFFFFF]` -- the hole above guest RAM, which can never overlap a
payload reserve -- and the emitted descriptor is self-consistent
(`_MIN+_LEN-1 == _MAX`) for every floor (`_MAX` joined the patch set
on corr-w19-probe-wedge, F-W19PW-REV-4). `DSDT_AML` stays the
155-byte template, but under the union its stored window is rng's
static `[0x40000000,0xEFFFFFFF]`, which no emit floor reproduces
verbatim (`_LEN` is always `0x40000000-floor`, never the stored
0xB0000000) -- the emitted bytes are bound by decode semantics, not
template equality (F-W19PW-REV-1). Both emit sites (first stage +
reset-commit restage) pass `plan.ram_size`.

The reserves stay -- they are load-bearing for clean reboot: the
initrd span is never snapshotted (`w19sb_snap_restore` covers only the
kernel member's first ~10 MiB), so without e820 reserves the guest's
own allocator would reclaim and dirty initrd bytes the second boot
re-reads.

## Evidence (committed log, verbatim)

```
[vmm_smoke] w11 bar3 committed gpa=0x10003000 (internal=0x10000000)
[vmm_smoke] w12 bar3 committed gpa=0x10004000 (internal=0x10001000)
[vmm_smoke] w13 bar3 committed gpa=0x10006000 (internal=0x10002000)
[vmm_smoke] w13 pci done: cf8_wr=908 cf8_rd=2 cfc_wr=109 cfc_rd=796
            hb=85 blk=237 net=268 rng=223 ...
[vmm_smoke] w15net done: cfg=228,40 io=57,113 dfeat=12 acc=4 st=13
            dok=0 fok=2 qpgm=48 qen=0 vecw=30 isr=0 dcfg=6 ... 
            b0=0x1400 b1=0x10000000 cmd=0x7 nrst=0
[vmm_smoke] w17 blk done: cfg=209,28 io=21,34 dfeat=12 acc=4 st=14
            dok=1 fok=2 qpgm=19 qen=1 vecw=4 isr=0 dcfg=2 bell=1
[vmm_smoke] w4 run done: exits=16293 guest_bytes=1713
[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
```

vs the wedged tip (`kernel/logs/w19-net-traffic/`):
`cfg=172,18 io=0,0 ... b1=0x0 cmd=0x1`, zero `bar3 committed`,
and zero `w17r` census lines of any kind (the run parked at the
w4 halt before that census point).

Every evidence-bar item lands: `io>0` net AND blk (57,113 / 21,34 --
the w17-userspace-bind shape verbatim), `b1=0x10000000` (notify BAR
assigned), virtio bound guest-side (feature negotiation `dfeat=12
acc=4 fok=2`, queue program `qpgm=48/vecw=30`, DRIVER_OK `dok=1` on
blk, `bell=1`), teardown clean via `SYS_PROCESS_EXIT`. The net tx/rx
datapath itself stays the follow lane's milestone (txk=0/rxk=0 -- the
interface-up question, not this lane's wedge).

## Files

- `vmm_smoke/src/boot/acpi.rs` -- `emit_dsdt`/`emit_all` `crs_mem_min`
  parameter + descriptor patch offsets + doc.
- `vmm_smoke/src/linux_leg.rs` -- both `emit_all` sites pass
  `plan.ram_size`.
- `tools/linux-guest/src/w19p-init.c` -- the diag init that produced
  the guest-side ring/iomem/resource evidence (kept for follow lanes).
- `kernel/tests/r01a-host/src/r_w19_probe_wedge.rs` -- host pins.
- `kernel/logs/w19-probe-wedge/carrier-release.host-smp1-m768.log` --
  canonical carrier log.
- `kernel/logs/solo-integration/w19-probe-wedge.cmd.txt` -- sidecar.

ZERO `kernel/src` + `shared/` bytes -- the defect was authored
firmware data in the test domain, exactly the lane's prediction.
