# CORR lane: SharedFrame DMA-bind corrective (rev-w3-sharedframe-dma-bind)

Lane `corr/w3-sharedframe-dma-bind`, base `rev/w3-sharedframe-dma-bind`
(review tip `939cd1cc`), PR into `wave1/integration`. Closes the four
findings of `docs/reviews/REVIEW_W3_SHAREDFRAME_DMA_BIND.md`
(**REVISE — 0c/0M/1m/3n**) on `kernel/src/cap/space.rs` only — no ABI
drift, no other production file.

## What landed

- **F-W3SFDB-1 (medium)** — the bound install in `sharedframe_map`
  planted `DmaMapping { perms: DMA_PERM_READ | DMA_PERM_WRITE }`
  unconditionally: a `map_flags = 0` (non-writable) install — admitted
  on a READ-held window cap — minted a device-WRITABLE claim row on
  the domain ledger, rights the installer never presented. The native
  `dma_domain_map` door gates `perms ⊆ frame_cap.rights` explicitly;
  the bound path consulted neither source of rights. The plant now
  translates the install's effective rights exactly like the native
  door: `DMA_PERM_READ` always, `DMA_PERM_WRITE` only when
  `map_flags & FRAME_MAP_WRITE` is set (space.rs:7313-7316). Since the
  door already refuses `FRAME_MAP_WRITE` without sf-cap WRITE, the
  planted row can never exceed the presented authority — a read-only
  install mints a READ-only row, a writable install mints R|W.
- **F-W3SFDB-2 (nit)** — the bound plant never advanced
  `domain.lifecycle` `Created → Active`: a domain whose only rows came
  from bound-window installs reported `Created` ("no mapping or device
  attached yet") forever with a non-empty ledger. The first committed
  claim row now bumps the lifecycle (space.rs:7335-7337), the same
  edge `dma_domain_map` fires at :4881-4883.
- **F-W3SFDB-3 (nit)** — the bound plant skipped the R0.8 §4 claim
  edge: `dma_domain_map` captures `domain.claim_binding` and calls
  `ownership::mark_claim_active` on commit (a successful map is
  delivered-cap use), but the bound path never consulted
  `claim_binding`, so a claim-bound domain whose first real DMA claim
  was a bound-window install left its claim at `Bound` forever. The
  plant now captures `claim_binding` while it holds the domain
  (space.rs:7338) and marks the claim active after the row +
  `dma_ref_count` commit (:7363-7365) — the native door's
  mark-after-commit placement.
- **F-W3SFDB-4 (nit)** — `frame.dma_ref_count += 1` was a bare add
  where both sibling bump sites (`dma_domain_map` :4889, the gmem DMA
  path) use `checked_add(1).unwrap_or(u32::MAX)`. The bound plant now
  shares the overflow discipline (space.rs:7359).

## Verification

The four expected-red defect pins in
`kernel/tests/r01a-host/src/r_rev_w3_sharedframe_dma_bind.rs`
(`defect_m_w3sfdb1_readonly_install_plants_write`,
`defect_n_w3sfdb2_lifecycle_stuck_created`,
`defect_n_w3sfdb3_claim_edge_not_marked`,
`defect_n_w3sfdb4_unchecked_refcount_add`) go green on this head — the
fixes match the fixed shapes the review pinned.

Corr pins at
`kernel/tests/r01a-host/src/r_corr_w3_sharedframe_dma_bind.rs`
(7 tests): `f1_plant_translates_map_flags` (source shape — the WRITE
bit derives from `map_flags` and the unconditional `R|W` literal is
gone; the sf-cap WRITE gate still precedes the plant),
`f1_bound_install_perms_follow_rights` (runtime, both directions —
`map_flags = 0` plants a READ-only row, `FRAME_MAP_WRITE` plants R|W),
`f2_bound_install_advances_lifecycle` (runtime — a bound-only domain
reports `Active` after its first install),
`f3_claim_edge_fires_on_commit` (capture → push → mark order, and the
native door's own edge intact),
`f4_refcount_bump_is_checked` (checked_add spelling, no bare `+=` in
the body), `review_addendum_records_closure`, and
`evidence_and_bookkeeping` (END ledger row, MODS/ROWS/END lib.rs
admissions, sidecar fields, TRACK-U census 462).

The impl lane's own `bound_install_plants_domain_record` pin asserted
the defect (`perms == R|W` on a `map_flags = 0` install) — its needle
is re-aimed to the translated READ-only truth with a
`Re-aim (corr-w3-sharedframe-dma-bind)` marker; the writable-install
R|W row is covered by the corr pin.

## Evidence shape

host-model only — no hardware/TCG claim. The corrected plant runs the
same code paths on metal; the TCG/QEMU legs remain future lanes.
Gates: host r01a suite, `bash tools/check-abi-freeze.sh` (frozen
surface identical — the A-D1-3 ABI is unchanged; no §8 amendment
needed, no manifest rebake), and
`cargo check -p veridian-kernel --target x86_64-unknown-none` —
verbatim tails in
`kernel/logs/solo-integration/corr-w3-sharedframe-dma-bind.cmd.txt`.

Census cells re-derived at this head's truth, `Re-aim
(corr-w3-sharedframe-dma-bind)` marked: TRACK-U `| ` rows 461→462,
kernel/src LoC 152_589→152_619, space.rs per-file cells
12_369→12_399.
