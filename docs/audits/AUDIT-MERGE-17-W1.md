# AUDIT-MERGE-17-W1 -- first-parent merge-fidelity audit, `810017c3d..00321abc6`

**Lane:** audit-merge-17 (wave1 line) | **Branch:** `audit/merge-17` |
**Scope:** every merge on the first-parent chain of `wave1/integration`
between the audit-merge-16-w1 endpoint `810017c3d` and the tip
`00321abc6` -- **6 merges + 1 heal commit**. The `-w1` suffix
disambiguates this lane's artifacts from any parion-line
`audit-merge-17` artifacts; sibling census re-aims bind the
`Re-aim (audit-merge-16)` / `Re-aim (merge corr-w17-producer-absence)`
marker families verified inside the window, this lane's own admits
bind `Re-aim (audit-merge-17-w1)` and this lane's heals bind
`heal (audit-17)`.

**Window-opening context.** The window opens on audit-merge-16-w1's own
endpoint `810017c3d` (the corr/w16-unsafe-docs merge); the first merge
inside is `32c9bcca8` (corr/w16-pf-delivery), which audit-16's window
predates. The pin crate compiles throughout the window.

## Method

Same machinery as AUDIT-MERGE-1..16-W1, per merge (P1 = first parent,
P2 = merged tip, B = merge-base): multiset-subtraction added-line
survival on every contested file, resolve-to-one-side census, file-drop
census, uncontested fidelity (side-only files byte-identical to the
changing side), surplus-line scan (present in result, in neither
parent), and the line-start conflict-marker scan
`^(<{7}|>{7}|\|{7})|^={7}$` (plus nested `>`-doubled forms) over every
merge result and the tip.

1. **Added-line survival** -- zero lines lost on every contested file at
   every merge in the window (TRACK-U-NATIVE-USERLAND.md,
   kernel/tests/r01a-host/src/lib.rs, .gitignore, and the 12-file
   contested set at `fb0e66dda`).
2. **Resolve-to-one-side census** -- 3 files resolved byte-identical to
   P2 at `fb0e66dda` (TRACK-U, lib.rs, REVIEW-W17-PRODUCER-ABSENCE.md)
   -- all legitimate: the corr branch had already merged the rev branch
   and `wave1/integration` into itself, so P2's text strictly contains
   P1's (REVIEW doc: P1 content is a literal prefix, corr addendum
   appended at END). 8 further files were identical on both sides (the
   rev evidence package carried through both parents). Zero at every
   other merge.
3. **File-drop census** -- zero across all 6 merges.
4. **Uncontested fidelity** -- byte-identical everywhere except one
   sanctioned in-merge re-aim: `r_w17_producer_absence.rs` at
   `fb0e66dda` (n-AM17-5).
5. **Union completeness** -- every TRACK-U row label, lib.rs
   decl/MODS/ROWS admit, and .gitignore negation from either parent
   present in the result: 0 missing at every merge. Two surplus-class
   artifacts found: the duplicated `w16-pf-delivery` row key at
   `712de5d9f` (m-AM17-2) and one blank line in lib.rs at `f86b3ae70`
   (n-AM17-3).
6. **Committed conflict-marker scan** -- one real introduction:
   `fb0e66dda` committed a live diff3 block in `.gitignore`
   (c-AM17-1). Every other merge clean at introduction and at result;
   screened classes in n-AM17-4.
7. **Semantic-union verification** -- `712de5d9f`'s kernel/src content
   lands byte-identical to the feat side (P2-only changed since B; the
   deep union fused inside the lane, not at the merge). Every named
   starvation mechanism verified live and non-dead at tip (dedicated
   section below).
8. **Re-derivation** -- every documented in-merge `Re-aim` marker
   re-derived against a live recount: the four census re-aims carried
   at `cd4ebf7d7` (TRACK-U 643, unsafe tuple 691/588, markers 585,
   corr_surface pair) and the `v >> 32` pair-shape re-aim at
   `fb0e66dda` all honest at their merge commits; the heal commit
   `00321abc6`'s window-check literal is live-honest (n-AM17-5).
9. **Census-arm dedup** -- `"init/src/loader.rs" =>` arm singleton at
   tip and live-honest; `pub mod` census +1 per merge (the inherited
   cfg-split `pub mod iommu` dup and the `r_urt_rev1` comment-text
   false positive are carried, not window-introduced).
