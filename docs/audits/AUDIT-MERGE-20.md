# AUDIT-MERGE-20 -- first-parent merge-fidelity audit, `013e2f52d..e1ea4a785`

Lane `audit/merge-20`, auditing `origin/wave1/integration` first-parent
window `013e2f52d..e1ea4a785` -- the integrator window since
audit-merge-19's coverage tip: 8 merges + 3 non-merge first-parent
commits. The window's shape: `e60751a5f` (rev/w18-syscall-census lane
head) fuses the prior window's tip `013e2f52d` (the corr-deep-audit
self-fusion chain) in at `4c61ded75` -- re-chaining `e742c2b14` +
`013e2f52d` into second-parent ancestry (n-AM19-4 class recurrence);
then the audit-merge-19 landing `435b32a2d`, the w19-vm-reset-op chain
(impl `54bb5e0fd` + gated merge-bake `50da743d9` + corr-syscall
`6298e8648` interleaved + rev `0a0d381f1` + corr `e1ea4a785`), the
w19-reset-trampoline chain (impl `6d26ad891` + rev `26dd4ef91`), and
one integrator heal `e40ae808f` for the union's duplicate-decl
emissions.

Scope: READ-ONLY -- this document, `r_audit_merge20.rs`, the TRACK-U
END row, lib.rs admits, and `heal (audit-20)`-marked restorations of
union-dropped comment/blank lines only.

## Method

1. **Added-line survival** -- for every contested file at every merge,
   multiset-subtraction against BOTH parents: `cnt_R(L)` must sit in
   `[cnt_B + a1 + a2 - d1 - d2, cnt_B + a1 + a2]` for every line L.
   Lower-bound violation = a surviving-side line dropped; upper-bound
   violation = a surplus/fabricated line.
2. **Resolve-to-one-side census** -- zero at every merge; every
   contested hunk resolved as a union or a real edit, never a blind
   take-ours/take-theirs of the whole file.
3. **File-drop census** -- zero across all 8 merges (no file changed
   by either parent vanished from the result).
4. **Uncontested fidelity** -- every file changed on only one side is
   byte-identical to that side at the merge result.
5. **Union completeness** -- every TRACK-U row label, lib.rs `pub mod`
   decl, MODS/ROWS member, and .gitignore negation lands exactly once.
6. **Committed conflict-marker scan** -- line-start
   `^(<{7}|>{7}|\|{7})|^={7}$` over every merge result and at tip;
   the ABI-FREEZE pinned `||||||| ee1cbf3a` and `=`-banner sidecar/log
   files are the sanctioned screened classes (n-AM19-3).
7. **Semantic-union verification** -- contested production files
   (vmxrun.rs/vm.rs/linux_leg.rs at `54bb5e0fd`, linux_leg.rs at
   `6298e8648` + `6d26ad891`) verified for both-sides-live at tip.
8. **Re-derivation** -- the merge-bake `50da743d9` (S13 merge record
   + gated `--amend` manifest regen) re-derived against the fused
   dispatch text; heal-mark censuses re-derived at tip.
9. **Census-arm dedup** -- `"init/src/loader.rs" =>` arm singleton at
   tip and live-honest (`expected_count == wc -l`).
10. **Ledger-row census** -- TRACK-U `| `-row count walks 663 at
    `013e2f52d` -> 671 at `e1ea4a785` (+8 lane rows); 672 with this
    lane's own END row.
11. **Review/audit-leg zero-production-byte check** -- the rev lane
    heads (`e60751a5f`, `fb8716aa7`, `402e921fc`), the audit lane head
    (`edf9de920`), and the integrator heal (`e40ae808f`) touch only
    review/audit surface; the corr lane heads' production deltas are
    their findings-closure scope.
12. **Surplus-line scan** -- no line in any merge result absent from
    both parents.

## Per-merge table -- full window (deep-verified)

