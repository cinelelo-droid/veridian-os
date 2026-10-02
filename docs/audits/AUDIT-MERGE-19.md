# AUDIT-MERGE-19 -- first-parent merge-fidelity audit, `11f4f700c..013e2f52d`

**Lane:** audit-merge-19 | **Branch:** `audit/merge-19` |
**Scope:** every merge that landed on the `wave1/integration`
first-parent line between audit-merge-18's coverage tip `11f4f700c`
and the tip `013e2f52d` -- **11 merges + 2 heal commits + 2 fast-forward
lane landings**. The window's shape differs from every prior audit
window: two lanes (ext-reset-correctness, corr-deep-audit) fused
`wave1/integration` into themselves and landed by fast-forward, which
re-chains six of the window's merges into second-parent ancestry of
the tip (n-AM19-4). All 11 are covered regardless -- each was a
first-parent merge of the integration line when it landed. The
no-suffix `audit-merge-19` namespace is free: the parion line ends at
audit-merge-14, 15..17 exist only as `-w1`, and audit-merge-18 landed
no-suffix on this same line.

**Window-opening context.** The window opens on audit-merge-18's
coverage tip `11f4f700c` (the corr-producer-rest merge); the first
merge inside is `9efd6aeb0` (feat/w18-starve-bound). The pin crate
compiles throughout the window.

## Method

Same machinery as AUDIT-MERGE-1..18, per merge (P1 = first parent,
P2 = merged tip, B = merge-base): multiset-subtraction added-line
survival on every contested file, resolve-to-one-side census,
file-drop census, uncontested fidelity (side-only files
byte-identical to the changing side), surplus-line scan (present in
result, in neither parent), and the line-start conflict-marker scan
`^(<{7}|>{7}|\|{7})|^={7}$` (plus nested `>`-doubled forms) over
every merge result and the tip.

1. **Added-line survival** -- zero content lines lost on every
   contested file at every merge in the window except one recurring
   mechanical class: the union resolver ate END-decl comment-template
   lines at three of the four END-admit merges -- 10 lines total
   (7 `//` comment lines + 3 blank separators across 4 decl blocks).
   All healed in-lane, marked `heal (audit-19)` (n-AM19-1).
2. **Resolve-to-one-side census** -- zero at every merge; all 34
   contested-file resolutions are true unions.
3. **File-drop census** -- zero across all 11 merges.
4. **Uncontested fidelity** -- byte-identical to the changing side
   everywhere (353 side-only file resolutions across the window, 0
   unfaithful).
5. **Union completeness** -- every TRACK-U row label, lib.rs
   decl/MODS/ROWS admit, and .gitignore negation from either parent
   present in the result: 0 missing at every merge (34 label-set
   checks, both directions). All ten admitted MODS members and ten
   ROWS members sit in correctly sorted position at their merge
   commits; the three pre-existing ROWS duplicate labels
   (`w5-sharedframe-nested`, `rev-w5-sharedframe-nested`,
   `corr-w2-choreo-pool-headroom`) and the eight pre-existing TRACK-U
   duplicate row labels are constant across the window -- inherited
   class, not window-introduced.
6. **Committed conflict-marker scan** -- ZERO real markers introduced
   at any merge and zero at tip: the first fully marker-free window
   in three audits (c-AM17-1 and c-AM18-1 were both committed diff3
   .gitignore blocks). Screened classes in n-AM19-3.
7. **Semantic-union verification** -- `4652a1706`'s contested
   `vmm_smoke/src/linux_leg.rs` union verified both directions at the
   merge and at tip: the integration-side w17r drain machinery AND
   the lane-side w18 syscall-census sensors + `take_ipi_kind` coexist
   (section below). `e742c2b14`'s contested kernel/src union verified:
   every corr-deep-audit mechanism site (rotate block, four
   requeue insert-front sites, seven drop-census prints, two vm.rs
   demote-ordinal arms) present at the merge and live at tip.
