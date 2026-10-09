# w25-merge-29 -- merge-fidelity findings

Lane `w25-audit-merge-29` (`| audit-merge-29-w1 |`),
record-only first-parent merge-fidelity audit of
`cdea0c5a8..42083ca8f` on wave1/integration. Audit doc:
`docs/audits/AUDIT-MERGE-29-W1.md`; pins:
`kernel/tests/r01a-host/src/r_audit_merge29_w1.rs`.

## Scope

3 first-parent merges (inside the dispatch's "~2-4"
envelope) + 4 spine heal commits:

| `merge` | PR | lane | P1 | P2 | base |
|---|---|---|---|---|---|
| `dd0e57845` | #738 | corr-w25-virtio-dev-rev | `cdea0c5a8` | `033d09cb4` | `62d4475e9` |
| `d21471248` | #739 | corr-w25-fix-capspace-rev | `205e3a0ce` | `18c03ed80` | `205e3a0ce` (= P1) |
| `112681b36` | #740 | w25-audit-merge-28 | `f3528c3c9` | `75ad1ebd2` | `cdea0c5a8` |

Spine commits in-window, in order: `205e3a0ce` (post-#738
re-anchors + F-VR-1..5 MERGED ledger), `f3528c3c9`
(post-#739 re-anchors + loc 167,319->167,338 + F-CFX-REV
MERGED ledger), `562ec4f58` (post-#740 re-anchors +
F-CFX-REV ledger asserts in m28), `42083ca8f` (tip;
F-AM28-4 inline heal + F-AM28-1..4 ledger rows).

Bound construction: lower bound is audit-merge-28-w1's
audited tip `cdea0c5a8`, not its landing `112681b36` -- a
strict `112681b36..tip` bound would leave `dd0e57845` /
`d21471248` (and audit-28's own landing merge) covered by
no merge-fidelity audit, exactly the gap class F-AM28-1
recorded and recommended the next audit's bound close.
Upper bound is the tip at this lane's merge base,
`42083ca8f` (recorded SHAs; later landings are the next
window's).

## Merge-survival

Multiset-subtraction union fidelity on every contested
file at each merge:

- `dd0e57845`: contested `.gitignore`,
  `TRACK-U-NATIVE-USERLAND.md`,
  `docs/tracku/AUDIT_FINDINGS.md`,
  `kernel/tests/r01a-host/src/lib.rs`. Zero drops, zero
  born files, zero lost/surplus lines, zero markers; all
  12 `A`-status files and every non-contested `M` file
  byte-identical to P2. The only contested deltas are
  del-honored parent-side row edits (8 lines, both sides
  disclosed heals, union honored).
- `d21471248`: base == P1 (the corr lane's tip already
  contained the spine) -- one-sided union; merge tree
  byte-identical to P2 (`diff 18c03ed80..d21471248` = 0).
  Zero contested files, zero markers on the 25 written
  files.
- `112681b36`: contested `.gitignore`,
  `TRACK-U-NATIVE-USERLAND.md`, lib.rs -- exactly the
  disclosed junction set. Zero drops/born/lost/surplus/
  markers; 2 del-honored TRACK-U row edits (spine
  post-#739 re-aims); all 9 `A`-status files
  byte-identical to P2.

Evidence: `kernel/logs/audit-merge-29-w1/union-fidelity.txt`,
`merge-diffstats.txt`, `marker-sweep.txt`, `census-heals.txt`.

## Marker sweep

Zero line-start `<<<<<<<`/`=======`/`>>>>>>>`/`|||||||`
on every merge-written file across all three merges
(21 + 25 + 12 files). Full-tree anchored sweep at tip
`42083ca8f`: 6,125 hits across 539 files, all sanctioned
classes -- kernel/logs carrier serial/evidence logs (533
files), `docs/tracku/reviews/w25-fchmodat2.md:152-158`
(fenced verbatim quote, F-W25F2-REV-1 evidence),
kernel/docs/hardening run-log `=====` banners, binary
ESP payloads/fuzz corpus/initramfs.cpio. Zero hits on
kernel/src, shared/, init/, vmm_smoke/, tools/, or any
junction file.

## Findings

| ID | Sev | Finding | Site | Verdict |
|----|-----|---------|------|---------|
| F-AM29-1 | n | bound construction: lower bound taken at audit-28-w1's *audited tip* `cdea0c5a8`, not its landing `112681b36` -- closing the F-AM28-1 gap class: `dd0e57845` (#738), `d21471248` (#739) and audit-28's own landing `112681b36` (#740) would otherwise be ancestors of the bound, covered by no merge-fidelity audit. F-AM28-1's own resolution note ("bound closed by next audit's bound") anticipated exactly this | `git log --first-parent cdea0c5a8..42083ca8f` | record observation -- bound-design note, not an integrator defect; the convention (prev audited tip -> current tip, per audit-27) covers every merge |
| F-AM29-2 | n | ambient verbatim-admit-drift: sibling pin census literals are live-true at every window commit AND at tip (m26/m27/rev-capspace/m28 re-anchored to 1,155/1,368/1,141 by the in-window heals); this lane's own admits drift them +1 row / +1 decl / +3 defect sites at the lane head | live recounts at `42083ca8f` vs sibling pinned literals | disclosed integrator-owned perpetual class (F-AM28-2 / F-AM27-2 / F-M26-3); records lanes do not re-anchor sibling pins; integrator re-anchors post-merge |
| F-AM29-3 | n | merge-message disclosure asymmetry: `d21471248` carries a subject-only message ("Merge corr-w25-fix-capspace-rev (PR #739): heal F-CFX-REV-1..5") with no union-junction enumeration, vs `dd0e57845`'s disclosed "Union junctions (3 files, 1 each, chronological)" convention | `git show -s --format=%B d21471248` | record observation -- vacuous here (base == P1, byte-exact union, nothing contested); sibling convention names the junction set even when trivial |
| F-AM29-4 | n | dispatch expected-list sampling: the dispatch named 4 of the 7 window commits (`d21471248`, `205e3a0ce`, `112681b36`, `42083ca8f`); `dd0e57845`, `f3528c3c9`, `562ec4f58` are in-window but unlisted | dispatch text vs `git log --first-parent cdea0c5a8..42083ca8f` | F-AM27-1-class enumeration delta; all 7 audited anyway (3 merges + 4 spine heals inside the ~2-4 envelope) |

## Honest negatives

- Every TRACK-U row test-count claim for the three window
  lanes is live-honest: `| corr-w25-virtio-dev-rev |` "9
  tests" = 9 real `#[test]` fns; `| corr-w25-fix-capspace-rev |`
  "9 tests" = 9 fns (12 text sites, 3 comment mentions);
  `| audit-merge-28-w1 |` "12 tests" = 12 fns (15 text
  sites). The healed `| w25-virtio-dev |` "10 tests" and
  `| w25-capspace |` "11 tests" rows are live-true (10 /
  11 real fns) -- the del-honored union edits are all
  truthful restatements.
- No "Merge"-titled single-parent commits in-window (the
  F-AM28-3 class does not recur).
- `docs/tracku/AUDIT_FINDINGS.md` and
  `docs/ring0/R0_14_TCB_STATEMENT.md` -- named
  contested-set candidates by the dispatch -- are written
  by spine heals only (never by a merge's second parent);
  both heal writes verified live-true.
- Every `heal (integrator)` claim re-derived TRUE at its
  own commit (pin literals, ledger MERGED flips with
  stated PR attribution, kernel/src 167,319->167,338 =
  disclosed +19 space/cdt legs, R0_14 cells).