```
| merge | P1 | P2 | B | n1 | n2 | cont | rtp | drops | verdict/subject |
|-------|----|----|---|----|----|------|-----|-------|------------------|
| 4c61ded7 | e60751a5 | 013e2f52 | 4652a170 | 6 | 10 | 3 | 0 | 0 | rev/w18-syscall-census self-fusion landing -- lane fused corr-deep-audit tip in; unions complete on .gitignore/TRACK-U/lib.rs; 1 blank separator union-dropped (n-AM20-1a, healed); re-chains e742c2b14+013e2f52d to 2nd-parent (n-AM20-3); +1 END row 664 |
| 435b32a2 | 4c61ded7 | edf9de92 | 013e2f52 | 6 | 5 | 2 | 0 | 0 | audit/merge-19 -- TRACK-U + lib.rs unions complete; union emitted a duplicate `pub mod r_w18_syscall_census;` (P2's deletion of the bare decl not honored; m-AM20-1, healed in-window); +1 END row 665 |
| 54bb5e0f | 435b32a2 | 13b421ac | adb70063 | 22 | 19 | 6 | 0 | 0 | feat/w19-vm-reset-op -- unions complete on all six contested files incl. the vmxrun/vm.rs/linux_leg semantic union (verified below); union emitted a stray `pub mod r_rev_w17_userspace_bind;` copy (m-AM20-2) + 6 END-decl template lines dropped (n-AM20-1b, healed); +1 END row 666 |
| 6298e864 | 50da743d | 63482119 | 435b32a2 | 19 | 11 | 4 | 0 | 0 | corr/w18-syscall-census -- unions complete incl. linux_leg; adopted P2's w18-dedup but RESURRECTED the ubind stray (P2 deletion dropped again; m-AM20-2); zero committed base-marker orphans; +1 END row 667 |
| 6d26ad89 | 6298e864 | 61aa6405 | adb70063 | 40 | 9 | 4 | 0 | 0 | feat/w19-reset-trampoline -- unions complete incl. linux_leg (W19Walk machinery lands); END-decl opener dropped on the lane's own block (n-AM20-1c, healed); +1 END row 668 |
| 0a0d381f | e40ae808 | fb8716aa | 50da743d | 16 | 6 | 3 | 0 | 0 | rev/w19-vm-reset-op -- unions complete; review-leg zero production bytes; +1 END row 669 |
| 26dd4ef9 | 0a0d381f | 402e921f | 6d26ad89 | 6 | 6 | 3 | 0 | 0 | rev/w19-reset-trampoline -- unions complete; review-leg zero production bytes; +1 END row 670 |
| e1ea4a78 | 26dd4ef9 | eddbd013 | 0a0d381f | 6 | 8 | 2 | 0 | 0 | corr/w19-vm-reset-op -- TRACK-U + lib.rs unions complete except 3 END-decl lines dropped (sidecar line + comment pair; n-AM20-1d, healed); +1 END row 671 |
```

Non-merge commits on the window's integration line:

- `e60751a5f` (rev/w18-syscall-census lane head, before `4c61ded75`)
  -- review-surface files only (.gitignore, TRACK-U,
  REVIEW-W18-SYSCALL-CENSUS.md, sidecar, lib.rs, rev pin); zero
  production bytes. Honest.
- `50da743d9` (gated merge-bake, between `54bb5e0fd` and
  `6298e8648`) -- conformance/abi-freeze-1.0.manifest.txt regenerated
  via the gated `--amend` path + the S13 `merge-w19-vm-reset-op`
  record row. The regenerated `body SYS_IRQ_CONTROL` sha re-derives
  byte-honest against the fused mod.rs (re-derived in a `50da743d9`
  worktree: `14ca72e3151ad241` == committed); the record's mechanism
  prose is false -- m-AM20-3.
- `e40ae808f` (integrator heal, between `6298e8648`'s fallout and
  `0a0d381f1`) -- lib.rs-only diff removing the stray
  `pub mod r_rev_w17_userspace_bind;` the union emitted at
  `54bb5e0fd`. Verified honest: single-file pair, compile-breaker
  gone.

### Contested files -- manual verification

- **TRACK-U-NATIVE-USERLAND.md** (contested at all 8 merges) --
  label census vs both parents: zero missing, zero surplus at every
  merge. END rows append chronologically at tip: ...,
  w18-syscall-census-rev (1051), audit-merge-19 (1052),
  w19-vm-reset-op (1053), corr-w18-syscall-census (1054),
  w19-reset-trampoline (1055), w19-vm-reset-op-rev (1056),
  w19-reset-trampoline-rev (1057), corr-w19-vm-reset-op (1058) --
  merge order, exactly once each.
- **kernel/tests/r01a-host/src/lib.rs** (contested at all 8 merges)
  -- MODS/ROWS inserts union-faithful; END-decl junctions
  union-complete and chronological at tip EXCEPT the two duplicate
  decl emissions (m-AM20-1/m-AM20-2, both in-window healed) and the
  END-decl comment-template drops (n-AM20-1, healed this lane).
