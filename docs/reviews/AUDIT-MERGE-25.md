# AUDIT-MERGE-25 -- merge-fidelity audit of the window `6ab2df637..02f4c176c`

Lane `audit/merge-25`. First-parent merge-fidelity audit of the
wave1/integration window since audit-merge-24's landing merge
`6ab2df637`. The window carries the integrator's own heal commit
`305b65309` (lib.rs reconstruction after the `6ab2df637`
empty-lib union drop), five integration-side merges
(feat/w23-second-pass `c4f32a103`, feat/w23-irq-storm
`e867a289e`, rev/w23-second-pass `3e5e01b2b`,
feat/w23-tcp-handshake `34071fa66`, corr/w23-second-pass
`fb74ae0a5`), and two lane-side fusion commits that
wave1/integration fast-forwarded to (rev/w23-irq-storm fusion
`6c39bde8a`, corr/w23-irq-storm fusion `90d39f367`) plus the
corr-w23-irq-storm post-fuse evidence commit `02f4c176c`.

**Verdict: 0c/0M/2m/2n.** Every contested-file union in the
window re-derived line-set complete except one TRACK-U cell
regression healed inside the window itself and one carry-forward
admit drop in the opening heal commit, healed here.

- **m-AM25-1** -- heal commit `305b65309` restored lib.rs
  (19,813 lines, P1-verbatim + corr-w22-virtio-console admits +
  the audit-merge-24 END decl) but dropped the
  `"r_audit_merge24"` MODS member and the `"| audit-merge-24 |"`
  ROWS member. The w23-tcp-handshake lane carried the restore
  in-lane at `f12a298fc`; merge `34071fa66`'s whole-file
  resolution took P1 verbatim + the lane's own three admits,
  discarding the lane's audit-24 heal. Healed by this lane:
  both admits restored at their sorted positions with
  `heal (audit-25)` marks.
- **m-AM25-2** -- lane-side fusion `90d39f367`'s TRACK-U zone-1
  resolution adopted P1's stale `| w23-second-pass |` impl row
  (the `0x102066` mis-decoded cell) over P2's corr-healed row
  (`0x100266`), reverting `fb74ae0a5`'s ledger correction at the
  fused tip. Healed in-window by the lane's own `02f4c176c`
  post-fuse commit, which restores the corrected row verbatim.
- **n-AM25-1** -- one blank line rode in before the
  `| w23-second-pass-rev |` row at the rev-w23-irq-storm fusion
  `6c39bde8a`; cosmetic whitespace, no row drop.
- **n-AM25-2** -- carry-forward unhealed: m-AM24-2's `=> 5_009`
  loader census arm still trails the live 5,016-line recount;
  `defect_am24_2` stays red by design.

## Method

1. Window walk: `git log 6ab2df637..02f4c176c` -- 20 commits;
   first-parent spine `305b65309 -> c4f32a103 -> e867a289e ->
   690a389fa -> 3c30770d7 -> 6c39bde8a -> 2843fea0d -> b9a409ab9
   -> 90d39f367 -> 02f4c176c`; second-parent chain brings in the
   rev-w23-second-pass merge `3e5e01b2b`, the w23-tcp-handshake
   merge `34071fa66`, and the corr-w23-second-pass merge
   `fb74ae0a5`. The "fast-forward merges" are lane-side fusions:
   the lane merges integration into its own head and
   integration then fast-forwards to the fusion tip.
2. Contested-file roster per merge = files differing from both
   parents: lib.rs, TRACK-U, .gitignore at every merge;
   vmm_smoke/src/linux_leg.rs where legs met.
3. Marker sweep at every merge result and at tip: zero
   `<<<<<<<`/`=======`-line/`>>>>>>>`/`|`x7 occurrences inside
   any contested file; the committed marker roster (12 files,
   carrier-log banners + ABI-FREEZE doc) is identical at window
   base and tip.
4. Union completeness: per merge per contested file, every line
   added by either parent relative to the merge-base must appear
   in the result (multiset member check). All zones complete
   except the two integrator-owned drops named in findings.
5. Mechanical replay: `git merge-file` on each contested file's
   three versions; result-vs-mechanical deltas are the
   integrator's hand-resolutions of the singleton admit
   conflicts -- each inspected, each a faithful union except the
   m-AM25-2 cell take.
6. Census re-derivation: every merged TRACK-U row's census
   literals checked against the committed canonical logs
   (w23-irq-storm `vec30=10->0`, `mdrop=11->3`, `noirq=10->2`,
   `pic_raise=0->3`, `0.48` prints 8->0, `user_exits=899`,
   `init_exits=899`; w23-second-pass `8192 kernel exits`,
   `last user rip=0x49d890`, `user_exits=5054`/`init_exits=5054`,
   `[0x100266, cs=0x10]` re-decode; w23-tcp-handshake
   `10.0.2.2:7` SYN-ACK/FIN-ACK peer).
