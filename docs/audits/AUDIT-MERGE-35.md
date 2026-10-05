# AUDIT-MERGE-35 -- integrator-quality audit of `728154184..4fc4e7a4d`

**Lane:** `audit/merge-35` | **Window:** `728154184..4fc4e7a4d`
on `wave1/integration` (the window since audit-merge-34's own
landing `728154184`; bound = `c25745865`, the next landing on
the eventual adoption path; the non-merge spine gap commit
`1d72441ab` -- rev-w25-syslog-kmsg's hostile review landing,
REVISE 0c/0M/1m/2n -- is documented + censused, not
re-audited; the bound merge landed OFF the first-parent
spine on the side union chain `5ec3f3167 -> e2a359498 ->
01789650c -> 728154184 -> c25745865 -> 36c8ac12e` and was
adopted onto the spine via `2125d81f6`'s P2 edge) |
**Verdict: 0c/0M/1m/4n**

## Method

Every merge commit in the window was independently verified as
a union resolution: for each merge `M` with parents `(P1, P2)`
and merge-base `B`, every file changed by either side against
`B` was classified by blob hash (adopt-P1 / adopt-P2 /
reverted-to-base / true 3-way). Containment landings (base ==
P1, result tree byte-identical to P2) short-circuit clean.
True 3-way files were re-derived as multiset unions of the two
sides' line deltas over the base (`Counter(B) - dels(P1) -
dels(P2) + adds(P1) + adds(P2)` vs `Counter(result)`); each
non-clean site was line-level verified as a disclosed
integrator resolution (the df6378989 HEAD-verified 4042/4042
resolution) or a lane-authored row re-word (d9748037f).
Merge-authored edits -- files the merge itself changed without
either parent touching them (integrator heals folded inside
the merge) -- were enumerated separately and each is a
disclosed sanctioned re-aim. Uncontested-file deviations were
enumerated and audited line-by-line. TRACK-U `| `-row census,
`pub mod` decl census + dup-decl check, MODS/ROWS sortedness,
`.gitignore` negation singletons, live-literal probes
(`limit:`, `demand`, the `=>` loader arm, band arithmetic),
stage_span provenance-chain append order, and `fn defect_`
text-site censuses were re-counted live at the tip.
Expected-red enumeration uses the sorted FAILED-name diff
between paired base (`728154184`, detached worktree) and head
(this lane's committed tip `8719343b5`) host-suite runs --
never totals.

## Merge census

Twenty-seven merges in the window: five integrator landings
and twenty-two ext-vcpu-init lane-side preserve-fusions (the
lane folded each then-current wave1/integration tip into
itself before landing; all twenty-two are clean multiset
unions, `d9748037f` additionally re-worded the lane's own
`| ext-vcpu-init |` row text -- a lane-authored edit inside
its own fusion, verified not a drop of foreign content).

| merge | subject | parents / class | resolution |
|-------|---------|-----------------|------------|
| `c25745865` | Merge remote-tracking branch 'origin/feat/ext-vcpu-init' into wave1/integration | base == P1 (`728154184`) | CONTAINED -- tree == P2 byte-identical; 539 uncontested files, zero contested |
| `36c8ac12e` | Merge remote-tracking branch 'origin/rev/w25-sysv-msq' into wave1/integration | integration union (B `728154184`) | union-complete: 3 contested files (.gitignore/TRACK-U/lib.rs) all EXACT multiset unions, zero lost lines either side; **merge-authored heal**: F-W25MSQ-REV-2 re-committed-3rd-time class re-aimed `r_corr_w25_posix_mq::corr_rev2_stale_needle_not_live` onto the superseded `limit: 4042` on a file neither parent touched |
| `2125d81f6` | rev/w25-syslog-kmsg: union-resolve wave1/integration (sysv-msq chain) + stage_span pin re-aim to live 4043 | reversed-orientation self-union (B `5ec3f3167`) | union-complete: 3 contested files EXACT multiset unions; **3 merge-authored disclosed re-aims** (lane pin + sidecar + suite-failed-diff, stage_span 4042 -> 4043 sanctioned supersession with addenda) |
| `df6378989` | Merge remote-tracking branch 'origin/corr/w25-sysv-sem' into wave1/integration | integration union (B `2125d81f6`) | union-complete on .gitignore/TRACK-U/lib.rs; **disclosed mixed-side resolution** on r_corr_w25_posix_mq: HEAD-verified 4042/4042 kept over the lane's 4039 re-aim + honest comment (lostP2=4 / extra=5 vs pure multiset); lane's first corr production byte (w25-sysvsem-init.c emit-after-check reorder) lands uncontested |
| `4fc4e7a4d` | Merge remote-tracking branch 'origin/corr/w25-sysv-msq' into wave1/integration | integration union (B `df6378989`) | union-complete on .gitignore/lib.rs; TRACK-U multiset union kept BOTH variants of the edited `| w25-sysv-msq |` row (extra=1) -- **m-AM35-1 dup-union survival** |

Lane-side fusions tabled under ext-vcpu-init (22, all clean):
`d9748037f`, `31ca278a4`, `c7c6f3ce2`, `3eed0ff53`,
`285c66370`, `0549f9753`, `c3dc41cf5`, `5104452e1`,
`680a4cf89`, `4707d6fff`, `0e1a92ab4`, `baad99855`,
`c1ebd51a9`, `02b2cabba`, `559c50f92`, `165dad609`,
`59327f879`, `daaf78aae`, `18b0fb95c`, `1ab182961`,
`342acfe33`, `c13711e22`.

## Findings

### m-AM35-1 (m, live, integrator-owned) -- `| w25-sysv-msq |` TRACK-U dup-union survival

`4fc4e7a4d`'s TRACK-U multiset union kept P1's
pre-correction `| w25-sysv-msq |` impl row AND appended the
corr-w25-sysv-msq lane's corrected row -- two same-label
rows now sit adjacent at ledger :1268/:1269. The stale
variant still asserts "the first hush mark carried the
`ver1idian` byte-mangle (`w25nz echo-off rc=0` :44359)" --
the exact claim the corr lane's F-W25MSQ-REV-1 closure
disproved (the first hush mark is `w25nz printk-mute`
:43187, enumerated verbatim in the surviving second row).
The dup is not inert bookkeeping: three in-window pins read
the row first-match and fail on the stale variant at tip --
`r_corr_w25_sysv_msq::corr_rev1_hush_chain_disclosed`
("TRACK-U impl row omits :43187"), `r_rev_w25_sysv_msq::
records_surfaces_consistent` ("TRACK-U still calls :44359
the first hush mark"), and `r_corr_w25_sysv_sem::
corr_rev4_stale_sides_name_superseded` ("TRACK-U impl row
omits :43187"). Same class as the pre-window dup labels the
am33/am34 audits recorded (union-on-edit keeps both
variants) but authored in-window. `defect_m_am35_1` pins
the healed state (singleton row naming :43187);
EXPECTED-RED at tip.

### n-AM35-1 (integrator-owned) -- corr MODS cluster sysv_sem/sysv_msq inversion

Both corr lanes declared sorted MODS inserts on their own
sides (corr-sysv-sem "before r_corr_w25_sysv_shm";
corr-sysv-msq "after r_corr_w25_splice"); the 4fc4e7a4d
union interleaved them into `r_corr_w25_sysv_sem` (:11759)
before `r_corr_w25_sysv_msq` (:11760) -- ASCII sorted order
is msq < sem < shm. The n-AM34-1 sortedness class recurring
on a new site; no missing admit, green-by-record.

### n-AM35-2 (lane-owned, ext-vcpu-init) -- incomplete bookkeeping pair

`.gitignore` carries only `!kernel/logs/ext-vcpu-init/**/*.log`
(:795) -- no `*.txt` pair -- while 174 committed `.txt`
files (plus .rs/.sh harness inputs) sit under
`kernel/logs/ext-vcpu-init/` anyway (tracked via add-time
force, the negation being an admit aid not a gate). Every
sibling lane files the `{log,txt}` pair; this lane authored
half the pair. Same class on the sidecar:
`kernel/logs/solo-integration/ext-vcpu-init.cmd.txt`
files the lane's own gate format (`r_ext_vcpu_init 7/7
PASS`, `PAIRED:` comm) without the literal
`test result`/`VERDICT` tail every sibling sidecar
carries.

### n-AM35-3 (lane-owned, corr-w25-sysv-msq) -- ROWS pair-adjacent admit

The lane's ROWS member `"| corr-w25-sysv-msq |"` sits at
:13401 pair-adjacent after `"| w25-sysv-msq-rev |"` rather
than inside the sorted corr cluster (:128xx) -- the first
corr row to take the rev-lane pair-adjacency convention.
Disclosed verbatim in the lane's own TRACK-U row ("admitted
pair-adjacent after `| w25-sysv-msq-rev |`") and lib.rs
comment; positional deviation, not a sortedness defect.

### n-AM35-4 (integrator-owned) -- df6378989 mixed-side re-anchor pair

`df6378989` resolved the contested r_corr_w25_posix_mq to
the HEAD-verified 4042 tracker (disclosed, honest comment)
while the lane's uncontested r_audit_merge32 stale-needle
re-aim to 4039 landed beside it -- the merged tip pairs a
`audit.contains("!loader.contains(\"limit: 4042\")")`
tracker against an am32 needle that now names 4039, so
`corr_rev2_stale_needle_not_live` is honestly residual-red
at tip. Satisfiable in principle (re-aim either side), red
in fact -- the m-AM34-1 unsatisfiable-pairing class's
benign sibling: a discharged re-anchor, recorded not
chased. `r_corr_w25_sysv_msq::corr_rev2_healed_by_integrator`
and `r_corr_w25_sysv_sem::corr_scope_declared_surfaces` go
red on the same downstream check.

## Waived / inherited classes

- Four pre-window TRACK-U dup labels (`audit-init-1`,
  `audit-shell-1`, `audit-vfs-1`, `tcb-r1-corr`) -- present
  at bound, unchanged.
- `| w25-signalfd |` ROWS member duplicated at bound
  (:13385/:13389) -- present pre-window.
- Rev-lane pair-adjacent row/decl placement
  (`| w25-syslog-kmsg-rev |` at :1267, `pub mod
  r_rev_w25_syslog_kmsg;` at :23588 above the in-window END
  entries) -- the reversed-orientation self-union preserved
  the lane's own block position; the same variance prior
  rev lanes carry.
- Sanctioned stage_span supersession re-aims: the loader
  chain's own appended entries plus `2125d81f6`'s three
  merge-authored lane-file re-aims (pin + sidecar +
  failed-diff), each carrying a disclosed addendum.
- The discharged re-anchor cohort beyond n-AM35-4:
  `defect_n_w25sm_rev1_hush_first_mark_misnamed` (am32
  needle 4042 -> 4039 superseded its tracker),
  `stage_emit_ordering_rederived` (honest red on the real
  F-2 fix), `defect_m_w25sm_rev2_heal_live_literal_recommitted`
  (unsatisfiable-by-construction post-heal, the m-AM34-1
  class itself), and the vcpu-inject sibling self-purity
  pins (`corr_rev2_enumeration_scoped`,
  `commit_door_surface_enumerated`) -- all expected-red,
  recorded not chased.

## Censuses at tip (verified live)

- TRACK-U `| `-rows: 873 at bound -> 879 at audited tip
  (+5 window lane rows + the m-AM35-1 dup row); +1 this
  lane's END row = 880 on this branch.
- `pub mod` decls: 1,091 at bound -> 1,096 at audited tip
  (+5); +1 own decl = 1,097 on this branch; zero duplicate
  decl lines.
- `fn defect_` text sites: 714 at bound -> 720 at audited
  tip (+6 window-authored: ext-vcpu-init +1,
  rev-w25-syslog-kmsg +3, rev-w25-sysv-msq +2); +6 own-file
  sites = 726 on this branch.
- Junction files marker-free at tip (.gitignore / TRACK-U /
  lib.rs / r_corr_w25_posix_mq.rs / loader.rs /
  linux_leg.rs: zero anchored `<<<<<<<`/`=======`/`>>>>>>>`
 /`|||||||` lines).
- stage_span chain: `limit: 4043` singleton, `base: 3888,`
  singleton, `demand 155` singleton, 4043 - 3888 == 155;
  provenance chain appended chronologically through
  `Re-aim (integrator, w25-syslog-kmsg + w25-sysv-msq union)`.
- Loader arm census: `"init/src/loader.rs" => 5_260` ==
  live 5,260 lines, exactly once.
- Merge-side arithmetic: 61 commits, 27 merges (5 landings
  + 22 lane-side fusions); file-drop census zero in both
  directions on every merge; resolve-to-one-side census
  zero on every contested file.
- Per-merge uncontested-fidelity: zero violations except the
  two disclosed merge-authored heal sites (36c8ac12e:
  r_corr_w25_posix_mq; 2125d81f6: lane pin + sidecar +
  failed-diff) and df6378989's disclosed mixed-side
  resolution -- each line-level verified.

## Paired-suite gate

```
base  detached worktree @728154184:
      test result: FAILED. 10469 passed; 725 failed; 19 ignored;
      0 measured; 0 filtered out; finished in 56.91s
head  audit/merge-35 committed tip (8719343b5):
      test result: FAILED. 10516 passed; 742 failed; 19 ignored;
      0 measured; 0 filtered out; finished in 73.26s
(sorted lists kernel/logs/audit-merge-35/suite-{base,head}-failed.txt;
 verbatim suite logs suite-{base,head}.log)
```

Sorted FAILED-name comm:

- **base-only (healed in-window, 5):**
  `r_ext_smp_ipi::defect_smp_warm_init_must_discard_only_target_delivery`
  (ext-vcpu-init's real INIT implementation landed the FIXED
  state), `r_rev_w25_sysv_sem::defect_m_w25se_rev2_get_sal_emit_before_check`
  + `defect_n_w25se_rev5_census_mechanism` (corr-sysv-sem's
  real fixes), `r_w25_eventfd::stage_span_reaimed` (F-4 heal
  unwound to the honest demand-151 needle),
  `r_rev_w20_pdptr_shadow::zero_unowned_production_bytes`
  (checkout-relative scope pin -- diffs HEAD vs the fetched
  tip, empty by construction at the merged tip).
- **head-only (new red, 22):** one own-lane expected-red
  (`defect_m_am35_1_msq_row_dup_union_survival`); eight
  successor-scope pins red only inside this lane's window --
  seven `corr_scope_record_surfaces_only` (eventfd,
  fifo-pipe, fileio-persist, signalfd, splice, sysv-msq,
  sysv-shm) + `r_rev_w16_unsafe_docs::bookkeeping` -- which
  diff `merge-base(HEAD, origin/wave1/integration)..HEAD`
  against each lane's declared file set and self-heal at
  merge (the `zero_unowned_production_bytes` class
  inverted); thirteen window-authored reds -- three m-AM35-1
  dup-row victims (`corr_rev1_hush_chain_disclosed`,
  `records_surfaces_consistent`,
  `corr_rev4_stale_sides_name_superseded`), four discharged
  re-anchors (`defect_n_w25sm_rev1_hush_first_mark_misnamed`,
  `corr_rev2_healed_by_integrator`,
  `stage_emit_ordering_rederived`,
  `corr_scope_declared_surfaces`), four defect pins whose
  fixes have not landed (`defect_m_w25sm_rev2_heal_live_literal_recommitted`
  unsatisfiable-by-construction, `defect_m_w25km_rev1`,
  `defect_n_w25km_rev2`, `defect_n_w25km_rev3`), two
  vcpu-inject sibling self-purity pins
  (`corr_rev2_enumeration_scoped`,
  `commit_door_surface_enumerated`). All integrator-owned or
  expected-red classes -- no unexplained reds.
- Of the 28 head-only reds corr-w25-sysv-sem's own sidecar
  predicted on its lane pair, 27 self-heal at the merged
  tip (checkout-relative deltas go empty) as the sidecar
  itself forecast ("Green again at merge"); the one durable
  survivor is `stage_emit_ordering_rederived`, the honest
  discharged ordering re-anchor.
- Own lane: `defect_m_am35_1_msq_row_dup_union_survival` is
  the single expected-red pin authored by this lane; every
  other r_audit_merge35 pin is green.

## Verdict

**0c/0M/1m/4n.** The window's unions are faithful: zero file
drops, zero resolve-to-one-side on contested files, zero
dropped added lines either direction, zero committed
conflict markers. One live integrator-owned defect
(m-AM35-1, the `| w25-sysv-msq |` dup-union survival with
three downstream pin victims) and four documented n-classes.
Findings classified integrator-owned (m-AM35-1, n-AM35-1,
n-AM35-4) vs lane-owned (n-AM35-2 ext-vcpu-init, n-AM35-3
corr-w25-sysv-msq).

CI: tcg-boot-smoke systemic billing red, identical on merged
siblings.
