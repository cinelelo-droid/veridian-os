# DMA-RECORD-FIX: the external F-DMA record-keeping findings, implemented in kernel/src

Base: `9dbfa5809` (`origin/wave1/integration` tip at branch).
Branch: `fix/w25-dma-record`. Sibling lane: `fix/w25-dma-atomicity`
carries F-DMA-1/3/4 (the map-side transactional findings); this lane
carries the record/bookkeeping half -- F-DMA-2, F-DMA-5, F-DMA-6.

## F-DMA-2 (P1) -- `unmap_iova` erased before consulting the record (fixed)

`IommuManager::unmap_iova` (`kernel/src/iommu/mod.rs`,
`#[cfg(feature = "iommu-program")]` arm) cleared the requested
interval's second-level leaves and flushed BEFORE looking up
`domain.mappings`, and the lookup only ran afterward on an exact
`(iova, len)` match -- `Ok(None)` when nothing matched. Consequence:
a partial unmap (say the first 4 KiB of an 8 KiB record) deleted live
translations while the record stayed whole -- translations gone, the
door still owning them, the record-keyed frame-retention epilogue
unreachable.

Fix: the exact-match consult is now the first thing after the state
gate -- before `domain_table_backend`, `ensure_domain_root`, the
backend clear, and the flush. A nonexistent or partial interval
returns `Ok(None)` with zero hardware side effects (an unmap of a
never-recorded range can no longer mint a root table page either).
A hit clears + flushes exactly as before and retires the record at
the index the consult reserved (the manager lock is held for the
whole call, so the position cannot drift). `unmap_domain_iova`'s
`Ok(None)`-means-nothing-retired contract and the door's
record-keyed `dma_release_phys_range` epilogue are unchanged.

## F-DMA-5 (P2) -- SLPT rollback leaked minted intermediate tables (fixed)

`slpt_leaf` (`kernel/src/iommu/intel_vtd.rs`) mints intermediate
table pages progressively while walking to the leaf; when a later
allocation in `map_domain_range` failed, the rollback cleared the
installed leaf prefix via `unmap_domain_range` but nothing freed the
tables the aborted attempt minted -- empty table pages accumulated
per failure.

Fix: the mint journal rides the existing `PreparedTablePage` records
-- each record gained a `parent_slot: usize`, stamped by `slpt_leaf`
at mint time, and `map_domain_range` snapshots
`journal_start = manager.table_pages.len()` so its failure arm owns
exactly the records this attempt minted. The arm -- after the
existing leaf-prefix clear and before the ordering fence +
invalidate -- walks that suffix in reverse and, for each all-zero
table, clears the parent slot and calls the new
`IommuManager::free_table_page` (drops the `table_pages` record,
returns the frame to the buddy PMM). A journaled table carrying a
live sibling branch is non-empty and stays (its ancestors stay too).
Free failures are residue-logged and counted like every other unwind
residue; the primary error propagates verbatim.

Shape note: the journal cannot travel as a parameter -- the
ext-iommu-dma extraction harness splices `map_domain_page` verbatim
and stubs `slpt_leaf` at its frozen arity, so any new parameter in
either signature fails the production-executed build. The stamped
record keeps both signatures byte-stable and the `MAX_TABLE_PAGES`
ceiling already bounds the journal.

## F-DMA-6 (P2, contract decision) -- one live window per device (fixed)

`record_window` (`kernel/src/virtio/handoff.rs`) was
`entry.window.get_or_insert(window); Ok(())` -- a second
`SYS_VIRTIO_DMA_MAP` on the same device installed a fresh IOMMU
translation while the recorded window (the verification read's whole
authority, and the range `clear_window_on_unmap` keys the retire to)
still named the first. Contract decision: **one live window per
device** -- the first-window-wins lifecycle the class-audit lanes
already sanctioned (`get_or_insert` keeps the first record, and
`SYS_VIRTIO_DMA_UNMAP`'s `clear_window_on_unmap` is the only retire).
So a second registration is now refused BEFORE any retention or
translation install: `dma_map_and_record`
(`kernel/src/syscall/mod.rs`) reads `e.window.is_some()` inside the
same `with_entry` hold as the domain+bdf stamp and refuses
(`u64::MAX`) when a window is live, ahead of `dma_retain_phys_range`
and `map_domain_iova`. `record_window` itself now answers the typed
`HandoffError::WindowConflict` on a different live window
(defense-in-depth under the pre-check; the identical triple is the
idempotent re-record, and the `get_or_insert` write path is
byte-identical). `DmaWindow` gains `PartialEq, Eq` for the equality
arm. A device maps again only after its unmap retires the record.

## Evidence ceiling (honest bound)

Every corrected leg is `#[cfg(feature = "iommu-program")]` -- the
hardware legs do not compile on host, so per the phase convention the
r01a-host pins assert the fixed sequencing on source
(`read_anchor`/sliced fn bodies), the mounted `iommu/mod.rs` keeps the
dry-run arm compiling, and the full crate compiles under
`cargo check -p veridian-kernel --features pci-program`. No TCG leg
is in this lane's grant; the w1-dma-unmap-tcg lane already owns the
live TCG unmap->reclaim evidence shape. Paired base-vs-head r01a-host
suite logs and the FAILED comm live in `kernel/logs/fix-w25-dma-record/`;
the sidecar is
`kernel/logs/solo-integration/fix-w25-dma-record.cmd.txt`.

## Discipline kept

- kernel/src delta limited to the four defect sites (iommu/mod.rs,
  iommu/intel_vtd.rs, virtio/handoff.rs, syscall/mod.rs) -- pinned by
  `r_fix_w25_dma_record::fix_scope_defect_sites_only`.
- Sibling-lane scope (F-DMA-1/3/4: `map_iova` transactionality, the
  `SYS_VIRTIO_DMA_UNMAP` second-invalidation refcount, cap/space.rs
  error discards) untouched.
- No ABI/syscall-surface change: same nr, same args, same success
  encodings; refusals carry the door's existing `u64::MAX` shape and
  the manager's existing `Ok(None)`/`Err(..)` shapes.
- US-ASCII on every authored surface.
