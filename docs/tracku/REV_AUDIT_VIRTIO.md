# rev-audit-virtio -- hostile re-verification of the w25-audit-virtio merge (PR #859)

**VERDICT: SOUND -- 0c/0M/0m/1n.**

Reviewed object: merge `a61d633ea6ac57cf7fc20e3ff9b7043556402dbb`
(PR #859, w25-audit-virtio; parents `f69a382c6` integration /
`496b66c94` audit lane tip; merge-base `f36095297` = the audit's own
pinned base; verdict at mint time 0c/1M/3m/2n, minting F-VIO-1..6).
Reviewed at fused tip `c65a3bfff` (post-#870), with the corrective
corr-w25-virtio (#862 `92e985dd4`), its review rev-corr-virtio (#867
`9fac81416`, SOUND 0c/0M/0m/1n) and the F-CV-REV-1 cure corr-cvrev
(#868 `98fcdc53a` + review #869) all landed in between.

Method: every claim re-derived from git objects and live blobs --
never trusted from the records. Hostile, byte-level.

## 1. Findings re-derivation (F-VIO-1..6)

Each cited defect text verified REAL at the audit merge-time code
(blob `f36095297`, identical on both parents for kernel/src):

- **F-VIO-1 (M)** REAL. `handoff.rs:201-208` holds the unfiltered
  scan `table.iter().flatten().any(|e| e.bdf == bdf)` (:201-203),
  `slot.is_none()` fill (:204-208) and `DuplicateBdf` -- and
  `table[idx] = None` appears NOWHERE in the base file, so a revoked
  entry is a permanent tombstone (hotplug dead after 4 lifecycles).
- **F-VIO-2 (m)** REAL. `mint_device_capability` (:304-329) reads
  `entry.handed_off` (:317) under the lock; `mark_handed_off`
  (:331-339) sets `e.handed_off = true` (:336) in a separate
  acquisition; callers cap/space.rs mint :4132 / mark :4165.
- **F-VIO-3 (m)** REAL. transport :166-172 returns `InvalidCapList`
  on ANY `PCI_CAP_ID_VNDR` cap with `cap_len < 16`, before cfg_type
  can disambiguate -- legal 3..15-byte vendor caps abort enum.
- **F-VIO-4 (m)** REAL. packed `walk_indirect` (:832-854) has
  `entries = table_len / PACKED_DESC_SIZE` with no alignment or
  entry-count guard; split carries both (queue/chain.rs :26
  `MAX_INDIRECT_ENTRIES = 65_536`, :1529 `IndirectAddressMisaligned`,
  :1533 `IndirectEntryCountTooLarge`). `~4GiB` validate_range claim
  checks out (u32 table_len).
- **F-VIO-5 (n)** REAL. `compute_notify_offset` (:239-257/258)
  bounds only by the BAR grant, never `notify.length`.
- **F-VIO-6 (n)** REAL. teardown retires active/queue_armed/
  queue_notify_offset/armed_queue_idx (:675-678) but leaves
  `iommu_domain`, `window`, `handed_off` stamped -- on the
  never-freed entry per F-VIO-1.

Healed shapes re-derived live at the tip (corr-w25-virtio #862):
`table[idx] = None` + `entry.window = None` +
`entry.handed_off = false` inside teardown (:693-699 live);
`handed_off = true` inside the mint region under the same lock hold;
`cap_len < 16 { continue }` short-cap skip with the walk link
advanced (`self_loop` handling) + `rel >= u64::from(notify.length)`
doorbell bound in transport; `IndirectAddressMisaligned` +
`IndirectEntryCountTooLarge` + `require_aligned_to` +
`MAX_INDIRECT_ENTRIES` import in packed/chain.rs.

All six `defect_vio_*` pins GREEN via real literals at the tip; the
six defect fn bodies are byte-verbatim audit-merge -> tip (the
corr/cvrev edits touched comments + census cells only).
Ledger rows F-VIO-1..6 all read `| corr-w25-virtio | MERGED |`
(rows :880-885), unique ids, honest status (the merge is an
ancestor of the fork).

## 2. Union-honesty of the merge

- P1 -> merge: ZERO minus-lines on TRACK-U, lib.rs, .gitignore,
  AUDIT_FINDINGS. Keep-both clean.
- P2 -> merge: exactly ONE dropped line on TRACK-U -- the
  `corr-w25-sched-nits` row's stale form; the merge kept P1's
  F-SN-REV-1-cured version byte-verbatim. Honest content
  supersession, not union-eat. Zero drops on lib.rs, .gitignore,
  AUDIT_FINDINGS.
- Audit pin P2 -> merge delta = exactly 9 added lines (3 numeric
  swaps + 6 `Re-aim (integrator)` comments) and 3 dropped assert
  lines -- the disclosed census re-aim only. Constants 1_265 /
  1_479 / 1_644 match the merge-time recount exactly.
- `AUDIT_VIRTIO.md` + `sites.txt` + `census.txt` + `suite.log` +
  `audit-virtio.cmd.txt` reached byte-intact (new-file additions).
- Merge commit message discloses the union + re-aim correctly.
- Marker scan clean on both edges and inside the reviewed blobs.

## 3. Census-cell integrity

Every Re-aim cell re-derived at its real write point:

- Audit merge blob: rows 1_265 / decls 1_479 / sites 1_644 /
  kernel/src 175_459 / virtio 15_354 / spine 8_608 -- matches the
  pin's integrator-re-aimed asserts EXACTLY.
- Corr lane tip `348486770` (the corr re-aim's write point):
  1_267 / 1_481 / 1_654 / 175_538 / 15_433 / 8_687 -- matches the
  pin's `Re-aim (corr-w25-virtio)` asserts EXACTLY. At the corr
  merge these were already ambient-stale by the fused
  corr-w25-component leg (+1/+1/+0/+225 -> 1_268/1_482/1_654/
  175_763): disclosed post-window drift, not fabricated literals.
- Live at fork `c65a3bfff`: 1_276 / 1_490 / 1_681 / 175_763 /
  15_433 / 21_661. Drift since the corr re-aim = +9 rows / +9 decls
  / +27 sites / +225 src, all successor-attributable (#861,
  #863-#866, #867-#869 chains, w25-audit-platform #870).
  `census_re_derived_at_pin_point` red at tip -- the standard
  integrator-owned ambient class (disclosed by prior lanes too).
- The audit lane's own authored cells were exact at its pin point
  (census.txt receipt differs by one line vs the pin convention --
  receipt `wc -l` vs pin `lines()` convention; the pin is the
  normative count and was exact).

## 4. Ledger hygiene

- F-VIO-1..6: canonical, unique, sequential, `MERGED` tails honest.
- Pre-existing duplicate ids elsewhere (F-VR-1..5, F-SCHED-13
  collisions across sections) verified present ALREADY at
  `f36095297` -- ambient ledger state predating this merge, not
  introduced by it; NOT minted (out of the merge's delta scope).
- Pre-existing OPEN rows (F-VWS-CORR-REV-1, F-SSR-REV-1) verified
  still OPEN -- unrelated to this merge.
- F-CV-REV-1 (rev-corr-virtio's finding on this same pin's census
  comment) reads `| corr-cvrev | MERGED |` -- see below.

## 5. Standing heal confirmed, NOT re-minted

The corr lane's sites re-aim comment previously claimed "+10 defect
sites fused after fork; this lane's pin adds zero `fn defect_`
occurrences" -- the honest decomposition was +9 unreaimed fused
sites (rev-corr-u31r1-records, inside the corr lane's base) + 1
SELF-AUTHORED site (the comment's own backticked `fn defect_`
literal raised the audit pin's count 7 -> 8) + 0 from
corr-w25-component (assembled needles). rev-corr-virtio (#867)
minted it as F-CV-REV-1 and corr-cvrev (#868) already cured it --
the comment now reads "+9 defect sites fused ... +1 self-authored"
with the needle kept and the constant 1_654 verbatim. Confirmed
live; NOT re-minted here.

## 6. Minted finding

**F-AV-REV-1 (n)** -- Teardown cite windows end one line short of a
quoted write. Every teardown cite in the minted record ends at
:677 -- `handoff.rs:668-677` on the F-VIO-1 and F-VIO-6 ledger Site
cells and `handoff.rs:675-677` twice in `AUDIT_VIRTIO.md` -- but
the fourth retire write the prose quotes,
`entry.armed_queue_idx = 0`, sits at :678 in the pre-heal blob
(the other three writes are :675-677). The mechanism verifies
(the first three retire writes + the absent `table[idx] = None`
are exactly as described); only the cite window is imprecise --
same records-precision class as F-SNL-REV-1 / F-AC-REV-1. Heal:
re-point the four cites to enclose :678 (e.g. :668-678 /
:675-678 at the pre-heal blob) or to the live positions
(`armed_queue_idx` is :688 at tip).

Armed-RED pin: `defect_n_avrev1_teardown_cite_window_short` in
`kernel/tests/r01a-host/src/r_rev_audit_virtio.rs` -- asserts every
teardown-region cite (lo >= 600) encloses `armed_queue_idx` on the
base or live blob.

## Ambient disclosures (verified, NOT minted)

- `r_audit_virtio::census_re_derived_at_pin_point` red at tip --
  wants the corr-lane-tip values 1_267/1_481/1_654/175_538 vs live
  1_276/1_490/1_681/175_763: pure successor-fusion drift
  (integrator-owned re-aim class, also disclosed by
  rev-corr-virtio).
- `r_audit_virtio_dev::lexical_recount_matches_doc` red -- live
  vmm_smoke recount 61_927 vs pinned 60_771 (pre-existing drift,
  zero window bytes; out of this review's scope).
- TRACK-U row-count convention `wc -l` vs `.lines()` differs by
  one on unterminated files; pin convention is normative.

## Records

- Pin: `kernel/tests/r01a-host/src/r_rev_audit_virtio.rs`
  (17 tests: merge identity, six-finding re-derivation, healed
  literals, defect-pin verbatim + green, union junctions, ledger
  canonical, census at merge + at corr tip + live, F-CV-REV-1
  confirm, ambient attribution, markers, END chronology,
  records-only window, bookkeeping + US-ASCII, 1 armed defect pin,
  abi-freeze observed).
- Doc: this file. TRACK-U: `| rev-audit-virtio |` END row.
- lib.rs: sorted MODS seat (`r_rev_audit_sched` < it <
  `r_rev_cnode_gates_d1`), pair-adjacent ROWS (`| rev-corr-virtio |`
  then this row), END decl + lane comment.
- .gitignore: `!kernel/logs/rev-audit-virtio/**/*.{log,txt}` +
  unbraced twins + `!kernel/logs/solo-integration/rev-audit-virtio.cmd.txt`.
- Evidence: `kernel/logs/rev-audit-virtio/`; sidecar:
  `kernel/logs/solo-integration/rev-audit-virtio.cmd.txt`.
