# CORR lane: SharedFrame 2 MiB corrective (rev-w3-sharedframe-2mib)

Lane `corr/w3-sharedframe-2mib`, base `rev/w3-sharedframe-2mib` (review
tip `3934947f`), PR into `wave1/integration`. Closes the three findings
of `docs/reviews/REVIEW_W3_SHAREDFRAME_2MIB.md` (**REVISE —
0c/0M/1m/2n**): one production fix in `kernel/src/mm/vmm.rs`, one doc
re-aim and one fixture fix in `kernel/src/cap/space.rs`, plus the
host-model mirror in `kernel/tests/r01a-host/src/lib.rs`. No ABI drift —
flag state unchanged (A-D1-2 only); the manifest is not rebaked.

## What landed

- **F-W3SF2M-REV-1 (medium)** — `map_page_no_flush`'s `pte_huge` arm no
  longer silently splits a *user-half* PD-PS leaf. A 4 KiB install whose
  vaddr lands interior to a present huge leaf now returns
  `Err("2 MiB region already mapped")` before the walk allocates or
  rewrites anything (`kernel/src/mm/vmm.rs`, inside the
  `pte_present(pd.entries[pd_idx]) && pte_huge(...)` arm, gated on
  `virt.pml4_index() < 256`).

  Why this boundary: every record-keyed leaf lives in the user half —
  SharedFrame `SHAREDFRAME_MAP_HUGE` installs and `SYS_VSPACE_MAP_FRAME`
  2 MiB installs are all user mappings (the F-LO-1-1 belt already
  refuses USER pages at pml4 ≥ 256), and `FrameMapping`/`SharedInstall`
  records claim ONE leaf; a silent split there desynchronizes the
  record set (sweep clears one PTE, up to 511 stale interior
  translations survive onto freed phys — UAF-class). Kernel-half
  PD-PS leaves are a different class entirely: `map_mmio_region`'s
  direct-map aliases (LAPIC/IOAPIC/HPET/framebuffer/ECAM/IOMMU
  register windows) deliberately split huge direct-map coverage and
  carry no records — the split there is load-bearing and preserved.

  The same arm also closes the preexisting `SYS_VSPACE_MAP_FRAME`
  2 MiB instance the review flagged — the refusal consults the leaf,
  not the door, so every non-CAP_SPACE 4 KiB door (MAP_ANON's
  unsynchronized translate consult, TCB_CONFIGURE's consult-free stack
  map) and every CAP_SPACE door alike is defended. **No carried
  residual.**

  Host model: `map_page` in the r01a-host model mirrors the refusal —
  a user-half install (`(virt >> 39) & 0x1FF < 256`) interior to a
  `HUGE_TRANSLATIONS` leaf returns `Err` instead of coexisting; the
  kernel-half interior install still lands, matching production's
  preserved split observably (translate answers the interior phys).

- **F-W3SF2M-REV-2 (nit)** — the doc comment above
  `sharedframe_map` (`space.rs`) no longer claims 2 MiB-backed
  intervals are "outside this slice — refuse". It now names the real
  contract: the default leg takes a live 4 KiB frame; A-D1-2's
  `SHAREDFRAME_MAP_HUGE` leg takes a live 2 MiB frame whose whole
  512-page extent resolves contiguously through the bound gmem's
  non-UC interval table inside the window. UC/IoMem intervals still
  refuse.

- **F-W3SF2M-REV-3 (nit)** — `test_create_frame_2m` draws phys bases
  from `0x2_0000_0000 + slot·2 MiB`, disjoint from
  `test_create_frame`'s `0x1_0000_0000 + slot·4 KiB` — fixtures can no
  longer mint PMM-impossible overlapping frames. The `F2M_PHYS_*`
  constants in `r_w3_sharedframe_2mib.rs` and `r_rev_w3_sharedframe_2mib.rs`
  re-aimed to the new base (marked `Re-aim (corr-w3-sharedframe-2mib)`).

## Verification

The three expected-red defect pins in
`kernel/tests/r01a-host/src/r_rev_w3_sharedframe_2mib.rs` flip green on
this branch: `defect_m_w3sf2m_rev1_split_leaf_strands_interior`
(interior install refused → sweep leaves no interior translation),
`defect_n_w3sf2m_rev2_door_doc_stale` (dead sentence gone),
`defect_n_w3sf2m_rev3_fixture_phys_collision` (disjoint bases).

Own pin file `kernel/tests/r01a-host/src/r_corr_w3_sharedframe_2mib.rs`
(8 tests): source pins on the refusal arm's ordering (gate → refuse →
split preserved), a model-level re-run of the defect scenario asserting
the interior `map_page` now returns `Err`, kernel-half split parity,
doc + fixture pins, review addendum pin, census recount (kernel/src
152_373, `CapRights::ALL` 14, libveridian 1901, TRACK-U `| ` 462), and
bookkeeping.

## Census re-aims on this branch

- TRACK-U `| ` rows 461 → 462 (this lane's END row) — re-aimed across
  all 38 sibling assert sites including the cross-file needles in
  `r_rev_vfs_reap` and `r_rev_registry_2_r1`.
- kernel/src LoC 152_360 → 152_373 (+13: vmm.rs +11 refusal arm,
  space.rs +2 doc) — re-aimed across all 124 pin-file cells plus both
  `recount:kernel_loc` succ-table entries in lib.rs.
- `CapRights::ALL` 14, libveridian 1901 — unchanged.

## Gates

Host r01a suite, `bash tools/check-abi-freeze.sh`, and
`cargo check -p veridian-kernel --target x86_64-unknown-none` — verbatim
tails in `kernel/logs/solo-integration/corr-w3-sharedframe-2mib.cmd.txt`.
