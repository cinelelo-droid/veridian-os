# AUDIT-MERGE-27 -- lane-fidelity audit of `d0b247ba0..867556ad8`

**Lane:** `feat/audit-merge-27` | **Window:** `d0b247ba0..867556ad8` on
`wave1/integration` (the integrator window since audit-merge-26's
lane-side landing fusion `b41958028`) | **Verdict: 0c/0M/1m/3n**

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
FAILED-name diff between paired base (`d0b247ba0`) and tip
(`867556ad8`) host-suite runs -- never totals.

## Merge census

Eleven merge commits; four lanes landed by fast-forward (no merge
commit).

| sha | subject | orientation | union verdict |
|-----|---------|-------------|---------------|
| `b41958028` | audit-merge-26: landing merge with rev-w24-http-fetch (`6cea376ba`) | lane-side fusion (P1 audit lane `56493f250`, P2 rev tip) | union-complete; one sanctioned lane-authored in-merge row re-aim |
| `2e7d60435` | Merge feat/audit-merge-26 into wave1/integration | integration (P1 `6c08b0e05`, P2 `b41958028`) | union-complete |
| `b738f8dc5` | Merge feat/w21-cf9-reset into wave1/integration | integration (P2 impl `c1b5b8560`) | union-complete |
| `f0dd1563e` | Merge feat/w24-guest-tick into wave1/integration | integration -- **stale base** (lane cut at `1822e413f`, merged against `b738f8dc5`) | union-complete; admit-position artifact healed (n-AM27-1) |
| `949063eeb` | Merge rev/w21-cf9-reset into wave1/integration | integration (P2 `b00610e78`) | union-complete |
| `6e2183013` | Merge rev/w24-guest-tick into wave1/integration | integration (P2 `40c9f9163`) | union-complete |
| `855ecb1b0` | Merge feat/w24-ap-bringup-bound into wave1/integration | integration (P2 `12c7b92af`) | union-complete |
| `99edf8e52` | Merge corr/w24-guest-tick into wave1/integration | integration (P2 `499421803`) | union-complete |
| `46237b725` | Merge wave1/integration into rev/w24-ap-bringup-bound | **lane-side fusion** absorbing `99edf8e52`; adopted onto the spine | union-complete (n-AM27-2) |
| `108a4b15d` | Merge feat/w24-http-complete into wave1/integration | integration (P2 `bd3d3480b`) | union-complete |
| `7907df269` | Merge wave1/integration into corr/w24-ap-bringup-bound | **lane-side fusion** absorbing `108a4b15d`; adopted as tip ancestor | union-complete (n-AM27-2) |

Fast-forward landings (no merge object): rev-w24-http-fetch
(`6cea376ba`), corr-w24-http-fetch (`6c08b0e05`), corr-w21-cf9-reset
(`9cda4952a`), corr-w24-ap-bringup-bound tip (`7907df269` + sidecar
`867556ad8` -- the corr lane's own fusion result became the first-parent
spine).

## Per-merge union verification

