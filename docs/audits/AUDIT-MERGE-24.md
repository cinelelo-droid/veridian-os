# AUDIT-MERGE-24 -- merge-fidelity audit of the window `113458a0a..ffb2cf70c`

Scope: READ-ONLY verification of the merge window on `wave1/integration`
since audit-merge-23's landing merge `113458a0a` (itself the am-23 window
tip), through `ffb2cf70c` (the observed integration tip). 8 first-parent
merges + 1 fast-forward landing carrying a lane-side fuse
(corr-w22-blk-persist `147844935`+`ffb2cf70c`, fused onto `bd95f2e44`
by the lane itself) + 4 non-merge lane landings (corr-w21-arp-resolve
`34d1cb3b6`; ext-vmcs-state `db1292091`/`e6b85650e`/`9c098e0c1`;
w22-second-boot-bound `b36072ba1`) -- 31 commits, 12 merge commits
total when the lane-internal union resolver fusions are counted
(`9999577af`/`962d9515c` inside feat/w21-arp-resolve, `0c8101f4a`
inside rev/w21-arp-resolve, `e5638ebf6` inside feat/ext-smp-ipi).
Audit lane `audit/merge-24`; the only authored bytes are the audit
deliverables (report, pin module, bookkeeping admits, sidecar, lane
doc). Zero heals authored -- the window carries zero union drops,
zero file drops, zero duplicate decls, and zero committed conflict
markers at tip. One m-finding healed in-window (m-AM24-1); one m
unhealed (m-AM24-2, pinned expected-red via `defect_am24_2`).

## Method

1. `git log --merges 113458a0a..ffb2cf70c` enumerates 12 merge
   commits: the 8 first-parent landings plus the 4 lane-internal
   union resolver fusions reachable through second parents.
2. Per merge: `merge-base` each parent pair, `diff --name-only`
   base->parent for both parents; contested = files touched by >=2
   parents.
3. Union-fidelity per contested file: multiset survival of every
   parent's added lines (result count >= max-side count per distinct
   line), resolve-to-one-side census (result sha vs P1 sha / P2 sha /
   base sha), `git merge-file` mechanical re-derivation to bound the
   hand-resolution regions, and surplus classification.
4. File-drop census per merge (`--diff-filter=D` base->result and
   per landing delta).
5. Marker sweep at every merge tree and at tip: line-start
   `<<<<<<<`/`=======`/`>>>>>>>`/`|||||||` over every tree file;
   the sanctioned marker-file roster (carrier-log banner/memblock
   lines, binary blobs, ABI-FREEZE pinned `||||||| ee1cbf3a`,
   sidecar gate tails) diffed base->tip.
6. TRACK-U `| `-row walk at every first-parent tip; lib.rs END
   `pub mod` dedup (line-exact census, `iommu` x2 the legit
   cfg-exclusive pair); sorted-position checks on every window
   MODS/ROWS member; stage_span base+demand consistency at every
   merge.
7. Live recounts at tip: init/src/loader.rs `wc -l`, init/src
   census total, TRACK-U `| ` rows, central-table users census,
   disjunct `||` census (`total, 38`), terminator census
   (`assert_eq!(files, 59`).
8. Committed-pin regression: whole-suite paired FAILED-name diff
   base `113458a0a` vs tip `ffb2cf70c` (sorted lists, `comm`,
   never totals); every net-new red classified into sanctioned
   expected-red classes.
9. Premium-work checks: ext-smp-ipi's graph-state products +
   carrier verbatim; every rev pin file byte-identical lane-head
   -> tip (corr lanes must not touch review pins); REVIEW docs
   append-only.

## Merge window