8. **Re-derivation** -- every documented re-aim in the window
   re-derived live-honest: the ten sorted MODS/ROWS admits, the
   `"init/src/loader.rs" =>` census arm singleton at 4,949 ==
   `wc -l`, init/src total 7,060, and both integrator heal commits'
   claimed death patterns (n-AM19-5).
9. **Census-arm dedup** -- `"init/src/loader.rs" =>` arm singleton at
   tip and live-honest (4,949); `pub mod` census +1 per pin-bearing
   merge (909 MODS members at tip, all unique).
10. **Ledger-row dedup** -- TRACK-U `| `-row census walks 653 at
    `11f4f700c` -> 663 at `013e2f52d` (+10 lane rows: w18-starve-bound,
    audit-merge-18, w17-userspace-bind, corr-w17-clean-reboot,
    w18-starve-bound-rev, ext-reset-correctness, corr-w18-starve-bound,
    w17-userspace-bind-rev, w18-syscall-census, corr-deep-audit), 664
    with this lane's row. END decls and END rows append
    chronologically at every merge.
11. **Review/audit-leg zero-production-byte check** -- both rev legs,
    both corr doc-only legs, and the audit-18 leg carry only
    review/audit surfaces (pin, lib.rs, TRACK-U, .gitignore, docs/,
    kernel/logs/): zero kernel/src, shared/, init/ bytes. The
    vmm_smoke touches are the sanctioned test-domain class.
12. **Surplus-line scan** -- zero lines present in any merge result
    and in neither parent: no in-merge hand edits anywhere in the
    window (every heal rides its own named commit).

## Per-merge table -- full window (deep-verified)

```
| merge | P1 | P2 | B | n1 | n2 | cont | rtp | drops | verdict/subject |
|-------|----|----|---|----|----|------|-----|-------|------------------|
| 9efd6aeb | 11f4f700 | a829f746 | bb51ff1d | 19 | 9 | 3 | 0 | 0 | feat/w18-starve-bound -- TRACK-U + lib.rs + .gitignore unions complete; +1 END row 654 |
| 8afd2f86 | 9efd6aeb | dcfc40c0 | 11f4f700 | 9 | 5 | 2 | 0 | 0 | audit/merge-18 (prev audit's own merge) -- TRACK-U + lib.rs unions complete; audit doc/pin/sidecar land; +1 END row 655 |
| 29173d78 | 8afd2f86 | acb2fecc | 58183d6a | 45 | 10 | 4 | 0 | 0 | feat/w17-userspace-bind -- unions complete on all four contested files (incl. linux_leg.rs); END-decl template drop on r_audit_merge18's block (n-AM19-1a, healed); +1 END row 656 |
| 2971f6f2 | 29173d78 | bb1a49ad | 7e053873 | 29 | 13 | 4 | 0 | 0 | corr/w17-clean-reboot -- unions complete incl. linux_leg.rs (w17r drain machinery lands); +1 END row 657 |
| f4cf7477 | 2971f6f2 | 9fda3f58 | 9efd6aeb | 22 | 6 | 3 | 0 | 0 | rev/w18-starve-bound -- unions complete; review-leg zero production bytes; +1 END row 658 |
| 4d4f9849 | 62939f94 | 2971f6f2 | 29173d78 | 22 | 13 | 3 | 0 | 0 | ext-reset-correctness self-fusion 1 -- lane fused integration 2971f6f29 in; unions complete; 658 rows (re-chains f4cf74778 + 2971f6f29 to 2nd-parent) |
| 84d9346d | 4d4f9849 | ab4bb929 | 2971f6f2 | 22 | 6 | 3 | 0 | 0 | ext-reset-correctness self-fusion 2 -- lane fused heal ab4bb929c in; unions complete; +1 lane row already in tree -> 659 |
| b0046d5d | df138936 | 83a7d128 | ab4bb929 | 23 | 9 | 2 | 0 | 0 | corr/w18-starve-bound -- TRACK-U + lib.rs unions complete; corr-leg zero production bytes; +1 END row 660 |
| f445de3f | b0046d5d | 6440b376 | 29173d78 | 42 | 6 | 3 | 0 | 0 | rev/w17-userspace-bind -- unions complete; END-decl template drop on r_corr_w18_starve_bound's block (n-AM19-1b, healed); +1 END row 661 |
| 4652a170 | adb70063 | 6ab19079 | 8afd2f86 | 51 | 9 | 4 | 0 | 0 | feat/w18-syscall-census -- unions complete incl. linux_leg.rs semantic union (verified below); END-decl template drops on two blocks (n-AM19-1c, healed); +1 END row 662 |
| e742c2b1 | 083310fc | 4652a170 | 2971f6f2 | 10 | 41 | 3 | 0 | 0 | corr-deep-audit self-fusion -- lane fused integration 4652a1706 in; unions complete; kernel/src corr sites verified (below); lane row in tree -> 663 |
```

