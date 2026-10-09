# w25-merge-26 -- merge-fidelity audit findings

Lane `audit-merge-26-w1` (`lane/w25-audit-merge-26`), RECORD-ONLY.
Repo `cinelelo-droid/veridian-os`, base `wave1/integration`.

## Scope

Window `b4e44487a..0e07b96d4` on `wave1/integration` -- the w25
corr-wave tail: 7 first-parent merges + 4 non-merge spine commits.

Bound disclosure: the dispatch's literal bound `a31977f03..0e07b96d4`
names the audit-ledger commit that sits mid-window (it contains only
merges #720/#722/#721). Per the audit-merge-25-w1 precedent's bound
convention the window opens on the last already-covered tip --
`b4e44487a`, audit-merge-25-w1's audited tip -- so every merge the
dispatch enumerates (plus #717/#718/#719 between the bounds) is
audited here.

## Merge-survival table

| merge | subject | parents | union verdict |
| --- | --- | --- | --- |
| `978a5a7e5` | Merge rev-w25-corr-vu (PR #717) | b4e44487a + 59dadefcf | clean -- 15 files, 0 lost/graft/drop/dup |
| `ddfba4d11` | Merge audit-merge-25-w1 (PR #718) | 978a5a7e5 + 498d91218 | clean -- 12 files; the lane's m-AM25-2 row-restore rides through the union verbatim |
| `74fc9e458` | Merge rev-w25-broker-dropbomb (PR #719) | ddfba4d11 + 173cdc4b9 | clean -- 12 files, 0 lost/graft/drop/dup |
| `a3a9b76ed` | Merge w25-audit-mega2 (PR #716) | bd49e3092 + 5596f9663 | clean -- 5 files, 0 lost/graft/drop/dup |
| `2f0bbcb47` | Merge corr-w25-broker-dropbomb (PR #720) | a31977f03 + 7500ce0e8 | clean -- 17 files; bind-window-split pin heal disclosed |
| `82352a443` | Merge corr-w25-corr-vu (PR #722) | 2f0bbcb47 + f235fc73e | clean -- 18 files; vmm.rs + interrupts.rs heals disclosed |
| `ae94102c6` | Merge corr-w25-audit-mega2 (PR #721) | 82352a443 + d68f4b6b4 | clean -- 25 files; 15-file kernel/src SAFETY/Option heal disclosed |

Non-merge spine commits inside the window: `bd49e3092`
(r_audit_merge25_w1 census re-anchor -- literals match post-#719
truth), `8adedf63e` (r_audit_mega2 re-anchor + LANE_HEAD frozen-window
guard), `a31977f03` (AUDIT_FINDINGS +24 rows incl. the six findings
flipped at the window end), `0e07b96d4` (AMBIENT_RED post-census
addendum classifying the 20 new verbatim-admit-drift reds).

## Marker sweep

Zero line-start conflict markers (`<<<<<<<`, `|||||||`, `=======`,
`>>>>>>>`) on any file written by any of the 7 merges at their tips.
The full-tree anchored sweep at `0e07b96d4` returns 23 hits, all
sanctioned classes: 4 fenced evidence quotes in
docs/tracku/reviews/w25-fchmodat2.md, 4 verbatim marker records in
kernel/logs/rev-w25-fix-vspace-ucv/tracku-markers.txt, 3 sidecar
gate tails, 1 carrier evidence slice, 10 carrier serial logs.
TRACK-U rows that quote marker literals mid-cell (w25-fix-vspace-ucv-rev,
audit-merge-25-w1, and three pre-window rows) are `|`-closed prose --
the sanctioned quoted-evidence class, never line-start anchored.

## Census walk

| tip | TRACK-U `\| ` rows | `pub mod` decls |
| --- | --- | --- |
| `b4e44487a` (bound) | 1,130 | 1,343 |
| `978a5a7e5` | 1,131 | 1,344 |
| `ddfba4d11` | 1,132 | 1,345 |
| `74fc9e458` | 1,133 | 1,346 |
| `a3a9b76ed` | 1,134 | 1,347 |
| `2f0bbcb47` | 1,135 | 1,348 |
| `82352a443` | 1,136 | 1,349 |
| `ae94102c6` | 1,137 | 1,350 |

+1 per merge, END-appended chronologically on TRACK-U. `fn defect_`
text sites walk 1,093 -> 1,104 (+4 rev-w25-corr-vu, +6
r_audit_merge25_w1 own file, +1 rev-w25-broker-dropbomb).

## Disclosed heals verified (live recounts at 0e07b96d4)

- kernel/src total 167,177 lines (wc-convention: `\n` count +1 for
  the unterminated tail on kernel/src/test.rs, the sole non-UTF-8
  file); arch/ 20,180 lines + 320 unsafe; mm/ 6,804 lines + 61 unsafe;
  syscall/ 11,860 + 51; cap/ 19,119 + 27. All match the R0_14 cells.
- `.expect(` occurrence census = 215 (the #721 heal's net-zero and
  the #722 vmm.rs drop are honest).
- `unsafe {` occurrence census = 657 (#721 removed the dead svm.rs
  wrapper block).
- LANE_HEAD frozen-window pattern present in r_audit_mega2
  (`e99daeee316c96b6a48ccdb521f1319411544cc6` + window_diff_is_records_only).

## Claimed heals landed

- #720: `r_fix_w25_broker_dropbomb.rs` splits the bind_driver window
  at `pub fn activate_device<` (`window_text("pub fn bind_driver<",
  "pub fn activate_device<")`, :293) and needles both
  `Ok(session.transition(driver))` and `bomb:session.bomb,` inside it.
- #721: `Option<usize>` alloc_slot landed (cap/space.rs:845, :3539;
  loader/mod.rs:39, :85; fallible create_user_thread:1755 /
  create_kernel_thread:1819 callers); dead svm `unsafe { write_u64
  pair }` wrapper removed (svm.rs:1109-); SAFETY comments on the
  15-file kernel/src grant.
- #722: `alloc_zeroed_table` None-chain (`phys.checked_add(len)`,
  vmm.rs:204 et seq.); `map_mmio_region` rollback journal
  (`rollback_mmio_installs`, vmm.rs:283-321); usercopy triple-confirm
  re-loads the full triple in publication order
  (interrupts.rs:370+, F-CVU-REV-3 comment); writer-class doc landed.

## AUDIT_FINDINGS status flips

All six consistent at `0e07b96d4`: F-CVU-REV-1/2/3 -> MERGED #722;
F-BDB-REV-1 -> MERGED #720; F-MG2-2/3 -> MERGED #721.

## Findings

Format: `F-M26-<n> | severity | claim | file:line evidence | verdict`.

- **F-M26-1** | n | AUDIT_FINDINGS F-BDB-REV-1's site cell names
  `kernel/tests/r01a-host/src/r_fix_w25_sys2_atomicity.rs`, but the
  pin it cites (`fix_pu5_sibling_consumers_clean`) lives in
  `r_fix_w25_broker_dropbomb.rs` | docs/tracku/AUDIT_FINDINGS.md:155 |
  confirmed -- ledger drift carried from the corr lane's dispatch
  (the corr row itself discloses the name drift); expected-red
  defect pin `defect_n_m26_1_findings_site_cell` asserts the FIXED
  state. Cosmetic n -- the MERGED flip and lane attribution are
  correct; only the pin-file cell is wrong.
- **F-M26-2** | n | lib.rs END-decl chronology is lane-authored, not
  landing order: `r_corr_w25_audit_mega2` seats before
  `r_audit_mega2` (pair-adjacent to its audit lane's decl) |
  kernel/tests/r01a-host/src/lib.rs:29131 vs :29141 | honest -- the
  corr lane authored that placement on its own branch and the #721
  union preserved it verbatim; the merge message disclosed "END decl
  auto-merged" (TRACK-U rows theirs-appended chronological). No fix
  required; recorded so the next audit does not flag it.
- **F-M26-3** | n | Ambient verbatim-admit-drift census literals at
  tip: r_audit_merge25_w1 asserts TRACK-U rows 1,133 / decls 1,346 /
  defect sites 1,102+own vs live 1,137 / 1,350 / 1,104 (grow +1/+1/+own
  again on this lane); r_audit_mega2 asserts `.expect(` 216 vs live
  215 | kernel/tests/r01a-host/src/r_audit_merge25_w1.rs:273,:288 and
  r_audit_mega2.rs recount table | confirmed, integrator-owned -- all
  post-census classified in AMBIENT_RED.md by `0e07b96d4`; no lane
  action (records lanes do not re-anchor sibling pins).

## Verdict

**CLEAN -- 0c/0M/0m/3n.** Every merge in the window is byte-honest:
each `git diff <merge>^1 <merge>` carries only union'd lane content
plus disclosed integrator heals; zero grafts, zero drops, zero
dup-grafts, zero born-at-merge files, zero residual conflict markers.
The six AUDIT_FINDINGS flips are consistent. Three n-class ledger
notes, one discharged via an expected-red defect pin.

Records: `docs/audits/AUDIT-MERGE-26-W1.md` (full audit),
`docs/tracku/AUDIT_MERGE_26_W1.md` (lane card),
`kernel/tests/r01a-host/src/r_audit_merge26_w1.rs` (self-verifying
pins), `kernel/logs/audit-merge-26-w1/` (evidence),
`kernel/logs/solo-integration/audit-merge-26-w1.cmd.txt` (gate
tails).