| merge | parents (P1, P2) | merge-base | P1 files | P2 files | contested | drops | verdict/subject |
|---|---|---|---|---|---|---|---|
| `9999577af` | `fa43217be`, `f474f9020` | `7e345cc36` | 11 | 75 | `.gitignore`, `TRACK-U`, `lib.rs`, `linux_leg.rs` | 0 | feat/w21-arp-resolve lane-internal OURS-additive fusion -- **committed the bare `=======` orphan at TRACK-U :1082** (m-AM24-1) |
| `962d9515c` | `9999577af`, `90844a1de` | `f474f9020` | 11 | 14 | `TRACK-U`, `lib.rs`, `linux_leg.rs` | 0 | feat/w21-arp-resolve fusion over the am-23 tip; carried the orphan forward |
| `0c8101f4a` | `90844a1de`, `962d9515c` | `90844a1de` | 0 | 11 | (none -- B==P1 clean take) | 0 | rev/w21-arp-resolve hostile-verify fusion; result = P2, orphan reaches rev head `16fa15e28` |
| `e5638ebf6` | `a2d410494`, `113458a0a` | `90844a1de` | 31 | 7 | `.gitignore`, `TRACK-U`, `lib.rs` | 0 | feat/ext-smp-ipi lane fusion unioning the audit-merge-23 bookkeeping into the lane |
| `b6a293528` | `113458a0a`, `16fa15e28` | `90844a1de` | 7 | 20 | `.gitignore`, `TRACK-U`, `lib.rs` | 0 | merge `rev/w21-arp-resolve` -- the union resolution **stripped the `=======` orphan** (m-AM24-1 healed in-window) |
| `be50377a1` | `b6a293528`, `d135b2a43` | `113458a0a` | 20 | 38 | `.gitignore`, `TRACK-U`, `lib.rs`, `linux_leg.rs` | 0 | merge `feat/ext-smp-ipi` -- PREMIUM external work, carrier byte-identical |
| `5a0f1f77f` | `b36072ba1`, `af9817cfc` | `34d1cb3b6` | 57 | 15 | `.gitignore`, `TRACK-U`, `lib.rs`, `loader.rs`, `linux_leg.rs` | 0 | merge `feat/w22-virtio-console`; loader arm honestly re-aimed `=> 5_009` |
| `ac2f5f631` | `5a0f1f77f`, `7e4075704` | `90844a1de` | 121 | 15 | `.gitignore`, `TRACK-U`, `lib.rs`, `loader.rs`, `linux_leg.rs` | 0 | merge `feat/w22-blk-persist` -- deep base; **arm left `=> 5_009` while union grew loader to 5016** (m-AM24-2) |
| `244fc8789` | `ac2f5f631`, `84cafc6b4` | `5a0f1f77f` | 15 | 8 | `.gitignore`, `TRACK-U`, `lib.rs` | 0 | merge `rev/w22-second-boot-bound` |
| `9de1617fd` | `244fc8789`, `9df131d78` | `5a0f1f77f` | 20 | 9 | `.gitignore`, `TRACK-U`, `lib.rs` | 0 | merge `rev/w22-virtio-console` |
| `85793c662` | `9de1617fd`, `d090655ac` | `ac2f5f631` | 14 | 8 | `.gitignore`, `TRACK-U`, `lib.rs` | 0 | merge `rev/w22-blk-persist` |
| `bd95f2e44` | `85793c662`, `c7e521703` | `9de1617fd` | 8 | 10 | `.gitignore`, `TRACK-U`, `lib.rs` | 0 | merge `corr/w22-second-boot-bound`; review pin byte-identical |
| (FF) `147844935`+`ffb2cf70c` | bd95f2e44 tip | - | - | 12 | `TRACK-U`, `lib.rs` | 0 | corr-w22-blk-persist lane-side fuse onto `bd95f2e44` -- two END-append collisions resolved by the lane itself |

(`P* files` = files changed by that parent vs the merge-base;
`contested` = touched by both sides. At every first-parent merge the
contested set is exactly the bookkeeping trio `.gitignore` /
`TRACK-U-NATIVE-USERLAND.md` / `kernel/tests/r01a-host/src/lib.rs`,
plus `vmm_smoke/src/linux_leg.rs` at `be50377a1`/`9999577af`/
`962d9515c`/`5a0f1f77f`/`ac2f5f631` and `init/src/loader.rs` at
`5a0f1f77f`/`ac2f5f631`.)

## Contested-file union verification

- **Resolve-to-one-side census**: every contested file at every
  junction resolved to a TRUE UNION (result sha identical to
  neither parent nor base; multiset checks show both sides'
  lines surviving). Zero wholesale P1-takes, zero P2-takes, zero
  unresolved base-takes.
- **Multiset survival**: every parent's added lines survive the
  union on all contested files; the only supersessions are the
  sanctioned re-aim class (census arms and `stage_span` limits
  that legitimately must move under union) -- see findings.
