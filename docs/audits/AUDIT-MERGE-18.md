# AUDIT-MERGE-18 -- first-parent merge-fidelity audit, `00321abc6..11f4f700c`

**Lane:** audit-merge-18 | **Branch:** `audit/merge-18` |
**Scope:** every merge on the first-parent chain of `wave1/integration`
between audit-merge-17-w1's coverage tip `00321abc6` and the tip
`11f4f700c` -- **7 merges + 2 heal commits**. The brief's stated bound
`58183d6ad..HEAD` (the audit-merge-17 merge itself) is extended one step
earlier to cover the two stragglers that landed on integration between
audit-17's coverage tip and its own merge -- `794a0ecaa` (the
feat/w17-cfg-decode-garbage merge; the source of the .gitignore leak the
named heal `7618c9ba7` stripped) and `58183d6ad` (the previous audit's
own merge, covered here exactly as audit-17 covered audit-16's merge at
`cd4ebf7d7`). The no-suffix `audit-merge-18` artifact namespace is free:
the parion line ends at audit-merge-14 and 15..17 exist only as `-w1`.

**Window-opening context.** The window opens on audit-merge-17-w1's
coverage tip `00321abc6` (the rdmsr window-check heal); the first merge
inside is `794a0ecaa` (feat/w17-cfg-decode-garbage). The pin crate
compiles throughout the window.

## Method

Same machinery as AUDIT-MERGE-1..17-W1, per merge (P1 = first parent,
P2 = merged tip, B = merge-base): multiset-subtraction added-line
survival on every contested file, resolve-to-one-side census, file-drop
census, uncontested fidelity (side-only files byte-identical to the
changing side), surplus-line scan (present in result, in neither
parent), and the line-start conflict-marker scan
`^(<{7}|>{7}|\|{7})|^={7}$` (plus nested `>`-doubled forms) over every
merge result and the tip.

1. **Added-line survival** -- zero content lines lost on every contested
   file at every merge in the window with two exceptions: the
   `794a0ecaa` .gitignore hunk (its "lost" lines are the intended
   dedup of the doubled rev-producer-absence negation pair plus the
   OLD c-AM17-1 block's inner marker lines, re-framed into a NEW
   committed conflict block -- c-AM18-1) and one `// sidecar` comment
   word in lib.rs at `5087c9bb0` (n-AM18-2, healed in-lane).
2. **Resolve-to-one-side census** -- zero at every merge; all 10
   contested file resolutions are true unions.
3. **File-drop census** -- zero across all 7 merges.
4. **Uncontested fidelity** -- byte-identical to the changing side
   everywhere (78 side-only file resolutions across the window, 0
   unfaithful).
5. **Union completeness** -- every TRACK-U row label, lib.rs
   decl/MODS/ROWS admit, and .gitignore negation from either parent
   present in the result: 0 missing at every merge. All six admitted
   MODS members and six ROWS members sit in correctly sorted position
   at their merge commits; the three pre-existing ROWS duplicate
   labels (`w5-sharedframe-nested`, `rev-w5-sharedframe-nested`,
   `corr-w2-choreo-pool-headroom`) are constant across the window --
   inherited class, not window-introduced.
6. **Committed conflict-marker scan** -- one real introduction:
   `794a0ecaa` committed a live diff3 block in .gitignore (c-AM18-1,
   the second .gitignore leak in two windows -- the brief's suspected
   "gitignore 61-70 class" recurrence). Every other merge clean at
   introduction and at result; screened classes in n-AM18-3.
7. **Semantic-union verification** -- `5087c9bb0`'s contested
   `vmm_smoke/src/linux_leg.rs` union verified both directions at the
   merge and at tip: the feat-side reset machinery (`W17R_STARVE_BOUND`
   :569, `w17r_pending` latch :4693, door arms) AND the integration-side
   machinery (the `VCPU_REG_RAX, v & 0xffff_ffff` / `VCPU_REG_RDX,
   v >> 32` reply pair :6574/:6594, the sole surviving `w15_slot_drains
   += 1` drain arm :7135) all live and non-dead.