7. Pin byte-identity: every window lane's pin file diffed
   lane-head -> tip.
8. Paired suite run at the suite-viable window base `305b65309`
   (at `6ab2df637` lib.rs is the empty-drop artifact itself --
   zero tests) and at tip; sorted FAILED-name diff; every new
   red classified into the sanctioned classes.
9. Gates: serial host suite, `tools/check-abi-freeze.sh`,
   `cargo check -p vmm_smoke --target x86_64-unknown-none`,
   rustfmt on authored files, US-ASCII authored lines.

## Merge window

| merge | parents | merge-base | P1 files | P2 files | contested | drops | verdict |
| ----- | ------- | ---------- | -------- | -------- | --------- | ----- | ------- |
| `305b65309` | `6ab2df637` | `6ab2df637` | 0 | 1 | `lib.rs` | 2 | heal commit reconstructing lib.rs after the `6ab2df637` empty-lib union drop; restored P1 verbatim + corr-w22-virtio-console admits + the audit-merge-24 END decl but **dropped the r_audit_merge24 MODS + `| audit-merge-24 |` ROWS members** (m-AM25-1, healed this lane) |
| `c4f32a103` | `305b65309`, `aab19be86` | `bd95f2e44` | 30 | 10 | `.gitignore`, `TRACK-U`, `lib.rs` | 0 | merge `feat/w23-second-pass` -- union complete |
| `e867a289e` | `c4f32a103`, `7a96e1ac1` | `10e019d67` | 14 | 11 | `.gitignore`, `TRACK-U`, `lib.rs`, `linux_leg.rs` | 0 | merge `feat/w23-irq-storm` -- union complete |
| `3e5e01b2b` | `e867a289e`, `24af6c8e6` | `c4f32a103` | 11 | 8 | `.gitignore`, `TRACK-U`, `lib.rs` | 0 | merge `rev/w23-second-pass` -- union complete; review pin byte-identical |
| `6c39bde8a` | `3c30770d7`, `3e5e01b2b` | `e867a289e` | 9 | 8 | `.gitignore`, `TRACK-U`, `lib.rs` | 0 | rev/w23-irq-storm lane-side fusion of the integration tip; integration fast-forwarded to it; union complete (blank line before `| w23-second-pass-rev |`, n-AM25-1) |
| `34071fa66` | `6c39bde8a`, `f12a298fc` | `6ab2df637` | 28 | 10 | `.gitignore`, `TRACK-U`, `lib.rs`, `linux_leg.rs` | 0* | merge `feat/w23-tcp-handshake` -- WHOLE-FILE lib.rs conflict resolved P1-verbatim + the lane's three admits (MODS/ROWS/END decl, all singleton, sorted); union complete on the result's own terms, but the resolution discarded the lane's in-lane restore of the m-AM25-1 admits |
| `fb74ae0a5` | `34071fa66`, `5bf940832` | `3e5e01b2b` | 16 | 10 | `TRACK-U`, `lib.rs`, `linux_leg.rs` | 0 | merge `corr/w23-second-pass` -- union complete; corr's TRACK-U impl-row correction taken (0x102066 -> 0x100266 at the row cell, verified below) |
| `90d39f367` | `b9a409ab9`, `fb74ae0a5` | `6c39bde8a` | 12 | 17 | `.gitignore`, `TRACK-U`, `lib.rs`, `linux_leg.rs` | 1 | corr/w23-irq-storm lane-side fusion of the integration tip; integration fast-forwarded to `02f4c176c`; zone-2 END-row union correct (tcp + corr-2nd + corr-irq rows in chronological order) but zone-1 took P1's stale `| w23-second-pass |` row (m-AM25-2, healed in-window at `02f4c176c`) |
| `02f4c176c` | `90d39f367` | `90d39f367` | 0 | 6 | (non-merge) | 0 | corr-w23-irq-storm post-fuse evidence refresh -- restores the corrected impl row verbatim + sidecar update; heals m-AM25-2 |

## Contested-file union verification

Every contested zone re-derived by line-set union (each parent's
added lines vs merge-base must all appear in the result):

- `c4f32a103`: lib.rs, TRACK-U, .gitignore, linux_leg.rs -- all
  union-complete. The w23-second-pass admits land singleton at
  sorted positions; END decl appended after the audit-merge-24
  decl block.
- `e867a289e`: same roster + linux_leg.rs -- union-complete; the
  irq-storm fix's outcome-gated fire sites and w23 census
  plumbing all present.
- `3e5e01b2b`: union-complete; rev pins admitted singleton.
- `6c39bde8a`: union-complete; rev-w23-irq-storm admits and row
  land; one cosmetic blank line enters TRACK-U (n-AM25-1).
