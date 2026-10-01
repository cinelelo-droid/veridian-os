# REVIEW -- w13-pci-hostbridge (hostile independent review)

Lane under review: `feat/w13-pci-hostbridge` (PR #172), impl head
`9327730cd`. Review head: the lane tip **fused** with
`origin/wave1/integration` tip `1f2194da0` (the corr-w13-virtio-rng
merge) -- merge commit `7d841584a`, OURS-additive conflict
resolution (both sides kept where the lanes touch different rows;
impl's model wins the add/add on `vmm_smoke/src/boot/pcihost.rs`
with corr's additive `HOST_*` consts appended so the sibling pin
still compiles; the corr pin's Option-API sites re-aimed `.ok()`/
`.unwrap()` tagged `Re-aim (rev-w13-pci-hostbridge)`).

Method: every lane claim re-derived against committed artifacts --
zero trust. Source files, the 160,221-line carrier log
(`kernel/logs/w13-pci-hostbridge/carrier-release.host-smp1-m768.log`,
sha256 `87d41014862df4c1628c300259b49a01a1d83428e7d8d14b252c24bb8b00f76b`),
the impl sidecar, ADR, lane doc, TRACK-U row, and the pin file were
each read/driven independently.

## Scope of the claim

PCI CF8/CFC mechanism-1 decode + guest bus-0 enumeration:
`PciCf8` byte-windowed latch, `PciCf8::route` dispatch
(Function/Absent/Disabled), `PciHostBridge` 256-byte type-0 image
(82441FX `0x8086:0x1237` rev 02 class 0x06) with RO/RW lane masks,
`PciCensus`, and the `(0xCF8..0xD00)` unified arm in `linux_leg.rs`
re-homing `w11_cfg_decode` as a shim over `route()`.

## Re-derivation per axis

### 1. Log claims -- all verbatim, at the claimed positions

- `PCI: Using configuration type 1 for base access` at :112456.
- `PCI: Fatal`, `System does not support PCI`, `No config space
  access`: **zero** hits in all 160,221 lines (grep-verified).
- `pci 0000:` per-device enumeration prints: **zero** hits (parked
  verbatim -- see axis 6).
- Census line `cf8_wr=52 cf8_rd=2 cfc_wr=0 cfc_rd=49 hb=8 blk=5
  net=4 absent=32 dis=0 mal=0 ro=0` verbatim at :159865 (halt
  waypoint) and :160219 (end-of-run) -- the dual print is what the
  lane claims, so printing it twice is honest.
- The sidecar's 14 line-numbered extracts all pair verbatim
  (spot-audited 5253/5254/5255, 39888, 112456, 159848, 159865,
  160214, 160219).

### 2. Census counters -- exist in source, honest semantics

`PciCensus` fields map one-to-one to the printed labels
(`latch_writes`->`cf8_wr`, `latch_reads`->`cf8_rd`, `data_writes`->
`cfc_wr`, `data_reads`->`cfc_rd`, `host`->`hb`, `blk`, `net`,
`absent`, `disabled`->`dis`, `malformed`->`mal`, plus `ro=` fed
from `w13_host.ro_writes()`). Semantics verified in the leg:
`absent` increments only under `w11_cf8.enabled()` (dead-bus
probes); `disabled` is the complementary `!enabled` class; `mal`
counts function rejections on `is_err()`. Arithmetic is
consistent: cfc_rd 49 = hb 8 + blk 5 + net 4 + absent 32; cf8_rd=2
is the sanity pair (`outb(0x01,0xCFB)` strobe's read-back +
`inl(0xCF8)`); absent=32 is the unmounted-slot probe traffic
returning the dead-bus fill.

### 3. CF8 latch + host-bridge semantics -- correct

- Latch: `write(port_off, size, val)` merges only the addressed
  byte lanes (the `outb(0x01,0xCFB)` strobe lands on lane 3 alone);
  `read` windows with 0xFF fill past lane 3; `reg()` masks 0xFC.
- `route(cfc_off)`: Disabled while enable(31) is clear, Absent on
  unmounted bus/func/dev, `Function(func, reg + cfc_off)` for
  00:00.0/00:02.0/00:03.0. The straddle claim is **honest**: a
  dword access spanning 0xCF8..0xCFF partitions lanes between the
  latch window and the CFC window (`val` shifted, `cfc_n` clamped
  to 0xD00) on both the write and the read side.
- `PciHostBridge`: reads size-mask {1,2,4}; bad size ->
  `BadAccessSize`, range overflow -> `OffsetOutOfRange` (no silent
  zeros). Writes drop RO lanes per `pci_default_write_config` and
  one drop counts once (`ro_writes`); COMMAND carries only
  `0x0407` (IO/MEM/BME + INTx-disable), CLS/latency/IRQ-line bytes
  latch.
- Census prints at the halt waypoint **and** end-of-run, ahead of
  `w9_halt_census`'s stack-overflow bound -- as claimed.

### 4. The 00:00.0 arm vs corr-virtio-rng -- COLLIDED (F-1)

The work order's premise is stale: corr-w13-virtio-rng merged at
`1f2194da0` carrying **its own** `pcihost.rs` -- a second,
divergent 00:00.0 model (Option API, QEMU-shaped subsys pair
`0x1AF4`/`0x1100`, IRQ line `0xFF`, 0x40.. writable PMC block,
`dev == 0` -> `HOST_SLOT` arm, slot 2 = rng). The fuse resolved
OURS on the add/add, so the surviving tree carries impl's model
plus the debris of corr's surface:

- `PciFunc` has no rng variant; `route()` returns `Absent` for
  dev 4 -- the rng arm the corr lane's decode served is gone.
- `W12PciDev::Rng` is **never constructed** in the fused leg (dead
  enum variant; `cargo check` warns). The rng device still mounts
  on its BAR path but is PCI-config-invisible -- a regression vs
  the wave tip where it enumerated.
- impl's claim "rng joins at dev 4 when corr lands -- mechanical
  one-arm add" cannot hold: its `PciFunc`/`route` topology has no
  variant to add the arm against. A corrective lane must re-design
  the topology, not just add a match arm.
- `r_corr_w13_virtio_rng::corr_rev1_host_bridge_armed_same_decode`
  and `corr_rev1_host_bridge_behavioral` are red at this head --
  the collision made concrete.

### 5. Missing pieces -- named, not fabricated

`pci 0000:` prints + virtio binds parked verbatim (lane doc sec.6,
ADR, sidecar); ECAM/MCFG named parked in the ADR with the reason
(mechanism 1 is what this payload uses). Zero fabrication found.

### 6. Evidence honesty -- clean

The committed log pairs with the sidecar extracts verbatim; the
run record names command, run-root, image sha provenance, and the
ABSENT class honestly; no post-hoc regeneration (the canonical
artifact is the committed one). The impl sidecar self-classifies
its own stale census literal (rows==578 class) rather than hiding
it.

### 7. Zero kernel/src bytes -- verified

`git diff e169cca0f..9327730cd -- kernel/src/ shared/` is empty;
the lane's footprint is confined to `vmm_smoke/`, the pin file,
docs, TRACK-U, `.gitignore`, and the log.

## Findings

| # | Sev | Finding | Defect pin |
|---|-----|---------|-----------|
| F-W13PHB-REV-1 | M | **The fuse left dev-4 virtio-rng PCI-config-unreachable -- a regression vs the wave tip.** Two divergent 00:00.0 models collided at the merge; OURS resolution kept impl's `PciFunc` topology (HostBridge/VirtioBlk/VirtioNet) and dropped corr's `dev == 0` arm shape wholesale, so the rng's config path died with it: `route()` returns `Absent` for dev 4 and `W12PciDev::Rng` is a dead variant (compiles with a never-constructed warning). The rng still mounts on its BAR path but cannot enumerate -- at the wave tip it could. Impl's own forecast ("rng joins at dev 4 when corr lands -- mechanical one-arm add") is mechanically false against its topology. Correct state: ONE decode serves dev 4 again (`PciFunc` rng arm + slot + `W12PciDev::Rng` construction in the cfg dispatch). | `defect_m_w13phb_rev1_rng_dev4_cfg_unreachable` |
| F-W13PHB-REV-2 | n | **The corr lane's merged host-bridge surface was dropped unacknowledged.** The corr image carried the QEMU-shaped subsys pair `0x1AF4`/`0x1100` at 0x2C (plus IRQ line `0xFF` and the 0x40.. writable PMC block); impl's replacement image reads zero at 0x2C, and neither the lane doc nor ADR enumerates the dropped surface -- corr's arm is named only as "minimal". Correct state: the fused image carries the subsys pair, or the ADR names the drop verbatim. | `defect_n_w13phb_rev2_corr_surface_dropped` |
| F-W13PHB-REV-3 | n | **`PciHostBridge::malformed` is a dead ledger.** The model increments `malformed` on size/range errors and exposes `malformed()`, but nothing calls it: the census's `mal=` is fed by the leg-level `w13_pci.malformed` counter bumped on `is_err()`. Two ledgers counting the same fact with only one observable invites silent drift. Correct state: the census consumes the model's ledger (or the model drops it). | `defect_n_w13phb_rev3_dead_malformed_ledger` |

## Verdict

**REVISE -- 0c/1M/0m/2n.** Every headline claim re-derives true:
the guest accepts mechanism 1, the fatal strings are gone, the
census is honest, the latch semantics are correct including the
straddle partition, the parked surface is named, and the lane
carries zero `kernel/src`/`shared` bytes. The defect is at the
*fuse*: the impl's "corr not merged / mechanical one-arm add"
premise was true at authoring but false at review -- corr's
00:00.0 model was already merged, and the union orphaned the rng's
config path and part of the corr image's surface.

Expected-red at this head: the three `defect_*_w13phb_rev*` pins
plus the newly-red sibling pins the fusion staled
(`r_corr_w13_virtio_rng::corr_rev1_host_bridge_armed_same_decode`,
`corr_rev1_host_bridge_behavioral`,
`r_w13_virtio_rng::leg_wiring_and_source_anchors`), classified in
`kernel/logs/solo-integration/rev-w13-pci-hostbridge.cmd.txt`;
the ~430-pin census-drift class is pre-existing and
integrator-owned per convention.

## Corrective sketch

A `corr-w13-pci-hostbridge` lane closes all three pins with zero
edits to this file or this doc: add `PciFunc::VirtioRng` +
`DEV_VIRTIO_RNG = 4` to `route()`, give the decode a slot and the
cfg dispatch a `W12PciDev::Rng` construction, restore (or
explicitly name the drop of) the subsys pair, and consume or drop
the model's `malformed` ledger.

## Corrective addendum (corr-w13-pci-hostbridge)

Appended by the corrective lane `corr/w13-pci-hostbridge`
(branched off the review head `2cd8fa113`, fused with the
`wave1/integration` tip `13364103c` at merge `e9d800825`). The
findings above stand byte-verbatim; each is closed by a
production or documentation fix and re-derived by the corr pin
file (`kernel/tests/r01a-host/src/r_corr_w13_pci_hostbridge.rs`).
Lane doc: `docs/tracku/W13_PCI_HOSTBRIDGE_CORR.md`.

| id | status | closure |
| --- | --- | --- |
| F-W13PHB-REV-1 | CLOSED | `PciFunc::VirtioRng` + `DEV_VIRTIO_RNG = 4` join `route()`'s single table in `vmm_smoke/src/boot/pcihost.rs` (the host bridge's 00:00.0 arm and the rng's 00:04.0 arm coexist as match rows -- one decode owner per slot); `w11_cfg_decode` maps the arm to slot 3 and both CFC dispatches construct `W12PciDev::Rng(&mut w13_rng)` behind `3 if w13_present` with `w13_pci.rng` counting -- the rng is cfg-served again and `PciCensus` gains `pub rng`. |
| F-W13PHB-REV-2 | CLOSED | The fused reset image carries the QEMU-shaped subsys pair `0x1AF4`/`0x1100` at 0x2C..0x30 (RO, writes drop + count) and IRQ line `0xFF` at 0x3C. The corr image's `0x40..` PMC writable block stays dropped and is acknowledged + documented verbatim in `docs/tracku/W13_PCI_HOSTBRIDGE_CORR.md` (impl's pinned RO tail wins the collision). |
| F-W13PHB-REV-3 | CLOSED | `PciHostBridge::malformed` is consumed: `w13_pci_census` takes `w13_host.malformed()` as a third argument at both call sites and prints it as `mal=`. The leg-level `w13_pci.malformed` lane keeps counting Err returns at the dispatch; the model's write-side ledger is now observable. |

Defect pins: all three `defect_*_w13phb_rev*` flip green with
zero edits to `kernel/tests/r01a-host/src/r_rev_w13_pci_hostbridge.rs`
and zero edits to the findings above. Sibling pins newly
expected-red at this head, classified in the corr sidecar and
not chased: the rev file's green carrier-log pins assert the
pre-rng-arm log verbatim (the honest re-run carries `pci
0000:00:04.0` enumeration, an `rng=` census field, and shifted
line/sha256 anchors), `r_corr_w13_virtio_rng`'s
`corr_rev1_host_bridge_armed_same_decode` asserts the dropped
flat-decode arm shape, and
`r_w13_pci_hostbridge::evidence_and_bookkeeping` was re-aimed
tagged to the union row census. The ~430-pin census-drift class
stays pre-existing and integrator-owned per convention.
