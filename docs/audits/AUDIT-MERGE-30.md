# AUDIT-MERGE-30 -- lane-fidelity audit of `30d337e66..7d2ae0d14`

**Lane:** `audit/merge-30` | **Window:** `30d337e66..7d2ae0d14` on
`wave1/integration` (the integrator window since audit-merge-29's tip;
`30d337e66` itself is the corr-w24-dns-udp landing that closed that
window and is audited in scope) | **Verdict: 0c/0M/2m/1n**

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
(`30d337e66`) and tip (`7d2ae0d14` + this lane's edits) host-suite
runs -- never totals.

## Merge census

Twelve merge commits on the first-parent spine plus two non-merge heal
commits; eleven lane-side entries (ten lane landings plus the
audit-merge-29 adoption pair `4c259cc27`/`ea9a062a7`, and two heal
commits).

| sha | subject | orientation | union verdict |
|-----|---------|-------------|---------------|
| `30d337e66` | Merge remote-tracking branch 'origin/corr/w24-dns-udp' into wave1/integration | integration (P1 `39e328f0a`, P2 `8119b3822`; base `b792a4ea5`) | union-complete; carries the m-AM29-1 decl-tail restore |
| `065c44fa0` | Merge remote-tracking branch 'origin/rev/w24-multi-conn' into wave1/integration | integration (P1 `30d337e66`, P2 `d01f1afcc`; base `39e328f0a`) | union-complete |
| `4c259cc27` | Merge wave1/integration 065c44fa0 (rev/w24-multi-conn) into audit/merge-29 | lane-side fusion, reversed orientation (P1 `b86cde0f4` lane tip, P2 `065c44fa0` spine; base `30d337e66`) | union-complete modulo audit-29's own sanctioned census re-aims (776 -> 778 rows, 994 -> 996 decls) |
| `ea9a062a7` | Merge remote-tracking branch 'origin/audit/merge-29' into wave1/integration | integration (P1 `065c44fa0`, P2 `4c259cc27`; base `065c44fa0` == P1) | union-complete (P2-contains-P1 landing; result tree byte-identical to `4c259cc27`) |
| `18c2f7f27` | Merge remote-tracking branch 'origin/corr/w24-multi-conn' into wave1/integration | integration (P1 `3553b3468`, P2 `e1de5b934`; base `065c44fa0`) | union-complete |
| `ee44fefe5` | Merge remote-tracking branch 'origin/feat/w24-post-exec-io' into wave1/integration | integration (P1 `18c2f7f27`, P2 `652e96c5e`; stale base `53e573cef`) | union-complete (93 paths incl. linux_leg.rs) |
| `68a5f5ce6` | Merge remote-tracking branch 'origin/feat/w25-blk-write-path' into wave1/integration | integration (P1 `ee44fefe5`, P2 `cf88d0cc1`; base `3553b3468`) | union-complete (28 paths incl. linux_leg.rs) |
| `f5f18b371` | Merge remote-tracking branch 'origin/feat/w24-boot-gen3' into wave1/integration | integration (P1 `68a5f5ce6`, P2 `dc8a81596`; stale base `b297aeee9` -- an older spine merge, not the tip) | union-complete (88 paths incl. linux_leg.rs) |
| `27a5abc7f` | Merge remote-tracking branch 'origin/rev/w24-post-exec-io' into wave1/integration | integration (P1 `f5f18b371`, P2 `9c90fa115`; base `ee44fefe5`) | union-complete |
| `46efd095a` | Merge remote-tracking branch 'origin/rev/w25-blk-write-path' into wave1/integration | integration (P1 `27a5abc7f`, P2 `f2968b13b`; base `68a5f5ce6`) | union-complete |
| `c9f0174e5` | Merge remote-tracking branch 'origin/corr/w24-post-exec-io' into wave1/integration | integration (P1 `46efd095a`, P2 `1b87a853d`; base `46efd095a` == P1) | union-complete (P2-contains-P1 landing; result tree byte-identical to `1b87a853d`) |
| `0f181d5e7` | Merge remote-tracking branch 'origin/corr/w25-blk-write-path' into wave1/integration | integration (P1 `c9f0174e5`, P2 `2f4a508ff`; base `46efd095a`) | **union-dirty** -- m-AM30-1: TRACK-U committed with residual diff3 machinery (missing=0, extra=8) |

Landing mechanics: nine lanes carry dedicated integration merges
(corr-dns-udp `30d337e66` at the window base, rev-mc `065c44fa0`,
corr-mc `18c2f7f27`, feat-post-exec-io `ee44fefe5`,
feat-blk-write-path `68a5f5ce6`, feat-boot-gen3 `f5f18b371`,
rev-post-exec-io `27a5abc7f`, rev-blk-write-path `46efd095a`,
corr-post-exec-io `c9f0174e5`, corr-blk-write-path `0f181d5e7`).
audit-merge-29 landed by first-parent adoption: its lane-side fusion
`4c259cc27` (P1 lane tip `b86cde0f4`, P2 spine `065c44fa0` -- the
reversed-orientation pattern) entered the spine as `ea9a062a7`'s P2
with base == P1, so the result tree is `4c259cc27` byte-identical --
a P2-contains-P1 landing. `c9f0174e5` is the same shape: the corr-pei
lane `1b87a853d` branched at `46efd095a` itself, so the merge resolves
by containment. Two non-merge commits sit on the spine: `3553b3468`
(the integrator's `heal (defect_am29_2)` commit -- a verbatim +2-line
restore of `r_audit_merge_28`'s END-decl tail pair between
`065c44fa0` and `18c2f7f27`) and `7d2ae0d14` (the integrator heal
scrubbing `0f181d5e7`'s committed TRACK-U conflict machinery while
adopting theirs' corrected `| w25-blk-write-path |` row).

## Per-merge union verification

### `30d337e66` -- corr/w24-dns-udp landing (window base)

Parents `39e328f0a` / `8119b3822`, base `b792a4ea5`. Contested:
`.gitignore`, TRACK-U, lib.rs. Multiset union exact on all three
(missing=0, extra=0). The corr lane's tracked deletes are its
sanctioned `| w24-dns-udp |` record corrections (the F-W24DNS-REV-1
query-length fix) plus the m-AM29-1 decl-tail restore bytes. TRACK-U
END rows preserved; `.gitignore` carries both corr-dns-udp negations.

### `065c44fa0` -- rev/w24-multi-conn landing

Parents `30d337e66` / `d01f1afcc`, base `39e328f0a`. Contested:
`.gitignore`, TRACK-U, lib.rs. Multiset union exact. Both sides' END
admits survive once each; the rev lane's `| w24-multi-conn-rev |` row
and `r_rev_w24_multi_conn` decl append in order; both `.gitignore`
negations singleton.

### `4c259cc27` -- audit-merge-29 lane-side fusion (adopted)

Parents `b86cde0f4` (lane) / `065c44fa0` (spine), base `30d337e66` --
reversed orientation (the audit-27 n-AM27-2 pattern): the spine rides
in on the second-parent edge. Contested: TRACK-U, lib.rs. The only
multiset deltas vs the pure union are inside audit-29's own authored
files -- its lane-side re-aim of census literals for the newly unioned
rev-mc landing (TRACK-U rows 776 -> 778, decls 994 -> 996, its own
`| audit-merge-29 |` row text re-derived, pin/sidecar literals
updated). Sanctioned lane-authored edits, not union loss: every spine
line is present or deliberately superseded inside audit-29-owned
surfaces.

### `ea9a062a7` -- audit/merge-29 landing (adoption)

Parents `065c44fa0` / `4c259cc27`, base `065c44fa0` == P1 --
P2-contains-P1: zero contested paths, empty delta over base, result
tree byte-identical to `4c259cc27` (`git diff 4c259cc27 ea9a062a7`
is empty). Union-complete by containment.

### `18c2f7f27` -- corr/w24-multi-conn landing

Parents `3553b3468` / `e1de5b934`, base `065c44fa0` (the heal commit
sits on P1's edge). Contested: TRACK-U, lib.rs. Multiset union exact;
the heal's +2 decl-tail lines pass through untouched; the corr lane's
`| corr-w24-multi-conn |` END row and `r_corr_w24_multi_conn` decl
append in order.

### `ee44fefe5` -- feat/w24-post-exec-io landing (stale base)

Parents `18c2f7f27` / `652e96c5e`, base `53e573cef` -- the lane was
cut pre-window and merged against the live tip; the union spans 93
paths. Contested: `.gitignore`, TRACK-U, lib.rs,
`vmm_smoke/src/linux_leg.rs`. Multiset union exact on every contested
file: the post-exec-io staged-exec machinery (`w24 exec inject` chain,
conprobe pipeline, dead-park diagnostics) and the in-window multi-conn
+ dns-udp machinery coexist; both sides' END admits survive once.

### `68a5f5ce6` -- feat/w25-blk-write-path landing

Parents `ee44fefe5` / `cf88d0cc1`, base `3553b3468`. Contested:
`.gitignore`, TRACK-U, lib.rs, `vmm_smoke/src/linux_leg.rs`. Multiset
union exact (28 paths). The lane grew `init/src/loader.rs` +9 lines
(driver-domain spec table row) and honestly re-aimed the loader census
arm `5_052 -> 5_061` plus `stage_span.limit` `4018 -> 4020` (drift 131
+ lane +1 = demand 132, inside fence `4020..4096`) -- both re-aims
carry Re-aim marks.

### `f5f18b371` -- feat/w24-boot-gen3 landing (stale base)

Parents `68a5f5ce6` / `dc8a81596`, base `b297aeee9` -- an older spine
merge, not a tip: the lane was cut before the w25-bwp and post-exec-io
impl landings. Contested: `.gitignore`, TRACK-U, lib.rs,
`vmm_smoke/src/linux_leg.rs`. Multiset union exact on 88 paths; the
gen-3 boot machinery unions with the in-window post-exec-io and
blk-write-path code paths in linux_leg.rs without loss.

### `27a5abc7f` -- rev/w24-post-exec-io landing

Parents `f5f18b371` / `9c90fa115`, base `ee44fefe5`. Contested:
`.gitignore`, TRACK-U, lib.rs. Multiset union exact; the review lane's
`| w24-post-exec-io-rev |` END row + decl + docs + evidence negations
all admit once.

### `46efd095a` -- rev/w25-blk-write-path landing

Parents `27a5abc7f` / `f2968b13b`, base `68a5f5ce6`. Contested:
`.gitignore`, TRACK-U, lib.rs. Multiset union exact; the review lane's
`| w25-blk-write-path-rev |` END row + decl + evidence negations all
admit once.

### `c9f0174e5` -- corr/w24-post-exec-io landing (P2-contains-P1)

Parents `46efd095a` / `1b87a853d`, base `46efd095a` == P1: the corr
lane branched at the tip itself, so the merge resolves by containment
-- zero contested paths, result tree byte-identical to `1b87a853d`
(`git diff 1b87a853d c9f0174e5` empty). The corr lane's in-place
`| w24-post-exec-io |` row record corrections ride in as lane-authored
deltas on the P2 side.

### `0f181d5e7` -- corr/w25-blk-write-path landing -- **m-AM30-1**

Parents `c9f0174e5` / `2f4a508ff`, base `46efd095a`. Contested:
`.gitignore`, TRACK-U, lib.rs. Multiset union: missing=0, **extra=8** --
all eight extras sit in TRACK-U. The committed result carries residual
diff3 conflict machinery: block 1 wraps the contested impl rows -- a
7-pipe base-marker line naming `46efd095a`, a 7-equals divider, and a
7-gt theirs-marker naming `origin/corr/w25-blk-write-path`, bracketing
base-side `| w24-post-exec-io |` / `| w25-blk-write-path |` row copies
against theirs (no `<<<<` opener); block 2 at file END is a bare
`<<<<`-HEAD opener ahead of the two corr END rows with no base/theirs
markers and no closers -- the file terminated mid-conflict at line
1185. No union content was lost (the multiset deficit is zero -- both
sides' rows are all present, plus debris), but the merge committed
conflict scaffolding and duplicated row copies as bytes. Healed
in-window by `7d2ae0d14` (8 deletions: the four marker lines, the
base-side impl-row debris, and the duplicated impl rows), keeping
HEAD's `| w24-post-exec-io |` row and theirs' corrected
`| w25-blk-write-path |` row (the corr lane's sanctioned
F-W25BWP-REV-1 premise fix naming the w21-blk-write e2e proof) plus
both corr END rows in order. lib.rs and `.gitignore` unioned cleanly
at the same merge.

## Lane-side fuse audit

- **TRACK-U rows:** the ten window lane rows sit at END in landing
  order -- `| w24-multi-conn-rev |`, `| audit-merge-29 |`,
  `| corr-w24-multi-conn |`, `| w24-post-exec-io |`,
  `| w25-blk-write-path |`, `| w24-boot-gen3 |`,
  `| w24-post-exec-io-rev |`, `| w25-blk-write-path-rev |`,
  `| corr-w24-post-exec-io |`, `| corr-w25-blk-write-path |` -- each
  singleton at tip (line-start census 1 each; `| corr-w24-dns-udp |`
  admitted at the window base `30d337e66`). Post-heal tip ordering is
  chronological.
- **END decls:** the ten window decls `pub mod r_rev_w24_multi_conn;`
  through `pub mod r_corr_w25_blk_write_path;` sit at END in the same
  landing order, each singleton; every window decl's comment-block
  tail was diffed against its lane-branch source and is intact --
  `r_w24_boot_gen3` was authored without the template tail pair (lane
  authored shape, not merge loss).
- **MODS/ROWS:** not globally sorted by design (admit-position
  convention); every window admit sits at its locally-sorted insert
  position (`"r_*"` sorted in MODS, ledger-row member sorted or
  pair-adjacent in ROWS). ROWS carries three pre-window duplicate
  members inherited (`corr-w2-choreo-pool-headroom`,
  `rev-w5-sharedframe-nested`, `w5-sharedframe-nested`) -- screened,
  not window defects.
- **.gitignore:** 15 in-window negations, all singletons (rev-mc,
  corr-mc, rev-pei, rev-bwp, corr-pei, corr-bwp .log+.txt pairs;
  w24-post-exec-io, w25-blk-write-path, w24-boot-gen3 .log only; both
  corr-dns-udp negations at the window base).
- **docs/sidecars:** all eleven window-lane docs present
  (`docs/tracku/` lane docs + `docs/reviews/` review docs +
  `docs/audits/AUDIT-MERGE-29.md`); all eleven lane sidecars present
  under `kernel/logs/solo-integration/` with verbatim gate tails.
- **Dedup:** zero duplicate `pub mod` decl lines at tip; the only
  `iommu` pair is the legit cfg-exclusive `pub mod iommu;` +
  `pub mod iommu {`.

## Review-surface integrity

`docs/reviews/REVIEW-W24-MULTI-CONN.md`, `REVIEW-W24-POST-EXEC-IO.md`,
and `REVIEW-W25-BLK-WRITE-PATH.md` are byte-identical from their rev
heads (`d01f1afcc`, `9c90fa115`, `f2968b13b`) to tip except append-only
`## Corrective addendum (corr-*)` sections (2 / 6 / 5 CLOSED rows
respectively -- one per finding, all discharged by real corr fixes).
All thirteen window `defect_*` pin names are verbatim in their rev pin
files (`r_rev_w24_multi_conn.rs` x2, `r_rev_w24_post_exec_io.rs` x6,
`r_rev_w25_blk_write_path.rs` x5) with assertions untouched -- all
green at tip.

## Live recounts

| literal | base `30d337e66` | tip `7d2ae0d14` | delta | note |
|---------|----------------|----------------|-------|------|
| TRACK-U `| `-rows | 776 | 786 | +10 | 10 window lane rows (787 with this lane's row) |
| `pub mod` decls | 994 | 1,004 | +10 | 10 window lane decls (1,005 with this lane's decl) |
| MODS members | 1,001 | 1,011 | +10 | sorted admit positions (1,012 on branch) |
| ROWS members | 729 | 739 | +10 | sorted/pair-adjacent admits (740 on branch) |
| `init/src` live LoC | 7,163 | 7,172 | +9 | w25-blk-write-path loader growth |
| loader census arm | `5_046` | `5_061` | +15 | arm lagged -6 at base; audit-29's lane heal re-aimed `5_046 -> 5_052` (landed via `ea9a062a7`), w25-bwp re-aimed `5_052 -> 5_061`; arm == live at tip |
| `stage_span.limit` | 4018 | 4020 | +2 | honest re-aim by w25-bwp, demand 132, fence `4020..4096` |

## Expected-red classification

Paired base-vs-tip sorted FAILED-name comm (method: `comm -23` =
base-red that healed; `comm -13` = base-green turned red). Base suite
@`30d337e66`: 9,511 passed / 594 failed. Tip suite on this lane's
committed tree: 9,618 passed / 608 failed (suite grew; totals are
meaningless alone).

**comm -23 (base-red -> tip-green), 2:**
- `r_audit_merge12_w1::tests::defect_am12_1_dup_loader_arm` -- arm ==
  live again (`=> 5_061` re-aim discharged it in-window).
- `r_rev_w20_pdptr_shadow::tests::zero_unowned_production_bytes` --
  the head-relative self-purity pin settled once HEAD sits at a
  committed tip.

**comm -13 (base-green -> tip-red), 16 -- all classified, zero real
loss:**
- `r_audit_merge30::tests::defect_am30_2_abi_freeze_stray_base_marker`
  -- this lane's own defect pin, red by design.
- stage_span `4018 -> 4020` + arm `5_052 -> 5_061` sanctioned
  supersessions by w25-blk-write-path's honest re-aims (frozen
  literals hold audited-tip truth): `r_audit_merge_28::
  sanctioned_supersessions_honest`, `r_rev_w24_hvc0_input::
  stage_span_ledger_honest`, `r_rev_w24_init_progress::
  stage_span_ledger_honest`, `r_rev_w24_init_progress::
  defect_n_w24ip_rev3_demand_provenance_committed`,
  `r_corr_w24_init_progress::corr_rev3_demand_provenance_committed`,
  `r_w24_hvc0_input::stage_span_reaim_holds`,
  `r_audit_merge29::sanctioned_supersessions_honest`,
  `r_audit_merge29::heals_and_dedup_honest`.
- corr-w24-multi-conn's sanctioned `stale_tw` corrective fix
  (`a8f3395d7`, closing `defect_n_w24mc_rev2_stale_syn_timewait`)
  rewrote the single-line endpoint match in linux_leg.rs -- frozen
  verbatim needles superseded: `r_corr_w23_tcp_handshake::
  corr_rev3_endpoint_blind_arms_named`, `r_w23_tcp_handshake::
  wire_stages_synack`, `r_w24_http_complete::w23_peer_is_unchanged`,
  `r_w24_http_fetch::w23_peer_is_unchanged`.
- head-relative scope pins red on the spine by design (later lanes'
  production bytes leak into their merge-base..HEAD diff):
  `r_corr_w24_multi_conn::corr_scope_is_test_domain`,
  `r_rev_w24_post_exec_io::impl_scope_and_zero_rev_production_bytes`.
- `r_audit_merge29::merge_unions_verified` -- frozen census literals
  (778 rows / 996 decls) superseded by post-window landings.

All 13 window defect_* pins are absent from both comm arms: verbatim,
green at tip. `defect_am29_2` entered the suite in-window already
green -- the spine heal `3553b3468` restored the tail pair before the
pin landed at `ea9a062a7`.

## Marker sweep

Line-start conflict-marker scan (`<<<<<<<` / `=======` / `>>>>>>>` /
`|||||||`) across the junction files `.gitignore`, TRACK-U, lib.rs,
`vmm_smoke/src/linux_leg.rs`, `tools/linux-guest/src/net-init.c` at
every merge result and at tip: clean everywhere **except** TRACK-U at
`0f181d5e7` (the m-AM30-1 debris, healed at `7d2ae0d14`) and one
pre-window stray: `docs/ring0/ABI-FREEZE-1.0.md:542` carries a bare
7-pipe base-marker line naming `ee1cbf3a` mid-table -- a residual
diff3 artifact committed by old merge `255f702b6`, live at base and
tip (m-AM30-2). Prior sweeps covered only junction files, which is why
it persisted unreported.

## Heals

- `3553b3468` (`heal (defect_am29_2)`): verbatim +2-line restore of
  `r_audit_merge_28`'s END-decl tail pair (`// Decl at END -- every
  prior END-reaching reader carries` + `// this lane's END decl */`)
  into lib.rs. `defect_am29_2` evaluates GREEN at tip -- discharged.
- `7d2ae0d14` (integrator heal): -8 TRACK-U lines -- the residual
  diff3 markers and duplicated impl-row debris from `0f181d5e7` --
  keeping HEAD's `| w24-post-exec-io |` row and theirs' corrected
  `| w25-blk-write-path |` row plus both corr END rows. Restores
  union-cleanliness; adopts the corr lane's sanctioned row fix.
- This lane authored zero heals (no union loss live at tip besides the
  pinned m-AM30-2 doc-marker, which heals on a corr lane by deletion).

## Findings

- **m-AM30-1 (m, `defect_am30_1` pinned, GREEN -- discharged
  in-window):** merge `0f181d5e7` committed TRACK-U containing
  residual diff3 conflict machinery (7-pipe base marker `46efd095a`,
  7-equals divider, 7-gt theirs marker `origin/corr/w25-blk-write-path`,
  bare `<<<<`-HEAD opener at EOF; duplicated impl-row copies). Union
  content-complete (missing=0) but 8 debris lines committed and the
  file left truncated mid-conflict. Healed by integrator commit
  `7d2ae0d14`; the pin asserts the healed state and is green at tip.
- **m-AM30-2 (m, `defect_am30_2` pinned EXPECTED-RED):** pre-window
  residual diff3 base marker `|||||||-`-class line (`ee1cbf3a`) live
  mid-table at `docs/ring0/ABI-FREEZE-1.0.md:542`, entered via merge
  `255f702b6`, present at base and tip. Pin asserts the marker's
  removal; red until a corr lane deletes it.
- **n-AM30-1 (n):** landing topology -- `4c259cc27` is a
  reversed-orientation lane-side fusion adopted via the
  P2-contains-P1 landing `ea9a062a7`; `c9f0174e5` is also a
  P2-contains-P1 landing; two stale-base merges (`ee44fefe5` base
  `53e573cef`, `f5f18b371` base `b297aeee9`) unioned cleanly anyway;
  two spine heals (`3553b3468`, `7d2ae0d14`) verified verbatim.

## Verified claims

- Multiset union completeness proven at every contested junction in
  the window -- `Counter(base) - dels + adds` is line-set exact at all
  twelve merges; the only committed debris is `0f181d5e7`'s +8
  TRACK-U extras (markers + dup rows, zero missing), healed in-window.
- `4c259cc27`'s deltas are confined to audit-29-owned files and are
  its sanctioned census re-aims for the unioned rev-mc landing.
- Both P2-contains-P1 landings (`ea9a062a7`, `c9f0174e5`) carry result
  trees byte-identical to their P2s; zero contested paths at either.
- Every window lane's TRACK-U END row + END decl + MODS/ROWS admit +
  doc + sidecar + .gitignore negations present and singleton; END
  chronology equals landing order on both surfaces.
- Every window decl's END-comment tail matches its lane-branch source
  (the am28/am29 truncation class re-checked per-decl-block);
  `r_w24_boot_gen3` was authored without the template pair.
- Census literals re-derived live at tip and honest: loader arm
  `=> 5_061` == live 5,061; `stage_span` `base: 3888, limit: 4020`
  (w25-bwp re-aim, demand 132, fence `4020..4096`); init/src 7,172.
- Review surfaces byte-identical except append-only corr addenda;
  all 13 window defect_* pins verbatim and green.
- Marker sweep clean at tip across junction files; the two residual
  marker events (in-window `0f181d5e7` healed; pre-window ABI-FREEZE
  `ee1cbf3a` live) are both pinned.
- Zero production-byte edits by this lane -- audit doc, pin file,
  lib.rs census surfaces, TRACK-U row, sidecar only.
