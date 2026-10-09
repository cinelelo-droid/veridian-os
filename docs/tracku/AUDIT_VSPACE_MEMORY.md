# AUDIT_VSPACE_MEMORY -- w25-audit-vspace-memory

Record-only deep static audit of memory management + virtual address spaces
(`kernel/src/mm/**`: usercopy, user_range, vmm, frame, pmm, tlb, tlb_protocol,
tlb_targets, address, mod) and its call-graph consumers -- VSpace lifecycle
(create/destroy/reclaim), frame retention and reference counting, page-table
walk/edit paths, TLB invalidation/shootdown policy, the user-pointer validation
boundary, direct-map invariants, and revoke/teardown of mappings on VSpace
death -- at `wave1/integration` tip `ba94bf018ecf9f43d7557c01e905a7ebc76587f0`.

Lane: `w25-audit-vspace-memory` -- branch `audit/w25-vspace-memory`.
Pin module: `kernel/tests/r01a-host/src/r_audit_vspace_memory.rs`.
Method: static source review only -- no hypothesis-as-bug; every finding names
file:line, a concrete failure sequence, an honestly conditioned impact, a
proposed correction, and a confidence.

**VERDICT: 0c / 1M / 4m / 5n -- ten findings F-VS-1..F-VS-10, all OPEN.**

Census: 16 files, 43,176 lines. Deep-walked end-to-end (8 files, 6,328):
mm/vmm.rs 3,005, mm/pmm.rs 1,246, mm/tlb.rs 1,231, mm/usercopy.rs 365,
mm/tlb_protocol.rs 237, mm/frame.rs 150, mm/tlb_targets.rs 70,
mm/user_range.rs 24. Targeted interiors (8 files, 36,848): mm/mod.rs 508,
mm/address.rs 385, syscall/mod.rs 9,408 (FRAME_MAP/UNMAP/PROTECT,
TCB_CONFIGURE, `decode_frame_page_flags`), cap/space.rs 17,580
(`cap_owns_phys`, `add_mapping`, `mark_mapping_pending`, the unmap/protect/
free sweeps ~8,770--11,130 + 16,360--16,410), sched/scheduler.rs 6,416
(publish sites ~6,210--6,280, provisioned-stack release ~5,346),
pci/ecam.rs 583 (`map_ecam_page` ~328), arch/x86_64/syscall.rs 1,310
(publish legs 477/752/1052/1305), syscall/helpers.rs 658.

Prior-lane boundaries honored: F-TLB-1..8 (TLB-liveness lane), F-IRQ-8 /
F-SCHED-6 (non-topology IPI Level-Assert + unbounded ICR spin -- not
re-recorded here), F-MM-1-10 (validate->copy non-atomicity, disclosed contract),
F-PU-3/F-PU-4, F-MEM-1-1 (phys-match conditional unmap), F-SYS2-2
(bind-pending consult->commit bridge), F-UR-1..7 (untyped retype lane).

Severity legend (per sibling audits): `c` critical / `M` major / `m` minor /
`n` nit-record.

---

## F-VS-1 -- M: post-boot kernel-half installs into fresh PML4 slots never propagate to already-created user VSpaces

**Sites:** `kernel/src/mm/vmm.rs:1881` (`create_new_vspace` copies
`PML4[256..512]` once from `active_pml4()`), `vmm.rs:198`
(`map_mmio_region` -> `VMM.lock()` -> installs on the *boot* root
`self.pml4_phys`), `kernel/src/pci/ecam.rs:328` (`map_ecam_page` ->
`virt = phys + DIRECT_MAP_OFFSET` -> `map_page_no_flush` on the same boot
root), `kernel/src/mm/mod.rs` MMIO flag helpers (`map_hpet_mmio_pages`,
LAPIC/IOAPIC windows).

**Failure sequence.** The invariant "the upper half is shared by every VSpace"
holds only because every existing VSpace's PML4[256..512] entries *point at the
same PDPT tables*. Any post-boot kernel-half install that requires a PML4 slot
that was **absent** at a user VSpace's create time (a phys range beyond the
populated direct-map slots -- e.g. a 64-bit BAR or ECAM window whose
`phys >> 39` index was never populated, or any fresh kernel-half VA slot) is
written only into the boot kernel PML4. It is then reachable under the boot CR3
but `#PF`s under every user CR3 -- kernel code dereferencing that VA in syscall
context faults in a process's address space. Second-order: `create_new_vspace`
copies the upper half from `active_pml4()` -- the *caller's* root, not the
canonical boot root -- so once any divergence exists it is inherited
transitively by every subsequently created VSpace.

