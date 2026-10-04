# AUDIT-MERGE-26 -- merge-fidelity audit of the window `fe2072df6..d0b247ba0`

Lane `feat/audit-merge-26`. First-parent merge-fidelity audit of
the wave1/integration window since audit-merge-25's landing merge
`fe2072df6`. The window carries two integration-side impl merges
(feat/w23-post-userspace `d7f7f2432`, feat/w24-virtio-rng
`c103b6857`), one lane-side fusion adopted into the corr chain
(rev/w23-post-userspace fusing the integration tip at
`355c4607d`, then corr commits `0570c90b2` + `1822e413f` on top),
one reversed-orientation landing (`dbecbdf84` -- integration
merged INTO feat/w24-http-fetch, adopted by fast-forward; its P2
carried the corr-w23-post-userspace tip), one integration-side
review merge (rev/w24-virtio-rng `e537abc0c`), and the
corr-w24-virtio-rng fast-forward landing (`d3de9dae2` +
`d0b247ba0`). Zero integrator heal commits in-window; this audit
authored zero heals.

**Verdict: 0c/0M/1m/3n.** Every contested-file union in the
window re-derived line-set complete; zero silent ours/theirs
drops; the corr lanes kept review surfaces byte-identical except
append-only corrective addenda; all nine window defect_* pins
closed green by real corr fixes; the only unsanctioned drift is
the already-fenced m-AM24-2 loader census arm, which drifted
further in-window.

- **m-AM26-1** -- carry-forward unhealed and drifted further:
  the `"init/src/loader.rs" => 5_009` central census arm
  (m-AM24-2, n-AM25-2 carry) still trails the live recount. The
  w24-virtio-rng stage_span re-aim (limit 4002 -> 4010) added 8
  loader lines in-window, so the live count moved 5,016 ->
  5,024 and the arm's gap widened +7 -> +15. The arm is
  defect-fenced (`defect_am24_2_loader_arm_unreaimed` asserts
  both the arm's staleness and its own pinned live literal --
  a corr lane owns the re-aim); present, verified, flagged.
- **n-AM26-1** -- reversed-orientation landing `dbecbdf84`: the
  w24-http-fetch lane merged integration into ITS feat head
  (P1=`8a459f352`, P2=`1822e413f`) and wave1/integration
  fast-forwarded to the fusion tip. The first-parent walk of
  the window therefore threads the feat-side commits
  (`0587a68d7`, `1dd9eb3de`, `8a459f352`), and the
  corr-w23-post-userspace commits enter the ancestry on P2.
  Union verified bidirectionally (both parents' admits present
  in the result); zero drops.
- **n-AM26-2** -- marker roster +3 (264 -> 267 marker-pattern
  files): the w24-http-fetch committed carrier logs
  (`carrier-release.host-smp1-m768.log`, `stall-tip-*.log`,
  `stall-w23tree-*.log`) carry `=======`-shape banner/clock
  lines -- committed lane evidence, not residue. Every
  contested file is marker-free at every merge and at tip.
- **n-AM26-3** -- w24-http-fetch is lane-declared PARTIAL
  (env-blocked): the committed canonical carrier log lacks the
  fetch session entirely (zero `w24 `/`http`/`rxd=` tokens in
  the 13.3 MB log -- the guest's missing tick stalls the run,
  declared in the lane row, doc, and sidecar). The lane's two
  full-fetch log pins (`log_records_full_fetch`,
  `log_body_is_verbatim`) stay red by that declaration pending
  a full-env carrier re-run -- honest partial, not a merge
  defect.

## Method

1. Window walk: `git log fe2072df6..d0b247ba0` -- 10 commits;
   first-parent spine `d0b247ba0 -> d3de9dae2 -> e537abc0c ->
   dbecbdf84 -> 8a459f352 -> 1dd9eb3de -> 0587a68d7`
   (continuing past the window base through `567084fe9`).
   Merge commits in-window: `d7f7f2432`, `c103b6857`,
   `355c4607d` (lane fusion), `dbecbdf84` (reversed landing
   fusion), `e537abc0c`. The rev-w23-post-userspace review
   commit `f338a58a0`, the w23-post-userspace impl commit
   `a9c96dcd3`, and the w24-virtio-rng impl commit `c3f431fb0`
   ride second parents; the corr landings are fast-forwards.
2. Contested-file roster per merge = files differing from both
   parents: lib.rs, TRACK-U, .gitignore at every merge;
   linux_leg.rs where legs met; `r_rev_w23_post_userspace.rs`
   contested at `355c4607d` (the rev lane's own fusion authored
   the pin's first-parent robustification inside the merge --
   rev-authored, sanctioned).