10. **Ledger-row dedup** -- TRACK-U `| `-row census walks 641 at
    `810017c3d` -> 648 at `00321abc6` (+6 lane rows +1 duplicate key);
    healed to 647 in-lane, 648 with this lane's row. END decls and END
    rows append chronologically at every merge.
11. **Review-leg zero-production-byte check** -- both rev legs'
    own-branch deltas touch only review surfaces (pin, lib.rs, TRACK-U,
    .gitignore, docs/, kernel/logs/): zero kernel/src, shared/, init/,
    vmm_smoke/src bytes.

## Per-merge table -- full window (deep-verified)

```
| merge | P1 | P2 | B | n1 | n2 | cont | rtp | drops | verdict/subject |
|-------|----|----|---|----|----|------|-----|-------|------------------|
| 32c9bcca | 810017c3 | 6fbd9f5b | db3121b0 | 25 | 28 | 2 | 0 | 0 | corr/w16-pf-delivery -- closes F-W16PF-REV-1..7; corr doc + pin + linux_leg census edits land; TRACK-U + lib.rs unions complete; +1 END row 642 |
| cd4ebf7d | 32c9bcca | 290f4aab | 810017c3 | 28 | 11 | 2 | 0 | 0 | audit/merge-16 -- audit doc/pin/sidecar + 4 sibling census re-aims land (all re-derived honest, n-AM17-5); unions complete; +1 END row 643 |
| 712de5d9 | cd4ebf7d | 794f2801 | 633a9206 | 159 | 28 | 3 | 0 | 0 | feat/w17-inject-starvation -- the deep semantic union lands kernel/src byte-identical to P2 (union fused inside the lane); .gitignore union exact; TRACK-U union kept BOTH w16-pf-delivery row copies (m-AM17-2); +1 END row +1 dup copy = 645 |
| f86b3ae7 | 712de5d9 | b17124af | 794f2801 | 155 | 31 | 3 | 0 | 0 | rev/w17-inject-starvation -- review doc + sidecar + rev pin land; zero production bytes in leg delta; unions complete except +1 blank line in lib.rs (n-AM17-3); +1 END row 646 |
| dc5cc486 | f86b3ae7 | 1e82f48c | db3121b0 | 119 | 34 | 3 | 0 | 0 | rev/w17-producer-absence -- REVIEW doc + 5 evidence logs + cmd.txt + rev pin land; zero production bytes in leg delta; .gitignore union exact; +1 END row 647 |
| fb0e66dd | dc5cc486 | 76249ead | f86b3ae7 | 1129 | 1182 | 12 | 3P2-legit | 0 | corr/w17-producer-absence -- corr doc + pin + linux_leg RDX-pair edits land; .gitignore diff3 block committed verbatim (c-AM17-1, healed in-lane); sanctioned v>>32 re-aim on r_w17_producer_absence.rs (n-AM17-5); 8 identical-both-side files; +1 END row 648 |
```

The window's heal commit `00321abc6` (non-merge, on the first-parent
chain) re-aims the `r_w17_producer_absence.rs` window-check needle to
the corrected `v >> 32` reply-write shape -- re-derived live-honest
(linux_leg.rs:6190 carries `VCPU_REG_RDX, v >> 32`).

### Contested files -- manual verification

- **TRACK-U-NATIVE-USERLAND.md** (contested at all 6 merges) -- label
  census vs both parents: zero missing at every merge. The one surplus
  is `712de5d9f`'s duplicate-key union: P1 carried the corr-updated
  `w16-pf-delivery` row ("Four `reason=0x80000021`" bounce census)
  while P2, forked pre-corr, carried the stale "Three" copy; the union
  emitted both (rows at :1024 and :1031). Both copies ride the ledger
  to tip; healed in-lane (m-AM17-2) by deleting the stale second copy.
  END rows append chronologically at every merge (tip order: ...,
  corr-w16-unsafe-docs, w17-producer-absence, ..., corr-w16-pf-delivery,
  audit-merge-16-w1, w17-inject-starvation, w17-inject-starvation-rev,
  w17-producer-absence-rev, corr-w17-producer-absence).