**Conditioned impact.** No in-tree caller currently installs into a fresh PML4
slot (direct-map extent covers RAM; ECAM/MMIO sit below it on the tested
platform) -- so the defect is latent, not observed. But the propagation
mechanism does not exist at all: the first caller that maps above the extent
(a Q35 64-bit BAR, a hot-added ECAM segment, a new kernel VA window) silently
splits the "shared upper half" invariant with no diagnostic.

**Proposed correction.** On install into a previously-absent PML4 slot, walk
`CREATED_VSPACES` under `PAGE_TABLE_EDIT_LOCK` and copy the entry into every
registered user root (plus the tombstone-free VSpace-set), or pin a canonical
kernel root and re-derive `create_new_vspace`'s copy source from it *and*
resync registered roots at install. **Confidence:** high that the mechanism is
absent; medium that a current caller can reach a fresh slot.

## F-VS-2 -- m: `unmap_page`'s `ShootdownFailed` drops the phys, and the `let _ =` teardown sites lose the pending mark entirely

**Sites:** `kernel/src/mm/vmm.rs:1299-1316` (`unmap_page` ->
`.map_err(UnmapError::ShootdownFailed)?` -- the PTE is cleared, `Err` carries no
phys); `let _ = vmm.unmap_page(...)` sites: `kernel/src/cap/space.rs:8817,
8905, 8984, 9020, 9103`, `kernel/src/syscall/mod.rs:1993, 4490`.

**Failure sequence.** On a shootdown timeout the leaf is already cleared but
the frame's stale translation may persist on the (now-quarantined) remote CPU.
The principled door paths handle this: `mark_mapping_pending` +
`retry_vspace_shootdown` (`cap/space.rs:10843, 11089, 16372`). Every `let _ =`
site discards both `Ok(phys)` (frame retained, nobody re-arms) and the error --
the record is torn down without ever marking the window pending, so no later
pass re-drives the shootdown for that mapping. A remote CPU that timed out
keeps a live translation to a frame whose bookkeeping now believes the window
is gone -- the frame can be re-used (new map, different contents) while the
wedged CPU still reads/writes the stale translation.

**Conditioned impact.** Requires a real shootdown timeout (500M-TSC deadline --
a wedged or pathologically slow LAPIC handler); bounded by quarantine eviction
of that CPU, but live for the frame's entire later lifetime. The sites are
mostly defensive-unreachable teardown arms today -- the gap is that on the
reachable day they are silent.

**Proposed correction.** Return `phys` inside `ShootdownFailed` (or a
`ClearedUnproven(phys)` variant) so every caller can name the frame it must
quarantine; route every `let _ =` site through `mark_mapping_pending` +
`retry_vspace_shootdown`, or fail the caller's operation rather than
continuing. **Confidence:** high (mechanism read end-to-end).

## F-VS-3 -- m: `reclaim_unregistered_vspace` refuses `Registered` but walks `Destroyed` roots -- garbage-entry frees of live frames

**Site:** `kernel/src/mm/vmm.rs:2872` -- the only liveness guard is
`if vspace_registration_state(root) == VSpaceRegistration::Registered { refuse }`.

**Failure sequence.** `Destroyed` roots pass the guard. A `Destroyed` root's
tables were already freed by `destroy_vspace` -- the phys frames have returned
to the PMM and may hold a *new* incarnation's live page table. The reclaim
walk reads `pml4.entries[pml4_i]` from that frame anyway: entries that happen
to read "present" produce `leaf_phys`/`table_phys` values that are then run
through `cap_space.cap_owns_phys` (unowned -> skip) and `pmm.lock().free(...)`
(unowned + allocated -> **accepted free**). A garbage or stale entry naming a
frame that is allocated to an unrelated live owner gets freed underneath it --
the PMM then hands that frame out again -> double-issue -> cross-owner
corruption.