3. Marker sweep at every merge result and at tip: zero
   `<<<<<<<`/`=======`-line/`>>>>>>>`/`|`x7 occurrences inside
   any contested file; the committed marker roster grew +3
   (n-AM26-2).
4. Union completeness: per merge per contested file, every line
   added by either parent relative to the merge-base must appear
   in the result (multiset member check). All zones complete.
   Two deltas inspected and resolved as lane-authored honest
   edits, not integrator drops: the rev pin robustification
   inside `355c4607d`, and the w24-http-fetch END-decl comment's
   VERDICT/PARTIAL wording updated inside `dbecbdf84`.
5. Census re-derivation: the merged TRACK-U row claims and
   census literals checked against committed evidence; the
   w24-virtio-rng loader re-aim (stage_span 3888/4010), the
   w24-http-fetch pend-window widening (`[[u8; 256]; 8]`), and
   the net-init http client verified live at tip.
6. Pin/doc byte-identity: every review surface diffed
   lane-head -> tip; corr addenda append-only verified
   (REVIEW-W24-VIRTIO-RNG.md +32 tail lines, zero earlier diffs;
   `r_rev_w24_virtio_rng.rs` zero-diff; corr-w23pu likewise --
   its only rev-pin delta predates the corr commits, authored
   inside `355c4607d` by the rev lane itself).
7. Paired suite run at the window base `fe2072df6` and at tip
   `d0b247ba0`; sorted FAILED-name `comm` diff; every new red
   classified into the sanctioned classes.
8. Gates: serial host suite, `tools/check-abi-freeze.sh`,
   `cargo check -p vmm_smoke --target x86_64-unknown-none`,
   rustfmt on authored files, US-ASCII authored lines.

## Merge window

| merge | parents | merge-base | P1 files | P2 files | contested | drops | verdict |
| ----- | ------- | ---------- | -------- | -------- | --------- | ----- | ------- |
| `d7f7f2432` | `fe2072df6`, `a9c96dcd3` | `fb74ae0a5` | 9 | 27 | `.gitignore`, `TRACK-U`, `lib.rs`, `linux_leg.rs` | 0 | merge `feat/w23-post-userspace` -- union complete; the lane's decl unions at its branch-point position (lane cut before corr-w23-irq-storm landed) -- singleton, sorted-admit, not at absolute END |
| `c103b6857` | `d7f7f2432`, `c3f431fb0` | `fe2072df6` | 10 | 9 | `.gitignore`, `TRACK-U`, `lib.rs`, `linux_leg.rs` | 0 | merge `feat/w24-virtio-rng` -- union complete; loader stage_span re-aim landed (limit 4010) |
| `355c4607d` | `f338a58a0`, `c103b6857` | `d7f7f2432` | 11 | 9 | `.gitignore`, `TRACK-U`, `lib.rs`, `r_rev_w23_post_userspace.rs` | 0 | rev/w23-post-userspace lane-side fusion of the integration tip; corr lane fast-forwarded through it; union complete; the contested rev-pin delta is the rev lane's own in-fusion robustification (`git log --first-parent --no-merges` scope fix) -- rev-authored |
| `dbecbdf84` | `8a459f352`, `1822e413f` | `567084fe9` | 29 | 12 | `.gitignore`, `TRACK-U`, `lib.rs`, `linux_leg.rs` | 0 | REVERSED landing: integration merged INTO `feat/w24-http-fetch`, adopted by fast-forward; P1 = feat head, P2 = corr-w23-post-userspace tip; union complete in both directions; corr rows/decls/negations all kept |
| `e537abc0c` | `dbecbdf84`, `a3da1f15d` | `c103b6857` | 9 | 25 | `.gitignore`, `TRACK-U`, `lib.rs` | 0 | merge `rev/w24-virtio-rng` -- union complete; review pin/doc landed byte-identical |

Non-merge lane commits in-window: `a9c96dcd3` (w23-post-userspace
impl), `c3f431fb0` (w24-virtio-rng impl), `f338a58a0` (rev-w23pu
review), `0587a68d7`/`1dd9eb3de`/`8a459f352` (w24-http-fetch),
`a3da1f15d` (rev-w24vr review), `0570c90b2`/`1822e413f`
(corr-w23pu), `d3de9dae2`/`d0b247ba0` (corr-w24vr). Zero
integrator heal commits.

## Contested-file union verification

Every contested zone re-derived by line-set union (each parent's
added lines vs merge-base must all appear in the result):

- `d7f7f2432`: lib.rs, TRACK-U, .gitignore, linux_leg.rs -- all
  union-complete. The w23-post-userspace admits land singleton;
  its END decl unions at the branch-point position (between the
  corr-w23-second-pass and corr-w23-irq-storm decls) because the
  lane's parent predates the corr-w23-irq-storm landing --
  chronology of arrival, not a drop.
