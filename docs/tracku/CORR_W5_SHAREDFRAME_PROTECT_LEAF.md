# CORR lane: SharedFrame leaf-granular protect corrective (rev-w5-sharedframe-protect-leaf)

Lane `corr/w5-sharedframe-protect-leaf`, base `rev/w5-sharedframe-protect-leaf`
merged on top of `wave1/integration`, PR into `wave1/integration`.
Closes both findings of
`docs/reviews/REVIEW_W5_SHAREDFRAME_PROTECT_LEAF.md` (**REVISE —
0c/0M/0m/2n**) — one doc recount and one host-model reorder; zero
kernel/src and wire drift.

## What landed

- **F-W5PL-REV-1 (nit)** — `docs/ring0/R0_14_TCB_STATEMENT.md`'s
  `**total**` row re-derived at the merged head's live §1 recount:
  **153,439** (the lane's honest +27 now carried on
  `corr-w5-sharedframe-nested`'s re-aimed 153,412 chain instead of the
  w4-sharedframe-1gib −37-stale one; the rev head's figure was
  153,382 on the unmerged chain). The `cap/` cluster cell re-derived
  with it — **14,867**. The stacked historical total rows collapse to
  one row carrying the unioned Re-aim chain and the
  `Re-aim (corr-w5-sharedframe-protect-leaf)` marker.
- **F-W5PL-REV-2 (nit)** — the host model's `reprotect_page_expect`
  (kernel/tests/r01a-host/src/lib.rs) consults covering leaf maps
  before the exact 4 KiB `TRANSLATIONS` row: the select arm is now
  `match leaf { Some((base, p)) => (base, p), None => match
  TRANSLATIONS .. }`, matching the comment's claim ("production's
  walk meets the leaf entry first") and production's PDPT → PD → PT
  order. The coexistence state the reorder discriminates is
  unreachable through served doors — a leaf slot is either a leaf or
  a table pointer — so the corr pin exercises it by seeding a stale
  exact row interior to a covering leaf.

## Verification

The two expected-red defect pins in
`kernel/tests/r01a-host/src/r_rev_w5_sharedframe_protect_leaf.rs`
(`defect_n_w5pl_rev1_r0_14_head_total_stale`,
`defect_n_w5pl_rev2_model_exact_before_leaf`) go green on this head —
the fixes match the shapes the review pinned. The batched lane-head
TRACK-U `| `-row census cells are re-aimed in place (483/484/485/486
→ 489) with `Re-aim (corr-w5-sharedframe-protect-leaf)` markers where
the corr lane owns the delta; the kernel/src central recount cell
stays 153_439 (the corr moves 0 kernel/src LoC — the model reorder is
host-side).

Corr pins at
`kernel/tests/r01a-host/src/r_corr_w5_sharedframe_protect_leaf.rs`
(6 tests): `f1_r014_total_reaimed_at_live_recount`,
`f2_model_selects_leaf_first_text`,
`f2_model_selects_leaf_first_behavioral`,
`defect_pins_flip_green` — the per-finding closure pins — plus
`review_addendum_records_closure` and `evidence_and_bookkeeping`
(END ledger row + impl/rev Evidence cells amended, MODS/ROWS/END
lib.rs admissions, sidecar fields, TRACK-U census 489).

## Evidence shape

**host-model** only — no hardware/TCG claim. The corrected model
order and the recount run the same door bodies on metal. Gates:
host r01a suite (green — defect pins flipped; lane-head census
cells re-aimed in place), `bash tools/check-abi-freeze.sh` PASS
(record-class only — doc recount + host-side model reorder, no wire
or kernel/src movement; no amendment marker needed),
`cargo check -p veridian-kernel --target x86_64-unknown-none` clean.
Verbatim tails in
`kernel/logs/solo-integration/corr-w5-sharedframe-protect-leaf.cmd.txt`.
