# Lane w14-virtio-msix -- virtio MSI-X delivery end-to-end

Lane doc for `feat/w14-virtio-msix` (PR `w14-virtio-msix: xN`,
base `wave1/integration`). ADR: `docs/adr/W14_VIRTIO_MSIX.md`.
Sidecar: `kernel/logs/solo-integration/w14-virtio-msix.cmd.txt`.

## Mission

PCI enumeration works (pci-hostbridge chain: guest accepts config
mechanism 1, bus 0 enumerated). The virtio functions (blk 0x1042,
net 0x1041, rng 0x1044) claimed MSI-X doors in their models -- this
lane closes the honest end-to-end path so the guest's virtio driver
binding actually configures and receives MSI-X interrupts.

## What the merged tree already carried (overlap note)

Verified at lane start -- the pci-hostbridge corr landing is fused
(`corr-w13-virtio-rng` carried `pcihost.rs` + the `HOST_SLOT` arm),
and the virtio models were already honest about MSI-X:

- `vmm_smoke/src/virtio/pci.rs`: cap 0x11 at `CAP_MSIX_OFF`=0x40
  heading the chain (-> common 0x50 -> notify 0x60 -> isr 0x74 ->
  device 0x84), table `BIR=3` offset 0, PBA `BIR=3` offset 0x800,
  table size `NQ+1`; `msix_table_entry` reads the RAM-backed table;
  `set_pba_bit` latches a pending bit; `msix_decide` yields
  `Inject{addr,data}` / `Masked` / `Unmapped` / `Disabled`;
  `bar_probe`/`bar_size` machinery honors the 0xFF sizing writes.
- `vmm_smoke/src/linux_leg.rs`: the PciCf8 route + `w11_cfg_decode`
  arms, `w12_cfg_write`/`w12_cfg_read` BAR3 leg pinning each
  function's BAR3 page at `ram_size + {0,0x1000,0x2000}` inside the
  flat window (eager `gmem_map` + shadowed read-back).

The lane's real delta was delivery + evidence, not the surface.

## What this lane changed

- `vmm_smoke/src/boot/consumer.rs` -- the message sink:
  `Lapic::msi_write(addr, data) -> MsiOutcome` (window check, dest /
  delivery-mode decode via the extracted `dest_targeted`, partition
  census `msi_*`, latch into `ipi`/`nmi` legs), `MsiTally` +
  `msi_tally()`, `IpiSrc` + `take_ipi_kind()` carrying the latch's
  producer, `ipi_from_msi` flag cleared on ICR latches.
- `vmm_smoke/src/virtio/pci.rs` -- W14 getters + model census:
  `msix_config_vector()`, `QueueSlot::msix_vector()`, `msix_census()`
  = (table-entry reads, PBA latches).
- `vmm_smoke/src/linux_leg.rs` -- the leg: `W14Msix` census struct,
  `w14_deliver` (per-outcome counting + `lapic.msi_write`),
  `w14_poll` (per-exit table/PBA shadow-diff + vector-assignment
  sampling + model-census fold), `w14_cfg_field` (BAR probe/commit +
  cap-write classification at the CFC arms), `w14_msix_done` (the
  per-function line), `take_ipi_kind` at the drain counting
  `msi_delivered`, `w14 done:` sink line.

## Evidence

Canonical log: `kernel/logs/w14-virtio-msix/carrier-release.host-smp1-m768.log`
(tools/run-w3-linux-guest-r2.sh `--linux-guest-carrier --cpu host
--smp 1 --memory 768 --release`).

NEW TAIL (verbatim) -- 160,253 lines, terminal_marker=observed,
sha256=f6e25a7e95c632ad73fb23ce6ab4774ae9fa38baa167c704c96afca3e99649fc.
The guest's stream still ends at the same triple-fault halt
class (`VM-exit reason=0xc`) and the run closes by design with
every w14 census line landing -- honest zeros end-to-end: the
guest enumerated bus 0 (host-side census prints the three
functions present; cfg reads 5/4/4 reach the dispatch arms)
then never programmed BARs or MSI-X vectors. Verbatim:

   [vmm_smoke] w4 run done: exits=30899 guest_bytes=14690 unsupported_msrs=3
   [vmm_smoke] w11 done: mmio_logs=48 hpet_fired=0 ioapic_delivered=0 undecoded=0
   [vmm_smoke] w12 done: pit_edges=0 rtc_fires=0 rtc_seconds=308 pit_claimed=0 present=1 tx_chunks=0 tx_bytes=0 needs_reset=0 notify_pages=0
   [vmm_smoke] w13 done: pic_raises=0 pic_injects=0 pic_out=0 pic_spurious=0 pic_imr=0x0
   [vmm_smoke] w13 done: rx_delivered=0 rbr_reads=2 oe=0 irq_edges=0 inj4=0 armed=0
   [vmm_smoke] w13 done: rng_present=1 rng_fills=0 rng_bytes=0 rng_needs_reset=0 rng_notify=0
   [vmm_smoke] w14 blk done: cfg=5,0 bar=0,0 capwr=0 en=0 fm=0 vec=0xffff,0xffff,0xffff vprog=0 tblwr=0 tblrd=0 pba=0 dec=0,0,0,0 msi=0,0,0,0,0,0
   [vmm_smoke] w14 net done: cfg=4,0 bar=0,0 capwr=0 en=0 fm=0 vec=0xffff,0xffff,0xffff vprog=0 tblwr=0 tblrd=0 pba=0 dec=0,0,0,0 msi=0,0,0,0,0,0
   [vmm_smoke] w14 rng done: cfg=4,0 bar=0,0 capwr=0 en=0 fm=0 vec=0xffff,0xffff,0xffff vprog=0 tblwr=0 tblrd=0 pba=0 dec=0,0,0,0 msi=0,0,0,0,0,0
   [vmm_smoke] w14 done: msi_delivered=0 msi_seen=0 latched=0 nonapic=0 remote=0 undec=0 illegal=0 parked=0

### Parked items (verbatim)

- Guest `pci 0000:`-class bind prints: parked -- virtio binds depend
  on the guest kernel's .config/drivers (virtio-pci is built into
  the shipped bzImage) and on init reaching `do_initcalls`; the
  census tail is the honest evidence either way. Not fabricated.

## Pins

`kernel/tests/r01a-host/src/r_w14_virtio_msix.rs` -- 15 tests:
capability chain + BIR/table-size, BAR probe sizing, table
roundtrip + model census, masked->PBA, decision gating, vector
fields, sink partition + IpiSrc attribution + latent-under-disabled
+ x2APIC forms, raise-to-sink end-to-end, leg wiring anchors, docs,
bookkeeping.

## Gates

Serial suite (own pins green), `tools/check-abi-freeze.sh`,
`cargo check -p vmm_smoke --target x86_64-unknown-none`, rustfmt on
lane-authored files, US-ASCII on authored lines.
