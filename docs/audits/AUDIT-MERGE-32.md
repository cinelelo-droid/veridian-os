# AUDIT-MERGE-32 -- lane-fidelity audit of `f1337f17b..d826473ef`

**Lane:** `rev/audit-merge-32` | **Window:** `f1337f17b..d826473ef` on
`wave1/integration` (the integrator window since audit-merge-31's
landing at `b4b4f00fa` + its heal `f1337f17b`; plus the two
`feat/w25-tcp-bulk` merges `d12146971` + `f33dcba50` that landed in
the gap between audit-31's audited tip `457603047` and its landing --
the dispatch brief names that lane in scope) | **Verdict:
0c/0M/1m/1n**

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
per-decl-block tail diff against the lane-source branch. TRACK-U `| `
row variants were compared byte-exact on every both-edited row (the
surviving variant must be the corr-edited side where a corr lane
lands, and frozen rows must stay byte-frozen). Census and recount
literals were re-counted live at the window tip. Review surfaces were
checked byte-identical across their corr merges except append-only
addenda. Expected-red enumeration uses the sorted FAILED-name diff
between paired base (`f1337f17b`) and tip (`d826473ef` + this lane's
edits) host-suite runs -- never totals.

## Merge census

Fourteen merge commits in the window: nine first-parent spine
landings, four lane-side fusions reachable inside the landed lanes'
ancestry, and the feat/w25-tcp-bulk gap pair (`d12146971` lane-side
fusion + `f33dcba50` containment landing) that sat between
audit-merge-31's audited tip `457603047` and its landing `b4b4f00fa`.
Two janitorial heal commits sit on the spine (`fbc4a44f1`,
`848337d65`, both "heal (merge w25-guest-shell)"): not merges,
documented under Heals.

| sha | subject | orientation | union verdict |
|-----|---------|-------------|---------------|
| `d12146971` | Merge remote-tracking branch 'origin/wave1/integration' into feat/w25-tcp-bulk | lane-side fusion (P1 `3b061ff0e` lane tip, P2 `457603047` spine; base `deaf14cb5`) | union-complete modulo sanctioned lane-fusion re-aims (loader `limit: 4021` -> `4022` fused-union re-measure + provenance block; lib.rs census arms `5_073`/`5_088` -> `5_118` consolidated) -- **authored n-AM32-2**: the frozen `| w25-rtc-wallclock |` row's admit prose was rewritten self-referential (spliced with the tcp-bulk row's own admit text) |
| `f33dcba50` | Merge remote-tracking branch 'origin/feat/w25-tcp-bulk' into wave1/integration | integration (P1 `457603047`, P2 `d12146971`; base `457603047` == P1) | union-complete (P2-contains-P1 landing; result tree byte-identical to `d12146971`) -- propagates n-AM32-2 to the spine |
| `d564b89cd` | Merge remote-tracking branch 'origin/feat/w25-guest-shell' into wave1/integration | integration (P1 `f1337f17b`, P2 `1d201921b`; base `8c6b04b55`) | union-excess **authored m-AM32-1**: resolution emitted an orphaned `|||||||` base-marker line + the stale base-side `limit: 4021` row, leaving three `stage_span.limit` members in one struct literal -- the merged tree does not compile (dup struct field + bare marker); healed in-window by `fbc4a44f1` |
| `e9eac0fa2` | Merge remote-tracking branch 'origin/wave1/integration' into feat/w25-exit-freeze | lane-side fusion (P1 `7f0842ace` lane tip, P2 `848337d65` post-heal spine; base `7d2ae0d14`) | union-complete |
| `5ed91b5c8` | Merge remote-tracking branch 'origin/rev/w25-tcp-bulk' into wave1/integration | integration (P1 `848337d65`, P2 `506795456`; base `f33dcba50`) | union-complete |
| `f85ba09b6` | Merge remote-tracking branch 'origin/wave1/integration' into feat/w25-exit-freeze | lane-side fusion #2 (P1 `e9eac0fa2` lane tip, P2 `5ed91b5c8` spine; base `848337d65`) | union-complete |
| `273848669` | Merge remote-tracking branch 'origin/feat/w25-exit-freeze' into wave1/integration | integration (P1 `5ed91b5c8`, P2 `f61cfc954`; base `5ed91b5c8` == P1) | union-complete (P2-contains-P1 landing; result tree byte-identical to `f61cfc954`) |
| `3878c39d8` | Merge remote-tracking branch 'origin/wave1/integration' into rev/w25-guest-shell | lane-side fusion (P1 `834a81351` lane tip, P2 `273848669` spine; base `848337d65`) | union-complete |
| `ddb7d96d3` | Merge remote-tracking branch 'origin/rev/w25-guest-shell' into wave1/integration | integration (P1 `273848669`, P2 `3878c39d8`; base `273848669` == P1) | union-complete (P2-contains-P1 landing; result tree byte-identical to `3878c39d8`) |
| `79976ee71` | Merge remote-tracking branch 'origin/feat/w25-vcpu-inject' into wave1/integration | integration (P1 `ddb7d96d3`, P2 `9f074b5d5`; base `848337d65`) | union-complete |
| `6124b3296` | Merge remote-tracking branch 'origin/rev/w25-exit-freeze' into wave1/integration | integration (P1 `79976ee71`, P2 `ed3659d21`; base `79976ee71` == P1) | union-complete (P2-contains-P1 landing; result tree byte-identical to `ed3659d21`) |
| `4743cfa20` | Merge remote-tracking branch 'origin/rev/w25-vcpu-inject' into wave1/integration | integration (P1 `6124b3296`, P2 `3bebf846f`; base `79976ee71`) | union-complete |
| `6841cad71` | Merge remote-tracking branch 'origin/corr/w25-exit-freeze' into wave1/integration | integration (P1 `4743cfa20`, P2 `465aa11f2`; base `4743cfa20` == P1) | union-complete (P2-contains-P1 landing; result tree byte-identical to `465aa11f2`); sanctioned corr supersessions on the `| w25-exit-freeze |` row claims + `W25_EXIT_FREEZE.md` + the feat sidecar + REVIEW-W25-EXIT-FREEZE.md append-only addendum |
| `d826473ef` | Merge remote-tracking branch 'origin/corr/w25-vcpu-inject' into wave1/integration | integration (P1 `6841cad71`, P2 `5b5643c6d`; base `4743cfa20`) | union-complete; sanctioned corr supersessions on the `| w25-vcpu-inject |` row + `W25_VCPU_INJECT.md` + feat pin `r_w25_vcpu_inject.rs` doc-narration + REVIEW-W25-VCPU-INJECT.md append-only addendum + `vmm_smoke/src/linux_leg/smp_entry.rs` closure fix |

