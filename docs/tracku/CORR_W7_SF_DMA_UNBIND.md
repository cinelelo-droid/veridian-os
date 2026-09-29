# CORR lane: SharedFrame DMA-unbind corrective (rev-w7-sf-dma-unbind)

Lane `corr/w7-sf-dma-unbind`, base `rev/w7-sf-dma-unbind` merged on
top of `wave1/integration` (the w6-gmem-large-map + w6-dma-bind-perms
chains fused into the A-D1 family), PR into `wave1/integration`.
Closes both findings of `docs/reviews/REVIEW_W7_SF_DMA_UNBIND.md`
(**REVISE — 0c/0M/0m/2n**) — one dropped reserved-in arg and one
model-side stale-claim count. The wire contract is unchanged: it is
enforced at last (RDX=0 reserved-in was already documented in four
places; the amendment and freeze §13 row needed no edit — DOC-REBAKE
convention does not apply, no amendment-doc text moved).

## What landed

- **F-W7DU-REV-1 (n)** — the `SYS_SHAREDFRAME_DMA_UNBIND` dispatch arm
  dropped `frame.rdx`: the call was the bare
  `(caller_root, frame.rdi, frame.rsi)` shape and the door's
  signature `(root_cnode, shared_cptr, reserved)` had no rdx arg to
  check, so a nonzero reserved-in word was silently accepted while
  the sibling row-84 arm passes `frame.rdx` through to its door's
  `!= 0` refusal. Fixed shape: the arm calls
  `space.sharedframe_dma_unbind(caller_root, frame.rdi, frame.rsi,
  frame.rdx)` and the door's signature carries `reserved_in: u64`;
  both gated arms (production + `cfg(test)` mirror) refuse
  `reserved != 0 || reserved_in != 0 → InvalidArgument` before any
  consult, and the parked arm threads it through the `let _ =` sink.
  `libveridian`'s wrapper already writes `inout("rdx") 0u64` — the
  caller was honest; the kernel just never checked.
- **F-W7DU-REV-2 (n)** — the `cfg(test)` arm counted
  `install.dma.is_some()` — the claim-tuple stand-in for "records
  the production drain would retire". A stale claim tuple is
  reachable in the served alphabet: the domain holder's own
  `SYS_DMA_UNMAP` retires the shared `domain.mappings` row, calls
  `unmap_domain_iova`, and frees the `dma_ref_count` pin — but cannot
  reach the window-side `install.dma`, which stays `Some` with no
  manager record behind it. Production's drain then hits `Ok(None)`
  (absent twin no-ops, NOT counted) while the model counted 1 — the
  same out-count divergence class as `F-W6DP-REV-4`. Fixed shape:
  the model counts a live install iff its recorded claim tuple still
  stands in the bound domain's `mappings` ledger —
  `domain.mappings.iter().any(|m| *m == dma.mapping)`, the
  `drop_shared_dma_record` pairing — the cap-side stand-in for the
  manager record `unmap_domain_iova` finds.

## Verification

The two expected-red defect pins in
`kernel/tests/r01a-host/src/r_rev_w7_sf_dma_unbind.rs` —
`defect_n_w7du_rev1_rdx_reserved_in_unvalidated` and
`defect_n_w7du_rev2_test_arm_counts_stale_claims` — flip green with
zero assertion edits (the review file's callsites carry only the
mechanical `, 0 /* Re-aim (corr-w7-sf-dma-unbind): +reserved_in arg */`
adaptation the signature change requires — plus the A-D1-10
`+bind_perms` re-aim the merged union requires of every
`sharedframe_dma_bind` callsite). The corr pins at
`kernel/tests/r01a-host/src/r_corr_w7_sf_dma_unbind.rs` (9 tests)
re-derive each fix at source AND on the host model:

- `f1_dispatch_threads_rdx_reserved_in` — the 4-arg call is in the
  flattened dispatch source, the bare 3-arg shape is gone, the door
  signature carries `reserved_in: u64`, and both gated arms hold the
  doubled reserved refusal.
- `f1_rdx_nonzero_refuses_and_zero_drains` — in-model: RDX=1 refuses
  `InvalidArgument` (proof still armed — refusal precedes the
  drain), RSI=1 still refuses, 0/0 drains the programmed window to
  `Ok(1)` and clears the proof.
- `f2_test_arm_counts_via_live_ledger` — the `cfg(test)` arm's count
  slices `domain.mappings.iter().any(|m| *m == dma.mapping)` and the
  blind `install.dma.is_some()` filter is gone; production's
  `Ok(Some)`-counts / `Ok(None)`-skips drain shape unchanged.
- `f2_domain_unmapped_stale_claim_noops` — the defect's fixture
  re-derived: bind → install → stamp → program `Ok(1)` → the domain
  holder's `SYS_DMA_UNMAP` retires the ledger row (mappings empty,
  refcount 0, `install.dma` still `Some`) → unbind returns `Ok(0)`
  — production's answer — and the proof still clears.
- `f2_live_claim_row_still_counts` — positive control: a live claim
  row still counts `Ok(1)` and the ledger row survives unbind.
- `defect_pins_flip_green` — the review file still carries both
  defect tests verbatim; F-1's needle re-derived green.
- `review_addendum_records_closure` — the review doc's corrective
  addendum records both closures.
- `tracker_census` + `evidence_and_bookkeeping` — TRACK-U END row,
  impl/rev Evidence amendments, sorted MODS/ROWS + END decl, R0_14
  `cap/`/`syscall/`/`**total**` live recounts, lane doc + sidecar
  needles.

## Evidence shape

- TRACK-U END row `| corr-w7-sf-dma-unbind |` (census 509→510) +
  impl/rev Evidence cells carry `(correction landed via
  corr-w7-sf-dma-unbind)`; own-lane pin census cells re-aimed
  (`rows, 502`→510 impl, `rows, 503`→510 rev).
- lib.rs: sorted `"r_corr_w7_sf_dma_unbind"` MODS +
  `"| corr-w7-sf-dma-unbind |"` ROWS inserts, END decl block,
  `recount:kernel_loc` tip arm `155_746` (live recount at corr head).
- R0_14 `cap/` 16,236→16,516 (+280), `syscall/` 9,874→9,939 (+65),
  `**total**` 155,401→155,746 (+345), carrying merge + lane Re-aim
  arms; unsafe 765 / asm 141 unmoved (no new sites).
- Census deltas vs the rev head's figures (155,389 / cap 16,231 /
  syscall 9,923 / TRACK-U 502) are the merged union's, not this
  lane's alone — the re-aim arms name the provenance.
