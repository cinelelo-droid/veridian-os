# AUDIT_MERGE_24 -- first-parent merge-fidelity audit over `113458a0a..ffb2cf70c`

Lane `audit/merge-24` (PR base `wave1/integration`) -- the
merge-fidelity audit of the integrator window since audit-merge-23's
landing merge `113458a0a`: 8 first-parent merges covering the
rev/w21-arp-resolve landing `b6a293528`, feat/ext-smp-ipi
`be50377a1` (PREMIUM external graph-state work), feat/w22-virtio-console
`5a0f1f77f`, feat/w22-blk-persist `ac2f5f631`, the three w22 rev
landings `244fc8789`/`9de1617fd`/`85793c662`, and
corr/w22-second-boot-bound `bd95f2e44` -- plus the
corr/w22-blk-persist fast-forward `147844935`+`ffb2cf70c` where the
lane itself fused onto `bd95f2e44` (resolving the two END-append
collisions on TRACK-U + lib.rs), the four non-merge lane landings
(`34d1cb3b6` corr-w21-arp-resolve, `db1292091`/`e6b85650e`/
`9c098e0c1` ext-vmcs-state, `b36072ba1` w22-second-boot-bound), and
the four lane-internal union resolver fusions (`9999577af`/
`962d9515c` inside feat/w21-arp-resolve, `0c8101f4a` inside
rev/w21-arp-resolve, `e5638ebf6` inside feat/ext-smp-ipi).

Verdict: **0c/0M/2m/6n** -- every contested resolution a true
union, zero file drops, zero integrator edits beyond P2 deltas,
zero committed conflict markers at tip. The committed per-merge
report is `docs/audits/AUDIT-MERGE-24.md` (census table,
contested-file verification, findings); this doc is the lane
summary.

## Result

Zero file drops at all 12 junctions and all 4 non-merge landings;
zero dropped TRACK-U rows / `pub mod` decls / MODS/ROWS admits /
`.gitignore` negations; the contested set is the bookkeeping trio
`.gitignore` / `TRACK-U-NATIVE-USERLAND.md` / `lib.rs` at every
merge plus `vmm_smoke/src/linux_leg.rs` (x5 junctions) and
`init/src/loader.rs` (x2); resolve-to-one-side census all UNION --
no wholesale parent takes; multiset survival clean modulo the
sanctioned re-aim supersessions; `git merge-file` re-derivation
bounds every hand-resolution (mechanical merge == result where
anchors did not collide); TRACK-U `| `-rows walk 708 -> 721 (+13
lane rows), 722 with this lane's row; END decls in merge order
with the single lane-anchored exception (n-AM24-3); decl census
939, singleton dedup; stage_span 4002 -> 4008, demand recorded at
each step inside fence.

## Premium-work + corr-discipline checks

- ext-smp-ipi's `carrier.log` byte-identical lane-head -> merge ->
  tip (sha256 `e4470aad...`); graph-state products committed
  (`kernel/logs/ext-smp-ipi/` + `kernel/logs/ext-smp-ipi-audit/`).
- All four rev pin files byte-identical lane-head -> tip
  (`r_rev_w21_arp_resolve`, `r_rev_w22_second_boot_bound`,
  `r_rev_w22_virtio_console`, `r_rev_w22_blk_persist`); REVIEW docs
  append-only (addenda with CLOSED tables, zero deletions) --
  corr flips defect pins green by production fixes only, as
  charged.
- The corr-w22-blk-persist lane-side fuse audited on the same axes:
  12 files all lane-claimed, END-order chronology preserved, zero
  non-lane content deleted -- union quality equal to an
  integrator's.

## Findings

- **m-AM24-1 (m, healed in-window)** -- bare `=======` orphan
  committed at TRACK-U :1082 by feat-w21-arp-resolve's
  OURS-additive fusion `9999577af` (neither parent carries it);
  propagated through `962d9515c`/`0c8101f4a` to rev head
  `16fa15e28`; the integrator union at `b6a293528` stripped it.
  Tip is marker-free.
- **m-AM24-2 (m, unhealed)** -- `ac2f5f631`'s contested lib.rs
  resolution adopted P1's loader census arm `=> 5_009` while the
  union itself grew `init/src/loader.rs` to 5016 live
  (union-truth arm `=> 5_016`); the literal has run 7 stale
  through tip. Detected live by `r_audit_merge23::
  merge_unions_verified` (integrator-owned census drift). Heal
  owed by a corr lane; pinned expected-red by
  `defect_am24_2_loader_arm_unreaimed` asserting the FIXED state.
- **n-AM24-1 (n)** -- sanctioned union re-aim supersessions:
  loader arm `4_993 -> 4_998 -> 5_009`; stage_span limits
  4002->4003->4007->4008 with recorded demand; linux_leg
  comment-block fusions.
- **n-AM24-2 (n)** -- one double-blank normalization at
  `b6a293528`'s decl junction (the n-AM23-1 class).
- **n-AM24-3 (n)** -- `r_w22_blk_persist`'s END decl lane-anchored
  before `r_audit_merge23` (:19507 vs :19533) -- its lane branched
  pre-audit-23 (the n-AM22-3 convention).
- **n-AM24-4 (n)** -- sanctioned marker-file roster +5 -> 262
  (window lanes' committed carrier/driver logs); zero real
  markers at tip.
- **n-AM24-5 (n)** -- head-relative self-purity reds x3
  (ext-smp-ipi last-row, ext-vmcs-state last-decl,
  rev-w21-console-open merge-basis) + the artifactual re-green
  of `r_rev_w20_pdptr_shadow::zero_unowned_production_bytes`
  (ref-relative semantics, not a lane heal).
- **n-AM24-6 (n)** -- census drift on prior audits' frozen
  literals proceeds by design (TRACK-U 708, init/src 7_104,
  `=> 4_993` needle, `DOMAIN_STACK_BUDGET 8*4096` superseded by
  w22-blk-persist's authored 16-page provision).

## Paired FAILED diff (base `113458a0a` -> tip `ffb2cf70c`)

+19 tip-only / -1 re-green, all classified into sanctioned
expected-red classes: defect_* pending-corr x6, superseded-literal
re-aims x9, head-relative self-purity x3, integrator-owned census
drift x1 (the m-AM24-2 detector). The -1 is artifactual
ref-relative semantics. No committed-green pin broken outside the
sanctioned classes -- zero heals authored (the arm drift is a
corr-lane heal, not an audit-side one).

## Scope

Authored: report, pin `r_audit_merge24.rs`, lib.rs x3 admits
(sorted MODS after `r_audit_merge23`, sorted ROWS after
`| audit-merge-23 |`, END decl block), TRACK-U +1 END row,
sidecar, this doc. Zero `kernel/src`/`shared/`/`vmm_smoke`/`init`/
`tools` bytes; no `.gitignore` negation (no lane log dir -- the
n-AM23-4 class).