Non-merge commits on the window's integration line:

- `ab4bb929c` (heal, between f4cf74778 and the ext-reset landing) --
  re-aims `r_rev_w18_starve_bound.rs`'s `review_bookkeeping` from the
  `9efd6aeb0..HEAD` span to the recorded merge pair
  `f4cf74778^1..f4cf74778`. Verified honest: the pair diffs to exactly
  6 review-surface files (.gitignore, TRACK-U, REVIEW doc, sidecar,
  lib.rs, rev pin), zero production bytes.
- `adb70063d` (heal, between f445de3f9 and 4652a1706) -- second re-aim
  of the same pin: direction (a) now diffs the working tree against
  `HEAD` only, not a pinned commit. Verified honest: pinned-commit
  diffs accumulate later merges' production bytes (at tip, a
  `f4cf74778`-pinned diff shows kernel/src/vmxrun.rs, vm.rs,
  tools/build-ext-reset-initramfs.sh, tools/linux-guest/, linux_leg.rs).
- `df138936c` -- ext-reset-correctness lane head, landed on
  integration as a fast-forward (no merge commit; the lane's
  self-fusions 4d4f98499 + 84d9346d3 carried integration content in).
- `013e2f52d` -- corr-deep-audit lane head, same ff shape after
  e742c2b14's self-fusion.

### Contested files -- manual verification

