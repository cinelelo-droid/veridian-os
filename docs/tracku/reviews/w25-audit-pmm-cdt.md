# rev-w25-audit-pmm-cdt -- hostile re-verification of the PMM/CDT audit

Lane `rev-w25-audit-pmm-cdt`, branch `rev/w25-audit-pmm-cdt`,
cut from `wave1/integration` at `3b860948195c467344216262e02c348211fcc01a`.
Record-only: zero kernel/src/shared/init/vmm_smoke/tools bytes authored.

## Chain under review

- Audit: `w25-audit-pmm-cdt`, PR #787, merged at
  `9f220a464cefb1eea630ecaa435ed9c26b651041` (parents
  `e048ebb813beeda3fa4a3f3751bef8a2a40e7676` integration /
  `fe9e71048d4d25249376baa90c13de59cd737535` lane tip, the fuse).
  Audit doc `docs/tracku/AUDIT_PMM_CDT.md`; findings rows
  AUDIT_FINDINGS :604-608 (F-PC-1..5); pin `r_audit_pmm_cdt.rs`
  (14 tests); evidence `kernel/logs/audit-pmm-cdt/`; audit base
  `991a48ce96780c3d9373b77f09bb03fe4ffc5b13`; lane head
  `684fc9cd05bda58bd967b3ca2495ab2282975da7`.
- Successor admits post-#787: PR #788 (`audit-vmx-worldswitch`) and
  PR #789 (`corr-w25-fix-fault-entry-rev`) -- records admits plus the
  corr lane's kernel/src heals (`arch/x86_64/{interrupts,syscall}.rs`,
  `ipc/endpoint.rs`, `mm/usercopy.rs`); none touch the audit's
  9-file scope spine.
- Integrator heals disclosed in the merge message: census re-aims
  (rows 1_202 / decls 1_415 / defect-site base 1_351 / loc 171_560)
  and the two fused .gitignore splits -- all byte-verified TRUE.

## VERDICT: CLEAN -- 0c / 0M / 0m / 1n

Every substantive claim re-derives at the merged tip and at the
review tip `3b8609481`. All five findings are real, reachable as
conditioned, and cited at exact file:line (one nit: F-PC-3's cited
range :1144-1157 excludes the `push_free` at :1163 that its text
names -- the coalesce loop actually spans :1147-1159). The honest
negatives hold under attack; the records are honest. One nit-class
records finding (F-PC-REV-1): the audit pin's re-aimed census
literals are already displaced by merges #788/#789 -- the module
reads 8 green + 6 red at review tip, not the 9 + 5 disclosed at
merge.

## Hostile method (nothing trusted)

- **Scope bridge:** kernel/src delta `9f220a464` -> `3b8609481` =
  `{arch/x86_64/interrupts.rs, arch/x86_64/syscall.rs,
  ipc/endpoint.rs, mm/usercopy.rs}` -- all corr-w25-fix-fault-entry-rev
  heals; zero bytes in the audit's 9-file scope spine. Every source
  claim transfers verbatim.
- **Union fidelity** (evidence merge-fidelity.txt): P1->M kernel/src
  delta EMPTY; the full P1->M touched set is exactly the 10 declared
  records surfaces (.gitignore, TRACK-U, AUDIT_FINDINGS,
  AUDIT_PMM_CDT.md, evidence x3, sidecar, lib.rs, pin). P2->M
  kernel/src entries are all already in merge-base..P1 (absorbed
  integration content, not integrator edits). Junction supersessions
  verified: the `| rev-w25-fix-irq-ipi |` row text update and the
  three F-IIRQ-REV rows flipped `corr pending|OPEN` ->
  `corr-w25-fix-irq-ipi-rev|MERGED (PR #784)`; both fused .gitignore
  negation lines split correctly (the fix-vspace sidecar negation now
  appears three times by union -- cosmetic, not harmful).
- **F-PC-1 (M) re-derived** (evidence pc-sites.txt): pmm.rs:1136
  verbatim. Strengthened: the `else if self.free_list_contains` arm
  at :1133 under `cover[ci].2 == 0` is DEAD BY CONSTRUCTION --
  `finalize_detector` `continue`s on carve refusal WITHOUT writing
  `cover[seg]` (:933-935), so an uncovered segment has no cover
  entry at all and `cover_index` yields None; and no recorded entry
  can carry map==0 (allocate() never hands out page 0 on a sane
  UEFI map). Frees into an uncovered segment therefore reach only
  the :1136 arm, which requires `detector_disabled` -- false whenever
  `carved > 0` (:956). Zero checks run: a double-free inside the
  segment is accepted, the frame is pushed twice, and allocate()
  double-issues it. Reachability proven concrete: a contiguous
  managed span needing span-map order >= MAX_ORDER (>~32 GiB;
  `pages > 1024` at :925-930) beside any carved segment, or any
  finalize-time `allocate(ord)` refusal (fragmentation/OOM).
  Severity (M) honest -- silent double-issue is the exact class the
  detector exists to kill. Curiosity, not a defect: under a hostile
  boot map claiming page 0 Usable, a carve landing on phys 0 makes
  that segment's entry `(s,e,0)` and the dead arm wakes -- it then
  does the documented fallback walk for that segment only.
