# Hostile review -- integrator union merges (rev-integrator-union)

Independent verification of the INTEGRATOR's chronological-union merge
policy on `wave1/integration`, window `0739b3ed7..a4483279b` -- the
complete w25 tail: all 13 first-parent spine landings (4 feat impl
landings, 4 rev review landings, 4 corr corrective landings, 1 arch-diag
landing) plus the lane-side fuse `f55ae10ac` that fed `a4483279b`.

Policy under review (per dispatch): code files verbatim head+theirs
concat; END decls chronological; dedup only on unique-row files
(.gitignore, TRACK-U-NATIVE-USERLAND.md, lib.rs MODS/ROWS lists).

**VERDICT: REVISE -- 0C/0M/0m/4n.** Every merge is byte-honest: zero lost
lane bytes, zero corrupted union files, zero fabricated content, zero
marker debris, zero file drops in either direction, and every documented
integrator heal verifies true at the level of its claimed reason. All
four findings are n-class narrative/record defects -- three about HOW
merges were narrated or how healed pins' comments describe their
anchors, one a pre-window inheritance the merges preserved honestly.

## Method

- Merge map: `git log --merges --first-parent` over the tip; 13 spine
  merges + 1 lane-side fuse = 14 trees swept.
- Graft integrity: graft = `diff(base,P2) - diff(base,P1)` (files the
  lane authored that the integration side never touched); every graft
  file diffed P2..M byte-for-byte. The only differing graft file per
  corr merge is its own pin file -- the documented heal surface.
- Cross-side edit census: files identical at BOTH parents that the
  merge edited anyway -- the sharp hostile check for edits nobody can
  attribute. All real sets are disclosed in their merge messages.
- Union files (.gitignore, TRACK-U, lib.rs, loader.rs): per-merge
  insertion/deletion tallies vs both parents; every P2-only line's
  survival verified; supersession pairs (P2 line replaced by a healed
  P1-carried line) counted separately from drops.
- Marker sweep: `^(<<<<<<< |>>>>>>> |\|\|\|\|\|\|\| |=======$)` over
  every tracked file on all 14 trees.
- Decl/seat census: python census of `r_*.rs` files vs `pub mod` decls,
  MODS duplicates, ROWS pair-adjacency, END-decl chronology.