- **TRACK-U-NATIVE-USERLAND.md** (contested at every merge except
  8afd2f86b's TRACK-U-only hunk set -- 10 of 11) -- label census vs
  both parents: zero missing at every merge. END rows append
  chronologically at tip (..., w18-starve-bound, audit-merge-18,
  w17-userspace-bind, corr-w17-clean-reboot, w18-starve-bound-rev,
  ext-reset-correctness, corr-w18-starve-bound, w17-userspace-bind-rev,
  w18-syscall-census, corr-deep-audit).
- **kernel/tests/r01a-host/src/lib.rs** (contested at 10 of 11) --
  MODS/ROWS sorted inserts union-faithful; END-decl junctions
  union-complete and chronological at tip (same order). The recurring
  END-admit comment-template drop class is n-AM19-1 (healed in-lane).
- **.gitignore** (contested at all 11) -- every parent negation
  present exactly once at every result; NO marker introduction this
  window (the c-AM17-1/c-AM18-1 class did not recur).
- **vmm_smoke/src/linux_leg.rs** (contested at 29173d78c, 2971f6f29,
  4652a1706) -- true unions each time; the w17-userspace-bind DSDT +
  ipi machinery, the w17r drain machinery, and the w18 census sensors
  all coexist at tip.
- **kernel/src/arch/x86_64/vmxrun.rs + kernel/src/vm.rs** (contested
  only at e742c2b14, the corr-deep-audit self-fusion) -- every new
  mechanism site survives (enumerated below).
- **kernel/logs + docs/** (side-only files across the window) --
  byte-identical to the changing side everywhere.

### The semantic union at `4652a1706` (feat/w18-syscall-census)

Both parents edited `vmm_smoke/src/linux_leg.rs` since base
`8afd2f86b`: P1 (integration) carried the w17r bounded-drain
machinery from corr-w17-clean-reboot plus the rev-w18/vmm_smoke
surface, P2 carried the w18 syscall-census instrumentation. The
result is a real union -- every named mechanism live and non-dead at
the merge and at tip:

- **w18 census sensors** (P2-side): `struct W18Census` :1644, the
  stack-top pt_regs sampler admits (cs==0x33, nr<450, 24-slot table),
  `w18_frame_walk` :1801 with both call sites (:5584, :7649).
- **w17r drain machinery** (P1-side): `W17R_DRAIN_EXITS: u64 = 8`
  :580, `w17r_drain` declared :5165, bounded `while drain_n <
  W17R_DRAIN_EXITS` :5236, accumulate :5247, census print :8831.
- **`take_ipi_kind`** -- exactly 3 sites on each parent and in the
  result (:6083, :7904 region) -- the union neither duplicated nor
  dropped the arbitration consume.
- **`w15_slot_drains`** -- exactly 3 sites (:4875, :7793, :8690),
  same count on both parents and the result.

**Both parents' mechanisms present and non-dead at tip.**

### The kernel/src union at `e742c2b14` (corr-deep-audit self-fusion)

The corr-deep-audit lane carried the F-DA-1/F-DA-2/F-DA-5 corrective
machinery on kernel/src (the only production-byte lane in the
window); the fusion merged it with 41 files of integration content
including the w18-syscall-census vmm_smoke instrumentation. Every new
mechanism site survives at the merge and at tip (each site once):

- **Rotate block (F-DA-1)**, vmxrun.rs :376-403: the staged-tail
  head-rotate -- `// rotate; a <32 head keeps class priority` :376,
  `staged_inject_tail.first()` :382, `remove(0)` :384, tail-end
  `push` :385.
- **Requeue insert-front (F-DA-2)**, vmxrun.rs :417, :589, :610,
  :721 -- `staged_inject_tail.insert(0, ...)` at the blocked-retry
  and deferred-vector requeue sites; vm.rs demote-ordinal arms
  `.insert(0, demoted)` :1560, :1696.
- **Aggregate drop census (F-DA-5)**, vmxrun.rs seven `w17 <kind>
  drop vec={:#x} n={}` print sites :390, :395, :573, :599, :604,
  :740, :745.

**All six site classes verified: result counts == P1 (lane) counts,
all live at tip.**

## Findings

**n-AM19-1 (n) -- END-decl comment-template drops at three merges;
healed in-lane.** The END-admit union resolver keeps eating the
`// Decl at END -- ...` opener / `// this lane's END decl */` closer
template pair when two adjacent decl blocks share identical comment
text -- third consecutive window with this class (audit-18's n-AM18-2
was one word of the same shape). This window: `29173d78c` dropped the
`r_audit_merge18` block's opener + closer plus two blank separators
(after `r_rev_w17_clean_reboot` and `r_w18_starve_bound` decls);
`f445de3f9` dropped the `r_corr_w18_starve_bound` block's opener +
closer plus one blank separator (after `r_rev_w18_starve_bound`);
`4652a1706` dropped the `r_rev_w17_userspace_bind` block's opener AND
its own `r_w18_syscall_census` block's opener + closer (both sides ate
their template lines at that merge). Ten comment/blank lines total
across four decl blocks; all `//`-comment or whitespace bytes, zero
semantic effect, zero pin consequence (every `Re-aim (lane)` needle
survives). **Healed in-lane**: all ten restored verbatim at their
parent positions, each block marked `/* heal (audit-19): union-dropped
at <merge> */`.

**n-AM19-2 (n) -- two further decl-block truncations, not
merge-introduced this window.** `r_w17_cfg_decode_garbage`'s block
carries the same truncated tail already at `5087c9bb0^1` (pre-window
damage -- audit-18 healed only the `// sidecar` word, leaving the
template pair); `r_w18_starve_bound`'s block was AUTHORED in the
truncated form on its own lane tip `a829f7468` and landed so through
both window merges (no complete authored form exists to restore).
Enumerated for the record; left as-is (out-of-window damage /
lane-authored deviation, both cosmetic).

**n-AM19-3 (n) -- screened marker classes.** At tip: 1,828
line-start `|||||||`-family serial-data lines under kernel/logs
(carrier-log output -- the sanctioned class), the manifest-pinned
ABI-FREEZE base marker (`docs/ring0/ABI-FREEZE-1.0.md` `|||||||
ee1cbf3a`), two fuzz-corpus binaries with embedded marker bytes, two
old sidecars' `=`-banner separators (r19-18a, r20-6f), and narrative
quoting in docs. **Zero real markers at every merge result and at
tip** -- the first fully marker-free window in three audits.

**n-AM19-4 (n) -- first-parent re-chaining via two lane-side
self-fusion ff landings.** Both production-touching lanes this window
fused integration into themselves and landed without a merge commit:
ext-reset-correctness (`4d4f98499` + `84d9346d3` fusions, `df138936c`
ff) moved `f4cf74778` + `2971f6f29` + `ab4bb929c` into second-parent
ancestry; corr-deep-audit (`e742c2b14` fusion, `013e2f52d` ff) moved
the whole `f4cf74778..4652a1706` segment -- six merges including the
ext-reset fusions -- into second-parent of `e742c2b14`, while
`2971f6f29` re-anchored back onto first-parent via the corr lane's
own branch point (`083310fc9^1`). Tip's first-parent chain carries
only five of the window's merges (9efd6aeb0, 8afd2f86b, 29173d78c,
2971f6f29, e742c2b14). Sanctioned shape: every re-chained merge
survives as a recorded merge object with its union verified, and the
ff landings are byte-identical lane trees -- zero content loss, only
ancestry-line reassignment.

