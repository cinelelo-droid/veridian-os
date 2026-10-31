# AUDIT-MERGE-22 -- first-parent merge-fidelity audit, `2b1cc2e03..d4e33ac60`

Lane `audit/merge-22`, auditing `origin/wave1/integration` first-parent
window `2b1cc2e03..d4e33ac60` -- the integrator window since
audit-merge-21's coverage tip: 9 merges + 2 lane-internal union
resolver runs (`a8da8c34c` inside feat/w20-shell-interact,
`7e3628e04` inside rev/w20-pdptr-shadow). The window's shape: the
corr-w19-second-boot END-admit union `75c67cb3` opens the window --
the lane branched pre-audit-merge-21 (merge-base `3f32e35fa`) and the
union kept the P1-carried audit-21 heals anyway; then the
w20-net-traffic union `d3749bbe9` (the window's heaviest junction --
the only merge contesting `vmm_smoke/src/linux_leg.rs`), the
rev-w20-net-traffic landing `97a1853a9` (B==P1 P2-contains-P1), the
w20-shell-interact landing `94ccdf77c` (B==P1 over lane head
`a8da8c34c` -- itself a union fusion), the corr-w20-net-traffic
END-admit union `291acd510`, the w20-pdptr-shadow landing `53fe01341`
(B==P1), the rev-w20-shell-interact END-admit union `7e345cc36` (the
F3-correction leg), the rev-w20-pdptr-shadow landing `0cec8e385`
(B==P1 over lane head `03dbfd7c9` -- itself carrying fusion
`7e3628e04`), and the corr-w20-shell-interact END-admit union
`d4e33ac60` closing the window.

Scope: READ-ONLY -- this document, `docs/tracku/AUDIT_MERGE_22.md`,
`r_audit_merge22.rs`, the TRACK-U END row, lib.rs admits, the
`.gitignore` negation, and `heal (audit-22)`-marked restorations of
union-dropped comment lines only. Zero kernel/src, shared/, init/,
vmm_smoke/, tools/ bytes (the loader census-arm re-aim lives in
lib.rs, not loader.rs itself).

## Method

1. **Added-line survival** -- for every contested file at every merge,
   multiset-subtraction against BOTH parents: `cnt_R(L)` must sit in
   `[cnt_B + a1 + a2 - d1 - d2, cnt_B + a1 + a2]` for every line L.
   Lower-bound violation = a surviving-side line dropped; upper-bound
   violation = a surplus/fabricated line.
2. **Resolve-to-one-side census** -- zero at every merge; every
   contested hunk resolved as a union or a real edit, never a blind
   take-ours/take-theirs of the whole file.
3. **File-drop census** -- zero across all 9 merges (no file changed
   by either parent vanished from the result).
4. **Uncontested fidelity** -- every file changed on only one side is
   byte-identical to that side at the merge result; all four B==P1
   landings are tree-identical to their lane heads (P2-contains-P1
   unions, zero edits needed).
5. **Union completeness** -- every TRACK-U row label, lib.rs `pub mod`
   decl, MODS/ROWS member, and .gitignore negation lands exactly once.
6. **Committed conflict-marker scan** -- line-start
   `^(<{7}|>{7}|\|{7})|^={7}$` over every merge result and at tip;
   the ABI-FREEZE pinned base-marker line, carrier-log `=`-banners,
   fuzz-corpus members, and sidecar-grammar files are the sanctioned
   screened classes (n-AM19-3) -- the same 51-file set at every
   junction, zero new.
7. **Semantic-union verification** -- the window's sole contested
   production file (linux_leg.rs at `d3749bbe9`) verified for
   both-sides-live at tip (w19 rng/census machinery + the w20
   staged-input feed); loader.rs's stage_span union claim and the
   vmxrun pdptr census verified live.
8. **Re-derivation** -- the `stage_span` 4001 -> 4002 union re-aim
   (declared demand 114 = 97 PT_LOAD + 16 stack + 1 DDENV)
   re-measured this lane off a built release ELF; the `rngprobe`
   CMDLINE drop checked against the committed carrier log; the
   rev-shell F3-correction citations byte-exact against committed
   artifacts; every authored re-aim marker counted.
