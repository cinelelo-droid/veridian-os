# rev-w25-process-madvise: hostile independent review

Review of the `feat/w25-process-madvise` merge `71d7a79f4`
("merge w25-process-madvise (PR #687)", Merge: `0739b3ed7`
+ `a963a6e23`; lane tip `a963a6e23`, doc
`docs/tracku/W25_PROCESS_MADVISE.md`, carrier
`kernel/logs/w25-process-madvise/carrier-release.host-smp1-m768.log`).
Review branch `rev/w25-process-madvise` off
`origin/wave1/integration` tip `44a513b88` (post-w25-fspick).

**VERDICT: REVISE 0C/0M/1m/1nn**

Every material claim re-derived independently on this box --
nothing trusted. Two doc-grade findings; every load-bearing
record (merge identity, carrier wire, census machinery,
fence measure, host-probe verdicts, firstness, provenance)
verified byte-exact.

## Method

All re-derivation ran on this box against the review base's
checkout plus three scratch worktrees (/tmp/wt-lanetip
@a963a6e23, /tmp/wt-mergebase @0739b3ed7, /tmp/wt-e9059
@e9059b8fe) and four isolated cargo target dirs. The host
re-probe is this review's OWN C program
(`kernel/logs/rev-w25-process-madvise/host-reprobe.c`) --
not the lane's probe and not the lane's logs. Raw inline-asm
syscalls for nr 440 + nr 434: glibc `syscall()` flattens
every refusal to -1 + errno, which briefly hid the -errno
decodes in an early draft of this probe; the raw gate is
what the nostdlib persona reads, so the fix was mandatory
for an honest re-derivation. Envelopes: `sudo -n unshare
--fork --pid --mount-proc -Urn` (fam2) and `sudo -n unshare
--fork --pid --mount-proc` (real uid0, fam1).

## Verified clean (byte-exact where stated)

- **Merge identity**: `71d7a79f4` parents `0739b3ed7` +
  `a963a6e23`; merge tree == lane tip (0 diff lines);
  merge-side and lane-window file sets identical (16
  files: .gitignore, TRACK-U, doc, loader.rs clause,
  sidecar, carrier log+cmd.txt, dry-run.out/.strace,
  host-probe.log, lib.rs, impl pin, pack sh, init.c,
  uart.h, linux_leg.rs).
- **Carrier log**: sha256
  `0aa15d00a635db1172250365ed67a640f2c0412d83cf121773fa52a8d12246bd`,
  114,700 lines -- the recorded sha/lines are byte-exact.
  All 32 `w25mv` stage marks singleton `ok=1` at their
  recorded offsets (:34573 ini, :35473 mmp, :36355 pfo,
  :37435 gpd rc=4096 fam=1, :38383 slf, :39330 pgt,
  :40278 wnr, :41204 clp -22, :42239 lck lk=0 rc=-22,
  :43165 mis -22, :44091 fl1 -22, :45016 fl2 -22,
  :45942 fbf -22, :46824 vl0 rc=0, :47705 zln rc=0,
  :48631 vbf -14, :49556 vbd -14, :50911 vpn
  mm=140082018697216 rc=-14, :51837 vln -22, :52785 vv2
  rc=8192, :53710 bh0 -22, :54636 bh4 -22, :55562 bhb -22,
  :56487 nmm -12, :57424 prt -12, :58592 efd r1=-9 r2=-9
  r3=-9, :60082 esr pfd=6 rc=-3 rc2=-3, :61285 ept su=0
  pfd=6 rc=-13, :62461 sdr su=0 pfd=6 rc=-1, :63908 cht
  pfd=8 r1=4096 r2=4096 r3=-22, :65142 cnt mv=29 pf=5 ch=4
  mt=3, :67323 all, :69437 all+). `w25mv done:` :114688
  strictly after `w25sb done:` :114686 and `w25ft done:`
  :114687. Zero `w25mv fail` anywhere; the four `ok=0`
  hits log-wide are fields inside foreign device done-lines
  (w14/w25fp/w25fm), not persona marks. Terminal line
  :114700 `exiting; teardown via SYS_PROCESS_EXIT`.