### `b41958028` -- audit-merge-26 lane-side fusion
Contested: TRACK-U, lib.rs (MODS/ROWS/END decls). Union line-set
complete. One non-union line observed and sanctioned: the audit lane
re-aimed its own TRACK-U row's census literals in-merge to post-union
truth (rows 742, decls 960) -- lane-authored, narrated in the commit
message ("union-resolved END appends; pin literals re-aimed to merged
tip"). Not a drop.

### `2e7d60435` -- audit-merge-26 integration landing
P1 `6c08b0e05` (carrying rev+corr-w24-http-fetch FF landings), P2
`b41958028`. Union line-set complete on TRACK-U + lib.rs; both sides'
END appends land in order (rev-w24-http-fetch decl, corr-w24-http-fetch
decl, then r_audit_merge26).

### `b738f8dc5` -- w21-cf9-reset impl landing
Union complete. The impl commit `c1b5b8560` (branched off the
rev-w24-http-fetch tip `6cea376ba`) carries the native-door machinery:
`W17R_CF9_PORT = 0xCF9`, the `w21_script` door-probe feed on shared
`queue_staged` plumbing, `GpaRec` widened 64->256, and the loader
stage_span re-aim `limit: 4010 -> 4014` with union demand re-measure 126
provenance (+8 loader lines -- the only init/src change in the window).

### `f0dd1563e` -- w24-guest-tick impl landing (STALE-BASE UNION -- special attention)
Lane cut at `1822e413f`; merged against `b738f8dc5` five merges later.
Deep verification:

- **linux_leg.rs semantic union: CORRECT.** The lane's real-TSC LAPIC
  TSC-deadline comparator sits at the park-loop site with both
  armed-park bounds live (`W24_DUE_GRACE_TSC` ~1s, `W24_ARMED_PARK_TSC`
  ~10s, `w24_apolls` census, `park.lapic.deadline_armed()` exemption).
  The http :80 wire peer (`W24_BODY`, `hcn`, `hcb`), the cf9 door
  machinery (`W17R_CF9_PORT`, `queue_staged(&p.w21_script...)`), and the
  w23 tcp trace (`w23_inj_trace`) are all present and mutually
  consistent at tip -- zero silent drops.
- **post-build.sh union: BOTH stagings kept** -- `usr/bin/cf9rst` (w21)
  and `usr/bin/tick-probe` (w24) blocks both present.
- **init overlay union: intact** -- the `tickprobe` cmdline gate runs
  the probe first.
- **consumer.rs:** lane-side only (P1 did not touch it); the
  `guest_tsc`/`tsc_deadline`/`tsc_fires`/`deadline_armed` model intact.
- **Artifact:** the lane's `r_w24_guest_tick` / `| w24-guest-tick |` +
  `| w24-guest-tick-rev |` admits unioned into unsorted position
  (two-sided insert before the shared `r_w24_virtio_rng` /
  `| w24-virtio-rng |` anchors -- ours-then-theirs append order). A
  position artifact, not a drop; membership checks are order-free.
  Healed in-branch (n-AM27-1).

### `949063eeb`, `6e2183013` -- review landings (rev-w21-cf9-reset, rev-w24-guest-tick)
Union-complete. Each rev lane's row/decl/pin lands once; review docs
and pin files authored fresh per lane.

### `855ecb1b0` -- w24-ap-bringup-bound impl landing
Union-complete; impl scope is vmm_smoke + evidence only, zero
kernel/src/shared/init/tools bytes.

### `99edf8e52` -- corr-w24-guest-tick integration merge
Union-complete; absorbed into the rev-w24-ap-bringup-bound lane by
`46237b725`'s second-parent edge.

### `46237b725`, `7907df269` -- adopted lane-side fusions (n-AM27-2)
Both lanes fused integration mid-flight (rev absorbing `99edf8e52`,
corr absorbing `108a4b15d`) and the fusion results were adopted onto
wave1/integration's first-parent spine rather than merged again.
Verified on the result's own terms: the absorbed integration-side END
appends precede the adopting lane's own in decl order
(`r_corr_w24_guest_tick` < `r_rev_w24_ap_bringup_bound` <
`r_w24_http_complete` < `r_corr_w24_ap_bringup_bound`), all singletons.

### `108a4b15d` -- w24-http-complete impl landing
Union-complete; evidence + pins only (zero production bytes).

## Lane-side fuse audit (TRACK-U / lib.rs / .gitignore)

- **TRACK-U rows:** all 13 window rows are singleton END-appends in
  landing order: `w24-http-fetch-rev`, `corr-w24-http-fetch`,
  `audit-merge-26`, `w21-cf9-reset`, `w21-cf9-reset-rev`,
  `corr-w21-cf9-reset`, `w24-guest-tick`, `w24-guest-tick-rev`,
  `corr-w24-guest-tick`, `w24-ap-bringup-bound`,
  `w24-ap-bringup-bound-rev`, `corr-w24-ap-bringup-bound`,
  `w24-http-complete`. Row census 740 -> 753 (+13); 754 with this lane's
  row.
- **lib.rs:** decl census 958 -> 971 (+13); 972 with this lane's decl.
  END-decl sequence is exactly the landing order above. Singleton
  dedup holds (only the cfg-exclusive `iommu` pair).
- **MODS/ROWS:** sorted at tip **after this lane's heal** -- see
  n-AM27-1.
- **.gitignore:** eight window negations singletons
  (`rev-w24-http-fetch`, `w21-cf9-reset`, `rev-w21-cf9-reset`,
  `w24-guest-tick`, `rev-w24-guest-tick`, `w24-ap-bringup-bound`,
  `rev-w24-ap-bringup-bound`, `w24-http-complete`); the one
  subtraction is corr-w24-http-fetch's lane-authored re-narration of
  its own comment block (PARTIAL honesty -- env-blocked carrier), not a
  negation drop.
- **`.cmd.txt` sidecars:** all 13 window lanes carry a consistent
  sidecar; four lead with their own header shape instead of a bare
  TIMESTAMP line (w21-cf9-reset's corr-authored CORRECTED note,
  w24-guest-tick's verbatim carrier invocation, w24-ap-bringup-bound's
  LANE banner, rev-w24-ap-bringup-bound's review header) --
  observed-consistency, not a defect.

## Review-surface integrity (byte-identity except addenda)

The four window review docs are byte-identical rev->tip except
append-only corrective addenda carrying `| CLOSED |` tables:
REVIEW-W24-HTTP-FETCH x8, REVIEW-W21-CF9-RESET x5,
REVIEW-W24-GUEST-TICK x4, REVIEW-W24-AP-BRINGUP-BOUND x4. Zero edits to
frozen rev pin files (`r_rev_w24_http_fetch`, `r_rev_w21_cf9_reset`,
`r_rev_w24_guest_tick`, `r_rev_w24_ap_bringup_bound` byte-identical
rev-head->tip). The 21 `defect_*` pin assertions are verbatim and all
green at tip -- closed by real corr fixes (decode band, tr_tbl re-arms,
`--` bytes, F-7 standalone-if), not edited assertions.

## Live recounts (at tip `867556ad8`)

| surface | base | tip | delta | source |
|---------|------|-----|-------|--------|
| TRACK-U `\| `-rows | 740 | 753 | +13 | 13 window lanes |
| `pub mod` decls | 958 | 971 | +13 | window lanes' decls |
| init/src census set | 7,135 | 7,143 | +8 | `c1b5b8560` stage_span re-aim |
| `init/src/loader.rs` | 5,024 | 5,032 | +8 | same |
| central-table users | 127 | 128 | +1 | w24-http-complete's pin |
| marker roster | 221 | 222 | +1 | committed rev evidence banner (n-AM27-3) |

## Expected-red classification (paired base->tip FAILED diff)

Base `d0b247ba0`: 9,197 pass / 551 fail. Tip `867556ad8`: 9,325 pass /
569 fail. Sorted-name diff: **1 flipped green, 19 newly red** -- all 19
sanctioned classes, zero unexplained:

| pin | class | driver |
|-----|-------|--------|
| `r_w24_virtio_rng::stage_span_reaimed_for_featured_demand` | frozen literal superseded | `c1b5b8560` stage_span `limit: 4010->4014` |
| `r_rev_w24_virtio_rng::source_needles_audit` | frozen literal superseded | same (`limit: 4010` needle) |
| `r_rev_w14_console_echo::same_arm_zero_doors_and_pacing_rederived` | frozen site census | `c1b5b8560` door-queue growth (`queue_staged` sites 9->11) |
| `r_rev_w21_console_open::staged_door_gate_and_fifo_rederived` | frozen site census | same (`== 9` frozen) |
| `r_corr_w21_console_open::corr_rev3_transient_rdai_window_closed` | frozen site census | feed gates 10->12 |
| `r_rev_w15_exception_delivery::gmap_overflow_rederived` | frozen literal superseded | `GpaRec;64`->`256` at `c1b5b8560` |
| `r_corr_w15_exception_delivery::corr_rev1_gmap_drop_counted` | frozen literal superseded | same |
| `r_corr_w21_cf9_reset::corr_scope_is_test_domain` | head-relative (merge-base..HEAD diff) | red at any checkout past lane truth |
| `r_corr_w24_http_fetch::corr_scope_is_test_domain` | head-relative | same |
| `r_corr_w24_guest_tick::corr_scope_is_test_domain` | head-relative | same |
| `r_corr_w24_guest_tick::corr_rev4_authored_bytes_ascii` | head-relative (diff-count `(1,1)` collapses at tip) | same |
| `r_corr_w24_ap_bringup_bound::corr_scope_is_test_domain` | head-relative | same |
| `r_rev_w24_http_fetch::zero_production_bytes` | head-relative purity | same |
| `r_rev_w24_guest_tick::impl_scope_and_zero_rev_production_bytes` | head-relative purity | same |
| `r_rev_w24_ap_bringup_bound::impl_scope_zero_production_bytes` | head-relative purity | same |
| `r_w24_http_complete::sorted_admit_positions` | hard END assert, no hatch | `r_corr_w24_ap_bringup_bound` appended after it -- declared by its own row |
| `r_audit_merge26::merge_unions_verified` | prior-audit frozen tip truth | rows 742/decls 960/init 7,135 superseded |
| `r_audit_merge26::sanctioned_supersessions_honest` | prior-audit frozen tip truth | `limit: 4010` superseded |
| `r_audit_merge26::defect_states_verbatim` | prior-audit frozen tip truth | `=> 5_009` + live 5,024 both superseded |

Flipped green: `r_rev_w20_pdptr_shadow::zero_unowned_production_bytes`
-- the head-relative purity pin goes green when HEAD lands at the
integration tip (red at base by the same mechanism).

Persistent: `defect_am24_2_loader_arm_unreaimed` stays red at tip -- the
m-AM24-2 arm was still stale; this lane healed the cell (`5_009 ->
5_032`); the pin's frozen `live == 5_016` clause keeps it honestly red
post-heal (assertions never edited).

The 21 window `defect_*` pins do not appear in either list: authored
in-window (absent at base) and green at tip via real corr fixes.

## Marker sweep

Zero `<<<<<<<`/`=======`/`>>>>>>>`/`|||||||` line-start markers in
`.gitignore`, TRACK-U, lib.rs, post-build.sh, and the overlay init at
every merge result and at tip. Roster +1 is a committed rev evidence
file's `=======` banner line -- lane evidence, not residue.

## Heals (integrator-owned, in-branch, narrated)

1. `r_w24_guest_tick` MODS admit moved to sorted position between
   `r_w24_ap_bringup_bound` and `r_w24_http_complete` --
   `/* heal (audit-merge-27): ... */`.
2. `| w24-guest-tick |` + `| w24-guest-tick-rev |` ROWS pair moved to
   sorted position before `| w24-http-complete |` --
   `/* heal (audit-merge-27): ... */`.
3. `"init/src/loader.rs" => 5_009 -> 5_032` loader census arm re-aimed
   to live recount -- `/* heal (audit-merge-27): ... */` (m-AM24-2).

Zero production bytes touched; zero `defect_*` assertions touched; zero
invariants weakened.

## Findings

- **m-AM27-1 (m):** m-AM24-2 carry-forward still stale at the audited
  tip -- the `=> 5_009` loader census arm lagged the live 5,032-line
  recount by +23 (+15 pre-window drift since the AM24-era aim, plus
  `c1b5b8560`'s in-window stage_span +8). Healed in-branch per the
  brief; `defect_am24_2` stays red on its frozen audited-truth clause.
- **n-AM27-1 (n):** the w24-guest-tick MODS/ROWS admits unioned into
  unsorted position at stale-base merge `f0dd1563e` (two-sided insert
  before the shared `virtio_rng` anchors) -- position artifact, no
  semantic effect (`successor_admits` is a membership check); healed
  in-branch.
- **n-AM27-2 (n):** reversed-orientation adoption pattern repeated --
  lane-side fusions `46237b725`/`7907df269` thread the first-parent
  spine and `99edf8e52`/`108a4b15d` enter via second-parent edges;
  unions verified on the result's own terms, zero drops.
- **n-AM27-3 (n):** marker roster +1 -- a committed rev-w24-* evidence
  file carries a `=======` banner line; committed evidence, not merge
  residue.

## Verified claims (spot-checked, not exhaustive)

- w24-http-complete's row truth: the completed :80 exchange
  (`w24 status=200 ... ok=1`, `hcn=1 hsg=3 hfa=1 hcl=1`) and its honest
  residual note (the :7 peer's F-7-class `else if` shape unexercised).
- w24-http-fetch PARTIAL marker intact in row + doc; the corr's honest
  .gitignore comment re-narration.
- w24-ap-bringup-bound row's corrected "6 tests" count matches the pin
  file live (F-W24AP-REV-3 closed for real).
- All corr lanes' declared scopes match their diffs exactly (linux_leg
  F-7 fix / tr_tbl re-arms / two `--` bytes / smp_entry decode+band --
  each the review-declared file only, zero kernel/src/shared/init/tools
  bytes).
