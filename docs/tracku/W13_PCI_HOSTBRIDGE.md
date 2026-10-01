# W13-PCI-HOSTBRIDGE -- honest CF8/CFC config mechanism-1 decode + 00:00.0 host bridge + full guest bus-0 enumeration

Status: **IMPLEMENTED** on `feat/w13-pci-hostbridge` (base
`origin/wave1/integration` @e169cca0f). rev-w13-virtio-rng F-1
proved the guest dies at `pci_sanity_check`: no function answered
at 00:00.0, so `pci_direct_probe`'s class/vendor scan found no host
bridge, no Intel/Compaq vendor, and no VGA -- `raw_pci_ops` stayed
NULL and the virtio functions (net `0x1041`, blk `0x1042`) were
guest-invisible. This lane lands the honest mechanism end-to-end:
a byte-windowed `0xCF8` CONFIG_ADDRESS latch, lane-partitioned
`0xCFC..0xCFF` CONFIG_DATA dispatch, a bus-0 topology table, and
the i440FX 82441FX PMC host bridge at 00:00.0 (`0x8086:0x1237`
rev 02, class `0x06`) satisfying BOTH sanity predicates.

Scope: `vmm_smoke` only -- zero `kernel/src`/`shared/` bytes.

## 1. What changed

- `vmm_smoke/src/boot/pcihost.rs` (new) -- `PciCf8`
  (byte-windowed latch: sub-dword writes merge lanes, reads
  window-fill 0xFF past lane 3; `route()` = enable/bus/dev/func
  dispatch to `Function`/`Absent`/`Disabled`), `PciHostBridge`
  (256-byte type-0 image, RO/RW lane masks per
  `pci_default_write_config`, malformed ledger), `PciCensus`.
- `vmm_smoke/src/boot/mod.rs` -- `pub mod pcihost;` (sorted).
- `vmm_smoke/src/linux_leg.rs` -- the fused port arms:
  `(0xCF8..0xCFC+4)` is ONE arm per direction; lanes <0xCFC drive
  the latch, lanes in 0xCFC..0xD00 run the config transaction via
  `w11_cfg_decode` (a shim over `PciCf8::route`: slot 0 blk,
  1 net, 2 host), lanes past 0xCFF drop/0xFF. `w11_cf8` is a
  `PciCf8`, not a `u32`. `w13_pci_census` prints
  `w13 pci done: cf8_wr= cf8_rd= cfc_wr= cfc_rd= hb= blk= net=
  absent= dis= mal= ro=` at the halt waypoint (ahead of
  `w9_halt_census` -- it overflows the domain stack at this
  bound, so the pci evidence lands first) and at end-of-run.
- Pins `kernel/tests/r01a-host/src/r_w13_pci_hostbridge.rs` (12
  tests) + `pub mod r_w13_pci_hostbridge;` END decl + sorted
  MODS/ROWS admits + TRACK-U +1 END row (578 -> 579).
- `kernel/logs/w13-pci-hostbridge/carrier-release.host-smp1-m768.log`
  -- the fresh canonical carrier log; `.gitignore` exception
  added.
- Sidecar `kernel/logs/solo-integration/w13-pci-hostbridge.cmd.txt`.

## 2. Overlap note (corr-w13-virtio-rng)

The work order flags corr-w13-virtio-rng as in flight adding a
minimal 00:00.0 arm in `w11_cfg_decode`. At lane start its arm was
NOT merged at `e169cca0f`; it then merged mid-lane before the PR
updated. Per the order's fuse clause this lane BUILT ON IT: corr's
`PciHostBridge` model (i440FX 82441FX image + `cfg_read`/`cfg_write`
Option surface + `writable()` map + `dev == 0 -> HOST_SLOT` arm)
stays verbatim, and this lane's mechanism types (`PciCf8`,
`PciRoute`, `PciFunc`, `PciCensus`) fuse around it -- the malformed
and RO-drop ledgers moved inside the model. The rng mounts slot 2
at 00:04.0 (`W12PciDev::Rng`) and the census gains `rng=`.

