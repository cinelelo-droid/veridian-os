# ADR: W14 -- virtio MSI-X delivery end-to-end

Lane `w14-virtio-msix` (`feat/w14-virtio-msix`, PR base
`wave1/integration`, title `w14-virtio-msix: xN`).

## Context

PCI enumeration works (pci-hostbridge chain: the guest accepts
config mechanism 1, bus 0 enumerates). The three virtio functions -- 
blk `0x1042` (00:02.0), net `0x1041` (00:03.0), rng `0x1044`
(00:04.0) -- already claim honest MSI-X machinery in their merged
models (`vmm_smoke/src/virtio/pci.rs`): the cap lives at 0x40 with
the chain continuing to the four `virtio_pci_cap` entries, table/PBA
are decoded out of BAR3 (`BIR=3`, table offset 0, PBA offset
`MSIX_PBA_OFF` = 0x800), `msix_decide` yields
`InjectDecision::{Inject{addr,data}, Masked, Unmapped, Disabled}`,
and the leg pins BAR3 backing pages at `ram_size + {0,0x1000,0x2000}`
(blk/net/rng) inside the flat guest window.

The gap this lane closes is the delivery leg: every service loop
injected `data as u8` through `vm_inject_interrupt` verbatim,
ignoring the message's `addr` entirely -- the door the merged virtio
models claim (a DMA write into the local-APIC `0xFEE0_0000` window)
was never entered. A guest table entry carrying `dest != BSP`, a
reserved delivery mode, or an address outside the APIC window would
have delivered anyway -- an unfaithful sink.

## Decision

**The MSI message is a DMA write at the LAPIC message sink.**
`con::Lapic` gains `msi_write(addr: u64, data: u32) -> MsiOutcome`:
the message enters only when `addr[31:20] == 0xFEE` (outside the
window it is an ordinary guest-RAM store, `NonApic`), decodes the
xAPIC address layout -- `addr[19:12]` destination, bit 3 redirection
hint, bit 2 destination mode -- and the data layout -- vector
`data[7:0]`, delivery mode `data[10:8]`, trigger level `data[15]` -- 
then resolves the destination through the same decoder the ICR
surface uses and latches the vector into the same `ipi`/`nmi`
legs the drain consumes. The latch rides the IF gate like every
other producer; `take_ipi_kind` reports `IpiSrc::{Icr,Msi}` so the
leg counts MSI-X deliveries apart from ICR self-IPIs.

**`dest_targeted` is the shared decode.** `icr_self_targeted`'s
physical/logical arms extract into `dest_targeted(logical, dest)`
unchanged -- shorthand dispatch stays at the ICR surface (messages
carry no shorthand; the redirection-hint bit selects the
lowest-priority agent inside the decoded set -- degenerate on a
single-vCPU model: the BSP wins any set it belongs to, and a set
without it routes Remote, corr-w14-virtio-msix).
xAPIC callers hand it the 8-bit field, x2APIC callers the full
32-bit field.

**Census is a partition.** Every offered message lands in exactly
one `msi_*` bucket -- `nonapic` first, then `illegal` (reserved DM,
vector<16 on Fixed/Lowest, level-trigger on a non-INIT mode; DM=6
SIPI is illegal for MSI -- a message cannot SIPI), `undecoded`,
`remote`, `parked` (SMI/INIT/ExtINT -- no SMM, no live reset, no
PIC vector path), `latched` -- the same precedence discipline as
`note_icr` (F-W13SIPI-REV-2). The latch side-effect mirrors the
ICR convention too: it records under a disabled unit and stays
latent until enable (F-W13SIPI-REV-1), never dropping.

**The leg's write census is a poll-diff.** The pinned BAR3 pages
are committed guest RAM -- a guest table store lands with no exit,
so an honest `tblwr` count is a per-exit shadow diff of the table
dwords plus the PBA dwords, not an intercept. `w14_poll` also
samples `msix_config_vector`/`queue(q).msix_vector` (the
driver-visible vector assignments) and folds in the model's own
`msix_census` (table-entry reads + PBA latches -- the rd side and
the masked-injection record). cfg-arm bumps classify each CFC
write as probe/commit/capwr and count reads; the whole ledger is
the `W14Msix` struct and `w14_deliver` is the one funnel every
service loop's `step.irq` passes through.

**Done lines name the chain.** `w14 blk done:` / `w14 net done:` /
`w14 rng done:` print every ledger field
(`cfg=<rd>,<wr> bar=<probe>,<commit> capwr=<n> en=<e> fm=<f>
vec=<c>,<q0>,<q1> vprog=<n> tblwr=<n> tblrd=<n> pba=<n>
dec=<i>,<m>,<u>,<d> msi=<lat>,<na>,<rm>,<ud>,<il>,<pk>`) and
`w14 done:` prints the sink-side tallies plus `msi_delivered` -- 
the count of MSI-sourced vectors the drain consumed.

## Alternatives considered -- and rejected

- **Keep `data as u8` direct inject.** Rejected: it is the
  unfaithful door the mission names -- the message's address is
  never decoded, so a wrong-destination or malformed message still
  delivers.
- **Route MSI through the IOAPIC.** Rejected: an MSI message is a
  LAPIC-targeted write, not an IOAPIC pin -- the IOAPIC door would
  decode a vector with no destination semantics and re-invent the
  delivery-mode partition.
- **EPT-write-trap the BAR3 page for write census.** Rejected: it
  costs an exit per guest store purely to count; the poll-diff is
  the same evidence with zero hot-path cost, and the table bytes
  the device consumes are already RAM (P31-R3), not MMIO.
- **Extend `vm_inject_interrupt` with an addr param.** Rejected:
  the syscall door injects a fixed vector unconditionally -- the
  malformed/remote/parked dispositions would still be decided
  nowhere, and the LAPIC model is exactly where destination +
  delivery-mode decode already lives.

## Parked items (verbatim from mission constraints)

- Guest `pci 0000:`-class bind prints are parked verbatim -- virtio
  binds depend on the guest kernel's `.config`/drivers (virtio-pci
  is built-in in the shipped bzImage; no IKCONFIG present), and on
  init reaching `do_initcalls`. The census tail is the evidence
  either way; a bind print is not fabricated.
- Cluster-model logical destinations resolve `Undecoded` (the
  model runs flat); logical-mode messages under x2APIC are named
  `Undecoded` -- the 8-bit MDA field cannot carry the 32-bit
  cluster|mask destination.
- SMI/INIT/ExtINT delivery modes are named `Parked` -- no SMM, no
  live reset, no PIC vector path on this platform model.

## Bounds

- `vmm_smoke` + boot cfg-decode domains only; zero `kernel/src`
  bytes. Same-arm conventions (PciCf8 route, `w11_cfg_decode`,
  `w12_cfg_write`/`w12_cfg_read` BAR3 legs) -- no second config path.
- Service loops changed signature (`vm_cptr` -> `lapic` + census);
  the inject-door syscall is unchanged.
- `data as u8` is gone from the virtio IRQ path -- the message's
  address is always decoded.