8. **Re-derivation** -- every documented re-aim in the window
   re-derived live-honest: the six sorted MODS/ROWS admits, the
   merge-time `queue_staged(` `<= 7` census re-aim on
   r_rev_w14_console_echo.rs (live count 7), and the heal commit
   `bb51ff1de`'s pair re-aim (the recorded merge pair
   `a8a9741e7^1..a8a9741e7` carries ONLY review-surface bytes -- 6
   files: .gitignore, TRACK-U, REVIEW doc, sidecar, lib.rs, rev pin;
   zero kernel/src, shared/, tools/, vmm_smoke/).
9. **Census-arm dedup** -- `"init/src/loader.rs" =>` arm singleton at
   tip and live-honest (4,949 == `wc -l`); `pub mod` census +1 per
   pin-bearing merge (899 MODS members at tip; the inherited
   non-lane-label entries and the carried `r_urt_rev1` comment-text
   false positive are pre-existing, not window-introduced).
10. **Ledger-row dedup** -- TRACK-U `| `-row census walks 648 at
    `00321abc6` -> 653 at `11f4f700c` (+6 lane rows on integration:
    w17-cfg-decode-garbage, audit-merge-17-w1, w17-clean-reboot,
    w17-cfg-decode-garbage-rev, w17-clean-reboot-rev,
    deep-interrupt-audit; -1 via the m-AM17-2 dup heal riding the
    audit-17 lane's own fusion). END decls and END rows
    append chronologically at every merge.
11. **Review-leg zero-production-byte check** -- both rev legs' and the
    audit legs' own-branch deltas touch only review surfaces (pin,
    lib.rs, TRACK-U, .gitignore, docs/, kernel/logs/): zero kernel/src,
    shared/, init/ bytes. The feat/w17-clean-reboot leg touches
    vmm_smoke/ only (test-domain per convention).
12. **Stage-1/stage-2 clobber check (corr-w17-producer-absence)** --
    stage-1 (merged `fb0e66dda` last window) content all live at tip;
    stage-2 (`3b2cc2e0f`, merged `11f4f700c`) landed 3 files
    byte-identical with zero contested files. The suspected deep-audit
    x producer-rest overlap does not exist -- disjoint file sets.

## Per-merge table -- full window (deep-verified)

```
| merge | P1 | P2 | B | n1 | n2 | cont | rtp | drops | verdict/subject |
|-------|----|----|---|----|----|------|-----|-------|------------------|
| 794a0eca | 00321abc | ddf47aba | f86b3ae7 | 8 | 1 | 3 | 0 | 0 | feat/w17-cfg-decode-garbage (post-audit-17 straggler) -- TRACK-U + lib.rs unions complete; .gitignore union committed INSIDE a fresh diff3 conflict block (c-AM18-1); +1 END row 649 |
| 58183d6a | 7618c9ba | 2723ce1d | 7618c9ba | 0 | 3 | 0 | 0 | 0 | audit/merge-17-w1 (prev audit's own merge) -- P2-contains-P1 class: lane fused integration into itself, result == P2 tree; audit doc/pin/sidecar/row land; count stays 649 (own row +1, stale w16-pf-delivery dup -1 via the lane's m-AM17-2 heal) |
| 5087c9bb | 58183d6a | e23461e6 | 32c9bcca | 21 | 1 | 4 | 0 | 0 | feat/w17-clean-reboot -- unions complete on .gitignore/TRACK-U/lib.rs; linux_leg.rs semantic union verified both directions; ONE comment word dropped (n-AM18-2, healed in-lane); +1 END row 650 |
| a8a9741e | 5087c9bb | 2ce03d5b | ddf47aba | 16 | 1 | 3 | 0 | 0 | rev/w17-cfg-decode-garbage -- unions complete; review-leg zero production bytes; +1 END row 651 |
| 7e053873 | bb51ff1d | 5b7c9b7a | bb51ff1d | 0 | 2 | 0 | 0 | 0 | rev/w17-clean-reboot -- P2-contains-P1 class (rev lane fused integration at bb51ff1de); review files land byte-identical; +1 END row 652 |
| cb94c9f5 | 7e053873 | 0cdb01d5 | 7e053873 | 0 | 11 | 0 | 0 | 0 | audit/deep-interrupt-delivery -- P2-contains-P1 class (audit lane fused integration + the independent rev); report + evidence + pin land byte-identical; +1 END row 653 |
| 11f4f700 | cb94c9f5 | 3b2cc2e0 | 76249ead | 30 | 1 | 0 | 0 | 0 | corr/w17-producer-absence (rest) -- zero contested files; stage-2's 3 evidence files land byte-identical; stage-1 content verified live at tip; no END row (stage-1's row covers the lane) |
```

