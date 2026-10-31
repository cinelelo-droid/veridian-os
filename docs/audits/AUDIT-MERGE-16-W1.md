# AUDIT-MERGE-16-W1 -- first-parent merge-fidelity audit, `448dd1d83..810017c3d`

**Lane:** audit-merge-16 (wave1 line) | **Branch:** `audit/merge-16` |
**Scope:** every merge on the first-parent chain of `wave1/integration`
between the audit-merge-15-w1 endpoint `448dd1d83` and the tip
`810017c3d` -- **9 merges**. Artifact suffix `-w1` disambiguates this
lane from any parion-line `audit-merge-16` artifacts; sibling pins bind
the `Re-aim (audit-merge-16)` marker family (the in-lane census
re-derivations), this lane's own admits bind `Re-aim (audit-merge-16-w1)`.

**Window-opening context.** The window opens on the merge-15 lane's own
endpoint: `448dd1d83` is the sweep/w16-census merge whose F-AM15-1/2
duplicate-key unions were healed on the audit-merge-15 branch and land
on the first-parent chain at `1a677f581` inside this window (verified
exact below -- the healed text propagates verbatim). The pin crate
compiles throughout the window.

**Lane-side EXTRA TASK (briefed):** five census pins in
`kernel/tests/r01a-host/src/r_rev_w16_unsafe_docs.rs` were expected-red
at tip because the window's merges drifted the literal census the pins
bind (unsafe {} sites 588 vs pinned 578; markers 585 vs 586; lane
coverage 480 vs 567; sweep needles (72,588,1) vs (71,578,1)) and one
`docs/tracku/W16_UNSAFE_DOCS.md` DEFERRED row's `file:line` target no
longer resolved. Re-derived honestly in-lane: each literal recounted
with the pin's own counting method and re-aimed to the measured value
with `Re-aim (audit-merge-16)` markers; the doc's stale `file:line`
cells remapped 1:1 order-preservingly (never collapsing two rows onto
one site). All five pins green on this branch -- see n-AM16-3.

## Method

Same machinery as AUDIT-MERGE-1..10 + AUDIT-MERGE-11-W1/12-W1/13-W1/
14-W1/15-W1, per merge (P1 = first parent, P2 = merged tip, B =
merge-base). `git merge-tree --write-tree` is absent (git 2.34.1) --
recomputation is scratch-worktree `git merge --no-commit` plus per-file
`git merge-file --diff3 -L P1 -L B -L P2` on stage blobs.

1. **Added-line survival** -- every line each side added over B,
   checked against the merge result by multiset subtraction: **zero
   lines lost** on TRACK-U-NATIVE-USERLAND.md and
   kernel/tests/r01a-host/src/lib.rs at every contested merge in the
   window (the AUTO-MERGE-DIVERGES shape at manual-union junctions is
   the sanctioned END-append/sorted-insert pattern -- the committed
   union, not the auto-merge text, is what fidelity is judged on).
2. **Resolve-to-one-side census** -- contested files byte-identical to
   a parent: **zero at every merge** -- all 25 contested-file
   resolutions are true unions.
3. **File-drop census** -- zero across all 9 merges.
4. **Uncontested fidelity** -- side-only files byte-identical between
   side and result at every merge; the single tear is the sanctioned
   in-merge re-aim on `r_w16_pf_delivery.rs` at `633a92069` (n-AM16-1).
5. **Union completeness** -- every TRACK-U `| ` row label and every
   lib.rs `pub mod`/MODS/ROWS admit from either parent present in the
   result: label-set subtraction vs both parents at every contested
   merge -- **0 missing, 0 surplus, every merge**.
6. **Committed conflict-marker scan** -- `<<<<<<<` / `>>>>>>>` /
   `=======` / `|||||||` at line-start (and nested forms) on every
   merge result: **zero introductions in-window; zero real markers at
   tip** (screened classes in n-AM16-2).
7. **Semantic-union verification** -- `633a92069`'s vm.rs/vmxrun.rs
   resolution is a genuine semantic merge (pf-delivery x
   corr-nohz-broadcast arms), verified both directions against both
   parents (dedicated section below).