- Loader mega-line: field-anchored arity (the radix-12 `base: 3840`
  block's `limit:` field count + armed value), per merge tree and tip.
- Heal catalog: every integrator-authored line inside lane files
  (`heal (integrator)`/`Re-aim` comments, MERGE_BASE/merge_base()
  re-anchors, armed-literal supersessions, pair-count widens) extracted
  and each claimed reason verified against the tree.

## Per-merge table

| merge | lane | parents P1/P2 | base | graft | union files | markers | heals (claimed -> verified) | verdict |
|---|---|---|---|---|---|---|---|---|
| 71d7a79f4 | feat w25-process-madvise | 0739b3ed7/a963a6e23 | 0739b3ed7 | PURE LAND -- base==P1, M==P2 tree byte-identical | 0 | 0 | none | clean |
| 44a513b88 | feat w25-fspick | 71d7a79f4/91aa2920b | 0739b3ed7 | 16 graft byte-identical | .gitignore, TRACK-U, lib.rs | 0 | 3 union supersessions, no heals | clean |
| be81cae5d | feat w25-arch-diag | 44a513b88/b14612f33 | 83a0cd5d7 | 0 graft (P2 itself a fuse absorbing integration -- every lane file contested incl. kernel/src + vmm + sched) | union re-emit only | 0 | none | clean |
| 580f72c15 | feat w25-epoll-pwait2 | be81cae5d/3b3aa04b3 | 0739b3ed7 | 16 graft byte-identical | .gitignore, TRACK-U, lib.rs, linux_leg.rs (+59/+116 insertions, brace asymmetry inherited from both parents) | 0 real; dropped P2's committed `\|\|\|\|\|\|\|` orphan at .gitignore:2443 + dedup'd 4 dup MODS -- BOTH SILENT (F-UNION-REV-2) | none claimed; 2 real heals undisclosed | honest bytes, silent heals |
| e1adbd4d9 | feat w25-mempolicy-home | 580f72c15/0e079cb97 | 580f72c15 | PURE LAND | 0 | 0 | none | clean |
| 2324b0e99 | rev w25-fspick | e1adbd4d9/a2398e387 | e1adbd4d9 | PURE LAND | 0 | 0 | none | clean |
| f934b5f80 | rev w25-madvise | 2324b0e99/50d3368f6 | 44a513b88 | 15 graft byte-identical | .gitignore, TRACK-U, lib.rs | 0 | silent dup-MODS dedup again (F-UNION-REV-2 family) | honest bytes, silent dedup |
| 96630cbde | rev w25-epoll-pwait2 | f934b5f80/56480bc62 | 580f72c15 | 17 graft byte-identical | .gitignore, TRACK-U, lib.rs | 0 | none | clean |
| b8e1c55b3 | rev w25-mempolicy-home | 96630cbde/d0b5dedd6 | e1adbd4d9 | 16 graft byte-identical | .gitignore, TRACK-U, lib.rs | 0 | none | clean |
| cd2f7c133 | corr w25-fspick | b8e1c55b3/b474cb2a4 | f934b5f80 | 20 graft byte-identical except own pin (disclosed) | .gitignore, TRACK-U, lib.rs | 0 | MERGE_BASE re-anchor f934b5f80->b8e1c55b3 TRUE (=P1); rev pair-count widen `rows.len(), 2,`->`>= 2,` mirrored into r_rev_w25_fspick TRUE | clean |
| a83d9fa47 | corr w25-epoll-pwait2 | cd2f7c133/e5905de29 | 96630cbde | 15 graft byte-identical except own pin (disclosed) | .gitignore +7/+17, TRACK-U, lib.rs | 0 real markers at either parent | MERGE_BASE re-anchor 96630cbde->cd2f7c133 TRUE; "orphan diff3 markers removed" claim FALSE -- actual change is a cosmetic `====`-banner tail trim (25->18 `=`) on the fspick END-decl comment (F-UNION-REV-1) | honest bytes, misdescribed heal |
| ecefc4818 | corr w25-process-madvise | a83d9fa47/cbdf1670b | f934b5f80 | 12 graft byte-identical except own pin (disclosed) | .gitignore, TRACK-U, lib.rs, loader.rs | 0 | own pin: +LANE_HEAD const, merge_base() frozen to f934b5f80, TRACK-U assert my_row>rev_row -- documented live-window collapse rationale TRUE; madvise+fspick pins armed 4088->4096 re-anchors TRUE (live value 4096, radix-12 repartition @b1b2f4102); loader.rs supersession keeps BOTH madvise and healed-fspick clauses | clean |
| a4483279b | corr w25-mempolicy-home | ecefc4818/f55ae10ac | a83d9fa47 | 10 graft byte-identical except own pin (disclosed) | .gitignore, TRACK-U, lib.rs | 0 | MERGE_BASE re-anchors x2: own pin a83d9fa47->ecefc4818 TRUE (=P1); ambient r_corr_w25_mempolicy f82af57b9->ecefc4818 TRUE | clean bytes; stale comments (F-UNION-REV-3) |
| f55ae10ac | lane-side fuse (into corr/w25-mempolicy-home) | ee6bba839/a83d9fa47 | -- | absorbs 39 integration files into the lane; merge-base(ecefc4818,f55ae10ac)=a83d9fa47 confirmed | -- | 0 | none | clean |

P2-side stale-refresh note: where a merge's P2->M diff shows removals on
files the lane never touched (e.g. `a83d9fa47` P2->M on `W25_FSPICK.md`),
M adopted P1's newer version over P2's stale copy -- verified M==P1
byte-identical on all six such files at `a83d9fa47`.

Cross-side edit census (files identical at both parents, edited by the
merge -- the sharp hostile check): `a4483279b` -> `r_corr_w25_mempolicy.rs`
only; `ecefc4818` -> `r_rev_w25_madvise.rs` + `r_w25_madvise.rs` only;
`cd2f7c133` -> `r_rev_w25_fspick.rs` only; `a83d9fa47` and every other
merge -> none. All four sets are disclosed in their merge messages.

## Findings

### F-UNION-REV-1 -- n -- merge-message misdescription (a83d9fa47)

The corr-epoll-pwait2 merge message claims "orphan diff3 markers
removed". The actual marker-shaped change is a cosmetic restyle: the
fspick END-decl comment's `====`-banner tail trimmed 25 -> 18 `=`
characters, glued by a `Re-aim` comment. No real diff3 marker line
(`^=======`-shape in marker position) existed at either parent -- the
claim describes an incident class that never occurred in this merge.
Correct code action; false provenance sentence.

### F-UNION-REV-2 -- n -- silent heals (580f72c15, f934b5f80)

`580f72c15` (feat w25-epoll-pwait2 landing) performed two undisclosed
heals: (a) dropped P2's committed orphan `||||||| parent of b423afeb2
(w25-epoll-pwait2: first epoll_pwait2 surface (nr 441))` at
.gitignore:2443 -- a committed diff3 remnant on the lane side; (b)
dedup'd 4 duplicate MODS entries (r_ext_vmcs_state, r_fabric_hygiene,
r_fix_sched_idle, r_fix_cap_destroy x2->x1). Both resolutions are
correct; neither is disclosed in the merge message. `f934b5f80`
(rev-madvise) repeats the same silent dup-MODS dedup. The union policy
permits dedup on unique-row files, but these heals deserved a one-line
disclosure like every other integrator heal.

### F-UNION-REV-3 -- n -- stale provenance comments in healed pins

The healed MERGE_BASE consts are right, but their provenance comments
name superseded anchors: `r_corr_w25_mempolicy_home.rs:100` says
"re-anchored to the fuse parent `a83d9fa47`" while the const is
`ecefc4818` (the true final P1; a83d9fa47 was the intermediate target);
`r_corr_w25_mempolicy.rs:94` says "the pkeys merge `b0b3b029c`" while
its const is `ecefc4818`. Comments should name the const's actual
anchor.

### F-UNION-REV-4 -- n -- inherited ROWS defects on tip (pre-window)

Census of tip lib.rs ROWS: six families' impl->rev pair-adjacency
violated (w25-bpf, w25-itimer, w25-perf-event, w25-sched, w25-sendfile,
w25-signalfd, w25-futex -- each split by a `corr-w25-*`/`w25-*-corr`
dialect row interleaved between impl and rev) plus a duplicate
`| w25-signalfd |` impl row at lib.rs:13866+13870. Every violating
insert predates the reviewed window (introduced before 0739b3ed7); the
reviewed merges preserved them honestly -- documented supersession
precedent `eadddc2b6` "pair-adjacency superseded by sorted insert". Two
row-naming dialects coexist (`w25-<x>-corr` vs `corr-w25-<x>`). The
window's own tail-4 families are all cleanly pair-adjacent
(epoll-pwait2 :13682-13684, fspick :13716-13718, mempolicy-home
:13780-13782, process-madvise :13820-13822).

## Green invariants (re-pinned in r_rev_integrator_union.rs)

- Merge topology: all 13 spine merges' parents + merge-bases re-derived.
- Graft integrity: lane-authored files byte-identical P2->M except each
  corr merge's own pin (the disclosed heal surface); zero silent graft
  edits on all 13 merges.
- Cross-side edits: every file identical at both parents that a merge
  edited is in its disclosed set.
- Zero file drops, both directions, all 13 merges.
- Marker sweep on tip: zero real diff3 marker lines (screened
  exclusions are quoted-evidence carriers only).
- Decl/seat census: every `r_*.rs` has a `pub mod` decl (1059==1059);
  zero dangling r_-decls; zero dup MODS.
- Loader mega-line arity: exactly one `base: 3840` block carrying
  exactly one `limit: 4096` field; zero `limit: 4088` anywhere.
- Tail-4 ROWS triads pair-adjacent.
- Merge-message heal disclosures present for all four corr merges.
- Healed MERGE_BASE consts equal each merge's true P1 fuse parent;
  process-madvise's frozen merge_base() equals the documented dispatch
  base f934b5f80 with LANE_HEAD cbdf1670b.

## Evidence

`kernel/logs/rev-integrator-union/`: `merge-map.txt` (14 merges,
parents + bases + pure-land marks), `per-merge-diff.log` (255 lines:
lane/graft/union counts, per-file graft integrity, union shapes,
drops=0 both directions, marker-removal census), `marker-sweep.log`
(14 trees, all NONE), `decl-census.log` (authoritative python census),
`rows-seating.log` (violations + tail-4 seats), `megaline-arity.log`
(field-anchored arity per tree), `heal-catalog.log` (integrator-authored
lines in lane files).

## Records

- TRACK-U: +1 END row `| w25-integrator-union-rev |`.
- lib.rs: sorted MODS insert between `r_rev_exp_irq`/`r_rev_ipc_fase0`;
  sorted ROWS insert `| w25-integrator-union-rev |` between
  `| w25-inotify-rev |`/`| w25-io-uring |`; END decl
  `pub mod r_rev_integrator_union;`.
- `.gitignore`: +2 negations
  `!kernel/logs/rev-integrator-union/**/*.{log,txt}` (+ sidecar line).
- Pin: `kernel/tests/r01a-host/src/r_rev_integrator_union.rs` -- green
  re-derivations + 4 defect_* pins asserting FIXED states
  (expected-red until a corrective record heal).
- Sidecar: `kernel/logs/solo-integration/rev-integrator-union.cmd.txt`.
- ZERO production bytes: no kernel/src/vmm_smoke/init/tools/loader
  edits, no impl-pin/doc edits.
