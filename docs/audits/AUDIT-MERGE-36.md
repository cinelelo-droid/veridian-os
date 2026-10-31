# AUDIT-MERGE-36 -- integrator-quality audit of `4fc4e7a4d..7e11d7914`

**Lane:** `audit/merge-36` | **Window:** `4fc4e7a4d..7e11d7914`
on `wave1/integration` (the window since audit-merge-35's own
landing `a35fee92f`; bound = `4fc4e7a4d`, the corr-w25-sysv-msq
landing immediately before the adoption spine; the two non-merge
spine commits `3d4e39b96` + `1c9a77694` -- corr-w25-syslog-kmsg's
own lane commits adopted onto the spine by `f7ce4b05a`'s P1 edge
-- are documented + censused, not re-audited; the w25-ptrace impl
landing `dba411232` sits OFF the first-parent spine and arrived
through `f7ce4b05a`'s P2 edge, like AM35's side chain) |
**Verdict: 0c/0M/2m/3n**

## Method

Every merge commit in the window was independently verified as a
union resolution: for each merge `M` with parents `(P1, P2)` and
merge-base `B`, every file changed by either side against `B` was
classified by blob hash (adopt-P1 / adopt-P2 / reverted-to-base /
true 3-way). True 3-way files were re-derived as multiset unions
of the two sides' line deltas over the base
(`Counter(B) - dels(P1) - dels(P2) + adds(P1) + adds(P2)` vs
`Counter(result)`); because the multiset is blind to dropped
copies of an already-present line, every positional diff
deletion on the three contested junction files
(.gitignore/TRACK-U/lib.rs) was additionally line-level verified
against the merged block it came from. Each non-clean site was
verified as a sanctioned resolution (the `a35fee92f` in-merge
m-AM35-1 heal; the lane-authored TRACK-U row re-aims inside
`f7ce4b05a`/`efafa8513`/`7e11d7914`; the loader-arm mega-line
resolving to the strict superset) or a finding below.
Uncontested-file deviations were enumerated and audited
line-by-line; zero violations. TRACK-U `| `-row census + row
walk, `pub mod` decl census + dup-decl check, MODS/ROWS
sortedness, `.gitignore` negation singletons, live-literal
probes (`limit:`, `demand`, the `=>` loader arm, band
arithmetic), stage_span provenance-chain append order, the
cross-lane w25pz rename completeness census, and `fn defect_`
text-site censuses were re-counted live at the tip.
Expected-red enumeration uses the sorted FAILED-name diff
between paired base (`4fc4e7a4d`, detached worktree) and head
(this lane's committed tip) host-suite runs -- never totals.

## Merge census

Seven first-parent commits in the window: two adopted
corr-w25-syslog-kmsg lane commits and five merges.

| merge | subject | parents / class | resolution |
|-------|---------|-----------------|------------|
| `f7ce4b05a` | corr-w25-syslog-kmsg: union-resolve wave1/integration (sysv-sem/sysv-msq corr + w25-ptrace impl) | reversed-orientation union-resolve (B `2125d81f6`; P1 lane `1c9a77694`, P2 spine `dba411232`) | union-complete: 3 contested files (.gitignore/TRACK-U/lib.rs) EXACT multiset unions; TRACK-U `| w25-sysv-sem |` + `| w25-syslog-kmsg |` row texts resolved to P1's lane-authored corrected variants; lib.rs loader-arm mega-line resolved to P2's strict superset (`Re-aim (w25-ptrace)` tail appended); w25-ptrace's 42-file landing folded in via the P2 edge |
| `efafa8513` | Merge remote-tracking branch 'origin/rev/w25-ptrace' into wave1/integration | integration union (B `dba411232`) | union-complete on TRACK-U/.gitignore except `| w25-syslog-kmsg |` row text resolved to P1's corrected variant (lane-authored, sanctioned); lib.rs dropped P2's `// this lane's END decl */` closer of the r_rev_w25_ptrace END block -- **m-AM36-1** -- plus 1 P1 blank; .gitignore junction dropped the rev block's separator blank |
| `a35fee92f` | Merge remote-tracking branch 'origin/audit/merge-35' into wave1/integration | integration union (B `4fc4e7a4d`) | union-complete plus **merge-authored heal**: the integrator deleted the stale `| w25-sysv-msq |` dup variant (m-AM35-1 healed green in the same commit; survivor names printk-mute :43187); lib.rs dropped `// Decl at END -- every prior END-reaching reader carries the` from the r_corr_w25_syslog_kmsg END block -- **m-AM36-2**; .gitignore dropped P1's :1159 junction blank; arm mega-line resolved to P1's superset |
| `2b1b0155b` | Merge remote-tracking branch 'origin/feat/w25-acct' into wave1/integration | integration union (B `f7ce4b05a`) | union-complete on .gitignore/TRACK-U; TRACK-U stale `| w25-sysv-msq |` deletion propagated from P1's heal over P2's untouched copy (sanctioned); lib.rs propagated the m-AM36-2 Decl-line drop (P2 carried the line intact, the junction resolved to P1's truncated block) and dropped 2 acct junction blanks; .gitignore dropped 1 junction blank |
| `7e11d7914` | Merge remote-tracking branch 'origin/corr/w25-ptrace' into wave1/integration | integration union (B `a35fee92f`) | union-EXACT on .gitignore/TRACK-U/lib.rs; TRACK-U 4 row texts (`| w25-pthread |`, `| w25-pthread-rev |`, `| corr-w25-pthread |`, `| w25-ptrace |`) resolved to P2's lane-authored re-aimed variants (the w25pz rename + carrier re-emit cites); foreign-lane content lands via the lane's own bytes, verified complete below |

Adopted spine commits (documented + censused, not re-audited):
`3d4e39b96` ("corr-w25-syslog-kmsg: close all 3
rev-w25-syslog-kmsg findings"), `1c9a77694`
("corr-w25-syslog-kmsg: gate logs + paired suite attribution").

## Findings

### m-AM36-1 (m, live, integrator-owned) -- `// this lane's END decl */` closer union-dropped

`efafa8513`'s lib.rs union dropped P2's
`// this lane's END decl */` closer of the r_rev_w25_ptrace END
block: P1 carried 191 closers and P2 added the rev lane's own
(+1), but the merged file still counts 191 -- the rev block's
`/* Re-aim (rev-w25-ptrace):` opener now dangles directly above
`pub mod r_rev_w25_ptrace;` at :23750-51, its closer never
spliced in. Same shape as m-AM28-1 (closer-drop + dangling
opener). `defect_m_am36_1` pins the healed state (the
three-line sequence opener -> closer -> decl restored);
EXPECTED-RED at tip.

### m-AM36-2 (m, live, integrator-owned) -- `// Decl at END` template line union-dropped, propagated

`a35fee92f`'s lib.rs union dropped
`// Decl at END -- every prior END-reaching reader carries the`
from the r_corr_w25_syslog_kmsg END block (P1 :23725, present
204x in P1, 203x in M) -- the block's `.cmd.txt.` record line
now runs straight into `// successor_admits hatch.` at tip
:23730-31, its mid-block template line absent. `2b1b0155b`
then propagated the drop: the w25-acct lane branched pre-drop
and carried the line intact, but the acct merge resolved the
junction to P1's truncated block (P2 lost one copy vs M).
`defect_m_am36_2` pins the healed state (the template line
restored between the `.cmd.txt.` record and the
`successor_admits hatch` sentence); EXPECTED-RED at tip.

### n-AM36-1 (integrator-owned) -- separator-blank union losses (6)

Junction-adjacent blank lines dropped inside the union
resolutions, no content: efafa8513 lib.rs -1 (P1's :23704
double-blank collapsed), .gitignore -1 (the separator before
`# rev-w25-ptrace`); a35fee92f .gitignore -1 (P1's :1159
junction separator); 2b1b0155b lib.rs -2 (the acct END-block
junction), .gitignore -1 (the separator before `# w25-acct`).
Census pinned; same blank-separator class as n-AM20-1a.

### n-AM36-2 -- loader-arm mega-line resolves + arm-entry convention variance

The single-line `"init/src/loader.rs" => 5_260` arm comment is
one mega-line carrying the whole `/* Re-aim (...)` recount
chain. Contested at `f7ce4b05a`, the union resolved to P2's
strict superset (the spine's copy with the
`Re-aim (w25-ptrace)` tail appended -- P1's whole chain
preserved inside it); contested at `a35fee92f`, resolved to
P1's superset. Zero entry loss both directions. Convention
variance: w25-acct re-measured (its HELD limit-line entry is
verbatim in loader.rs) but appended no arm `Re-aim` entry --
the audit-lane convention AM35 also carried, and the first
non-audit lane to skip the recount append; corr-w25-ptrace
likewise (byte-identical ELF, nothing to recount). The arm
value `=> 5_260` is live == 5,260 loader.rs lines.

### n-AM36-3 (lane-owned, corr-w25-ptrace) -- ROWS pair-adjacent admit

The corr lane's ROWS member `"| corr-w25-ptrace |"` sits at
:13399 pair-adjacent after `"| w25-ptrace-rev |"` rather than
inside the sorted corr cluster -- the n-AM35-3 convention
recurring (second corr row to take pair-adjacency), disclosed
verbatim in the lane's own row text and lib.rs comment.
Positional deviation, not a sortedness defect.

## The m-AM35-1 in-merge heal (verified)

At `efafa8513` (and inside window parent d9722e999) TRACK-U
carried the same-label `| w25-sysv-msq |` dup at :1268/:1269 --
the stale variant asserting `w25nz echo-off` :44359 as the
first hush mark beside the corrected row's `printk-mute`
:43187 enumeration. `a35fee92f` deleted exactly the stale
variant inside the merge (P1 and P2 diffs each show only that
row's line leaving); the singleton survivor at tip names
:43187, and `defect_m_am35_1_msq_row_dup_union_survival` is
green at tip. Sanctioned, disclosed by the healed pin's own
class, verified line-level.

## The cross-lane w25pz rename (verified complete)

corr-w25-ptrace touched the foreign w25-pthread lane's files --
the audit confirms the rename is complete and consistent:

- `tools/linux-guest/src/w25-pthread-init.c` now emits
  `w25pz init`/`w25pz all` banner marks (was `w25pt`);
  `tools/linux-guest/src/w25-ptrace-init.c` is the sole
  remaining emitter of `w25pt init `/`w25pt all `, so the
  frozen ptrace census needles in `vmm_smoke/src/linux_leg.rs`
  now match only their own persona's emits.
- The foreign carrier was re-emitted on the merged tip:
  `kernel/logs/w25-pthread/carrier-release.host-smp1-m768.log`
  = 111,388 lines, sha256
  `9b776d5271ab57fd9710c19da819630f7ce5a8242c9748ad465adae8c6d3c42a`,
  carrying `w25pz init`/.../`w25pz all` and the census
  `w25pt done: ini=0 ... all=0` at :111380.
- Every pinned cite re-aimed onto the new sha/wire literals:
  `r_w25_pthread.rs` (7 sites), `r_corr_w25_ptrace.rs` (7),
  `docs/tracku/W25_PTHREAD.md` (5), `docs/tracku/
  CORR_W25_PTRACE.md` (4), `docs/reviews/REVIEW-W25-PTRACE.md`
  (1 addendum), TRACK-U rows `| w25-pthread |` /
  `| w25-pthread-rev |` / `| corr-w25-pthread |` /
  `| w25-ptrace |`, and both solo-integration sidecars; the
  pre-rename sha `7c79d692...` survives only in
  superseded-history cites.
- The frozen review pin `r_rev_w25_ptrace.rs` is untouched
  (append-only addendum convention), consistent with the corr
  lane's declared scope.

## Waived / inherited classes

- `defect_m_am35_1_msq_row_dup_union_survival` -- healed green
  inside `a35fee92f`; verified above.
- `r_rev_w25_pthread::defect_m_w25pt_rev3_det_quote_wrong_tid`
  -- honestly residual-red at tip: the corr lane's foreign
  carrier re-emit produced wire `w25pt det done=1 ctid=0
  tries=0 tid=375` while the pin's own re-anchor needle names
  the superseded run's `tid=376` (green at bound on the old
  carrier). Disclosed verbatim by the corr lane itself in its
  sidecar + corr doc ("the foreign defect_m_w25pt_rev3 red is
  the supersession"); discharged re-anchor, recorded not
  chased.
- The six rev-w25-ptrace defect pins assert their FIXED states
  and are green at tip -- each fix verified present:
  `sig == W25_SIGSTOP` in the att gate, `it=` emitted from
  `W25_LUP_ITERS`, the torn :43184 hush mark enumerated on
  sidecar/doc/row, the w25pz rename, the sidecar's real
  `0x72000 -> 114 + 0xd998 -> 14` PT_LOAD figures, and the
  doc's named unexercised ops surface.
- n-AM35-1 corr MODS inversion (`r_corr_w25_sysv_sem` before
  `r_corr_w25_sysv_msq`, :11762/:11763) persists unchanged.
- Pre-window TRACK-U dup labels, the `| w25-signalfd |` ROWS
  dup, and rev-lane pair-adjacent placement -- all present at
  bound, unchanged.
- The corr-syslog-kmsg commits `3d4e39b96`/`1c9a77694` on the
  spine are lane-authored content adopted by `f7ce4b05a`'s P1
  edge; their pin/doc/row/sidecar are censused like a landed
  lane (AM35 gap-commit convention).

## Censuses at tip (verified live)

- TRACK-U `| `-rows: 879 at bound -> 884 at audited tip
  (walk: 881 after `f7ce4b05a` [+w25-ptrace impl +corr-syslog
  rows], 882 after `efafa8513` [+rev-ptrace], 882 after
  `a35fee92f` [+AM35 row, -1 stale msq dup], 883 after
  `2b1b0155b` [+w25-acct], 884 after `7e11d7914`
  [+corr-w25-ptrace]); +1 this lane's END row = 885 on this
  branch.
- `pub mod` decls: 1,096 at bound -> 1,102 at audited tip
  (+6 window lanes); +1 own decl = 1,103 on this branch; zero
  duplicate decl lines.
- `fn defect_` text sites: 720 at bound -> 732 at audited tip
  (+6 rev-w25-ptrace pins + 6 AM35 own-file sites landed
  in-window); own-file sites added on this branch -- see the
  pin's census for the branch total.
- Junction files marker-free at tip (.gitignore / TRACK-U /
  lib.rs / loader.rs / linux_leg.rs: zero anchored
  `<<<<<<<`/`=======`/`>>>>>>>`/`|||||||` lines).
- stage_span chain: `limit: 4044` singleton, `base: 3888,`
  singleton, 4044 - 3888 == 156; `demand 156` appears exactly
  twice (the `Re-aim (w25-ptrace, FEATURED re-measure)` demand
  156 = 139 PT_LOAD 114+14+11 entry and the
  `Re-aim (w25-acct, FEATURED re-measure)` 114th-page HELD
  entry); corr-w25-ptrace contributes a byte-identical ELF
  (sha256 `776698eb...`, no limit-line entry owed).
- Loader arm census: `"init/src/loader.rs" => 5_260` == live
  5,260 lines, exactly once; chain ends
  `Re-aim (w25-ptrace)` (see n-AM36-2).
- Merge-side arithmetic: 7 first-parent commits, 5 merges
  (5 landings counting `f7ce4b05a`'s union-resolve + 2 adopted
  lane commits); file-drop census zero in both directions on
  every merge; resolve-to-one-side census: zero unsanctioned
  resolutions (each contested-row resolve carried the
  lane-authored newer text, verified line-level).
- Per-merge uncontested-fidelity: zero violations; the only
  merge-authored line edit inside a contested file is the
  sanctioned m-AM35-1 heal.

## Paired-suite gate

```
base  detached worktree @4fc4e7a4d:
      test result: FAILED. 10514 passed; 734 failed; 19
      ignored; 0 measured; 0 filtered out; finished in 54.89s
head  audit/merge-36 committed tip (a0d94162f; suite
      recorded at 9aa884831, content-identical minus these
      evidence files):
      test result: FAILED. 10551 passed; 773 failed; 19
      ignored; 0 measured; 0 filtered out; finished in 60.02s
(sorted lists kernel/logs/audit-merge-36/suite-{base,head}-failed.txt;
 verbatim suite logs suite-{base,head}.log)
```

Sorted FAILED-name comm (comm-{base,head}-only.txt):
- base-only = 7 window-healed: the w25-sysv-msq / w25-syslog-kmsg
  rev defect pins + the corr hush-chain pin discharged inside the
  window (including the m-AM35-1 in-merge heal) and
  w20-pdptr-shadow's unowned-production-byte cleanup.
- head-only = 46, all in disclosed expected-red classes:
  stage_span stale-literal re-anchors x23 + tracker-row
  stale-literal x1 (the `limit: 4043 -> 4044` re-aim superseded
  every pin anchored to the old literal); corr-scope
  record-surface/heal pins x14 (the window's merges and the
  w25pz cross-lane edit honestly grow their recorded deltas --
  the pins doing their disclosure job); prior-audit census pins
  anchored at earlier tips x3 (am32_1 loader-marker, am35
  defect_states_verbatim + merge_unions_verified); review
  bookkeeping x2; this lane's two EXPECTED-RED defect pins; and
  the lane-disclosed defect_m_w25pt_rev3 supersession. Zero
  unexplained new reds.

- Own lane: `defect_m_am36_1_*` and `defect_m_am36_2_*` are the
  expected-red pins authored by this lane; every other
  r_audit_merge36 pin is green.

## Other gates

- `bash tools/check-abi-freeze.sh`: PASS (all 74
  manifest-touching transitions since 3bb2feb4a4e3
  amendment-covered; frozen surface identical, regen provenance
  verified).
- `rustfmt --edition 2021` on `r_audit_merge36.rs` only:
  applied clean (lib.rs and all other files untouched by the
  formatter, per convention).
- US-ASCII sweep on all authored bytes: clean.
- Own-module focused run (verbatim tail):
  `test result: FAILED. 11 passed; 2 failed; 0 ignored;
  0 measured; 11330 filtered out` -- the two reds are exactly
  the expected-red defect pins m-AM36-1/m-AM36-2.

## Verdict

**0c/0M/2m/3n.** The window's unions are faithful: zero file
drops, zero unsanctioned resolve-to-one-side on contested
files, zero committed conflict markers, and every contested
row/arm resolution carried the lane-authored newer text or the
strict superset. Two live integrator-owned defect classes --
m-AM36-1 (the r_rev_w25_ptrace END-block closer drop at
`efafa8513`) and m-AM36-2 (the r_corr_w25_syslog_kmsg
`// Decl at END` template drop at `a35fee92f`, propagated by
`2b1b0155b`) -- plus three documented n-classes. The
audit-merge-35 in-merge heal of m-AM35-1 is verified
(singleton row naming :43187, defect green) and the
corr-w25-ptrace foreign w25pz rename is verified complete on
every pinned surface. Findings classified integrator-owned
(m-AM36-1, m-AM36-2, n-AM36-1) vs lane-owned
(n-AM36-3 corr-w25-ptrace); n-AM36-2 is convention
variance.

CI: tcg-boot-smoke systemic billing red, identical on merged
siblings.
