# AUDIT-MERGE-38 -- integrator-quality audit of `8740e6201..61dcd4de9`

**Lane:** `audit/merge-38` | **Window:** `8740e6201..61dcd4de9`
on `wave1/integration` (the window since audit-merge-37's
audited tip `8740e6201`; the three non-merge spine commits
`9d0fa17f2` / `613ea7a90` / `80d0f35ac` are integrator heal
commits verified verbatim-minimal below, not re-audited as
merges; `1def3c820` + `4ef35bdfb` are w25-seccomp lane
commits carried on the first-parent chain by the ff-adoption)
| **Verdict: 0c/0M/2m/3n**

## Method

Every merge commit in the window was independently verified
as a union resolution: for each merge `M` with parents
`(P1, P2)` and merge-base `B`, every file changed by either
side against `B` was classified by blob hash (adopt-P1 /
adopt-P2 / reverted-to-base / true 3-way), and every file P2
changed was checked for whole-file resolve-to-P1 loss (zero).
True 3-way files were re-derived as multiset unions of the
two sides' line deltas over the base (`Counter(B) -
dels(P1) - dels(P2) + adds(P1) + adds(P2)` vs
`Counter(result)`); because the multiset is blind to dropped
copies of an already-present line, every positional deletion
on the contested junction files (.gitignore/TRACK-U/
lib.rs/loader.rs/linux_leg.rs) was additionally line-level
verified against the merged block it came from. TRACK-U
`| `-row census + END-order walk + dup-label check, `pub mod`
decl census + dup-decl check, MODS/ROWS admit positions,
`.gitignore` negation singletons, live-literal probes
(`limit:`, `demand`, the `=>` loader arm, band arithmetic),
the stage_span provenance-chain append order, the census-arm
emit-after-check scan (all `w25*_<x> += 1` sites inside their
`contains(...)` wire guards; the w25-ipv6 lane's evidence is
its `[vmm_smoke] w25v6` packet-flow prints, not census
counters), and `fn defect_` text-site censuses were
re-counted live at the tip. Expected-red enumeration uses the
sorted FAILED-name diff between paired base (`8740e6201`,
detached worktree) and head (this lane's committed tip)
host-suite runs -- never totals.

## Merge census

Twenty-two reachable merges in the window: twelve first-parent
spine landings plus ten lane-side fusions reachable via second
parents. The w25-seccomp lane's own fusion merges `c312b3f2e`
and `9848de921` sit ON the first-parent chain because the
seccomp branch was ff-adopted as the integration head before
w25-ipv6 landed at `968072e91`.

| merge | subject | parents / class | resolution |
|-------|---------|-----------------|------------|
| `ce49b875d` | Merge remote-tracking branch 'origin/corr/w25-rlimit-rusage' into wave1/integration | integration union | junction files UNION-EXACT (.gitignore/TRACK-U/lib.rs/loader.rs); zero losses |
| `c312b3f2e` | Merge remote-tracking branch 'origin/wave1/integration' into feat/w25-seccomp | lane-side fusion (on the spine via ff-adoption) | union incl. linux_leg.rs census blocks + loader mega-line; UNION-EXACT |
| `9848de921` | Merge remote-tracking branch 'origin/wave1/integration' into feat/w25-seccomp | lane-side fusion (ff-adopted head) | union; appended the `Re-aim (w25-seccomp, FEATURED re-measure)` prov clause to the mega-line (142 PT_LOAD / demand 159 / band 3888..4047); UNION-EXACT |
| `dfd7aaad2` | Merge remote-tracking branch 'origin/audit/merge-37' into wave1/integration | audit landing (second-parent reachable) | junction files UNION-EXACT; the audit-merge-37 lane's END decl + TRACK-U row + MODS/ROWS admits all grafted complete |
| `2e7869211` | Merge wave1/integration into ext-smp-concurrency preserving all lane admissions | lane-side fusion | union; dropped one .gitignore separator blank between the corr-w25-ptrace and ext-smp-concurrency negation blocks -- **n-AM38-1**; dropped one lib.rs separator blank between the r_corr_w25_ptrace END decl and the ext-smp-concurrency comment block -- **n-AM38-2** |
| `db86fd448` | Merge review integration tip preserving every lane and SMP admission | lane-side fusion | junction files UNION-EXACT; zero losses |
| `bdfdd3676` | Merge integration bookkeeping and unrelated persona fixes preserving SMP END admission | lane-side fusion | junction files UNION-EXACT; zero losses |
| `394ae55fb` | Merge audit-merge-37 integration carry into ext-smp-concurrency | lane-side fusion | junction files UNION-EXACT; zero losses |
| `e2f08f05c` | Merge branch 'feat/w25-unshare' of https://git-manager.devin.ai/proxy/github.com/cinelelo-droid/veridian-os into wave1/integration | integration landing (second-parent reachable) | union incl. loader mega-line `Re-aim (w25-unshare)` clause appended; UNION-EXACT |
| `0136f6ebc` | Merge remote-tracking branch 'origin/feat/ext-smp-concurrency' into wave1/integration | integration landing (second-parent reachable) | junction files UNION-EXACT; zero losses |
| `6eaa8cd49` | Merge branch 'rev/w25-unshare' of https://git-manager.devin.ai/proxy/github.com/cinelelo-droid/veridian-os into wave1/integration | integration landing (second-parent reachable) | junction files UNION-EXACT; zero losses |
| `968072e91` | Merge remote-tracking branch 'origin/feat/w25-ipv6' into wave1/integration | integration union | union on .gitignore/TRACK-U/lib.rs; loader mega-line resolved from a STALE P2: dropped BOTH the w25-unshare prov clause AND the w25-seccomp prov clause -- the unshare clause was re-grafted at `d674daac2`, the seccomp clause never restored until this lane -- **m-AM38-1** (healed in-lane, heal-tagged) |
| `d674daac2` | Merge remote-tracking branch 'origin/feat/w25-sched' into wave1/integration | integration union | union incl. linux_leg.rs 4x adjacent census blocks + the mega-line splice producing ONE `limit: 4048` with the unshare -> ipv6 -> sched chain (the unshare clause re-grafted, all prov text verbatim); the `*/`-`/*` frame separator between the ipv6 and sched prov entries dropped (sched text folded inside the ipv6 `/* */` frame) -- **n-AM38-3** (pinned-as-expected by rev-w25-ipv6's chain pin); P2's sched-head `"init/src/loader.rs" =>` arm variant grafted as a SECOND arm row (the F-AM12-1 dup-arm class origin -- union-complete, folded later at `fc0405362`) |
| `3e867891d` | Merge wave1/integration into feat/w25-sched preserving all lane admissions | lane-side fusion | union + lane's own sidecar append (w25-sched.cmd.txt POST-PAIRING note); junction UNION-EXACT |
| `2733b891f` | Merge branch 'corr/w25-unshare' of https://git-manager.devin.ai/proxy/github.com/cinelelo-droid/veridian-os into wave1/integration | integration union | TRACK-U `| w25-unshare |` row theirs-verbatim (corr literal 93,728 kept); junction UNION-EXACT |
| `42e2c5aad` | Merge branch 'rev/w25-ipv6' of https://git-manager.devin.ai/proxy/github.com/cinelelo-droid/veridian-os into wave1/integration | integration union + integrator heal | union + integrator stage_span heal `limit: 4048 -> 4051` with `Re-aim (integrator, rev-w25-ipv6 F-1)` clause appended (146 PT_LOAD = 120+15+11, demand 163, band 3888..4051) |
| `6e1dc64f5` | Merge remote-tracking branch 'origin/rev/w25-seccomp' into wave1/integration | integration union | junction files UNION-EXACT; zero losses |
| `e84a710c5` | Merge remote-tracking branch 'origin/rev/w25-sched' into wave1/integration | integration union | union; the rev-w25-sched prov adopted as a THIRD standalone `"init/src/loader.rs" =>` arm row (dup-arm class -- the `Re-aim (rev-w25-sched): arm holds 5_260` prov segment later folded out at `fc0405362`, see m-AM38-2) |
| `5a48d7b20` | Merge remote-tracking branch 'origin/wave1/integration' into rev/w25-sched | lane-side fusion | lane-authored re-aims (tagged `Re-aim (rev-w25-sched fusion onto the healed tip)`) + doc/sidecar fusion notes; junction UNION-EXACT |
| `21dfae959` | Merge branch 'corr/w25-ipv6' of https://git-manager.devin.ai/proxy/github.com/cinelelo-droid/veridian-os into wave1/integration | integration union | corr-modified lib.rs END comment theirs-verbatim; junction UNION-EXACT |
| `fc0405362` | Merge remote-tracking branch 'origin/corr/ext-smp-pins' into wave1/integration | integration union | 18 corr-ext-smp-pins re-aims + F-AM12-1 dup-arm fold adopted theirs-verbatim (3 -> 1 arm rows); END decl union; the fold grafted the w25-sched head + shared chain + w25-ipv6 tail onto the surviving `"init/src/loader.rs" => 5_260` arm row but dropped the standalone rev-w25-sched prov arm (P1-added at `e84a710c5`) -- **m-AM38-2** (healed in-lane, heal-tagged) |
| `61dcd4de9` | Merge remote-tracking branch 'origin/corr/w25-sched' into wave1/integration | integration union + integrator heal | re-sort admits theirs-verbatim + integrator heal re-inserted the dropped decls `r_corr_w25_ipv6` + `r_corr_ext_smp_pins` at correct chronological positions; junction UNION-EXACT |

## Findings

### m-AM38-1 -- `968072e91` dropped the w25-seccomp stage_span prov clause (stale P2)

`968072e91` merged `origin/feat/w25-ipv6` whose branch was
stale relative to the just-adopted `9848de921` head (the
w25-seccomp lane's ff-adopted tip). The union resolve on the
loader stage_span mega-line took the stale-P2 variant,
dropping BOTH prov clauses that P1 carried: the w25-unshare
clause (re-grafted by `d674daac2`'s sched splice one merge
later, verified verbatim against the pre-merge state) AND
the w25-seccomp clause (never restored until this lane).

The dropped clause's verbatim text was recovered at
`9848de921:init/src/loader.rs` on the mega-line:

    /* Re-aim (w25-seccomp, FEATURED re-measure): the twelve
       w25sc census arms + `w25sc done` print fit inside the
       union ELF's existing first-LOAD 117th page -- FEATURED
       union ELF re-measured on this tree (agent.ld-linked,
       readelf per-segment page-span + 16 stack + DDENV):
       142 PT_LOAD pages (117+14+11) = demand 159, band
       3888..4047 HELD inside fence headroom 4047..4096 */

Classified **m**: the clause is lane-authored provenance
evidence (the seccomp lane's FEATURED re-measure); its loss
left the chain's prov record incomplete though the numeric
band claims were superseded by the integrator F-1 heal.

**Discharged in-lane** (sanctioned re-anchor / re-graft):
the clause re-inserted in chronological position on the
mega-line -- between the w25-unshare entry (landed
`e2f08f05c`) and the w25-ipv6 entry (landed `968072e91`) --
`heal (audit-merge-38)`-tagged. The graft keeps the clause's
measured evidence verbatim (`142 PT_LOAD pages (117+14+11)
= demand 159, band 3888..4047`) but SUPERSEDES the falsified
held-band tail honestly: rev-w25-seccomp's defect_C pin
negates `= demand 159, band 3888..4047 HELD` on this row
(the real union demand was 160 vs the declared 159 slots),
so the graft carries a supersession parenthetical instead of
re-committing the falsified claim. `defect_m_am38_1` asserts
the healed state and is GREEN at this lane's tip. The chain
now reads unshare -> seccomp -> ipv6 -> sched -> F-1.

### m-AM38-2 -- `fc0405362` dropped the rev-w25-sched arm prov tail (adopt-P2 fold)

`fc0405362` merged `origin/corr/ext-smp-pins` whose F-AM12-1
dup-arm fold collapsed three lib.rs `"init/src/loader.rs" =>`
arm rows (the rlimit-head row, the d674daac2-grafted
sched-head row, and the e84a710c5-added standalone
rev-w25-sched prov row) into one surviving row carrying the
w25-sched head + the shared chain + the w25-ipv6 tail. The
adopt-P2 resolve grafted the fold's chain but dropped the
standalone rev-w25-sched prov arm's
`Re-aim (rev-w25-sched): arm holds 5_260 ...` segment that
P1 (`e84a710c5`, the rev-w25-sched landing) had added.

Classified **m**: the dropped segment is lane-authored
provenance on the surviving arm row; the corr lane's own pin
(`r_corr_ext_smp_pins` asserts singleton `=>` cell + heal tag
+ w25-sched head + w25-ipv6 tail) is preserved -- the loss
was only the P1-side tail the fold never saw.

**Discharged in-lane** (sanctioned re-anchor / re-graft):
the prov segment re-grafted verbatim at the surviving row's
chain tail (after the w25-ipv6 tail segment),
`heal (audit-merge-38)`-tagged. `defect_m_am38_2` asserts the
healed state and is GREEN at this lane's tip; the arm row
still carries exactly one `=>` cell.

### n-AM38-1 -- `2e7869211` dropped one .gitignore separator blank

The ext-smp-concurrency internal fusion dropped the blank
separator line between the corr-w25-ptrace negation block and
the ext-smp-concurrency negation block in .gitignore. Both
negation pairs remain singleton and complete; cosmetic
grouping loss only.

### n-AM38-2 -- `2e7869211` dropped one lib.rs separator blank

The same fusion dropped the blank separator line between the
r_corr_w25_ptrace END decl and the ext-smp-concurrency comment
block in lib.rs. Both decls remain singleton; cosmetic only.

### n-AM38-3 -- `d674daac2` folded the sched prov text inside the ipv6 `/* */` frame

The w25-sched mega-line splice grafted the sched prov text
verbatim but dropped the `*/`-`/*` frame separator between
the w25-ipv6 and w25-sched entries (the sched text sits
inside the ipv6 comment frame). All prov text verbatim; the
rev-w25-ipv6 chain pin already asserts this folded-inside
state (it `rfind`s the ipv6 frame and asserts the sched text
inside it), so this state is pinned-as-expected. Cosmetic
comment-frame grouping only.

## The in-window heals (verified verbatim-minimal)

- `9d0fa17f2` (heal(integrator): restore dropped TRACK-U row
  `| w25-rlimit-rusage-rev |`): single TRACK-U row
  re-inserted verbatim at END position after the window's
  boundary commit `8740e6201`. Verified: the row is present
  exactly once at tip.
- `613ea7a90` (heal(integrator): audit-37's three live
  defects): heals all three live m-AM37 defects -- the memfd
  END-decl comment lines restored in lib.rs, the acct
  TRACK-U row's `__acct_update_integrals` literal corrected
  to `acct_update_integrals`, the posix-timer TRACK-U row's
  pre-F-2 phrasing corrected to the corr `an ~85ms wait
  budget` phrasing. Verified: all three defect pins read
  green at tip.
- `80d0f35ac` (heal(integrator): audit-merge-37 union heal):
  post-landing heal on the audit-merge-37 union state.

## Waived / inherited classes

- `defect_m_am37_1_memfd_end_decl_lines_dropped` +
  `defect_m_am37_2_acct_row_resolved_to_prefix` +
  `defect_m_am37_3_posix_timer_row_resolved_to_prefix` --
  all three read DISCHARGED at tip (healed at `613ea7a90`,
  landed via the audit-merge-37 landing `dfd7aaad2`),
  verified green at tip via live probes.
- `heal_c_am37_1_*` (c-AM37-1's committed diff3 marker
  block) -- stripped in-window; `.gitignore` at tip carries
  no `<<<<<<<` / `=======` / `>>>>>>>` committed markers.
- The corr-ext-smp-pins F-AM12-1 pin's `=>`-singleton assert
  is preserved across this lane's m-AM38-2 re-graft (the
  graft adds prov text on the same arm line, not a second
  cell).

## Lane bookkeeping

`audit/merge-38` off `61dcd4de9` (origin/wave1-integration
tip); PR base `wave1/integration`. Authored: this pin file +
3 lib.rs admits (MODS + ROWS + END decl) + TRACK-U END row
+ `docs/audits/AUDIT-MERGE-38.md` + `docs/tracku/
AUDIT_MERGE_38.md` + `kernel/logs/solo-integration/
audit-merge-38.cmd.txt` + `kernel/logs/audit-merge-38/*.log`
gate logs + .gitignore +2 negations. ZERO production bytes;
ZERO kernel/src/shared/libveridian bytes; US-ASCII authored
files. Paired suite diff = this lane's own newly-red set
only; abi-freeze PASS.

## Paired suite result

Base `8740e6201` detached worktree vs head (this lane's
committed tip), both run off `/tmp` with
`R01A_HOST_REPO_ROOT` bound: base `793 failed / 10,717
passed`, head `807 failed / 10,870 passed` (counts drift with
the window's new pin modules). Sorted FAILED-name comms
(`kernel/logs/audit-merge-38/comm-*.txt`):

- **own newly-red: ZERO** -- no `r_audit_merge38::*` name in
  either diff; both m-AM38 defect pins are green at tip.
- **head-only (24):** every name is a window-lane-authored
  pin whose asserted surface was superseded by a LATER
  in-window landing -- the integrator F-1 heal `4051`
  (`r_rev_w25_ipv6::stage_span_prov_chain`,
  `r_rev_w25_seccomp::defect_C_/stage_span_prov_verbatim_at_end`,
  `r_rev_w25_unshare::stage_span_band_holds`, the four impl
  `stage_span_reaimed`, `r_corr_w25_rlimit_rusage::
  corr_rev1_stage_span_integrator_healed`,
  `r_corr_ext_smp_pins::corr_reaimed_literals_verified`),
  audit-37's
  pinned-tip censuses going stale (`r_audit_merge37` x3),
  or ledger/census drift (`lane_bookkeeping`/`review_
  bookkeeping`/`corr_scope_declared_surfaces`/`impl_
  bookkeeping_verbatim`/`defect_n_*` count assertions).
  All integrator-owned expected-red (re-aim candidates for
  future corr lanes), none union-integrity faults.
- **base-only (10):** pre-window reds discharged in-window:
  `r_corr_w25_acct::corr_rev3_*`/`r_rev_w25_acct::defect_n_*`/
  `r_corr_w25_posix_timer` x2 healed at `613ea7a90`;
  `r_rev_w25_rlimit_rusage` x3 + `review_bookkeeping` closed
  by the corr lane landing `ce49b875d`; `r_audit_merge6::
  ledger_presence_census` + `r_rev_w20_pdptr_shadow::
  zero_unowned_production_bytes` re-aimed by the
  corr-ext-smp-pins re-aim sweep `fc0405362`.

Grafting note: m-AM38-1's re-graft was shaped by this
scan -- the dropped clause's verbatim tail `= demand 159,
band 3888..4047 HELD` is a negation needle of
`defect_C_w25sc_rev1_stage_span_band_denies` (rev-w25-seccomp
falsified the held-band: real union demand 160 vs declared
159 slots), so the graft restores the measured evidence
verbatim and supersedes the falsified held-band tail inside
the same comment frame instead of re-committing it.
