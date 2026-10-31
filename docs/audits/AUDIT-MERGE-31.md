# AUDIT-MERGE-31 -- lane-fidelity audit of `deaf14cb5..457603047`

**Lane:** `rev/audit-merge-31` | **Window:** `deaf14cb5..457603047` on
`wave1/integration` (the integrator window since audit-merge-30's
landing at `deaf14cb5`; that base commit itself is audited in the
prior window and is not in scope) | **Verdict: 0c/0M/1m/1n**

## Method

Every merge commit in the window was independently verified as a union
resolution: for each merge `M` with parents `(P1, P2)`, the contested
files (TRACK-U ledger, lib.rs MODS/ROWS/END-decl surfaces, .gitignore
negations, junction production files) were re-derived as multiset
unions of the two sides' line deltas over the merge base and compared
against the committed result at `M` (`Counter(base) - dels(P1) -
dels(P2) + adds(P1) + adds(P2)` vs `Counter(result)`). Both-sides'
admits must each appear exactly once post-merge; END appends must be
chronological by landing order; MODS/ROWS admits sorted; decls
deduplicated (the cfg-exclusive `iommu` pair is the only legit
duplicate); and every junction file marker-free. For the known
END-decl truncation class the multiset check is corroborated by a
per-decl-block tail diff against the lane-source branch (repeated
comment lines make raw line-counting over/under-report; the tail
window is ground truth). TRACK-U `| ` row variants were compared
byte-exact on every both-edited row (the surviving variant must be
the corr-edited side where a corr lane lands). Census and recount
literals were re-counted live at the window tip. Review surfaces were
checked byte-identical across their corr merges except append-only
addenda. Expected-red enumeration uses the sorted FAILED-name diff
between paired base (`457603047`) and tip (`457603047` + this lane's
edits) host-suite runs -- never totals.

## Merge census

Twelve merge commits in the window: eight first-parent spine landings
plus four lane-side fusions reachable inside the landed lanes'
ancestry. (The dispatch brief named three merges; the window contains
all landings since `deaf14cb5`, twelve in total -- all audited.)

