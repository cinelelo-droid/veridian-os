# AUDIT-MERGE-28 -- lane-fidelity audit of `f968a81f9..b297aeee9`

**Lane:** `audit/merge-28` | **Window:** `f968a81f9..b297aeee9` on
`wave1/integration` (the integrator window since audit-merge-27's
landing merge `f968a81f9`) | **Verdict: 0c/0M/3m/1n**

## Method

Every merge commit in the window was independently verified as a union
resolution: for each merge `M` with parents `(P1, P2)`, the contested
files (TRACK-U ledger, lib.rs MODS/ROWS/END-decl surfaces, .gitignore
negations, junction production files) were re-derived as line-set unions
of the two sides' deltas over the merge base and compared against the
committed result at `M`. Both-sides' admits must each appear exactly
once post-merge; END appends must be chronological by landing order;
MODS/ROWS admits sorted; decls deduplicated (the cfg-exclusive `iommu`
pair is the only legit duplicate); and every junction file marker-free.
Census and recount literals were re-counted live at the window tip.
Review surfaces were checked byte-identical across their corr merges
except append-only addenda. Expected-red enumeration uses the sorted
FAILED-name diff between paired base (`f968a81f9`) and tip
(`b297aeee9`) host-suite runs -- never totals.

## Merge census

Nine merge commits (seven on the first-parent spine plus
`1459e025a`/`e67a271d5` absorbed via second-parent edges); two lanes
landed by first-parent fast-forward chains.