- `c103b6857`: same roster -- union-complete; the rng datapath
  admits (VirtioRng seed backend, fp ring, Q_REQ engine) and the
  loader stage_span re-aim all live at tip.
- `355c4607d`: union-complete; rev-w23pu admits land; the
  contested rev-pin file carries the lane's own robustification
  edit (sanctioned -- rev-authored inside its own fusion).
- `dbecbdf84`: union-complete in the reversed orientation --
  every P2-side corr-w23pu admit (pin decl, MODS/ROWS members,
  TRACK-U row, corr doc, sidecar, .gitignore negation) present,
  and every P1-side w24-http-fetch admit present. The feat
  lane's END-decl comment was itself edited in-lane (VERDICT
  PARTIAL wording) -- that delta is lane-authored, verified
  against the feat head.
- `e537abc0c`: union-complete; the rev-w24vr review pin, doc,
  rows, and negation land singleton.

## Lane-side fuse audit (the adopted fusions)

- `355c4607d` (rev/w23-post-userspace fusing integration):
  P1 = the review head `f338a58a0`, P2 = integration
  `c103b6857`. The fusion is where the rev pin's
  `zero_production_bytes` gained its `--first-parent
  --no-merges` scope guard -- an honest robustification authored
  by the rev lane inside its own merge (the check reads only
  lane-authored commits so later integration landings on the
  second parent cannot trip it). Corr commits
  `0570c90b2`/`1822e413f` then stacked on the fusion and the
  whole chain entered integration via `dbecbdf84`'s P2.
- `dbecbdf84` (reversed landing): P1 = feat/w24-http-fetch head
  `8a459f352` (already containing the whole pre-window
  integration spine via the lane's own merge of
  `1822e413f`), P2 = `1822e413f`. wave1/integration
  fast-forwarded to `dbecbdf84` as the PR-325 landing. Both
  sides' TRACK-U rows, decls, and negations verified singleton
  at the result.
- `e537abc0c`: clean integration-side review merge; the
  corr-w24vr FF landing `d3de9dae2`/`d0b247ba0` stacked the
  corrective on top with zero file conflicts.

## rev/corr-pin byte-identity + REVIEW-doc discipline

- `docs/reviews/REVIEW-W24-VIRTIO-RNG.md`: a3da1f15d -> tip =
  +32 appended lines only (the `## Corrective addendum
  (corr-w24-virtio-rng)` block with its three `| CLOSED |`
  rows). Findings text above the addendum byte-identical.
- `kernel/tests/r01a-host/src/r_rev_w24_virtio_rng.rs`: zero
  bytes changed a3da1f15d -> tip.
- `docs/reviews/REVIEW-W23-POST-USERSPACE.md`: f338a58a0 -> tip
  differs only by the appended corrective addendum (CLOSED
  table naming all six F-W23PU-REV findings).
- `kernel/tests/r01a-host/src/r_rev_w23_post_userspace.rs`: the
  only delta vs `f338a58a0` is inside `355c4607d` -- rev-authored
  (the lane edited its own pin inside its own fusion commit;
  the corr commits did not touch it).
- corr impl-surface edits are declared and verified:
  `r_w24_virtio_rng.rs` gained the attributed `0x24` extraction
  (F-W24VR-REV-1) plus comment re-aims (F-W24VR-REV-2/3);
  `docs/tracku/W24_VIRTIO_RNG.md`, the impl sidecar, the impl
  TRACK-U row, and the lib.rs END-decl comment carry the
  corrected wording. Zero kernel/src/shared/init/tools/vmm_smoke
  corr bytes.

## Committed-pin regression + expected-red classification

Paired serial suite (clean worktrees, run from /tmp):

- Base `fe2072df6`: 9,136 passed / 542 failed / 19 ignored.
- Tip `d0b247ba0`: 9,198 passed / 550 failed / 19 ignored.
- `comm -23` (base-red -> tip-green): 1 --
  `r_rev_w20_pdptr_shadow::tests::zero_unowned_production_bytes`
  (origin-ref self-purity pin: `origin/wave1/integration..HEAD`
  is empty once HEAD sits at the remote tip -- honest settle).
