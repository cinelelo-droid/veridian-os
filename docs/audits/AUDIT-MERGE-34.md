# AUDIT-MERGE-34 -- integrator-quality audit of `2b1cbd538..d5efe7493`

**Lane:** `audit/merge-34` | **Window:** `2b1cbd538..d5efe7493`
on `wave1/integration` (the window since audit-merge-33's own
landing `2b1cbd538` "+ TRACK-U heal"; the four gap commits
between audit-33's audited tip `80d2768a0` and this window's
base -- merges `f0fadda6c` corr-w25-epoll, `9c304e991`
feat/w25-fcntl-lock, `4c43367c9` w25-inotify + heals, plus
non-merge heal `5ec8ba0fb` -- are documented + censused, not
re-audited; their lanes' admits are covered by this window's
tip census) | **Verdict: 0c/0M/1m/3n**

## Method

Every merge commit in the window was independently verified as
a union resolution: for each merge `M` with parents `(P1, P2)`
and merge-base `B`, every file changed by either side against
`B` was classified by blob hash (adopt-P1 / adopt-P2 /
reverted-to-base / true 3-way). Containment landings (base ==
P1, result tree byte-identical to P2) short-circuit clean.
True 3-way files were re-derived as multiset unions of the two
sides' line deltas over the base (`Counter(B) - dels(P1) -
dels(P2) + adds(P1) + adds(P2)` vs `Counter(result)`);
"misses" were line-level verified as sanctioned supersessions
(folded provenance lines carrying the merged text forward),
"extras" as integrator join glue (decl-block/row glue in
lib.rs, negation glue in .gitignore, fusion braces/prints in
linux_leg.rs). Uncontested-file deviations were enumerated and
each audited line-by-line -- all are sanctioned integrator
re-aims of sibling pin live literals (the "N pins re-aimed"
class named in the merge messages). TRACK-U `| `-row census,
`pub mod` decl census + END chronology, MODS/ROWS sortedness,
`.gitignore` negation singletons, live-literal probes
(`limit:`, `demand`, the `=>` loader arm, band arithmetic),
stage_span provenance arithmetic, and the vmm_smoke
census-strand presence were re-counted live at the tip.
Expected-red enumeration uses the sorted FAILED-name diff
between paired base (`2b1cbd538`) and tip host-suite runs --
never totals.

## Merge census

Twenty merges in the window: seventeen first-parent spine
landings and three lane-side fusions (corr lanes union-folding
the integration tip into themselves before landing).

| merge | subject | parents / class | resolution |
|-------|---------|-----------------|------------|
| `bee942bca` | merge: w25-sysv-shm onto wave1/integration (+ heals) | integration union (B `f0fadda6c`) | union-complete modulo sanctioned supersessions; re-aims ~15 sibling pins; **authored m-AM34-1's first mis-aim (stale->4037)** |
| `aa0151c78` | merge: rev-w25-fcntl-lock onto wave1/integration | integration union | union-complete (TRACK-U/lib.rs/gitignore) |
| `570195f5d` | merge: rev-w25-inotify onto wave1/integration | integration union | union-complete |
| `5f806601d` | merge: rev-w25-sysv-shm onto wave1/integration | integration union | union-complete |
| `1c243ad57` | merge: feat/w25-posix-mq (demand 150 -> limit 4038; 15 pins re-aimed) | integration union (B `2b1cbd538`) | union-complete; loader prov chain dual-entry (lane + integrator); **m-AM34-1 mis-aim #2 (stale->4038, flagged F-W25MQ-REV-2)** |
| `4a61d37da` | Merge corr/w25-inotify into wave1/integration | base == P1 | CONTAINED -- tree byte-identical to P2 |
| `60160baa9` | Merge corr/w25-sysv-shm into wave1/integration | base == P1 | CONTAINED -- tree byte-identical to P2 |
| `a46027d44` | merge: feat/w25-splice (demand 151 -> limit 4039; 16 pins re-aimed) | integration union (B `570195f5d`) | union-complete; **m-AM34-1 mis-aim #3 (stale->4039)** |
| `0d37c687a` | merge: rev/w25-posix-mq (REVISE 0c/0M/2m/5n) | integration union (B `1c243ad57`) | union-complete |
| `4ce57e000` | merge: rev/w25-splice (REVISE 0c/0M/1m/5n) | integration union (B `a46027d44`) | union-complete |
| `fa257d87e` | merge: corr/w25-posix-mq (x7 findings closed) | integration union (B `0d37c687a`) | union-complete; corr heal of stale->4038 subsequently overwritten |
| `a46d8c513` | merge: feat/w25-signalfd (demand 151 HELD -> limit 4039) | integration union (B `4a61d37da`) | union-complete; **m-AM34-1 mis-aim #4 (stale->4039)** |
| `7accd28ca` | merge: corr/w25-splice (x6 findings closed) | integration union (B `4ce57e000`) | union-complete |
| `81185a94f` | Merge feat/w25-eventfd into wave1/integration | base == P1 | CONTAINED -- tree byte-identical to P2 (the lane-authored truncated END decl lands verbatim; n-AM34-3) |
| `d66e4f3cd` | merge: rev/w25-signalfd (REVISE 0c/0M/0m/5n) | integration union (B `a46d8c513`) | union-complete |
| `44f642181` | merge: feat/w25-sysv-sem (demand 153 -> limit 4041; 21 pins re-aimed) | integration union (B `a46d8c513`) | union-complete; **m-AM34-1 mis-aim #5 (stale->4041)**; prov entry on the am32 chain lost |
| `d5efe7493` | Merge corr/w25-signalfd into wave1/integration | base == P1 | CONTAINED -- tree byte-identical to P2 (audited tip) |
| `eec996f9d` | merge wave1/integration @1c243ad57 into corr/w25-inotify | lane-side fusion (B `570195f5d`) | union-complete (END-append theirs-then-mine) |
| `a14fc8f53` | merge wave1/integration @4a61d37da into corr/w25-sysv-shm | lane-side fusion (B `5f806601d`) | union-complete |
| `c6f39b683` | union-fold wave1/integration @44f642181 into corr/w25-signalfd | lane-side fusion (B `7ea45303e`) | union-complete |

Plus in-window non-merge spine commits of note: `7ea45303e`
integrator MODS "resort" heal (n-AM34-1); `973c16a05`
w25-sysv-sem sidecar second-pass; lane-internal landing+heal
singles (`cd29913a0` corr-w25-posix-mq finding closures
carried inside `fa257d87e`).

## Findings

### m-AM34-1 (m, live, integrator-owned) -- `defect_m_am34_1` EXPECTED-RED

`kernel/tests/r01a-host/src/r_audit_merge32.rs::defect_m_am32_1_loader_marker_orphan`
keeps two live-literal needles by convention: a positive
`loader.matches("limit: N") == 1` census and a stale-side
`!loader.contains("limit: S")` negation where S must trail N
(the just-superseded band). Five in-window unions each wrote
the NEW live literal into BOTH needles:

- `bee942bca` (w25-sysv-shm union): stale 4035 -> 4037 = live
- `1c243ad57` (w25-posix-mq union): stale -> 4038 = live --
  rev-flagged mid-window as **F-W25MQ-REV-2 (m)**
- `a46027d44` (w25-splice union): stale -> 4039 = live
- `a46d8c513` (w25-signalfd union): stale held at 4039 = live
- `44f642181` (w25-sysv-sem union): stale -> 4041 = live

At tip the pin asserts `matches("limit: 4041") == 1` AND
`!contains("limit: 4041")` -- unsatisfiable by construction,
red in every suite since `bee942bca`. The corr-w25-posix-mq
lane's own heal of the stale side (to the honest superseded
4038, recorded in the chain as `Re-aim (corr-w25-posix-mq)`)
was overwritten by the next union's re-aim. Collateral drift:
the assert-message literals still read 4039/4038 and the
chain gained no `Re-aim (integrator)` entry for the
`44f642181` step. **F-W25MQ-REV-7 (n)**'s flagged comment-
arithmetic pairings (rev-w25-sysv-shm :32 "limit: 4037 /
demand 150", am32 :651 "131 PT_LOAD / demand 150") are
healed-consistent at tip (4037 pairs demand 149; the am32
chain's demand literal honest). `defect_m_am34_1` asserts the
healed invariant -- live-side and stale-side literals differ
-- EXPECTED-RED until the integrator re-aims the negation to
a trailing stale literal.

### n-AM34-1 (n) -- MODS/ROWS sortedness overshoot

Integrator heal `7ea45303e` ("r_corr_w25_fileio_persist MODS
entry resorted (union-fold artifact flagged by
rev-w25-signalfd F-5)") moved `r_corr_w25_fileio_persist` to
sit between `r_corr_w25_file_mmap` and `r_corr_w25_fifo_pipe`.
ASCII-sorted the trio is fifo_pipe < file_mmap <
fileio_persist -- the corr MODS cluster remains unsorted (the
flagged adjacency healed, the full sort did not land). The
same file_mmap/fifo_pipe inversion is base-inherited in the
rev MODS cluster and the corr ROWS cluster; the w25 impl
cluster is fully sorted. All seventeen window inserts
themselves landed at correct sorted positions.
`mods_rows_sortedness_documented` pins the recorded order.

### n-AM34-2 (n) -- sibling-pin re-aim provenance unattributed

The in-window unions re-aimed ~60 sibling-pin live-literal
sites but appended zero `Re-aim (integrator): <lane> union`
markers -- the inline comment tags still credit the
inotify/fcntl-lock/fifo-pipe unions for literals authored by
the sysv-shm/posix-mq/splice/sysv-sem unions (e.g.
`"limit: 4041" /* Re-aim (integrator): inotify union */` in
r_corr_w25_fd_notify.rs). The loader.rs stage_span chain DID
receive its integrator entries (`Re-aim (integrator,
w25-sysv-shm union)` etc.) -- the gap is specific to the
sibling-pin inline tags. `live_literal_provenance_documented`
pins the recorded drift.

### n-AM34-3 (n) -- r_w25_eventfd END-decl block truncated

`pub mod r_w25_eventfd;` carries only the two-line shared
comment tail ("successor_admits hatch. /* Re-aim
(w25-eventfd): this lane's END decl */") -- no LANE
description, no doc/sidecar references, no `Decl at END`
opener. Its landing `81185a94f` was CONTAINED (tree == P2),
so the truncated bytes are lane-authored, not union damage.
`decl_block_shapes_verified` pins the 2-line-vs->=5-line
shape census.

## Waived / inherited classes

- Eight pre-window TRACK-U dup labels (Step, U2, U4, U5,
  audit-init-1, audit-shell-1, audit-vfs-1, tcb-r1-corr) --
  pre-existing class, unchanged.
- Mid-line 7-pipe runs inside historical TRACK-U rows'
  backtick prose (audit-merge-9/10/13-w1/24/33 rows) --
  inherited, no line-start markers anywhere at tip.
- Uncontested-side deviations at five merges -- all
  sanctioned integrator live-literal re-aims ("N pins
  re-aimed" per the merge subjects), audited line-by-line.
- Rev-lane defect sets: corr landed for inotify, sysv-shm,
  posix-mq, splice, signalfd (discharged); w25-fcntl-lock's
  rev defect pins remain red-by-design pending its corr lane.
- The four gap commits (`f0fadda6c`, `9c304e991`,
  `4c43367c9`, `5ec8ba0fb`) -- documented + censused at this
  window's tip census, not re-audited.

## Censuses at tip (verified live)

- TRACK-U `| ` rows: 850 (base) -> 867 (tip) -> 868 (this
  branch, +1 own END row)
- `pub mod ` decls: 1,068 -> 1,085 -> 1,086 (+own decl);
  zero duplicate decl lines; END chronology = landing order
- MODS: 1,096 -> 1,113 -> 1,114; ROWS: 803 -> 820 -> 821
- `.gitignore`: 17 window lanes x 2 negations, all singletons
- loader: `limit: 4041` singleton; band 3888..4041; demand
  153 == 136 PT_LOAD (111+14+11) + 16 stack + DDENV ==
  limit - base; provenance chain complete incl. all five
  in-window union entries
- loader arm `"init/src/loader.rs" => 5_260` == live 5,260
- `fn defect_` text sites: 696 at audited tip, 703 with this
  lane's pin file (33 authored by the window's six rev
  lanes; 38 shared rev/corr names)
- Conflict markers at tip: zero on TRACK-U, lib.rs,
  .gitignore, init/src/loader.rs, vmm_smoke/src/linux_leg.rs

Post-merge note: `wave1/integration` advanced past the audit
tip before this lane landed (`df79c9ef7` rev/w25-eventfd +
`2bc961864` corr/w25-eventfd). Union-adopted at merge;
branch totals become TRACK-U 870, decls 1,088, MODS 1,116,
ROWS 823, `fn defect_` sites 706 (+3 rev pins). Outside the
audited window; own pins' literals re-aimed to merged truth
under `Re-aim (audit-merge-34)`. Sibling n-AM34-3
observation: `r_rev_w25_eventfd` also lands with the
2-line shared-tail-only END decl.

## Paired-suite gate

Detached base worktree `@2b1cbd538` vs branch tip worktree,
full host suite each (verbatim `test result:` tails):

- base: `test result: FAILED. 10213 passed; 696 failed;
  19 ignored; 0 measured; 0 filtered out`
- head: `test result: FAILED. 10417 passed; 712 failed;
  19 ignored; 0 measured; 0 filtered out`

Sorted FAILED-name diff: 17 new-red, 1 healed
(`r_rev_w20_pdptr_shadow::zero_unowned_production_bytes`).

New-red classification -- all expected/inherited, none
union-induced:

- `r_audit_merge34::...defect_m_am34_1_...` -- this lane's
  expected-red pin asserting the m-AM34-1 healed state
- `r_audit_merge32::...defect_m_am32_1_...` -- the live
  m-AM34-1 defect itself (red since `bee942bca`)
- 15 window-lane admitted-but-unhealed pins -- rev defect
  pins red-by-design (`defect_n_w25lk_rev1..rev5`,
  `defect_m_w25mq_rev2_am32_stale_needle_is_live`), rev/corr
  scope needles (`impl_scope_zero_production`,
  `impl_record_surfaces`, `corr_scope_zero_production_bytes`,
  `corr_scope_record_surfaces_only`,
  `corr_rev2_stale_needle_not_live`,
  `negative_check_cannot_pass_stubbed`,
  `stage_span_reaimed`) pending their corr heals or
  integrator re-aims

Zero functional regressions; evidence logs under
`kernel/logs/audit-merge-34/`.

## Verdict

**0c/0M/1m/3n** -- zero compile-blockers, zero merge
mechanism failures, one live integrator-owned m-class defect
(m-AM34-1, expected-red via `defect_m_am34_1`), three
documented n-class observations.