The window's two heal commits (non-merge, on the first-parent chain):

- `7618c9ba7` strips the diff3 block `794a0ecaa` committed into
  .gitignore -- verified honest: the result is the complete union minus
  marker framing (each negation present exactly once: rev-producer,
  corr-producer, w17-cfg-decode-garbage pairs all live at tip).
- `bb51ff1de` re-aims `r_rev_w17_cfg_decode_garbage.rs`'s
  `review_bookkeeping` from `diff --name-only IMPL_HEAD` (which
  post-merge sees other lanes' production bytes) to the recorded merge
  pair `a8a9741e7^1..a8a9741e7` -- verified honest: that pair diffs to
  exactly the 6 review-surface files, zero production bytes.

### Contested files -- manual verification

- **TRACK-U-NATIVE-USERLAND.md** (contested at 794a0ecaa, 5087c9bb0,
  a8a9741e7) -- label census vs both parents: zero missing at every
  merge. The 58183d6ad union kept the lane's m-AM17-2 heal (one
  w16-pf-delivery copy, the corr-updated "Four" text) -- the
  stale-copy drop is the documented heal, not a fidelity loss. END
  rows append chronologically at tip (..., w17-cfg-decode-garbage,
  audit-merge-17-w1, w17-clean-reboot, w17-cfg-decode-garbage-rev,
  w17-clean-reboot-rev, deep-interrupt-audit).
- **kernel/tests/r01a-host/src/lib.rs** (contested at 794a0ecaa,
  5087c9bb0, a8a9741e7) -- MODS/ROWS sorted inserts union-faithful;
  END-decl junctions union-complete and chronological at tip (...,
  r_corr_w17_producer_absence, r_w17_cfg_decode_garbage,
  r_audit_merge17_w1, r_w17_clean_reboot, r_rev_w17_cfg_decode_garbage,
  r_rev_w17_clean_reboot, r_deep_interrupt_audit). One dropped comment
  word at 5087c9bb0 (n-AM18-2, healed in-lane).
- **.gitignore** (contested at 794a0ecaa, 5087c9bb0, a8a9741e7) --
  every parent negation present at every result. At 794a0ecaa the
  union text is correct but arrives wrapped in a committed diff3
  block (c-AM18-1; healed by integrator commit 7618c9ba7). The
  5087c9bb0 union mid-inserts the w17-clean-reboot negation ahead of
  the rev-w16-pf-delivery pair -- ordering is semantically free.
- **vmm_smoke/src/linux_leg.rs** (contested only at 5087c9bb0) --
  true semantic union, verified both directions (section below).
- **kernel/logs + docs/\*** (side-only files across the window) --
  byte-identical to the changing side everywhere.

### The semantic union at `5087c9bb0` (feat/w17-clean-reboot)

Both parents edited `vmm_smoke/src/linux_leg.rs` since base
`32c9bcca8`: P1 carried the post-fb0e66dda producer-absence machinery
(RDX reply pair + the sole surviving drain arm + the w15_inj_in_flight
flag), P2 carried the reset/commit machinery. The result is a real
union -- every named mechanism live and non-dead at the merge and at
tip:

- **Reset doors + pending latch** (P2-side): `W17R_STARVE_BOUND: u64 =
  512` :569; `w17r_pending` latched at the three door arms (:5943
  class) and cleared by the top-of-loop commit (:4715/:4719/:4874).
- **Reply pair** (P1-side): `VCPU_REG_RAX, v & 0xffff_ffff` :6574 +
  `VCPU_REG_RDX, v >> 32` :6594 -- the corrected EDX:EAX write shape.
- **Drain arm** (P1-side): `w15_slot_drains += 1` survives exactly once
  at :7135 -- the merge did not resurrect the deleted loop-head
  duplicate.
- **Merge-time re-aim honesty**: the `queue_staged(` census on
  r_rev_w14_console_echo.rs was re-aimed in-merge to `<= 7` (the w17r
  staged-feed sites); live count at tip is exactly 7.

**Both parents' mechanisms present and non-dead at tip.**

## Findings

