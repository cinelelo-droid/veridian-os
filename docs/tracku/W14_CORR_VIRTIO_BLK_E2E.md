# W14-VIRTIO-BLK-E2E CORR -- corrective closure of
# rev-w14-virtio-blk-e2e

Lane `corr/w14-virtio-blk-e2e`. Closes all four findings of the
hostile review `rev-w14-virtio-blk-e2e`
(`docs/reviews/REVIEW_W14_VIRTIO_BLK_E2E.md` -- REVISE
0c/1M/0m/3n; review PR #181 of impl lane PR #180 @`4b6c694b5`,
reviewed at the rev head `162a44e8d`). Branched off the review
head; the rev head already carried the `wave1/integration` tip
`8331c706f` via the review-start fuse `cf0289def`, so the
corr-start fusion was ancestor-clean. Every
`defect_*_w14be_rev*` pin flips green with zero edits to
`kernel/tests/r01a-host/src/r_rev_w14_virtio_blk_e2e.rs` and
zero edits to the review doc's findings (append-only corrective
addendum).

## Per-finding closure

- **F-W14BE-REV-1 (M) -- the carrier evidence is committed and
  pairs.** `.gitignore` gains the sibling-style negation
  `!kernel/logs/w14-virtio-blk-e2e/**/*.log` under the w14 lane
  block. The original log bytes lived only in the authoring
  box's `/tmp` and are gone, so the carrier ran again on this
  lane's tree (`--release --smp 1 --memory 768`); the
  regenerated log lands at
  `kernel/logs/w14-virtio-blk-e2e/carrier-release.host-smp1-m768.log`
  and the regenerated run record's `iter1_log_sha256` pairs the
  committed bytes (recomputed host-side by
  `corr_rev1_carrier_log_committed_and_paired`, not quoted).
  The fresh run reproduces the lane doc's claims verbatim: the
  LDD guest (buildroot linux 7.1.13, `VIRTIO_BLK=y`) boots past
  Alpine's park into PCI core init, prints `w11 virtio-blk
  present: pci 00:02.0 id 0x1042` and `w11 disk committed
  sectors=16384`, then dead-parks mid-initcall in
  `pv_native_safe_halt` (`w4 guest halt after exits=33952`, rip
  `0xffffffff822b56cf`, all-zero `w14 done:` census -- the
  honest record of a guest that never bound the device).
  Run-side discovery the re-aim names: the fused tree's union
  vmm_smoke stages demand 89 (80 PT_LOAD + 8 stack + 1 DDENV --
  fusing corr/ipc-fase6's w14-virtio-msix trio and the shared
  w11_service door grew the ELF one page past the 88 both lanes
  measured alone) -- `stage_span`'s declared band re-aimed
  `3888..3975 -> 3888..3977` inside the same fence headroom
  (`init/src/loader.rs`, census arm re-derived 4,893 -> 4,910
  through the merge union). Without it the leg's spawn is
  denied and no carrier log can exist on this tree.
- **F-W14BE-REV-2 (n) -- both census fields are live or
  named.** (a) `wsec`: `vmm_smoke/src/virtio/blk.rs`'s REQ_OUT
  arm now accumulates `bytes += n as u64` per completed data
  desc (the field's own "OUT: read" doc), so `sec_w` counts
  sectors actually written -- `corr_rev2_out_bytes_and_other_live`
  drives a 512 B OUT chain and asserts `chain.bytes == 512`
  while `used.len` stays the spec's status-only 1. (b)
  `req_other`: unhandled req_types surface where they actually
  land -- the dispatch's `FeatureNotNegotiated`/`UnknownType`
  rejection reaches `w11_service`'s Err arm, which now counts
  them there before returning; the Ok-path `_` arm stays
  unreachable by construction and the ADR + lane doc name it.
  The same pin rules `UnknownType{req_type: 10}` on a posted
  unassigned-type chain and pins the flat-leg needles
  (`cen.req_other += 1` inside the Err arm, after `cen.serr`).
- **F-W14BE-REV-3 (n) -- the EVENT_IDX claim is pinned, not
  retracted.** `eventidx_suppression_pinned` negotiates
  EVENT_IDX ON (the leg's own mask), completes a chain, then
  arms the driver's `used_event` gate past the next publish and
  asserts `step.irq == None` on the second completion while
  `used.idx` still advances -- a suppressed kick, not a dropped
  one -- plus the window's other edge (a gate inside `(old,
  new]` fires the Inject again). The lane doc's pin table and
  the ADR keep the claim, now bound to this pin.
- **F-W14BE-REV-4 (n) -- coverage claims scoped to what the
  pins assert.** The lane doc's test census is honest (7 drive
  the model end-to-end, 5 anchor the leg/evidence surface --
  the "all driving" sweep is gone) and
  `model_surface_unchanged` is renamed to what it asserts:
  `model_surface_presence_anchors` -- a presence anchor on the
  merged w11 model surface, not a diff-property no host pin
  can see. `corr_rev4_claims_scoped_honestly` pins both
  halves.

## Discipline kept

- The defect pins assert the correct state and flipped green
  with zero edits to `r_rev_w14_virtio_blk_e2e.rs`; the review
  doc's findings are byte-stable under the append-only
  corrective addendum (four CLOSED rows).
- `vmm_smoke` is test-domain: zero `kernel/src` + `shared/`
  bytes. `init/src/loader.rs` moved +17 lines net at the
  fused tip (+5 lane re-aim chain, +6 fused msix chain, +6
  merge-corr provenance + fused-union band `3888..3977`)
  and the one `limit:` literal (4,893 -> 4,910 line census
  re-derived in lib.rs).
- The carrier evidence is regenerated, not fabricated: fresh
  log + fresh same-record pairing (`iter1_terminal_marker`,
  `iter1_log_sha256`, `marker_misses=0`, `exit_status=0`),
  re-run on the fused tree so the record pairs the exact
  committed bytes.
- US-ASCII on every authored line.