- **.gitignore** (contested at 7 merges -- all but e1ea4a785) --
  every parent negation present exactly once at every result; the
  marker-introduction class (c-AM17-1/c-AM18-1) did not recur.
- **vmm_smoke/src/linux_leg.rs** (contested at `54bb5e0fd`,
  `6298e8648`, `6d26ad891`) -- true unions each time; w17r
  drain/commit machinery + w18 census (corr-healed first_ret/nr_err
  errno-band arm) + W19Walk trampoline walk + `W17R_MAX_RESETS`/`w17r`
  commit path all coexist at tip, later corr-layered
  (`W17R_MAX_RESET_DEFERS`) at e1ea4a785 as a P2-side admit.
- **kernel/src/arch/x86_64/vmxrun.rs + kernel/src/vm.rs** (contested
  only at `54bb5e0fd`) -- the corr-deep-audit sites (rotate block,
  insert-front x4, drop-census x7, demote-ordinal x2) AND the w19
  reset machinery (`reset_entry_surface`, `reset_delivery_epoch`,
  `boot_generation`, `VmResetCensus`) both live at tip.
- **kernel/src/syscall/mod.rs** -- NOT contested at any window merge:
  `54bb5e0fd` adopted it byte-identical to P2 (the w19 lane's fused
  dispatch incl. the SYS_VM_RESET arm + the SYS_IRQ_CONTROL
  serial_println! reflow); later merges left it alone. This is the
  honest basis of the merge-bake -- see m-AM20-3.
