# W15-BLK-MOUNT CORR -- corrective closure of
# rev-w15-blk-mount

Lane `corr/w15-blk-mount`. Closes all five findings of the
hostile review `rev-w15-blk-mount`
(`docs/reviews/REVIEW_W15_BLK_MOUNT.md` -- REVISE
0c/0M/0m/5n; review of impl lane `feat/w15-blk-mount`,
reviewed at the rev head `df2188721`). Branched off the
review head and fused with the `wave1/integration` tip
`f252f4e15` (union-merge -- the rev head was already merged;
the w15-net-bind impl/rev rows unioned in ahead). The
milestone the review re-derived stays SOUND: the Alpine
guest never created a PCI root bus, never wrote the virtio
status byte, never negotiated features, never formed a
virtqueue chain, and the payload could not have bound anyway
(`virtio_blk` absent from the Alpine image, zero-module
initramfs, scratch-only `W11Disk`, no `root=`). Every
`defect_*_w15bm_rev*` pin flips green with zero edits to
`kernel/tests/r01a-host/src/r_rev_w15_blk_mount.rs` and zero
edits to the review doc's findings (append-only corrective
addendum).

## Per-finding closure

- **F-W15BM-REV-1 (n) -- the vlines token set is bounded.**
  `w15_blk_line_hit` (`vmm_smoke/src/linux_leg.rs`) now
  matches only the bounded forms the lane's own absence proof
  pins: `virtio_blk`, `virtio-pci`, `vda:`, `vda1`,
  `/dev/vda`. The bare `vda` substring (which hit `drvdata`
  and any `*vda*` path) and the enumeration-ordered
  `virtio0`/`virtio1`/`virtio2` names (which would hit
  `virtio10`+ on a busier guest and cannot attribute a line
  to the blk function anyway) are gone. The doc comment now
  says what the instrument actually measures. `vlines=0` in
  the committed run remains honestly zero -- every candidate
  line class still resolves absent on the committed log.
  `corr_rev1_vlines_tokens_bounded` extracts the token set
  from the committed source and drives real evidence lines
  and the defect's named false positives through it.
- **F-W15BM-REV-2 (n) -- the OVMF hedge is replaced by the
  attribution.** The lane doc now states what the committed
  log already proves: the five blk reads are the guest's own
  probe walk -- every conf1-door exit RIP is guest kernel
  text (`rip=0xffffffff8*`, 109/109), the early
  0xCFB-write/0xCFE-read burst is the `pci_check_type1`
  sanity signature, the presence-walk burst's RIPs sit in
  `pci_direct_*` text, and the guest printed `PCI: Using
  configuration type 1 for base access`.
  `corr_rev2_ovmf_attribution_stated` re-derives the
  provenance from the log before checking the doc carries it.
- **F-W15BM-REV-3 (n) -- `resets` is scoped to what it
  counts.** The lane doc and the ADR now say the field counts
  observed transitions into 0: a write of 0 while the byte is
  already 0 -- including a reset as the first-ever write --
  produces no transition and is invisible to the census
  (indistinguishable from untouched); `bits` covers every
  nonzero state. The "reset writes" / "is visible, not
  silent" overclaim is gone from both files.
  `corr_rev3_resets_visibility_scoped` verifies the poll's
  guard ordering in source (`c.resets += 1` inside the
  transition guard's zero arm, before the `last` latch) and
  mirrors the semantics on synthesized streams.
- **F-W15BM-REV-4 (n) -- the sidecar states the gating
  asymmetry.** `kernel/logs/solo-integration/
  w15-blk-mount.cmd.txt` now says: the `w15 blk:` census is
  gated on `w11_present`, and unlike the sibling census lines
  (`w14_census_print`, `w14_msix_done` -- unconditional at
  both sites, presence feeding only the `q_live` field) the
  `w15 blk:` line is elided entirely when the device is
  absent. `corr_rev4_sibling_gating_asymmetry` re-walks the
  call sites: every `w15_blk_bind_print` sits directly under
  `if w11_present {`; no sibling print does.
- **F-W15BM-REV-5 (n) -- the excerpt follows log order.** The
  lane doc's section-2 excerpt block now shows the run-end
  census in the committed log's own order: `w13 pci done` ->
  `w14 done: q_live` -> `w15 blk:` -> `w14 blk done:`.
  `corr_rev5_excerpt_log_order` re-checks every excerpted
  line against the log at strictly increasing byte offsets.

## Discipline kept

- The defect pins assert the correct state and flipped green
  with zero edits to `r_rev_w15_blk_mount.rs`; the review
  doc's findings are byte-stable under the append-only
  corrective addendum (five CLOSED rows).
- `vmm_smoke` is test-domain: zero `kernel/src` + `shared/`
  bytes. The leg's change is one function's token set plus
  its doc comment -- no behavior the guest observes changes.
- Green-pin preservation: the impl's
  `w15_bind_census_arms_present` needle `"vda"` still resolves
  (the bounded `vda`-family comment quotes it); every frozen
  wiring needle (`fn w15_blk_line_hit(`, both call sites,
  `w15_blk_bind_print` x2, `w15_blk_bind.vlines += 1;` x2) is
  verbatim. The impl pin's `rows == 616` census cell drifts
  on this +1 row -- frozen-literal class, integrator-owned,
  classified not chased.
- US-ASCII on every authored line; `rustfmt
  +nightly-2026-09-02 --edition 2021` clean on the new pin
  file (the leg is hand-styled -- hunks match its ~64-col
  convention, no whole-file reformat).

## Gates

- serial host suite (`R01A_HOST_REPO_ROOT` + `RUST_MIN_STACK`,
  run from /tmp -- the repo's build-std config must not
  apply): this lane's pins + all `defect_*_w15bm_rev*` green;
  the usual census-drift class stays red (integrator-owned).
- `tools/check-abi-freeze.sh`: PASS.
- `cargo check -p vmm_smoke --target x86_64-unknown-none`:
  clean.
- rustfmt on `r_corr_w15_blk_mount.rs`: clean.
- US-ASCII asserted in `corr_bookkeeping` for the pin file,
  this doc, and the review doc.