8. **Re-derivation** -- every contested TRACK-U/lib.rs/.gitignore block
   resolved union-faithful (committed == union minus marker framing);
   `.gitignore` unions exact at all 3 merges that touched it; TRACK-U
   `| `-row census walks +1 per lane row (641 at tip, verified).
9. **Census-arm dedup** -- `"init/src/loader.rs" =>` arm count == 1 at
   every commit in the window and at tip (arm value live-honest);
   `pub mod` census 860 -> 868 (+1 per merge, the `r_urt_rev1`
   comment-text false positive is the known inherited dup).
10. **Ledger-row dedup + heal propagation** -- `1a677f58` lands
    audit-merge-15's in-lane F-AM15-1/2 heals exactly (the
    audit-merge-14-w1 row single sanitized copy, the 4-entry MODS block
    singleton; healed text md5-identical through tip); END decl and
    END row appends chronological at every merge.

## Per-merge table -- full window (deep-verified)

```
| merge | P1 | P2 | B | n1 | n2 | cont | rtp1/rtp2 | drops | verdict/subject |
|-------|----|----|---|----|----|------|-----------|-------|------------------|
| e020e3c6 | 448dd1d8 | 9b80e113 | fafe59f7 | 328 | 5 | 2 | 0/0 | 0 | rev/w16-intx-isr -- review doc + 13 defect pins + sidecar land clean; TRACK-U + lib.rs unions complete; +1 END row 635 |
| 1a677f58 | e020e3c6 | c489c19c | 448dd1d8 | 5 | 5 | 2 | 0/0 | 0 | audit/merge-15 -- lands F-AM15-1/2 healed text exactly (audit-merge-14-w1 row one sanitized copy; MODS block singleton) + audit-merge-15-w1 doc/pin/sidecar; TRACK-U 635 -> 634 (heal -2 + own row +1); +1 END decl |
| 5f96abb7 | 1a677f58 | c5e7dfb3 | e020e3c6 | 5 | 8 | 2 | 0/0 | 0 | corr/w16-intx-isr -- closes F-W16XI-REV-1..6; pin/decl/admits + corr doc land; TRACK-U + lib.rs unions complete; +1 END row 635 |
| d3572da2 | 5f96abb7 | cde4b086 | 1a677f58 | 8 | 51 | 2 | 0/0 | 0 | feat/w16-unsafe-docs -- the 680-site inventory doc + census pins land clean; TRACK-U + lib.rs unions complete; +1 END row 636 |
| 633a9206 | d3572da2 | dc8b0339 | e010e66e | 407 | 52 | 8 | 0/0 | 0 | feat/w16-pf-delivery -- SEMANTIC union x corr-nohz arms on linux_leg/vm.rs/vmxrun.rs (verified below); sanctioned in-merge re-aim on r_w16_pf_delivery.rs (n-AM16-1); .gitignore union exact; +1 END row 637 |
| f31191a5 | 633a9206 | c9f4d78f | d3572da2 | 52 | 5 | 2 | 0/0 | 0 | rev/w16-unsafe-docs (PR #224) -- review doc + defect pins land; unions complete; +1 END row 638 |
| 6a44692f | f31191a5 | 077a2111 | a3c05edd | 425 | 14 | 4 | 0/0 | 0 | feat/w17-producer-absence (PR #226) -- linux_leg union keeps w17 RDX-clear + park-drain arms alongside the pf-delivery tail machinery; .gitignore union exact; +1 END row 639 |
| db3121b0 | 6a44692f | d525a03a | 633a9206 | 17 | 11 | 3 | 0/0 | 0 | rev/w16-pf-delivery (PR #225) -- review doc + 5 evidence slices + rev pins land; .gitignore union exact; +1 END row 640 |
| 810017c3 | db3121b0 | 4d6445de | f31191a5 | 22 | 12 | 2 | 0/0 | 0 | corr/w16-unsafe-docs (PR #227) -- comment-only SAFETY heals + doc cell corrections land; unions complete; +1 END row 641 |
```

### Contested files -- manual verification

