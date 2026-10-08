# W25-DMA-ATOMICITY: the audit-dma-1 atomicity class, implemented in kernel/src

Base: `639cc995c` (`origin/wave1/integration` tip at branch, carries the
w25-iommu2-fixes union + the F-IOMMU-2 close). Branch:
`fix/w25-dma-atomicity`. Lane A of the F-DMA series; lane B
(F-DMA-2 exact-match gate / F-DMA-5 rollback linkage / F-DMA-6
record_window contract) is a sibling session's scope and is not
implemented here.

The audit-dma-1 review confirmed six findings line-by-line at the
dispatch tip; the parent grouped 1+3+4 as one class -- a failed
hardware leg must never leave the IOMMU translation and the
bookkeeping disagree (a live leaf with no ledger record, a dead leaf
with a live one, or a wedged release path stranding positive
retention). This lane implements exactly that class in kernel/src
under the dispatch grant (the ext-smp / w25-ept-fixes /
w25-iommu2-fixes precedent). Nothing else under `kernel/src` is
touched.

## F-DMA-1 -- `map_iova` non-transactional (fixed)

The `iommu-program` arm of `map_iova` (`kernel/src/iommu/mod.rs`)
installed the SLPT range then propagated `flush_domain`'s error
BEFORE the in-memory record push: a failed publish invalidate left a
live translation with no record while `SYS_VIRTIO_DMA_MAP`'s caller
unwound its frame retention -- a leaf no unmap/revoke/verify path
could ever see, pointing at freed frames. Both backends carried the
shape.

The leg is now transactional: `map_domain_range` and the publish
invalidate compose under one `and_then` per backend. On failure the
shared `unwind_installed_range` helper tears the whole install down
(leaf clear + fence + invalidate on the same backend; every residue
serial-logged, never a discarded result -- the F-IOMMU-REV-1-3 aw
resolve arm is handled identically). A clean unwind propagates the
original error verbatim; a dirty unwind (a remnant that could still
translate) retains the in-memory record -- the slot was pre-reserved
by the existing capacity pre-check -- so the ledger still names the
range and the drain path can retire it, then returns typed
`IommuError::TranslationResidue`. The defensive record-push failure
arm lands the same class: `CapacityFull` on a clean teardown,
`TranslationResidue` on residue.

Caller side (`dma_map_and_record`, `kernel/src/syscall/mod.rs`): the
retention release is gated on the error -- `TranslationResidue`
keeps the retention (the quarantined record names the range for a
later `SYS_VIRTIO_DMA_UNMAP`, which retires the frames by the
record's own hpa); every other error releases as before. The
record-window failure arm -- previously a `let _ =` on
`unmap_domain_iova` before an unconditional release -- now matches
the drain result: `Ok` releases, `Err` keeps record + retention
together (serial-logged). Releasing against a live record was the
same orphan class as the map arm.

`map_iommu_error`'s catch-all folds `TranslationResidue` into
`DmaDomainError::InvalidState`; the dry-run `map_iova` arm never
returns it. The other `map_domain_iova` callers
(SharedFrame install / sweep) treat non-permission errors
fail-closed already; a quarantined record drains through their
existing `unmap_domain_iova` calls.

## F-DMA-3 -- SYS_VIRTIO_DMA_UNMAP second invalidation wedge (fixed)

After `unmap_domain_iova` retired the leaf + record, the epilogue
ran a redundant `flush_iotlb_domain` whose error returned EARLY --
before `dma_release_phys_range` and `clear_window_on_unmap` could
run. A transient invalidate failure left the translation dead and
the record consumed while the frame retention and the window record
stayed positive forever -- no path back.

The redundant invalidate is now `if let Err(err)` + serial-log
(residue recorded, never discarded) and the two bookkeeping halves
always run: the release gates on `removed` exactly as before
(F-39-2-A) and the window clear is unconditional in the domain arm.

## F-DMA-4 -- discarded hardware drain on record retire (fixed)

Two sites in `kernel/src/cap/space.rs` carried the shape:

- `dma_domain_unmap`: `domain.mappings.remove(idx)` ran first, both
  hardware unmaps' results were discarded under `let _ =`, and
  `dma_ref_count` decremented -- a failed drain left a possibly-live
  translation beside a dead record and a released retention.
- `drop_shared_dma_record` (the A-D1-3 drop helper): identical
  shape on the SharedFrame install-drop path, `void`-returning.

Both sites now drain BEFORE retiring. `dma_domain_unmap` propagates
real drain errors through `map_iommu_error` (the record + the
retention stay alive and the next call retries the drain on the
intact row); the drop helper keeps the whole row on a drain failure
(serial-logged residue; a later `dma_domain_unmap` or drop pass
retries). The dry-run refusals still absorb --
`UnsupportedMapping`/`DomainNotFound` name the absence of hardware
work (no program leg, probe-only or unknown domain), never a failed
drain. `map_iommu_error` widened from `any(test, iommu-program)` to
`any(test, iommu)` so the fold sits under the wider caller gate.

Adjacent `let _ =` sites reviewed and left: the install-leg
half-planted drains (:8499/:8573/:8642 region) and the
drain-then-replant sites (:9957/:11009) discard the result but a
failed `unmap_domain_iova` keeps the ledger record -- the ledger
still names the residue, and the replant leg's `AlreadyMapped`
overlap refusal fails closed. Not the retire-then-discard class.

## Scope

`kernel/src` bytes limited to `iommu/mod.rs` (variant + transactional
leg + `unwind_installed_range`), `syscall/mod.rs` (caller residue
gate + record-window drain gate + redundant-invalidate wedge),
`cap/space.rs` (both drain-then-retire sites + the widened error
fold) -- pinned by
`r_w25_dma_atomicity::scope_kernel_src_limited_to_proven_sites`.
Everything else is records/test-domain: the pin file, lib.rs x3
admits, TRACK-U +1 END row, this doc, the sidecar, gate logs,
`.gitignore` +2 negations.

## Pins

`kernel/tests/r01a-host/src/r_w25_dma_atomicity.rs` --
`defect_f_dma_1_map_leg_is_transactional` +
`defect_f_dma_1_caller_retention_gates_on_residue` +
`defect_f_dma_3_redundant_flush_cannot_wedge` +
`defect_f_dma_4_drain_before_record_retire` (fixed-state flat
needles + in-fn ordering), `positive_iommu_products_unchanged` (the
extracted production products do not move -- the rework is control
flow around calls the BFS corpus does not name), scope guard, lane
bookkeeping.

## Sidecar / gates

`kernel/logs/solo-integration/w25-dma-atomicity.cmd.txt` carries the
verbatim gate tails; logs under `kernel/logs/w25-dma-atomicity/`
(products, paired base/head suites + FAILED comm diff, abi-freeze,
featured build, vmm check, own-pins re-run).

## Collateral

10 stale pins that asserted the pre-fix structure were re-aimed
in-lane to the new truth (r25_13b, r41_corr, r_class_audit1,
r_iommu_audit1, r_iommu_corr, r_iommu_r1_corr, r_iommu_rev1 x2,
r_rev_w3_sharedframe_dma_bind, r_rev_w6_dma_bind_perms). 50 scope
pins of OTHER lanes trip on the kernel/src bytes in this lane's
diff window -- the documented integrator-owned collateral class
(COLLATERAL EXPECTED-RED in the sidecar), not structural
regressions. The ABI freeze required a section 13 amendment for
the `SYS_VIRTIO_DMA_UNMAP` dispatch body-sha drift (zero wire
drift; gated manifest rebake carried).