Landing mechanics: nine lanes carry dedicated integration merges on
the spine this window (`d564b89cd` feat-w25-guest-shell, `5ed91b5c8`
rev-w25-tcp-bulk, `273848669` feat-w25-exit-freeze, `ddb7d96d3`
rev-w25-guest-shell, `79976ee71` feat-w25-vcpu-inject, `6124b3296`
rev-w25-exit-freeze, `4743cfa20` rev-w25-vcpu-inject, `6841cad71`
corr-w25-exit-freeze, `d826473ef` corr-w25-vcpu-inject) plus the gap
landing `f33dcba50` feat-w25-tcp-bulk. Five land by containment (base
== P1, result tree byte-identical to P2): `f33dcba50`, `273848669`,
`ddb7d96d3`, `6124b3296`, `6841cad71` -- in every case the lane fused
the spine one or more times first, so the landing adopted the lane
tip wholesale. The other five landings are true union resolutions.
`e9eac0fa2`, `f85ba09b6` (inside feat/w25-exit-freeze), `3878c39d8`
(inside rev/w25-guest-shell) and `d12146971` (inside
feat/w25-tcp-bulk) are lane-side fusions that pre-digested the union
work before the lanes' landings.

## Per-merge union verification

### `d12146971` -- feat/w25-tcp-bulk lane-side fusion

Parents `3b061ff0e` (lane tip) / `457603047` (spine, audit-31's
audited tip), base `deaf14cb5`. Multiset re-derivation on the
contested files:

- `init/src/loader.rs`: 2 deletions / 12 authored lines -- the
  sanctioned lane-fusion stage_span re-aim: both sides'
  `limit: 4021` rows (tcp-bulk's denial-line credit on the lane side,
  w25-rtc-wallclock's union re-measure on the spine side) consolidated
  into a single `limit: 4022` line plus the ten-line
  `Re-aim (merge w25-tcp-bulk onto wave1/integration 457603047)`
  fused-union provenance block (117 PT_LOAD re-measure, demand 134,
  band re-aimed 4021 -> 4022 inside the same fence). Sanctioned
  supersession, provenance-carried.
- `kernel/tests/r01a-host/src/lib.rs`: 4 / 4 -- the loader census
  arms `=> 5_073` (lane) and `=> 5_088` (spine) consolidated into
  `=> 5_118` under `Re-aim (merge w25-tcp-bulk)` provenance with the
  fused-recount comment block. Sanctioned.
- `TRACK-U-NATIVE-USERLAND.md`: 2 / 2 -- the lane's own
  `| w25-tcp-bulk |` row re-derived for the merged table (sanctioned)
  AND -- charged as **n-AM32-2** -- the frozen
  `| w25-rtc-wallclock |` row rewritten: its admit provenance
  "sorted MODS insert after `r_w25_blk_write_path` + sorted ROWS
  insert after the w25-blk-write-path review row" (P2's honest text)
  was spliced into "sorted MODS insert after `r_w25_rtc_wallclock` +
  sorted ROWS insert after the w25-rtc-wallclock review row" -- i.e.
  the tcp-bulk row's own admit prose. The rtc row now claims its
  decl/row were admitted after themselves: self-referential and
  factually wrong (the decl's sorted predecessor is
  `r_w25_process_lifecycle` at tip; the admit-time predecessor was
  `r_w25_blk_write_path`). Frozen-row byte-drift, unsanctioned.

### `f33dcba50` -- feat/w25-tcp-bulk landing

Parents `457603047` / `d12146971`, base `457603047` == P1.
P2-contains-P1 containment landing: result tree byte-identical to
`d12146971`. Union check trivially exact; propagates n-AM32-2's row
corruption to the spine (the corruption is charged to the fusion,
not this containment).

### `d564b89cd` -- feat/w25-guest-shell landing

Parents `f1337f17b` / `1d201921b`, base `8c6b04b55`. True union
resolution. Multiset re-derivation flags exactly two
resolution-authored lines on `init/src/loader.rs` -- charged as
**m-AM32-1**:

```
 stage_span: SlotSpan {
     base: 3888,
     limit: 4022, // Re-aim (merge w25-tcp-bulk): ... demand 134 ...
 ||||||| 8c6b04b55
     limit: 4021, // Re-aim (w25-rtc-wallclock): ... demand 133 ...
     limit: 4022, // Re-aim (w25-guest-shell): ... demand 134 ...
 },
```

The resolver kept ours' `limit: 4022` line, then emitted a partial
diff3-style fragment: a bare `|||||||` base-marker line (naming base
commit `8c6b04b55`) plus the base-side `limit: 4021` row and the
theirs-side `limit: 4022` row -- with no `<<<<<<<`/`=======`/`>>>>>>>`
delimiters. The result is a bare conflict-marker orphan plus three
`limit` members in one `SlotSpan` literal: the merged tree does not
compile (E0062 duplicate field, let alone the marker). Neither parent
carried any marker line (both clean single-`limit` states -- ours
`4022` tcp-bulk-credited, theirs `4022` guest-shell-credited); the
orphan was authored by this merge's resolution itself.

Lifespan: exactly one commit position on the spine. `fbc4a44f1`
("heal (merge w25-guest-shell)") is the very next first-parent
commit and removes the marker + both residual rows, keeping a single
`limit: 4022` re-credited `(merge w25-guest-shell)` with merged
provenance text. The marker never propagated: `e9eac0fa2` fused the
pre-defect spine (`848337d65` post-heal) -- zero marker carriers past
`fbc4a44f1`. Heal verified complete at tip: `|||||||`/`<<<<<<<`/
`=======`/`>>>>>>>` line-start count zero in loader.rs; `limit: 4021`
absent; `limit: 4022` exactly once; the provenance comment chain
(the rtc 4021-band block + the `(merge w25-tcp-bulk)` fused-union
re-measure block + the `(w25-guest-shell)` +1-page block) intact
verbatim.

The classifier is m, not n: the resolution produced a tree that
cannot build (duplicate `stage_span.limit` members + bare marker) --
a mechanism break on the spine, not prose drift. The in-window heal
discharges it; the pin asserts the healed state (green by design at
tip, `defect_m_am32_1_loader_marker_orphan`).

### `e9eac0fa2` -- feat/w25-exit-freeze lane-side fusion #1

Parents `7f0842ace` (lane tip) / `848337d65` (post-heal spine), base
`7d2ae0d14`. Multiset re-derivation clean on all contested files.
Side effect documented not charged: the fusion anchors the lane's
already-authored `pub mod r_w25_exit_freeze;` decl at its own
lane-decl position -- it sits between `r_corr_w25_blk_write_path`
and `r_rev_w24_boot_gen3` at lib.rs:21421, not at END in landing
order. Positional union artifact (same class as audit-merge-22's
lane-anchored TRACK-U row): the decl was written early on the lane
before this fusion; the union then interleaved the spine's newer END
decls after it. Every decl still present exactly once; chronology
holds for the remaining nine window decls.

### `5ed91b5c8` -- rev/w25-tcp-bulk landing

Parents `848337d65` / `506795456`, base `f33dcba50` (the gap landing
itself -- the rev lane branched at the feat landing). True union:
the spine's post-heal state + the review lane's admits (pin file,
decl, MODS/ROWS sorted admits, `| w25-tcp-bulk-rev |` row, sidecar,
REVIEW-W25-TCP-BULK.md, .gitignore negation pair) all union-complete.

### `f85ba09b6` -- feat/w25-exit-freeze lane-side fusion #2

Parents `e9eac0fa2` / `5ed91b5c8`, base `848337d65`. Multiset
re-derivation clean; carries the rev-tcp-bulk admits into the lane
before landing.

### `273848669` -- feat/w25-exit-freeze landing

Parents `5ed91b5c8` / `f61cfc954`, base `5ed91b5c8` == P1.
P2-contains-P1 containment landing: result tree byte-identical to
`f61cfc954`.

### `3878c39d8` -- rev/w25-guest-shell lane-side fusion

Parents `834a81351` (lane tip) / `273848669` (spine), base
`848337d65`. Multiset re-derivation clean.

### `ddb7d96d3` -- rev/w25-guest-shell landing

Parents `273848669` / `3878c39d8`, base `273848669` == P1.
P2-contains-P1 containment landing: result tree byte-identical to
`3878c39d8`.

### `79976ee71` -- feat/w25-vcpu-inject landing

Parents `ddb7d96d3` / `9f074b5d5`, base `848337d65`. True union:
the lane had never fused, so both sides' full deltas resolved here --
TRACK-U row, lib.rs decl + MODS/ROWS sorted admits, .gitignore
negations, `vmm_smoke/src/linux_leg.rs` xipi/ICR-probe + door-row56
strands, `vmm_smoke/src/boot/consumer.rs`, census of lane files.
Union-complete.

### `6124b3296` -- rev/w25-exit-freeze landing

Parents `79976ee71` / `ed3659d21`, base `79976ee71` == P1.
P2-contains-P1 containment landing: result tree byte-identical to
`ed3659d21`.

### `4743cfa20` -- rev/w25-vcpu-inject landing

Parents `6124b3296` / `3bebf846f`, base `79976ee71`. True union;
union-complete.

### `6841cad71` -- corr/w25-exit-freeze landing

Parents `4743cfa20` / `465aa11f2`, base `4743cfa20` == P1.
P2-contains-P1 containment landing: result tree byte-identical to
`465aa11f2`. The corrective content arrived on the lane itself:
`docs/tracku/CORR_W25_EXIT_FREEZE.md` (the closure doc mapping all
six rev findings to fixes), the `| w25-exit-freeze |` row's claim
text corrected in place (bail re-arm scope + bounded sentinel
guarantee per F-W25EF-REV-1/-2), `docs/tracku/W25_EXIT_FREEZE.md`
claim corrections, the feat sidecar's POSTFIX section amended,
REVIEW-W25-EXIT-FREEZE.md append-only corrective addendum, and the
corr lane's own admits. Sanctioned supersessions -- the corr lane's
mandate covers claim-surface fixes on the impl surfaces; the review
pin file `r_rev_w25_exit_freeze.rs` untouched (its six defect pins
flip green by real fixes, verified: byte-identical across the merge).
Claim-surface-only closure: zero production bytes (`kernel/src`,
`shared`, `init`, `libveridian`, `vmm_smoke`, `tools` all
byte-identical across the merge).

### `d826473ef` -- corr/w25-vcpu-inject landing

Parents `6841cad71` / `5b5643c6d`, base `4743cfa20`. True union;
union-complete. Sanctioned corr supersessions: the
`| w25-vcpu-inject |` row's claims corrected in place (row-56 door
scope: event-door vs state-door distinction + broadcast-deliveries
wording), `docs/tracku/W25_VCPU_INJECT.md` claim corrections, the
feat pin `r_w25_vcpu_inject.rs` doc-narration corrected (24-line doc
edit, no test-logic change), REVIEW-W25-VCPU-INJECT.md append-only
corrective addendum, and `vmm_smoke/src/linux_leg/smp_entry.rs` the
closure fix re-derived by `r_corr_w25_vcpu_inject.rs`. The review pin
file `r_rev_w25_vcpu_inject.rs` byte-identical across the merge --
its two defect pins flip green by real fixes.

