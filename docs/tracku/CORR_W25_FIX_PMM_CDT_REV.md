# CORR-W25-FIX-PMM-CDT-REV -- corrective leg for rev-fix-pmm-cdt

Lane `corr-w25-fix-pmm-cdt-rev`, branch `corr/w25-fix-pmm-cdt-rev`,
PR base `wave1/integration`. Branched off the wave1/integration tip
`a4c1304d5` (which already carries the review merge -- PR #795,
`rev-fix-pmm-cdt`).

Review doc: `docs/tracku/AUDIT_FIX_PMM_CDT_REV.md` (verdict REVISE --
0c/0M/1m/1n). This lane heals F-PC-REV-1 and F-PC-REV-2 -- both open
production findings. Ledger rows in `docs/tracku/AUDIT_FINDINGS.md`
are updated in place (assignee `corr-w25-fix-pmm-cdt-rev`, status
stays OPEN for the integrator flip).

Corr pin module:
`kernel/tests/r01a-host/src/r_corr_w25_fix_pmm_cdt_rev.rs` (7 tests).
Sidecar: `kernel/logs/solo-integration/corr-fix-pmm-cdt-rev.cmd.txt`;
gate logs `kernel/logs/corr-fix-pmm-cdt-rev/`.

## F-PC-REV-1 (m) -- the degraded free() oracle was a point query

The `cover[ci].2 == 0` arm and the `cover_index -> None` arm of
`free()` both ran `free_list_contains(addr)` -- a point query on the
freed block's BASE page. Interior-page frees of live allocations,
wrong-order frees at a live base, and coverage-boundary straddlers
inside one managed segment were accepted, pushed, and reissued by
`allocate()` -- the F-PC-1 aliasing class surviving behind the weaker
degraded oracle.

Heal: the degraded oracle is now extent-wide AND order-proving.

- `free_list_contains_extent(addr, size)` -- the whole extent must
  sit inside ONE listed free block (same hop-bounded walk, fails
  closed on a wrapped end). A contained extent is the exact
  double-free shape; a straddler or partial-overlap extent can no
  longer pass on a base-page hit.
- `free_list_overlaps(addr, size)` -- any partial overlap with ANY
  listed free block is a partially-already-freed extent, refused with
  `DoubleFree` exactly as the nibble oracle's free-marked frame
  refuses.
- `degraded_orders` -- a bounded (256-entry) record of `(base,
  order)` for each live allocation in degraded context (uncovered
  segment or outside coverage entirely), populated by
  `degraded_mark_alloc` at the `allocate_with_color` callsite and
  cleared by `degraded_unmark` on a successful free. Recording is
  gated on a decided detector state (`alloc_map != 0 ||
  detector_disabled`), so pre-finalize allocations keep the nibble
  oracle's `ORDER_UNKNOWN_NIBBLE` posture and never consume rows.
- `degraded_free_gate(addr, order)` -- consulted after the
  base-page/extent checks miss: partial overlap is `DoubleFree`;
  a recorded base+order accepts; a recorded extent disagreed on
  base (interior-page free) or order (wrong-order free) is
  `OrderMismatch`; an unrecorded extent parks (`Parked`, named +
  counted on `parked_frees`, bounded leak), never a silent push.

Why option (b) over (a): the mission's own invariant -- "the degraded
arm must never silently push an extent overlapping a live allocation
or an existing free block" -- cannot be met by overlap checks alone.
The free lists only know what is FREE; a live allocation leaves no
free-list evidence, so option (a) would still accept interior-page
and wrong-order frees whose extents overlap only live frames. The
recorded order is the smallest mechanism that gives the degraded arm
the nibble oracle's disagreement power (`recorded_order` in the
covered arm does exactly this), with `Parked` as the honest bound for
what the record cannot prove.

Also healed as a consequence: `detector_disabled` frees (managed-list
overflow or `carved == 0`) now get the same order verification --
the degraded-mode leak shrinks from "any managed non-free extent is
pushable" to "only a proven-recorded extent is pushable, the rest
parks".

Pinned by `corr_rev1_extent_oracle_walks` and
`corr_rev1_degraded_arms_gate_and_record`; the review pin's
`defect_m_pc_rev1_uncovered_walk_is_base_only` is green at the lane
head.

## F-PC-REV-2 (n) -- dma_domain_map committed the row before the retain

`dma_domain_map` pushed the `DmaMapping` row and flipped the domain
lifecycle to Active BEFORE the fallible `frame_object_mut` retain --
a frame-miss Err stranded a committed row: wedged IOVA, later
dec of a never-retained frame, spurious floor diagnostic.

Heal: retain-before-commit via a two-phase split (the domain borrow
and the frame borrow cannot coexist under one `&mut self`):

1. Phase 1 (domain borrow): lifecycle check, the F-IOMMU-1-3
   bound-domain refusal, `claim_binding` capture, the IOVA overlap
   sweep, and the capacity check -- every fallible domain check.
2. Retain: `frame_object_mut` + `dma_ref_count` `saturating_add(1)`
   BEFORE any row exists.
3. Phase 3 (re-acquired domain borrow): the row commit, the
   lifecycle edge, the claim-activation mark. The post-retain Err
   arms (domain re-resolve miss, late `is_full`, push failure) are
   unreachable in practice -- `&mut self` admits no interleaving
   mutation -- but each unwinds the increment through the floored
   `Self::dma_ref_dec(frame, "dma_domain_map_retain_unwind")` so no
   phantom reference strands either.

Pinned by `corr_rev2_retain_before_row`; the review pin's
`defect_n_pc_rev2_map_row_before_retain` is green at the lane head.

## Surfaces

- Production: `kernel/src/mm/pmm.rs`, `kernel/src/cap/space.rs`
  (the granted two-file heal).
- Records: ledger assignee cells in place (F-PC-REV-1/2 stay OPEN);
  review doc addendum appended (original findings verbatim);
  TRACK-U `| corr-fix-pmm-cdt-rev |` END row pair-adjacent after
  `| rev-fix-pmm-cdt |`; lib.rs sorted MODS seat
  (`r_corr_w25_fix_irq_ipi_rev` < `r_corr_w25_fix_pmm_cdt_rev` <
  `r_corr_w25_fix_tlb_rev`) + pair-adjacent ROWS + END decl with the
  successor_admits hatch; .gitignore negations (brace + unbraced
  twins + sidecar line); evidence `kernel/logs/corr-fix-pmm-cdt-rev/`;
  sidecar `kernel/logs/solo-integration/corr-fix-pmm-cdt-rev.cmd.txt`.
- Frozen surfaces: zero edits to `r_rev_fix_pmm_cdt.rs`,
  `r_rev_w25_audit_pmm_cdt.rs`, `r_audit_pmm_cdt.rs`, and
  `r_fix_w25_pmm_cdt.rs` inside the frozen `LANE_FORK..LANE_HEAD`
  window; the sanctioned census re-aim on the rev pin rides the
  tagged freeze commit outside the window.

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
CARGO_TARGET_DIR=<iso> cargo test --manifest-path
<wt>/kernel/tests/r01a-host/Cargo.toml --lib
r_corr_w25_fix_pmm_cdt_rev` (own pins) + `--lib r_rev_fix_pmm_cdt`
(both defect pins flip green) + `cargo check -p veridian-kernel
--target x86_64-unknown-none` + `bash tools/check-abi-freeze.sh` +
rustfmt own file + US-ASCII -- verbatim tails in the sidecar.
