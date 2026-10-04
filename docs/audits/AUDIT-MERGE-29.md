# AUDIT-MERGE-29 -- lane-fidelity audit of `d0041fc3b..30d337e66`

**Lane:** `audit/merge-29` | **Window:** `d0041fc3b..30d337e66` on
`wave1/integration` (the integrator window since audit-merge-28's heal
commit `d0041fc3b`) | **Verdict: 0c/0M/3m/1n**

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
per-decl-block tail diff against the lane-source branch (repeated
comment lines make raw line-counting over/under-report; the tail
window is ground truth). Census and recount literals were re-counted
live at the window tip. Review surfaces were checked byte-identical
across their corr merges except append-only addenda. Expected-red
enumeration uses the sorted FAILED-name diff between paired base
(`d0041fc3b`) and tip (`30d337e66` + this lane's edits) host-suite
runs -- never totals.

## Merge census

Five merge commits on the first-parent spine; two lanes landed by
first-parent adoption through a lane-side fusion (no dedicated
integration merge objects).

| sha | subject | orientation | union verdict |
|-----|---------|-------------|---------------|
| `1876154ed` | rev-w24-hvc0-input: fuse wave1/integration d0041fc3b + sidecar with paired attribution | lane-side fusion (P1 `ad0af698c` rev tip, P2 spine `d0041fc3b`; base `21bae1ee8`) | union-complete; adopted as first-parent spine |
| `2a0ed7ed4` | Merge remote-tracking branch 'origin/feat/w24-dns-udp' into wave1/integration | integration (P1 `daf08698e`, P2 `a6af70dbf`; base `d0041fc3b`) | **union-incomplete** -- m-AM29-1: `r_w24_dns_udp` END-decl tail truncated |
| `b792a4ea5` | Merge remote-tracking branch 'origin/rev/w24-dns-udp' into wave1/integration | integration (P1 `2a0ed7ed4`, P2 `da4bc9f9b`; base `2a0ed7ed4` == P1) | union-complete (P2-contains-P1 landing) |
| `39e328f0a` | Merge remote-tracking branch 'origin/feat/w24-multi-conn' into wave1/integration | integration (P1 `b792a4ea5`, P2 `624f57cca`; base `daf08698e` -- lane cut before the dns-udp impl merge) | union-complete |
| `30d337e66` | Merge remote-tracking branch 'origin/corr/w24-dns-udp' into wave1/integration | integration (P1 `39e328f0a`, P2 `8119b3822`; base `b792a4ea5`) | union-complete; heals m-AM29-1 |

Landing mechanics: four lanes carry dedicated integration merges
(feat-dns-udp `2a0ed7ed4`, rev-dns-udp `b792a4ea5`,
feat-multi-conn `39e328f0a`, corr-dns-udp `30d337e66`).
rev-w24-hvc0-input and corr-w24-hvc0-input landed by first-parent
adoption: the rev lane's own fusion `1876154ed` (P1 rev tip
`ad0af698c`, P2 spine `d0041fc3b` -- the audit-27 n-AM27-2
reversed-orientation pattern) entered the first-parent spine
directly, and the corr lane's two commits (`d7181e42e` close + sidecar,
`daf08698e` paired-attribution sidecar) fast-forwarded on top, the
whole chain becoming `2a0ed7ed4`'s P1. `b792a4ea5` is a
P2-contains-P1 landing: the rev lane `da4bc9f9b` branched from the
impl merge `2a0ed7ed4` itself, so the merge base equals P1 and the
result tree is identical to P2.

## Per-merge union verification

### `1876154ed` -- rev/w24-hvc0-input lane-side fusion (adopted)

Contested: TRACK-U, lib.rs. Union line-set complete both directions.
The P2 side's 4 deleted lines are the heal commit `d0041fc3b`'s own
authored removals vs `21bae1ee8` (the audit-merge-28 MODS/ROWS admit
reseat old-position lines, the `5_032` loader arm replaced by
`5_046`, and one `// ===` separator) -- every other line both sides
carried survives at the fusion result; audit-merge-28's END-decl
block lands intact.

