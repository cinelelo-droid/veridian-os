# CORR lane: SharedFrame protect corrective (rev-w3-sharedframe-protect)

Lane `corr/w3-sharedframe-protect`, base `rev/w3-sharedframe-protect`
(review tip `35853407`, atop lane head `6084c43b`), PR into
`wave1/integration`. Closes the three findings of
`docs/reviews/REVIEW_W3_SHAREDFRAME_PROTECT.md` (**REVISE —
0c/0M/1m/2n**) on `kernel/src/cap/space.rs` only — no ABI drift, no
other production file.

## What landed

- **F-W3SP-REV-1 (medium)** — `shootdown_pending` is honest about leaf
  state. The review's defect: the door marked the frame record pending
  on a leaf `reprotect_page_expect` had just re-flagged IN PLACE and
  left PRESENT, so the next retry-ACK applied the "PTE already gone"
  drop contract to a live translation — both paired records dropped
  while the RO+NX leaf kept translating (orphaned, unwedgeable,
  dangling on frame teardown). The fix, at `space.rs`'s
  `sharedframe_protect` + the shared consumers:
  - the wedged arm writes the committed demotion into both paired
    records (`update_shared_install_flags`) BEFORE marking pending —
    "committed demotions persist" is now literally true, and a retry's
    `new_flags` can never diverge the pair;
  - pending gains its second honest meaning — "invalidation owed on a
    LIVE leaf" — recorded on `mark_mapping_pending`'s doc;
  - every pending consumer discriminates the leaf: the door's own
    pending leg (re-driven ACK ⇒ leaf still ours ⇒
    `clear_mapping_pending` + pair kept; leaf absent ⇒
    `drop_shared_install_records`), `sweep_shared_installs`'s
    fast-path (gated on leaf-not-ours — a live leaf falls through to
    the phys-match unmap, where a real failure re-marks pending under
    the true PTE-cleared contract), and `unmap_frame_translations`'s
    pending arm (same gate — this also closes the latent same-shape
    defect row-10 `SYS_FRAME_PROTECT` carried in the shared consumer);
  - new `FrameObject::clear_mapping_pending` is the live-leaf
    counterpart of `mark_mapping_pending`.
- **F-W3SP-REV-2 (nit)** — `update_shared_install_flags` returns
  `bool` (`hits &=` on the frame-record and window-record exact-match
  halves). The Reprotected arm refuses the call on a half-miss and the
  wedged arm `debug_assert!`s it — a diverged pair is a reported
  failure, not a silent commit.
- **F-W3SP-REV-3 (nit)** — r40_1/r40_2/r40_3 reserved-typed narration
  narrowed to row 79; the armed rows are named by their amendments
  (72 → A-30-1 `SYS_VCPU_SREGS`, 78 → A-D1-4 `SYS_SHAREDFRAME_PROTECT`).
  Comment text only — the machine cells were already correct.

## Verification

The three expected-red defect pins in
`kernel/tests/r01a-host/src/r_rev_w3_sharedframe_protect.rs`
(`defect_m_w3sp_rev1_pending_orphans_live_leaf`,
`defect_n_w3sp_rev2_update_flags_bool_discarded`,
`defect_n_w3sp_rev3_reserved_comment_drift`) go green on this head —
the fixes match the shapes the review pinned (a translating leaf never
outlives its paired records; exact-match bools consumed; comments name
only row 79). The impl pin `consult_legs_stale_and_pending` is re-aimed
to the corrected semantics: retry-ACK on a live leaf keeps the pair at
the committed demoted word and clears the mark (install count 1, not
0).

Corr pins at
`kernel/tests/r01a-host/src/r_corr_w3_sharedframe_protect.rs` (5 tests):
`f1_pending_consumers_discriminate_leaf_state` (wedged arm commits the
demotion before pending; the door's retry leg keeps-on-live/drops-on-
absent via `clear_mapping_pending`; both shared consumers gated on
leaf-not-ours), `f2_update_flags_propagates_match_result` (`-> bool`,
`hits &=` on both halves, both call sites consume),
`f3_reserved_comments_name_only_row_79`,
`review_addendum_records_closure`, `evidence_and_bookkeeping` (END
ledger row + impl/rev Evidence cells amended, MODS/ROWS/END lib.rs
admissions, central `recount:kernel_loc` cell re-based, sidecar
fields, TRACK-U census 462).

## Evidence shape

host-model only — no hardware/TCG claim. The corrected door runs the
same code paths on metal; the TCG/QEMU legs remain future lanes.
Gates: host r01a suite (fully green — the ~160 lane-head census cells
the +1 END row and +88 kernel/src LoC drift are re-aimed in place with
`Re-aim (corr-w3-sharedframe-protect)` markers), `bash
tools/check-abi-freeze.sh` (zero ABI-surface drift — the A-D1-4
surface is byte-identical), `cargo check -p veridian-kernel --target
x86_64-unknown-none`. Verbatim tails in
`kernel/logs/solo-integration/corr-w3-sharedframe-protect.cmd.txt`.