9. **Census-arm dedup** -- every `"<path>" =>` arm in the
   expected_count table recounted at tip: one stale
   (`init/src/loader.rs` 4_984 vs live 4_993 -- n-AM22-4, re-aimed
   live-honest this lane); the loader arm itself is singleton.
10. **Ledger-row census** -- TRACK-U `| `-row count walks 687 at
    `2b1cc2e03` -> 696 at `d4e33ac60` (+9 lane rows, each exactly
    once); 697 with this lane's own END row.
11. **Audit-21 heal-persistence check** -- the m-AM21-1 mechanisms
    (the restored trio on r_corr_w19_vm_reset_op + the relocated
    `heal (merge-w19-net-traffic)` annotation under
    `pub mod r_audit_merge19;`) and all 17 `heal (audit-21)`-restored
    `//` lines re-verified at tip.
12. **Surplus-line scan** -- every merge-result line absent from both
    parents reviewed for honesty: all flagged lines are authored
    lane/integrator text (re-aim provenance comments, END-decl
    templates, heal annotations) -- zero fabricated bytes. Row-content
    edits by corr lanes (the w19-second-boot/w19-rng-bind/w20-net-
    traffic END-row re-aims) verified as sanctioned row updates, not
    drops.

## Per-merge table -- full window (deep-verified)

```
| merge | P1 | P2 | B | n1 | n2 | cont | rtp | drops | verdict/subject |
|-------|----|----|---|----|----|------|-----|-------|------------------|
| 75c67cb3 | 2b1cc2e03 | f1a708b2d | 3f32e35fa | 2 | 4 | 3 | 0 | 1 | corr/w19-second-boot -- END-admit union; lane branched pre-audit-21 (B 3f32e35fa) yet union kept P1's healed decls; 1 decl-template // line dropped on own landing decl (n-AM22-1a, healed); +1 END row 688 |
| d3749bbe | 75c67cb33 | 6e2ace3c5 | f9578c0e2 | 14 | 1 | 4 | 0 | 6 | feat/w20-net-traffic -- END-admit union, heaviest junction (linux_leg contested: w19 rng/census machinery + w20 net machinery both live); 6 decl-template // lines dropped on 3 blocks (n-AM22-1b, healed); +1 END row 689 |
| 97a1853a | d3749bbe9 | 2ad132c8b | d3749bbe9 | 0 | 1 | 0 | 0 | 0 | rev/w20-net-traffic -- B==P1 P2-contains-P1 landing; tree-identical to lane head; +1 END row 690 |
| 94ccdf77 | 97a1853a9 | a8da8c34c | 97a1853a9 | 0 | 2 | 0 | 0 | 0 | feat/w20-shell-interact -- B==P1 P2-contains-P1 landing over lane head a8da8c34c (itself a union fusion of 97a1853a9 -- n-AM22-2/-3); +1 END row 691; +5 loader lines without a cell re-aim (n-AM22-4 attribution start, re-aimed) |
| 291acd51 | 94ccdf77c | 061db0eae | 97a1853a9 | 3 | 2 | 3 | 0 | 0 | corr/w20-net-traffic -- END-admit union; union complete, zero drops; +1 END row 692 |
| 53fe0134 | 291acd510 | 8dad0b3d7 | 291acd510 | 0 | 1 | 0 | 0 | 0 | feat/w20-pdptr-shadow -- B==P1 P2-contains-P1 landing; +1 END row 693; +4 loader lines without a cell re-aim (n-AM22-4, re-aimed) |
| 7e345cc3 | 53fe01341 | a206ed05a | 291acd510 | 2 | 1 | 3 | 0 | 1 | rev/w20-shell-interact -- END-admit union carrying the F3-correction leg; union complete; 1 decl-template // line dropped (n-AM22-1c, healed); +1 END row 694 |
| 0cec8e38 | 7e345cc36 | 03dbfd7c9 | 7e345cc36 | 0 | 3 | 0 | 0 | 0 | rev/w20-pdptr-shadow -- B==P1 P2-contains-P1 landing over lane head 03dbfd7c9 (carries fusion 7e3628e04 -- clean); +1 END row 695 |
| d4e33ac6 | 0cec8e385 | c5ecdf029 | 7e345cc36 | 4 | 2 | 3 | 0 | 1 | corr/w20-shell-interact -- END-admit union closing the window; union complete; 1 decl-template // line dropped (n-AM22-1d, healed); +1 END row 696 |
```