- **kernel/tests/r01a-host/src/lib.rs** (contested at all 6 merges) --
  MODS/ROWS sorted inserts union-faithful; END-decl junctions
  union-complete and chronological at tip (..., r_corr_w16_pf_delivery,
  r_audit_merge16_w1, r_w17_inject_starvation, r_rev_w17_inject_starvation,
  r_rev_w17_producer_absence, r_corr_w17_producer_absence). One surplus
  blank line introduced at `f86b3ae7` (n-AM17-3). The resolve-to-P2 at
  `fb0e66dd` is the P2-contains-P1 class (n-AM17-7).
- **.gitignore** (contested at 4 merges) -- exact negation unions at
  `712de5d9f`, `f86b3ae70`, `dc5cc4861`; at `fb0e66dda` the union text
  is correct but arrives wrapped in a committed diff3 conflict block
  (c-AM17-1, healed in-lane -- the marker block replaced by the union
  minus marker framing).
- **kernel/logs/rev-w17-producer-absence/** (8 contested files at
  `fb0e66dda`) -- the REVIEW doc resolves to P2 legitimately (corr's
  addendum appended to P1's full text; zero P1 bytes lost) and the 6
  evidence logs + cmd.txt + rev pin are byte-identical under both
  parents (the identical-add class: rev landed them at `dc5cc4861`,
  corr carried the same merge).
- **vmm_smoke/src/linux_leg.rs** (only2-changed at `fb0e66dda`) --
  corr's `(VCPU_REG_RDX, v >> 32)` pair-shape reply write lands
  byte-identical to P2; verified live at tip (:6190), distinct from the
  `:4232` reset tuple.
- **kernel/tests/r01a-host/src/r_w17_producer_absence.rs** (tear at
  `fb0e66dda`) -- sanctioned in-merge re-aim, n-AM17-5.

### The starvation union at `712de5d9f` (feat/w17-inject-starvation)

The merge itself is conservative: every kernel/src file it touches was
P2-only changed since B (`633a92069`), so the union lands byte-identical
to the feat side -- the deep semantic work fused inside the lane on top
of the already-merged w16 pf-delivery x corr-nohz machinery. Fidelity is
verified by mechanism presence at tip, not diff shape:

- **Deliverability gate** (vmxrun.rs): `intst & 0b0111 == 0 &&
  regs.rflags & 0x200 != 0` -- the SDM 26.3.1.5 interruptibility
  superset (bits[2:0] applied to every event type; over-block defers a
  boundary, never loses) AND RFLAGS.IF for ext-int.
- **Halt-swallow keyed `last_exit_hlt`** (vm.rs:608 latch, set at the
  HLT-exit arm, read at vmxrun.rs:480): clears the stale block-by-STI
  shadow `vmwrite_field(0x4824, guest_intst & !0xf)` only when
  `guest_intst != u64::MAX` (the fail-closed phantom is never acted on).
- **Defer channels disjoint**: a running guest's real block re-queues to
  `staged_inject_tail` (with tail-dup dedupe + `w17 tail dup` /
  `w17 tail drop` census); a halted-or-phantom block parks in
  `staged_inject` with `staged_inject_age` bounded by
  `W17_STAGED_INJECT_MAX_PARK` then demotes to the tail (`w17 demote`)
  or drops counted (`w17 starve drop`). A vector never lives in both
  channels.
- **Pend-preservation**: the consume pass's `staged.or(pending)` no
  longer eats a latched `pending_vector` -- same-vector shadows absorb
  (`w17 pend dup`), differing vectors queue behind the staged head
  (`w17 pend queued`) or restore the latch when the tail is full
  (`w17 pend keep`). Never dropped uncounted.
- **Demote admits**: `inject_demotable` (vector < 32 over staged >= 32)
  admits the exception-class commit in BOTH inject arms (ModelOnly and
  Vmx in vm.rs) AND at the door pre-pass (space.rs:
  `inject_occupied && !inject_demotable` still refuses every other
  occupancy visibly with `InjectOccupied`); `inject_pending_demotable`
  extends the same rule to the Vm-level `pending_vector` latch.
- **Census prints** live: `w17 pend keep/queued/dup`, `w17 tail
  dup/drop`, `w17 demote`, `w17 demote drop`, `w17 starve drop`,
  `w17 phantom`, `w17 relatch`, `w16 def`, `W16_DEFERRED`.

**Both parents' mechanisms present and non-dead at tip.**

## Findings

**c-AM17-1 (c) -- committed conflict markers in .gitignore at
`fb0e66dda`.** The corr/w17-producer-absence merge committed a live
diff3 conflict block verbatim: `<<<<<<< HEAD`, the P1 rev-negation
pair, `||||||| merged common ancestors`, the nested `>>>>>>>>>
Temporary merge branch 2` marker, `=======`, the P2 rev+corr negation
pairs, and `>>>>>>> origin/corr/w17-producer-absence` (result lines
61-71). The only real marker introduction in the window; live at tip.
Zero functional effect (.gitignore negations don't gate the build) but
per the brief leaked markers are critical class. **Healed in-lane:**
the block replaced by the honest union (each negation once,
`# heal (audit-17)` marker); result byte-identical to the P2-side
union plus the heal comment.

**m-AM17-2 (m) -- duplicate `w16-pf-delivery` row key since
`712de5d9f`.** P1's corr-updated row text ("Four `reason=0x80000021`")
and P2's pre-corr stale copy ("Three") both survived the union --
every line union-faithful, but the label key emits twice (rows :1024,
:1031), keeping r_audit_merge16_w1's `merge_unions_verified` row census
red at tip. **Healed in-lane:** the stale second copy deleted; the kept
first copy is the corr-updated text, so first-occurrence pins stay
truthful. Deletion is the heal (a removed row cannot carry an inline
marker); marked in this doc, the pin, and the sidecar.

**n-AM17-3 (n) -- surplus blank line in lib.rs at `f86b3ae70`.** One
empty line present in the result and in neither parent. Whitespace
only, no semantic effect; carried (not worth a heal).

**n-AM17-4 (n) -- screened marker classes.** At tip: 1,705
line-start `|||||||`-family serial-data lines under kernel/logs (live
boot/carrier output -- the sanctioned `WARNING`-style class), the
manifest-pinned ABI-FREEZE base marker (`docs/ring0/ABI-FREEZE-1.0.md`
`||||||| ee1cbf3a`), binary hits in the fuzz corpus, and narrative
quoting in docs. Zero real markers at tip post-heal.

**n-AM17-5 (n) -- sanctioned in-merge re-aims, all re-derived honest.**
`cd4ebf7d7` carried audit-merge-16's four census re-aims (TRACK-U
`| `-rows 643, unsafe tuple 691/588, marker census 585, corr_surface
pair counts 8/8/4) -- each re-measured at `cd4ebf7d7` and honest at
that commit. `fb0e66dda` carried `Re-aim (merge
corr-w17-producer-absence)` on r_w17_producer_absence.rs
(`VCPU_REG_RDX, 0` -> `v >> 32`, matching the corrected reply-write
shape the corr lane landed in linux_leg.rs) and the follow-up heal
commit `00321abc6` re-aimed the window-check needle to the same
literal -- live-honest at tip. Documented reasons, single-file scope,
mechanisms preserved.

**n-AM17-6 (n) -- integrator-owned census drift (expected-red class).**
The unsafe-site census literals pinned by r_rev_w16_unsafe_docs (and
re-aimed by audit-16 to 588 blocks / 691 total / 585 markers at
`cd4ebf7d7`) drifted again at `712de5d9f` (the w17 kernel/src merge
added two `unsafe {}` blocks: 590/693 at tip). Integrator-owned drift,
not a merge-fidelity defect; classified per the expected-red
convention, not chased.

**n-AM17-7 (n) -- the P2-contains-the-union resolve class at
`fb0e66dda`.** 3 of 12 contested files resolved byte-identical to P2;
each verified legitimate because the corr branch carried the rev merge
and a wave1/integration merge inside itself (P2's text is a superset
of P1's: REVIEW doc prefix-contained with the addendum at END,
TRACK-U/lib.rs contain every P1 admit plus corr's own). Not a dropped
leg.

## Verdict

**1c/0M/1m/5n** -- one critical conflict-marker leak (c-AM17-1) and one
minor duplicate-admit artifact (m-AM17-2), both mechanical merge
artifacts healed in-lane with `heal (audit-17)` marks; five notes. No
dropped legs, no lost lines, no silent rewrites, and the
`712de5d9f` starvation union verified both directions at tip.

Pins: `kernel/tests/r01a-host/src/r_audit_merge17_w1.rs`. Ledger row:
TRACK-U END. Sidecar: `kernel/logs/solo-integration/audit-merge-17-w1.cmd.txt`.