## 3. Mechanism semantics implemented

- **CF8 write**: `size` low lanes of `val` merge at
  `port - 0xCF8`; lanes past lane 3 drop. A dword `outl(0x80000000|
  addr, 0xCF8)` is the common shape; the guest's
  `pci_check_type1` `outb(0x01, 0xCFB)` is a one-lane write.
- **CF8 read**: `size` lanes from `port - 0xCF8`; lanes past the
  window read `0xFF`.
- **CFC access**: the latched address routes; `off = reg + (port -
  0xCFC)`. `Function` -> the function's cfg model with the access
  size (1/2/4 honored); `Absent`/`Disabled` -> dead-bus fill
  (`0xFF` lanes; a full dword read of an absent function returns
  `0xFFFFFFFF` per spec).
- **Straddling**: an `outl`/`inl` starting at 0xCF9/0xCFB
  partitions lanes between latch and data windows honestly.
- **Host bridge image** (the corr model, verbatim): 0x8086/0x1237
  RO at 0x00; revision 02 at 0x08; class 0x0600 at 0x0A; QEMU
  subsys 0x1AF4:0x1100 at 0x2C; INTx-unwired pair at 0x3C/0x3D.
  Writable: COMMAND 0x04-0x05, CLS/latency 0x0C-0x0D, the PMC
  block 0x40..; every other cell is RO. Writes dropping at least
  one RO lane count once; malformed sizes/ranges reject and count
  on both directions.

## 4. Guest evidence (canonical carrier log)

Run: `tools/run-w3-linux-guest-r2.sh --linux-guest-carrier
--cpu host --smp 1 --memory 768 --release --run-root
/tmp/w13-pci-run2 --log kernel/logs/w13-pci-hostbridge/
carrier-release.host-smp1-m768.log`.

Canonical log `kernel/logs/w13-pci-hostbridge/
carrier-release.host-smp1-m768.log` (160,251 lines) -- the
fused re-run after corr landed mid-lane. The same guest image
that died at `pci_sanity_check` under `PCI: Fatal: No config
space access function found` / `PCI: System does not support
PCI` now accepts the mechanism and enumerates ALL FOUR bus-0
functions including the rng at 00:04.0:

```
5251  [vmm_smoke] w11 virtio-blk present: pci 00:02.0 id 0x1042
5252  [vmm_smoke] w12 virtio-net present: pci 00:03.0 id 0x1041
5253  [vmm_smoke] w13 virtio-rng present: pci 00:04.0 id 0x1044
5254  [vmm_smoke] w13 pci host-bridge present: pci 00:00.0 id 0x1237
112485 [guest] [  286.076890] PCI: Using configuration type 1 for base access
127888 [guest] [  286.076890] PCI: Using ACPI for IRQ routing
139815 [guest] [  286.076890] PCI: CLS 0 bytes, default 64
159894 [vmm_smoke] w13 pci done: cf8_wr=55 cf8_rd=2 cfc_wr=0 cfc_rd=52 hb=8 blk=5 net=4 rng=4 absent=31 dis=0 mal=0 ro=0
160243 [vmm_smoke] w4 run done: exits=30899 guest_bytes=14690 unsupported_msrs=3
160249 [vmm_smoke] w13 pci done: cf8_wr=55 cf8_rd=2 cfc_wr=0 cfc_rd=52 hb=8 blk=5 net=4 rng=4 absent=31 dis=0 mal=0 ro=0
```