Lane-internal union resolver runs (second-parent-internal, not
first-parent merges): `a8da8c34c` inside feat/w20-shell-interact
(fused `97a1853a9` into the lane -- dropped the lane's own 16-line
decl-description head on `r_w20_shell_interact`, n-AM22-2, closed by
the rev lane's re-author; lane-anchored the w20-shell-interact END
row, n-AM22-3) and `7e3628e04` inside rev/w20-pdptr-shadow (fused
`7e345cc36` into the lane -- clean, zero drops).

## Contested-file manual verification

16 contested-file instances across the 5 union merges (13 on the
bookkeeping trio `.gitignore`/`TRACK-U-NATIVE-USERLAND.md`/`lib.rs`,
1 on `vmm_smoke/src/linux_leg.rs` at `d3749bbe9`):

- `d3749bbe9` linux_leg.rs -- union keeps both sides live: P1's w19
  machinery (`W15NetCensus`, `w15_io_class`, `W13_CFG` rng device
  const, `w20_script` feed, `rdai_armed`/`queue_staged` gating,
  `plan.ram_size` emit_all sites) and P2's w20-net-traffic census
  param (`net_cen`) all present at the merge result and at tip. The
  `rngprobe` flag is absent from the committed CMDLINE and from the
  committed w20 carrier log -- honest re-aim, provenance comment
  carried in-file.
- `.gitignore` at the five union merges -- every window-lane
  negation lands exactly once; no dup, no drop.
- `TRACK-U-NATIVE-USERLAND.md` at the five union merges -- the nine
  window END rows each land exactly once (+9 rows 687 -> 696); row
  ORDER is lane-anchored (the w20-shell-interact row at line 1075
  precedes the corr-w19-second-boot/w20-net-traffic rows appended at
  its own lane's earlier fusion point -- n-AM22-3, positional union
  artifact, not a drop or re-dup).
- `kernel/tests/r01a-host/src/lib.rs` at the five union merges --
  MODS/ROWS admits singleton; END decls land in merge order at tip;
  the `//`-template drops enumerated in n-AM22-1 (9 lines / 6
  blocks / 4 merges) are the window's only decl-side casualties --
  all restored verbatim at parent positions this lane.

## Findings

- **n-AM22-1 (n, healed)** -- the END-decl comment-template drop
  class recurred: 9 `//` lines across 4 merges on 6 decl blocks.
  `75c67cb3` dropped the `// Decl at END` opener on the
  corr-w19-second-boot landing decl itself; `d3749bbe9` dropped the
  `// Decl at END` openers on r_audit_merge21 and
  r_corr_w19_probe_wedge, the `// corrective leg closing all five
  findings of` mid-sentence cuts on r_corr_w19_probe_wedge and
  r_corr_w19_second_boot, and the `// this lane's END decl */`
  closers on r_corr_w19_second_boot and r_rev_w19_second_boot;
  `7e345cc36` dropped the closer on r_rev_w20_shell_interact;
  `d4e33ac60` dropped the closer on r_corr_w20_shell_interact. All
  restored verbatim at their parent positions at tip; `heal
  (audit-22)` marks x6 on the decl lines. Same mechanism as
  n-AM21-1/n-AM20/n-AM19: the union resolver drops sibling-decl
  comment/template lines.
- **n-AM22-2 (n, closed)** -- lane-internal fusion `a8da8c34c`
  (feat/w20-shell-interact fusing `97a1853a9` into itself)
  union-dropped the lane's OWN authored 16-line decl-description
  head on `r_w20_shell_interact` (a mid-sentence cut). Not a live
  defect: rev-w20-shell-interact re-authored the block head during
  its F3-correction leg (`evidenced guest-side (pid1 comm "sh"...)`
  + `(console-open gap) verbatim` form), so the tip block is
  complete and correctly scoped to the corrected claims. The drop
  is recorded for the resolver-defect census; no heal needed.