- **Census ledger**: mv=29 pf=5 ch=4 mt=3 re-derived
  door-for-door from the persona's own call sites: 11 direct
  `w25mv_pmv(` + 18 `w25mv_1(` parent call sites = 29;
  5 `w25mv_pfo(` sites (pfo, efd closed-mint, esr live,
  esr post-reap, cht) = 5; children ept/sdr call
  `w25mv_pmadvise`/`w25mv_pidfd_open` directly (+2/+2);
  ch=4 (esr zombie + ept + sdr + cht); mt=3 mounts
  (devtmpfs+proc+sysfs). The committed `dry-run.strace`
  tallies exactly: 31 `process_madvise(` (29 parent pid
  14157 + 14159 ept + 14160 sdr) and 7 `pidfd_open(`.
- **Census machinery**: `static W25MV_CTRS: [AtomicU16; 36]`
  (32 stages + 4 ledger), `#[unsafe(link_section = ".data")]
  static W25MV_STAGES: [u8; 127]` packed blob (32x3 + 31
  separators = 127B exact), ONE `w25mv_arm` prefix-scan
  (`line.find("w25mv ")` + `[p + 6..]` + startswith+space
  terminator -- `all+`'s '+' escapes the match) bare-called
  at BOTH uart sites strictly after `w25sb_arm` (:21941 and
  :29347), `w25qc_dec_field` ledger reuse x4, loop-driven
  `w25mv done:` print strictly after w25ft's block
  (:33620 sb, :33645 ft, :33668 mv in-file).
- **Emit discipline**: emit-after-check read line-by-line in
  init.c (w25mv_pre/w25mv_mark_rc/w25mv_tail pattern --
  the ok= verdict emits only after the rc comparison);
  `w25mv fail` parks forever and its token sits between
  prefix and stage where no stage name can alias it; the
  `w25xz` hush preamble (printk-mute, echo-off, mounts,
  chld-mask, aff) is uncounted -- `w25xz` never contains
  `w25mv `.
- **Host re-probe, my own probe, both envelopes**: fam1
  real-uid0 leg reproduces every claimed verdict byte-exact
  -- `gpd_cold_self rc=4096`, `pgt_self`/`wnr_self` 4096,
  `clp_self -22`, `lck_locked lk=0 rc=-22`, `mis_align -22`,
  `fl1/fl2/fbf -22`, `flag_over_badvec -22` (flags gate
  before vec), `vl0_vlen0`/`zln_iovlen0` 0 (capable
  envelope), `vbf/vbd/vpn -14` (vec before pidfd),
  `vln_maxiov -22`, `vec_over_badbehav -14` (vec before
  behavior), `pidfd_over_badbehav -9` (pidfd before
  behavior), `vv2_scatter rc=8192`, `bh0/bh4/bhb -22`,
  `nmm_unmapped`/`prt_hole -12`, `efd_battery -9 x3`,
  `esr_dead -3/-3`, `ept_parent su=0 rc=-13`,
  `sdr_self su=0 rc=-1`, `cht_remote r1=4096 r2=4096
  r3=-22`. fam2 `-Urn` leg: every valid leg `-1` (-EPERM
  cap wall), grammar legs unchanged (-22/-14/-9/-3). The
  gate order `flags -> import_iovec -> pidfd_get_task ->
  behavior_valid -> mm_access -> capable` is confirmed by
  the pairwise order legs. The lane's sketch corrections
  hold: ept's ptrace deny is -EACCES via mm_access (NOT
  -EPERM -- EPERM is the CAP_SYS_NICE wall), and the
  self-mm short-circuit isolates the cap wall alone (sdr).
  fam3 (-ENOSYS) is unstageable on a 6.8 host -- an honest
  fork claim, not measured anywhere.