| sha | subject | orientation | union verdict |
|-----|---------|-------------|---------------|
| `fe7cd1483` | Merge remote-tracking branch 'origin/feat/w25-acpi-poweroff' into wave1/integration | integration (P1 `deaf14cb5`, P2 `41858f4c9`; base `deaf14cb5` == P1) | union-complete (P2-contains-P1 landing; result tree byte-identical to `41858f4c9`) |
| `939ab65c2` | Merge remote-tracking branch 'origin/wave1/integration' into corr/w24-boot-gen3 | lane-side fusion (P1 `603a021ed` lane tip, P2 `deaf14cb5` spine; base `807f23e23`) | union-complete; `| w24-boot-gen3 |` row kept ours' corr-corrected variant |
| `16dd14b4f` | Merge remote-tracking branch 'origin/corr/w24-boot-gen3' into wave1/integration | integration (P1 `fe7cd1483`, P2 `939ab65c2`; base `deaf14cb5`) | union-complete; `| w24-boot-gen3 |` row kept theirs' corrected variant |
| `d3b43f0d6` | Merge remote-tracking branch 'origin/rev/w25-acpi-poweroff' into wave1/integration | integration (P1 `16dd14b4f`, P2 `4c63d914d`; base `16dd14b4f` == P1) | union-complete (P2-contains-P1 landing; result tree byte-identical to `4c63d914d`) |
| `3d5998b76` | feat/w25-acpi-poweroff: merge origin/wave1/integration (audit-merge-30) -- union END appends | lane-side fusion (P1 `41ca8c94c` lane tip, P2 `deaf14cb5` spine; base `807f23e23`) | union-complete |
| `2edbcbd04` | Merge wave1/integration into feat/w25-acpi-poweroff: union TRACK-U/.gitignore/lib.rs admits; stage_span union re-measure 113 PT_LOAD -> demand 130 (band 3888..4018) | lane-side fusion (P1 `0c7b813f2` lane tip, P2 `807f23e23` spine; stale base `18c2f7f27`) | union-complete modulo sanctioned re-aim supersessions (loader `limit: 4018` consolidation; lib.rs census arm `5_061` -> `5_077`); inherits pre-heal ABI-FREEZE `||||||| ee1cbf3a` row from its stale base -- upstream-healed, absent at tip |
| `a91e1b83e` | Merge remote-tracking branch 'origin/feat/w25-rtc-wallclock' into wave1/integration | integration (P1 `d3b43f0d6`, P2 `91a24b0e6`; base `d3b43f0d6` == P1) | union-complete (P2-contains-P1 landing; result tree byte-identical to `91a24b0e6`) |
| `d6ff2b376` | Merge origin/wave1-integration into feat/w25-process-lifecycle | lane-side fusion (P1 `3632add9d` lane tip, P2 `a91e1b83e` spine; base `16dd14b4f`) | union-complete modulo sanctioned loader re-aim (`limit: 4021`, +7-line provenance block); **authored m-AM31-1** -- the +7 was never flowed back into the `init/src/loader.rs` census arm; one stray .gitignore blank line |
| `29b796009` | Merge remote-tracking branch 'origin/feat/w25-process-lifecycle' into wave1/integration | integration (P1 `a91e1b83e`, P2 `d6ff2b376`; base `a91e1b83e` == P1) | union-complete (P2-contains-P1 landing; result tree byte-identical to `d6ff2b376`); propagates m-AM31-1 to the spine |
| `c202a613e` | Merge remote-tracking branch 'origin/rev/w25-rtc-wallclock' into wave1/integration | integration (P1 `29b796009`, P2 `131f7d097`; base `a91e1b83e`) | union-complete |
| `8c6b04b55` | Merge remote-tracking branch 'origin/rev/w25-process-lifecycle' into wave1/integration | integration (P1 `c202a613e`, P2 `ffe7a87b0`; base `29b796009`) | union-complete modulo **n-AM31-2** -- MODS rev-cluster sort inversion (`r_rev_w25_process_lifecycle` appended after `r_rev_w25_rtc_wallclock`; both entries present exactly once) |
| `457603047` | Merge remote-tracking branch 'origin/corr/w25-rtc-wallclock' into wave1/integration | integration (P1 `8c6b04b55`, P2 `2ce68da0b`; base `c202a613e`) | union-complete; `| w25-rtc-wallclock |` row kept theirs' corr-corrected variant; REVIEW-W25-RTC-WALLCLOCK.md append-only |

Landing mechanics: eight lanes carry dedicated integration merges on
the spine (`fe7cd1483` feat-w25-acpi-poweroff, `16dd14b4f`
corr-w24-boot-gen3, `d3b43f0d6` rev-w25-acpi-poweroff, `a91e1b83e`
feat-w25-rtc-wallclock, `29b796009` feat-w25-process-lifecycle,
`c202a613e` rev-w25-rtc-wallclock, `8c6b04b55`
rev-w25-process-lifecycle, `457603047` corr-w25-rtc-wallclock). Three
of them land by containment (base == P1: `fe7cd1483`, `d3b43f0d6`,
`a91e1b83e`, `29b796009`) -- result trees byte-identical to P2, the
union check trivially exact. `939ab65c2`, `3d5998b76`, `2edbcbd04`
and `d6ff2b376` are lane-side fusions inside the landed branches'
ancestry: each fusion merged the evolving spine into the lane tip
before the lane's own landing, so the landing merge sees the fusion's
work already done. No heal commits sit on the spine in this window.

## Per-merge union verification

### `fe7cd1483` -- feat/w25-acpi-poweroff landing

Parents `deaf14cb5` / `41858f4c9`, base `deaf14cb5` == P1.
P2-contains-P1 containment landing: `git diff fe7cd1483 41858f4c9`
empty on all contested files. The lane brings the w25-acpi-poweroff
feat admits: TRACK-U `| w25-acpi-poweroff |` row, lib.rs decl
`pub mod r_w25_acpi_poweroff;` + MODS/ROWS sorted admits, .gitignore
`!kernel/logs/w25-acpi-poweroff/**/*.log` negation, junction
`acpi.rs`/`linux_leg.rs` poweroff strands, `w25-poweroff-init.c`
guest init, and the lane's own fused history (`3d5998b76`,
`2edbcbd04`).