**n-AM19-5 (n) -- both integrator heals honest.** `ab4bb929c`
re-aims `r_rev_w18_starve_bound.rs`'s `review_bookkeeping` to the
recorded merge pair `f4cf74778^1..f4cf74778`; the claimed death
pattern re-derives (the pair carries exactly the 6 review-surface
files, zero production bytes). `adb70063d` re-aims direction (a) to a
wt-vs-HEAD diff because a pinned-commit diff dies on every later
merge adding production bytes; re-derived live (a `f4cf74778`-pinned
diff at tip shows kernel/src/vmxrun.rs, kernel/src/vm.rs, tools/,
vmm_smoke/linux_leg.rs). Marked comments match observed behavior.

**n-AM19-6 (n) -- integrator-owned census drift (expected-red
class).** Sibling pinned literals drift across the window: TRACK-U
`| `-row census 653 -> 663 (+10 lane rows) -> 664 with this lane's
END row; central-table users census 120 -> 121 (this lane's pin file
joins via `expected_count`); MODS 909 unique members; ROWS 616
members with the same 3 pre-existing dup labels; TRACK-U dup row
labels constant at 8; loader arm `4_949` singleton and live-honest;
init/src total 7,060 unchanged. Sibling literal asserts left as-is
per the integrator-owned convention -- classified in the sidecar, not
chased.

## Verdict

**0c/0M/0m/6n** -- the window's first clean marker sweep in three
audits: zero committed conflict markers at every merge result and at
tip, zero file drops, zero lost label-sets, zero silent rewrites,
zero surplus lines. The recurring END-decl comment-template drop
class struck three merges (10 lines) -- all healed in-lane; two
inherited/lane-authored truncations enumerated; the self-fusion
re-chaining topology verified content-preserving; both integrator
heals verified honest; both semantic unions verified live at tip.

Pins: `kernel/tests/r01a-host/src/r_audit_merge19.rs`. Ledger row:
TRACK-U END. Sidecar: `kernel/logs/solo-integration/audit-merge-19.cmd.txt`.