Reading the census: `pci_sanity_check` passed -- `PCI: Using
configuration type 1 for base access` replaced the former
`PCI: Fatal:` + `PCI: System does not support PCI` pair, and
neither string appears anywhere in this log. The guest's
devfn scan of bus 0 dispatched 52 config reads through CFC:
pci 0000:00:00.0 (the host bridge) answered 8 accesses,
pci 0000:00:02.0 (virtio-blk) 5, pci 0000:00:03.0
(virtio-net) 4, pci 0000:00:04.0 (virtio-rng) 4, and 31
accesses hit Absent slots returning 0xFF fill / 0xFFFFFFFF
-- the whole 32-slot space was walked. `cf8_rd=2`
is the sanity read-back pair (`outb(0x01,0xCFB)` lane strobe
+ `inl(0xCF8)`); `mal=0` and `ro=0` mean the guest's traffic
was all well-formed.
After IRQ routing the boot proceeds through the identical
init sequence as the reference run (VFS/NET/TCP lines in
lockstep), ending at the same `Freeing unused kernel image
(initmem) memory: 2636K` halt bound other lanes own.

Parked verbatim: the `pci 0000:00:0X.0: [1044:...]`-class
per-device enumeration lines and virtio driver bind prints
are NOT emitted by this kernel build at this loglevel
(grep-verified: no `pci 0000:` line exists in any wave log;
the guest halts before init loads modules), so enumeration
is evidenced by the type-1 acceptance + the census' per-slot
hit counts + the absence of the fatal/support strings --
named here, not fabricated.

## 5. Pins

`kernel/tests/r01a-host/src/r_w13_pci_hostbridge.rs` -- 12 tests:

- `cf8_latch_fields` -- reset zero/disabled; dword latch fields;
  reg masks 0xFC.
- `cf8_sub_dword_lanes_and_windowed_reads` -- lane-3 strobe
  (`outb 0xCFB` shape), word merge, windowed reads + 0xFF fill.
- `route_dispatch_matrix` -- host/blk/net slots; Absent
  (unmounted dev / func!=0 / bus!=0); Disabled (enable clear).
- `route_cfc_window_offset_forms` -- `reg + cfc_off` composition
  (the class-byte read shape: reg 0x08 + lane 3 -> 0x0B).
- `host_bridge_identity_satisfies_sanity` -- `0x8086`/`0x1237`/
  `0x02`/`0x06` bytes answer BOTH pci_sanity_check predicates.
- `host_bridge_ro_vs_rw_matrix` -- PCI_COMMAND mask latch, RO id
  fields/BARs drop+count, CLS/latency/IRQ-line latch.
- `host_bridge_malformed_accesses_counted` -- bad sizes/ranges
  err + count; read-side errors return Err for the leg's counter.
- `guest_scan_enumerates_topology_in_dev_order` -- the guest's
  devfn-0..255 scan sees exactly {0, 2, 3} in order.
- `census_fields_zeroed` -- the ledger type.
- `leg_wiring_and_source_anchors` -- leg + mod.rs + pcihost.rs
  needles (incl. sibling-pin surfaces surviving verbatim).
- `docs_name_contract_and_bounds` -- ADR + lane-doc needles.
- `evidence_and_bookkeeping` -- END row/decl admits, sidecar
  fields, TRACK-U rows == 579.

## 6. Bounds and parked items

- ECAM/MCFG -- parked (no MCFG staged; mechanism 1 is what this
  guest uses). See the ADR for the full parked list: bus > 0,
  PIIX3 at 00:01.0, virtio-rng at 00:04.0 (corr lane), >256B
  config space, BIST/ROM writable fields.
- The `w9_halt_census` stack overflow and the guest's ~867 s halt
  are other lanes' bounds; the pci census prints ahead of it so
  the mechanism ledger lands regardless.
- Driver bind lines (`virtio_blk`/`virtio_net` probe prints) are
  claimed only if the guest log shows them -- the guest's own
  progress governs, not the mechanism.

## 7. Gate record

Sidecar `kernel/logs/solo-integration/w13-pci-hostbridge.cmd.txt`
carries the verbatim command, gates list, per-gate verdicts, the
canonical log's pci/census verbatim extracts, and the sibling
expected-red drift classification.
