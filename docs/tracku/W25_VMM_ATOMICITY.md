# w25-vmm-atomicity -- VSpace/memory install atomicity (F-VMM-1, F-VMM-2, F-VMM-4)

Kernel-src fix lane under the dispatch's audit grant (the
w25-inj-fixes / w25-enum6-fixes precedent). Branch
`fix/w25-vmm-atomicity`, PR base `wave1/integration`.

**DISCLOSURE** -- the lane brief file was absent on the box (the
same situation w25-enum6-fixes recorded). The contract was
reconstructed from `docs/tracku/AUDIT_FINDINGS.md`, which names
`w25-vmm-atomicity | IN-LANE` for exactly F-VMM-1, F-VMM-2, F-VMM-4
in `kernel/src/mm/vmm.rs`. F-VMM-3 and F-VMM-5 remain unassigned
"design work" per the ledger and are outside this lane.

## Findings and fixes

### F-VMM-1 (P1) -- overwrite rollback cleared the prior translation

`map_page_no_flush`'s final PTE write overwrote a present leaf with
no save; `map_page`'s shootdown-fail rollback called
`unmap_page_no_flush`, which *cleared* the slot instead of restoring
the prior translation. A refused `VA->A` -> `VA->B` replacement left
`VA` unmapped.

**Fix**: `map_page_install` (the install half, split out) records the
slot's prior value -- `journal.leaf(virt, pt.entries[pt_idx])` --
before the write. Every `Err`/shootdown-fail arm calls
`rollback_install`, which writes the journaled value back: an
overwritten leaf's prior translation returns, a fresh insert clears
(0), a split un-splits. `map_page` then invlpg's locally and re-runs
one acknowledged batched shootdown over the restored address so a
remote CPU that briefly cached the fresh entry drops it.

### F-VMM-2 (P2) -- intermediate table frames orphaned on mid-walk Err

PDPT/PD/PT frames were allocated and linked inline; a later
`alloc_zeroed_table` failure propagated `Err` and orphaned every
frame already published (no unwind).

**Fix**: `alloc_table_journaled` records each parent-slot publish
(parent frame, index, old entry, child frame) *before* the write --
journal exhaustion refuses before the slot is written and frees the
frame just taken. `rollback_install` walks the log last-to-first:
leaf restores first (their tables still linked), then created
tables detached in reverse creation order and freed to the PMM
(free failures logged, never silent). Every install path rides it:
`map_page_install` (freeing every `map_page_no_flush` caller's
mid-walk Err for all four callers -- iommu/amd_vi, iommu/intel_vtd,
pci/ecam, mm/mod), `map_page`, `map_huge_install`,
`map_gigantic_install`, and `map_mmio_region`.

### F-VMM-4 (P1) -- MMIO rollback never restored state, never invalidated remotes

`map_mmio_region` can split a covering 2 MiB direct-map leaf or
re-flag an existing leaf WB->NC|WT; `rollback_mmio_installs` only
unmapped new leaves with a local `invlpg` -- prior leaf values,
created tables, and remote CPUs that briefly cached a fresh entry
were all left behind.

**Fix**: the call journals under `MMIO_JOURNAL` (a static `Mutex`
over `InstallJournal<256, 4096>` -- KiB-scale virtio BARs are the
real traffic; the bound refuses with `install journal exhausted`).
The rollback now restores the journaled pre-call tree under VMM
(prior leaf values, un-split 2 MiB leaves, freed tables), still
`invlpg`'s every installed page locally, and then runs an
acknowledged `flush_kernel_mappings_batched` pass over the whole
rolled-back range in 32-page groups so remotes drop any
briefly-cached new translation. A rollback-shootdown failure logs
and degrades -- the caller's `Err` is what propagates; the software
tables already hold the restored state.

## Mechanics

- `InstallJournal<T, L>` -- `heapless::Vec` logs (no `alloc`; the
  kernel has no heap), `T` table records + `L` leaf records.
  `map_page`/`map_page_no_flush` use `<4, 1>`; huge/gigantic
  `<2, 0>`/`<1, 0>`; MMIO `<256, 4096>` under `MMIO_JOURNAL`.
- Lock order is unchanged: `MMIO_JOURNAL` -> `VMM` -> `PMM`
  (single-page paths hold `PAGE_TABLE_EDIT_LOCK` first, as before).
- Scope: `kernel/src` bytes limited to `mm/vmm.rs` -- pinned by
  `r_w25_vmm_atomicity::scope_kernel_src_limited_to_vmm`.

## Records

- Pin file: `kernel/tests/r01a-host/src/r_w25_vmm_atomicity.rs`
  (per-finding fixed-state flat needles + scope guard + bookkeeping).
- `lib.rs` x3: sorted MODS + sorted ROWS + END decl.
- TRACK-U `+1` END row `| w25-vmm-atomicity |`.
- `.gitignore` +2 negations for `kernel/logs/w25-vmm-atomicity/`.
- Sidecar: `kernel/logs/solo-integration/w25-vmm-atomicity.cmd.txt`.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo>
  cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo +nightly-2026-09-02 check -p veridian-kernel --features guest-apic-bus`
- `rustfmt --edition 2021 --check kernel/src/mm/vmm.rs
  kernel/tests/r01a-host/src/r_w25_vmm_atomicity.rs` + US-ASCII on
  authored surfaces.
