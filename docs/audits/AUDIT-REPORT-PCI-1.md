# AUDIT-REPORT-PCI-1 — the twenty-fifth external adversarial audit cycle

**Lane:** `audit/pci-1` (audit-pci-1). Audited tree `9b211cd9` on
`hoplite/parion-f1e092d0`. Read-only on `kernel/src`, `user/`, `init/`,
`bootloader/`, `shared/` — this lane adds this report, the host pins
`kernel/tests/r01a-host/src/r_pci_audit1.rs`, the README tally row,
the `| audit-pci-1 |` U-ledger row, and the lane sidecar. Conventions
replicated verbatim from the 39.2/ASSIST/INIT/SHELL/VFS/D3/CAP/LLM/
SCHED/MEM/VIRT/ARCH/BOOT/ULIB/COMP/SYSCALL/TCB/CNODE/IOMMU/VMM/URT/
LEFTOVER/PLAT cycles. **This cycle closes the kernel/src ledger:**
`acpi/` (9 files / 2,920 LoC) and `pci/` (5 files / 1,124 LoC) were
the last unaudited kernel clusters — every `kernel/src` cluster has
now had a dedicated external cycle.

**Verdict:** `findings-filed` — **1c/0M/2m/2n** — F-PCI-1-1..5 plus
notes A-PCI-1-1..5. Host suite gate
`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml`;
`tools/check-abi-freeze.sh`; `cargo check -p veridian-kernel`.
TCG-only evidence, never hardware.

## A. Surfaces table