- **`git merge-file` re-derivation**: the mechanical three-way
  merge emits conflict hunks on the bookkeeping trio at nearly
  every junction (both sides append at the same END anchors), so
  every union was hand-resolved; the hand-resolution verified
  faithful by multiset survival + decl-block subset checks. The
  mechanical merge equals the committed result exactly at
  `be50377a1` `linux_leg.rs`, `962d9515c` `TRACK-U`/`linux_leg.rs`,
  `9999577af` `linux_leg.rs`, `5a0f1f77f` `loader.rs`, and
  `bd95f2e44` `.gitignore` (clean takes where the anchors did not
  collide).
- **Identical-add collapse**: `DOMAIN_STACK_BUDGET`-class lines
  added identically by both sides count once in the result by
  multiset semantics -- verified present, not dropped.
- **File drops**: zero at every merge and zero in every non-merge
  landing delta.
- **Uncontested fidelity**: at all 8 first-parent merges the
  result-vs-P1 diff equals exactly P2's own base diff -- zero
  integrator edits beyond the union resolution.
- **TRACK-U**: `| `-row census walks 708 -> 721 across the window:
  `b6a293528` +2 (`| w21-arp-resolve |` + `| w21-arp-resolve-rev |`,
  the rev landing carrying the fused impl row), `be50377a1` +1,
  `34d1cb3b6` +1, `9c098e0c1` +1, `b36072ba1` +1, `5a0f1f77f` +1,
  `ac2f5f631` +1, `244fc8789` +1, `9de1617fd` +1, `85793c662` +1,
  `bd95f2e44` +1, `ffb2cf70c` +1 (`| corr-w22-blk-persist |`) --
  each lane appended exactly one row, all singleton at tip, END
  region :1098..:1111 in landing order.
- **lib.rs END decls**: decl census 939 at tip, `pub mod X;`
  line-exact dedup zero (the `iommu` cfg-exclusive pair at
  :7923..7933 is the only multiplicity and is legit). Window
  decls in merge order at END: `r_w21_arp_resolve`,
  `r_rev_w21_arp_resolve`, `r_ext_smp_ipi`, `r_corr_w21_arp_resolve`,
  `r_ext_vmcs_state`, `r_w22_second_boot_bound`,
  `r_w22_virtio_console`, `r_rev_w22_second_boot_bound`,
  `r_rev_w22_virtio_console`, `r_rev_w22_blk_persist`,
  `r_corr_w22_second_boot_bound`, `r_corr_w22_blk_persist` --
  with the n-AM24-3 lane-anchored exception `r_w22_blk_persist`
  (:19507, before `r_audit_merge23` at :19533; its lane branched
  pre-audit-23).
- **MODS/ROWS sorted-position**: all 13 window members sit between
  correct same-family neighbors (ext-* grouped, w22-* grouped,
  rev rows pair-adjacent to their impl rows, corr-* grouped).
- **stage_span base+demand**: `limit: 4002` (demand 114) at base ->
  4003 (115, +1 arp wire) at `b6a293528` -> 4007 (119, +4
  virtconsole) at `5a0f1f77f` -> 4008 (120, +1 blkpersist) at
  `ac2f5f631` -> tip. Every step's re-aim comment records the
  summed demand and stays inside the `..4096` fence.
- **`.gitignore`**: all 12 authored window negations present
  singleton at tip (w21-arp-resolve x3 incl. rev + corr,
  ext-smp-ipi, ext-vmcs-state, ext-smp-ipi-audit,
  w22-second-boot-bound, w22-virtio-console, w22-blk-persist,
  rev-w22-blk-persist, rev-w22-second-boot-bound,
  rev-w22-virtio-console, corr-w22-second-boot-bound);
  corr-w22-blk-persist authored none (no log dir -- same
  n-AM23-4 convention class).

## ext-smp-ipi premium-work verification

`be50377a1` carried the external graph-state lane
(`a2d410494`+`d135b2a43` over a lane-internal `e5638ebf6` union
with the audit-merge-23 bookkeeping):

- `kernel/logs/ext-smp-ipi/carrier.log` byte-identical at lane head
  `d135b2a43`, at the merge `be50377a1`, and at tip (sha256
  `e4470aad...` all three).