| sha | subject | orientation | union verdict |
|-----|---------|-------------|---------------|
| `683cc1ec5` | Merge origin/wave1/integration into feat/w24-cpuhp-online | lane-side fusion (P1 feat tip `c2da36f3f`, P2 spine `162de50d6`; base `99edf8e52` -- stale base) | union-complete; adopted as first-parent spine |
| `0f0b657bc` | Merge rev/w24-blk-persist-verify into wave1/integration | integration (P1 `683cc1ec5`, P2 `3a0a2fad4`; base `162de50d6`) | union-complete |
| `f6e609bcf` | Merge rev/w24-cpuhp-online into wave1/integration | integration (P1 `5161d98bf`, P2 `dc9ae743b`; base `683cc1ec5`) | **union-incomplete** -- m-AM28-1: `r_corr_w24_blk_persist_verify` END-decl tail truncated |
| `208610375` | Merge feat/w24-third-reset-bound into wave1/integration | integration -- **stale base** (lane cut at `b738f8dc5`, merged against `f6e609bcf`) | **union-incomplete** -- m-AM28-2: 14 END-decl block tails truncated (48 lines) |
| `1459e025a` | Merge feat/w24-init-progress into wave1/integration | integration -- stale base (P1 `208610375`, P2 `f53e1a7f4`; base `8be51e6b5`; absorbed via `e67a271d5`'s P2) | union-complete; sanctioned loader re-aim `4015/4017 -> 4018` |
| `e67a271d5` | Merge wave1/integration into corr/w24-cpuhp-online | lane-side fusion (P1 `40f1729c1`, P2 `1459e025a`; base `f6e609bcf`; adopted via `92308cb37`'s P2) | union-complete; carries the deliberate `park.*` rewrite |
| `92308cb37` | Merge wave1/integration into rev/w24-third-reset-bound | lane-side fusion (P1 `85aa0bcec`, P2 `53e573cef`; base `208610375`) | union-complete; adopted as spine |
| `8d8fa8db1` | Merge rev/w24-init-progress into wave1/integration | integration (P1 `92308cb37`, P2 `9579bbc77`; base `1459e025a`) | union-complete |
| `b297aeee9` | Merge corr/w24-init-progress into wave1/integration | integration (P1 `2839767a4`, P2 `3c14b7742`; base `8d8fa8db1`) | union-complete; admit-position artifact healed (n-AM28-1) |

Landing mechanics: six lanes carry dedicated integration merges
(rev-bpv `0f0b657bc`, rev-cpuhp `f6e609bcf`, feat-third-reset
`208610375`, feat-init-progress `1459e025a`, rev-init-progress
`8d8fa8db1`, corr-init-progress `b297aeee9`). The first-parent spine
threads two lane-side fusions whose P1 is the lane and whose P2 is
the spine -- `683cc1ec5` (feat-cpuhp self-adoption, absorbing
feat-bpv's tip `162de50d6`, itself a direct child of window base
`f968a81f9`, on the second-parent edge) and `92308cb37`
(rev-third-reset self-adoption, absorbing corr-cpuhp's tip
`53e573cef` on the second-parent edge, which in turn carries
`e67a271d5` -> `1459e025a` -- the feat-init-progress integration
merge itself enters via that second-parent chain, the audit-27
n-AM27-2 reversed-orientation pattern repeated). Two lanes landed by
first-parent fast-forward chains (no merge object): corr-bpv
`9a3ae2a8c`/`5161d98bf` threaded by `f6e609bcf`'s P1, and
corr-third-reset `3c76418a3`/`2839767a4` threaded by `b297aeee9`'s
P1.

## Per-merge union verification

### `683cc1ec5` -- feat/w24-cpuhp-online lane-side fusion (adopted)

Contested: `.gitignore`, TRACK-U, lib.rs, linux_leg.rs. Union line-set
complete -- the fusion unions the stale-base feat branch (`99edf8e52`)
against spine `162de50d6`; every ORPHAN delta is comment-shape noise
(repeated END-decl template lines counted per-occurrence). The feat
lane's cpuhp machinery (smp_entry AP, `// W24 (cpuhp-online)` arms)
lands verbatim; the spine's rev-side content untouched.

### `0f0b657bc` -- rev/w24-blk-persist-verify landing

Contested: `.gitignore`, TRACK-U, lib.rs. Union line-set complete;
review pin + doc + sidecar land byte-identical; ORPHAN deltas are
blank/separator comment-shape noise only.

### `f6e609bcf` -- rev/w24-cpuhp-online landing -- DEFECT m-AM28-1

Contested: TRACK-U, lib.rs. **Union-incomplete:** the merge dropped two
committed tail lines from `pub mod r_corr_w24_blk_persist_verify;`'s
END-decl comment block -- the `// Decl at END -- every prior
END-reaching reader carries the` template line and the `// verify):
this lane's END decl */` closer, leaving `// successor_admits hatch.
/* Re-aim (corr-w24-blk-persist-` dangling mid-word. Neither parent
deleted them (P1 `5161d98bf` carries the intact block; P2 `dc9ae743b`
is the review side that did not author them) -- the merge resolution
truncated them: integrator-owned union loss, pinned `defect_am28_1`
(expected-red until a corr lane restores the bytes verbatim).

### `208610375` -- feat/w24-third-reset-bound landing (STALE-BASE) -- DEFECT m-AM28-2

Contested: `.gitignore`, TRACK-U, lib.rs, linux_leg.rs.
**Union-incomplete:** the merge truncated the contiguous END-decl
comment region `r_rev_w21_cf9_reset`..`r_rev_w24_cpuhp_online`
(16 decl blocks; tails of 14 lost lines) -- 48
committed lines dropped: 12 `// Decl at END` template lines, 13
`this lane's END decl */` closers, 13 inter-decl blank lines, 7
`// ===` separators, and 3 content lines (corr-w24-ap-bringup-bound's
`// sidecar kernel/logs/solo-integration/` wrap; corr-w24-blk-
persist-verify's `// kernel/src/shared/init/tools/vmm_smoke bytes.
Corr doc` scope line + `// kernel/logs/solo-integration/` sidecar
wrap). The lane side (stale base `b738f8dc5`) never carried these
blocks at all -- the merge resolution truncated them: integrator-owned
union loss, pinned `defect_am28_2` (expected-red). The feat lane's own
append (`r_w24_third_reset_bound` decl + block) lands verbatim at END;
the `W17R_MAX_RESETS = 3` bump, `W24_DLVRY_BOUNCE_BOUND` streak, and
`w14_script_off` retirement all land (sanctioned supersessions --
see Expected-red). The linux_leg ORPHAN deltas are code-shape noise
(brace/print lines of the unioned blocks).

### `1459e025a` -- feat/w24-init-progress landing (stale base)

Contested: `.gitignore`, TRACK-U, lib.rs, init/src/loader.rs,
linux_leg.rs, uart16550.rs. Union line-set complete. The two loader
`limit:` drops (`4015`, `4017`) are the integrator's sanctioned union
re-aim to `4018` with verbatim provenance (`Re-aim (union
w24-third-reset-bound + w24-init-progress): 129 measured on the
triple union + third-reset's +1 PT_LOAD page = 130 -- band
3888..4018 inside the same fence headroom (4018..4096)`) -- measured
demand 130 equals the re-aimed band capacity exactly, honest. The
union-created `vmm_smoke` borrow conflict (F-W24IP-REV-1: seven
bare-vs-park locals inside the `if park_bound` block) is verified
real at this merge -- fixed later by `e67a271d5`/`5d2b29a73`'s
corr-authored `park.*` rewrite, not by this merge.

### `e67a271d5` -- corr/w24-cpuhp-online lane-side fusion (adopted via `53e573cef`)

Contested: TRACK-U, lib.rs, linux_leg.rs. Union line-set complete.
The linux_leg DROP deltas are the corr lane's own deliberate rewrite
closing F-W24IP-REV-1 (`uart_rx.w24_park_state()` ->
`park.uart_rx.w24_park_state()`, `w1x_script_off` ->
`*park.w1x_script_off`) -- lane-authored, verified the union
compiles (`cargo check -p vmm_smoke --target x86_64-unknown-none`
PASS at tip).

### `92308cb37` -- rev/w24-third-reset-bound lane-side fusion (adopted)

Contested: TRACK-U, lib.rs. Union line-set complete; review pin +
doc + sidecar + the five defect pins land verbatim; the lone ORPHAN
delta is a blank line.

### `8d8fa8db1` -- rev/w24-init-progress landing

Contested: TRACK-U, lib.rs. Union line-set complete on every
contested file; the three defect pins and review surface land
verbatim.

### `b297aeee9` -- corr/w24-init-progress landing

Contested: TRACK-U, lib.rs. Union line-set complete. The corr lane's
sorted admits unioned into unsorted position (its sorted insert
followed the already-landed `corr-w24-third-reset-bound` members in
both MODS and ROWS) -- position artifact, no semantic effect; healed
in-branch (n-AM28-1).

## Lane-side fuse audit (TRACK-U / lib.rs / .gitignore)

- **TRACK-U rows:** all 12 window rows are singleton END-appends in
  landing order (`w24-blk-persist-verify`, `w24-cpuhp-online`,
  `w24-blk-persist-verify-rev`, `corr-w24-blk-persist-verify`,
  `w24-cpuhp-online-rev`, `w24-third-reset-bound`,
  `w24-init-progress`, `corr-w24-cpuhp-online`,
  `w24-third-reset-bound-rev`, `w24-init-progress-rev`,
  `corr-w24-third-reset-bound`, `corr-w24-init-progress`) -- line-start
  census 1 each at tip.
- **END decls:** the same 12 `pub mod` decls are singletons in
  landing order at END (chronology verified position-ascending).
- **MODS/ROWS admits:** all 12 `r_*` mod admits + 12 `| lane |`
  row admits are singleton members; sorted post-heal (n-AM28-1
  reseats `r_corr_w24_init_progress` + `| corr-w24-init-progress |`
  between the http-fetch and third-reset-bound members).
- **.gitignore:** 8 negation lines singletons (feat+rev evidence dirs
  for the four impl families; corr lanes author none).
- **Docs/sidecars:** all 12 lane docs (4 `docs/tracku/W24_*.md` impl +
  4 `docs/reviews/REVIEW-W24-*.md` + 4 `docs/tracku/CORR_W24_*.md`)
  and all 12 `kernel/logs/solo-integration/*.cmd.txt` sidecars
  present; six carry TIMESTAMP headers, six carry their own banner
  shape (observed-consistency per audit-27).
- **Dedup:** zero duplicate `pub mod X;` decl lines at tip (the
  `iommu` cfg-exclusive pair legit).

## Review-surface integrity (byte-identity except addenda)

The four review surfaces (`REVIEW-W24-{BLK-PERSIST-VERIFY,
CPUHP-ONLINE,THIRD-RESET-BOUND,INIT-PROGRESS}.md`) are byte-identical
from their rev-lane heads to tip except append-only `## Corrective
addendum (corr-*)` sections (1/2/5/3 CLOSED rows). All eleven window
`defect_*` pin names are verbatim in their review pin files; the corr
lanes closed them via real fixes -- assertions untouched, all eleven
green at tip (none in the tip FAILED set).

## Live recounts (at tip `b297aeee9`)

| literal | window base | tip | delta | provenance |
|---------|------------|-----|-------|------------|
| `init/src/loader.rs` lines | 5,032 | 5,046 | +14 | `208610375` +3 (third-reset stage_span re-aim union), `1459e025a` +11 (init-progress union re-aim provenance) |
| `init/src` census total | 7,143 | 7,157 | +14 | same (only the loader arm drifted; 5 sibling arms live-exact) |
| TRACK-U `\| `-rows | 756 | 768 | +12 | 12 window lanes (769 with this lane's row) |
| `pub mod` decls | 974 | 986 | +12 | 12 window lanes (987 with this lane's decl) |
| loader `stage_span` limit | 4,014 | 4,018 | +4 | third-reset 4,015 -> init-progress 4,017 -> union 4,018, demand 130 = capacity 130 |

## Expected-red classification (paired base->tip FAILED diff)

Base `f968a81f9` suite: 9,347 passed / 571 failed. Tip `b297aeee9`
suite: 9,436 passed / 586 failed. Sorted FAILED-name diff: 16
newly-red, 1 flipped green.

| pin | class | verdict |
|-----|-------|---------|
| `r_audit_merge12_w1::defect_am12_1_dup_loader_arm` | integrator-owned census drift (arm vs live recount) | m-AM28-3 -- healed |
| `r_audit_merge_27::defect_states_verbatim` | prior-audit frozen tip truth: `=> 5_032` literal + arm==live superseded by the +14 | same -- red either way post-heal (literal gone) |
| `r_audit_merge_27::sanctioned_supersessions_honest` | prior-audit frozen tip truth: `limit: 4014` superseded by sanctioned re-aims to 4018 | sanctioned -- honestly red |
| `r_corr_w24_cpuhp_online::corr_scope_zero_production_bytes` | head-relative purity (merge-base == HEAD on the spine) | sanctioned -- green in lane context |
| `r_corr_w24_init_progress::corr_scope_zero_production_bytes` | same | same |
| `r_corr_w24_third_reset_bound::corr_scope_zero_production_bytes` | same | same |
| `r_rev_w24_blk_persist_verify::impl_and_rev_zero_production_bytes` | same | same |
| `r_rev_w24_blk_persist_verify::machinery_present_at_tip` | frozen `limit: 4014` literal superseded | sanctioned -- honestly red |
| `r_rev_w24_cpuhp_online::scope_zero_production_bytes` | head-relative purity | sanctioned |
| `r_rev_w24_init_progress::scope_zero_production_bytes` | same | same |
| `r_rev_w24_third_reset_bound::impl_scope_and_rev_purity` | same | same |
| `r_rev_w17_userspace_bind::arbitration_pick_consume_verified` | 600-byte window undersized vs the cpuhp park-arm restructure (sanctioned F-W24CH-REV-1 fix) | sanctioned -- honestly red |
| `r_rev_w21_cf9_reset::door_semantics_rederived` | frozen `W17R_MAX_RESETS = 2` superseded by third-reset's sanctioned 2->3 | sanctioned |
| `r_w17_producer_absence::slot_drain_mechanism_verbatim` | 4000-byte window undersized vs in-window linux_leg growth (+4.5k between service and drain check) | sanctioned |
| `r_w21_cf9_reset::door_arm_semantics` | frozen `W17R_MAX_RESETS = 2` superseded | sanctioned |
| `r_w21_console_open::staged_door_contract` | frozen `w14_script_off == W14_SCRIPT.len()` needle retired by `74377cbfe` | sanctioned |

Flipped green: `r_rev_w20_pdptr_shadow::zero_unowned_production_bytes`
-- the head-relative purity pin goes green when HEAD lands at the
integration tip (red at base by the same mechanism).

This lane's own writes flip exactly four pins vs the audited tip:
`defect_am28_1` + `defect_am28_2` red by design;
`r_audit_merge_27::heals_and_dedup_honest` red -- its frozen
`=> 5_032 /* heal (audit-merge-27)` arm literal is superseded by this
lane's `=> 5_046` re-aim (same class as defect_am24_2's frozen `5_016`
clause -- frozen audited truth, honestly red, never edited);
`r_audit_merge12_w1::defect_am12_1_dup_loader_arm` green -- the healed
arm equals live again (m-AM28-3 discharged).

Persistent: `defect_am24_2_loader_arm_unreaimed` stays red at tip --
the m-AM24-2 arm went stale again in-window (+14: `208610375` +3,
`1459e025a` +11); this lane healed the cell (`5_032 -> 5_046`); the
pin's frozen `live == 5_016` clause keeps it honestly red post-heal
(assertions never edited).

The 11 window `defect_*` pins do not appear in either list: authored
in-window (absent at base) and green at tip via real corr fixes.
This lane's own `defect_am28_1`/`defect_am28_2` assert the FIXED
state -- expected-red until a corr lane restores the dropped
comment bytes.

## Marker sweep

Zero `<<<<<<<`/`=======`/`>>>>>>>`/`|||||||` line-start markers in
`.gitignore`, TRACK-U, lib.rs, and linux_leg.rs at every merge result
and at tip.

## Heals (integrator-owned, in-branch, narrated)

1. `r_corr_w24_init_progress` MODS admit moved to sorted position
   between `r_corr_w24_http_fetch` and `r_corr_w24_third_reset_bound`
   -- `/* heal (audit-merge-28): ... */`.
2. `| corr-w24-init-progress |` ROWS admit moved to the same sorted
   position -- `/* heal (audit-merge-28): ... */`.
3. `"init/src/loader.rs" => 5_032 -> 5_046` loader census arm
   re-aimed to live recount -- `/* heal (audit-merge-28): ... */`
   (m-AM24-2 / m-AM28-3).

Zero production bytes touched; zero `defect_*` assertions touched;
zero invariants weakened.

## Findings

- **m-AM28-1 (m):** merge `f6e609bcf` (rev/w24-cpuhp-online landing)
  truncated `r_corr_w24_blk_persist_verify`'s END-decl comment-block
  tail -- the `// Decl at END` template line and the `// verify):
  this lane's END decl */` closer dropped, the `/* Re-aim` opener
  left dangling mid-word. Neither parent deleted them;
  integrator-owned union loss. Pinned `defect_am28_1` (expected-red).
- **m-AM28-2 (m):** merge `208610375` (feat/w24-third-reset-bound
  landing, stale base) truncated the contiguous END-decl region
  `r_rev_w21_cf9_reset`..`r_rev_w24_cpuhp_online` -- 48 committed
  comment lines dropped: 12 `Decl at END` lines, 13 `this lane's
  END decl */` closers, 13 inter-decl blanks, 7 `// ===` separators,
  and 3 content lines (sidecar-path wraps for corr-w24-ap-bringup-
  bound and corr-w24-blk-persist-verify, plus corr-w24-blk-persist-
  verify's scope line). Integrator-owned union loss. Pinned
  `defect_am28_2` (expected-red).
- **m-AM28-3 (m):** m-AM24-2 reopened -- the `=> 5_032` loader census
  arm lagged the live 5,046-line recount by +14, all in-window
  (`208610375` +3 third-reset union, `1459e025a` +11 init-progress
  union; neither merge re-derived the cell). Healed in-branch per
  the brief; `defect_am24_2` stays red on its frozen audited-truth
  clause.
- **n-AM28-1 (n):** the corr-w24-init-progress MODS/ROWS admits
  unioned into unsorted position at merge `b297aeee9` (the lane's
  sorted insert followed the already-landed corr-w24-third-reset-
  bound members -- position artifact, no semantic effect
  (`successor_admits` is a membership check)); healed in-branch.

## Verified claims (spot-checked, not exhaustive)

- The stage_span union re-aim `4018` at `1459e025a` re-derives honest:
  feat ELF 112 PT_LOAD + 16 stack + DDENV = demand 129 (limit 4017
  lane aim), union-fixed ELF 113 -> 130 = limit 4018; band
  3888..4018 = capacity 130 = measured demand exactly; fence
  4018..4096 untouched.
- `e67a271d5`'s linux_leg `park.*` rewrite is the corr-authored fix
  for F-W24IP-REV-1's union-created borrow conflict -- the union
  compiles at tip (both feature variants PASS).
- `74377cbfe` (feat third-reset lane commit) retired
  `w14_script_off == W14_SCRIPT.len()` and bumped
  `W17R_MAX_RESETS` 2 -> 3 -- sanctioned lane edits, frozen-literal
  supersessions classified not chased.
- The corr-w24-cpuhp-online park-arm restructure (`// W24: the
  `ipi` latch is never storm-gated`) is the sanctioned fix the
  rev pin's remote-IPI-single-slot defect demanded; the older
  pins' fixed-size window asserts honestly superseded.
- All 12 window lanes' review docs byte-identical except
  append-only corrective addenda; all 11 defect pins verbatim.