- **TRACK-U-NATIVE-USERLAND.md** (contested at all 9 merges) -- every
  resolution is the committed union minus marker framing; label census
  vs both parents at every merge: zero missing, zero surplus. END rows
  append chronologically (tip order: ..., sweep-w16-census,
  w16-intx-isr-rev, audit-merge-15-w1, corr-w16-intx-isr,
  w16-unsafe-docs, w16-pf-delivery, w16-unsafe-docs-rev,
  w17-producer-absence, w16-pf-delivery-rev, corr-w16-unsafe-docs).
  `1a677f58` carries the F-AM15-1 heal exactly -- the audit-merge-14-w1
  row keeps its single sanitized copy (the `0x7ffe..`-family literal
  stays absent; the sweep `doc_cells_at_sweep_truth` pin stays green);
  the F-AM15-2 heal rides the same merge in lib.rs (below).
- **kernel/tests/r01a-host/src/lib.rs** (contested at all 9 merges) --
  MODS and ROWS sorted inserts union-faithful at every merge; END-decl
  junctions union complete (tip END order: ..., r_rev_w16_intx_isr,
  r_audit_merge15_w1, r_corr_w16_intx_isr, r_w16_unsafe_docs,
  r_w16_pf_delivery, r_rev_w16_unsafe_docs, r_w17_producer_absence,
  r_rev_w16_pf_delivery, r_corr_w16_unsafe_docs -- chronological, one
  decl each). `1a677f58` propagates F-AM15-2's MODS-block dedup
  verbatim (the 4-entry block single B-identical copy). The inherited
  unsorted MODS/ROWS pairs and the inherited ROWS dup pair are carried,
  not window-introduced.
- **.gitignore** (contested at 3 merges: 633a92069, 6a44692ff,
  db3121b0e) -- each resolution is the exact union of both sides' lane
  log-negation lines; zero drops, zero duplicates.
- **vmm_smoke/src/linux_leg.rs** (contested at 2 merges) --
  `633a92069` is the window's semantic union (below); `6a44692ff`
  unions the w17 producer-absence leg edits (RDX-clear reply + park
  drain arm + instruments) onto the pf-delivery tail machinery without
  losing either side's lines.
- **kernel/src/{vm,vmx,vmxrun,cap/space}.rs** (contested at
  `633a92069`) -- per-file unions verified line-complete; the vm.rs /
  vmxrun.rs arms verified semantically below.
- **kernel/tests/r01a-host/src/r_w16_pf_delivery.rs** (uncontested tear
  at `633a92069`) -- sanctioned in-merge re-aim, n-AM16-1.

### The semantic union at `633a92069` (pf-delivery x corr-nohz)

P1 (`d3572da25`, integration side) carried the corr-nohz-broadcast
peek-pick + take-after-commit drain semantics; P2 (`dc8b0339a`,
feat/w16-pf-delivery) carried the deferred-injection machinery:
`staged_inject` (vm.rs:576), `staged_inject_tail`
`heapless::Vec<(u8, Option<u32>), 4>` (vm.rs:588), `staged_inject_code`
(vm.rs:594), the `InjectOccupied` refusals with W16 union comments and
code pairing (vm.rs:1464-1468, 1509-1513), the vmxrun defer push
`(vector, None)` (:416), the sub-32 promotion
`position(|(v, _)| *v < 32)` (:288-298), the `W16_DEFERRED` census arm
(:419-422), the `vmwrite_field(0x4824, guest_intst & !0xf)` intst
clear (:398), and the `unwrap_or(u64::MAX)` fail-closed reads
(:382, :446). Verified at merged truth and re-verified at tip: every
one of those surfaces is live in the merge result (lines cited are
tip-of-window), both directions' lost-line sets are superseded-region
rewrites only, and the in-merge pin re-aim (n-AM16-1) documented the
one resolution that needed it. **Both parents' semantics preserved.**

## Findings