- **fam1/fam2/fam3**: two families measured end-to-end on
  two independent harnesses (the lane's persona + this
  review's probe); fam3 disclosed as unmeasured.
- **bzImage kallsyms**: gzip magic @16057, 33,856,000-byte
  vmlinux carries `__x64_sys_process_madvise` +
  `__x64_sys_pidfd_open` -- guest kernel has the door.
- **FEATURED convention**: the carrier wire records
  `[vmm_smoke] w22 virtio-console present: pci 00:05.0`
  at :4502 -- the featured build ran.
- **Pack determinism**: re-run twice this review -- init
  `8a7f9f7771ab2795142587af9b251f19da365d8ce34e2502765212b0501e93ac`,
  cpio
  `f6016076c3f10b46b6425f3e9bffb7d1bf98230d62ee278d5b40bf388e98c8dd`
  both byte-exact with the sidecar record.
- **stage_span, FOUR ways** (elf-remeasure.txt): cited
  baseline e9059b8fe sha256 `7e520db4..` 192 PT_LOAD
  (162+18+12) demand 211 -- clause's recorded baseline
  sha byte-exact; merge base 0739b3ed7 sha256 `b2c17f4f..`
  193/212 (byte-identical to rev-w25-faccessat2's
  merged-tip record); lane tip == merged tip sha256
  `454e15a1..` 193 (163+18+12) demand 212 -- sidecar's
  recorded post-rebase sha byte-exact; review base
  44a513b88 sha256 `1b24dde5..` 193/212. Armed band
  3840..4096 stages demand 212 fence-exact, +44 headroom --
  HELD on every tree.
- **Novelty**: at merge base 0739b3ed7, zero hits for
  `process_madvise`/`nr 440`/`nr-440`/`w25mv` in TRACK-U
  and zero call-sites in tools/vmm_smoke/kernel/tests/
  libveridian/shared/init -- FIRST nr-440 measured.
- **Foreign census**: every persona-family per-stage census
  (w25sb, w25ft, w25pt, w25lk, w25in, w25ss, w25mq, w25sp,
  w25sf, w25ef, w25km, w25se, w25sm, w25ac, w25tm, ...)
  prints all-zero on this run. Ambient nonzeros exist ONLY
  on device-telemetry lines -- w13 `pci done:` cf8_wr=910,
  `w22con done:` present=1 rxb=60, `w25rtc done:` drd=19
  sts=4, `w25mf done:` u64::MAX sentinels (marks=0) --
  none are stage marks; disclosed verbatim in
  evidence-slices.log.
- **Post-heal provenance**: honest -- the commit chain
  records the denied-pending period (e93e36b7f), the
  integrator-blessed deferral (8a981f12b), the rebase onto
  the healed tip 0739b3ed7 after fix/w25-boot-deposit
  merged @03fc8a1f0 (34481df90), and the carrier re-run
  (a963a6e23). carrier cmd.txt: terminal_marker=observed,
  marker_misses=0, exit_status=0, iter1_log_sha256 matching
  the committed log byte-exact.
- **Scope**: ZERO production bytes -- loader.rs is a +1
  comment clause; linux_leg.rs +55 is the sanctioned census
  graft; kernel/src, shared, libveridian, pm, init code,
  tools shared surfaces untouched. US-ASCII clean; zero
  conflict markers on all lane surfaces.

## Findings

**F-W25MV-REV-1 (m)** -- the lane doc (:157), the impl
sidecar (:59-60), and host-probe.log's closing line all
claim "all 36 counters =1" on the `w25mv done:` census.
The wire those same files reproduce says otherwise: the
done line carries 32 stage counters =1 followed by the
four ledger cells `mv=29 pf=5 ch=4 mt=3` -- all four are
counts, none is =1. The machinery is honest (the persona's
own pin asserts stage-counter == wire-count per stage and
ledger fields separately); the prose mislabels it on three
surfaces. FIXED state pinned: no committed surface claims
"all 36 counters =1".

**F-W25MV-REV-2 (nn)** -- the loader clause records
"baseline pre-graft 192 PT_LOAD (162+18+12) demand 211 ...
+1 page .text delta" and the TRACK-U impl row says "PT_LOAD
DELTA +1 page (.text)" -- the lane-frame delta vs the
e9059b8fe fork point (verified byte-exact, sha `7e520db4..`)
cited un-anchored inside a union clause. On the merged tree
the graft's marginal cost is ZERO pages: merge base
0739b3ed7 already stands at 193/212 (sha `b2c17f4f..`), and
the graft's bytes stayed in-page (LOAD1 byte-same 0xa3000;
LOAD2 +0x10; LOAD3 +0xc0). The sidecar itself discloses
"my arm/print stayed in-page this round". Every cited
number verifies; the un-anchored baseline inside a union
clause is the nit. FIXED state pinned: the clause window
names its frame (e9059b8fe) or records the marginal delta
vs merge base.

