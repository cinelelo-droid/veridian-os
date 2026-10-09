# FIX: w25-fix-pci-config (fix/kernel-src)

Lane `w25-fix-pci-config`, branch `lane/w25-fix-pci-config` off
`origin/wave1/integration` tip `4c59d2645`. Heals the substantive
findings of `w25-audit-pci-config`
(`docs/tracku/reviews/w25-pci-config.md`,
`docs/audits/AUDIT-PCI-CONFIG-W1.md`), integrator-verified on the
bytes. F-PCI-7/9/11/12 are RULED records and untouched.
`AUDIT_FINDINGS.md` untouched (integrator-owned ledger).

## F-PCI-1 (P1) -- BAR-probe restore swallowed `let _ =`

**Before:** `collect_endpoint_bar_probes`
(kernel/src/main.rs, probe leg) restored each BAR dword and the ROM
BAR with `let _ = pci::ecam::write_config_u32(...)`. An EcamTransient
between mask-read and restore left a BAR at `0xFFFF_FFFF` while the
COMMAND restore re-enabled MSE+BME -- the join then decoded sizes
off a half-armed BAR.

**After:** every restore write folds into a `restored` flag
(`restored &= pci::ecam::write_config_u32(...).is_ok()`). On any
refusal the probe zeroes `masks` and `rom_mask` -- recorded as
untrusted -- so the join verdicts `BarUnsized` instead of decoding,
and the `[P32-MMIO] probe` serial marker carries `restored={}`. No
`let _ =` remains in the probe body.

## F-PCI-2 (P1) -- header-blind arm loop

**Before:** the arm loop wrote 6 BAR slots + ROM BAR on every DMAR
ENDPOINT function regardless of `header_type`. On type-1 (bridge)
headers, dword offsets 0x18/0x1C/0x20/0x24 are bus-number and
forwarding registers -- the writes clobbered downstream routing and
the read-back decoded phantom `MmioWindow`s. `pci/ecam.rs`
`bar_count` (:199-203) was already header-aware; the probe was not.

**After:** the probe reads `header_type` (`HEADER_TYPE_DWORD_OFFSET
0x0C`, byte at dword[23:16] masked `& 0x7f`) and derives
`bar_slots`: type-0 -> 6, type-1 -> 2, other -> 0. Both arm/mask
loops run `0..bar_slots`; slots `bar_slots..6` are zeroed so the
join reads them `BarAbsent` verbatim. The ROM BAR offset is
header-shaped: `PCI_ROM_BAR_OFFSET` (0x30) for type-0,
`TYPE1_ROM_BAR_OFFSET` (0x38) for type-1, `None` otherwise. An
unreadable header_type yields `bar_slots == 0` -- fail closed.

## F-PCI-3 (P1) -- authored windows never consult the phys map

**Before:** `DeviceTree::author_mmio_window` /
`author_bar_window` checked overlap only against other device
records; a BAR-sized window over RAM, the kernel image, firmware
regions, or an ECAM aperture authored a real `MmioWindow` grant.

**After:** `DeviceTree` carries `phys_deny`:
`[Option<PhysDenyWindow>; MAX_PHYS_DENY_WINDOWS]` with
`overlaps(window)` per entry. `author_mmio_window` refuses
`InvalidMemoryOverlap` on any denied overlap (same refusal
`author_bar_window` rides, since BAR windows author through it).
`boot_resource_hints` (main.rs) builds the list from the BootInfo
memory map's non-MMIO kinds (Usable / AcpiReclaimable / AcpiNvs /
BootloaderReclaimable / KernelAndModules / Framebuffer via
`checked_add`), the kernel image and stack, initrd/initramfs
windows, every `reserved_ranges` entry, and each MCFG ECAM span
(`base ..= base + (end_bus - start_bus + 1) << 20`);
`install_from_madt` registers them on the tree before
`author_declared_resources` -- unconditionally, not DMAR-gated.
Mmio/Reserved map kinds are deliberately NOT denied: real BARs
legitimately sit in reserved/MMIO phys (e.g. the LAPIC window);
the deny list covers exactly the spans no device may claim.

## F-PCI-4 (P2) -- COMMAND RMW clobbered STATUS under RW1C

**Before:** the probe's COMMAND dword write passed
`command & !COMMAND_MSE_BME` -- a dword-wide RMW whose high half
re-wrote STATUS verbatim, silently clearing RW1C parity/abort
evidence.