- The graph-state products committed (`kernel/logs/ext-smp-ipi/`
  evidence dir + `kernel/logs/ext-smp-ipi-audit/` graph artifacts)
  all present at tip.
- Its own defect pins (`r_ext_smp_ipi::defect_smp_*`) are red at
  tip exactly as authored -- the sanctioned defect lifecycle.
- Its head-relative END claims trip only on subsequent appends
  (`lane_admissions_are_at_end_and_evidence_is_ascii` -- expected
  red, head-relative self-purity class).

## Lane-side fuse audit (corr-w22-blk-persist FF `bd95f2e44..ffb2cf70c`)

The lane did the fuse itself per its sidecar (branched off
`85793c662` carrying the rev merge, rebased onto `bd95f2e44`,
resolving the two END-append collisions). Delta audit: 12 files,
all lane-claimed -- TRACK-U END row, `docs/tracku/` corr doc +
impl doc corrections, REVIEW addendum (append-only, 0 deletions),
corr + impl sidecars, lib.rs (sorted MODS/ROWS + END decl with
`Re-aim (corr-w22-blk-persist)` markers), `r_audit_merge21.rs` +
`r_w19_second_boot.rs` `Re-aim` markers, `r_w22_blk_persist.rs`
comment corrections, `w22-blk-init.c` header comment, new
`r_corr_w22_blk_persist.rs`. Zero non-lane content deleted; the
END-order chronology (row after `| corr-w22-second-boot-bound |`,
decl after `r_corr_w22_second_boot_bound`) preserved. Same quality
as an integrator union.

## rev-pin byte-identity + REVIEW-doc discipline

All four review pin files byte-identical lane-head -> tip
(sha256 match): `r_rev_w21_arp_resolve.rs` (`16fa15e28`),
`r_rev_w22_second_boot_bound.rs` (`84cafc6b4`),
`r_rev_w22_virtio_console.rs` (`9df131d78`), `r_rev_w22_blk_persist.rs`
(`d090655ac`). REVIEW docs carry append-only corrective addenda
(zero content deletions on each: `corr-w22-second-boot-bound` +32
lines, `corr-w22-blk-persist` CLOSED table x6). The corr lanes did
not flip defect pins by editing them -- they flip green only by
production fixes, as the review charged.

## Committed-pin regression (m-AM21-1 class check)

Whole-suite paired runs (`--lib`, sorted FAILED-name `comm`, never
totals):