### `2a0ed7ed4` -- feat/w24-dns-udp landing -- DEFECT m-AM29-1

Contested: `.gitignore`, TRACK-U, lib.rs. **Union-incomplete:** the
merge dropped two committed tail lines from `pub mod r_w24_dns_udp;`'s
END-decl comment block -- the `// Decl at END -- every prior
END-reaching reader carries the` template line and the `// this
lane's END decl */` closer, leaving `// successor_admits hatch.
/* Re-aim (w24-dns-udp):` dangling mid-block. Neither parent deleted
them (P2 `a6af70dbf` authored the full block; P1's tip pre-dates the
decl) -- the merge resolution truncated them: integrator-owned union
loss, same defect class as m-AM28-1/m-AM28-2. Caught in-window by
rev-w24-dns-udp (F-W24DNS-REV-3, pinned
`defect_n_w24dns_rev3_end_decl_pair`) and healed by corr-w24-dns-udp
at `30d337e66`; pinned `defect_am29_1` asserting the restored state
(green at tip -- discharged in-window).

### `b792a4ea5` -- rev/w24-dns-udp landing (P2-contains-P1)

No contested files: `da4bc9f9b`'s history contains `2a0ed7ed4`
outright, so the merge result tree is byte-identical to P2. The
review's pin, doc, evidence dir, `.gitignore` negations, TRACK-U row,
decl, and MODS/ROWS admits all land verbatim by containment.

### `39e328f0a` -- feat/w24-multi-conn landing (stale base)

Contested: `.gitignore`, TRACK-U, lib.rs, net-init.c, linux_leg.rs.
Union line-set complete on every contested file. The lane cut at
`daf08698e` (before the dns-udp impl merge `2a0ed7ed4`) and merged
two merges later against `b792a4ea5` -- the stale-base shape that
produced m-AM28-2 last window produced zero drops here: both legs'
machinery lands verbatim (the dns-udp proto-17/DNS arms and
`w24 dns *` marks alongside multi-conn's `w24mc *` two-conn machinery
and `tcp_st == 4` re-listen arm). net-init.c's two P1-side deletions
are the dns-udp impl's own authored comment edits vs `daf08698e`.

### `30d337e66` -- corr/w24-dns-udp landing -- heals m-AM29-1

Contested: `.gitignore`, TRACK-U, lib.rs. Union line-set complete.
TRACK-U's single P2-side deletion is the corr lane's sanctioned
record correction on the `| w24-dns-udp |` row (33 -> 29 byte query
length, closing F-W24DNS-REV-1). The corr lane restores the
`r_w24_dns_udp` END-decl tail pair verbatim -- m-AM29-1's dropped
bytes re-land (the decl block at tip reads `Decl at END` lead +
`this lane's END decl */` closer complete).

## Lane-side fuse audit (TRACK-U / lib.rs / .gitignore)