**n-AM16-1 (n)** -- `633a92069` (feat/w16-pf-delivery merge) carried
the window's only in-merge edit: `r_w16_pf_delivery.rs` re-aimed during
the merge under the documented
`Re-aim (merge w16-pf-delivery x corr-nohz-broadcast)` marker -- the
merged `InjectOccupied` pre-pass makes the arm-level tail push
unreachable, so the pin re-aimed to the vmxrun defer push +
`position(|(v, _)| *v < 32)` promotion instead. Documented reason,
single pin file, both mechanisms verified live at tip. Sanctioned
class (same as prior windows' merge re-aims); not a fidelity defect.

**n-AM16-2 (n)** -- screened marker classes at tip, none real:
672 carrier-log serial-data lines landing `=======`-shaped/
`|||||||`-shaped text inside `kernel/logs/w16-pf-delivery/
carrier-release.*.log` at `633a92069` (guest-serial payload bytes --
the same sanctioned class as n-AM15-1's carrier logs); the
manifest-pinned ABI-FREEZE `||||||| ee1cbf3a`; audit/review doc
narrative quoting markers mid-line; the sanctioned `pub mod iommu`
cfg-split; inherited duplicate TRACK-U row labels and the inherited
ROWS dup pair (`w5-sharedframe-nested` x2); the `r_urt_rev1`
comment-text `pub mod` false positive. Real line-start markers in
tracked .rs/.md at tip: zero.

**n-AM16-3 (n)** -- integrator-owned literal-census drift, healed
in-lane under the briefed EXTRA TASK: the window's merges shifted every
unsafe-site line number the `r_rev_w16_unsafe_docs` census pins bind.
Live re-derivation with each pin's own counting method: `unsafe {}`
blocks 588 (pinned 578), `unsafe fn` 72 (pinned 71), census total 691
(pinned 680), marker count 585 (pinned 586 -- one marker line removed),
lane coverage 480 + pre 107 + header 15 (pinned 567 + 21 + 15 -- 86
lane markers' lines shifted off their lane-diff coordinates onto
pre-existing, plus one marker line removed), sweep needles
(72, 588, 1) = 661 (pinned (71, 578, 1) = 645), vmxrun head sites 37
(pinned 28). Every re-aimed literal carries a `Re-aim (audit-merge-16)`
comment (7 sites in the pin file). The companion staleness: 153
`file:line` inventory cells in `docs/tracku/W16_UNSAFE_DOCS.md` no
longer named their recorded site -- remapped 1:1 order-preservingly to
the live sites of the recorded kind (vmx.rs 78, vm.rs 37, vmxrun.rs 23,
cap/space.rs 15); zero collapses, zero MOVED rows (every recorded site
still exists at tip), 680 unique cells preserved, all 45 DEFERRED
targets still markerless. The 5 drifted pins + `doc_inventory_structure`
+ `deferred_rows_markerless` are green on this branch. Sibling-census
literals that literal-drift under this lane (TRACK-U rows 641 -> 642
with this row; users census 117 -> 118 as this pin joins the
central-table users) are integrator-owned expected-red -- carried, not
chase-healed, per convention.

**n-AM16-4 (n)** -- inherited quirks carried, not introduced: the
unsorted MODS/ROWS pairs at early list positions (every window insert
verified in sorted position), the inherited ROWS duplicate pair, the
`r_urt_rev1` comment-text decl false positive, and the
`recount:kernel_loc` frozen-cell drift class (per-lane frozen basis --
the w16/w17 lanes' kernel/src growth lands on the frozen cell; arm
singleton and provenance intact).

## TRACK-U row census walk

`448dd1d83` 634 -> `e020e3c61` 635 (+1 rev-w16-intx-isr row) ->
`1a677f581` 634 (merge-15's F-AM15-1 heal removes the 2 dup surplus +
adds its own row) -> `5f96abb74` 635 -> `d3572da25` 636 ->
`633a92069` 637 -> `f31191a52` 638 -> `6a44692ff` 639 ->
`db3121b0e` 640 -> `810017c3d` 641 -> **642 with this lane's row**.
Every step union-correct: zero missing, zero surplus at every merge.

## Verdict -- 0c/0M/0m/4n

All nine merges are faithful end to end: zero file drops, zero dropped
TRACK-U rows / lib.rs decls / MODS/ROWS admits / .gitignore lines at
any merge (multiset subtraction vs both parents on every contested
file); zero resolve-to-one-side resolutions (all 25 contested files are
true unions); zero committed conflict markers; END decls and END rows
append chronologically; audit-merge-15's F-AM15-1/2 heals propagate
exactly at `1a677f58`; the `633a92069` semantic union preserves both
parents' interrupt-delivery semantics with the one documented in-merge
pin re-aim (n-AM16-1, sanctioned class). The only heals committed by
this lane are the briefed census re-derivations (n-AM16-3) --
comment/literal/doc-cell edits only, zero mechanism changes, zero
production-code edits. `kernel/tests/r01a-host` compiles at tip and at
every window commit.