| surface | files | verdict |
|---|---|---|
| `acpi/` — the raw firmware parsers feeding the platform/ adapters: RSDP scan, RSDT/XSDT root enumeration, per-table descriptor validation, MADT/HPET/FADT/MCFG/DMAR/IVRS payload walks | `mod.rs` (253), `rsdp.rs` (85), `sdt.rs` (149), `madt.rs` (1137), `mcfg.rs` (95), `fadt.rs` (337), `hpet.rs` (246), `dmar.rs` (334), `ivrs.rs` (284) | `findings-filed` — F-PCI-1-3 (MCFG cross-entry overlap never refused — first-match resolution steers the door to a wrong ECAM window) + F-PCI-1-5 (scope-pipeline strictness asymmetries); the checksum/computed-length gate census itself is conformant (§B) — every parser validates signature + declared-length + checksum before any field is trusted, every nested-structure walk is `checked_add`-bounded with `length < header` refuse |
| `pci/` — config-space enumeration, BAR decode, capability-chain walks, the claim door's ECAM legs | `mod.rs` (33), `device.rs` (76), `topology.rs` (31), `ecam.rs` (443), `capchain.rs` (541) | `findings-filed` — **F-PCI-1-1 critical** (`walk_extended_caps`'s `visited` bitmap is `[false; 256]` indexed by `pointer/4 ∈ 64..=1023` — any extended capability at offset ≥ 0x400 is an index-OOB **kernel panic** on the §6.5 chain-probe path), F-PCI-1-2 (`door_msix_cap_offset` drops two gates its sibling `walk_standard_caps` enforces — the Status.CapList bit and the ≤0xFC pointer bound — so a garbage `0x34` chain or a pointer into the extended region can fabricate an "MSI-X cap" offset the write leg then RMWs), F-PCI-1-4 (the BAR-probe's OR-accumulated `armed` breaks the documented `masks[i] = 0 → BarUnsized` contract on partial arm failure); the ECAM address arithmetic and the enumerate bus-loop are conformant |

## B. Surface dispositions

### `acpi/` — findings-filed (MCFG overlap + strictness nits; the parser discipline holds)

`mod.rs` — `probe()` walks RSDP → XSDT/RSDT → per-table descriptors
through three trust gates before any field is read: `rsdp::parse`
pins signature + v1 checksum on the 20-byte base, then for v2 re-reads
the declared length (36..=4096), re-slices, and checksums the full
declared extent (`rsdp.rs:30-62`); the EBDA/`0xE0000` scan is a
16-byte-strided signature+checksum match, first match wins, errors
propagate. `phys_slice` (:217-225) bounds `phys+len` to
`direct_map_phys_extent()` via `checked_add` — the F-BOOT-1-11 fix is
present and correct; `phys_to_virt` (:211-215) `checked_add`s the
direct-map offset before the `as usize` cast. `sdt.rs` —
`read_descriptor` (:55-96) validates signature, declared length
(36..=1 MiB), and checksum before a descriptor is trusted;
`enumerate_root` (:103-148) requires `payload_len % entry_size == 0`,
skips `table_phys == 0`, treats a per-entry `read_descriptor` failure
as skip-not-fatal (under-coverage, fail-safe direction), and journals
`TableListFull` on the Vec cap. `madt.rs` — declared length must equal
`bytes.len()` exactly (:194-199), checksum verified, the entry walk is
`checked_add`-bounded with `entry_len == 0` rejected and `require_len`
per record kind (:630); capacity-capped heapless Vecs throughout;
`normalize` runs uniqueness/inconsistency/conflict validation
(duplicate APIC ids, conflicting ISO pairs `(bus, source_irq)`,
LAPIC-override conflicts, `x2apic`/`lapic` id coherence). `mcfg.rs` —
payload `% 16 == 0`, `start_bus ≤ end_bus`, `ecam_size`/`config_base_for_bus`
`checked_add`-bounded; the two filed nits live here (no cross-entry
overlap check — F-PCI-1-3 — and `entries.push` truncation logs+`break`s
where `sdt::enumerate_root` errors `TableListFull`). `fadt.rs` — FADT
signature, declared==len, checksum, revision≠0; GAS validation is the
rigorous leg (space whitelist, `bit_offset == 0`, `bit_width ∈
{0,24,32}`, `access_size 0..4`, IO port ≤ 0xFFFF, memory address ≤
2^52); legacy/extended conflict check (`compatible_blocks` — the
`as u16` port compare at :291 is safe because both sides were already
bounded to `≤ u16::MAX`); `finalize` refuses the impossible 24-bit
access / 32-bit value combination. `hpet.rs` — same discipline plus
SystemMemory-only GAS, nonzero hw-revision/vendor, address ≠ 0,
≤ 2^52, 8-byte aligned, `mmio_end = phys + 0xF8` checked, mapping page
count ≤ 2. `dmar.rs` — nested remap structures bounded (`length ≥ 4`,
`checked_add` slice-out), DRHD `flags & 0xFE` refused, RMRR
`reserved == 0` + `base ≤ limit` (post-F-IOMMU-1-14), device scopes
`length ≥ 8` with `path_truncated` propagated — the consumer
`bridge_scope_claim` (iommu/intel_vtd.rs:339) honors it and
under-claims rather than guessing a truncated path. `ivrs.rs` —
IVHD/IVMD bounded; `ivhd_entry_len` variable-stride (4/8/`0xF0`-byte
variants + 22-byte extended tail; unknown → `Err` — post-F-IOMMU-1-12);
`offset != len` after the entry walk → `Err`; IVMDs are log-only
consumers (amd_vi.rs:123-130 — no `base + length` arithmetic is ever
derived from them). The kernel-facing gate result: **no parser on this
surface trusts a field before the envelope that carries it is
validated** — the F-BOOT-1-11 phys-extent gate, the length/checksum
gates, and the nested-walk `checked_add` discipline are all present.

### `pci/` — findings-filed (one kernel-panic bug, one gate divergence)

`ecam.rs` — `enumerate_segment` iterates `start_bus..=end_bus` with a
`bus == end_bus` break **before** `wrapping_add(1)` — `end_bus = 0xFF`
terminates cleanly (the wrap is unreachable); functions 1-8 are only
probed when fn0 is multifunction; fn0 vendor `0xFFFF` → `continue`.
`read_device` reads bus numbers only when `header_type & 0x7f == 0x01`
(:105 — the BAR-alias hazard the naive shape would hit); BAR count is
per header base-type (0→6, 1→2, else 0 — conservative on type-2/CardBus
and unknown headers); `classify_bar` is read-only — enumeration makes
**no sizing writes** anywhere (the only `0xFFFFFFFF` arm/restore
sequence on the surface is the DMAR-scope BAR probe in `main.rs`, §F).
`config_phys` (:229-241) refuses `offset > 0x0FFC` or unaligned, and
`bus_base + (device<<15) + (function<<12) + offset` is fully
`checked_add` — a `device > 31`/`function > 7` BDF would alias into the
next bus window, but every production caller feeds a `PciBdf`-validated
or enumeration-derived BDF (the `.expect` in `as_pci_bdf` is
structurally infallible). `door_entry_for_bdf` (:349) checks segment
AND bus — the documented asymmetry vs bus-only `mcfg_entry_for_bus` is
deliberate (the probe path is read-only; the door is the write
authority). `door_cfg_write_command` (:376-382) is a correct RMW —
`((current & 0xffff) & !mask) | (value & mask)` preserves off-mask
command bits and writes the PCI_STATUS half as 0 (never clearing a
RW1C bit). `door_cfg_write_msix_mc` (:421-427) masked-RMWs only Enable
+ Function-Mask. `map_ecam_page` maps `WRITABLE|NO_CACHE|WRITE_THROUGH|
NO_EXECUTE` on every leg — the right flags for MMIO — but `.expect`s on
page-table OOM (panic posture, bounded page set — note A-PCI-1-4).
`topology.rs` — 64-device cap, `push_device` silently drops overflow
(fail-closed under-claim), `truncated_devices` is a log-once flag
(write-only observable — A-PCI-1-4). `device.rs` — `Bdf`/`PciBar`/
`PciDevice` carry **no capability-list or MSI fields at all** — the
shape that makes `declares_msi` unanswerable in production (A-PCI-1-1).
`capchain.rs` — `walk_standard_caps` (:195-216) gates on the Status
CapList bit, bounds pointers `0x40..=0xFC` dword-aligned, 48-hop bound;
`walk_extended_caps` (:265-325) is where **F-PCI-1-1** lives —
`visited = [false; 256]` is indexed by `pointer/4` over
`0x100..=0xFFC` (indices 64..=1023): any link ≥ 0x400 panics the
kernel. `walk_upstream` (:427-540) resolves each hop's parent by
`secondary_bus == current_bus`, bounded at 8 hops, fail-closed
`ChainBreak` on endpoint-class parents or missing claimants; ACS
evidence requires `capability & control` BOTH set for Redirected —
fail-closed when unreadable.

## Findings

#### F-PCI-1-1 (critical) — `walk_extended_caps`'s `visited` bitmap is `[false; 256]` but indexed `pointer/4 ∈ 64..=1023` — any extended capability at offset ≥ 0x400 is an index-out-of-bounds kernel panic on the boot-time §6.5 probe path

**surface:** `kernel/src/pci/capchain.rs:272-285` —

```rust
let mut pointer = EXT_CAP_BASE;            // 0x100
let mut visited = [false; 256];            // indices 0..=255
let mut hops = 0usize;
loop {
    if pointer == 0 { return Some(caps); }
    if !(EXT_CAP_BASE..=EXT_CAP_MAX_OFFSET).contains(&pointer) || pointer % 4 != 0 {
        return None;                        // range gate admits 0x100..=0xFFC
    }
    let dword_index = (pointer / 4) as usize;   // 0xFFC/4 = 1023
    if visited[dword_index] {              // PANIC for dword_index >= 256
        return None;
    }
    visited[dword_index] = true;
```

`EXT_CAP_MAX_OFFSET = 0xffc` (:68) so the range gate admits pointers
up to `0xFFC`; `dword_index` reaches `1023` while `visited` has 256
entries — `visited[256..=1023]` is an unconditional
`index out of bounds` panic. The walk's own doc (:258-264) claims "a
visited-offset cycle" returns `None` — the cycle check can never fire
above `0x400` because indexing it panics first.

**stream:** `collect_endpoint_chain_probes` (main.rs:1023-1067) → per
DMAR type-1 endpoint scope, `pci::capchain::probe_endpoint` (:100) →
`unsafe_capabilities` (:335, every `Devtype::Pcie` function) and, per
switch-downstream parent in `walk_upstream`, `acs_evidence` (:398) →
`walk_extended_caps`. The collector runs inside `run_phase11a_probe`
before `pci::probe`, gated on `all(feature =
"r02b-i1-logical-topology", feature = "pci")` — the production build's
default feature set — and it walks **real hardware config space
through the ECAM window**, not test fixtures.

**reach:** firmware + hardware controlled, no malformed table
required. `pointer` comes from the previous cap's `next` field
(`(raw >> 20) & 0xfff`) — a *well-formed* device whose extended
capability chain contains any entry at offset ≥ 0x400 panics the
kernel during boot. Deep ext-cap chains are routine on real PCIe
hardware (devices carrying SR-IOV/ACS/ATS/PASID/AER/vendor caps
commonly reach 0x400-0xFF0 — GPUs, DP/switch parts, enterprise NICs);
a malformed `next` ≥ 0x400 panics identically. The DMAR doesn't need
to be malformed either — any type-1 endpoint scope over such a device
suffices, and type-1 scopes on real VT-d firmware routinely cover
whole endpoint populations. `acs_evidence` widens reach: the panic
also fires on a scoped endpoint's *upstream switch downstream port*
with a deep chain — hardware the DMAR never names directly.

**bound analysis:** total availability loss — a `panic!` in the
phase-11a probe, before userspace, before the claim machinery exists.
No authority escapes the panic (the kernel simply halts), so the blast
radius is availability-only, but it is unconditional once the input
shape is met — there is no fallback, no verdict journal entry, and no
per-endpoint catch. This is not a speculative fault: the bitmap size
is an off-by-4× literal (`256` where the legal index range
`0x100/4..=0xFFC/4` needs `961`, or the index should be `(pointer -
0x100)/4` into `[false; 961]`/`[false; 1024]`).

**severity + trigger sketch:** **critical.** On TCG: a DMAR declaring
a type-1 endpoint scope over a function whose ext-cap chain links to
an offset ≥ 0x400 (or directly encodes `next = 0x4xx+`) panics
`collect_endpoint_chain_probes` mid-boot — the whole kernel halts, no
userspace ever runs. No hardware needed beyond what the QEMU device
model exposes, and no malformed input — a real device shape triggers
it.

**owner suggestion:** size the bitmap to the index domain —
`[false; 961]` with `let dword_index = ((pointer - EXT_CAP_BASE) / 4)
as usize`, or `[false; 1024]` keeping `pointer/4`. Audit lane does not
fix.

#### F-PCI-1-2 (minor) — `door_msix_cap_offset` walks the standard capability chain without the `Status.CapList` gate and allows pointers into the extended region — a fabricated `0x11` byte steers the MSI-X message-control write to a config offset the function never declared

**surface:** `kernel/src/pci/ecam.rs:390-413` —
`pub fn door_msix_cap_offset(bdf: Bdf) -> Option<u16>`; the sibling
that carries both missing gates is `capchain.rs:196-202`
(`walk_standard_caps`: `dump_u16(dump, STATUS_OFFSET) &
STATUS_CAP_LIST == 0 → Absent` — the walk never runs on a clear bit —
and `STANDARD_CAP_MAX = 0xfc` bounds every link inside the 256-byte
standard region).

**stream:** `SYS_DEVICE_CFG` write leg → `cap/space.rs::device_cfg`
(3325-3466: offset<0x1000 aligned, dir contract, CNode handle,
VirtioDevice cap type, WRITE right, CDT liveness, owner-of-claim-gen
match — all sound) → `door_msix_cap_offset(bdf)` → the returned
offset IS the `offset` the caller passes to
`door_cfg_write_msix_mc(bdf, offset, value)` → masked RMW
(`(current & !MSIX_MSG_CTRL_DOOR_MASK) | (value & mask)` — Enable +
Function Mask, dword bits 31/30) at that config offset.

**reach:** hardware-config controlled, claim-gated. Two missing
checks, one consequence each: (a) **no `Status.CapList` gate** — the
walk reads `0x34` unconditionally; a function whose status word has
the capabilities bit clear but garbage nonzero at `0x34` (defective
firmware/device state is exactly the hostile-but-bounded input class)
gets its garbage chain walked as if declared; (b) **no `≤ 0xFC`
bound** — the loop admits `ptr` up to `0xFFC` (`ptr + 4 > 0x1000`
refuses only past-4K), so a chain can jump into the extended
capability region `≥ 0x100` where a dword's *low byte* is not a
standard cap id at all (ext cap ids are 16-bit at bits 15:0 — a
dword reading `0x????0011` low-byte-matches `0x11`) or into vendor
space — any dword whose low byte is `0x11` ends the walk "found".

**bound analysis:** the write that follows stays inside the claimed
function's own 4-KiB config page and touches only two mask bits — but
it lands at a dword the device never declared as MSI-X message
control. Inside a real function's config space those two bits can sit
on live control fields of other capabilities (ACS/PASID/vendor
control dwords in the ext region, standard caps mis-found below
0x100). Bounded to the claim-owned function's own page, 2 bits,
malformed-chain reach — but the door's entire authorization contract
is "`offset` is the function's real MSI-X cap", and the gate that
establishes that is under-constrained. The self-loop guard
(`next == ptr → None`) misses 2+-node cycles — the 32-hop bound
catches them, so that's belt-and-suspenders, not the defect.

**severity + trigger sketch:** **minor.** A device (or its config
backing) presenting a nonzero garbage `0x34` pointer with the CapList
status bit clear, terminating a fabricated chain on any dword with
low byte `0x11` — the door then writes MSI-X enable/mask semantics at
that offset. Claim owner drives it; the damage stays inside the
claimed function.

**owner suggestion:** read the Status word first and refuse when
`STATUS_CAP_LIST` is clear; bound `ptr` to `0x40..=0xFC` exactly like
`walk_standard_caps`. Audit lane does not fix.

#### F-PCI-1-3 (minor) — `mcfg::parse` never validates cross-entry (segment_group, bus-range) overlap — every resolver takes the first match, so an overlapping duplicate steers the door's RMW writes to the wrong ECAM window

**surface:** `kernel/src/acpi/mcfg.rs:56-94` — `parse` checks each
entry's `start_bus ≤ end_bus` and pushes up to `MAX_MCFG_ENTRIES = 8`;
there is no pairwise overlap/disjointness pass. The first-match
consumers: `ecam.rs:349-360` `door_entry_for_bdf` (segment + bus
`.find().copied()` — the door's write authority),
`capchain.rs:139-148` `entry_for_bdf`, `capchain.rs:152-162`
`is_root_bus`, `ecam.rs:258-262` `mcfg_entry_for_bus`,
`ecam.rs:29-38` `enumerate_into` (iterates every entry → overlapped
buses enumerate twice, pushing duplicate `PciDevice` records into the
64-cap topology).

**stream:** malformed MCFG (two entries, same `segment_group`,
overlapping `start_bus..=end_bus`, different `base_address`) →
checksum/length gates pass (the table is well-formed as an SDT — the
defect is semantic) → a BDF in the overlap resolves via `.find` to
the **first** entry's `base_address` regardless of which window the
firmware intended → `config_phys` computes `wrong_base +
bus_dev_fn_offsets` → `door_cfg_read`/`door_cfg_write_command`/
`door_cfg_write_msix_mc` read and RMW a different physical aperture
than the claim's record names.

**reach:** malformed-firmware controlled (the audit premise for this
surface is exactly that), no hardware cooperation needed — the second
entry simply exists in the table. Claim-gated on the write side: a
claimant on BDF X inside the overlap writes to whichever physical
function decodes at `first_entry.base + offsets` — potentially a
function the claim does not own.

**bound analysis:** masked-2-bit RMW + reads only (the door never
writes outside `PCI_COMMAND_DOOR_MASK`/`MSIX_MSG_CTRL_DOOR_MASK`);
bounded to overlapped buses and to entries a valid signed-checksum
MCFG carries. The enumeration side double-registers devices — the
topology duplicates are benign (claims and `walk_upstream` resolve
deterministically to the first occurrence), but the door's
segment-and-bus match makes the ambiguity structural: it selects the
wrong window deterministically, not randomly. The correct discipline
is "no two entries may cover the same (segment, bus)" — cheap (≤8
entries, O(n²) on 8 elements).

**severity + trigger sketch:** **minor.** Crafted MCFG with entries
(seg0, buses 0-63, base A) and (seg0, buses 32-95, base B): a claim on
32:04.0 RMWs `A + (32<<20) + …` while `B` owns the bus — writes reach
the wrong function's command register. No live-tree producer emits
such an MCFG today; the fix is a disjointness check at parse.

**owner suggestion:** after `entries.push`, verify the new entry's
(segment, [start,end]) overlaps no existing entry's — refuse the
table (or refuse the later entry) on overlap. Audit lane does not
fix.

#### F-PCI-1-4 (nit) — `collect_endpoint_bar_probes`'s `armed` is an OR over all arm writes — a partial arm failure leaves `masks[i]` holding the un-armed BAR's *original* dword, which `bar_extent` then decodes as a size mask into a fabricated extent

**surface:** `kernel/src/main.rs:918-939` —
`armed |= write_config_u32(...)` per slot, then `if armed { masks =
read_bar_dwords(...) }`; the doc at :884-886 claims "a refused
write/read leaves `masks[i] = 0` — `BarUnsized`, never a guessed
extent". The decoder is `iommu_wiring.rs:621-639` (`bar_extent`):
`(! (masks[i] & 0xFFFF_FFF0)).wrapping_add(1)` rounded to pages.

**stream:** if one BAR's arm write fails while a sibling's succeeds,
`armed` is still `true`, `read_bar_dwords` re-reads ALL slots — and
the failed slot's read-back is its **un-armed** value = the
programmed BAR base (e.g. `0xF000_0000`), not a size mask.
`decode_bar` reads `bars[i]` (the real base) as `Memory{phys}` and
`bar_extent` decodes `masks[i]` = the same base dword as a mask:
`!(0xF000_0000 & ~0xF) + 1 = 0x1000_0000` — a fabricated 256 MiB
extent at the BAR's own base → `author_bar_window` authors an
over-claimed `MmioWindow` the claim can then mint IoMem caps over —
phys the device may not actually decode.

**reach:** thin. `write_config_u32` on a validated entry/BDF/aligned
offset cannot practically fail — `config_phys` is pure arithmetic and
`write_dword_phys` is a volatile store; the only failure mode is
`map_ecam_page`'s `.expect` which panics rather than returning Err.
So the OR-arm conflation is a latent contract break, not a live one:
the doc-comment invariant "refused write → mask 0" is false in code
shape, reachable only if a write path that can fail is ever
introduced (or on a platform where the ECAM store can fault).

**bound analysis:** fabricated extent is round-up-shaped and
page-aligned at the BAR's real base — over-claim bounded to ≤ the
dword's complement span (up to ~4 GiB minus base) on the record of a
device the DMAR scoped. Claim mints real caps from the record, so the
over-claim is claimable — but today's write path can't produce the
partial-arm state.

**severity + trigger sketch:** **nit.** Latent: needs a fallible
ECAM write that fails on one slot and succeeds on another. The
fix shape: read `masks[i]` per-slot only when slot `i`'s own arm
succeeded (track `armed` per-slot, or AND the per-slot result into
the read-back).

**owner suggestion:** per-slot `armed[i]` so a failed arm yields
`masks[i] = 0` as the comment already promises. Audit lane does not
fix.

#### F-PCI-1-5 (nit) — scope-pipeline strictness asymmetries: device-scope reserved bytes unchecked, odd `length` silently truncates a byte, and `join_iommu_inventory` aborts the whole DMAR install on one out-of-range scope BDF while the probe collectors skip it

**surface:** `kernel/src/acpi/dmar.rs:265-333`
(`parse_device_scopes` — bytes 2-3 of each scope are spec-reserved
and never checked; `(length - 6) / 2` at :292 truncates a dangling
byte on odd `length`), vs the strictness the same file enforces one
function up (`parse_rmrr` :241-243 refuses nonzero reserved;
`parse_drhd` :216 refuses `flags & 0xFE`). The second half lives at
`platform/wiring.rs:601-629` + `iommu_wiring.rs:172-173` —
`dmar_endpoint_bdfs` drops an invalid scope
(`if let Ok(bdf) = PciBdf::new(...)`) and `collect_endpoint_*` skips
it identically, but `join_iommu_inventory`'s
`PciBdf::new(...).map_err(|_| InvalidProperty)?` aborts the whole
`apply_dmar_inventory_with_probes` — one malformed scope BDF fails
the entire DMAR install.

**stream:** DMAR → `parse` → `drhds[].scopes[]` → (install leg)
`apply_dmar_inventory_with_probes` → `join_iommu_inventory` — a
scope with `device > 31` or `function > 7` makes the join return Err
→ "callers discard the partially-written tree; coverage stays
DEVICE_UNKNOWN/Blocked downstream" — every device loses DMA
authority, not just the malformed scope's. The probe collectors take
the lenient path (skip the scope, keep probing others) — so the
lenient collectors' work is moot whenever the strict join already
aborted.

**reach:** malformed-firmware controlled. Both behaviors fail closed —
the strict path denies-all, the lenient path under-covers — so there
is no authority escape; the finding is the *asymmetry* (one bad byte
chooses deny-everything vs skip-one) and the unchecked reserved field
(a consistency hole in a file that elsewhere refuses reserved bits on
principle, post-F-IOMMU-1-14).

**bound analysis:** availability-only divergence; `ReservedBytes`-class
strictness exists as precedent in this file's own vocabulary. The
`path_truncated` flag is correctly propagated and consumed
(intel_vtd.rs:339 under-claims) — the dangling-byte case never
corrupts sync (`offset += length` advances by the declared length).

**severity + trigger sketch:** **nit.** Crafted DMAR with one
endpoint scope `device = 40` — install aborts, all devices blocked;
or scope reserved bytes nonzero — silently accepted while the RMRR
two bytes over would refuse the structure.

**owner suggestion:** pick one posture — either `join_iommu_inventory`
skips invalid BDF scopes like the collectors (per-scope fail-close),
or the collectors abort like the join; and check scope reserved bytes
+ even `length` the way `parse_rmrr` checks its reserved field.
Audit lane does not fix.

## Notes (A-PCI-1)

- **A-PCI-1-1** — F-PLAT-1-2's premise is deeper than that report
  scoped: `enumerate_pci_semantics`
  (`platform/adapters/pci_enumeration.rs:476`) remains zero-caller in
  `kernel/src` at `9b211cd9` (mechanical census in §I — every hit is
  the definition, the `adapters/mod.rs` re-export, or `kernel/tests`),
  and the production record `pci/device.rs::PciDevice` captures **no
  capability state at all** — no MSI/MSI-X fields, no cap list. So
  `declares_msi` (cap/space.rs) has no real evidence source anywhere
  in the live tree: not merely "the richer enumerator isn't wired",
  but "the field the join fabricates cannot be honest given what the
  live enumerator records". The production path is MSI-blind at the
  *record* layer, not just the call-site layer.
- **A-PCI-1-2** — `collect_endpoint_bar_probes` (main.rs:843-995)
  has no vendor/absence gate — its sibling `probe_endpoint` refuses
  `0xFFFF` vendors at capchain.rs:107-111, but an absent DMAR-scope
  function reads all-ones and pushes a probe with
  `bars = masks = rom_bar = rom_mask = 0xFFFFFFFF`. Every consumer arm
  then fails closed (`decode_bar(0xFFFFFFFF)` → `BarIo` ×6;
  `rom_phys = 0xFFFFF800` fails `MmioWindow::new`'s 4-KiB alignment →
  `BarUnaligned`; the IRQ twin's `line = 0xFF` → `Unbindable`,
  whose doc at iommu_wiring.rs:254-255 explicitly names the
  absent-function case) — so the gap costs verdict noise vs the
  `Unprobed` verdict the collector's own doc promises (:837-841),
  not authored windows.
- **A-PCI-1-3** — `acpi/mod.rs:238-250` `read_u16/u32/u64` slice with
  `bytes.get(offset..offset + N)` (non-checked add) while `madt.rs`,
  `fadt.rs`, `hpet.rs` carry `checked_add` copies of the same helpers —
  unreachable today (every call site's offset is already
  length-bounded, so `offset + N` can't wrap) but an asymmetry in the
  same idiom, in the file the others were hardened against.
- **A-PCI-1-4** — three postures, all documented-benign:
  `read_config_dump` (ecam.rs:304-315) skips a failed dword leaving
  zeros — consumers tolerate the partial dump (vendor-0xFFFF gate
  still reads its own dword); `map_ecam_page` (ecam.rs:244-255)
  `.expect`s on page-table OOM — panic posture on a door path,
  bounded by the ECAM-page set; `topology.rs:14`
  `truncated_devices` is write-only observable (a log-once flag with
  no accessor — a truncated topology is indistinguishable downstream,
  which is the fail-closed under-claim anyway).
- **A-PCI-1-5** — contradictory-table tolerances:
  `fadt.rs:146` accepts `PM_TMR_LEN == 0` while still honoring a
  nonzero `PM_TMR_BLK` (spec-inconsistent combination, tolerated);
  `dmar.rs` records `host_address_width`/DRHD `flags` raw —
  consumer-validated downstream (`include_all` reads bit 0, reserved
  bits already refused); IVMD `memory_base`/`memory_length` are
  stored but never consumed (amd_vi.rs:123-130 logs only — no
  arithmetic derives from them).

## C. Coverage matrix

| commissioned axis | probed | outcome |
|---|---|---|
| Arithmetic on table-declared lengths (wrap/overrun beyond the mapped extent) | every `length`/`offset` use in `sdt.rs`, `madt.rs`, `mcfg.rs`, `fadt.rs`, `hpet.rs`, `dmar.rs`, `ivrs.rs`, `rsdp.rs` walked — `checked_add` on every nested-structure advance, `entry_len == 0` reject in MADT, `payload_len % entry_size == 0` in `enumerate_root`, `length < header_len` refuse in DMAR/IVRS, `declared == bytes.len()` exact-match in MADT/FADT/HPET | conformant — no declared-length overrun survives; `phys_slice` bounds every fetch to `direct_map_phys_extent()` (F-BOOT-1-11 fix verified in place at mod.rs:217-225) |
| Checksum/computed-length gates before trust | RSDP signature + v1 checksum + v2 declared-length re-slice + full checksum (`rsdp.rs:30-62`); SDT signature + length 36..=1MiB + checksum before descriptor (`sdt.rs:55-96`); FADT/HPET sig+declared+checksum+revision | conformant — no field is read before its envelope validates; RSDP v2 `length` is re-checked against the slice before the second checksum |
| BAR sizing writes (0xFF.. arm → read → restore; does sizing leak to a device the claim doesn't own?) | `collect_endpoint_bar_probes` (main.rs:843-995): reads originals → masks COMMAND.MSE\|BME → arms BARs `0xFFFFFFFF` + ROM `0xFFFFFFFE` → reads masks → restores ROM→BARs→COMMAND unconditionally; restore ordering holds MSE masked until last; `enumerate` itself makes zero writes | restore-before-return discipline **present**; F-PCI-1-4 (partial-arm mask conflation — latent), A-PCI-1-2 (no vendor gate — verdict noise only), F-PCI-1-3 (wrong-window writes under MCFG overlap — the "leak to a device the claim doesn't own" reach lives there, not in the probe itself) |
| MSI capability-list walks (chain loops, off-list jumps, count bounds) | `walk_standard_caps` (capchain.rs:195-216): CapList-status gate + `0x40..=0xFC` aligned bound + 48 hops; `door_msix_cap_offset` (ecam.rs:390-413): 32 hops + self-loop guard + `ptr+4 ≤ 0x1000`; `walk_extended_caps` (:265-325): range + align + 64 hops + visited set | two filed divergences — F-PCI-1-1 (**critical**: the ext walk's visited bitmap OOB-panics ≥ 0x400) and F-PCI-1-2 (the door walk drops the status gate AND the `≤0xFC` bound its sibling carries) |
| Enumeration→platform handoff (who calls `enumerate_pci_semantics`; why is production MSI-blind — is F-PLAT-1-2's premise deeper?) | `grep` census at 9b211cd9: `enumerate_pci_semantics` has zero `kernel/src` call sites (definition + re-export only); production uses `pci::probe`/`probe_into` → `ecam::enumerate_into` (main.rs:180/196/211) → `PciDevice` with no capability fields | A-PCI-1-1 — deeper than plat scoped: the *record type* has no slot for MSI evidence, so `declares_msi` can't be honest regardless of call sites |
| Cfg-space address arithmetic (ECAM window bounds, segment wrap) | `config_phys` (ecam.rs:229-241) offset ≤0x0FFC+aligned, all adds `checked_add`; `enumerate_segment` `end_bus` break before `wrapping_add`; `mcfg::config_base_for_bus`/`ecam_size` `checked_add`/`checked_mul`; BDF domain enforced by `PciBdf::new` at all three collectors (main.rs:782/868/1046) | conformant — device/function out-of-range aliasing is unreachable upstream; segment values never enter arithmetic (`(segment<<8)\|index` and `(segment<<16)\|bus<<8\|device` keys can't wrap — u16/u8 fields into u64) |
| Nested-table field reads (IORT/DMAR-adjacent device scopes, paths, RMRRs) | DMAR scope walk `checked_add`-bounded, `length ≥ 8`, `path_truncated` propagated + honored by intel_vtd.rs:339; RMRR `reserved==0`+`base≤limit`; IVRS IVHD variable-stride entries bounded, IVMD log-only | conformant except F-PCI-1-5 strictness nits (scope reserved bytes, odd-length truncation, abort-vs-skip asymmetry) |
| Recount + doc truth | mechanical recount over `kernel/src` | **246 files / 146,500 LoC / 570 unsafe-keyword lines / 135 `asm!` lines** — matches the r_urt_rev1/r_urt_r1_corr merged cell exactly |

## E. Findings summary

| id | severity | one-line |
|---|---|---|
| F-PCI-1-1 | C | `walk_extended_caps` `visited = [false; 256]` indexed `pointer/4 ∈ 64..=1023` — any ext cap ≥ 0x400 is an unconditional index-OOB kernel panic on the boot-time DMAR-scope §6.5 probe path |
| F-PCI-1-2 | m | `door_msix_cap_offset` drops the Status.CapList gate and the `≤0xFC` pointer bound — a fabricated `0x11` dword steers the MSI-X masked RMW to a config offset the function never declared |
| F-PCI-1-3 | m | `mcfg::parse` never checks cross-entry (segment, bus) overlap — first-match resolution steers the door's RMW to the wrong ECAM window on malformed MCFG |
| F-PCI-1-4 | n | `armed` OR-accumulation breaks the documented `masks[i] = 0 → BarUnsized` contract — a partial arm leaves an un-armed BAR's base dword decoded as a fabricated extent (latent: `write_config_u32` can't practically fail) |
| F-PCI-1-5 | n | scope-pipeline strictness asymmetries — device-scope reserved bytes unchecked, odd `length` truncates a dangling byte, `join_iommu_inventory` aborts the whole install on one bad scope BDF while collectors skip it |
| A-PCI-1-1 | n | `enumerate_pci_semantics` still zero-caller in kernel/src AND `PciDevice` carries no capability fields — `declares_msi` has no evidence source anywhere; F-PLAT-1-2's premise is record-layer, not call-site-layer |
| A-PCI-1-2 | n | `collect_endpoint_bar_probes` lacks `probe_endpoint`'s 0xFFFF vendor gate — absent functions push all-ones probes; every consumer arm fails closed (verdict noise only) |
| A-PCI-1-3 | n | `acpi/mod.rs` `read_u16/u32/u64` use `offset + N` non-checked where madt/fadt/hpet twins `checked_add` — unreachable today, idiom asymmetry |
| A-PCI-1-4 | n | `read_config_dump` skips failed dwords → partial zeros; `map_ecam_page` `.expect` on PT OOM (panic posture); `truncated_devices` write-only observable |
| A-PCI-1-5 | n | contradictory-table tolerances — `PM_TMR_LEN==0` honored with nonzero `PM_TMR_BLK`; IVMD base+len stored never consumed; DRHD width/flags raw (consumer-validated) |

## F. Context register

- Prior fixes verified in place, not re-reported: **F-BOOT-1-11** —
  `acpi::phys_slice` (mod.rs:217-225) bounds `phys+len` to
  `direct_map_phys_extent()` via `checked_add`; **F-IOMMU-1-12/-14** —
  `ivhd_entry_len` unknown-type refuse + RMRR reserved-byte refuse are
  both present; **a-iommu-corr** enforcement (`covering_unit_index`,
  `attach_verdict`, `GateIrteLease`, `SMOKE_MANAGER` order) consistent
  with the model claims this surface feeds.
- The `PciBdf::new` gate (platform/interrupt.rs:23 —
  `device > 31 || function > 7` refuse) sits upstream of every ECAM
  consumer in `main.rs` (:782, :868, :1046) — `config_phys`'s
  device>31 aliasing is structurally unreachable from production,
  `as_pci_bdf`'s `.expect` (capchain.rs:167-170) is infallible because
  enumeration only produces in-range values.
- `walk_standard_caps` is invoked **only** with `CAP_ID_PCI_EXPRESS`
  (0x10) in production — `door_msix_cap_offset` (0x11) is the write-leg
  twin and the only production MSI/MSI-X chain walk; the standard
  walk's gates are the reference discipline the door's walk lacks
  (F-PCI-1-2).
- Boundary note: TCG-only evidence; every finding names its reach.
  Malformed-firmware-class findings assume the commissioned premise
  that table inputs are attacker-adjacent.

## G. Gaps

- **No deep-ext-cap harness exists** — F-PCI-1-1's trigger (a cap at
  ≥ 0x400 in a scoped function's chain) is source-verified; a host pin
  can only assert the buggy shape, not boot the panic. A r01a-host
  test driving `walk_extended_caps`-equivalent reads over a synthetic
  config shadow at a ≥0x400 offset would pin the panic end-to-end
  (ECAM_TEST_SHADOW can already seed arbitrary phys→dword pairs).
- **The MSI-X door walk has no hostile-chain fixture** — F-PCI-1-2's
  two missing gates are pinned by shape comparison with
  `walk_standard_caps`; a host test presenting a garbage `0x34` chain
  to `door_msix_cap_offset` would pin the fabricated-offset arm.
- **MCFG overlap semantics are unspecified in-tree** — F-PCI-1-3 needs
  a crafted two-entry table; the parse is host-testable (it runs on
  `SdtDescriptor` + `table_bytes`), so an overlap fixture would pin
  which entry `door_entry_for_bdf` selects.
- **The absent-function probe path is verdict-level only** —
  A-PCI-1-2's all-ones probe is unreachable on QEMU only in that
  QEMU's DMAR coverage shapes rarely scope absent functions; the
  noise-vs-`Unprobed` divergence is pinned by code shape, not by a
  run.

## H. Recommendations

1. `pci/capchain.rs:272` — size the bitmap to the index domain:
   `let mut visited = [false; 1024];` keeping `pointer / 4`, or
   `[false; 961]` with `(pointer - EXT_CAP_BASE) / 4` (F-PCI-1-1).
2. `pci/ecam.rs:390` — gate the door walk on the Status CapList bit
   and bound `ptr` to `0x40..=0xFC`, matching `walk_standard_caps`
   verbatim (F-PCI-1-2).
3. `acpi/mcfg.rs` — reject (or refuse) entries whose (segment, bus)
   coverage overlaps an existing entry's — first-match resolution is
   only sound when coverage is disjoint (F-PCI-1-3).
4. `main.rs:918-939` — track `armed` per-slot so a refused arm leaves
   `masks[i] = 0` as the doc already promises (F-PCI-1-4).
5. `acpi/dmar.rs` + `platform/` — align the scope pipeline's
   strictness: check device-scope reserved bytes and even `length`
   the way `parse_rmrr` checks its reserved field, and pick
   skip-vs-abort consistently between `join_iommu_inventory` and the
   collectors (F-PCI-1-5).

## I. Verdict command summary

    cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib
    tools/check-abi-freeze.sh
    cargo check -p veridian-kernel

`enumerate_pci_semantics` caller census (the F-PLAT-1-2 premise, re-derived):

    grep -rn "enumerate_pci_semantics" kernel/src | grep -v "adapters/pci_enumeration.rs\|adapters/mod.rs"
    # → empty: zero kernel/src call sites at 9b211cd9

Capability-field census on the production record (A-PCI-1-1):

    grep -n "msi\|msix\|capab" kernel/src/pci/device.rs
    # → empty: PciDevice carries no capability state at all

`as`-cast census command:

    grep -rnE "as (u8|u16|u32|i32|usize)\b" kernel/src/acpi/ kernel/src/pci/ | grep -v "test\|/// \|// "

ECAM write-door census (who can write config space):

    grep -rn "write_config_u32\|door_cfg_write\|write_dword_phys" kernel/src | grep -v "pci/ecam.rs\|test"

Recount:

    find kernel/src -name '*.rs' | wc -l            # 246
    find kernel/src -name '*.rs' -exec cat {} + | wc -l   # 146500
    grep -rn "unsafe fn\|unsafe {\|unsafe impl" kernel/src | wc -l   # 570
    grep -rn "asm!" kernel/src | wc -l              # 135

Surface recount:

    wc -l kernel/src/acpi/*.rs                      # 9 files, 2920 LoC
    wc -l kernel/src/pci/*.rs                       # 5 files, 1124 LoC

Results recorded verbatim in `kernel/logs/solo-integration/audit-pci-1.cmd.txt`.
TCG-only evidence; never claim hardware.