- **TRACK-U rows:** all 6 window rows are singleton END-appends in
  landing order (`w24-hvc0-input-rev`, `corr-w24-hvc0-input`,
  `w24-dns-udp`, `w24-dns-udp-rev`, `w24-multi-conn`,
  `corr-w24-dns-udp`) -- line-start census 1 each at tip (778 on
  this branch: the post-window `| w24-multi-conn-rev |` row at
  `065c44fa0` unioned in ahead of this lane's END row).
- **END decls:** the same 6 `pub mod` decls are singletons in
  landing order at END (`r_rev_w24_hvc0_input`,
  `r_corr_w24_hvc0_input`, `r_w24_dns_udp`, `r_rev_w24_dns_udp`,
  `r_w24_multi_conn`, `r_corr_w24_dns_udp`; chronology verified
  position-ascending; 996 decls on this branch -- the post-window
  `pub mod r_rev_w24_multi_conn;` decl unioned in ahead of this
  lane's own).
- **MODS/ROWS admits:** all 6 `r_*` mod admits + 6 `| lane |` row
  admits are singleton members in sorted position (the rev lanes'
  ROWS admits sit pair-adjacent to their impl rows).
- **.gitignore:** 8 in-window negation lines singletons
  (w24-hvc0-input was already negated pre-window; the window added
  rev-hvc0 `.log`/`.txt`, dns-udp `.log`, rev-dns-udp `.log`/`.txt`,
  multi-conn `.log`, corr-dns-udp `.log`/`.txt`).
- **Docs/sidecars:** all 6 lane docs (`W24_DNS_UDP.md`,
  `W24_MULTI_CONN.md`, `REVIEW-W24-DNS-UDP.md`,
  `REVIEW-W24-HVC0-INPUT.md`, `CORR_W24_HVC0_INPUT.md`,
  `CORR_W24_DNS_UDP.md`) and all 6 `kernel/logs/solo-integration/`
  sidecars present (TIMESTAMP-headed or own-banner per convention).
- **Dedup:** zero duplicate `pub mod X;` decl lines at tip (the
  `iommu` cfg-exclusive pair legit); ROWS carries 3 pre-window dup
  members (`corr-w2-choreo-pool-headroom`,
  `rev-w5-sharedframe-nested`, `w5-sharedframe-nested`) inherited
  unhealed -- n-screened, not window defects.

## Review-surface integrity (byte-identity except addenda)

Both window review surfaces (`REVIEW-W24-DNS-UDP.md`,
`REVIEW-W24-HVC0-INPUT.md`) are byte-identical from their rev-lane
heads to tip except append-only `## Corrective addendum (corr-*)`
sections (3 and 3 CLOSED rows). All six window `defect_*` pin names
are verbatim in their review pin files; the corr lanes closed them
via real fixes -- assertions untouched, all six green at tip.

## Live recounts (at tip `30d337e66`)

| literal | window base `d0041fc3b` | tip | delta | provenance |
|---------|------------------------|-----|-------|------------|
| `init/src/loader.rs` lines | 5,052 | 5,052 | 0 | untouched in-window |
| `init/src` census total | 7,163 | 7,163 | 0 | loader arm lagged +6 **pre-window** (w24-hvc0-input impl `063654d8d` @ `21bae1ee8`); healed in-branch (m-AM29-3) |
| TRACK-U `\| `-rows | 770 | 776 | +6 | 6 window lanes (778 on this branch -- post-window rev-w24-multi-conn `065c44fa0` unioned ahead of this lane's END row) |
| `pub mod` decls | 988 | 994 | +6 | 6 window lanes (996 on this branch -- same post-window landing + this lane's decl) |
| loader `stage_span` limit | 4,018 | 4,018 | 0 | no in-window re-aim |

## Expected-red classification (paired base->tip FAILED diff)

Base `d0041fc3b` suite: 9,449 passed / 592 failed. Tip-side suite
(this worktree, commit state): 9,522 passed / 593 failed. Sorted
FAILED-name diff: 3 newly-red, 2 flipped green.

| pin | class | verdict |
|-----|-------|---------|
| `r_audit_merge29::defect_am29_2_audit28_landing_truncated_own_decl_tail` | own defect pin asserting the FIXED state | red by design -- expected-red until a corr lane restores the bytes |
| `r_rev_w24_http_fetch::guest_client_block_rederives` | frozen 12,000-byte window after `w23 done` undersized -- in-window guest inserts pushed `w19 netinit park` from +8,088B to +29,647B | sanctioned -- honestly red |
| `r_w24_multi_conn::lane_scope_is_test_domain` | head-relative scope pin authored in-window (merge-base == HEAD at the integration tip, so the lane delta reads empty vs its frozen two-file expectation) | sanctioned -- red on the spine, green in lane context |

Flipped green: `r_audit_merge12_w1::defect_am12_1_dup_loader_arm`
(the healed loader arm equals live again -- m-AM29-3 discharged) and
`r_rev_w20_pdptr_shadow::zero_unowned_production_bytes` (the
head-relative purity pin goes green when HEAD lands at the
integration tip -- same flip every audit window).

Already-red at base and staying red (out of the comm diff, frozen
audited-tip truth): `r_audit_merge_28::defect_states_verbatim` +
`r_audit_merge_28::merge_unions_verified` (frozen `=> 5_046` arm
literal / decl-census 987 / arm==live clauses superseded -- red
either way post-heal), `defect_am24_2_loader_arm_unreaimed` (frozen
`live == 5_016` clause), `defect_am28_1`/`defect_am28_2` (red by
design pending corr restoration).

The six window `defect_*` pins do not appear in the diff: authored
in-window (absent at base) and green at tip via real corr fixes.
Sibling `assert_eq!(users, N)` literals drift +1 (this pin file
joins the central-table users census) -- integrator-owned expected
drift, classified not chased.

## Marker sweep

Zero `<<<<<<<`/`=======`/`>>>>>>>`/`|||||||` line-start markers in
`.gitignore`, TRACK-U, lib.rs, linux_leg.rs, and net-init.c at every
merge result and at tip.

## Heals (integrator-owned, in-branch, narrated)

1. `"init/src/loader.rs" => 5_046 -> 5_052` loader census arm
   re-aimed to live recount -- `/* heal (audit-merge-29): ... */`
   (m-AM24-2 / m-AM29-3). The +6 drift is pre-window
   (w24-hvc0-input impl staging growth at `063654d8d`, landed
   `21bae1ee8`); the arm was last healed by audit-merge-28 to
   `5_046` at its audited tip.

Zero production bytes touched; zero `defect_*` assertions touched;
zero invariants weakened.

## Findings

- **m-AM29-1 (m):** merge `2a0ed7ed4` (feat/w24-dns-udp landing)
  truncated `r_w24_dns_udp`'s END-decl comment-block tail -- the
  `// Decl at END` template line and the `// this lane's END decl */`
  closer dropped, the `/* Re-aim` opener left dangling. Neither
  parent deleted them; integrator-owned union loss. Caught in-window
  by rev-w24-dns-udp (F-W24DNS-REV-3) and healed by corr-w24-dns-udp
  at `30d337e66`. Pinned `defect_am29_1` asserting the restored
  state -- green at tip.
- **m-AM29-2 (m):** merge `d1071bca3` (audit-merge-28's own landing,
  pre-window) truncated `r_audit_merge_28`'s END-decl comment-block
  tail -- the same `// Decl at END` lead + `// this lane's END decl */`
  pair dropped (P2 `8b22c6b2c` carried the complete block; the result
  dropped it; still truncated at tip `30d337e66`). Live unhealed
  union loss. Pinned `defect_am29_2` (expected-red until a corr lane
  restores the bytes verbatim).
- **m-AM29-3 (m):** m-AM24-2 reopened -- the `=> 5_046` loader census
  arm lagged the live 5,052-line recount by +6, all pre-window
  (w24-hvc0-input impl's staging growth at `063654d8d` via
  `21bae1ee8`). Healed in-branch per convention;
  `defect_am24_2` stays red on its frozen audited-truth clause.
- **n-AM29-1 (n):** rev-w24-hvc0-input + corr-w24-hvc0-input entered
  the spine by first-parent adoption through the lane-side fusion
  `1876154ed` (P1 lane, P2 spine -- the reversed-orientation pattern),
  plus `b792a4ea5` as a P2-contains-P1 landing; topology notes only,
  unions verified complete.

## Verified claims (spot-checked, not exhaustive)

- `b792a4ea5`'s result tree is byte-identical to P2 `da4bc9f9b`
  (`git diff 30d337e66^2` empty on the result) -- the review's six
  defect-era artifacts land by containment.
- The `39e328f0a` stale-base union keeps every named mechanism live
  at tip: net-init.c carries both `w24 dns *` and `w24mc *` mark
  families; linux_leg carries the proto-17 `W24_DNS_*` arms and the
  multi-conn `tcp_st == 4` re-listen arm.
- `init/src/loader.rs` is untouched in-window (`diff
  d0041fc3b..30d337e66` empty) -- stage_span arithmetic (`limit:
  4018`, fence `4018..4096`) unchanged; no re-aim owed.
- Both window review docs byte-identical except append-only
  corrective addenda (3+3 CLOSED rows); all six window defect pins
  verbatim and green at tip.
