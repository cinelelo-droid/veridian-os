# rev-corr-virtio -- hostile re-verification of the corr-w25-virtio merge

RECORD-ONLY hostile re-verification of merge `92e985dd4` (PR #862;
parents `17d0026e8` integration leg carrying the corr-w25-component
merge #861 / `348486770` lane tip; merge-base `bd3ec54e` = the
lane's own fork), reviewed at fused tip `eb0ea6805` (2 merges on:
#863 rev-audit-component, #864 corr-w25-acrev). Nothing was trusted:
every heal was re-read on live kernel/src/virtio bytes at the review
tip (the heal files are blob-identical to the lane tip at the merge
-- verified -- and zero kernel/src bytes drifted `92e985dd4..tip`,
so live re-derivation is merge-exact), the merge identity and union
byte-honesty were re-derived from git objects, every re-aimed census
literal was re-counted on the lane-head and merge blobs, the six
`defect_vio_*` fns were checked byte-verbatim against the pre-lane
fork blob, and the audit pin's full module was executed (not just
read) at the review tip.

**VERDICT: SOUND -- 0c/0M/0m/1n.** All six heals re-derive TRUE and
byte-exact, the merge is union-honest (zero drops, zero inventions,
zero duplicates on every junction), every re-aimed literal matches a
real value at the lane's pin point, and the ledger flips are
canonical. One (n) records-precision finding minted on the
defect-site re-aim comment's fused-composition claim.

## Merge identity + window honesty

