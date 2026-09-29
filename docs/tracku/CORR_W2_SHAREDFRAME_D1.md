# CORR lane: SharedFrame D-1 corrective (rev-w2-sharedframe-d1)

Lane `corr/w2-sharedframe-d1`, base `rev/w2-sharedframe-d1` (review tip
`04fadb6c`), PR into `wave1/integration`. Closes the three findings of
`docs/reviews/REVIEW-W2_SHAREDFRAME_D1.md` (**REVISE — 0c/0M/2m/1n**) on
`kernel/src/cap/space.rs` only — no ABI drift, no other production file.

## What landed

- **F-W2-sharedframe-d1-1 (minor)** — `sharedframe_derive` now gates the
  source `GuestMemory` cap on `cap_names_live_object(&gmem_cap)`
  immediately after `require_valid_cdt` (`space.rs:6949`). Previously the
  gate sequence stopped at `require_valid_cdt`, so a cap whose slot was
  recycled under it (object freed, generation bumped) slipped the door:
  the coverage loop consulted the *new* object's interval table while
  `SharedFrameObject::new` bound the cap's dead generation — a live cap
  on a permanently inert window that every `sharedframe_map` refused at
  `slot_matches_handle(GuestMemory, …)`. The door now refuses
  `CapSpace("guest-memory cap is stale")` — the same gate the map door
  carries for the sf cap at :7053.
- **F-W2-sharedframe-d1-2 (minor)** — inside `sharedframe_derive` the
  `derive_cdt_node` edge derive now precedes `alloc_sharedframe`
  (`space.rs:6994-7009`). The edge names the parent cap only, so it can
  be derived before the registry slot is stamped — the codebase's own
  refuse-before-commit discipline (the vcpu door derives its CDT node up
  front for the same reason). A CDT-capacity failure or a parent revoke
  inside the TOCTOU window `derive_cdt_node` re-checks now refuses the
  door with nothing committed; previously the already-stamped
  `SharedFrameObject` stranded until the orphan sweep collected it.
- **F-W2-sharedframe-d1-3 (note)** — `DestroyCspaceReport` gains the
  typed `shared_frames_freed: usize` counter (field on the report,
  zero-init in `empty()`, bump inside `free_sharedframe` ahead of the
  rank-5 event push). SharedFrame frees are now visible in the typed
  counters, symmetric with `gmems_freed` and `dma_domains_freed` — not
  only in `report.events`.

## Verification

The three expected-red defect pins in
`kernel/tests/r01a-host/src/r_rev_w2_sharedframe_d1.rs`
(`defect_m_w2sf1_derive_skips_live_object_gate`,
`defect_m_w2sf2_derive_allocates_before_cdt_edge`,
`defect_n_w2sf3_no_sharedframes_freed_counter`) go green on this head —
the fixes match the fixed shapes the review pinned.

Corr pins at `kernel/tests/r01a-host/src/r_corr_w2_sharedframe_d1.rs`
(5 tests): `f1_derive_gates_stale_gmem_cap` (gate present and positioned
before the commit region; map-door gate unchanged),
`f2_edge_derives_before_stamp` (edge → stamp → install order + the
minted cap still binds the derived node/gen),
`f3_report_counts_shared_frames` (field + bump before the event +
`empty()` zero-init), `review_addendum_records_closure`, and
`evidence_and_bookkeeping` (END ledger row, MODS/ROWS/END lib.rs
admissions, sidecar fields, TRACK-U census 454).

## Evidence shape

host-model only — no hardware/TCG claim. The corrected door runs the
same code paths on metal; the TCG/QEMU legs remain future lanes. Gates:
host r01a suite (green except the lane-head census class other files
carry — integrator-batched), `bash tools/check-abi-freeze.sh` (internal
reorder + a host-visible report field; no syscall surface change),
`cargo check -p veridian-kernel --target x86_64-unknown-none`. Verbatim
tails in `kernel/logs/solo-integration/corr-w2-sharedframe-d1.cmd.txt`.