## Disposition

Nothing here rises to C or M grade: the carrier wire,
the census machinery, the door ledger, the fence measure,
the host-verdict table, firstness, and provenance all
verified byte-exact under independent re-derivation --
including a re-probe with this review's own probe under
both envelopes. The two findings are doc-grade mislabels a
`corr/` lane heals by re-wording prose (no machinery, wire,
or fence changes).

Records: this doc + pin
`kernel/tests/r01a-host/src/r_rev_w25_process_madvise.rs`
(11 tests: 9 verified-evidence + 2 expected-red defect_*)
+ sidecar
`kernel/logs/solo-integration/rev-w25-process-madvise.cmd.txt`
+ evidence `kernel/logs/rev-w25-process-madvise/`
(elf-remeasure.txt, host-reprobe.{c,urn.log,uid0.log},
source-audit.log, kernel-semantics.txt,
evidence-slices.log, paired suite logs + comm).

## Corrective addendum (corr-w25-process-madvise)

Corrective lane `corr/w25-process-madvise` closing both
findings, branched off `origin/wave1/integration` tip
`f934b5f80` (this review's own merge). Both mislabels are
re-worded verbatim on their surfaces; the carrier wire,
the census machinery, the door ledger, the fence measure,
and every committed evidence byte stand. Zero edits to
the findings above.

| id | status | closure |
| --- | --- | --- |
| F-W25MV-REV-1 (m) | CLOSED | The three surfaces now record the done line's true composition: the lane doc (:157), the impl sidecar (:59-60), and host-probe.log's closing line all say the `w25mv done:` census carries 32 stage counters =1 plus the four ledger cells mv=29 pf=5 ch=4 mt=3 (counted sums, not marks) -- no surface claims "all 36 counters =1" anymore. |
| F-W25MV-REV-2 (nn) | CLOSED | The loader clause's 192->193 PT_LOAD delta is frame-anchored: the clause now names the `e9059b8fe` lane-frame baseline (sha256 `7e520db4..`) where the +1 page .text delta is cited and discloses the merge-frame marginal cost ZERO pages (merge base `0739b3ed7` already 193/212 sha256 `b2c17f4f..`; graft stayed in-page: LOAD1 byte-same 0xa3000, LOAD2 +0x10, LOAD3 +0xc0). The TRACK-U impl row's "PT_LOAD DELTA +1 page (.text)" is anchored the same way -- `vs e9059b8fe` + the merge-frame marginal cost disclosed. |

Defect pins: `defect_F_w25mv_rev1_done_line_counter_count`
and `defect_F_w25mv_rev2_clause_frame_unanchored` (both
flipped green by this lane's heals) in the frozen
`kernel/tests/r01a-host/src/r_rev_w25_process_madvise.rs`.
The corr module
`kernel/tests/r01a-host/src/r_corr_w25_process_madvise.rs`
re-derives the healed states host-side.