- Two-parent merge, byte-clean identity: `92e985dd4` parents
  `17d0026e85ef412149306a60ad368b500a0c1c42` (wave1-integration leg
  whose tip is the corr-w25-component merge #861 at 06:29:20 UTC) and
  `348486770e70b8395bbcb5076ccc9c38d0aca6e5` (corr-w25-virtio lane
  tip, frozen 01:12:28 UTC). `git merge-base` = `bd3ec54e` exactly --
  the lane's disclosed fork.
- Lane window scope verified: `git diff bd3ec54e..348486770
  --name-only` names exactly the declared surfaces -- the three
  virtio heal files (`kernel/src/virtio/handoff.rs`,
  `kernel/src/virtio/transport.rs`,
  `kernel/src/virtio/queue/packed/chain.rs`), the corr pin, the
  audit-pin sanctioned re-aims, and the records (CORR_W25_VIRTIO.md,
  audit-doc addendum, TRACK-U, lib.rs, .gitignore, ledger, evidence,
  sidecar). No stray kernel/src file crossed the lane window.
- Merge-window kernel/src delta `bd3ec54e..92e985dd4` names exactly
  the seven declared heal files of the two fused legs (component x4
  + virtio x3). On the P1->M edge specifically: exactly the three
  virtio files, each blob-identical to P2 (clean union take; the
  integration leg touched zero virtio files after the base).
- Zero `<<<<<<<` / `=======` / `>>>>>>>` / `|||||||` added lines in
  the window diff; `|||||||` handled by the marker scan.

## Per-heal re-derivation (F-VIO-1..6 -- all HEALED, all REAL live)

- **F-VIO-1 (M) -- tombstone slot never freed. HEALED.**
  `teardown_device` (handoff.rs:655) ends its live surface with
  `table[idx] = None;` (:686) after the field clears -- the slot
  returns to the free pool. `register`'s `DuplicateBdf` scan
  `table.iter().flatten().any(|e| e.bdf == bdf)` (:201) iterates
  only live entries, so a revoked BDF re-registers; the
  `slot.is_none()` arm (:205) reuses the freed slot and no
  TableFull-after-4 exhaustion remains. Re-derived live.
- **F-VIO-2 (m) -- non-atomic mint latch. HEALED.**
  `mint_device_capability` (:307) takes `let mut table =
  VIRTIO_DEVICES.lock()` (:311), binds `entry =
  table[idx].as_mut()` (:316), checks `if entry.handed_off`
  (:320) -> `AlreadyHandedOff`, and sets `entry.handed_off = true;`
  (:332) inside the SAME hold -- check and set share one hold, the
  duplicate-mint window is closed. `mark_handed_off` (:342) keeps
  `e.handed_off = true;` verbatim as the post-install re-assert for
  the bind/claim callers.
- **F-VIO-3 (m) -- short vendor cap aborted enumeration. HEALED.**
  The cap-walk (transport.rs:161) binds `next_ptr` (:164) and
  advances `cap_ptr = next_ptr` (:171) BEFORE the VNDR parse arm
  opens (:173); inside, `if cap_len < 16 { continue; }` (:181-182)
  skips a 3..15-byte vendor cap without wedging the walk. The
  `self_loop` break (:239-241) runs after the parse arm, and the
  loop stays bounded by `hops < 48` (:161) -- a self-linked cap
  still terminates the walk.
- **F-VIO-4 (m) -- packed indirect table unguarded. HEALED.**
  `walk_indirect` (packed/chain.rs) imports
  `use crate::virtio::queue::chain::MAX_INDIRECT_ENTRIES;` (:42)
  and, after the `IndirectLengthZero`/`IndirectLengthNotMultiple`
  arms, checks `table_addr.require_aligned_to(PACKED_DESC_SIZE)` ->
  `IndirectAddressMisaligned{index}` (:135 enum arm, :869 guard)
  and `entries_u64 > MAX_INDIRECT_ENTRIES` ->
  `IndirectEntryCountTooLarge{index,count}` (:141, :876) -- both
  BEFORE the whole-span `memory.validate_range(table_addr,
  table_len_u64, ...)` (:888). `PACKED_DESC_SIZE = 16` and
  `MAX_INDIRECT_ENTRIES = 65_536` (queue/chain.rs:26) verified; the
  split walker's own guards at chain.rs:1530-1534 stay verbatim
  (mirror parity).
- **F-VIO-5 (n) -- notify offset unbounded by cap length. HEALED.**
  `compute_notify_offset` (transport.rs:250) computes `rel =
  (queue_notify_off as u64).checked_mul(mult as u64)` (:259-261)
  and refuses `InvalidCapList` when `rel >= u64::from(notify.length)`
  (:267-268) -- the doorbell must land inside the notify cap's
  declared length. The downstream `checked_mmio_addr(notify_bar_base,
  notify_offset, 2, bar_len)` (:438) keeps the BAR bound.
- **F-VIO-6 (n) -- stale stamps survive teardown. HEALED.**
  `teardown_device` clears `entry.window = None;` and
  `entry.handed_off = false;` (:682-683) immediately before
  `table[idx] = None;` (:686); the cfg-gated `iommu_domain`/
  `fault_observed` fields retire with the dropped entry (struct
  fields at handoff.rs:56/:70, init `None` at :90/:96).

`defect_vio1..6` execution at tip `eb0ea6805` (module run): all six
GREEN via the real healed literals above; `findings_rows_present`,
`lane_records_admitted`, `honest_negatives_hold`,
`window_diff_is_records_only`, `defective_sites_verbatim_at_pin`,
`lexical_spine_recount` (8_687 spine / 15_433 virtio re-aims) all
green. Two pre-disclosed reds in the same --lib match:
`census_re_derived_at_pin_point` (ambient successor drift -- see
below) and `r_audit_virtio_dev::lexical_recount_matches_doc`
(ambient 61_927 vs 60_771, same class already disclosed in the
lane's own receipts).

## defect_vio_* byte-verbatim audit

Each of the six `defect_vio*` fn bodies was extracted from the
pre-lane fork blob `bd3ec54e` and the live file and compared
byte-for-byte: ALL SIX IDENTICAL (`defect_vio1_revoked_slot_never_freed`,
`defect_vio2_mint_latch_nonatomic`,
`defect_vio3_short_vendor_cap_aborts_enum`,
`defect_vio4_packed_indirect_table_unguarded`,
`defect_vio5_notify_offset_unbounded_by_cap_len`,
`defect_vio6_teardown_leaves_stale_stamps`). The lane's audit-pin
edits touched only the sanctioned cells: healed-site literals inside
`defective_sites_verbatim_at_pin`, `lexical_spine_recount` spine
constants, and `census_re_derived_at_pin_point` constants +
`Re-aim (corr-w25-virtio)` comments.

## Union honesty (junctions keep-both, zero base-only drops)

- P1->M (`17d0026e8..92e985dd4`): ZERO minus-lines on TRACK-U,
  lib.rs, .gitignore, and AUDIT_VIRTIO.md. AUDIT_FINDINGS.md minus
  lines are exactly the six old `| F-VIO-* | ... | fix lane pending
  | OPEN |` rows, each re-added flipped to `| corr-w25-virtio |
  MERGED |` -- canonical status flips, no text loss.
- Every `+` line the merge adds on each junction file exists
  verbatim in the P2 blob (invented-lines sweep: 0 across
  .gitignore +8, TRACK-U +1, lib.rs +23, AUDIT_FINDINGS +6,
  AUDIT_VIRTIO +33) -- a pure union take of the lane's bytes.
- P2->M on `r_audit_virtio.rs`, `r_corr_w25_virtio.rs`,
  `CORR_W25_VIRTIO.md`, evidence, sidecar: empty diffs -- the merge
  kept the lane blobs whole.
- END chronology verified on every ordered surface at the merge:
  TRACK-U tail `| rev-corr-u31r1-records |` -> `|
  corr-w25-component |` -> `| corr-w25-virtio |`; lib.rs END decls
  `r_corr_w25_component;` -> `r_corr_w25_virtio;` (component merged
  76s before this leg, order preserved); the F-VIO rows live inside
  the existing `### w25-audit-virtio findings` section.
- Seats: MODS `"r_corr_w25_vfs_links" < "r_corr_w25_virtio" <
  "r_corr_w25_virtio_dev_rev"` sorted; ROWS `"| corr-w25-virtio |"`
  pair-adjacent directly after `"| w25-audit-virtio |"`; .gitignore
  block carries the brace line + unbraced twins + sidecar negation,
  all live.

## Ledger

- `### w25-audit-virtio findings` F-VIO-1..6 rows byte-verbatim
  lane-tip = merge = live: each `| corr-w25-virtio | MERGED |` with
  the finding text untouched (the flip rewrites only the
  fix-lane/status cells).
- No dropped, duplicated, or re-ordered rows anywhere in
  AUDIT_FINDINGS.md P1->M; `### rev-corr-u31r1-records findings`
  remains the last section.

## Census re-aim verified

- The re-aimed constants are honest at the lane's own pin point --
  re-counted on the P2 blob: TRACK-U rows 1_267, `pub mod` decls
  1_481, `fn defect_` sites 1_654, spine 8_687, virtio loc 15_433,
  kernel/src dir_loc 175_538 -- ALL EXACT at `348486770`.
- The honest lane-head -> merge delta is +1 row / +1 decl / +0
  sites / +225 dir_loc = exactly the corr-w25-component leg fused
  at 06:29:20 UTC (76s before this merge; ~5.5h after the lane
  froze). The rows/decls/dir_loc cells were therefore born-ambient
  at the merge -- the disclosed successor-admit class, not a defect;
  the corr pin and the audit-doc addendum both honestly scope the
  values "at the lane head". The defect-site constant 1_654 is
  exact at BOTH lane head and merge (component added zero sites).
- The defect-site re-aim comment's composition claim is off by one:
  `1_644 -> 1_654` was +9 unreaimed fused sites + 1 SELF-AUTHORED
  site -- the comment's own backticked `fn defect_` needle raised
  the audit pin's occurrence count 7 -> 8. "+10 defect sites fused"
  overclaims fusion; minted as F-CV-REV-1.
- Live recount at this lane's fork `eb0ea6805`: rows 1_270, decls
  1_484, sites 1_664, dir_loc 175_763 -- merge values +2/+2/+10/+0
  from the rev-audit-component + corr-w25-acrev legs (ambient).

## Minted findings (1n)

### rev-corr-virtio findings

- **F-CV-REV-1 (n)** -- The defect-site census re-aim comment in
  `r_audit_virtio.rs` claims "+10 defect sites fused after fork;
  this lane's pin adds zero `fn defect_` occurrences", but the
  honest decomposition is +9 fused + 1 self-authored: the comment's
  own backticked `` `fn defect_` `` raised the audit pin's counted
  occurrences 7 -> 8 (the +1 the constant needed). The asserted
  value 1_654 is verified exact at merge -- the attribution is
  false (the parenthetical is literally true only of
  r_corr_w25_virtio.rs, which dodges the needle via `concat!`; the
  self-authored site landed in the AUDIT pin's comment instead).
  Same re-aim-misattribution class as F-AC-REV-2. Healed shape: the
  comment corrected to the honest "+9 fused + 1 self-authored"
  decomposition (or the needle dodged so it does not self-count).

## Ambient disclosures (verified, NOT minted)

- `r_audit_virtio::census_re_derived_at_pin_point` red at merge and
  at tip: wants 1_267/1_481/1_654/175_538 (the lane-head values),
  live 1_268/1_482/1_654/175_763 at the merge -- exactly the
  corr-w25-component fusion drift (+1/+1/+0/+225), landing ~5.5h
  after the lane froze. Successor-admit class; the frozen wants are
  verified correct at the lane's own pin point.
- `r_audit_virtio_dev::lexical_recount_matches_doc` red: live
  vmm_smoke recount 61_927 vs pinned 60_771 -- pre-existing ambient
  drift, zero bytes of the reviewed window.
- `r_corr_w25_virtio_dev_rev::{corr_census_reaims_verified,
  corr_bookkeeping}` reds disclosed in the lane's own sidecar
  (ambient drift + F-VR-1 already-MERGED at its fork).
- The audit pin's `lexical_spine_recount` stays GREEN at tip --
  kernel/src byte-identical between merge and tip for the
  spine/virtio scopes.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml
  --lib r_rev_corr_virtio` (own pins green; `defect_n_cvrev*` armed-RED
  by design)
- `cargo test --lib r_audit_virtio` -- 6/6 defect_vio_* GREEN at tip
- `bash tools/check-abi-freeze.sh` PASS
- `rustfmt --edition 2021` on
  `kernel/tests/r01a-host/src/r_rev_corr_virtio.rs` only
- marker scan `^(<{7}|>{7}|={7}|\|{7})` empty over the reviewed
  window diff and this lane's authored files
- US-ASCII on all authored files

## Corrective addendum (corr-cvrev)

Corrective records lane `corr-cvrev` at `wave1-integration` tip
`b2d2c0c80` closed the one minted finding; the armed pin
`defect_n_cvrev1_reaim_comment_overclaims_fused` flips green via
a real record edit (the healed comment no longer carries the
`+10 defect sites fused` claim).
Per-finding closures:

| ID | Heal | Status |
|----|------|--------|
| F-CV-REV-1 | CLOSED | The defect-site census re-aim comment in `r_audit_virtio.rs::census_re_derived_at_pin_point` now attests the honest decomposition -- `1_644 -> 1_654` = +9 defect sites fused after fork left unreaimed at the lane fork + 1 self-authored site (the comment's own backticked `fn defect_` needle, which raised this file's counted occurrences 7 -> 8; the corr-w25-virtio lane's own pin adds zero via its concat! dodge). The asserted constant 1_654 stays byte-exact; the comment still carries its single needle so the audit pin's counted occurrences stay 8 and the defect-site census still closes. Each healed line carries an in-place `Re-aim (corr-cvrev)` tag. |

Discipline kept: comment-only heal inside the frozen-surface pin;
the assert literal 1_654 and every `defect_vio_*`/`fn defect_`
body byte-identical; zero `kernel/src` edits; the finding text
verbatim; `r_rev_corr_virtio.rs` and every other frozen pin
untouched. Corr doc `docs/tracku/CORR_CVREV.md`; pin
`kernel/tests/r01a-host/src/r_corr_cvrev.rs`; sidecar
`kernel/logs/solo-integration/corr-cvrev.cmd.txt`; evidence
`kernel/logs/corr-cvrev/`.