## Cross-window checks

(a) **Dropped HEAD-side decls** -- none. Every window lane's
`pub mod r_*;` appears exactly once at tip (10 window decls +
`r_audit_merge32` on this branch); multiset unions line-set complete
on lib.rs for all 14 merges; per-decl-block tails intact (no
comment-tail truncation).

(b) **Stale surviving impl-rows vs corr-edited theirs** -- none. The
two corr landings kept the corrected variants of the
`| w25-exit-freeze |` and `| w25-vcpu-inject |` rows plus the
corrected `W25_EXIT_FREEZE.md`/`W25_VCPU_INJECT.md`/`r_w25_vcpu_inject.rs`
surfaces; no other frozen row was rewritten this window except
n-AM32-2's charged corruption.

(c) **Residual conflict markers / orphaned fragments** -- exactly one
in-window instance: m-AM32-1 at `d564b89cd` (orphaned `|||||||`
base-marker + dup `stage_span.limit` members), healed one commit
later by `fbc4a44f1`. Tip state marker-free: zero `|||||||`/
`<<<<<<<`/`=======`/`>>>>>>>` line-starts in `init/src/loader.rs`,
TRACK-U, lib.rs, `.gitignore`, `vmm_smoke/src/linux_leg.rs`,
`docs/ring0/ABI-FREEZE-1.0.md`. The pre-existing `|||||||
ee1cbf3a` abi-freeze churn is not present at tip (upstream-healed
prior window).