**After:** both writes mask to the low half --
`(command & 0xFFFF) & !COMMAND_MSE_BME` for the arm window and
`command & 0xFFFF` for restore -- the `door_cfg_write_command`
(ecam.rs ~:476) high16=0 convention. STATUS is never written.

## F-PCI-5 (P2) -- device-reported isolation premises -- HEALED

**Before:** `walk_upstream` (pci/capchain.rs) took the FIRST
topology device claiming `secondary_bus == current_bus` as parent,
and `bridge_scope_claim` (iommu/intel_vtd.rs) widened to
`BridgeSubHierarchy` on the bridge's device-programmed
secondary/subordinate bytes alone. A malicious or corrupted
function programming overlapping ranges could split the DMAR
isolation domain.

**Ruling: healed surgically** (the surgical bound exists). (a)
`walk_upstream` now collects claimants and requires the parent to
be UNIQUE -- two or more claimants `ChainBreak` at the walker
(`MAX_CHAIN_HOPS` raised to `pub(crate)` for reuse). (b)
`bridge_scope_claim`'s last hop cross-checks the claimed
`secondary..=subordinate` window against the enumerated topology:
every in-range same-segment function must chain up to THIS bridge
through unique-claimant hops, else the widening refuses to the
exact-device fallback. Divergence between device-programmed bytes
and enumerated topology can no longer mint a scope key.

## F-PCI-6 (P2) -- MSI bind bounded only by the ABI ceiling

**Before:** `interrupt_msi_bind` (cap/space.rs) rejected
`table_index > 0x7FF` -- the 11-bit ABI namespace bound -- but
never compared against the function's DECLARED MSI/MSI-X vector
count; an out-of-table bind minted a real IRTE + band.

**After:** the bind resolves the device record's
`msi_capability` evidence, which names each observed cap-header
offset, and reads the declared count through `door_cfg_read` at
those offsets -- MSI message-control MMC dword[19:17] -> `1 << n`;
MSI-X message-control table size dword[26:16] + 1 -- then refuses
any `table_index` not inside the covering declaration
(`list_malformed` evidence or an unreadable control dword yields
no proven bound -> fail closed). The refusal precedes
`msi_vector_alloc`. No evidence-struct fields were added (the
`EndpointMsiProbe`/`PciMsiCapabilityEvidence` literal-initializer
sites in r_plat_wire2, r_class2_r3_corr, r_class2_r2_corr, r36_8,
r36_3 would all break); the declared count is collected at bind
time into the evidence's named offsets instead.

## F-PCI-8 (n) -- `config_phys` latent BDF bound

**After:** `config_phys` refuses `bdf.device >= 32 ||
bdf.function >= 8` with `EcamOverflow` before the phys math --
last line of defense, since `Bdf` is pub-constructible.

## F-PCI-10 (n) -- duplicate BDF registration

**After:** `register_device` scans for a live entry with the same
BDF before the slot scan and refuses with the new
`HandoffError::DuplicateBdf`. A duplicate would split the
device's `handed_off` lifecycle across two rows that the
`_for_bdf` helpers both resolve.

## Scope + gates

kernel/src edits are confined to: main.rs, pci/ecam.rs,
pci/capchain.rs, iommu/intel_vtd.rs, platform/device_tree.rs,
platform/mod.rs, platform/wiring.rs, cap/space.rs,
virtio/handoff.rs. `EndpointBarProbe` was left field-stable (14
literal-initializer sites): restore-incomplete is signaled by
masks-zeroed + `restored=false` in the marker.

Expected-red: r_audit_pci_config's `defect_state_pins` live-check
the defective shapes and flip red on the heals by design
(F-PCI-1/2/4/10 needles gone, F-PCI-5/6 premises bound); the audit
module's lexical-recount pins drift on the src edits (sanctioned,
disclosed in the sidecar with file/needle). Census pins drift
likewise.

Gates: own module green + `--lib r_audit_pci_config` (flips
disclosed) + `cargo check -p veridian-kernel --target
x86_64-unknown-none` (+ TCG feature profile
`r02b-i1-logical-topology,pci-program,iommu-program-confirm`) +
`bash tools/check-abi-freeze.sh` PASS + `rustfmt --edition 2021`
on the pin file + US-ASCII. Verbatim tails in the sidecar.
PR base `wave1/integration`.