- `34071fa66`: whole-file lib.rs conflict -- the mechanical
  replay conflicts head-to-toe (the lane's in-lane
  reconstruction superseded); the committed resolution is
  P1-verbatim + the lane's three admits, verified byte-exact
  (`diff` of result vs P1 shows exactly the MODS insert, ROWS
  insert, and END-decl block). Consequence: the lane's
  in-lane heal of the m-AM25-1 admits did not survive; the drop
  carried to tip.
- `fb74ae0a5`: union-complete; the corr lane's TRACK-U impl-row
  modification is taken -- the committed row at `fb74ae0a5`
  carries `0x100266`/`cs=0x10` and is byte-identical to the tip
  row.
- `90d39f367`: two TRACK-U zones. Zone 1 (impl-row cell):
  P1's stale row taken over P2's corrected row -- the one
  regression in the window (m-AM25-2). Zone 2 (END rows):
  three-row chronological union, correct. lib.rs and
  linux_leg.rs zones union-complete.
- `02f4c176c`: post-fuse commit on the corr lane; restores the
  corrected impl row (byte-identical to `fb74ae0a5`'s) --
  m-AM25-2 healed before the audit even ran.

## Lane-side fuse audit (the two FF landings)

Both "fast-forward merges" are lane-side fusion commits adopted
verbatim by integration:

- `6c39bde8a` (rev/w23-irq-storm): P1 = lane head `3c30770d7`,
  P2 = integration tip `3e5e01b2b`. Fusion union complete; rev
  pin + review doc land byte-identical (verified at tip).
- `90d39f367` (corr/w23-irq-storm): P1 = lane head `b9a409ab9`,
  P2 = integration tip `fb74ae0a5`. Union complete except the
  m-AM25-2 cell; the lane's own next commit restored it before
  the FF landed. `02f4c176c` is the post-fuse evidence commit --
  tip == lane head.

## rev/corr-pin byte-identity + REVIEW-doc discipline

- `r_rev_w23_second_pass.rs`: lane head `24af6c8e6` -> tip,
  byte-identical.
- `r_rev_w23_irq_storm.rs`: authored `690a389fa` -> tip,
  byte-identical.
- `r_corr_w23_second_pass.rs`: lane head `5bf940832` -> tip,
  byte-identical.
- `r_corr_w23_irq_storm.rs`: authored `2843fea0d` -> tip,
  byte-identical.
- `r_w23_second_pass.rs`: differs lane-head -> tip ONLY in doc
  comments -- corr-w23-second-pass's sanctioned re-decode
  (`0x102066`/`cs=0x1` -> `0x100266`/`cs=0x10` and the
  `Inject(vec)` reported-vec narration); zero `#[test]`
  assertion bytes changed.
- `r_w23_irq_storm.rs`, `r_w23_tcp_handshake.rs`: impl pins
  byte-identical lane-head -> tip.
- `docs/reviews/REVIEW-W23-IRQ-STORM.md` and
  `docs/reviews/REVIEW-W23-SECOND-PASS.md`: append-only
  corrective addenda at tail (CLOSED tables); findings text
  frozen.
- TRACK-U impl-row re-aim: corr-w23-second-pass and
  corr-w23-irq-storm both edited the impl rows' prose cells in
  lane (sanctioned -- each corr row names the re-aim); the
  corrected literals verify against committed evidence
  (`0x660x20x10` print_hex tokens decode to bytes
  `0x66 0x02 0x10` -> pushed-rip `0x100266`; mechanism
  unisolated for 0x32).

## Committed-pin regression + expected-red classification

Paired sorted FAILED-name diff, base `305b65309` (966 failed) vs
tip `02f4c176c` (556 failed): **422 base-reds green at tip**
(the window's fix + corr closures), **12 new reds**, all in
sanctioned classes:

- Superseded-literal (fix-removed mechanism needles), 10:
  `r_corr_w15_exception_delivery::corr_rev4_unhandled_48_named`
  (leg missing `w15_vec30_injects += 1` -- the fabricated-inject
  counter the w23 fix removed), `r_rev_w11_hpet_ioapic::
  rev_leg_wiring_if_gate_door_anchors`, `r_rev_w16_intx_isr::
  mechanisms_verbatim`, `r_w16_intx_isr::
  single_door_drain_verbatim`, `r_w15_halt_wake::
  wake_gate_verbatim_and_pick_order`, `r_rev_w9_native_
  halt_console::rev_leg_w9_instrumentation_present`,
  `r_rev_w15_halt_wake::wake_pick_order_if_gate_and_commit` (all
  W9_IRQ_VECTOR / vec30-fallback needles removed by the
  outcome-gated fix), `r_rev_w16_intx_isr::
  starvation_free_by_shape` (drain-shape needle), and
  `r_w20_net_traffic::carrier_up_and_marks_hardened`
  (`com1_raw(msg)` removed by the tcp lane's net-init rewrite).
- Census/recount integrator-owned drift, 1:
  `r_rev_w21_arp_resolve::wire_stages_only_on_observed_
  solicitation` (frozen count vs unioned leg wiring).
- Head-relative self-purity, 2 + 1:
  `r_rev_w23_irq_storm::zero_production_bytes` (head-relative
  recount attributes later lanes' production deltas to the rev
  window) and `r_corr_w23_second_pass::corr_bookkeeping` (its
  own leg-hunk line census superseded by the corr union).

Carried-forward red, still asserting by design:
`r_audit_merge24::defect_am24_2_loader_arm_unreaimed` (m-AM24-2,
arm still `=> 5_009` vs live 5016 -- pinned expected-red until a
corr re-aims) and `r_audit_merge24::merge_unions_verified`
(frozen census literals 722/940 superseded by this window's
legitimate rows/decls -- integrator-owned recount drift).
`r_audit_merge24::lane_bookkeeping` was red at window start on
m-AM25-1 (the dropped admits); this lane's heal restores its
Re-aim census to the pinned 3 -- green at this lane's tip.

## Marker sweep

Zero conflict markers in any contested file at any merge result
and at tip. The committed roster (12 files -- carrier-log banner
lines and the ABI-FREEZE doc) is byte-identical at window base
and tip.

## Live recounts at tip

- TRACK-U `| ` rows: 723 at window base -> 730 at tip (+7 window
  lanes), 731 with this lane's row.
- lib.rs `pub mod` decls: 948 at tip -> 949 with this lane's
  decl; zero duplicate decl lines (the `iommu` cfg-exclusive
  pair legit).
- init/src census file set: 7,127 lines -- unchanged by the
  window (zero init bytes).
- Loader census arm: `=> 5_009` vs live 5,016 -- m-AM24-2 still
  running stale (unhealed carry-forward).
- Central-table users census: 126 at tip -> 127 with this lane's
  pin (the w23 pins are needle-only and do not join).
- stage_span: `base: 3888, limit: 4008` arm unchanged; the
  window added zero init/loader bytes.
- `.gitignore`: +6 w23 negations (w23-second-pass,
  rev-w23-second-pass, w23-irq-storm, rev-w23-irq-storm,
  w23-tcp-handshake, corr-w23-irq-storm), each singleton;
  corr-w23-second-pass and this lane author none (n-AM23-4
  class).

## Findings

- **m-AM25-1** (integrator-owned ledger drop, healed by this
  lane): `305b65309`'s lib.rs reconstruction dropped the
  `r_audit_merge24` MODS member and `| audit-merge-24 |` ROWS
  member while keeping the END decl + Re-aim comment; the
  w23-tcp-handshake lane's in-lane restore was discarded by
  `34071fa66`'s P1-verbatim resolution. Effect: the
  `Re-aim (audit-merge-24)` lib.rs census sat at 1 vs the pinned
  3; `r_audit_merge24::lane_bookkeeping` red from window start.
  Healed: both admits restored at sorted positions with
  `heal (audit-25)` marks; census back to pinned.
- **m-AM25-2** (in-window regression, healed in-window):
  `90d39f367` zone-1 TRACK-U resolution took the stale
  `| w23-second-pass |` row (`0x102066`), reverting
  `fb74ae0a5`'s correction; `02f4c176c` restored the corrected
  row (`0x100266`) before the FF landed. No tip-state impact;
  the sequence is documented for the ledger.
- **n-AM25-1** (cosmetic): blank line before
  `| w23-second-pass-rev |` entered at `6c39bde8a`; no row or
  order effect.
- **n-AM25-2** (carry-forward): m-AM24-2 unhealed -- `=> 5_009`
  arm vs live 5,016; `defect_am24_2` asserts the fixed state and
  stays red by design; a corr lane owns the re-aim.

## Verified claims

- Every `pub mod` on tip present; decl census 948 -> 949;
  chronological END order intact across the whole window
  (corr-w22-virtio-console, audit-merge-24, w23-second-pass,
  w23-irq-storm, rev-w23-second-pass, rev-w23-irq-storm,
  w23-tcp-handshake, corr-w23-second-pass, corr-w23-irq-storm).
- Every MODS/ROWS admit for the seven window lanes present
  singleton and sorted; the audit-merge-24 admits restored.
- TRACK-U impl row purged of `0x102066` at tip (the literal
  survives only in the rev/corr quote cells documenting the
  finding).
- Every window pin byte-identical to its lane head except the
  sanctioned corr doc-comment re-decode on
  `r_w23_second_pass.rs`.
- Zero markers, zero dropped admits (post-heal), zero production
  bytes authored by this lane.
