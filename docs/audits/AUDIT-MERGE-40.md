# AUDIT-MERGE-40 -- union-merge audit of `fb7086b80..2a119ae9c`

Lane: `audit/merge-40`, branched off the window-end tip
`2a119ae9c`. Window = the seven merges that landed after
audit-merge-39's landing (bound `fb7086b80` is itself the
post-audit-39 integrator heal). PR base
`wave1/integration`.

Scope: union completeness vs both parents on every junction
file; pin flip-state classification at tip (the reds
audit-39 left + in-window drift); gates re-run at tip.

**VERDICT: 1c/0M/2m/1n.**

## Merge-survival table

| merge | subject | parents | union verdict |
|-------|---------|---------|---------------|
| `b273afa0e` | Merge remote-tracking branch 'origin/review/w25-clone3' into wave1/integration | `fb7086b80` + `26e3e9248`; doc-only landing | Two files added (`docs/tracku/reviews/w25-clone3.md` + `kernel/logs/solo-integration/rev-w25-clone3.cmd.txt`); zero junction contention. Review verdict PASS 0C/0M/0m/0n -- no TRACK-U row or pin mod owed (review/w25-pidfd precedent) -- n-AM40-1. |
| `3c05ad877` | Merge feat/w25-landlock into wave1/integration | `b273afa0e` + `43a845da8`; landing | All junction files union-adopted: .gitignore + TRACK-U + lib.rs UNION-EXACT (zero removals vs P2); linux_leg.rs +148/-0 (w25ll decls + arms + done print appended after w25cl's); **loader.rs UNION-DIFF on the mega-line: P1's prov chain kept but the lane's twelve-byte `/* Re-aim (w25-landlock` clause opener dropped -- m-AM40-1 (healed in-window at `d17523acd`, restored verbatim-identical to the lane text in chronological position).** TRACK-U `| w25-landlock |` row + END decl admitted. |
| `e0c18f769` | Merge feat/w25-openat2 into wave1/integration | `3c05ad877` + `f00dbbdd0`; landing | All junction files union-adopted; linux_leg.rs +279/-0 (w25o2 census block after w25ll); TRACK-U row + END decl admitted; loader.rs prov clause appended + `limit` left at the lane's own-tip 4054 -- **the union re-measure was skipped: merged-union FEATURED ELF demand is 167 (150 PT_LOAD = 124+15+11) so the armed band under-covers by one slot; the loader preflight denies staging -- vmm_smoke can never launch on this tree -- c-AM40-1 (healed in-window at `3980afc3a`).** |
| `d17523acd` | Merge remote-tracking branch 'origin/review/w25-landlock' into wave1/integration | `e0c18f769` + `fd819ee47`; landing | Union-complete on .gitignore/TRACK-U/lib.rs; the merge ALSO carries the integrator heal restoring the `/* Re-aim (w25-landlock` prov-clause opener verbatim (byte-identical to `3c05ad877^2`'s lane text, positioned after `(integrator, w25-clone3 union)` and before `(w25-openat2)` -- verified `lc == tc`) -- m-AM40-1 discharged here. rev doc + pin + sidecar + `| w25-landlock-rev |` row admitted. |
| `3980afc3a` | Merge remote-tracking branch 'origin/wave1/integration' into feat/w25-getrandom | `f845926f4` + `d17523acd`; lane fusion, ff-adopted | Union-complete on all junction files; the lane fusion carries the union supersession re-measure: `limit: 4054 -> 4055` with the honest clause (150 PT_LOAD = 124+15+11, demand 167, band 3888..4055 inside fence 4055..4096, merged-tip ELF sha256 `763ea17a6ad86338593a8fe3ec24ab35c39a54652c6d10ef65f5dd5ea8041da0`) -- c-AM40-1 discharged here. `| w25-getrandom |` row + END decl admitted. |
| `4a3e3123e` | Merge remote-tracking branch 'origin/review/w25-openat2' into wave1/integration | `3980afc3a` + `b12e4329f`; landing | Union-complete on .gitignore/TRACK-U/lib.rs (rev pin `r_rev_w25_openat2.rs` + `| w25-openat2-rev |` row + END decl admitted); `defect_C_w25o2_rev1_stage_span_band` authored asserting `limit >= 4055` + the demand-167 prov -- GREEN at tip via the getrandom re-aim. |
| `35dc44510` | Merge remote-tracking branch 'origin/corr/w25-landlock' into wave1/integration | `4a3e3123e` + `a93e6e1be`; landing | Union-complete on all junction files; corr doc + `r_corr_w25_landlock` pin + sidecar + `| corr-w25-landlock |` END row + review-doc `## Corrective addendum` admitted; the row edits carry the F-W25LL-REV-2 byte-exact garble quote (`prhintk-omute  rc=1w` two-spaced) and the F-W25LL-REV-3 feed-claim correction in `docs/tracku/W25_LANDLOCK.md` (names `w24 m fed gen=0 @exits=1` :9589; discloses the staged-but-unfired w25fp latch `stq=220` :103409). |

Integrator heal on the spine (non-merge, verbatim-minimal
verified):

| commit | subject | verdict |
|--------|---------|---------|
| `2a119ae9c` | heal: re-anchor landlock stage_span armed-band pins 4054->4055 | +3/-3 on `r_corr_w25_landlock.rs` (1) + `r_rev_w25_landlock.rs` (2); pure needle swap, no comment edits -- the in-window-authored sites only. Residual superseded-literal sites left for the audit sweep: folded into m-AM40-2. |

## Findings

- **c-AM40-1 (c, healed in-window)** -- `e0c18f769` armed
  `limit: 4054` (the lane's own-tip band) without
  re-measuring the merged union; the merged-union FEATURED
  ELF (agent.ld-linked, `--features w22-virtio-console`)
  spans 150 PT_LOAD pages (124+15+11) + 16 stack + DDENV =
  demand 167 > 166 slots. The loader's preflight denies
  staging (`staging demand 167 exceeds declared span
  3888..4054; denied`) -- vmm_smoke never launches on that
  tree. rev/w25-openat2 flagged it as F-W25O2-REV-1 (same
  union-supersession class as F-W25SD-REV-1 /
  F-W25V6-REV-1 / F-W25FN-REV-2). Healed in-window at
  `3980afc3a`: the getrandom union re-measured on the merged
  tree and armed `limit: 4055` with the honest prov clause.
  Discharged at tip: this lane rebuilt the FEATURED union
  ELF byte-exact -- sha256
  `763ea17a6ad86338593a8fe3ec24ab35c39a54652c6d10ef65f5dd5ea8041da0`,
  3 LOAD segs, 150 pages, demand 167;
  `r_rev_w25_openat2::defect_C_w25o2_rev1_stage_span_band`
  GREEN.
- **m-AM40-1 (m, healed in-window)** -- `3c05ad877`'s union
  kept P1's prov chain verbatim minus the lane's `/* Re-aim
  (w25-landlock` clause opener (F-W25LL-REV-1, 12 bytes of
  union loss inside the mega-line). `d17523acd` restored it
  verbatim: the merged clause at tip is byte-identical to
  the lane text at `3c05ad877^2` and sits in chronological
  position. `r_corr_w25_landlock::corr_rev1_prov_clause_
  healed` GREEN at tip.
- **m-AM40-2 (m, healed in-window by this lane)** -- the
  getrandom armed-band re-aim (`4054 -> 4055`) superseded
  the `limit: 4054` live-band assert family: eighteen
  sites across twelve pin files (sixteen `limit: 4054`
  live-needle asserts + two value-capture asserts on
  `live_stage_span_limit`). `2a119ae9c` re-anchored the
  three in-window-authored landlock sites; the
  lane-historical probe in `r_rev_w25_openat2` (reads its
  own lane tip via `git show`) stays verbatim by design;
  this lane re-anchored the residual thirteen live-needle
  sites + the two value-capture sites + the chained
  `pf.contains` source needle + `r_corr_ext_smp_pins`'s
  `demand 160` mention-count (carryover red since the
  audit-37 era; re-counted 4 -> 7 -- the demand-160
  clauses recur in the prov chain). `defect_am40_1` pins
  the re-anchored state. Re-anchored sites, all
  disclosed:
  - `r_w25_timerfd::stage_span_reaimed` (needle array)
  - `r_w25_clone3::stage_span_reaimed` (contains probe)
  - `r_w25_openat2::stage_span_reaimed` (contains probe)
  - `r_w25_pidfd::stage_span_reaimed` (contains probe)
  - `r_w25_fanotify::stage_span_reaimed` (needle array)
  - `r_corr_ext_smp_pins::corr_reaimed_literals_verified`
    (`matches("limit: 4054")` singleton + `matches("demand
    160")` count 4 -> 7)
  - `r_audit_merge38::{merge_unions_verified,
    stage_span_chain_verified,
    defect_m_am38_1_seccomp_stage_span_clause_dropped}`
    (three `matches(...).count() == 1` live probes)
  - `r_audit_merge39::{merge_unions_verified,
    stage_span_chain_verified,
    defect_m_am39_4_superseded_band_literals,
    discharged_states_documented}` (four live probes + the
    chained `pf.contains("limit: 4054")` source needle on
    r_w25_pidfd)
  - `r_corr_w25_seccomp::corr_rev1_stage_span_healed_
    integrator_side` (value-capture `live_stage_span_limit`
    assert `"4054" -> "4055"` + the same test's prov-END
    tail re-anchored to the getrandom clause: clause needle
    `integrator, w25-clone3 union` -> `union w25-getrandom,
    FEATURED re-measure on this merged tree`, band
    arithmetic `3888 + 166 = 4054` -> `3888 + 167 = 4055`,
    measure literals `149 PT_LOAD/123+15+11/demand 166/
    3888..4054` -> `150 PT_LOAD/124+15+11/demand 167/
    3888..4055`)
  - `r_rev_w25_fanotify::prov_chain_union_entries_present`
    (value-capture `live_stage_span_limit` assert
    `4_054 -> 4_055`)
- **n-AM40-1** -- `b273afa0e` (review/w25-clone3) is a
  doc-only landing: review doc + sidecar, PASS
  0C/0M/0m/0n, no TRACK-U row or pin mod owed (the
  review/w25-pidfd doc-only precedent).

Waived classes (carried, not window findings):

- `corr_scope_*` pin family red-by-construction (~40 pins):
  post-merge `git merge-base` diff collapse; expected-red
  closure class per audit-merge-38 precedent.
- Frozen-census drift pins red at tip (expected-red,
  superseded by this lane's recounts):
  `r_audit_merge{25,26,34,35,36,37,38,_27,_28}::
  defect_states_verbatim` + `r_audit_merge{37,38,39}::
  decl_census` + `r_audit_merge{38,39}::
  merge_unions_verified` + `r_audit_merge39::
  defect_states_verbatim` (row census 913 -> 925 -> 931 ->
  932; decl census 1,144 -> 1,151; defect sites 810 -> 824
  -> 832 with this lane's own file).
- `r_rev_w25_chroot_pivot`'s four defect_m_* pins:
  discharged pre-bound (the corr-w25-chroot-pivot landing
  `ff394511c` between audit-39's tip and `fb7086b80`) --
  all green at tip.
- Ambient red floor: ~807 sorted FAILED names at the bound
  (810-test census; the corr_scope family + frozen censuses
  + historical defect_* pins awaiting integrator heals).

Heals verified verbatim-minimal: `d17523acd` (the prov
clause opener, inside the merge resolve) and `2a119ae9c`
(three needle swaps).

## Union completeness summary

Zero silent content loss at any of the seven merges:

- **.gitignore**: union-exact at every merge; seven lane
  negation pairs present in chronological order at the
  chain tail.
- **TRACK-U-NATIVE-USERLAND.md**: row-name multiset
  monotonic 925 -> 931 (six window rows appended
  chronological at the END block; every `-` line in the
  per-merge diffs is a row edit carrying healed text --
  signalfd/pidfd carrier offsets and the w25-landlock
  garble quote).
- **lib.rs**: zero END-decl removals at any merge;
  MODS/ROWS sorted inserts preserved; `// Decl at END`
  hatch intact; 25,151 lines at tip.
- **init/src/loader.rs**: prov chain 47 clauses
  chronological ending at `Re-aim (union w25-getrandom,
  FEATURED re-measure on this merged tree)`; `/* Re-aim
  (w25-landlock` opener present (the healed state); one
  armed `limit:` spec = `4055`; arithmetic honest -- the
  FEATURED union ELF rebuilt byte-exact at this lane
  (sha256 `763ea17a..`, 150 PT_LOAD 124+15+11 = demand
  167, band 3888..4055 inside fence 4055..4096).
- **vmm_smoke/src/linux_leg.rs**: census decls + THR-scan
  arms + tail-flush mirrors + done prints for w25cl <
  w25ll < w25o2 < w25gr in lane order; arm-closing braces
  compile (`cargo check` PASS).
- **Committed conflict markers**: zero line-anchored
  `<<<<<<<`/`=======`/`>>>>>>>`/`|||||||` anywhere in the
  merged tree at tip (sweep covers every file any window
  merge touched; kernel/logs verbatim-artifact dirs
  excluded by convention).

## Pin flip-state classification at tip

| pin | state at bound | state at tip | class |
|-----|----------------|--------------|-------|
| `r_corr_w25_seccomp::corr_scope_declared_surfaces` | red | red | unsatisfiable-by-design (post-merge collapse); waived |
| frozen censuses (`decl_census`/`defect_states_verbatim`/`merge_unions_verified` family) | red | red | ambient committed-delta census; superseded by this lane's recounts |
| `r_rev_w25_chroot_pivot::defect_m_*` x4 | red (at audit-39 tip) | green | discharged pre-bound at `ff394511c` |
| 8 superseded-literal pins | red (at audit-39 tip) | green | healed at `fb7086b80` |
| `r_corr_w25_landlock` + `r_rev_w25_landlock` armed-band probes x3 | red (post-getrandom) | green | healed at `2a119ae9c` |
| 13 residual `limit: 4054` live-needle sites + 2 value-capture sites + chained pf needle + `demand 160` count | green (at bound) | red | ambient committed-delta (m-AM40-2); re-anchored by this lane -- green at head |
| `r_corr_w25_landlock::corr_scope_records_domain_only` | green | red | corr_scope red-by-construction (post-merge scope collapse); waived |
| `r_rev_w25_openat2::defect_C_w25o2_rev1_stage_span_band` | n/a (authored in-window) | green | defect pin discharged by `3980afc3a` |
| `r_rev_w25_openat2` lane-historical `limit: 4054` probe | n/a | green | probes its own lane tip -- immutable history, stays |

Sanctioned re-anchors authored (m-AM40-2): the thirteen
live `limit: 4054` needle sites -> `4055` across eight pin
files, two value-capture asserts -> `4055`
(r_corr_w25_seccomp + r_rev_w25_fanotify), the seccomp
pin's prov-END tail -> the getrandom clause (six literal
swaps), the chained `pf.contains("\"limit: 4054\"")` source
needle -> `4055`, and `demand 160` mention-count 4 -> 7 --
ten pin files total. Zero other bytes touched in those
files; assert messages + provenance comments kept
verbatim.

## Gates at tip `2a119ae9c`

- `cargo +nightly-2026-09-02 check -p vmm_smoke --target
  x86_64-unknown-none` -- PASS.
- `cargo build -p vmm_smoke --target
  x86_64-unknown-none --release --features
  w22-virtio-console` (agent.ld RUSTFLAGS) -- PASS; ELF
  sha256 `763ea17a..` byte-exact; 150 PT_LOAD pages
  (124+15+11); demand 167.
- `bash tools/check-abi-freeze.sh` -- PASS exit 0 (all 74
  manifest-touching transitions amendment-covered; frozen
  surface identical).
- Paired host lib suite: base `fb7086b80` 810 failed /
  10976 passed; head (this lane's committed tip) -- the
  sorted FAILED-name comm diff lives under
  `kernel/logs/audit-merge-40/`; head-only = this lane's
  additions green + the re-anchored sites discharged.

## Lane bookkeeping (this lane, `audit/merge-40`)

- `docs/audits/AUDIT-MERGE-40.md` (this file) +
  `docs/tracku/AUDIT_MERGE40.md` (lane card).
- `kernel/tests/r01a-host/src/r_audit_merge40.rs` -- ten
  tests: the merge-survival table (seven merges + heal),
  the six-lane window admits (+ doc-only review/w25-clone3),
  union junctions at tip (TRACK-U row census 932 = 931 +
  own; `pub mod` decl census 1,151 = 1,150 + own; marker
  sweep on all junction files; live literals `limit: 4055`
  / `demand 167` / `150 PT_LOAD` / `124+15+11` singletons;
  `"init/src/loader.rs" => 5_260` arm singleton), the
  stage_span prov chain order (clone3-union < landlock <
  openat2 < getrandom-union; healed clause opener verbatim;
  `limit:` singleton), the linux_leg census blocks
  chronological + wire-guarded (w25cl < w25ll < w25o2 <
  w25gr), the MODS/ROWS sorted admits, the whole-tree
  defect census (824 + own-file sites), `defect_am40_1`
  (the re-anchored state), discharged states, and lane
  bookkeeping.
- TRACK-U `| audit-merge-40 |` END row admitted after
  `| corr-w25-landlock |`.
- lib.rs x3 admits: sorted MODS (`"r_audit_merge40"` after
  `"r_audit_merge39"` before `"r_audit_pmint"`), sorted ROWS
  (`"| audit-merge-40 |"` after `"| audit-merge-39 |"`
  before `"| audit-mm-1 |"`), END decl appended after
  `pub mod r_corr_w25_landlock;` with the lane comment
  block + `/* Re-aim (audit-merge-40): this lane's END
  decl */`.
- `.gitignore` +2 negations
  `!kernel/logs/audit-merge-40/**/*.log` +
  `!kernel/logs/audit-merge-40/**/*.txt` appended at the
  END of the negation chain.
- Sidecar
  `kernel/logs/solo-integration/audit-merge-40.cmd.txt`
  carries the verbatim gate commands + tails; gate logs
  under `kernel/logs/audit-merge-40/` (the paired
  base-vs-head sorted FAILED-name comm diffs + the
  abi-freeze + cargo-check tails + the ELF re-measure
  transcript).
- ZERO production bytes authored (kernel/src, shared,
  libveridian, init/src, vmm_smoke, tools untouched).