(d) **Dup `pub mod` decls** -- none beyond the sanctioned
cfg-exclusive `iommu` pair (the only `pub mod`-leading duplicate;
zero duplicate decl line text at tip).

(e) **Census/recount literal drift** -- the only window-touched
census arm is `"init/src/loader.rs" => 5_127`, re-aimed in-window by
`848337d65` (`5_118` -> `5_127` live recount); verified live at tip
(5127 lines). Frozen-literal chronic reds unchanged in class:
`users` census frozen-pin 116 vs live 134 (+2 in-window:
`r_rev_w25_tcp_bulk` plus one other table-consumer joined the
census), TRACK-U row-census pins (`r_audit_merge30`
787, `r_audit_merge31` 797) now lag live 807 by the +10 window rows
(the sanctioned frozen-pin drift class -- each audit lane re-aims its
own), decl-census pins similarly +10 (live 1,025). m-AM31-1's pinned
stale arm (`5_088` vs live 5095) was DISCHARGED in-window by
`848337d65` (arm now 5_127 == live; `defect_m_am31_1` green).
n-AM31-2's MODS rev-cluster inversion remains open.

## Heals

Two janitorial heal commits on the spine, both credited
`heal (merge w25-guest-shell)`:

- `fbc4a44f1` -- removes the `|||||||` orphan + both residual
  `stage_span.limit` rows authored by `d564b89cd`; keeps
  `limit: 4022` re-credited `(merge w25-guest-shell)` with merged
  provenance. Complete (verified at tip); discharges m-AM32-1.
- `848337d65` -- loader census arm `=> 5_118` -> `=> 5_127` live
  recount ("m-AM24-2 class pre-empted"). Complete; also discharges
  the still-open m-AM31-1 (the arm now reads live).

This lane authored zero heals.

## Findings

**m-AM32-1** -- `d564b89cd` (feat/w25-guest-shell landing) authored
an orphaned `||||||| 8c6b04b55` base-marker line plus stale
base-side `limit: 4021` and duplicate theirs-side `limit: 4022`
rows inside the `stage_span: SlotSpan` literal -- a non-compiling
state (bare marker + three `limit` members). Authored by the merge
resolution itself (neither parent carried marker bytes); propagated
nowhere (healed by the immediately following commit `fbc4a44f1`
before any other merge consumed it). Healed in-window, complete;
the class pin `defect_m_am32_1_loader_marker_orphan` asserts the
healed state and is green at tip by design.