- **n-AM22-3 (n)** -- TRACK-U END-row chronology is lane-anchored,
  not merge order: the w20-shell-interact row (committed at its
  lane head `a8da8c34c`, line 1075) precedes the rows of earlier-
  landing merges (corr-w19-second-boot, w20-net-traffic,
  w20-net-traffic-rev). Positional union artifact of the
  lane-internal fusion; every row singleton; decl order unaffected.
- **n-AM22-4 (n, healed)** -- census-arm drift recurred: two window
  lanes unioned stage_span re-aim provenance into loader.rs without
  re-aiming the loader census cell (+5 at `94ccdf77c`, +4 at
  `53fe01341`), leaving `"init/src/loader.rs" => 4_984` nine lines
  behind live 4_993 at tip. Same class as n-AM21-4 -- lane-side
  bookkeeping the unions carried, not a union defect. Re-aimed `=>
  4_993` this lane with `Re-aim (audit-merge-22)` provenance.
- **n-AM22-5 (n)** -- inherited pre-window dup sets carried
  unchanged (TRACK-U labels x8 x2, `pub mod r_urt_rev1` x2, ROWS
  members x3 x2 -- all present at `2b1cc2e03`; screened, not
  healed) + authored template variants: three window lanes authored
  the single-line `/* Re-aim (<lane>): this lane's END decl */`
  decl form (r_w20_net_traffic, r_rev_w20_net_traffic,
  r_corr_w20_net_traffic) instead of the comment-template block --
  authored shape, not a union drop.

No `defect_*` pins authored: every actionable finding is healed or
closed at tip; the remaining items are notes-class bookkeeping and
pre-window inheritance, matching prior audit convention.

## Verified claims (spot-checked re-derivations)

- Audit-21 heal persistence: the m-AM21-1 mechanisms are intact at
  tip -- the restored trio on r_corr_w19_vm_reset_op (both
  `heal (audit-20)` + `heal (audit-21)` marks on the decl line) and
  the relocated `heal (merge-w19-net-traffic)` annotation under
  `pub mod r_audit_merge19;` (decl singleton at tip). All 17
  audit-21-restored `//` lines still present; `heal (audit-21)`
  mark census = 8.
- `stage_span` 4001 -> 4002 union arithmetic honest: re-measured
  from a release build of the union `vmm_smoke.elf` -- 97 PT_LOAD
  pages (79 + 11 + 7 segments) + 16 domain-stack pages + 1 DDENV =
  114, inside fence 4002..4096. The two-leg provenance comment
  (`Re-aim (w20-shell-interact)+(w20-pdptr-shadow)`) matches the
  lane history.
- `rngprobe` CMDLINE drop honest: zero `rngprobe` occurrences in the
  committed w20 carrier log; the in-file Re-aim comment explains
  the dmesg-replay cost with committed w19 numbers (94
  rngprobe-marked guest lines over ~187k carrier lines).
- Rev-shell F3-correction verified: W20_SHELL_INTERACT.md's cited
  line numbers are byte-exact against the committed carrier log
  (`w18 new nr=59` at line 46245 `@exit=6398`, `w18 new nr=1` at
  line 46672 `@exit=6482`), and the only run-2 observation
  (rngprobe consuming the 300s window) is explicitly marked
  `uncommitted run 2` in both the doc and the sidecar; the w19
  comparison cite (`pfprobe begin` line 247798) verified in the
  committed w19-rng-bind log.
- MODS/ROWS sorted-admission marks honest: each window entry lands
  locally sorted within its wave-group; every boundary inversion
  (w20 members before w1/w17/w18 members) pre-dates the window at
  `2b1cc2e03`.
- Merge `291acd510` is the window's clean-union reference: 3
  contested files, zero drops, zero surplus.

## Verdict

**0c/0M/0m/5n** -- fourth consecutive fully marker-free window; zero
committed conflict markers at every merge and at tip; zero file
drops; all contested resolutions true unions; the only tip-affecting
defects (9 dropped `//` template lines, stale loader census arm)
healed/re-aimed in-lane this lane.

## Sidecar

`kernel/logs/solo-integration/audit-merge-22.cmd.txt` holds the
verbatim gate tails (paired base-vs-HEAD suite run, abi-freeze,
vmm_smoke cargo check, rustfmt) and the EXPECTED-RED classification.
