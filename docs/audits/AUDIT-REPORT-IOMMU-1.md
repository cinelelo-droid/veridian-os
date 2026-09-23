# AUDIT-REPORT-IOMMU-1 — the twenty-first external adversarial audit cycle

**Lane:** `audit/iommu-1` (audit-iommu-1). Audited tree `bb834424` on
`hoplite/parion-f1e092d0`. Read-only on `kernel/src`, `user/`, `init/`,
`bootloader/`, `shared/` — this lane adds this report, the host pins
`kernel/tests/r01a-host/src/r_iommu_audit1.rs`, the README tally row,
the `| audit-iommu-1 |` U-ledger row, and the lane sidecar. Conventions
replicated verbatim from the 39.2/ASSIST/INIT/SHELL/VFS/D3/CAP/LLM/
SCHED/MEM/VIRT/ARCH/BOOT/ULIB/COMP/SYSCALL/TCB/CNODE cycles.

**Verdict:** `findings-filed` — **0c/1M/7m/8n** — F-IOMMU-1-1..16 plus
notes A-IOMMU-1-1..9. Host suite gate
`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml`;
`tools/check-abi-freeze.sh`. TCG-only evidence, never hardware.

## A. Surfaces table

| surface | files | verdict |
|---|---|---|
| DMAR/IVRS parse — untrusted firmware input: structure walk, DRHD/RMRR/IVHD/IVMD records, device-scope path resolution, bounds on every length field | `kernel/src/acpi/dmar.rs` (whole, 326), `kernel/src/acpi/ivrs.rs` (whole, 251), `kernel/src/iommu/scope.rs` (whole, 187) | `findings-filed` — F-IOMMU-1-12 (IVHD device-entry walk assumes a fixed 4-byte stride — 8-byte alias/special entries desync the claim stream), F-IOMMU-1-14 (reserved-field asymmetry: DRHD refuses `flags & 0xFE` but RMRR never reads its flags byte; DRHD `register_base` unchecked against the memory map); length-bounded walk, `checked_add` offsets, truncation→under-claim, scope rank lattice all verified conformant |
| SLPT walks — second-level table build/map/unmap: index arithmetic, page-size discipline, aliasing | `kernel/src/iommu/intel_vtd.rs` (`:682-813` walk+map+unmap+read), `kernel/src/iommu/amd_vi.rs` (`:241-345` twins), `kernel/src/iommu/intel_encoding.rs` (`:685+` `slpt_index`), `kernel/src/iommu/bounds.rs` (whole) | `findings-filed` — F-IOMMU-1-1 (mid-range `?` leaves installed-but-unrecorded live leaves — the `!recorded` unwind in `map_iova` covers only the record-push arm), F-IOMMU-1-4 (no same-IOVA dedup — unconditional leaf overwrite + duplicate records + first-match unmap), F-IOMMU-1-7 (unmap reuses the *allocating* leaf walk — empty-range unmap burns the table-page budget); bounds.rs checked-arith helpers + `slpt_iova_limit` bound verified |
| Domain/device attach+detach lifecycle — BDF→domain assignment, scope enforcement, generation discipline, detach ordering | `kernel/src/iommu/mod.rs` (`:330-374` `attach_device`, `:1025-1078` `assign_device`, `:1134-1431` release/drain, `:1199-1236` detach tail, `:1964-2089` attach+gate+lease), `kernel/src/iommu/tables.rs` (whole) | `findings-filed` — F-IOMMU-1-8 (`attach_and_program_device` programs the IRTE before `attach_device` with a caller-must-unwind contract the boot-selftest caller does not carry), F-IOMMU-1-13 (`unmap_iova`'s authority gate wedges a hypothetical capless-but-mapped domain's drain); repoint lattice (F-18 carry), DID never recycled, hardware-before-bookkeeping detach, `did_supported`-before-CE-write verified conformant |
| Invalidation/IOTLB — flush coverage on every map/unmap/attach/detach, queued-invalidation completion | `kernel/src/iommu/intel_vtd.rs` (`:554-681` plans, `:1084-1294` QI submit+IEC, `:1458-1523` flush_domain/flush_global), `kernel/src/iommu/intel_invscope.rs` (whole), `kernel/src/iommu/amd_vi.rs` (`:356-428`), `kernel/src/iommu/amd_encoding.rs` (`:186+`) | `findings-filed` — F-IOMMU-1-2 (`amd_vi::flush_domain` hardcodes `encode_invalidate_iommu_pages(0)` — domain-0 scoped regardless of caller's did), F-IOMMU-1-11 (`qi_submit_sync`'s descriptor bound is `debug_assert!`-only + the stateless-IQH assumption); Intel domain-scoped flush on every map/unmap, QI-routed descriptors when armed (26.10a), bounded polls verified conformant |
| DMA authority + door family — cap rights on every mutation path, cross-domain injection, grant narrowing | `kernel/src/cap/space.rs` (`:3911-4190` domain create/map/unmap arms, `:4967-5389` attach door, `dma_detach_repoint_proven`, teardown `:10280-10339`), `kernel/src/platform/broker/authority.rs` (`:480-584`), `kernel/src/iommu/domain.rs` (whole), `kernel/src/syscall/mod.rs` (`:5796-5920` hardware-ledger arms, `:6404-6463` cap arms) | `findings-filed` — F-IOMMU-1-3 (`SYS_DMA_MAP`/`SYS_DMA_UNMAP` are bookkeeping-only arms — success never installs a translation; the two ledgers diverge by construction); the hardware-ledger path (`SYS_VIRTIO_DMA_*` → `dma_map_and_record` → `map_iova`) checks state+authority+range+perms before any MMIO write, `authorize` enforces containment+perm-subset, `add_range` refuses overlap — verified conformant |
| Fault drain / containment — FRCD walk, requester-scoped verdicts, quarantine ordering | `kernel/src/iommu/fault.rs` (whole, 250), `kernel/src/iommu/intel_vtd.rs` (`:1434-1456` `read_fault_regs`, `:1698-1843` `drain_unit_faults`, `:1644` `quarantine_device_context`), `kernel/src/iommu/intel_caps.rs` (whole), `kernel/src/iommu/intel_encoding.rs` (`cap_nfr` `:214`) | `findings-filed` — F-IOMMU-1-6 (`cap_nfr` u8 wrap: `NFR=0xFF` → `fault_regs=0` → the FRCD window is never mapped and the drain reads nothing — containment dead on 256-register hardware); `drain_order` FRI-anchored ≤8, `fsts_ack_mask` PPF-only-when-drained, requester-scoped probe (m-35-1), quarantine→invalidate→record→ack ordering verified conformant |
| Table allocation + record ownership — PMM table pages, per-kind census, capacity discipline | `kernel/src/iommu/mod.rs` (`:730-774` `push_unit`/`allocate_table_block`, `:993-1023` `ensure_domain_root`), `kernel/src/iommu/tables.rs`, `kernel/src/platform/device_tree.rs` (`:780-959` `IommuIrState`) | `findings-filed` — F-IOMMU-1-5 (`allocate_table_block` pushes records per page *inside* the loop — a mid-loop `CapacityFull` abandons the buddy block's unrecorded tail, irrecoverable), F-IOMMU-1-10 (`hardware_programmed` is write-false-only, never read — dead field); `MAX_TABLE_PAGES=32`/`MAX_IOMMU_UNITS=8`/`MAX_DEVICE_ASSIGNMENTS=64` bounds verified |
| unsafe census + lock/hold discipline — every unsafe justified; CAP_SPACE→VIRTIO_DEVICES→SMOKE_MANAGER ordering | `kernel/src/iommu/` all 14 files (41 strict unsafe sites: intel_vtd 22, amd_vi 17, mod 2), `kernel/src/virtio/handoff.rs` (`:328-509` index/armed/disarm/record), `kernel/src/iommu/mod.rs` (`:2147` `quiesce_msi_route`, `:2242` `held_binding_queue_armed`) | `findings-filed` — F-IOMMU-1-9 (`held_binding_queue_armed` reads index→entry across two lock holds — the drain arm's `armed_notify_for_bdf` single-hold shape is not used here), F-IOMMU-1-16 (`quiesce_msi_route` volatile-writes `slots.add(irte_index*2)` with no bound vs `table.entries()`); single `SMOKE_MANAGER` guard on all SLPT/assignment mutation, documented acquisition order at every nested site, fence-before-flush on both map and unmap — verified conformant |

## B. Surface dispositions

### DMAR/IVRS parse — findings-filed

The walk is honest where it counts: `parse` refuses `structure_length < 4`,
`checked_add`s every cursor advance, and truncations under-claim (the loop
stops rather than inventing a tail). `parse_drhd` refuses reserved flag bits
(`flags & 0xFE`), `parse_rmrr` refuses `base > limit`, and
`parse_device_scopes` refuses `length < 8` with a bounded path walk whose
dev/fn bytes are *never* trusted — a dev>31/fn>7 path is masked at
`vtd_source_id`/`context_entry_offset` (intel_encoding.rs:476-495) into a
sibling claim, which is under-claim-adjacent but fail-closed (the aliased sid
is still validated as a real probed BDF downstream). `parse_ivhd` decodes the
0x40 extended header before entries and bounds the aux word.

Two asymmetries file. `parse_ivhd_device_entries` advances a fixed
`offset += 4` (ivrs.rs:223-249) — the IVHD device table is defined with 4-byte
entries only for type 0x00-0x3F; the 8-byte alias-range (0x42), extended
(0x46), and special (0xF0+) records exist, and reading them as two 4-byte
entries desyncs the remainder of the stream into garbage `device_id`/`data`
pairs — every subsequent claim in that IVHD is malformed-input corruption of
the scope set (F-IOMMU-1-12). And `parse_rmrr` never touches its `flags` byte
while `parse_drhd` refuses the same reserved field — the reserved-field
discipline is asymmetric (F-IOMMU-1-14), which also covers the DRHD
`register_base` being accepted with no overlap/consistency check against the
memory map before `VtdRegs::map` turns it into `map_page_no_flush` writes
(intel_vtd.rs:1534-1568 — the only checks are 4 KiB alignment, F-17's fix).

### SLPT walks — findings-filed

The walk shape itself is sound on both backends: `slpt_leaf`
(intel_vtd.rs:682-715) bounds the IOVA against `slpt_iova_limit(aw)` before the
first index, allocates intermediate levels through `allocate_table_page`
(zero-fill + `table_pages` record), and `bounds.rs` is checked_arith
throughout — no `as`-casts or shifts feed a table index unchecked.

The map loop is where the defect lives: `map_domain_range`
(intel_vtd.rs:742-763; the AMD twin amd_vi.rs:289-308 is byte-for-byte the
same shape) iterates `map_domain_page(...)?` per page — a mid-range `Err`
propagates with the installed prefix live and *unrecorded* (no record is
pushed until after the whole range completes, mod.rs:442-453). `map_iova`'s
`!recorded` unwind (mod.rs:454-469) is real but covers only the record-push
failure — the `?` at :427/:434 bypasses it entirely — and even where the
unwind does run it is `let _ =`-best-effort (the F-VMM-1-3 shape). The tree's
own comment claims the opposite: "a live leaf is never left without its
record (F-3)" (mod.rs:440-441). F-IOMMU-1-1.

`unmap_domain_range` (intel_vtd.rs:767-784, amd_vi.rs:312-324) runs the
*allocating* leaf walk — unmapping an empty region allocates and records
table pages that a reader would later attribute to mapped coverage
(F-IOMMU-1-7), while the leaf writes themselves are unconditional overwrites
with no present-check (F-IOMMU-1-4).

### Domain/device attach+detach — findings-filed

The lifecycle lattice is dense and mostly carried: `assign_device`
(mod.rs:1025-1078) refuses a live attached→attached re-point between distinct
domains (F-18 — only same-domain refresh, unpark, and park are legal);
`detach_and_deprogram` (mod.rs:1199-1221) resolves the covering unit, demands
the assignment name exactly `domain`, runs `unprogram_device_context` *before*
re-pointing into the blocked domain, and journals the mid-sequence refusal
distinctly (mod.rs:1151-1157); `release_held_binding`'s conjuncts are verbatim
the drain's gate prefix (:1134-1149 vs :1276-1298); `drain_held_binding`
orders disarm→revoke→fault-probe→detach with the detach tail running even on
probe failure (:1397-1419 — denied-but-intact is the safe direction);
`unprogram_device_context` (intel_vtd.rs:1390+) quarantines the CE, drops the
IRTE lo-then-hi, and invalidates the correct `did`; DIDs are index-assigned
from `domains.len()` and never recycled, so generation discipline collapses
into "a stale DID can never name a different domain" — the reclaim arm
(create_authorized_domain, mod.rs:581-598) only revives an orphan under the
*same* broker domain token (m-34-2).

The two findings in this surface: `attach_and_program_device`
(mod.rs:1964-1991) programs the device's IRTE *before* `attach_device` —
necessarily, since the §5.1 gate reads the sid record — but carries no
internal unwind, and `attach_device`'s `?` at :1982 leaves a programmed IRTE
and a noted sid when it fails. The door path unwinds through the
`GateIrteLease` pair (mod.rs:2004-2089, `:2099+`), but the *other* caller,
`virtio/boot_selftest.rs:247`, invokes the sequence bare and fails soft via
`release_provisioned` — a mid-attach failure there strands the programmed
IRTE, the sid record, and (on a `program_device_context` failure) a recorded
assignment to a domain whose context was never written — the repoint lattice
then refuses every later claim attach: the device is permanently
unclaimable-wedged (F-IOMMU-1-8). And `unmap_iova`'s authority gate
(mod.rs:493-495) refuses when `authority.is_none()` — every stampable domain
today binds an authority, but a capless-but-mapped domain would make
`revoke_domain_mappings`' drain unreachable (F-IOMMU-1-13, latent).

### Invalidation/IOTLB — findings-filed

Intel's invalidation discipline is complete and correct: every map/unmap is
followed by a `flush_domain` naming the domain's DID and, where CAP.PSI
covers, the mapped range (mod.rs:428-436, :503-509); `run_invalidate_plan`
(intel_vtd.rs:554-568) routes through the QI descriptor ring whenever the
unit is QI-armed (26.10a — QEMU ignores the register interface once GSTS.QIES
latches); CCMD-before-IOTLB ordering, IVA-before-IOTLB-write, and the bounded
poll on every completion bit are all in place; `iec_invalidate_irte`
(:1158+) runs index-selective IEC on both IRTE program and unprogram (M-2);
`enable_unit_ir` performs the §5.4 machine (iec_invalidate_global before
mark_enabled, band above `max_sid`). The AMD command-buffer flush uses a
ring tail + completion-store handshake correctly per `cmd_tail` semantics.

The defects: `amd_vi::flush_domain` (amd_vi.rs:366-428) takes no domain
argument and submits `encode_invalidate_iommu_pages(0)` — a domain-scoped
invalidation hardcoded to domain-id 0 — so every AMD flush invalidates the
blocked domain's (always-empty) address space and nothing else
(F-IOMMU-1-2); and `qi_submit_sync`'s queue-capacity bound is a
`debug_assert!` (intel_vtd.rs:1094) — in a release build a >256-descriptor
submission would wrap silently, compounded by the stateless-IQH contract
that stops being true after any timed-out submission (F-IOMMU-1-11).

### DMA authority + door family — findings-filed

The door census resolves the commissioned "find the actual door family":
there is no `SYS_IOMMU_*` — the DMA surface is `SYS_DMA_DOMAIN_CREATE` (60),
`SYS_DMA_DOMAIN_QUIESCE` (61), `SYS_DMA_MAP`/`SYS_DMA_UNMAP` (62/63),
`SYS_DMA_ATTACH_DEVICE`/`SYS_DMA_DETACH_DEVICE` (64/65),
`SYS_DMA_DOMAIN_GETFAULT` (66), `SYS_DMA_RESERVED_67-69` (refused),
the hardware-ledger pair `SYS_VIRTIO_DMA_MAP`/`SYS_VIRTIO_DMA_UNMAP`
(45/46), and `SYS_INTERRUPT_MSI_BIND` (77)
(syscall/mod.rs + abi.rs vs `shared/src/syscall_abi.rs` twin tables). Cap gates are uniform:
domain WRITE rights, frame-cap provenance through `frame_id_covering_phys`,
`broker.may_be_assigned` + CDT/owner checks on attach
(cap/space.rs:4967-5389 — full unwind chain: gate → issue → did resolve →
drain → attach → bookkeeping).

The authority kernel itself is conformant: `add_range` refuses empty,
PROHIBITED, overflowing, overlapping, or full-table grants
(broker/authority.rs:480-584); `authorize` demands containment *and* a
permission subset; `map_iova` runs state→authority→capacity before any
backend write (mod.rs:383-416). Cross-domain injection has no hole: the IOVA
is bound-authority-contained, the HPA is transitively owned through the
caller vspace's translation plus the live Frame object, and
`dma_retain_phys_range` pins retention before install.

The finding is at the door-contract level: `SYS_DMA_MAP`'s arm
(cap/space.rs:4026+) is a ledger write and only a ledger write — it checks
overlap against `DmaDomainObject.mappings`, counts `dma_ref_count`, and
returns success without ever consulting `IommuManager`. The hardware
translation is installed only by `SYS_VIRTIO_DMA_MAP` →
`dma_map_and_record` → `map_domain_iova` → `map_iova` (a different ledger,
`DmaDomain.mappings`, hpa-keyed). A domain can therefore hold a ledger that
claims a mapping the hardware never saw — and the two ledgers can diverge
on the same IOVA (F-IOMMU-1-3). The contract is defensible (the map arm is
a claim on the domain's authority, not a translation request) but the verb
name and the silent no-hardware-success are the silent-success class the
completeness axis names.

### Fault drain / containment — findings-filed

The drain sequence is disciplined: `drain_unit_faults`
(intel_vtd.rs:1698-1843) reads FSTS, walks `fault::drain_order`
(FRI-anchored oldest-first, capped at `FAULT_DRAIN_PASS_BUDGET=8`,
fault.rs:119+), per record quarantines the requester's CE, runs
`fault_scoped_invalidate`, feeds `process_fault` through CAP_SPACE, releases
FRCD.F per record, and acknowledges PPF via `fsts_ack_mask` only when
`pending_remain` is false (fault.rs:145+) — a record surviving the pass keeps
the fault pinned. `read_fault_regs` (:1434+) consults `covers()` before every
MMIO touch, and `nonzero_fault_snapshot` (mod.rs:1616-1639) filters the poll
to this requester's sid (m-35-1).

`cap_nfr` (intel_encoding.rs:214-216) computes `(((cap >> 40) & 0xff) + 1)
as u8` — NFR field value 0xFF means 256 FRCD registers, but the `as u8` wrap
yields 0 — `fault_regs=0` → `register_block_len` undercounts the window →
`extend_window` never maps the FRCD page → `drain_unit_faults` reads no
records → the fault-probe that `drain_held_binding`'s release proof stands
on returns nothing → the whole cooperative-quiesce containment path is dead
on such a unit — typed refusal is the honest outcome, but the drain's
*silent* zero-record verdict is also what a hardware-fault-free unit reports,
so the defective and healthy cases are indistinguishable (F-IOMMU-1-6).

### Table allocation + record ownership — findings-filed

`allocate_table_block` (mod.rs:745-774) allocates a buddy block, zeroes it,
then pushes one `PreparedTablePage` record per page *inside* the loop — a
`map_err(|_| CapacityFull)?` mid-loop propagates with the PMM block's
unrecorded tail abandoned (no free path exists; the pushed prefix is
recorded correctly but the block's remaining pages are unreachable forever
— F-IOMMU-1-5). The `MAX_TABLE_PAGES=32` budget is shared across root,
context-per-bus, IR, inv-queue, and SLPT roots, so on a multi-bus fabric the
cap is a live edge, not a distant one. `hardware_programmed`
(mod.rs:210, 1058, 1068) is written `false` at both sites and never set or
read — dead field carrying a name that promises a recorded invariant
(F-IOMMU-1-10).

### unsafe census + lock/hold discipline — findings-filed

Strict census (`unsafe {`/`unsafe fn`/`unsafe impl`): 41 sites in scope —
intel_vtd.rs 22, amd_vi.rs 17, mod.rs 2, every other file 0. Every site is a
volatile MMIO read/write, a direct-map pointer arithmetic, or a page zero —
each sits under the `SMOKE_MANAGER` hold or is a `#[cfg(target_os)]`-gated
MMIO body (`quiesce_msi_route` is the one doorless unsafe:
mod.rs:2147-2155 — volatile-write to `slots.add(irte_index * 2)` with the
index un-re-validated against `table.entries()`, F-IOMMU-1-16).

Lock ordering is uniform and documented: `SMOKE_MANAGER` is the single guard
for all SLPT/assignment/table mutation; every nested acquisition names
`CAP_SPACE → SMOKE_MANAGER` (`drain_faults`, `revoke_domain_mappings`,
`drain_held_binding`, `quiesce_domain_devices`) or
`CAP_SPACE → VIRTIO_DEVICES → SMOKE_MANAGER` (`dma_map_and_record`/
the SYS_VIRTIO_DMA_UNMAP arm); `drain_held_binding` carries the caller's CAP_SPACE
hold into `drain_faults` explicitly to preserve that order (mod.rs:1265-1268).
The one asymmetry: `held_binding_queue_armed` (mod.rs:2242-2253) splits
`entry_index_for_bdf` and `with_entry` across two separate `VIRTIO_DEVICES`
holds — the index↔entry binding can tear between them — while the drain arm
uses `armed_notify_for_bdf`'s single-hold read; the same-information reader
disagrees on atomicity (F-IOMMU-1-9).

## Findings

#### F-IOMMU-1-1 (major) — `map_domain_range` propagates mid-range errors with no unwind: the installed prefix stays live and unrecorded, and the caller's frame retention is released over it

**surface:** SLPT map walk — `kernel/src/iommu/intel_vtd.rs:742-763`
(`map_domain_range`), `kernel/src/iommu/amd_vi.rs:289-308` (twin),
call site `kernel/src/iommu/mod.rs:424-437`, the asymmetric unwind at
`mod.rs:454-469`

**stream:** `SYS_VIRTIO_DMA_MAP` → `dma_map_and_record` → `map_domain_iova`
→ `map_iova` → `map_domain_range`

**reach:** any domain holding a virtio handoff with an authorized DMA
window, on an `iommu-program` build — plus the boot selftest arm. The
trigger needs a mid-range `Err` from `map_domain_page`/`slpt_leaf`:
(a) an IOVA range straddling `slpt_iova_limit(aw)` — `select_aw` picks
the narrowest advertised (intel_caps.rs), so aw=1 bounds the domain at
512 GiB while the door accepts any authorized window — the G3 window
sits at 256 GiB, in range, but a claim granting an authorized range
across the bound makes the straddle deterministic; or (b)
`allocate_table_page` returning `CapacityFull` mid-range — the
`table_pages` Vec caps at `MAX_TABLE_PAGES=32` shared across every
root/context/IR/invq/SLPT page the manager ever allocated — a busy
multi-bus fabric or a long-lived manager makes mid-map exhaustion
routine, not pathological; or (c) PMM `OutOfMemory` mid-range.

**bound analysis:** the record is pushed only *after* the whole range
succeeds (mod.rs:442-453). On a mid-range `?` at :427/:434:

- pages `0..k` have live leaf PTEs installed (map_domain_page wrote
  them unconditionally, intel_vtd.rs:726);
- `domain.mappings` has no record for any of them — the record push
  never ran;
- `dma_map_and_record`'s error arm runs `dma_release_phys_range` for
  the WHOLE requested range — the caller's retention on the hpa frames
  is gone while the installed prefix still translates them;
- every consult is record-driven: `unmap_iova` removes records
  (mod.rs:516-520), `revoke_domain_mappings` walks records
  (:1505-1558), `verify_domain_translation` walks records (:2259+) —
  the phantom leaves are invisible to all of them. The leaves die only
  with the domain's root table itself;
- the unrecorded leaves still translate: an attached device's DMA to
  those IOVAs lands in frames whose retention was released — freed or
  re-issued frames the device can still reach. This is the
  stale-translation-into-freed-frames class the commissioned surface
  names.

The unwind that *does* exist — `if !recorded { unmap_domain_range …
let _ = }` (mod.rs:454-469) — is doubly narrow: it covers only the
record-push failure, not the mid-range error, and its own unmap is
`let _ =`-best-effort (the F-VMM-1-3 swallow shape), so even where it
runs a failing unmap strand stays silent. The comment the tree carries
claims the invariant this breaks: "a live leaf is never left without
its record (F-3)" (mod.rs:440-441) — true only for the push-failure
arm, false on the mid-range arm that same comment block precedes.

**severity + trigger sketch:** **major.** Domain with an authorized
window spanning e.g. a `table_pages` budget that drains mid-range
(attaches consume per-bus context tables — on a multi-unit/multi-bus
topology the 32-entry cap is the live edge): `SYS_VIRTIO_DMA_MAP` of
the range → `map_domain_page` programs pages 0..k → page k fails
CapacityFull → `?` propagates → `dma_release_phys_range` frees the
retention on all N frames → the kernel returns Err while leaves 0..k
still translate live. A subsequent device DMA write into those IOVAs
lands in frames the PMM may have re-issued — DMA into freed kernel or
foreign-domain memory. Every recover consult is record-driven, so
nothing cleans the stale leaves up until domain teardown.

**owner suggestion:** unwind inside `map_domain_range` itself (track
the installed prefix and unmap it before propagating, or compute the
table-page demand up front against `table_pages` capacity so the only
survivable failure is before the first leaf write); alternatively
record per-page as leaves install so the record layer sees the partial
range — but the load-bearing invariant ("live leaf ⇒ record") must hold
on every `Err` edge, and the `!recorded` unwind's `let _ =` should
surface the stranded span like F-VMM-1-3's disposition. Audit lane does
not fix.

#### F-IOMMU-1-2 (minor) — `amd_vi::flush_domain` submits `encode_invalidate_iommu_pages(0)` — the invalidation is hardcoded to domain-id 0 regardless of which domain the caller meant

**surface:** invalidation — `kernel/src/iommu/amd_vi.rs:366-428`
(`flush_domain`), `kernel/src/iommu/amd_encoding.rs:186`
(`encode_invalidate_iommu_pages(domain_id)` — the param the caller
cannot supply), callers `mod.rs:435`, `:508`, `:550`, `:561`

**stream:** every map/unmap/flush path on an AMD-covering domain

**reach:** dormant today — no AMD translating-DTE arm exists
(`attach_and_program_device`'s AmdVi arm returns `Ok(())`,
mod.rs:1988-1990, the documented F-15-2 posture), so every AMD flush is
a hardware no-op either way. The defect fires the moment any AMD-Vi
map path installs a translation with `did != 0`.

**bound analysis:** `encode_invalidate_iommu_pages(domain_id)` encodes
opcode 0x03 with the domain id in w1[63:48] and S=1 (all pages for that
domain) — the AMD-Vi architecture's domain-scoped invalidate. The
caller's `flush_domain` signature takes only `&mut IommuManager` — the
did the map/unmap/flush was scoped to is dropped at the seam, and the
body submits `(0)` unconditionally (amd_vi.rs:395). Every caller —
`map_iova`'s AmdVi arm (:434-435), `unmap_iova`'s (:507-508),
`flush_iotlb` (:550), `flush_iotlb_domain` (:561) — names a domain the
function physically cannot honor. On a live AMD arm, a `did=5` map's
flush would invalidate did-0's IOTLB and leave did-5's stale entries
cached — the stale-translation class on a different letterhead.

**severity + trigger sketch:** **minor.** Latent — the AmdVi arm's
`Ok(())` means did≠0 translations never install today, so the
hardcoded scope is inert; but the function's name and every caller's
contract claim a domain flush it cannot perform, and the first AMD
context-programming landing turns every flush in the file silently
wrong. The function needs the did threaded through before the arm
wakes.

**owner suggestion:** `flush_domain(manager, domain: DmaDomainId)` —
take the did from the call site (as `intel_vtd::flush_domain` already
does) and encode it. Audit lane does not fix.

#### F-IOMMU-1-3 (minor) — `SYS_DMA_MAP`/`SYS_DMA_UNMAP` are bookkeeping-only arms: success never installs or removes a translation, and the two ledgers diverge by construction

**surface:** door contract — `kernel/src/cap/space.rs:4026-4190`
(`dma_domain_map`/`dma_domain_unmap`), door dispatch
`kernel/src/syscall/mod.rs:6404-6445`, the hardware ledger the same
domain name covers `mod.rs:375-472` + `dma_map_and_record` (cap/space
virtio arm)

**stream:** `SYS_DMA_MAP` (cap-space arm) vs `SYS_VIRTIO_DMA_MAP`
(handoff arm)

**reach:** any domain holding a `DmaDomain` cap with WRITE — the cap arm
is the general DMA-domain door; the hardware arm is the virtio-device
one.

**bound analysis:** `dma_domain_map` validates overlap against
`obj.mappings` (the cap-space ledger — `DmaMapping` records keyed on
frame-cap phys), checks the frame cap's rights against the requested
perms, bumps `dma_ref_count`, and returns `Ok` — `IommuManager` is
never touched, `map_iova` never runs, no leaf is programmed. The
*actual* translation installs through `SYS_VIRTIO_DMA_MAP` →
`dma_map_and_record` → `map_domain_iova` → `map_iova` →
`map_domain_range` — a second ledger (`DmaDomain.mappings`, keyed on
hpa) that the cap arm never consults. Consequences:

- `SYS_DMA_MAP` then `SYS_DMA_UNMAP` pair is self-consistent, but
  interleaved with the hardware arm the two ledgers claim the same IOVA
  with divergent hpas — `record_window` in handoff.rs even keeps the
  FIRST window on `get_or_insert` (`:352+`), a third ledger's worth of
  divergence;
- teardown drains both correctly (cap/space.rs:10280-10339 swaps out
  `obj.mappings` and drops frame refs; the revoke/drain side drains
  `domain.mappings`), so nothing leaks — the failure is semantic: a
  verb named "map" that succeeds without mapping, and two ledgers
  whose divergence is invisible to each other's authorizers;
- the cap arm's overlap check is therefore not a real conflict check
  for translations — a `SYS_DMA_MAP` record can name an IOVA the
  hardware ledger already claims under a different hpa, and the
  unmap doors remove each their own records while the live leaf
  (from the virtio arm) survives until the domain's own unmap runs.

**severity + trigger sketch:** **minor.** No memory-safety arm — the
hardware ledger is the only one the device sees, and it is gated
correctly — the finding is the silent-success contract: the door's
declared semantics ("map this frame into the domain's DMA space")
resolve to ledger-only success, and the split ledgers make a same-IOVA
double-claim legal across doors.

**owner suggestion:** either rename the contract (the cap arm is an
authority-claim arm — say so in the ABI doc) or route `SYS_DMA_MAP`
through the same `map_iova` funnel the virtio arm uses when the domain
is attached, and merge the ledgers or make the bookkeeping arm consult
the hardware one. Audit lane does not fix.

#### F-IOMMU-1-4 (minor) — no same-IOVA dedup: `map_domain_page` writes the leaf unconditionally, `map_iova` pushes a second record, and `unmap_iova` removes the first exact match — records and leaves diverge under a double-map

**surface:** SLPT walk + record layer — `kernel/src/iommu/intel_vtd.rs:716-735`
(`map_domain_page` writes `entry` unconditionally at :726),
`kernel/src/iommu/amd_vi.rs:272-283` (twin),
`kernel/src/iommu/mod.rs:414-453` (no pre-map leaf consult), `:516-520`
(first-match `position` remove)

**stream:** `SYS_VIRTIO_DMA_MAP` (the only leg that reaches the leaf)

**reach:** any mapped domain — `map_iova`'s authority check passes
identically on a re-map of the same IOVA (the authority range doesn't
care whether the leaf is already programmed).

**bound analysis:** a second `SYS_VIRTIO_DMA_MAP` on the same IOVA with
a different hpa: the leaf is overwritten in place (the write is
unconditional — `encode_slpt_leaf_entry` over whatever was there, no
`SLPT_PRESENT` check), a second `DmaMapping` record is pushed, and the
caller retains *both* frames (`dma_retain_phys_range` ran twice). Now
`unmap_iova(iova)` removes the FIRST exact-match record and clears the
leaf once — the second record stays, still claiming a mapping whose
leaf is dead, with its hpa retention still held until domain teardown.
Conversely `record_window`'s `get_or_insert` (handoff.rs:352+) keeps
the first window — `verify_iova_translation` then reads the stale
first-hpa record against a leaf now pointing at hpa2 and reports a
mismatch on a consistent system. And the `perms` re-write is silent:
a second map re-binds the leaf's r/w bits within the authority's
grants with no record the first mapping's perms were superseded.

**severity + trigger sketch:** **minor.** Two `SYS_VIRTIO_DMA_MAP`
calls on the same IOVA — records diverge from leaves (record 2 says
mapped, leaf cleared; or record count grows while the leaf count
stays flat), the retention on the superseded hpa is held to teardown,
and `MAX_DMA_MAPPINGS=4` is drained two slots per logical mapping —
the wedge is bounded and the direction is fail-closed (leaf cleared
means dead translation, not dangling), but the silent re-bind + ledger
divergence is the F-VMM-1-1-arm-3 class at iommu scale.

**owner suggestion:** refuse `map_iova` on a live leaf (`SLPT_PRESENT`
check before the write, or a record consult for the same `iova` —
`unmap_iova` first), or overwrite-remove the stale record on re-map so
records stay 1:1 with leaves. Audit lane does not fix.

#### F-IOMMU-1-5 (minor) — `allocate_table_block` pushes the per-page record *inside* the loop: a mid-loop `CapacityFull` abandons the buddy block's unrecorded tail — an irrecoverable PMM leak under table-budget pressure

**surface:** table allocation — `kernel/src/iommu/mod.rs:745-774`
(`allocate_table_block`), `MAX_TABLE_PAGES=32` (bounds.rs), record field
`table_pages: Vec<PreparedTablePage, MAX_TABLE_PAGES>`

**stream:** `ensure_context_table`, `allocate_table_page`, IR/invq/root
allocations — every table-allocating path

**reach:** any build exhausting `table_pages` mid-allocation — the
`MAX_IOMMU_UNIT_SCOPES=32` + per-bus context table + `order≤9` buddy
blocks mean a 2048-entry IR table alone is 8 pages; on a fabric with
several covered buses the cap is the live edge, not a bound that needs
pathological input.

**bound analysis:** the block is allocated as ONE buddy chunk of
`2^order` pages (mod.rs:753), zeroed wholesale (:759-762), then the
`for offset in 0..pages` loop pushes `PreparedTablePage` one at a time
(:763-771) — `push` on a full `table_pages` returns Err via
`map_err(|_| CapacityFull)?`. The `?` propagates; the PMM block has no
free path (no `PMM.free` call exists on the error arm, and the pushed
prefix is recorded so the block can't simply be freed whole). The
unrecorded `pages - offset` tail is gone permanently — PMM shows the
block allocated, no `table_pages` entry names it, nothing can ever
reclaim or reuse it. The caller sees `CapacityFull` (fail-closed, the
safe direction) but the leak is irreversible — unlike every other
capacity refusal in the file, this one also destroys resources.

**severity + trigger sketch:** **minor.** An IR-table allocation
(order-3, 8 pages) at `table_pages.len() == 28` records 4 pages then
fails — 4 tail pages of a buddy block orphaned forever; repeated
across boots/units the pool drains. The direction is safe (allocation
fails, nothing is programmed) but the leak's permanence is the defect.

**owner suggestion:** check `table_pages.remaining_capacity() >= pages`
before the PMM allocate (the pre-check shape `map_iova` uses for
`mappings`), or free the block / push all-or-nothing on the error arm.
Audit lane does not fix.

#### F-IOMMU-1-6 (minor) — `cap_nfr` wraps at `NFR=0xFF`: the `as u8` cast turns 256 fault registers into `fault_regs=0`, the FRCD window is never mapped, and the drain/containment path silently reads nothing

**surface:** fault drain / caps decode —
`kernel/src/iommu/intel_encoding.rs:214-216` (`cap_nfr`),
`kernel/src/iommu/intel_caps.rs` (`register_block_len` /
`frcd_offset` consumption), `kernel/src/iommu/intel_vtd.rs:1534-1568`
(`VtdRegs::map` window sizing), `:1698+` (`drain_unit_faults`)

**stream:** unit discovery → register window map → fault drain /
quiesce probe

**reach:** hardware reporting CAP.NFR = 0xFF (the field is a count-minus-one
encoding: 0xFF ⇒ 256 FRCD registers — a real top-end SKU property, not a
QEMU value; QEMU reports NFR=1).

**bound analysis:** `(((cap >> 40) & 0xff) + 1) as u8` — the `+1` on the
8-bit field overflows the `u8` result type at NFR=0xFF: `(255 + 1) as u8`
= `0`. Downstream `fault_regs = 0` → `register_block_len` computes the
window WITHOUT any FRCD pages → `extend_window` never maps them →
`drain_unit_faults`'s `covers()` check refuses every FRCD read → the unit
reports zero records forever. The failure is silent: a unit with a dead
drain and a unit with no pending faults both return "no records" — the
cooperative-quiesce fault probe (`drain_held_binding`'s
`nonzero_fault_snapshot` poll) waits on a window that is not mapped, and
its `observed` flag can never set. `fsts_ack_mask`/`drain_order` are
correct *given* a correct register count; the count is the wrap.

**severity + trigger sketch:** **minor.** No bypass — the probe's
failure direction is `UnsafeToEnable` (typed refusal of the release,
deny-intact) — but the same encoding class as the F-SYS-1-3 narrowing
family, and it silently dead-ends the only hardware-side quiesce
evidence the claim-authorized drain collects. `cap_nd`'s sibling field
isn't even read; `cap_mgaw`/`sagaw`/`cm`/`pslhc`/`frcd_offset` decode
their widths cleanly — `cap_nfr` is the lone unchecked `as`-narrow.

**owner suggestion:** `min(NFR_field + 1, 256)` as `u16` (or refuse
discovery when the count exceeds the mapped window budget) — and assert
the window actually covers `frcd_offset + nfr*16` at `map` time. Audit
lane does not fix.

#### F-IOMMU-1-7 (minor) — `unmap_domain_range` reuses the *allocating* leaf walk: unmapping an empty or absent range allocates and records table pages, burning the shared 32-entry `table_pages` budget on writes of zero

**surface:** SLPT unmap walk —
`kernel/src/iommu/intel_vtd.rs:767-784` (`unmap_domain_range` calls
`slpt_leaf`, the allocate-on-descend walk), `kernel/src/iommu/amd_vi.rs:312-324`
(twin — `page_table_leaf` at :241 also allocates), the non-allocating
read walk exists for contrast at `intel_vtd.rs:791-813` (`read_leaf_pte`)

**stream:** `SYS_VIRTIO_DMA_UNMAP` arm (mod.rs:5855-5920) → `unmap_domain_iova` →
`unmap_iova` → `unmap_domain_range`; also `revoke_domain_mappings`'s
per-record drain

**reach:** any caller unmapping a range whose intermediate levels are
absent — including legitimate unmaps of sparsely-populated regions and
the `!recorded` unwind arm's sweep of a partially-mapped range.

**bound analysis:** `slpt_leaf` descends allocating `allocate_table_page`
on every absent intermediate entry (intel_vtd.rs:697-705), recording
each under `IommuTableKind::IntelSecondLevelRoot`. Unmap's contract is
subtractive — it should never grow the structure — but on an unmapped
range it *creates* the intermediate tables it then writes a zero leaf
into. The allocated pages count against `table_pages` (32) as
`IntelSecondLevelRoot`-kinded records, indistinguishable from the SLPT
root records a real map made; a `revoke_domain_mappings` on a domain
whose unmaps created phantom tables reports the pages "in use" while
they translate nothing. The walk never observes whether the leaf was
already absent — a post-unmap proof (drain's leaf-absent check at
:1537-1558) can confuse "was never there" with "cleared", and the
unwind arm at :458-462 compounds it by allocating pages while trying
to undo a failed map.

**severity + trigger sketch:** **minor.** Bounded — `table_pages`
exhaustion eventually refuses the alloc (fail-closed) — but a domain
unmapping a large unmapped range can burn the shared budget with
phantom tables; the shape also silently grows the translation structure
under an operation that should only shrink it. Both directions of the
map/unmap asymmetry file on the same missing primitive: a non-allocating
mutating walk.

**owner suggestion:** split the walk — `slpt_leaf` should take an
`alloc: bool` or there should be a `slpt_leaf_existing` returning
`Option<*mut u64>` (`read_leaf_pte` already implements the
non-allocating descent); unmap on absent → early `Ok`, no page
consumed. Audit lane does not fix.

#### F-IOMMU-1-8 (minor) — `attach_and_program_device` programs the IRTE before `attach_device` with a caller-must-unwind contract the boot selftest doesn't carry: a mid-attach failure strands the programmed IRTE, the sid record, and possibly a recorded assignment

**surface:** attach ordering — `kernel/src/iommu/mod.rs:1964-1991`
(`attach_and_program_device`: `program_device_irte` :1980 →
`attach_device` :1982 → `program_device_context` :1986, all `?`),
the lease+unwind pair `:2004-2089`/`:2099+`, the bare caller
`kernel/src/virtio/boot_selftest.rs:247`

**stream:** `SYS_DMA_ATTACH_DEVICE` (door path — covered) and
`run_iommu_smoke_test`/`spawn_virtio_driver` PHASE4 provision
(boot_selftest — bare)

**reach:** any `attach_and_program_device` failure past the IRTE leg
on the selftest path — `attach_device` Err (assignment capacity,
repoint refusal), `ensure_domain_root` Err (table budget), or
`program_device_context` Err (did_supported, CE write path).

**bound analysis:** the door path is correct by construction: the
`attach_gate_program_irte` gate runs `program_device_irte` under a
`GateIrteLease` (capture-before-program, :2074), and the attach arm's
unwind calls `unprogram_irte_for_attach(lease)` — a refused attach
tears down exactly what it created (mod.rs:2083-2085, the
slot_preexisted provenance preserving a boot-held slot). But the lease
discipline is *external* to `attach_and_program_device`: the function
itself takes `SMOKE_MANAGER`, programs the IRTE, then `?`-propagates
out of `attach_device`/`program_device_context` with the IRTE live and
the sid noted. `boot_selftest.rs:247` is that bare caller — on failure
it logs and runs `release_provisioned` (fails *soft*, never panics,
never unwinds the IOMMU side). The strand: sid recorded +
gate-programmed IRTE pointing at the attach vector (inert-ish — parked
payload, identical re-encode), but on a `program_device_context`
failure the assignment record *also* persists (`assign_device` already
ran at :1982) — `assignment_domain(bdf)` now reports a live DID whose
context entry was never written, the repoint lattice (mod.rs:1044-1055)
refuses every subsequent attach as not-quiesced, and
`release_held_binding`/`drain_held_binding` is the only un-wedge — a
boot-time programming hiccup permanently wedges the device's
claimability.

**severity + trigger sketch:** **minor.** Requires a mid-attach failure
on the PHASE4 path — CapacityFull on assignments, a table-page budget
exhaustion at `ensure_domain_root`, or a did-width refusal. The
consequence is a permanently unclaimable virtio device (assignment
recorded, context absent, repoint refused) plus a stranded IRTE/sid
record — bounded, deny-side, but real wedge machinery reachable from
budget pressure alone.

**owner suggestion:** give `attach_and_program_device` its own unwind
(capture the lease internally, call `unprogram_irte_for_attach` +
`set_blocked_domain` on the error edge), or take the
`GateIrteLease`/`Option`-of-it as an argument so the door arm's
existing lease flows through and a bare caller is a compile error.
Audit lane does not fix.

#### F-IOMMU-1-9 (nit) — `held_binding_queue_armed` splits the index→entry read across two `VIRTIO_DEVICES` holds while the drain arm reads the same fields in one — the release liveness verdict can name a torn pair

**surface:** lock discipline — `kernel/src/iommu/mod.rs:2242-2253`
(`held_binding_queue_armed`: `entry_index_for_bdf` then `with_entry`),
the single-hold sibling `kernel/src/virtio/handoff.rs:445+`
(`armed_notify_for_bdf`), the consumer `mod.rs:1148`

**stream:** `SYS_DMA_ATTACH_DEVICE` → `release_held_binding`'s
liveness gate (`:1148`) — the drain arm (`drain_held_binding`) uses the
atomic reader correctly

**reach:** an entry deactivate+re-register at the same index between
the two holds — the virtio handoff table is lock-guarded, so the tear
needs a concurrent register/deregister window; the caller holds
CAP_SPACE but *not* VIRTIO_DEVICES.

**bound analysis:** `entry_index_for_bdf` takes the table lock, scans,
returns an index (handoff.rs:328+); `with_entry` takes the lock again
and reads `queue_armed` by index (:425+). Between the drops the entry
at that index can deactivate and a different device's entry can claim
the slot — the verdict reads `queue_armed` of a foreign device.
`armed_notify_for_bdf` was built exactly to fix this class (the armed
tuple read in one hold, m-35-2); the drain arm uses it (mod.rs:1291),
but the release gate kept the two-call shape. The direction is
conservative-then-ambiguous: a torn read can say `false` for a device
that is armed (release proceeds to the detach tail — still deny-intact,
but skips the drain legs that would disarm+probe the live queue), or
`true` for one that is idle (spurious refusal — the honest direction).

**severity + trigger sketch:** **nit.** The tear needs a virtio
register/deregister racing the release gate — the release still lands
the device blocked either way; the missed leg is the disarm+probe
(leave-an-armed-queue vs a properly-drained binding).

**owner suggestion:** use `armed_notify_for_bdf` here too (the armed
tuple carries the same `queue_armed` evidence plus the doorbell
surface the drain needs) — one reader, one hold, one verdict. Audit
lane does not fix.

#### F-IOMMU-1-10 (nit) — `hardware_programmed` is a dead field: written `false` at both mutation sites, never set `true`, never read

**surface:** record ownership — `kernel/src/iommu/mod.rs:210` (field
decl), `:1058` and `:1068` (the only writes — both `false`)

**stream:** none — no reader exists

**reach:** ambient.

**bound analysis:** `DeviceAssignment.hardware_programmed` is declared
`pub bool` and stamped `false` at `assign_device`'s repoint arm and
push site — no `= true` write exists anywhere, and no `if
assignment.hardware_programmed` / `.hardware_programmed` read appears
outside the decl. The field claims a record of whether the context
leg ran; the tree actually derives that from the assignment's domain
+ state + the hardware legs' own ordering. Dead-but-named —
`grep "hardware_programmed"` reads as a load-bearing invariant that
doesn't exist.

**severity + trigger sketch:** **nit.** Dead field, no reach; filed
because a record that looks like it tracks hardware-program state and
doesn't is a future-bug attractor (someone will consult it).

**owner suggestion:** delete the field or wire it truthfully (set in
`program_device_context`'s success arm, cleared in `unprogram_device_context`,
consulted by the repoint lattice). Audit lane does not fix.

#### F-IOMMU-1-11 (nit) — `qi_submit_sync`'s descriptor-count bound is `debug_assert!`-only, and the stateless-IQH contract breaks after a timed-out submission

**surface:** queued invalidation —
`kernel/src/iommu/intel_vtd.rs:1084-1129` (`qi_submit_sync` —
`debug_assert!(descs.len() + 1 < QI_QUEUE_ENTRIES)` at :1094, the
stateless-head read, bounded completion poll, MARKER 0x51005100)

**stream:** every QI-armed invalidation (`run_invalidate_plan_qi`) and
IEC submission

**reach:** release builds — `debug_assert!` compiles out; and a second
submission after a prior `HardwareTimeout` (the queue's IQH stopped
mid-descriptor, IQT/head diverge, but the next submit re-derives head
from the register as if the queue were empty of pending work — the
wrap math at `qi_iqh_index`/`qi_iqt_tail` assumes every prior
submission completed).

**bound analysis:** two related shapes: (a) the bound is
`debug_assert!` — a release-mode caller passing >255 descriptors wraps
the tail ring-modulo-256 (`& MASK` at :1089) and overwrites its own
unsubmitted descriptors; today all callers pass ≤2, so this is
shape-only. (b) the submission is stateless — reads IQH, writes descs
at head, bumps IQT, polls the wait-descriptor. A prior submission that
timed out leaves the descriptor ring mid-flight; the next call's
"head" read is stale-to-honest only if the hardware caught up — the
bounded poll returns `HardwareTimeout` correctly but the queue's state
is then permanently skewed for every subsequent submit (the entries
that were pending are indistinguishable from free slots).

**severity + trigger sketch:** **nit.** All callers today pass ≤2
descriptors (CCMD+IOTLB pairs, IEC single) — the wrap is unreachable
through the live call graph; the timeout-skew is bounded and
fail-closed (subsequent submits also time out rather than corrupt).

**owner suggestion:** promote the bound to a real `Err`
(`InvalidArgument`/`CapacityFull`) and add a queue-reset arm after a
timeout (drain IQH to IQT before the next submit, or mark the unit's
QI poisoned). Audit lane does not fix.

#### F-IOMMU-1-12 (nit) — `parse_ivhd_device_entries` advances a fixed 4-byte stride: IVHD alias-range/extended/special entries (8-byte encodings) desync the stream into garbage scope claims

**surface:** IVRS parse — `kernel/src/acpi/ivrs.rs:213-249`
(`parse_ivhd_device_entries`: `offset += 4` at :242), the entry types
the kernel treats uniformly (`IvhdDeviceEntry { raw_type, device_id,
data }`)

**stream:** `discover_units` scope assembly on AMD-Vi fabric

**reach:** real AMD firmware emitting 8-byte device entries — the IVHD
device table's defined entry types include 4-byte basic records AND
8-byte alias-range (0x42), extended (0x46), and special (0xF0+) records;
QEMU's amd-iommu table emits only 4-byte entries, so the desync never
shows on the rig.

**bound analysis:** the loop reads `raw_type` + `device_id` + `data`
from every 4-byte window and advances 4 — a 0x42 entry is consumed as
TWO entries (the header word plus the second u32's garbage as a
`device_id`), after which every subsequent entry is misaligned garbage.
The garbage claims feed `discover_units`'s scope assembly — wrong
devices claimed by this IVHD (over-claim → the device resolves to an
AMD unit whose only arms today are blocked-DTE → fail-closed-but-wrong
attribution) or the 64-entry bound exhausted on garbage so legitimate
tail entries are truncated away (under-claim → the real devices are
Uncovered → the attach lattice fails them closed — also consistent but
wrong). `offset != bytes.len()` on exit refuses trailing-garbage tails,
which catches the odd-byte case but not the in-stream desync.

**severity + trigger sketch:** **nit.** QEMU emits only 4-byte records
so the desync is unreachable on the TCG evidence; on real AMD firmware
the outcome is corrupt scope claims with fail-closed polarity (AMD
units program only blocked DTEs — F-15-2). Filed for the untrusted-input
parse contract the commissioned axis names.

**owner suggestion:** dispatch on `raw_type`'s entry-size class (the
spec's 4-vs-8-byte table) before advancing, or refuse any `raw_type`
outside the 4-byte set. Audit lane does not fix.

#### F-IOMMU-1-13 (nit) — `unmap_iova` refuses when `authority.is_none()`: a capless-but-mapped domain makes `revoke_domain_mappings`'s drain unreachable — the held-drain wedges on a record class the lattice can produce but never unmap

**surface:** domain lifecycle — `kernel/src/iommu/mod.rs:493-495`
(`authority.is_none()` → `PermissionDenied`), `:1505-1558`
(`revoke_domain_mappings` calling `unmap_iova` per record)

**stream:** `SYS_DMA_DOMAIN_QUIESCE`/reclaim drain paths

**reach:** latent — today every mapped domain carries a bound authority
(`create_authorized_domain` binds at creation; the selftest domain
leaves `authority=None` but is also `mappings.is_empty()`), so the gate
never fires on a real drain. The class fires if a future path stamps a
domain `authority=None` while `mappings` non-empty (the boot-selftest
domain's shape, if it ever held a live record).

**bound analysis:** `revoke_domain_mappings` snapshots the domain's
records and unmaps each via `unmap_iova` — which refuses
`PermissionDenied` on `authority.is_none()` *before* any unmap. The
unreachable `Err` propagates up `drain_held_binding`'s revoke leg → the
whole drain fails → the binding stays live-and-held. The gate's intent
is fail-closed (an authority-less domain shouldn't unmap) but the
consequence is backwards: an authority-less domain that somehow holds
records can NEVER be drained — the gate denies the cleanup path it was
supposed to protect. The detach tail still runs (deny-intact), so the
direction is safe; the wedge is the un-drainable records.

**severity + trigger sketch:** **nit.** Unreachable through the live
call graph (every `map_iova` requires an authority by :399-406's gate);
filed because the two gates' polarity disagree — `map` gates on
authority *to create*, `unmap` gates on authority *to destroy* — and
the destroy gate turns a stray-record domain into a permanent one.

**owner suggestion:** drop the authority requirement on unmap
(unmapping is always safe — it removes capability), or special-case
`authority=None && mappings non-empty` as a drainable state. Audit
lane does not fix.

#### F-IOMMU-1-14 (nit) — DMAR reserved-field handling is asymmetric: `parse_drhd` refuses `flags & 0xFE` while `parse_rmrr` never reads its flags byte, and the DRHD `register_base` is accepted with no sanity vs the memory map before `VtdRegs::map` writes through it

**surface:** DMAR parse — `kernel/src/acpi/dmar.rs:215-228`
(`parse_drhd`: `flags & 0xFE != 0` at :216-218), `:230-249`
(`parse_rmrr`: segment/base/limit reads, no `flags`), the consume side
`kernel/src/iommu/intel_vtd.rs:1534-1558` (`VtdRegs::map` —
alignment-only check, F-17's landing)

**stream:** unit discovery — untrusted firmware input

**reach:** firmware-supplied DMAR fields — real firmware doesn't emit
malformed DRHD/RMRR, but the table is the commissioned untrusted-input
surface.

**bound analysis:** two asymmetries: (a) `parse_drhd` refuses reserved
flag bits (spec: bit 0 is INCLUDE_ALL); `parse_rmrr`'s `Rmrr` record
has a `flags` byte at the same offset it never reads — an RMRR with
reserved bits set parses clean while the same bits refuse in a DRHD.
(b) `register_base` is taken at face value — `VtdRegs::map` checks
only `base & (PAGE_SIZE-1)` alignment then `map_page_no_flush`es the
page — a base pointing into RAM or unowned MMIO gets mapped NO_CACHE
and written GCMD/RTADDR-class registers through. The honest bound is
the table's own claim (firmware is not a DMA authority), but the
reserved-bit refusal on the sibling record shows the tree treats the
fields as untrusted — just not this one.

**severity + trigger sketch:** **nit.** Reachable only via malformed
firmware (out of adversary scope — the commissioned adversary is ring-3
domains); filed for the parse-contract asymmetry, same class as the
IVHD stride (F-12).

**owner suggestion:** read+refuse RMRR `flags & 0xFE` symmetrically;
bounds-check `register_base` against the memory map (or at least the
reserved/MMIO regions) before `VtdRegs::map`. Audit lane does not fix.

#### F-IOMMU-1-15 (nit) — `VtdRegs::extend_window`/`AmdRegs::map` call `map_page_no_flush` with no TLB flush after the leaf overwrite — a stale WB direct-map translation can outlive the MMIO window on real hardware

**surface:** register window mapping —
`kernel/src/iommu/intel_vtd.rs:1568-1602` (`extend_window`),
`kernel/src/iommu/amd_vi.rs:449+` (`AmdRegs::map` fixed 4 pages),
the flush-less writer `kernel/src/mm/vmm.rs:457-532`
(`map_page_no_flush`)

**stream:** unit discovery → MMIO window

**reach:** hardware only — on QEMU the window is a cold map (fresh leaf,
no stale translation exists); on real hardware with a pre-existing WB
mapping for the same phys (the direct map's hugepage coverage of the
MMIO region), the overwrite leaves the old translation in the TLB until
a shootdown that never runs.

**bound analysis:** `extend_window` re-maps `phys` through
`map_page_no_flush` — the unconditional leaf write replaces a possibly-
present WB mapping with NO_CACHE|WRITE_THROUGH, but no TLB invalidate
follows — the CPU's stale WB entry keeps service reads from the old
attributes until it happens to evict. MTRR UC usually dominates MMIO
attributes on real tops (the effective type is UC regardless of the
PAT bits), so the stale entry's damage is bounded to attribute-
semantics, not correctness — but the ordering is real and the same
shape as the map-side fence-before-flush discipline the file gets right
everywhere else.

**severity + trigger sketch:** **nit.** TCG shows nothing (fresh map);
the real-hardware arm is attribute-semantics bounded by MTRR UC. The
defect is the asymmetric flush discipline — the domain map/unmap paths
flush, the register-window map doesn't.

**owner suggestion:** `map_page` (the shootdown variant) for the
register window, or an explicit `invlpg`-class flush after
`extend_window`'s writes. Audit lane does not fix.

#### F-IOMMU-1-16 (nit) — `quiesce_msi_route` volatile-writes `slots.add(irte_index * 2)` with no re-validation against `table.entries()` — the only doorless unsafe in scope

**surface:** unsafe census — `kernel/src/iommu/mod.rs:2147-2155`
(`quiesce_msi_route` — `#[cfg(target_os = "none")]` volatile write to
`route.table_base + DIRECT_MAP_OFFSET + irte_index*2`)

**stream:** the MSI-route park path (`syscall/mod.rs` MsiRoute quiesce)

**reach:** kernel-internal — `route.irte_index` comes from `IrteBand`'s
allocator (always `< entries`), so the write is in-bounds by
construction; the deficit is the absent assertion vs the file's own
audit-annotation standard (`program_msi_irte` at intel_vtd.rs:1295
checks both `index >= entries` and `index == sid`).

**bound analysis:** `route.table_base` + `DIRECT_MAP_OFFSET` is
dereferenced as `*mut u64`, `irte_index * 2` added with no check — the
one unsafe site in scope that trusts a record field's bound transitively
rather than naming it. Today the band allocator's invariant holds, so
the write is correct; the missing check is the kind the pinned censuses
flag elsewhere.

**severity + trigger sketch:** **nit.** No reach — the index is
band-allocated and the band never shrinks; a stale `MsiRoute` record
still writes within the table's own pages.

**owner suggestion:** assert `irte_index * 2 < table_entries * 2` (or
carry the bound in `MsiRoute`) before the volatile write — the
`program_msi_irte` shape. Audit lane does not fix.

## Notes (A-IOMMU-1)

- **A-IOMMU-1-1 (n)** — the door census resolves the commissioned
  "find the actual door family" — there is no `SYS_IOMMU_*` door. The
  DMA surface is `SYS_DMA_DOMAIN_CREATE`/`MAP`/`UNMAP`/`QUIESCE`/
  `GETFAULT`/`ATTACH_DEVICE`/`DETACH_DEVICE` (cap-space arms —
  bookkeeping ledger only, F-3), `SYS_DMA_RESERVED_67`..`69` (refused),
  `SYS_VIRTIO_DMA_MAP`/`SYS_VIRTIO_DMA_UNMAP` (the handoff arms — the
  hardware ledger), and `SYS_INTERRUPT_MSI_BIND` (IRTE band alloc).
  Two ledgers coexist by construction: `DmaDomainObject.mappings`
  (frame-cap-keyed, cap-space) and `DmaDomain.mappings` (hpa-keyed,
  manager) — the split is the tree's design, not a bug; F-3 names the
  contract deficit.
- **A-IOMMU-1-2 (n)** — `vtd_source_id`/`context_entry_offset`
  (intel_encoding.rs:476-495) mask `dev & 0x1f`/`fn & 0x7` — a BDF with
  dev>31 or fn>7 aliases a sibling slot rather than refusing. All
  door-side callers run `PciBdf::new` (device≤31, function≤7) and all
  topology-side sources are real probed BDFs — the mask is the last
  line of a defense that the earlier validation carries; the aliasing
  becomes live only if an unmasked BDF ever reaches these helpers
  directly.
- **A-IOMMU-1-3 (n)** — `program_device_irte` records `note_sid`
  BEFORE the volatile writes (intel_vtd.rs:1204-1216, the m-1 carry —
  a `CapacityFull` after the writes would leave an untracked IRTE),
  then `iec_invalidate_irte` — a timeout on the IEC leaves sid noted
  with a written-but-uninvalidated IRTE; the encode is identical so
  the park payload is harmless, but the record claims a slot whose
  invalidate never landed.
- **A-IOMMU-1-4 (n)** — `slpt_index` (intel_encoding.rs:685+)
  computes `shift = 12 + 9 * level` — at level≥6 the shift is ≥66 and
  `iova >> shift` wraps in release (masked-index class). All callers
  bound `aw ≤ 4` via `select_aw`'s MAX_AW (intel_caps.rs), so the
  overflow arm is unreachable; the encode is one latent shift panic/
  wrap from an `aw=5` consumer.
- **A-IOMMU-1-5 (n)** — the boot selftest (selftest.rs) leaks the
  mapped hpa and the test domain on its Err path — the map→readback→
  unmap→flush→post-walk sequence is correct on success but a mid-test
  Err leaves the PMM hpa + `DmaDomain` record orphaned. Boot-once,
  bounded.
- **A-IOMMU-1-6 (n)** — the AMD-Vi asymmetry pack: IVMD records are
  logged as "deny-list candidate" but never enforced (amd_vi.rs:104 —
  vs the Intel RMRR arm which registers a real deny list through
  `register_rmrr_deny_list`, wiring.rs:801+); `AMD_DEVICE_TABLE_ENTRIES
  =256` covers bus-0 device-ids only — a devid≥256 (nonzero bus)
  device's DTE read falls outside the table (faults on QEMU —
  fail-closed — and is an unsized read on a real unit); and the AMD
  translate arm is `Ok(())` (F-15-2 documented, every AMD claim lands
  on the blocked-DTE table).
- **A-IOMMU-1-7 (n)** — `drain_unit_faults` (intel_vtd.rs:1698+)
  quarantines the requester's CURRENT context entry — a stale FRCD
  record for a re-attached device quiesces its new binding, not the
  one that faulted; and `nonzero_fault_snapshot` (mod.rs:1616-1639)
  scans only the first nonzero unit's first record — a foreign-sid
  record at index 0 masks the requester's (m-35-1's filter then skips
  it → the poll times out → typed refusal — fail-closed direction
  throughout, under-delivers not over-delivers).
- **A-IOMMU-1-8 (n)** — the lock model is one `SMOKE_MANAGER` guarding
  every SLPT/assignment/table mutation, with the acquisition order
  named at each nested site (CAP_SPACE→SMOKE_MANAGER at drain_faults/
  drain_held_binding/revoke_domain_mappings/quiesce_domain_devices;
  CAP_SPACE→VIRTIO_DEVICES→SMOKE_MANAGER at dma_map_and_record/
  the SYS_VIRTIO_DMA_UNMAP arm). `unmap_iova` has no bdf re-validation vs
  `map_iova`'s m-35-2 (the stamped domain is itself the re-check's
  subject, and unmap is strictly subtractive) — consistent, named.
- **A-IOMMU-1-9 (n)** — the chainA PCI-marker ordering carries are
  verified in place, not re-reported: the repoint lattice refuses
  non-quiesced attached→attached (mod.rs:1044-1055); hi-then-lo
  present-bit ordering on RE/CE/IRTE writes and lo-first clears on
  teardown (intel_vtd.rs CE write, `unprogram_device_irte`'s
  present-bit-first); IEC invalidate on IRTE program + unprogram
  (M-2); QI-armed units route all invalidation descriptors through
  the queue once GSTS.QIES latches (26.10a); RMRR → deny list
  (P25-R7); note_sid before writes (m-1); m-35-2 single-hold armed
  read on the drain arm; m-34-2 domain-token orphan reclaim;
  F-3 capacity pre-check on `mappings`; F-10 leaf-clear before
  invalidate; F-16 `cap_nd`-derived `did_supported` bound;
  F-17 alignment check on `VtdRegs::map`; F-18 repoint lattice.

## C. Coverage matrix

| commissioned surface | probed | outcome |
|---|---|---|
| DMAR parse — structure walk, scope/record/entry arithmetic, reserved fields | `dmar.rs`/`ivrs.rs`/`scope.rs` read end-to-end; every length field traced to a `checked_add` or explicit bound; every record type (DRHD/RMRR/ATSR/IVHD/IVMD/IVHD-dev) walked | F-IOMMU-1-12, F-IOMMU-1-14; the under-claim polarity verified (truncations refuse, never over-claim) |
| SLPT build/map/unmap walks — index arith, page-size discipline, aliasing | `slpt_leaf`/`page_table_leaf`/`map_domain_page`/`map_domain_range`/`unmap_domain_range`/`read_leaf_pte` both backends, `slpt_index`, `slpt_iova_limit`, bounds.rs | F-IOMMU-1-1, F-IOMMU-1-4, F-IOMMU-1-7; index masking + AW limit + page alignment verified |
| Domain/device attach — BDF→domain, scope enforcement, detach cycles, generation | `assign_device`/`attach_device`/`detach_and_deprogram`/`release_held_binding`/`drain_held_binding`/`create_authorized_domain`/repoint lattice/`ensure_domain_root`/`attach_and_program_device`/`attach_gate_program_irte` | F-IOMMU-1-8, F-IOMMU-1-13; F-7/F-8/F-9 Phase-26 class carried (rank resolution + conflicting→refuse + phantom-Bdf rejection via real-probed-BDF), DIDs never recycled, hardware-before-bookkeeping verified |
| Invalidation/IOTLB — flush coverage, queued-invalidation completion | `run_invalidate_plan`/`run_invalidate_plan_qi`/`qi_submit_sync`/`iec_invalidate_irte`/`iec_invalidate_global`/`flush_domain`/`flush_global`/`amd_vi::flush_domain`/invscope plans | F-IOMMU-1-2, F-IOMMU-1-11; fence-before-flush on map+unmap, domain-scoped descriptors, bounded completion polls verified |
| DMA authority — cross-domain injection, grant narrowing, chainA carry | `authorize`/`add_range`/`authorize_mapping`/`dma_retain/release_phys_range`/`frame_id_covering_phys`/attach arm's CDT+owner checks/cap gates | F-IOMMU-1-3 (ledger split); authority chain conformant end-to-end — no cross-domain arm reachable |
| Lock/hold discipline — SLPT guards, ordering vs CAP_SPACE/CORE_QUEUES, TOCTOU | every `SMOKE_MANAGER.lock()` site + nested-hold site read; handoff index/armed/disarm/record fns; the two liveness readers | F-IOMMU-1-9, F-IOMMU-1-16; documented order carried at every site, single-lock invariant holds |

## E. Findings summary

| id | severity | one-line |
|---|---|---|
| F-IOMMU-1-1 | M | mid-range `?` in `map_domain_range` leaves installed-but-unrecorded live leaves → stale translations into retention-released frames; the `!recorded` unwind covers only the push arm and is `let _ =`-best-effort itself |
| F-IOMMU-1-2 | m | `amd_vi::flush_domain` hardcodes `encode_invalidate_iommu_pages(0)` — domain-0 scope regardless of caller's did (latent — no AMD translating arm yet) |
| F-IOMMU-1-3 | m | `SYS_DMA_MAP`/`UNMAP` are bookkeeping-only — success never installs a translation; two divergent ledgers (`DmaDomainObject.mappings` vs `DmaDomain.mappings`) can claim the same IOVA |
| F-IOMMU-1-4 | m | no same-IOVA dedup — unconditional leaf overwrite + duplicate records + first-match unmap → record↔leaf divergence + asymmetric retention release |
| F-IOMMU-1-5 | m | `allocate_table_block` pushes records inside the alloc loop — mid-loop CapacityFull orphans the buddy block's unrecorded tail (irrecoverable PMM leak) |
| F-IOMMU-1-6 | m | `cap_nfr` `as u8` wrap: NFR=0xFF→0 → fault_regs=0 → FRCD window unmapped + drain reads nothing → cooperative-quiesce probe dead on 256-register hardware |
| F-IOMMU-1-7 | m | `unmap_domain_range` uses the allocating walk — empty-range unmap allocates+records phantom table pages under the shared 32-entry budget |
| F-IOMMU-1-8 | m | `attach_and_program_device` IRTE-before-attach with a caller-must-unwind contract `boot_selftest` doesn't carry — mid-attach failure strands IRTE+sid+(maybe)assignment → device permanently unclaimable |
| F-IOMMU-1-9 | n | `held_binding_queue_armed` splits index→entry across two lock holds — release gate's liveness verdict can read a torn pair (drain arm uses the single-hold reader) |
| F-IOMMU-1-10 | n | `hardware_programmed` write-false-only, never read — dead field naming a load-bearing-looking invariant |
| F-IOMMU-1-11 | n | `qi_submit_sync` bound is `debug_assert!`-only + stateless-IQH assumption skews after a timeout (release-wrap + permanently-stale queue) |
| F-IOMMU-1-12 | n | IVHD device-entry walk assumes 4-byte stride — 8-byte alias/extended/special records desync the stream into garbage scope claims |
| F-IOMMU-1-13 | n | `unmap_iova` `authority.is_none()` gate wedges a hypothetical capless-but-mapped domain's drain (latent — every stamped domain binds one today) |
| F-IOMMU-1-14 | n | DMAR reserved-field asymmetry: DRHD `flags & 0xFE` refused but RMRR flags unread; `register_base` unchecked vs the memory map |
| F-IOMMU-1-15 | n | `extend_window`/`AmdRegs::map` `map_page_no_flush` with no TLB flush — stale WB direct-map translations on real hardware (MTRR UC bounds it) |
| F-IOMMU-1-16 | n | `quiesce_msi_route` volatile-writes `slots.add(irte_index*2)` with no bound vs `table.entries()` — the only doorless unsafe |
| A-IOMMU-1-1 | n | no `SYS_IOMMU_*` door — the DMA family is SYS_DMA_DOMAIN_* (60-66) + SYS_VIRTIO_DMA_* (45-46) + SYS_INTERRUPT_MSI_BIND (77) + RESERVED 67-69 refused; two-ledger split by design |
| A-IOMMU-1-2 | n | `vtd_source_id`/`context_entry_offset` mask dev&0x1f/fn&0x7 — aliasing if an unvalidated Bdf ever reaches them (all door-side callers run PciBdf::new) |
| A-IOMMU-1-3 | n | `note_sid` before IRTE writes (m-1) means an IEC timeout leaves a noted-but-stale-cache claim — same-payload, bounded |
| A-IOMMU-1-4 | n | `slpt_index` shift overflows at level≥6 (release-wrap, wrong-but-in-bounds) — callers bound aw≤4 via select_aw |
| A-IOMMU-1-5 | n | selftest leaks hpa+domain on Err path (boot-once) |
| A-IOMMU-1-6 | n | AMD asymmetry pack — IVMD log-only vs RMRR deny-list registered; AMD_DEVICE_TABLE_ENTRIES=256 bus-0-only; F-15-2 blocked-DTE arm |
| A-IOMMU-1-7 | n | `drain_unit_faults` quarantines the requester's CURRENT CE (stale record → new binding); `nonzero_fault_snapshot` reads first-nonzero unit+record — foreign-sid masking → fail-closed under-delivery |
| A-IOMMU-1-8 | n | single `SMOKE_MANAGER` guard + documented CAP_SPACE→(VIRTIO_DEVICES→)SMOKE_MANAGER order at every nested site; `unmap_iova`'s absent bdf re-validation vs `map_iova`'s m-35-2 named |
| A-IOMMU-1-9 | n | chainA carries verified: repoint lattice, hi-then-lo present-bit ordering, IEC on program+unprogram, QI-routed invalidation, RMRR deny list, note_sid-before-write, m-35-2 single-hold, m-34-2 orphan reclaim, F-3 pre-check, F-10 ordering, F-16 did bound, F-17 alignment |

## F. Context register

- Prior fixes verified in place, not re-reported (A-IOMMU-1-9's carry
  list): F-18 repoint lattice; m-35-2 single-hold armed read (drain
  side); m-1 note_sid-before-writes; M-2 IEC on both IRTE legs; 26.10a
  QI-routed invalidation; F-3 record-capacity pre-check; F-10
  leaf-clear-before-invalidate; F-16 did_supported bound; F-17
  register-base alignment check; F-15-2 the documented AMD blocked-DTE
  posture; P25-R7 RMRR deny-list; m-34-1 GateIrteLease provenance;
  m-34-2 domain-token orphan reclaim; F-39-2-A retain/release keyed on
  resolved phys; A16-D-13 attached-any-domain consult;
  m-36-1 MSI dedupe-in-hold.
- Held carries: F-IOMMU-1-2 is latent-by-design (the F-15-2 arm is
  `Ok(())` — the blocked-DTE posture is the tree's own documented
  shape); F-IOMMU-1-12/A-6's AMD asymmetries likewise park on the
  never-translates arm; every other named finding is actionable inside
  `kernel/src/` (the mid-range unwind, the dedup consult, the
  non-allocating unmap walk, the alloc pre-check, the cap_nfr width,
  the flush-domain signature).
- Threat posture: the commissioned adversary is any ring-3 domain
  holding the DMA-family caps — `DmaDomain`/`Frame`/`IoMem` with WRITE,
  a virtio handoff, an authorized DMA window — every door argument and
  every firmware table field treated as hostile by definition.
  F-IOMMU-1-1 is reachable exactly in that posture (a typed-`Err` door
  return that leaves live unrecorded leaves); F-3 is reachable with no
  adversary at all (the contract is divergent by construction); the
  parse-surface findings need malformed-firmware reach, named as such.
- Boundary note (R0_14_BOUNDARY_1.0): the K/HW legs are
  absent-evidence by boundary — `VtdRegs`/`AmdRegs` MMIO is real on
  hardware but the TCG rig is the evidence base; every finding names
  whether its reach is a door call, a malformed table, or a
  256-register unit.
- TCG-only evidence; never claim hardware. Findings are source-traced
  chains; F-6/F-14/F-15's hardware-only arms are named as such.

## G. Gaps

- **No host-model harness for the SLPT walks** — the `iommu-program`
  feature gates `slpt_leaf`/`page_table_leaf`/`map_domain_range`/`unmap_domain_range`
  out of `r01a-host`; the mid-range-error arm is source-verified but no
  host test drives it (no `DMA_MAP_FAIL_AFTER` analogue to
  `GMEM_MAP_RANGE_FAIL_AFTER`). A walk model on the host seam would pin
  F-1/F-4/F-7.
- **`cap/space.rs` internals audited to door-contract depth** — the
  `dma_domain_*` arms, `dma_map_and_record`, attach arm, and teardown
  were read to the depth the DMA doors reach; the full capability-
  space generality is the CAP lane's scope (covered there).
- **`platform/device_tree.rs` / `wiring.rs` firmware-adjacent code**
  read only to the depth the IOMMU inventory carries (`IommuIrState`,
  `IommuUnit`, `register_rmrr_deny_list`); the inventory's own provenance
  (how the frozen tree was published) is the COMP lane's scope.
- **ACPI firmware-table adversary reach** — the DMAR/IVRS parse is
  source-complete but the table arrives pre-boot; the adversary model
  covers only post-boot ring-3 input, so F-12/F-14's malformed-table
  arms are named for the record, not demonstrated.
- **QI timeout recovery** — `qi_submit_sync`'s stateless queue has no
  reset arm (F-11); whether real hardware leaves a timed-out ring
  drainable is a hardware question the boundary rules out of this lane's
  evidence.

## H. Recommendations

1. Unwind inside `map_domain_range` (or record per-page so the partial
   range is visible); make the `!recorded` arm's `let _ =` surface the
   stranded span. (F-IOMMU-1-1)
2. `amd_vi::flush_domain(manager, domain: DmaDomainId)` — thread the
   did through and encode it, matching the Intel twin's signature.
   (F-IOMMU-1-2)
3. Rename or re-contract `SYS_DMA_MAP`/`UNMAP` as authority-claim arms
   in the ABI doc, or route them through `map_iova` on attached domains;
   reconcile the two ledgers or have the bookkeeping arm consult the
   hardware one. (F-IOMMU-1-3)
4. Refuse `map_iova` on a live leaf (SLPT_PRESENT check) or
   overwrite-remove the stale record on re-map. (F-IOMMU-1-4)
5. Pre-check `table_pages.remaining_capacity() >= pages` in
   `allocate_table_block` before the PMM allocate (the `map_iova`
   pre-check shape), or push all-or-nothing with a free on the error
   arm. (F-IOMMU-1-5)
6. `cap_nfr` → `u16` (or refuse NFR=0xFF at discovery); assert the
   mapped window covers `frcd_offset + nfr*16` at `VtdRegs::map` time.
   (F-IOMMU-1-6)
7. Split the leaf walk — `slpt_leaf_existing`/`Option`-returning
   non-allocating variant for unmap (`read_leaf_pte` already carries
   the descent). (F-IOMMU-1-7)
8. Give `attach_and_program_device` an internal unwind (capture the
   lease inside, call `unprogram_irte_for_attach` + `set_blocked_domain`
   on the error edge) or take the `GateIrteLease` as an argument so a
   bare caller is a compile error. (F-IOMMU-1-8)
9. Use `armed_notify_for_bdf` in `held_binding_queue_armed` (one hold
   for the index→entry read). (F-IOMMU-1-9)
10. Delete `hardware_programmed` or wire it truthfully.
    (F-IOMMU-1-10)
11. Promote `qi_submit_sync`'s descriptor bound to a typed `Err` and
    add a queue-reset/drain arm after a timeout. (F-IOMMU-1-11)
12. Dispatch `parse_ivhd_device_entries` on `raw_type`'s entry-size
    class before advancing; refuse RMRR `flags & 0xFE` symmetrically;
    sanity-check `register_base` vs the memory map.
    (F-IOMMU-1-12, F-IOMMU-1-14)
13. Drop the authority gate on `unmap_iova` (subtractive ops are
    always safe) or make `authority=None && !mappings.is_empty()` a
    drainable state. (F-IOMMU-1-13)
14. `map_page` (the shootdown variant) or an explicit post-write
    flush for the register window. (F-IOMMU-1-15)
15. Bound `irte_index` against `table.entries()` in
    `quiesce_msi_route` — the `program_msi_irte` shape.
    (F-IOMMU-1-16)

## I. Verdict command summary

    cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml
    tools/check-abi-freeze.sh

Results recorded verbatim in `kernel/logs/solo-integration/audit-iommu-1.cmd.txt`.
TCG-only evidence; never claim hardware.