- **kernel/logs + docs/** (side-only across the window) --
  byte-identical to the changing side everywhere.

### The duplicate END-decl emissions (m-AM20-1, m-AM20-2)

Two new instances of the union-emission class surfaced this window --
the multiset bounds cannot flag them because each dup sits inside the
`[lower, upper]` envelope (a P2-side deletion silently un-honored):

- `435b32a2d` (audit/merge-19): P1's bare `pub mod
  r_w18_syscall_census;` survived at upper bound alongside P2's
  `heal (audit-19)`-marked copy -- P2's deletion of the bare decl was
  not honored; result has the decl twice (E0428). Healed in-window:
  the corr-w18-syscall-census lane deduped it, `6298e8648` adopted
  P2's clean side, and the rev-w19-vm-reset-op lane re-marked the
  surviving decl `heal (rev-w19-vm-reset-op): duplicate END decl
  unioned at 435b32a2d -- comment pair rejoined, surplus decl
  removed`.
- `54bb5e0fd` (feat/w19-vm-reset-op): the union re-emitted P2's
  lane-context copy of `pub mod r_rev_w17_userspace_bind;` at the END
  junction while P1's heal-marked copy also survived -- second E0428.
  The corr-w18 lane had already deduped it on its branch (63482119a
  carries exactly one), but `6298e8648` dropped that deletion too --
  stray resurrected until integrator heal `e40ae808f` (lib.rs-only
  diff) removed it. Named F-W19VMR-REV-4 (m, integrator-window) by
  the rev lane.

E0428 compile window on integration tips: `435b32a2d..e40ae808f`
(the w18 dup closed at `6298e8648`; the ubind stray until
`e40ae808f`).

### The merge-bake at `50da743d9` (m-AM20-3)

The lane's pre-merge bake could not see the fused dispatch, so the
integrator regenerated the manifest under a gated `--amend` and
recorded `merge-w19-vm-reset-op` in S13. Re-derived in a `50da743d9`
worktree with `tools/freeze_manifest.py`: `body SYS_IRQ_CONTROL
sha256:14ca72e3151ad241`, `body SYS_VM_RESET sha256:44fdbcfe1d58597f`,
`arms = 92`, `members = 94`, `match-sites = 1` -- every committed
figure byte-honest against the fused mod.rs, and all still live at
tip.

The S13 row's mechanism prose is FALSE: it claims "the union's
VmmError additions (VmBusy, VmGenerationExhausted) land inside the
extracted IRQ_CONTROL arm-body region". The arm-body diff
`435b32a2d -> 54bb5e0fd` is exactly the lane-side `serial_println!`
reflow (multi-line to single-line call) plus the adjoined
SYS_VM_RESET arm; zero `VmmError`/`VmBusy`/`VmGenerationExhausted`
tokens exist inside the extracted IRQ_CONTROL arm body (those
variants live in kernel/src/cap/space.rs/vm.rs door internals). The
sha drift came from the lane's own P2-side edit adopted verbatim by
a side-only resolution -- not from union fusion inside the arm.

## Findings

- **m-AM20-1 (m)** -- union duplicate emission at `435b32a2d`:
  `pub mod r_w18_syscall_census;` emitted twice (P1 bare copy + P2
  heal-marked copy); P2's decl deletion un-honored. E0428 on
  integration tips until `6298e8648` adopted the corr lane's dedup.
  In-window healed; recorded for the union-resolver defect class.
- **m-AM20-2 (m)** -- union stray emission at `54bb5e0fd` +
  resurrection at `6298e8648`: `pub mod r_rev_w17_userspace_bind;`
  lane-context copy re-emitted at the END junction, then the corr
  lane's own dedup dropped by the next union; E0428 until integrator
  heal `e40ae808f`. In-window healed.
- **m-AM20-3 (m)** -- `50da743d9` S13 `merge-w19-vm-reset-op` record
  mis-attributes the `body SYS_IRQ_CONTROL` drift mechanism to
  "the union's VmmError additions"; the true delta is the w19 lane's
  `serial_println!` reflow adopted byte-identical as a side-only
  file. Regenerated manifest data itself re-derives honest.
- **n-AM20-1 (n)** -- n-AM19-1 class recurrence: 11 `//`-comment/blank
  template lines union-dropped across 4 merges on 6 decl blocks
  (4c61ded75: separator after r_w18_syscall_census; 54bb5e0fd:
  template pair on r_corr_deep_audit + on r_audit_merge19 + separator
  after r_rev_w18_syscall_census + separator after r_audit_merge19;
  6d26ad891: opener on r_w19_reset_trampoline; e1ea4a785: `// sidecar`
  line + comment pair on r_corr_w19_vm_reset_op). All restored
  verbatim at parent positions this lane; `heal (audit-20)` x6
  decl-line marks.
- **n-AM20-2 (n)** -- integrator-owned census drift, classified not
  chased: `heal (audit-19)` mark census 7 -> 6 at tip (the rev lane's
  re-mark on the w18 decl re-attributed one); audit-merge-19's
  healed-state pin accordingly expected-red at tip. TRACK-U `| ` rows
  663 -> 671 (+8 lane rows), MODS 610 -> 618, ROWS 616 -> 624,
  users 120 -> 121 (the joiner is `r_audit_merge19.rs` itself).
- **n-AM20-3 (n)** -- n-AM19-4 class recurrence: `4c61ded75` re-chains
  the window-start segment (`e742c2b14` + `013e2f52d`, the
  corr-deep-audit self-fusion landing) into second-parent ancestry of
  the tip. Content-preserving; zero loss -- the segment's own content
  was verified under audit-merge-19.
- Marker scan: ZERO committed conflict markers at all 8 merge
  results and at tip; specifically, no `|||||||` base-marker orphans
  survived committed at `6298e8648` (the diff3-orphan class did not
  recur). Tip sweep: only sanctioned screened files
  (docs/ring0/ABI-FREEZE-1.0.md's pinned `||||||| ee1cbf3a`,
  kernel/docs/hardening/logs/{exit1-repro,gate-runs}.log `=======`
  banners).

## Census recounts at tip (`e1ea4a785`)

- TRACK-U `| ` rows: 671 (663 at window bound + 8 lanes).
- lib.rs MODS members: 618 (610 + 8); ROWS members: 624 (616 + 8).
- `pub mod` decls: 889; per-name singletons everywhere (dup emissions
  all healed in-window).
- Central-table users: 121 (only `r_audit_merge19.rs` joined the
  census this window).
- Loader census arm: singleton, live-honest; init/src total 7_060
  unchanged; disjunct census 38; terminator census 59.
- `.gitignore` negations: one per claiming lane (6 of this window's
  lanes claim one; audit-merge-19 and corr-w19-vm-reset-op claim
  none, consistent with their rows).

## Verdict

**0c/0M/3m/3n.** Every contested resolution is a union; zero dropped
TRACK-U rows, MODS/ROWS admits, or .gitignore negations; zero surplus
lines; zero committed conflict markers. The window's real defects are
two union duplicate-decl emissions (E0428 until in-window heals), one
false mechanism claim in a committed freeze record (data honest,
prose wrong), and the continuing END-decl template-drop class (11
lines healed here as `heal (audit-20)`).