**n-AM32-2** -- `d12146971` (feat/w25-tcp-bulk lane fusion) rewrote
the frozen `| w25-rtc-wallclock |` TRACK-U row's admit provenance
into self-reference: "sorted MODS insert after `r_w25_rtc_wallclock`
+ sorted ROWS insert after the w25-rtc-wallclock review row" -- a
splice of the tcp-bulk row's own admit text. Honest text (P2):
"insert after `r_w25_blk_write_path` + after the w25-blk-write-path
review row" (the row's true admit-time predecessors). Still open at
tip -- the pin `defect_n_am32_2_rtc_row_self_neighbor` asserts the
FIXED state and stays expected-red until the integrator restores the
honest provenance on a corr lane.

**Waived / not charged:** the `r_w25_exit_freeze` decl's
fusion-anchored position at lib.rs:21421 (positional union artifact,
audit-22 class -- decl authored early on the lane, spine decls
interleaved after it); `users` census frozen 116 vs live 134
(pre-window chronic red, +2 in-window growth on the consumer set);
TRACK-U/decl/MODS-census frozen pins +10 in-window drift
(sanctioned frozen-pin class); abi-freeze `ee1cbf3a` chronic
pre-existing state.

**Expected-red enumeration:** `defect_n_am32_2_rtc_row_self_neighbor`
stays red until integrator-corrected; `defect_m_am32_1` green at tip
(in-window heal); six window-rev defect pins still expected-red
(rev-w25-tcp-bulk x3 + rev-w25-guest-shell x3 -- no corr lanes yet);
eight window-rev defect pins discharged this window
(rev-w25-exit-freeze x6 by `6841cad71`, rev-w25-vcpu-inject x2 by
`d826473ef`); m-AM31-1 discharged by `848337d65`; n-AM31-2 still
open. All other own pins green at tip.

Paired host-suite runs (detached base at `f1337f17b` vs this lane's
tip): base 9711 passed / 637 failed; head 9798 passed / 653 failed.
Sorted FAILED-name diff in
`kernel/logs/audit-merge-32/{base,head}-failed.log` plus
`healed.log` / `new-red.log`. Shared chronic set 636 (abi-freeze
`lost marker: ee1cbf3a`, the frozen `users`-census /
TRACK-U-row / decl-census lags, superseded heal-chain arm asserts,
pre-window rev/corr defect and scope pins -- none authored this
window). Head-only new reds x17: this lane's two (the expected-red
`defect_n_am32_2` plus `lane_bookkeeping` -- asserts the sidecar,
written after the committed run, same artifact class as
audit-merge-31), the six authored-red window-rev defect pins
(w25gs x3 + w25tb x3), eight head-drift scope pins
(`rev-w24-{dns_udp,hvc0_input,multi_conn}` + `rev-w25-blk-write-path`
`scope_zero_production_bytes`, `rev-w25-{exit-freeze,guest-shell}`
`impl_scope_and_heals`, `rev-w25-tcp-bulk`
`impl_scope_and_lane_bookkeeping`, `rev-w25-vcpu-inject`
`impl_scope_and_merge_topology`) -- each asserts a zero production
delta between its own lane's merge-base and HEAD and flips red the
moment later lanes land production bytes (the failure lists name
exactly this window's six production files:
`init/src/loader.rs`, `vmm_smoke/src/{linux_leg.rs,linux_leg/smp_entry.rs,boot/consumer.rs}`,
`tools/linux-guest/{src/w25-shell-init.c,pack-w25-guest-shell-initramfs.sh}`),
plus `corr-w25-vcpu-inject::corr_scope_zero_production_bytes` --
structurally red post-merge: its `merge-base(HEAD,
origin/wave1/integration)` resolves to the already-merged lane tip,
so the asserted `[smp_entry.rs]` vmm_smoke delta always reads `[]`
(lane-authored latent red; the merge carried the pin faithfully).
Base-only healed x1:
`rev-w20-pdptr-shadow::zero_unowned_production_bytes` -- a
measurement-direction artifact (it diffs
`origin/wave1/integration..HEAD`; on the base worktree that delta
spans the whole window in reverse).