**c-AM18-1 (c) -- committed conflict markers in .gitignore at
`794a0ecaa`.** The feat/w17-cfg-decode-garbage merge committed a live
diff3 conflict block verbatim (result lines 61-70): `<<<<<<< HEAD`,
the union'd rev-producer + corr-producer negations, `|||||||
f86b3ae70`, `=======`, the cfg-decode negation pair, and `>>>>>>>
origin/feat/w17-cfg-decode-garbage`. The union semantics INSIDE the
framing were honest (the doubled rev-producer pair dedup'd to one
copy, every negation kept) but the marker bytes were committed -- the
c-AM17-1 class recurring on the very next contested .gitignore merge,
exactly the "second diff3 hunk" the brief suspected. The window's only
real marker introduction. **Already healed in-window by the
integrator's own `7618c9ba7`** -- verified complete: the healed result
is the honest union minus marker framing; every negation present
exactly once at tip. Zero functional effect (.gitignore negations
don't gate the build) but per doctrine leaked markers are critical
class.

**n-AM18-2 (n) -- one `// sidecar` comment word dropped at
`5087c9bb0`.** P1's lib.rs carried two identical bare `// sidecar`
comment lines (in the rev-w17-inject-starvation and
w17-cfg-decode-garbage END-decl blocks); the union emitted one -- the
cfg-decode decl block's copy was dropped (P1-only block, comment text
only, zero semantic effect, no pin consequence). **Healed in-lane:**
the word restored verbatim at its P1 position carrying
`/* heal (audit-18) */`.

**n-AM18-3 (n) -- screened marker classes.** At tip: 1,703 line-start
`|||||||`-family serial-data lines under kernel/logs (live
boot/carrier output -- the sanctioned `WARNING`-style class), the
manifest-pinned ABI-FREEZE base marker (`docs/ring0/ABI-FREEZE-1.0.md`
`||||||| ee1cbf3a`), binary hits in the fuzz corpus, and narrative
quoting in docs. Zero real markers at tip.

**n-AM18-4 (n) -- sanctioned in-merge re-aims, all re-derived
honest.** `5087c9bb0` carried the merge-time `queue_staged(` census
re-aim to `<= 7` (live at tip). The heal commit `bb51ff1de` re-aimed
`review_bookkeeping` to the recorded merge pair -- re-derived: the
pair contains only review bytes. Audit-17's own census literals
(649 rows / 119 users) were honest at its merge commit; their
subsequent drift is n-AM18-7.

**n-AM18-5 (n) -- the P2-contains-P1 merge class, three instances.**
`58183d6ad`, `7e0538733`, `cb94c9f57` each have B == P1 (the lane had
fused wave1/integration into itself before merging back): result ==
P2-side trees byte-identical, zero contested files. Legitimate fusion
shape, not dropped legs.

**n-AM18-6 (n) -- corr-producer-rest two-stage delivery intact.**
Stage-1 (merged `fb0e66dda` last window): the corrected RDX reply
pair, the sole drain arm, the corr doc, the REVIEW corrective
addendum, and the pin file are all present and live at tip -- nothing
from stage-1 was clobbered by stage-2. Stage-2 (`3b2cc2e0f`) landed
its 3 evidence files byte-identical at `11f4f700c` with zero
contested files; the briefed deep-audit x producer-rest file overlap
does not exist (disjoint sets: audit evidence vs corr logs/sidecar).

**n-AM18-7 (n) -- integrator-owned census drift (expected-red
class).** Audit-17's pinned literals drift across this window: the
TRACK-U `| `-row census 649 -> 654 with this lane's END row (the
window added 4 lane rows + this lane's), and the central-table users
census 119 -> 120 (this lane's pin file joins via `expected_count`).
Sibling literal asserts left as-is per the integrator-owned
convention -- classified in the sidecar, not chased.

## Verdict

**1c/0M/0m/6n** -- one critical conflict-marker leak (c-AM18-1), the
second consecutive window where the union resolver committed diff3
framing in .gitignore; integrator-healed at `7618c9ba7` before this
lane, verified complete. One dropped comment word healed in-lane
(n-AM18-2); five further notes. No dropped legs, no lost content
lines, no silent rewrites, and the `5087c9bb0` linux_leg union
verified both directions at tip.

Pins: `kernel/tests/r01a-host/src/r_audit_merge18.rs`. Ledger row:
TRACK-U END. Sidecar: `kernel/logs/solo-integration/audit-merge-18.cmd.txt`.