- **F-PC-2 (m) re-derived:** `range_managed` :780 and `cover_index`
  :789 both use unchecked `addr + size <= e`; a free near u64::MAX
  wraps end ~0 and passes `addr >= s && end <= e`. The wrapped range
  then reaches `mark_block`'s index arithmetic `(addr - seg_start) /
  PAGE` :840 -- a wild index. The OOB nibble READ via `nibble_at`/
  `frames_marked_allocated` is unconditional once a wild free is
  admitted; the wild WRITE (`set_nibble`) fires when the garbage
  nibble reads 0xF (order check skipped) or a matching order+1; the
  wild phys lands on a free list via `push_free`. No earlier bound
  stops it: the `addr & (size-1)` alignment check passes for aligned
  wild addresses and `range_managed` itself is the wrapped oracle.
  Severity (m) honest -- today only registry/buggy callers can name
  wild addrs, matching the F-CLASS-2-3 precedent family.
- **F-PC-3 (m) re-derived:** the coalesce loop (:1147-1159) merges
  `current_addr.min(buddy)` whenever `remove_free` takes the buddy --
  no segment check; `push_free` :1163 publishes the straddler.
  Straddler formation needs two managed segments touching at B with
  `B mod 0x2000 == 0x1000` for an order-0 merge (generalizes:
  `B mod 2^(ord+12) == 2^(ord+11)`); reservation-clipped pieces are
  hole-separated so it needs genuinely touching Usable entries --
  reachable on real UEFI maps. The straddler is then unmarkable
  (`cover_index` None -> silent return :830-834), unfreeable
  (`range_managed` false -> NotOwned), and its frames read nibble-0
  while allocated -- permanent leak + detector divergence, and it can
  never be double-issued (both segs' nibbles stay free so allocate()
  can re-list the constituent blocks only after a stray free --
  bounded damage, honest (m)).
- **F-PC-4 (n) re-derived:** all five space.rs dec sites verbatim
  (:6161/:6258/:11397/:17540 saturating_sub; :9183 install arm) and
  the :6156 remove-before-:6161 ordering; incs :6067/:6227.
  Over-dec clamps at 0 silently; the frame-miss Err arm after
  `mappings.remove` strands the imbalance signal; the :9183 install
  arm can commit a SharedDmaInstall with no retention. (n) honest --
  each element needs a second bug to matter.
- **F-PC-5 (n) re-derived with a mechanism correction
  (conservative-ward):** `unmanage_range` overflow arm :875-879
  keeps the carved map pages managed when the managed list is full
  (64). The audit doc says the map pages' nibbles read "order+1" --
  they actually read 0xF (ORDER_UNKNOWN_NIBBLE): the carve seeds the
  map 0xFF (:941) and `mark_block` during the carve's allocate()
  cannot see `cover[seg]` (written at :948 AFTER the allocate), so
  the pages stay 0xF. Effect is slightly worse than stated: the
  stray free's `recorded_order` check is SKIPPED (0xF ==
  ORDER_UNKNOWN), so the map frames are accepted with ANY order --
  and `mark_block(.., false)` on the accepted free writes nibbles
  INSIDE the live map array itself (the map's frames' nibbles live
  in the map), so detector self-corruption begins at the accepted
  free, not only at reissue. Same defect, same severity, honest
  direction.
- **Audit defect pins non-tautological:** each asserts a real
  healable state -- pc1 the absence of `self.detector_disabled &&
  self.free_list_contains` in free()'s window; pc2 the absence of
  `addr + size <= e` in the oracles; pc3 a `range_managed`/
  `cover_index` consult inside the coalesce window; pc4 the absence
  of the bare `saturating_sub(1)` dec literal; pc5 the absence of the
  "bitmap pages stay managed" comment arm. All five are currently
  red because the defects live; none is a tautology. Brittleness
  note (convention-consistent, not a finding): pc5's needle is a
  comment literal -- a comment reword greens it without a heal;
  pc1/pc2 needles are expression-order brittle.
- **Honest negatives attacked -- all hold** (evidence
  findings-rederived.txt): untyped retype checked arithmetic
  (`checked_add`/`ok_or` on every extent, untyped.rs); registry
  generation machinery gen-exact on install/remove; CDT mint/sweep
  bounded worklists with generation-exact clears; lock order
  CAP_SPACE -> PMM one-directional (pmm.rs acquires no other lock);
  frame lifecycle free-before-slot-clear with unmap fail-closed; A3
  destruction ordering; retype abort atomicity -- every fallible arm
  after the watermark move routes `abort_retype` (:3426/:3439/:3461/
  :3472/:3489/:3506) and the derived edge is revoked on the
  insert-fail legs (:3469 covered, :3506 non-covered) -- no orphaned
  product edge; IoMem retype arm fail-closed on Non-RAM (:3205-3215);
  revoke sweep `take()`+bounded; SYS_CNODE_REVOKE scoped sweep;
  foreign-untyped disjointness mint guards (F-UR-4/6) present.
- **Missed-defect hunt** (free/alloc/coalesce/cover machinery):
  candidates re-derived and excluded -- `init()` re-init keeps stale
  `free_lists`/`total_frames` (host-harness-only, cosmetic);
  `verify_reservations`'s `frame + size` unchecked add (:633) is
  diagnostic-only over registry-valid frames; an exact unmanage
  split leaves a `(e,e)` dead managed slot (slot waste only);
  `free_frames` accounting is symmetric across coalesce; the
  straddle generalizes per-order (same class). No worse missed
  defect found.
- **Census re-derivations** (evidence census-rederived.txt; all
  match): at merge `9f220a464` -- TRACK-U `| ` rows 1_202, lib.rs
  `pub mod ` decls 1_415, `fn defect_` sites 1_359 (base 1_351 +
  audit's own 8), kernel/src dir_loc 171_560 (.rs-only: 250 files,
  1 unterminated). At review tip `3b8609481` -- 1_204 / 1_417 /
  1_372 / 171_670. Note: the doc's "(252 files, 2 unterminated) =
  171,585" is the all-file count (includes non-.rs blobs like
  font8x16.raw) -- true under its own counter; the pin asserts the
  .rs-only dir_loc convention.
- **Gate re-run** (evidence gate-rerun.txt): `--lib
  r_audit_pmm_cdt` at review tip yields "8 passed; 6 failed" -- the
  five declared expected-red defect pins plus
  `census_re_derived_at_pin_point` (left 1204, right 1202) --
  ambient drift, F-PC-REV-1. `lane_records_admitted` stays green via
  the `successor_admits` hatch (both successor lanes admitted).
- **Records honesty** (evidence records-verified.txt): TRACK-U
  `| audit-pmm-cdt |` row present and honest; lib.rs x3 admits
  correctly seated (sorted MODS + sorted ROWS + END decl);
  .gitignore brace + unbraced twins + sidecar negation all present
  with newlines; evidence dir's 3 files live-true; AUDIT_FINDINGS
  F-PC-1..5 rows carry honest attributions (fix lane pending | OPEN).

## Findings

- **F-PC-REV-1 (n)** -- ambient verbatim-admit drift: the audit
  pin's `census_re_derived_at_pin_point` asserts the integrator's
  merge-time literals (TRACK-U 1_202 / decls 1_415 / defect-site
  base 1_351 / kernel/src loc 171_560); merges #788/#789 displaced
  all four cells (live at review tip: 1_204 / 1_417 / 1_364 base /
  171_670), so the module reads 8 green + 6 red at review tip rather
  than the merge-time 9 + 5. Integrator-owned re-aim class -- the
  same ambient drift charged as F-IE-REV-1; census cells are
  literal-count asserts by design, so this is chronological
  displacement, not an audit error in substance. Expected-red pin
  `defect_n_pcrev1_audit_census_literals_drift` asserts the
  re-aimed state (the audit pin's literals equal the live recomputed
  counts) -- red until the integrator re-aims, drifting red again on
  each subsequent merge as designed.

## Residuals

- F-PC-1..5 remain live defects owned by a future fix lane (per the
  ledger); this review verified reachability and mechanism on the
  merged tree and did not re-litigate severities.
- F-PC-3's cited range (:1144-1157) excludes the `push_free` at
  :1163 its text names -- citation nit, mechanism exact.
- F-PC-5's derivation labels the map pages' nibbles "order+1"; they
  read 0xF (unknown) -- acceptance is easier than stated (any order).
  Doc imprecision, not a verdict change.
- `defect_pc5` pins a comment literal ("bitmap pages stay managed")
  -- a reword greens it without a heal; pc1/pc2 needles reorder-
  brittle. Verbatim-needle convention; nit only.
- F-PC-1 conditioning is real (refused carve: >~32 GiB contiguous
  span or finalize-time allocate failure); F-PC-3's needs touching
  Usable segments at the right parity -- severities already account.

## Pins

`kernel/tests/r01a-host/src/r_rev_w25_audit_pmm_cdt.rs` -- green
re-derivation/bookkeeping pins + 1 expected-red
`defect_n_pcrev1_*` pin asserting the corrected census-literal
state (red until the integrator re-aims). TRACK-U END row
`| rev-w25-audit-pmm-cdt |` seated pair-adjacent after
`| audit-pmm-cdt |`; lib.rs x3 (sorted MODS + pair-adjacent ROWS +
END decl). Gates, verbatim tails, paired-suite attribution and
evidence pointers live in
`kernel/logs/solo-integration/rev-w25-audit-pmm-cdt.cmd.txt` +
`kernel/logs/rev-w25-audit-pmm-cdt/`.