### `939ab65c2` -- corr/w24-boot-gen3 lane fusion

Parents `603a021ed` / `deaf14cb5`, base `807f23e23`. The corr lane
fused the audit-merge-30 spine tip into itself before landing.
Multiset union exact on TRACK-U, lib.rs, .gitignore (missing=0,
extra=0 on every contested file). TRACK-U `| w24-boot-gen3 |` was
edited on both sides (spine row vs the corr lane's record-correction
row); the merge kept ours -- the corr-corrected variant (md5
`b631d7d0...`), which survives verbatim to the window tip.

### `16dd14b4f` -- corr/w24-boot-gen3 landing

Parents `fe7cd1483` / `939ab65c2`, base `deaf14cb5`. Multiset union
exact on all contested files. TRACK-U `| w24-boot-gen3 |` resolved to
theirs -- the same corr-edited variant the lane fused at `939ab65c2`
(byte-identical to tip). lib.rs gains `r_corr_w24_boot_gen3` decl +
MODS/ROWS admits; .gitignore gains the lane's log negations; the
lane's paired-run evidence (`kernel/logs/corr-w24-boot-gen3/*`) and
sidecar arrive verbatim.

### `d3b43f0d6` -- rev/w25-acpi-poweroff landing

Parents `16dd14b4f` / `4c63d914d`, base `16dd14b4f` == P1.
P2-contains-P1 containment landing; result tree byte-identical to
`4c63d914d` on every contested file. Brings `r_rev_w25_acpi_poweroff`
pin module (4 expected-red defect pins n_w25po_rev1..4), review doc
`REVIEW-W25-ACPI-POWEROFF.md`, lane bookkeeping (TRACK-U row, MODS/
ROWS admits, decl), rev evidence logs, sidecar, .gitignore negation.

### `3d5998b76` -- feat/w25-acpi-poweroff lane fusion (audit-merge-30)

Parents `41ca8c94c` / `deaf14cb5`, base `807f23e23`. Multiset union
exact on TRACK-U, lib.rs, .gitignore. The lane subject states its
intent ("union END appends") and the result matches: both sides'
END-decl tails present verbatim, MODS/ROWS admits sorted-merged.

### `2edbcbd04` -- feat/w25-acpi-poweroff lane fusion (stale base)

Parents `0c7b813f2` / `807f23e23`, base `18c2f7f27` (stale: an older
spine merge, not the tip). Multiset drift vs the strict-union
predicted result is fully sanctioned supersession, documented in the
merge subject itself:

* `init/src/loader.rs`: both sides carried `limit: 4020` stage_span
  copies (own + upstream w25-blk-write-path re-aim); the union
  consolidated to one `limit: 4018` copy with the joint provenance
  comment ("the fused ELF re-measures 113 PT_LOAD pages -- union
  demand 130, band back to 3888..4018"). Multiset view: missing=2
  extra=8 = the superseded dup rows vs the new joint block. Both
  provenance blocks survive verbatim at tip.
* `kernel/tests/r01a-host/src/lib.rs`: the
  `"init/src/loader.rs" => 5_061` census arm re-aimed to `5_077`
  (missing=4 extra=5 = old arm + comment rows vs the re-aimed joint
  arm). Sanctioned -- the union re-measure is the documented intent.
* TRACK-U `| w24-guest-tick-rev |`: both-edited row resolved to
  theirs (the upstream x12-newest variant); survives to tip.
* ABI-FREEZE `||||||| ee1cbf3a` row: carried in from the stale
  pre-heal base `18c2f7f27` (the spine healed it at `deaf14cb5`
  upstream of this fusion). Inherited, not authored here; absent at
  the window tip.

### `a91e1b83e` -- feat/w25-rtc-wallclock landing

Parents `d3b43f0d6` / `91a24b0e6`, base `d3b43f0d6` == P1.
P2-contains-P1 containment landing; result byte-identical to
`91a24b0e6`. Brings the w25-rtc-wallclock feat admits: TRACK-U row,
`r_w25_rtc_wallclock` decl + MODS/ROWS, .gitignore negation,
`linux_leg.rs` rtc_cmos/mc146818 strands (`w25rtc_reg_name`, RTC
advance hooks), `w25-rtc-init.c`, evidence logs, sidecar.

### `d6ff2b376` -- feat/w25-process-lifecycle lane fusion

Parents `3632add9d` / `a91e1b83e`, base `16dd14b4f`. The lane fused
the spine tip (post feat-w25-rtc-wallclock) into itself. Multiset
drift on two files, both understood:

* `init/src/loader.rs` (missing=8, extra=6): sanctioned supersession
  -- the lane authored the +7-line stage_span re-aim provenance block
  consolidating `limit: 4018` to `limit: 4021` ("w25-rtc-wallclock
  union ELF re-measure 116 PT_LOAD + 16 stack + DDENV = demand 133").
  **m-AM31-1**: the +7 lines were authored here but the
  `init/src/loader.rs` census arm was NOT re-aimed in this merge --
  the arm still reads `=> 5_088` while the file is 5095 lines at tip.
  Same m-AM24-2 class (re-aim comment without cell re-aim),
  integrator-owned.
* `.gitignore` (extra=1): one stray blank line adjoining the union
  negation block. Cosmetic; not a finding.

### `29b796009` -- feat/w25-process-lifecycle landing

Parents `a91e1b83e` / `d6ff2b376`, base `a91e1b83e` == P1.
P2-contains-P1 containment landing; result byte-identical to
`d6ff2b376`. Propagates m-AM31-1's stale arm to the spine (the
landing is a faithful containment -- the drift was authored inside
the lane fusion, not at this merge). Brings the w25-process-lifecycle
feat admits: TRACK-U row, `r_w25_process_lifecycle` decl + MODS/ROWS,
.gitignore negation, `linux_leg.rs` `w25pl` strands, the
`w25-proc-{init,exit,hold,uart}` guest chain, evidence, sidecar.

### `c202a613e` -- rev/w25-rtc-wallclock landing

Parents `29b796009` / `131f7d097`, base `a91e1b83e`. Multiset union
exact on all contested files (missing=0, extra=0). Brings
`r_rev_w25_rtc_wallclock` pin module (4 defect pins), review doc
`REVIEW-W25-RTC-WALLCLOCK.md`, lane bookkeeping, rev evidence,
sidecar. TRACK-U `| w25-rtc-wallclock |` and decl set complete.

### `8c6b04b55` -- rev/w25-process-lifecycle landing

Parents `c202a613e` / `ffe7a87b0`, base `29b796009`. Multiset union
exact on all contested files. **n-AM31-2**: MODS rev-cluster sort
inversion -- `r_rev_w25_rtc_wallclock` (index 765) and
`r_rev_w25_process_lifecycle` (index 766) are adjacent but inverted;
both entries are present exactly once, so this is sortedness drift
(landing-order append over same-anchor inserts), not union loss.
Integrator-owned cosmetic ordering; zero semantic effect on the
`const MODS` consumers (which check membership, not order).

### `457603047` -- corr/w25-rtc-wallclock landing (window tip)

Parents `8c6b04b55` / `2ce68da0b`, base `c202a613e`. Multiset union
exact on all contested files. TRACK-U `| w25-rtc-wallclock |` was
edited on both sides (feat row vs the corr lane's F-W25RTC-REV-1 UIP
warn-window correction); the merge kept theirs -- the corr-edited
variant, byte-identical to tip. REVIEW-W25-RTC-WALLCLOCK.md is
append-only across the merge (the review's own findings + corr
addendum both intact). Brings `r_corr_w25_rtc_wallclock` decl +
MODS/ROWS admits, corr doc, paired-run evidence, sidecar.

## Cross-window checks

* **Dropped HEAD-side decls / comment tails (class a):** none. All
  ~1000 decl blocks in lib.rs verified verbatim against their lane
  sources via per-block tail diff; the only flagged block was
  `r_w25_acpi_poweroff`'s own sanctioned re-aim provenance appended
  inside its lane fusion (`2edbcbd04`).
* **Stale surviving impl-rows vs corr-edited theirs (class b):**
  none. The three both-edited TRACK-U rows all kept the correct
  side: `| w24-boot-gen3 |` -> corr variant (at `16dd14b4f`),
  `| w25-rtc-wallclock |` -> corr variant (at `457603047`),
  `| w24-guest-tick-rev |` -> upstream x12 variant (at `2edbcbd04`).
* **Residual conflict markers (class c):** none authored in this
  window. The only marker-ish bytes are `||||||| ee1cbf3a` inside
  `2edbcbd04`'s ABI-FREEZE file, inherited verbatim from its stale
  pre-heal base and healed upstream; absent at tip. (`=======`/`===`
  banner runs in committed `.txt`/`.log` evidence are prose, not
  markers.)
* **Dup `pub mod` decls (class d):** none beyond the known-legit
  `iommu` pair (cfg-exclusive `#[path]` mount at ~7925 + `#[cfg(not(test))]`
  inline shim at ~7928). Decl census 1014 at tip; 8 window lanes each
  admitted exactly once.
* **Census/recount literal drift (class e):** **m-AM31-1** -- the
  `"init/src/loader.rs" => 5_088` census arm lags the file by +7
  (live recount 5095). Stale since `29b796009` landed `d6ff2b376`'s
  +7-line stage_span provenance block without re-aiming the cell.
  Same class as m-AM24-2 (audits 27/28/29 healed similar arms).
  Integrator-owned.
* **END-decl chronology:** exact landing order at tip
  (`r_w25_acpi_poweroff`, `r_corr_w24_boot_gen3`,
  `r_rev_w25_acpi_poweroff`, `r_w25_rtc_wallclock`,
  `r_w25_process_lifecycle`, `r_rev_w25_rtc_wallclock`,
  `r_rev_w25_process_lifecycle`, `r_corr_w25_rtc_wallclock`).
* **MODS/ROWS sortedness:** sorted except the n-AM31-2 inversion.
* **Live recounts at tip:** TRACK-U `| ` rows 796 (788 at base, +8
  lane rows); decl census 1014; init/src 7206 LoC; `users` census
  live 132 (unchanged from base; the asserted 116 is pre-existing
  drift outside this window); loader.rs 5095 lines.

## Findings

* **m-AM31-1** (integrator-owned, expected-red): `init/src/loader.rs`
  census arm stale +7 -- `expected_count` arm reads `=> 5_088` vs
  live 5095 lines. Authored inside lane fusion `d6ff2b376` (the
  +7-line `limit: 4021` re-aim provenance block was added without
  re-aiming the census cell); propagated to the spine by containment
  landing `29b796009`. Every pin consuming
  `expected_count("init/src/loader.rs")` reads the stale arm.
  m-AM24-2 class. Fix: re-aim the arm to `=> 5_095` (or re-count at
  heal time). Pinned by `defect_m_am31_1_loader_census_arm_stale`
  asserting `expected_count(path) == live recount` -- red until the
  integrator re-aims.
* **n-AM31-2** (integrator-owned, expected-red): MODS rev-cluster
  sort inversion authored at `8c6b04b55` --
  `"r_rev_w25_process_lifecycle"` sits after
  `"r_rev_w25_rtc_wallclock"` (indices 766/765). Both members present
  once; sortedness drift only. Fix: swap the two MODS entries.
  Pinned by `defect_n_am31_2_mods_rev_cluster_sort` asserting sorted
  adjacency -- red until swapped.

## Expected-red enumeration

Paired host-suite runs (detached base at `457603047` vs this lane's
tip) -- sorted FAILED-name diff in
`kernel/logs/audit-merge-31/{base,head}-failed.log` and
`failed-diff.log`. Window-independent reds (chronic abi-freeze
`lost marker: ee1cbf3a`, the `users`-census and TRACK-U row-count
asserts already stale at base, the `=> 5_052`/`5_061` heal-chain arm
asserts superseded upstream) carry over at both ends and are not
charged to this window. This lane's own pins add the two expected
reds `defect_m_am31_1_loader_census_arm_stale` and
`defect_n_am31_2_mods_rev_cluster_sort`, plus `lane_bookkeeping`'s
TRACK-U/sidecar assertions going green.