- `comm -13` (base-green -> tip-red): 9, all sanctioned classes:

  | pin | class |
  | --- | ----- |
  | `r_audit_merge24::tests::sanctioned_supersessions_honest` | superseded-literal: its supersession ledger pins `limit: 4008`, w24-virtio-rng re-aimed to 4010 |
  | `r_audit_merge25::tests::defect_states_verbatim` | superseded-literal: pinned live-loader 5_016, now 5,024 |
  | `r_audit_merge25::tests::merge_unions_verified` | integrator-owned census drift: pinned decl census 951 / rows 733 / init 7_127 vs live 958 / 740 / 7_135 |
  | `r_rev_w20_shell_interact::tests::stage_span_and_rngprobe_reaim` | superseded-literal: pins the `4002` era span literal, superseded by the 4010 re-aim |
  | `r_rev_w23_post_userspace::tests::zero_production_bytes` | head-relative self-purity: `d7f7f2432..HEAD` first-parent now walks w24-http-fetch's feat commits (net-init.c, linux_leg.rs) |
  | `r_rev_w24_virtio_rng::tests::impl_scope_and_zero_rev_production_bytes` | head-relative self-purity: `c103b6857..HEAD` prod diff now includes w24-http-fetch's lane bytes |
  | `r_w21_arp_resolve::tests::wire_answers_on_demand` | superseded-literal: pins `pend: [[u8; 256]; 4]`, widened to `; 8]` by w24-http-fetch's :80 peer |
  | `r_w24_http_fetch::tests::log_body_is_verbatim` | lane-declared PARTIAL evidence red (n-AM26-3) |
  | `r_w24_http_fetch::tests::log_records_full_fetch` | lane-declared PARTIAL evidence red (n-AM26-3) |

  The mass-red norm (~550 FAILED) is integrator-owned expected
  drift; the verdict gate is the sorted-name diff, never totals.

## Marker sweep

Zero committed markers in every contested file at every merge
and at tip (lib.rs, TRACK-U, .gitignore, linux_leg.rs,
net-init.c, the rev pin). Marker roster 264 -> 267 (+3,
n-AM26-2: the w24-http-fetch carrier logs' banner lines).

## Live recounts at tip

| metric | base `fe2072df6` | tip `d0b247ba0` | + landing (incl. `rev-w24-http-fetch` `6cea376ba` + own admits) |
| ------ | -------------- | ------------- | ----------- |
| TRACK-U `\| ` rows | 733 | 740 | 742 |
| `pub mod` decls | 951 | 958 | 960 |
| init/src 6-file census | 7,127 | 7,135 | 7,135 |
| central-table users | 126 | 127 | 128 |
| marker roster | 264 | 267 | 267 |
| heal (audit-26) marks | -- | 0 | 0 |
| `init/src/loader.rs` live / arm | 5,016 / 5_009 | 5,024 / 5_009 | 5,024 / 5_009 |

The `rev-w24-http-fetch` lane (`6cea376ba`, hostile REVISE of the
w24-http-fetch PARTIAL) landed between audit and landing; this
lane's landing merge unioned its END row, END decl, MODS/ROWS
admits, `.gitignore` negation, and 8 `defect_*` pins
(expected-red until corr) with this lane's own admits -- all
singletons, zero drops in either direction.

## Findings

- **m-AM26-1** (minor, integrator-owned, corr-fenced): the
  `=> 5_009` loader census arm's drift widened +7 -> +15
  (live 5,024). Present per the brief's expectation; not
  healed -- `defect_am24_2` owns it for a corr lane.
- **n-AM26-1**: reversed-orientation landing `dbecbdf84`;
  union verified bidirectionally.
- **n-AM26-2**: marker roster +3 (committed lane evidence).
- **n-AM26-3**: w24-http-fetch lane-declared PARTIAL; two
  carrier pins red pending a full-env re-run.
- Zero heals authored this window: no row dups, no stale arms
  outside the fenced defect, no marker residue, no contested
  drops.

## Verified claims

- Every merge's conflicted files contain both sides' admits
  (line-set union complete at all five merges).
- TRACK-U rows from both sides present, sorted-position
  MODS/ROWS, chronological END rows; the one mid-list decl is
  a branch-point union artifact, singleton.
- lib.rs decl dedup exact (zero duplicate `pub mod` lines; the
  cfg-exclusive `iommu` pair legit); line count sane vs
  parents; marker grep zero on .gitignore/TRACK-U/lib.rs.
- Census/recount literals: all production census arms match
  live except the defect-fenced loader arm (m-AM26-1).
- `.cmd.txt` + `.gitignore` negations consistent (all five
  in-window negations have committed logs present).
- Nine defect_* pins present, verbatim, all closed green by
  the corr lanes' real fixes (assertions untouched).
- The corr merges dropped zero review-doc findings and zero
  assert edits (byte-identical except append-only addenda).
- Pin crate compiles; abi-freeze PASS; `cargo check -p
  vmm_smoke --target x86_64-unknown-none` clean.
- Post-window note: the rev-w24-http-fetch landing `6cea376ba`
  unioned into this lane's branch at landing; its 8 `defect_*`
  pins are expected-red by design pending a corr lane --
  post-window, not this audit's verdict.
