# ADR W13-PCI-HOSTBRIDGE -- the honest PCI config mechanism-1 surface (CF8 latch + CFC window + bus-0 function dispatch + a real 00:00.0 host bridge)

Status: **IMPLEMENTED** on `feat/w13-pci-hostbridge` (base
`origin/wave1/integration`). Scope is the test-domain vehicle crate
`vmm_smoke` only -- zero `kernel/src`/`shared/` bytes.

## 1. Why this lane exists

rev-w13-virtio-rng F-1 proved the guest dies at `pci_sanity_check`:
x86 Linux picks `pci_direct_probe` (no MCFG table is staged), which
walks bus 0 through PCI config mechanism 1 -- `outl` to `0xCF8`
(CONFIG_ADDRESS), `in/out` on `0xCFC..0xCFF` (CONFIG_DATA). Before
this lane the carrier's decode answered `0xCF8` writes as a flat
32-bit scratch and `0xCFC..=0xCFF` reads against a two-entry table
(virtio-blk at dev 2, virtio-net at dev 3) -- but the arm sat behind
`port == 0xCF8` exact-match write and ignored every honest sub-dword
/ straddling access shape, and no function occupied 00:00.0.
`pci_sanity_check` requires a host-bridge class byte, an
Intel/Compaq vendor, or a VGA class on bus 0 before it installs
`raw_pci_ops` at all: without 00:00.0 the guest printed
`pci: No config space access function found` and every virtio
function stayed invisible -- the enumeration chain died at the first
gate.

## 2. Decision

Implement the mechanism end-to-end in the carrier, not a deeper
device: the honest CF8/CFC pair plus a bus-0 topology table plus the
i440FX 82441FX PMC host bridge at 00:00.0.

- `vmm_smoke/src/boot/pcihost.rs` -- the model.
  - `PciCf8` is a byte-windowed 32-bit latch: enable(31) |
    bus(23:16) | dev(15:11) | func(10:8) | reg(7:0, masked 0xFC).
    `write(port_off, size, val)` merges only the addressed byte
    lanes -- the honest form of "sub-dword CF8 writes" (the guest's
    `pci_check_type1` strobe `outb(0x01, 0xCFB)` lands on lane 3
    alone, preserving the rest); `read(port_off, size)` returns the
    latched lanes and fills lanes past the window with 0xFF.
  - `PciCf8::route(cfc_off)` maps the latched address plus the
    CFC-window lane offset (`port - 0xCFC`) to
    `PciRoute::{Function(func, off) | Absent | Disabled}`: enable
    clear -> Disabled; bus != 0 or func != 0 -> Absent; dev -> the
    mounted function or Absent. Absent reads the dead-bus 0xFF fill
    (`0xFFFFFFFF` per spec); Disabled reads the same fill but counts
    a distinct census class (pre-enable strobe traffic).
  - `PciHostBridge` is a 256-byte type-0 config image carrying the
    QEMU `pc` machine's identity: vendor `0x8086` (Intel), device
    `0x1237` (82441FX PMC), revision `0x02`, class byte `0x06`
    (PCI_CLASS_BRIDGE_HOST) at offset `0x0B`. One function satisfies
    BOTH `pci_sanity_check` predicates -- the class branch AND the
    vendor branch -- matching what QEMU exposes on real silicon
    boots. Writable surface mirrors `pci_default_write_config` on a
    type-0 header: PCI_COMMAND bits IO/MEM/BME + INTx-disable
    (mask `0x0407`), cache-line-size, latency timer, interrupt line;
    every other lane is read-only and drops silently per PCI
    convention. `cfg_read`/`cfg_write` honor access sizes {1,2,4}
    only; anything else errors to `PciCfgError` and the leg counts
    it as malformed.
  - `PciCensus` is the leg's evidence ledger: latch writes/reads,
    data-window writes/reads, per-function hits (host/blk/net),
    absent, disabled, malformed, plus the bridge's `ro_writes`.