- Base `113458a0a`: 8971 passed / 502 failed / 19 ignored.
- Tip `ffb2cf70c`: 9066 passed / 520 failed / 19 ignored.
- Paired diff: +19 tip-only / -1 healed. Every new red classifies
  into a sanctioned class:

  - **defect_\* pins red until corr (6)**: `defect_am12_1_..` (am12
    legacy), `r_deep_interrupt_audit::defect_da6_..`,
    `r_ext_smp_ipi::defect_smp_warm_init_..`,
    `r_rev_w22_virtio_console::defect_m_w22vc_rev1..`,
    `defect_n_w22vc_rev2..`, `defect_n_w22vc_rev3..`.
  - **superseded-literal re-aims (9)**: `r_audit_merge22::
    reaims_and_arithmetic_honest` (stage_span `limit: 4002`
    needle moved 4002->4008), `r_audit_merge23::
    sanctioned_supersessions_honest` (arm `=> 4_993` needle
    superseded twice: ->4_998->5_009), `r_corr_w14_userfault_
    thread7::corr_rev1_depth_bound_mechanical`
    (`DOMAIN_STACK_BUDGET 8*4096` -> `16*4096` by w22-blk-persist,
    documented in corr-w22-blk-persist's F-3 addendum),
    `r_corr_w14_virtio_msix::corr_rev3_vec_last_seeds_none`
    (+1 vec_last construction site -- the virtio-console device),
    `r_corr_w20_net_traffic::corr_rev2_arp_cause_is_ordering`
    (arp drain bound moved by w21-arp-resolve),
    `r_rev_w14_virtio_msix::deliver_funnel_sole_door` (+2
    deliver-funnel call sites -- the new virtio devices),
    `r_rev_w15_halt_wake::park_service_debits_identical_quantum`
    (+1 w14 census poll per added virtio function),
    `r_rev_w4_vcpu_sregs_live_write::resume_apply_..` (post-exit
    ordering reworked by ext-vmcs-state), `r_w19_vm_reset_op::
    leg_commit_is_op_gated` (leg-commit gate reworked by the same
    VMCS lane).
  - **head-relative self-purity (3)**: `r_ext_smp_ipi::
    lane_admissions_are_at_end_..` (its `| ext-smp-ipi |` row is
    no longer the ledger's last -- 12 rows appended after),
    `r_ext_vmcs_state::bookkeeping_and_evidence_are_ascii` (its
    decl is no longer the lib.rs tail -- 8 decls appended after),
    `r_rev_w21_console_open::zero_unowned_production_bytes`
    (its `rev-list --merges -n1 HEAD` basis moved to `bd95f2e44`,
    so the diff now names corr-w22-blk-persist's own
    `tools/linux-guest/src/w22-blk-init.c` touch).
  - **integrator-owned census drift (1)**: `r_audit_merge23::
    merge_unions_verified` -- arm `5_009` vs live 5016; this is
    the live detector of finding m-AM24-2.

- The -1 re-green: `r_rev_w20_pdptr_shadow::
  zero_unowned_production_bytes` -- artifactual, not a lane heal:
  the pin diffs `origin/wave1/integration..HEAD`, which is empty
  by construction at the tip worktree and non-empty at the
  detached-base worktree (the shared remote ref points past the
  base). Head-relative semantics noted, no action.
- **No committed-green pin is broken by any merge in the window**
  for reasons outside the sanctioned classes.

## Marker sweep

Bare-marker scan at all 12 merge trees + tip, roster diff
base->tip:

- **m-AM24-1**: the feat-w21-arp-resolve lane-internal fusion
  `9999577af` committed a bare `=======` orphan line at
  TRACK-U-NATIVE-USERLAND.md :1082 (between
  `| w20-shell-interact-rev |` and `| w20-pdptr-shadow-rev |`;
  neither parent carries it -- it is a fusion artifact). The
  orphan propagated through `962d9515c` and `0c8101f4a` to the
  rev head `16fa15e28`, and the integrator merge `b6a293528`
  stripped it in the union resolution -- **healed in-window**;
  zero bare markers at `b6a293528`'s tree and at tip.
- Sanctioned marker-file roster +5 -> 262: the five new files are
  window lanes' committed carrier/driver logs (ext-smp-ipi
  carrier-driver.log, ext-vmcs-state final-carrier-driver.log,
  w21-arp-resolve carrier-release, w22-second-boot-bound
  attempt1/attempt2 logs) -- gate-tail/memblock/`|||`/`===`
  banner-line classes, all verified log content.
- Zero `<<<<<<<`/`=======`/`>>>>>>>`/`|||||||` line-start markers
  at tip in TRACK-U, lib.rs, .gitignore, linux_leg.rs,
  loader.rs, vmxrun.rs -- the committed-marker class is clean
  at tip.

## Live recounts at tip

- `init/src/loader.rs` `wc -l` = **5016**; census arm reads
  `=> 5_009` -- drifted +7 at `ac2f5f631` (m-AM24-2).
- init/src census total = **7127** (audit-23's frozen 7104
  drifted +23 by sanctioned union growth).
- TRACK-U `| ` rows = **721** (708 + 13 lane rows; audit-23's
  frozen 708 drifts by design each window).
- Central-table users census = **125** (unchanged -- none of the
  13 window pins read the census machinery; audit-merge-24's pin
  joins the table -> 126 on this lane).
- Disjunct census `total, 38` and terminator census
  `assert_eq!(files, 59` needles intact.
- Merge-table decl census = **939**, line-exact `pub mod` dedup
  zero (the `iommu` cfg-exclusive pair legit).

## Findings

**Verdict: SOUND -- 0c/0M/2m/6n.**

- **m-AM24-1 (m, healed in-window)** -- bare `=======` orphan
  committed at TRACK-U :1082 by feat-w21-arp-resolve's
  OURS-additive fusion `9999577af`; propagated through
  `962d9515c`/`0c8101f4a` to rev head `16fa15e28`; the integrator
  union at `b6a293528` dropped it. Charged as a committed
  conflict-marker slip by the lane fusion (the fix landed
  in-window at the merge; tip is marker-free).
- **m-AM24-2 (m, unhealed)** -- `ac2f5f631`'s contested lib.rs
  resolution adopted P1's loader census arm `=> 5_009` while the
  union itself grew `init/src/loader.rs` to 5016 live
  (P2's lane-side +5 stage_span re-aim comment over base 4993
  plus the union-junction comment lines). Union-truth arm =
  `=> 5_016`; the frozen literal has run 7 stale through the tip.
  Detected live by `r_audit_merge23::merge_unions_verified`
  (integrator-owned census drift class). Heal owed by a corr
  lane: re-aim the arm to the live recount. Pinned expected-red
  by `defect_am24_2_loader_arm_unreaimed` asserting the FIXED
  state.
- **n-AM24-1 (n)** -- sanctioned union re-aim supersessions:
  loader arm `=> 4_993`->`=> 4_998` at `b6a293528`, `=> 5_009` at
  `5a0f1f77f`; `stage_span` limits 4002->4003->4007->4008 with
  demand recorded at each step; `linux_leg.rs` comment-block
  fusions at `be50377a1`/`9999577af`/`962d9515c`/`5a0f1f77f`/
  `ac2f5f631` combining both sides' notes.
- **n-AM24-2 (n)** -- cosmetic union take: one double-blank
  normalized to single at `b6a293528`'s decl junction; same class
  as n-AM23-1.
- **n-AM24-3 (n)** -- lane-anchored chronology: `r_w22_blk_persist`'s
  END decl sits before `r_audit_merge23` (:19507 vs :19533) and
  its MODS/ROWS members sit in family-sorted position -- the
  lane branched pre-audit-23 so its P2 carried no audit-23
  content; union placed its anchored inserts in lane-anchored
  position (the n-AM22-3 convention).
- **n-AM24-4 (n)** -- marker-file roster +5 (all committed
  carrier/driver logs) -> 262; zero real markers at tip.
- **n-AM24-5 (n)** -- head-relative self-purity class confirmed
  active on three pins (ext-smp-ipi last-row, ext-vmcs-state
  last-decl, rev-w21-console-open merge-basis drift) plus the
  artifactual re-green of `r_rev_w20_pdptr_shadow::
  zero_unowned_production_bytes` (ref-relative semantics, not a
  lane heal).
- **n-AM24-6 (n)** -- census drift on prior audits' frozen
  literals proceeds by design (TRACK-U 708, init/src 7_104, arm
  needle `=> 4_993`, stage_span `limit: 4002`); `DOMAIN_STACK_
  BUDGET 8*4096 -> 16*4096` is w22-blk-persist's authored change
  (documented in corr-w22-blk-persist's addendum) superseding the
  corr-w14 depth pin.

## Verified claims

- 12/12 merges union-faithful on the contested set: multiset
  survival, base floors, decl-block subset, resolve-to-one-side
  census, and file-drop census all clean; zero integrator edits
  beyond P2 deltas at all 8 first-parent merges.
- TRACK-U rows +13 singleton in landing order; lib.rs decls all
  singleton, merge-ordered modulo the one lane-anchored position
  (n-AM24-3); MODS/ROWS all sorted-position correct.
- ext-smp-ipi carrier byte-identical through two junctions; all
  four rev pin files byte-identical lane-head -> tip; REVIEW docs
  append-only.
- Marker class clean at tip; the one committed marker of the
  window (m-AM24-1) healed at `b6a293528`.
- Paired FAILED diff +19/-1 fully classified into sanctioned
  expected-red classes; the one unhealed finding (m-AM24-2) is
  pinned expected-red by `defect_am24_2_loader_arm_unreaimed`.
- Compile state: pin crate `--lib` runs at tip; `bash
  tools/check-abi-freeze.sh` PASS; `cargo check -p vmm_smoke
  --target x86_64-unknown-none` clean.

Sidecar: `kernel/logs/solo-integration/audit-merge-24.cmd.txt`
(verbatim gate tails + paired-diff classification + live
recounts + EXPECTED-RED). Lane doc: `docs/tracku/AUDIT_MERGE_24.md`.
