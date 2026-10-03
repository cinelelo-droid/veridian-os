# AUDIT-MERGE-21 -- first-parent merge-fidelity audit, `e1ea4a785..0faa97bd7`

Lane `audit/merge-21`, auditing `origin/wave1/integration` first-parent
window `e1ea4a785..0faa97bd7` -- the integrator window since
audit-merge-20's coverage tip: 14 merges + 1 non-merge first-parent
heal. The window's shape: `179adc017` (the audit-merge-20 landing
itself, B==P2 P2-contains-union) opens the window, then the
corr-deep-audit-2 landing `1c85d13fc` (B==P2), the
corr-w19-reset-trampoline END-admit union `abca8763c`, the
w19-reset-stack-underrun landing `47bdffd4e` (B==P2 over lane head
`539789f1f`), the integrator heal `38a3dfb8b` (the w14 frozen-assert
vmm-arm literal re-aimed 8 -> 16), the w19-net-traffic END-admit union
`64bcf1513` (the window's heaviest junction), the w19-second-boot
self-fusion landing `f6dcccba1` (re-chains `13b9cdf54` into
second-parent ancestry, B==P2), the rng-bind arithmetic union
`8c47187e5`, the probe-wedge CRS union `4a02bf576`, the three
review/corrective unions `6cb0adaff` + `722bccfb3` + `904bd0ce9`,
the rev-w19-probe-wedge union `f9578c0e2`, the corr-w19-rng-bind union
`08ea6073a` (crs_window pin re-aimed), and the corr-w19-probe-wedge
landing `0faa97bd7` (B==P2) closing the window.

Scope: READ-ONLY -- this document, `docs/tracku/AUDIT_MERGE_21.md`,
`r_audit_merge21.rs`, the TRACK-U END row, lib.rs admits, the
`.gitignore` negation, and `heal (audit-21)`-marked restorations of
union-dropped comment lines only.

## Method

1. **Added-line survival** -- for every contested file at every merge,
   multiset-subtraction against BOTH parents: `cnt_R(L)` must sit in
   `[cnt_B + a1 + a2 - d1 - d2, cnt_B + a1 + a2]` for every line L.
   Lower-bound violation = a surviving-side line dropped; upper-bound
   violation = a surplus/fabricated line.
2. **Resolve-to-one-side census** -- zero at every merge; every
   contested hunk resolved as a union or a real edit, never a blind
   take-ours/take-theirs of the whole file.
3. **File-drop census** -- zero across all 14 merges (no file changed
   by either parent vanished from the result).
4. **Uncontested fidelity** -- every file changed on only one side is
   byte-identical to that side at the merge result.
5. **Union completeness** -- every TRACK-U row label, lib.rs `pub mod`
   decl, MODS/ROWS member, and .gitignore negation lands exactly once.
6. **Committed conflict-marker scan** -- line-start
   `^(<{7}|>{7}|\|{7})|^={7}$` over every merge result and at tip;
   the ABI-FREEZE pinned base-marker line and `=`-banner sidecar/log
   files are the sanctioned screened classes (n-AM19-3).
7. **Semantic-union verification** -- contested production files
   (linux_leg.rs at `abca8763c`/`64bcf1513`/`8c47187e5`/`4a02bf576`,
   acpi.rs at `4a02bf576`, loader.rs at `8c47187e5`) verified for
   both-sides-live at tip.
8. **Re-derivation** -- the integrator heal `38a3dfb8b`, the
   `merge-corr-w19-rng-bind` crs_window re-aim, the loader
   domain-stack/stage-span union arithmetic, and the `64bcf1513`
   junction annotation re-derived against merged truth; the union
   ELF's real stage demand re-measured from a built binary.
9. **Census-arm dedup** -- every `"<path>" =>` arm in the
   expected_count table recounted at tip: 38 arms, one stale
   (`init/src/loader.rs` 4_949 vs live 4_984 -- n-AM21-4, re-aimed
   live-honest this lane); the loader arm itself is singleton.
10. **Ledger-row census** -- TRACK-U `| `-row count walks 672 at
    `179adc017` -> 685 at `0faa97bd7` (+13 lane rows); 686 with this
    lane's own END row.
11. **Review/audit-leg zero-production-byte check** -- the rev lane
    landings (`6cb0adaff`, `722bccfb3`, `f9578c0e2`) and the audit
    landing (`179adc017`) carry review/audit surface only; the corr
    lanes' production deltas are their findings-closure scope.
12. **Surplus-line scan** -- every merge-result line absent from both
    parents reviewed for honesty: all flagged lines are authored
    integrator text (heal annotation, arm-cover comment, fused doc
    narrative) -- zero fabricated bytes.

## Per-merge table -- full window (deep-verified)

```
| merge | P1 | P2 | B | n1 | n2 | cont | rtp | drops | verdict/subject |
|-------|----|----|---|----|----|------|-----|-------|------------------|
| 179adc01 | e1ea4a785 | 60ff45c50 | e1ea4a785 | 0 | 5 | 0 | 0 | 0 | audit/merge-20 -- B==P2 P2-contains-union landing; union complete, zero edits; +0 rows (row already at 672) |
| 1c85d13f | 179adc017 | c9a54408f | 179adc017 | 0 | 10 | 0 | 0 | 0 | corr/deep-audit-2 -- B==P2 landing; unions complete; +1 END row 673 |
| abca8763 | 1c85d13fc | 9106b5f9c | 26dd4ef91 | 19 | 13 | 3 | 0 | 0 | corr/w19-reset-trampoline -- unions complete incl. linux_leg (wedge census + gate-verdict prints land); 7 END-decl template lines dropped on 3 blocks (n-AM21-1a, healed); +6 loader lines carried without a census-cell re-aim (n-AM21-4 attribution start, re-aimed); +1 END row 674 |
| 47bdffd4 | abca8763c | 539789f1f | abca8763c | 0 | 9 | 0 | 0 | 0 | feat/w19-reset-stack-underrun -- B==P2 landing over lane head 539789f1f; unions complete; +13 loader lines without a cell re-aim (n-AM21-4); +1 END row 675 |
| 64bcf151 | 38a3dfb8b | 802501594 | 50da743d9 | 49 | 10 | 4 | 0 | 0 | feat/w19-net-traffic -- unions complete incl. linux_leg (W15NetCensus + tx/rx frame machinery); 9 END-decl template lines dropped on 5 blocks (n-AM21-1b, healed) incl. audit-20's restored trio on r_corr_w19_vm_reset_op (m-AM21-1 pin regression mechanism one, re-greened); m-AM20-class junction on `pub mod r_audit_merge19;` resolved honestly in-commit (marked decl kept, bare dropped, annotation recorded) BUT the annotation's insertion broke the healed `tips. */`-blank-`w19-vm-reset-op` adjacency (m-AM21-1 mechanism two, relocated under the decl); surplus = annotation + 1 blank (honest content); +1 END row 676 |
| f6dcccba | 64bcf1513 | 13b9cdf54 | 64bcf1513 | 0 | 9 | 0 | 0 | 0 | feat/w19-second-boot -- B==P2 self-fusion landing; re-chains 13b9cdf54 to 2nd-parent ancestry (n-AM21-3); stage_span 3888..4001 union re-aim carried (demand 113); +10 loader lines without a cell re-aim (n-AM21-4); +1 END row 677 |
| 8c47187e | f6dcccba1 | b0f936826 | 1c85d13fc | 29 | 17 | 5 | 0 | 0 | feat/w19-rng-bind -- unions complete incl. linux_leg + loader.rs; arithmetic union verified honest: P2's solo 12-page arm + limit 3994 correctly superseded by the fused 16-page provision + 4001 (demand 113 re-measured 96+16+1); arm-cover comment authored (surplus, honest); +6 loader lines without a cell re-aim (n-AM21-4); +1 END row 678 |
| 4a02bf57 | 8c47187e5 | c2c9096fc | f6dcccba1 | 17 | 14 | 5 | 0 | 0 | feat/w19-probe-wedge -- unions complete; acpi.rs doc block rewritten for union truth (13 -> 14 lines: wedge patcher + rng template narrative; surplus authored, honest); CRS per-boot patcher machinery lands; +1 END row 679 |
| 6cb0adaf | 4a02bf576 | 90bc44a35 | 64bcf1513 | 30 | 20 | 3 | 0 | 0 | rev/w19-net-traffic -- unions complete; review-leg zero production bytes; +1 END row 680 |
| 722bccfb | 6cb0adaff | 29f518e9d | 8c47187e5 | 31 | 8 | 3 | 0 | 0 | rev/w19-rng-bind -- unions complete; review-leg zero production bytes; +1 END row 681 |
| 904bd0ce | 722bccfb3 | 5c1a441a6 | 6cb0adaff | 8 | 10 | 3 | 0 | 0 | corr/w19-net-traffic -- unions complete; +1 END row 682 |
| f9578c0e | 904bd0ce9 | 1c820f000 | 4a02bf576 | 31 | 12 | 3 | 0 | 0 | rev/w19-probe-wedge -- unions complete; review-leg zero production bytes; 1 END-decl closer line dropped (n-AM21-1c, healed); +1 END row 683 |
| 08ea6073 | f9578c0e2 | 0c3a85033 | 904bd0ce9 | 12 | 9 | 3 | 0 | 0 | corr/w19-rng-bind -- unions complete; crs_window_both_states_rederived re-aimed to the patcher literals (verified: needles live, pin green at tip); +1 END row 684 |
| 0faa97bd | 08ea6073a | f3b32365a | 08ea6073a | 0 | 12 | 0 | 0 | 0 | corr/w19-probe-wedge -- B==P2 landing; unions complete; +1 END row 685 |
```

Non-merge commits on the window's integration line:

- `38a3dfb8b` (integrator heal `merge-w19-reset-stack-underrun`,
  between `47bdffd4e` and `64bcf1513`) -- single-file pair on
  `r_w14_userfault_thread7.rs`: the frozen vmm-arm literal re-aimed
  8 -> 16 with a `Re-aim (merge-w19-reset-stack-underrun)` mark.
  Verified honest: the merged vmm arm is 16 (the
  w19-reset-stack-underrun bound); the file pair is exactly the
  pin file.
- `13b9cdf54` is not on the first-parent line -- the w19-second-boot
  lane fused wave1/integration into itself, so `f6dcccba1` lands the
  fused head and re-chains `13b9cdf54` into second-parent ancestry
  (the second self-fusion landing on record; n-AM19-4/n-AM20-3 class
  recurrence). Content-preserving either way.

### Contested files -- manual verification

- **TRACK-U-NATIVE-USERLAND.md** (contested at 9 merges) --
  label census vs both parents: zero missing, zero surplus at every
  merge. END rows append chronologically at tip: ...,
  audit-merge-20 (1059), corr-deep-audit-2 (1060),
  corr-w19-reset-trampoline (1061), w19-reset-stack-underrun (1062),
  w19-net-traffic (1063), w19-second-boot (1064), w19-rng-bind (1065),
  w19-probe-wedge (1066), w19-net-traffic-rev (1067),
  w19-rng-bind-rev (1068), corr-w19-net-traffic (1069),
  w19-probe-wedge-rev (1070), corr-w19-rng-bind (1071),
  corr-w19-probe-wedge (1072) -- merge order, exactly once each.
- **kernel/tests/r01a-host/src/lib.rs** (contested at 9 merges) --
  MODS/ROWS inserts union-faithful; END-decl junctions
  union-complete and chronological at tip EXCEPT the END-decl
  comment-template drops (n-AM21-1, healed this lane) and the
  `64bcf1513` junction hazard on `pub mod r_audit_merge19;` --
  resolved to P1's heal-marked decl with an in-commit annotation
  (honest; the union resolver's m-AM20 dup class faced off against
  P2's pre-heal bare copy and the integrator picked correctly).
- **.gitignore** (contested at 8 merges -- the five B==P2 landings
  and `abca8763c` do not contest it) --
  every parent negation present exactly once at every result; the
  marker-introduction class (c-AM17-1/c-AM18-1) did not recur.
- **vmm_smoke/src/linux_leg.rs** (contested at `abca8763c`,
  `64bcf1513`, `8c47187e5`, `4a02bf576`) -- true unions each time;
  corr-deep-audit-2 + corr-w19-reset-trampoline wedge/gate machinery
  (w19_walk/w19_walk3/w19_gate_state/w19_deliver_verdict/
  w19_wedge_census), w19-net-traffic census + datapath (W15NetCensus,
  w15_io_class, w19 tx/rx frame prints), rng-bind (W13_CFG
  RngDeviceCfg, `rngprobe` cmdline arm), and w19-second-boot
  (W19SB_SNAP_FRAMES=5) all coexist at tip; both emit_all sites pass
  `plan.ram_size`.
- **vmm_smoke/src/boot/acpi.rs** (contested at `4a02bf576`) -- the
  union of the rng-bind static window template and the probe-wedge
  per-boot `_MIN`/`_LEN` patcher lands complete; the doc block was
  rewritten for union truth (13 -> 14 authored lines, verified
  honest -- the emitted descriptor is self-consistent after
  corr-w19-probe-wedge's `_MAX` patch: `_MIN+_LEN-1 == _MAX`).
- **init/src/loader.rs** (contested at `8c47187e5`) -- arithmetic
  union verified honest: the merged vmm arm is 16 pages
  (w19-reset-stack-underrun's bound, confirmed by w19-second-boot)
  covering rng-bind's solo 12-page bound ("Its 12-page bound is
  covered by the 16-page provision above" -- authored, honest);
  stage_span 3888..4001 kept over P2's solo 3994 because the fused
  union ELF demand is 113 = 96 PT_LOAD + 16 stack + 1 DDENV
  (re-measured this lane: release build + readelf PT_LOAD census).
  The window left the loader census arm 35 lines behind live
  (`=> 4_949` vs 4_984: +6 `abca8763c`, +13 `47bdffd4e`, +10
  `f6dcccba1`, +6 `8c47187e5` -- lane-side doc/provenance growth
  the unions carried without a cell re-aim): n-AM21-4, re-aimed
  to 4_984 this lane.

## Findings

- **m-AM21-1 (m)** -- committed-pin regression at `64bcf1513`: the
  union (a) re-dropped the three comment lines audit-20 had
  restored on `r_corr_w19_vm_reset_op`'s END-decl block
  (`// sidecar` + the `Decl at END`/`this lane's END decl */` pair)
  and (b) inserted the r_audit_merge19 junction annotation between
  the healed blank separator and `// w19-vm-reset-op`, silently
  flipping `r_audit_merge20::tests::heal_n_am20_1_decl_templates_restored`
  red on tips `64bcf1513..0faa97bd7` -- the first recorded instance
  of a window merge breaking a committed green pin (the union
  resolver cannot distinguish healed lines from authored template
  lines, and an honest authored insertion breaks adjacency needles
  just like a drop). Healed this lane: lines restored verbatim +
  re-marked, annotation relocated under `pub mod r_audit_merge19;`
  (the decl it documents); the pin is green again at tip.
- **n-AM21-1 (n)** -- END-decl comment-template drop class recurred:
  17 `//`-comment lines union-dropped across 3 merges on 8 decl
  blocks (`abca8763c`: pair on r_corr_deep_audit2 + pair on
  r_audit_merge20 + sidecar+pair on r_corr_w19_reset_trampoline;
  `64bcf1513`: sidecar+pair on r_rev_w19_reset_trampoline +
  sidecar+pair on r_corr_w19_vm_reset_op + sidecar on
  r_w19_reset_stack_underrun + pin-file on r_corr_w19_reset_trampoline
  + opener on r_w19_net_traffic; `f9578c0e2`: closer on
  r_corr_w19_net_traffic). All restored verbatim at parent
  positions; `heal (audit-21)` marks x8 ride the decls.
- **n-AM21-2 (n)** -- inherited pre-window dup sets carried
  unchanged (not merge-caused, screened not healed): TRACK-U row
  labels duplicated x8 (` Step `, ` U2 `, ` U4 `, ` U5 `,
  audit-init-1, audit-shell-1, audit-vfs-1, tcb-r1-corr -- all
  present at `e1ea4a785`), `pub mod r_urt_rev1;` x2, ROWS member
  strings x3 (corr-w2-choreo-pool-headroom, rev-w5-sharedframe-nested,
  w5-sharedframe-nested). Integrator-owned census drift, classify
  not chase: rows 685 -> 686 with this lane's END row, users 122 ->
  123 with this pin, `heal (audit-20)` census 6 stays honest +
  `heal (audit-21)` x8 new.
- **n-AM21-3 (n)** -- topology notes: `f6dcccba1` self-fusion
  re-chains `13b9cdf54` into second-parent ancestry (the second
  self-fusion landing on record, content-preserving); five B==P2
  P2-contains-union landings (179adc017, 1c85d13fc, 47bdffd4e,
  f6dcccba1, 0faa97bd7 -- result tree byte-identical to the lane
  head's, verified); the `64bcf1513` decl junction carried the
  m-AM20 dup-emission hazard (P2's pre-heal bare
  `pub mod r_audit_merge19;` vs P1's heal-marked copy) and was
  resolved honestly in-commit.
- **n-AM21-4 (n)** -- census-arm drift, healed: four window lanes
  unioned loader doc/provenance growth without re-aiming the
  `init/src/loader.rs` census cell (+6 corr-w19-reset-trampoline
  at `abca8763c`, +13 w19-reset-stack-underrun at `47bdffd4e`,
  +10 w19-second-boot at `f6dcccba1`, +6 w19-rng-bind at
  `8c47187e5`), leaving the arm 35 lines behind live (4_949 vs
  4_984) at tip. Lane-side bookkeeping drift the unions carried,
  not a union defect -- `r_audit_merge20::merge_unions_verified`
  was already drift-red on its frozen row-census literal, so no
  green pin flipped. The arm's own provenance chain records the
  same no-re-aim class once before (`fuse-w15-blk-mount` healed
  w15-exception-delivery's non-re-aimed +17). Re-aimed to
  `=> 4_984` + provenance note this lane.

## Verdict

**0c/0M/1m/4n** -- third consecutive fully marker-free window. No
file drops, no dropped decls/rows/negations, no fabricated bytes,
one committed-pin regression (m, healed), one template-drop class
recurrence + census-arm drift + inherited dup sets + topology
notes (n).
No `defect_*` pins authored: every actionable finding is healed at
tip by this lane's in-lane heals.

## Sidecar / gates

Verbatim gate tails + EXPECTED-RED classification in
`kernel/logs/solo-integration/audit-merge-21.cmd.txt`.