**Conditioned impact.** Reachable only if a caller invokes reclaim on a root
that has since been destroyed (the function's own SAFETY comment promises "the
root came straight out of create_new_vspace's own allocation on every caller's
path"). That is exactly the stale-id class this registry exists to prevent --
the guard checks the wrong half of the state enum.

**Proposed correction.** Refuse unless `NeverRegistered`, or take a
`generation` and refuse on any tombstone `g >= generation` (the same
incarnation discipline `register_vspace_record` already applies).
**Confidence:** high that the guard is asymmetric; medium-low that an
in-tree caller can currently violate the contract.

## F-VS-4 -- m: PMM `free` never verifies order/base-of-block -- an interior-page free double-issues a live allocation

**Site:** `kernel/src/mm/pmm.rs:975` (`pub fn free(&mut self, addr: PhysAddr,
order: usize)`) -- validated against `range_managed` + `frames_marked_allocated`
+ alignment `addr % block_size(order) == 0`, but the allocation's *recorded*
order is never checked.

**Failure sequence.** A caller frees `addr+PAGE_SIZE` with `order=0` where
`addr` is the base of a live order-2 allocation. `range_managed` and the
allocation bitmap both pass (the whole block reads allocated); alignment to a
*0-order* block passes. The free then coalesces against the order-0 buddy list
(the buddy page is also inside the live block -> absent -> `remove_free` false)
and pushes the interior page onto the order-0 free list while its owner still
holds the order-2 block. The next `allocate(0)` hands the interior page to a
second owner -> aliasing write corruption between two live allocations.
`deallocate_contiguous(frame, count)` derives `order` from `count`, so a
mismatched count reaches the same state silently.

**Conditioned impact.** Documented as caller contract, and every audited
in-tree caller passes the matching order -- but the bitmap detector this lane
added for `DoubleFree` evidence does *not* cover order mismatches: the free is
structurally valid on every check that exists.

**Proposed correction.** Record the order per frame (a nibble per frame in the
detector bitmap's spare capacity, or an order tag word per block) and refuse a
free whose order disagrees; at minimum check `addr` is a *base* -- the block
record for `addr`'s covering allocation starts at `addr`.
**Confidence:** high.

## F-VS-5 -- m: the armed usercopy window has no save/restore or depth guard -- an interleaved second copy on one CPU disarms the first

**Sites:** `kernel/src/mm/usercopy.rs:66-104` (arm: `gs:[16]` recover_rip,
`gs:[96]`/`gs:[104]` bounds -- unconditional stores) + the unconditional clear
on every exit path (`Cleared on every exit path`, same block).

**Failure sequence.** The recovery window is per-CPU `gs` state with no
nesting counter and no prior-arm save. If a second `copy_from_user` /
`copy_to_user` executes on the same CPU between the first's arm and disarm --
via preemption under an `IF=1` syscall path or an IRQ-context consumer of the
copy helpers -- the second's arm overwrites the slots and its disarm clears
them. The outer copy resumes its `rep movsb` with `gs:[16]==0`: a fault on its
user range escapes `usercopy_redirect_target` and lands as a raw ring-0 #PF
in copy context.

**Conditioned impact.** Today the FMASK-masked syscall path keeps `IF=0`
through the copy helpers and no IRQ-context caller was found -- the arm is
implicitly protected by *that* contract, which is nowhere enforced or
documented at the arm site (F-FE-9 recorded the symmetric stale-arm residual;
this records the nesting hole itself). One future `sti` window or IRQ-context
copy activates it as a kernel-fault DoS.

**Proposed correction.** Save/restore the prior armed triple (or a
depth counter) at arm/disarm, or assert `!interrupts_enabled()` (and a
not-in-IRQ marker) at arm. **Confidence:** medium-high -- the gap is concrete,
reachability conditioned on caller context.

## F-VS-6 -- n: `remove_free`/`print_stats` walk the intrusive free lists with no hop bound -- a cyclic list wedges the allocator

**Site:** `kernel/src/mm/pmm.rs:698` (`remove_free`: `while current != 0` --
reads `next` from each free block's first qword via `phys_to_ptr`; no hop
counter), `print_stats` same shape; contrast `free_list_contains` (:636) and
`verify_reservations` which *are* hop-bounded.

**Failure sequence.** A stray kernel write into a free frame's first 8 bytes
(the intrusive-header corruption surface -- the bitmap detector does not cover
the list links) can turn an order list cyclic. `remove_free` then walks it
forever inside the `PMM.lock()` hold -> every allocator user spins ->
whole-kernel wedge, no diagnostic.

**Conditioned impact.** Corruption precondition -- but the defensive asymmetry
is real: the diagnostic paths bound their walks, the mutation path doesn't.

**Proposed correction.** Hop-bound `remove_free` (list length <=
`free_frames` snapshot, or an explicit per-list count) and refuse/abort on
overflow. **Confidence:** high on mechanism.

## F-VS-7 -- n: unmap paths never reclaim intermediate page tables -- kernel memory grows monotonically inside a live VSpace

**Sites:** `kernel/src/mm/vmm.rs:1248` (`unmap_page_no_flush` clears only the
leaf PTE -- the PT/PD/PDPT frames stay linked), `destroy_vspace` (the only
table-reclaim path, :2445).

**Failure sequence.** A user VSpace's page tables are charged to the VSpace,
not to a frame record: `SYS_FRAME_MAP`/`UNMAP` churn across *distinct* VA
regions allocates a new PT per fresh 512-page span and never releases it until
VSpace death. Mapping then unmapping over a wide user-space footprint retains
up to ~2 MiB of kernel table frames per pass -- reclaimable only at destroy --
kernel-memory amplification reachable from ring 3, bounded by
mapping-record caps per frame but not by the *table* side.

**Conditioned impact.** Availability-pressure only; each live VSpace's worst
case is the user-space span's full table footprint (~4 KiB per 2 MiB mapped
window). No correctness violation.

**Proposed correction.** Reclaim an intermediate table on the unmap path when
it becomes empty (count or scan 512 entries under the same edit hold), or cap
per-VSpace table frames at the door. **Confidence:** high on mechanism; the
churn bound is the honest cap.

## F-VS-8 -- n: stale-sweep arm writes the slot before `PENDING_STALE_COUNT`, and the 8-slot ring wrap overwrites a live armed slot

**Sites:** `kernel/src/mm/tlb.rs:428-432` (`arm_stale_sweep`:
`PENDING_STALE_SWEEPS[slot].store(...)` then `PENDING_STALE_COUNT.fetch_add` --
reversed order), `stale_sweep_pending_for` (:414) consults `COUNT==0` first.

**Failure sequence (a).** Arm -> store slot -> (interleave) -> `fetch_add`. A
dispatch-path `stale_sweep_pending_for` in the gap reads `COUNT==0`, returns
`false` without scanning slots -- the just-armed mark is missed; the force-flush
the pending bit exists to trigger does not happen for that dispatch. (b) The
cursor is `fetch_add % 8`: eight sweeps armed before a drain wrap the ring and
overwrite a still-armed slot (bit-0 set, unread) -- the sweep's mark and its
count never reach `drain_stale_sweeps`; the armed root's threads are never
stale-marked.

**Conditioned impact.** Both windows are narrow and the consequence is
conservative-direction (a missed extra CR3 reload, never a proven-stale
translation kept live -- the acknowledged shootdown itself already ran).
Adjacent to F-TLB-7 (sweep latency), which did not name the arm ordering or
ring wrap.

**Proposed correction.** `fetch_add` the count *before* the slot store (or
gate the consult on the armed bit, not the count); fail the arm loudly or
expand the ring if wrap is observed. **Confidence:** high on mechanism.

## F-VS-9 -- n: `validate_user_window` prints a locked serial line per unmapped/insufficient page -- ring3-triggerable amplification

**Site:** `kernel/src/mm/usercopy.rs:325-340` (`[DEBUG USERCOPY] Translation
failed` + `Supervisor-only or read-only leaf` -- both under the serial lock,
inside the per-page loop).

**Failure sequence.** A user thread issuing syscalls with deliberately bad
pointers runs this once per page of the supplied range -- a 1 GiB bad window is
~262K locked `serial_println!` calls inside one syscall, serializing every
other CPU's diagnostics on the same lock.

**Conditioned impact.** DoS amplification on a debug/diagnostic channel only;
bounded by the window length and the syscall's own page walk.

**Proposed correction.** Print once per call (first failing page) or rate-
limit. **Confidence:** high.

## F-VS-10 -- n: the F-20-10 allocated-frame detector is designed-off above a 4 GiB managed span

**Site:** `kernel/src/mm/pmm.rs:824-848` (`finalize_detector`: the bitmap
carve needs `order` sized to `pages`; `if order >= MAX_ORDER {
detector_disabled = true }` -- `MAX_ORDER=11` caps the bitmap at 1,024 pages ->
4 GiB of *span*, not size).

**Failure sequence.** `span = span_end - span_base` is the managed *physical
range* (RAM top - bottom). Any machine whose managed span exceeds 4 GiB --
i.e. most real hardware -- carves `order >= 11` -> `detector_disabled` -> every
subsequent `free` runs degraded mode (`free_list_contains` O(list) double-free
check + `parked_frees` accumulation instead of bitmap bookkeeping). The
detector lane's evidence class is absent precisely on the systems it was built
for.

**Conditioned impact.** Detection gap + O(list) cost per free, never a wrong
free accepted -- degraded mode is explicit in code and docs.

**Proposed correction.** Cap the bitmap by *populated* pages (not span), or
shard the bitmap per managed segment. **Confidence:** high.

---

## Coverage / limitations

| Covered end-to-end | Covered partially | Not covered |
| ---- | ---- | ---- |
| `mm/vmm.rs` (3,005) -- walk/install/unmap/reprotect, journals, registry, destroy/reclaim, shootdown plumbing | `mm/mod.rs` (508) -- MMIO flag helpers + teardown head only | IOMMU VT-d table writes (`iommu/**`) -- device-side mappings out of scope |
| `mm/pmm.rs` (1,246) -- buddy, detector, reservations | `cap/space.rs` (17,580) -- frame-object + unmap/protect/free sweeps in 8 windows only | Revoke-walk internals (prior lane) |
| `mm/tlb.rs` (1,231) + protocol + targets | `syscall/mod.rs` -- doors only | `sched/scheduler.rs` beyond publish/provision sites |
| `mm/usercopy.rs` (365) + `user_range.rs` (24) | `pci/ecam.rs` -- `map_ecam_page` only | VMX/SVM guest physical paths |
| `mm/frame.rs` (150) + `address.rs` (385) | | |

Limitations: static review only -- no dynamic repro; severity conditions are
stated per-finding. The `destroy_vspace` order and the TLB publish/pending
invariants were verified against the visible call-graph, not proven
exhaustively.

## Recommended fix order

1. **F-VS-1** -- kernel-half divergence: the only defect here that can take
   the kernel down from inside a syscall; also silently breaks every future
   caller of `map_mmio_region`/`map_ecam_page`.
2. **F-VS-2** -- return `phys` on `ShootdownFailed` and route every `let _ =`
   site through `mark_mapping_pending` + `retry_vspace_shootdown`; small, and
   it closes the silent-teardown surface.
3. **F-VS-3** -- refuse `Destroyed` (require `NeverRegistered`) in
   `reclaim_unregistered_vspace`; one-line guard fix for a latent
   double-issue.
4. **F-VS-4** -- record/verify block order in the detector bitmap.
5. **F-VS-5** -- save/restore or gate the armed usercopy window.
6. F-VS-6..10 (n) -- hop-bound `remove_free`, table reclaim on unmap,
   stale-sweep arm ordering, per-call (not per-page) usercopy diagnostics,
   detector span fix.

## Honest negatives (verified good)

- **VSpace lifecycle bookkeeping** -- `register_vspace_record`'s tombstone
  `g >= generation` refusal + `destroy_vspace`'s incarnation re-validation +
  `vspace_recorded_live` ACTIVE|PENDING union consult + `bind_pending`
  bridge are correctly ordered; a stale root id cannot resurrect a live
  mapping (`vmm.rs:2345, 2515, 2590-2620`).
- **Phys-match conditional unmap** (`unmap_page_expect`, `vmm.rs:1318+`)
  holds verify+clear inside one edit hold -- no check-then-clear TOCTOU
  (F-MEM-1-1 contract observed).
- **Install rollback** (`rollback_install`/`rollback_mmio_installs`,
  `vmm.rs` journal paths) restores leaves before unlinking tables, deepest-
  first -- partial installs unwind correctly.
- **W^X panic is not door-reachable**: `decode_frame_page_flags` +
  `FRAME_MAP_EXEC` refusal (`syscall/mod.rs:4372-4384`) prevent WRITABLE&&
  !NO_EXECUTE from reaching `map_page`'s panic site from ring 3.
- **GLOBAL-bit PTEs are never installed** (`GLOBAL` const exists at
  `vmm.rs:51` but is never set on a leaf) -- CR3-reload flushes cover every
  real mapping.
- **shootdown targeting** (`cr3_shootdown_targets`,
  `tlb_targets.rs:28`) covers ACTIVE|PENDING|initiator -- the only missed-CPU
  class is a not-yet-published CR3 install, which carries no stale entries.
- **`validate_user_bounds`** (`user_range.rs`) refuses non-canonical and
  kernel-range windows including `ptr+len` overflow; `len==0` is an explicit
  Ok.
- **`copy_to_user_in_vspace`** holds `PAGE_TABLE_EDIT_LOCK` across the
  registration consult + leaf U/S walk + write -- no check-then-write gap.
- **`destroy_vspace`** frees leaf frames deepest-first and the PML4 last;
  `cap_owns_phys` consultation is under the same `CAP_SPACE` hold; telemetry
  VA skip is deliberate.
- **PMM reservations/order bookkeeping** (`verify_reservations`,
  `free_list_contains`) are hop-bounded; the `F-20-10` detector's
  `allocated`/`DoubleFree` checks are correct where it is enabled.

## Gates (record-only lane)

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<iso> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib r_audit_vspace_memory`
  (green pins + red-by-design `defect_*` pins per lane contract)
- `bash tools/check-abi-freeze.sh`
- `rustfmt --edition 2021` on `r_audit_vspace_memory.rs`
- US-ASCII on all added files
- verbatim tails in `kernel/logs/solo-integration/audit-vspace-memory.cmd.txt`