- `vmm_smoke/src/linux_leg.rs` -- the wiring.
  - The I/O-exit arms for `0xCF8..0xCFF` become ONE arm that
    partitions the access's byte lanes: lanes inside 0xCF8..0xCFC
    apply to the latch (`PciCf8::write`/`read`), lanes inside
    0xCFC..0xD00 run a config transaction through `w11_cfg_decode`
    (now a shim over `PciCf8::route`), lanes past 0xCFF drop on
    writes / 0xFF-fill on reads. A straddling access (e.g. `outl` at
    0xCFE) honestly does both halves.
  - `w11_cfg_decode` returns the slot the w11/w12 cfg helpers
    already index: 0 = virtio-blk (00:02.0), 1 = virtio-net
    (00:03.0), 2 = host bridge (00:00.0), `usize::MAX` =
    dead/disabled. The virtio config helpers keep their own models
    (`crate::virtio::pci`) -- the bridge's `PciHostBridge` handles
    00:00.0 itself.
  - The census line `[vmm_smoke] w13 pci done: ...` prints at the
    halt waypoint ahead of `w9_halt_census` (which overflows the
    domain stack at this bound -- the evidence must land first) and
    again in the end-of-run census block.

## 3. Alternatives considered

- **ECAM / MCFG** (PCIe memory-mapped config): the honest modern
  path, but it requires staging an MCFG ACPI table the carrier
  doesn't publish, plus e820/GPA wiring for the ECAM window. The
  guest's probe order tries direct CF8/CFC first anyway when no
  MCFG exists; parking ECAM is honest because mechanism 1 is the
  mechanism this payload actually uses. Named parked.
- **A minimal `w11_cfg_decode` arm for 00:00.0** (the
  corr-w13-virtio-rng lane's shape): satisfies the sanity scan but
  leaves every non-dword-aligned or straddling access dishonest,
  and keeps the latch a flat u32. This lane subsumes that arm --
  corr-w13-virtio-rng was unmerged at this lane's base, so the
  bridge is implemented here per the w11 arm convention; its
  virtio-rng joins the topology at dev 4 (00:04.0) behind the same
  `PciCf8::route` table on merge.
- **PCI BIOS `int 1A` / `pcibios` path**: the guest's fallback order
  is direct -> BIOS -> mmconfig; we never reach it once
  `pci_sanity_check` passes.

## 4. Consequences

- The guest's `pci_direct_probe` enumerates bus 0 and binds config
  space honestly: `pci 0000:00:00.0: [8086:1237]` (host bridge),
  `pci 0000:00:02.0: [1af4:1042]` (virtio-blk), `pci
  0000:00:03.0: [1af4:1041]` (virtio-net). Enumeration evidence
  lands in `kernel/logs/w13-pci-hostbridge/carrier-release.
  host-smp1-m768.log` and is quoted verbatim in the lane doc.
- virtio driver bind lines (`virtio_blk`/`virtio_net` probe prints)
  remain bounded by the guest's own progress: the guest never
  reaches `/init` under this carrier (the w13-guest-oom lane's
  halt-waypoint tail), so driver binds are claimed only if the
  guest's log shows them -- never from the mechanism alone.
- Every I/O-exit class the guest generates -- full-dword,
  sub-dword, and straddling, on either port direction -- now has an
  honest decode and a census counter.

## 5. Parked items (named, verbatim)

- **ECAM/MCFG**: not staged; mechanism 1 is the mechanism the guest
  uses. A future lane adding PCIe devices or a config space >256B
  needs it.
- **Bus > 0 decodes**: the topology mounts bus 0 only; other buses
  route Absent (dead-bus reads) -- correct for a single-segment
  host bridge without bridges.
- **PIIX3 ISA bridge at 00:01.0**: not mounted -- the virtio legs
  use MSI-X, not legacy INTx links, and no IDE/LPC device exists on
  this surface.
- **virtio-rng at 00:04.0**: lands with corr-w13-virtio-rng's rng
  device model (its 00:00.0 arm is subsumed here).
- **Config space beyond 256 bytes / PCIe extended caps**: the
  mechanism only addresses 256 bytes via mechanism 1 (reg field is
  8 bits); extended space needs ECAM (parked above).
- **BIST/ROM/subsystem-id writable fields**: all RO here -- the
  i440FX PMC has none writable; QEMU's default write mask matches.
