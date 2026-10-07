# REVIEW -- w25-sched-attr (rev-w25-sched-attr)

Hostile independent review of the merged `feat/w25-sched-attr`
lane: merge `0cc1cbb1d`, a two-parent merge (parents
`8c36d0a9b` the w25-close-range merge + `5fbd5874a` the lane
tip), commit message records `# Conflicts:` in `.gitignore`,
`TRACK-U-NATIVE-USERLAND.md`, `init/src/loader.rs`,
`kernel/tests/r01a-host/src/lib.rs`, `vmm_smoke/src/
linux_leg.rs`. Reviewed tree: `rev/w25-sched-attr` cut at the
wave1/integration tip `0cc1cbb1d` -- the reviewed merge IS the
tip. Every claim below was re-derived from committed bytes and
the carrier log -- none of the lane's recorded numbers were
trusted.

**Contract recovery disclosure**: the dispatch's brief file
`/home/ubuntu/brief_rev_w25_sched_attr.txt` was absent on this
box, and the dispatch's named contract sibling
(`docs/tracku/reviews/w25-close-range.md` +
`kernel/tests/r01a-host/src/r_rev_w25_close_range.rs` + the
close-range sidecar) does not exist on `origin/wave1/
integration` at `0cc1cbb1d` -- there is no merged
rev-w25-close-range lane to recover from (the impl lane
`feat/w25-close-range` merged but its review never did). The
contract was therefore reconstructed from the *merged*
rev-w25-mempolicy sibling (PR #634, doc +
`r_rev_w25_mempolicy.rs` + `rev-w25-mempolicy.cmd.txt` +
`kernel/logs/rev-w25-mempolicy/` evidence dir) -- identical
lane shape -- plus the lane's own committed artifacts. The
same recovery happened on the impl side: the lane sidecar
discloses that `/home/ubuntu/brief_w25_sched_attr.txt` never
reached its VM either.

**VERDICT: REVISE -- 0C/0M/0m/4nn.** The lane's substantive
claims all re-derive clean: the wire is honest (66/66 stage
marks singleton `ok=1`), the door ledger is exact
(`sa=45 ga=35 fx=12 ch=1` matches init.c call-site count AND
the host strace door-for-door), guest-kernel identity is
honest (`6.6.14-0-virt #1-Alpine` everywhere -- the
F-W25MP-REV-1 provenance class does not apply), the pack is
byte-exact deterministic, the union-both graft kept W25AT +
W25CR statics both intact, ROWS/MODS seats are sorted, the
END decl is final, abi-freeze passes, the impl's own 8 pins
are honest. What fails is the lane's *provenance and
narrative surfaces*: committed diff3 conflict residue in
`.gitignore`, ~12 stage-narrative slips across five authored
surfaces, the union-ELF fence measure is a transposed pair
(lane-tip sha recorded as the merged union's, mempolicy's
parent baseline substituted for this merge's real parent),
and the "grep-verified zero hits" firstness phrasing is
false as stated.

## Re-derived TRUE (the lane's substantive claims all hold)

- **Merge identity + window.** `0cc1cbb1d` is a real
  two-parent merge with conflict resolution (`# Conflicts:`
  recorded in the commit message); `git diff --stat` on the
  merge measures 17 files / +292522/-1. ZERO kernel/src,
  shared/, libveridian/, pm/ bytes; init/src/loader.rs is the
  +1/-1 mega-line graft; vmm_smoke/src/linux_leg.rs carries
  the union-both census graft.
- **Carrier identity + clean run.** `kernel/logs/w25-sched-
  attr/carrier-release.host-smp1-m768.log` is 155,060 lines,
  sha256 `b20e3eadaadb4722f05300551b1fa4239c27957c68f57a09b819
  02c8828b88c8` == `iter1_log_sha256` in the carrier .cmd.txt
  (`iter1_terminal_marker=observed`, `marker_misses=0`,
  `exit_status=0`). The 900s-timeout first attempt's witness
  `carrier-release.host-smp1-m768.timeout1.log` is committed
  alongside (sha `1f0d0f25..`); the sidecar's timeout story is
  honest. Every sidecar GOAL-EVIDENCE line cite
  (:33090 ini .. :155048 done .. :155060 exit) lands verbatim.
- **All 66 `w25at` stage marks singleton + ok=1, in
  W25AT_STAGES order.** Exact-token recount per name; zero
  `w25at fail` lines; `w25at all` presence list carries 38
  names and `w25at all+` 27 (65 enumerated -- the aggregate
  excludes itself); the `all+` `+` terminator can never alias
  the census's space-terminated `all ` arm.
- **Door ledger exact, door-for-door vs host strace.** The
  dry-run strace shows sched_setattr x45 + sched_getattr x35
  from the parent pid plus the `inh` child's own getattr
  (counted as ch=1, not in the parent tally) -- exactly the
  wire's `cnt sa=45 ga=35 fx=12 ch=1`. fx=12 recounts as
  pipe x4 + fork x2 + read x1 + write x1 + wait4 x2 +
  close x4 (init.c :740-:819 + :1063-:1065).
- **E2BIG-vs-EINVAL undersize asymmetry verified on the
  wire AND the host strace.** Get-door undersize answers
  -EINVAL (`gsz`/`gsn`/`gsb` rc=-22); set-door undersize
  answers -E2BIG (`es1`/`esb`/`ebz` rc=-7); `gs4` size=48
  negotiates VER0 (sz=48 read-back); `esz` size=0 is the
  all-defaults reset rc=0; `ebt` zero-tail rc=0 vs `ebz`
  nonzero-tail -E2BIG; `eft` -EFAULT pair; `sfa` flags!=0
  -EINVAL pair.
- **RESET_ON_FORK / KEEP_PARAMS semantics verified.**
  `rof` arms on nice=-5 (a privileged value needing the cap
  to prove revert-only-privileged) + `inh` child reads back
  cpol=0 cnic=0 cfl=0; `ekp`/`ekm` prove KEEP_PARAMS keeps
  the POLICY too (ekm pol=0 rbn=7 live); `erc`/`edo`
  RECLAIM/DL_OVERRUN accepted-flags land rc=0. All eleven
  probe-forced corrections in host-probe.log are internally
  consistent and match the committed persona's branches.
- **uclamp is the lone guest-divergent family, honestly
  forked.** Guest answers `ucf uc=0 rc=-95` (-EOPNOTSUPP, no
  CONFIG_UCLAMP_TASK); `ucr` not-armed readback umn=0 umx=0;
  `uc0`/`uci` rc=-95; the host dry-run shows the live-family
  contrast (ucf uc=1, ucr 100/900). DEADLINE is live:
  `dlf dl=1`, `dlr pol=6 rt=10000000`.
- **Guest identity + real doors proven.** Wire uname
  `6.6.14-0-virt (buildozer@build-3-19-x86_64) #1-Alpine`
  (:7249) == the committed bzImage's `file` banner. The
  bzImage carries a gzip stream at offset 16057 --
  decompressible on this box -- and its symbol table contains
  `__x64_sys_sched_setattr`, `__x64_sys_sched_getattr`,
  `sched_attr_copy_to_user`, `init_dl_bw`, `sched_dl_entity`,
  `SCHED_DEADLINE`: the lane's "kallsyms-verified real doors"
  claim re-derives TRUE.
- **Compact census machinery honest (union-both graft).**
  `W25AT_STAGES` packed 66-name blob (:15035) +
  `static W25AT_CTRS: [AtomicU64; 70]` (:15034, 66 stage
  counters + sa/ga/fx/ch at 66..69) + shared prefix-scan arm
  x2 sites (:21486 THR-line, :28878 tail-flush) + generic
  `w25qc_dec_field` reuse + loop-driven `w25at done:` print
  (:33017+). The W25CR graft survived the union intact
  (`W25CR_STAGES`/`W25CR_CTRS[26]` at :15033-34, arms
  :21472/:28864, done :33003). Done-line recount: 70 fields,
  every stage field =1, ledger verbatim.
- **Firstness substance holds.** Zero sched_setattr /
  sched_getattr call sites and no nr-314/315 syscall sites
  anywhere in the pre-merge corpus -- the door was never
  measured (the mention-level claim is the defect; F-4).
- **Persona + pack deterministic byte-exact.** gcc rebuild
  of `w25-sched-attr-init.c` sha `d1c4298c..` == the packed
  /init; cpio sha `a2aaf552..` byte-exact vs sidecar; the
  committed payloads pair is unmodified.
- **Armed band still holds at the real measure.** The true
  merged-tip demand is 208 and the armed `stage_span` reads
  `base: 3888, limit: 4096` (:2836-2837) -- demand 208 ==
  the fence capacity exactly (fence-exact, zero headroom);
  the "armed band HOLDS" claim survives even under the real
  numbers.
- **uapi audit clean.** nrs 314/315, policies OTHER/FIFO/RR/
  BATCH/IDLE/DEADLINE (0,1,2,3,5,6, ISO=4 reserved), flags
  0x01-0x40, errno magnitudes, and the 56-byte
  `w25at_attr` uapi shape all match host sched.h +
  unistd_64.h.
- **ROWS/MODS seats sorted; END decl final.**
  `| w25-sched-attr |` sits sorted between
  `| w25-sched-affinity |` and `| w25-scm-rights |` (:13696);
  `"r_w25_sched_attr"` sorted in MODS (:12559);
  `pub mod r_w25_sched_attr;` is the final decl in lib.rs.
  (Ambient and NOT attributed to this merge: `| w25-signalfd |`
  appears twice in ROWS -- identical at parent `8c36d0a9b`
  and lane tip `5fbd5874a`; likewise four other dup rows.)
- **expected_count arm honest.** `init/src/loader.rs`
  live-recounts to 5292 == the armed `5_292` cell.
- **abi-freeze PASS**, `rustfmt --check` clean on
  `r_w25_sched_attr.rs`, all authored files US-ASCII (the
  two carrier logs' 394 non-ASCII bytes are the kernel's own
  UTF-8 boot output -- U+2713/U+00D7 -- ambient wire bytes).
- **Impl's own 8 pins are honest** (r_w25_sched_attr.rs):
  8/8 green on the merged tip; machinery/census/wire needles
  all verify.

## Findings -- falsified surfaces (all nn class; none touch
kernel semantics or the wire's honesty)

- **F-W25AT-REV-1 (nn) -- committed `.gitignore` diff3
  conflict residue.** The merge's `.gitignore` conflict was
  resolved by committing the diff3 markers themselves:
  `<<<<<<< HEAD` (:2072), `||||||| 7db54d663` (:2089),
  `=======` (:2090), `>>>>>>> 5fbd5874a454b32c9b8432787fe96741
  4d95f40c` (:2096, to EOF). Both sides' negation lines
  survived inside the markers, so the file still functions
  (git check-ignore confirms the lane negations work), but
  committed marker lines are residue the merge should not
  carry (F-W25EF-REV-1 class). Witness:
  `kernel/logs/rev-w25-sched-attr/evidence-slices.log`.
- **F-W25AT-REV-2 (nn) -- stage-narrative scrambled on ~12
  points across five authored surfaces.** The committed code
  and the wire are right; the prose layer misdescribes the
  committed stage bodies:
  - `docs/tracku/W25_SCHED_ATTR.md` EINVAL family: `sfz`
    narrated "prio=99 on OTHER" (code: FIFO prio=0); `sfx`
    "prio=128 on OTHER" (code: FIFO prio=100); `sfo`
    "policy=7 on OTHER" (code: OTHER prio=7); `sip`
    "policy=4 (SCHED_ISO)" (code: IDLE prio=1); `sp4`
    "prio=-4" (code: policy=4); `sp7` "nice=40+prio=7
    ordering" (code: policy=7); `cls` narrated "the
    unused-field counter (u=4 -- size/flags/uclamp fields
    the persona never arms)" (code: u=4 counts the four
    go/ack pipe-fd closes).
  - `tools/linux-guest/src/w25-sched-attr-init.c` header
    chain: :79-80 `rof` narrated "set OTHER nice=5" (code
    arms `A.sched_nice = -5` :724 -- the privileged value,
    per the persona's own probe correction #11); :95-96
    `ekm` narrated "KEEP_PARAMS policy=BATCH -> ... policy
    applied (readback pol 3)" (code asserts pol==0 -- the
    KEEP_PARAMS keeps the policy too, per correction #10;
    the wire agrees pol=0).
  - `kernel/logs/solo-integration/w25-sched-attr.cmd.txt`
    :111 narrates the DEADLINE triple "10ms runtime/20ms
    deadline/period" (code: rt=10ms dl=30ms per=30ms);
    :130-131 narrate "all <40 names>" / "all+ <26 names>"
    (wire: 38 / 27).
  - `kernel/tests/r01a-host/src/r_w25_sched_attr.rs` :30-31
    pin header narrates "EINVAL family (policy 4/7, prio
    99/128/130 on OTHER, negative prio)" -- no such stages
    exist.
  - `init.c` :1077-1079 `cnt` comment decomposition "28
    policy/nice legs + 6 deadline sets + 8 flag sets + 7
    size/tail edges + splits" cannot sum to the asserted 45
    (the strace-verified ledger is exact; the prose
    decomposition is stale).
- **F-W25AT-REV-3 (nn) -- union-ELF fence provenance
  falsified; the recorded pair is transposed.** The doc
  (:196), sidecar (:158-167), TRACK-U row, and loader.rs
  sched-attr clause all record "188 PT_LOAD (160+17+11)
  demand 207 vs baseline 189/208 -- DELTA -1" with union
  sha256 `4d2c06e0..` claimed "re-measured on this tree".
  Re-derived on this box (verbatim dispatch RUSTFLAGS,
  `--features w22-virtio-console`, three detached worktrees):
  - merged tip `0cc1cbb1d`: sha `542c4393..`, LOADs
    161+17+11 = **189 PT_LOAD, demand 208**
  - merge parent `8c36d0a9b`: sha `2d84fe5f..`, LOADs
    160+17+11 = **188 PT_LOAD, demand 207**
  - lane tip `5fbd5874a`: sha `4d2c06e0..` **byte-exact**
    vs the recorded "union" sha -- the recorded number is
    the lane tip's measure, not the merged tree's.
  - lane base `7db54d663`: sha `bfbd4049..` = 188/207
    (identical to the mempolicy merge-tip measure;
    consistent with zero linux_leg.rs growth in between).
  The truth is inverted on both ends: the union GREW +1
  page (LOAD1 160 -> 161, the +62-line census graft on the
  close-range union does not inline-shrink), and the
  "baseline 189/208" figure belongs to w25-mempolicy's
  parent `a742a967d`, not this merge's. The loader clause's
  "netted LOAD1 161 -> 160 via an inlining-boundary shift"
  is upside-down. The band still HOLDS -- demand 208 ==
  3888..4096 fence-exact with zero headroom -- but the
  recorded provenance (sha/demand/baseline/delta-sign) is
  falsified and the "re-measured on this tree" claim never
  happened on the merged tree. See `elf-remeasure.txt`.
- **F-W25AT-REV-4 (nn) -- "grep-verified zero hits"
  falsified.** The doc (:22) and sidecar (:30-31) claim
  "grep-verified zero hits for
  sched_setattr/sched_getattr/sched_attr/W25AT_ across
  tools/linux-guest/src, vmm_smoke/src,
  kernel/tests/r01a-host/src, docs/tracku/" -- but the
  pre-merge tree DOES contain the names:
  `tools/linux-guest/src/w25-sched-uart.h` :61 ("sched_attr
  {size,...} is the 314/315 door" -- which the sidecar
  itself cites at :36) and `docs/tracku/W25_SCHED.md`
  :202/:204/:232. The substance (the door was never CALLED;
  disjoint from w25-sched's nr set and sched-affinity's
  cpumask door) is true; the zero-hits phrasing is false as
  stated.

## Non-defects (checked, hold)

- Guest uname identity -- `6.6.14-0-virt #1-Alpine` on every
  authored surface; the F-W25MP-REV-1 class does NOT apply.
- Union-both graft -- W25AT + W25CR statics/arms/done prints
  all present and intact post-merge.
- `w25at done:` strictly after `w25mp done:` (and after
  `w25qc`/`w25cr` blocks); all-zero earlier-leg counters are
  honest (those personas were not in this carrier boot).
- ROWS seat + END decl + MODS sort + expected_count arm --
  all land where the lane claims.
- Armed band 3888..4096 still holds the TRUE demand 208
  (fence-exact); no fence breach, just falsified provenance.
- The lane sidecar's own brief-absence disclosure is honest
  and matches this box's state.
- `.gitignore` negations for the lane evidence dir function
  despite the residue (both sides' lines survived).

## Evidence tree

`kernel/logs/rev-w25-sched-attr/`:

- `source-audit.log` -- contract-recovery disclosure, merge
  window/diffstat recount, conflict-marker audit, ROWS/MODS/
  END seats, expected_count live recount, firstness audit,
  ASCII + fmt checks, impl-pin green run.
- `kernel-semantics.txt` -- uapi audit vs host sched.h /
  unistd_64.h, the 11 probe-correction cross-check, the
  dry-run strace door-for-door ledger recount, uclamp/DEADLINE
  guest-vs-host divergence analysis.
- `evidence-slices.log` -- line-numbered verbatim slices
  (uname :7249, stage-mark cites, census tail :155046-:155048,
  exit :155060, the .gitignore residue block, every F-2
  scramble witness, the loader clause quote).
- `elf-remeasure.txt` -- the three-way FEATURED union ELF
  rebuild table proving F-3 (merged tip 542c4393/189/208;
  parent 188/207; lane tip 4d2c06e0/188/207 byte-exact vs the
  record; lane base bfbd4049/188/207).
- `pack-rerun.txt` -- init sha d1c4298c + cpio sha a2aaf552
  byte-exact + the bzImage kallsyms probe
  (`__x64_sys_sched_setattr`/`sched_getattr` +
  `SCHED_DEADLINE`/`init_dl_bw`/`sched_dl_entity`/
  `sched_attr_copy_to_user` all present).
- `paired-suite-base.log` / `paired-suite-head.log` /
  `failed-base.txt` / `failed-head.txt` / `headonly-comm.txt`
  / `healed-comm.txt` / `suite-comm.txt` -- the paired
  r01a-host suite, base = detached `0cc1cbb1d` (the reviewed
  merge tip -- the review tree's own base) vs this review
  tip.

## Paired suite comm

Paired `r01a-host` runs (cd /tmp, `RUST_MIN_STACK=16777216`,
`R01A_HOST_REPO_ROOT=<wt>`, per-leg `CARGO_TARGET_DIR`):
base = detached `0cc1cbb1d` (the reviewed merge -- the
review's own base); head = this review's tip. Base
12117p/1019f; head 12128p/1023f -- delta +11/+4 = this
file's 15 tests exactly. Head-only reds (comm -13): exactly
this review's four `defect_*` expected-red pins and NOTHING
else (`headonly-comm.txt`); base-only reds (comm -23):
NONE. The ambient corr_scope_*/bookkeeping committed-delta
family is identical at both ends (the same 1019-name set).
The green re-derivation pins all pass; the 4 `defect_*` pins
are expected-red, asserting the FIXED state -- they go green
only when a corr leg lands the heals. Zero impl-pin reds.

## Corrective addendum (corr-w25-sched-attr)

Corrective lane `corr/w25-sched-attr` branched off the
review's own merge tip `8663685da`. All four findings are
narrative/provenance-class; the wire was never falsified.

| id | status | closure |
| --- | --- | --- |
| F-W25AT-REV-1 | CLOSED | integrator-healed at the merge: `.gitignore` carries zero diff3 conflict-marker lines at the review tip (line starts `<<<<<<<`/`>>>>>>>`/`|||||||` and bare `=======` all absent); both sides' negation lines survived the merge and the lane's gate-log negations still function. Verified green at the corr base -- the defect pin was already green at base, per the integrator-healed class. |
| F-W25AT-REV-2 | CLOSED | every falsified narration re-written against the committed code + the wire's 66 marks: doc EINVAL bullets now narrate `sfz` FIFO prio=0 / `sfx` FIFO prio=100 / `sfo` OTHER prio=7 / `sip` IDLE prio=1 / `sp4` policy=4 / `sp7` policy=7 (SCHED_ISO reads policy=4 on `sp4` only) and `cls` is the go/ack pipe-close counter; init.c header `rof`/`inh` carry nice=-5 (the privileged value) and `ekm` reads params kept wholesale (pol stays 0); impl sidecar narrates `dlr` 10ms runtime / 30ms deadline / 30ms period and `all`/`all+` 38/27; the impl pin header's nonexistent EINVAL-family narration is replaced; the init.c `cnt` comment now re-sums sa=45 (9 baseline + 3 RT + 7 EINVAL-arg + 6 deadline + 5 flag/edge + 3 uclamp + 5 size/tail + 5 singles + eft/sfa raw) and ga=35 (12 get-door + 18 read-backs + 3 cross-pid + eft/sfa raw). |
| F-W25AT-REV-3 | CLOSED | this lane rebuilt the FEATURED union byte-exact on the reviewed merge `0cc1cbb1d`: 189 PT_LOAD pages (161+17+11), demand 208, sha256 542c4393.. -- the union GREW +1 over the real merge parent `8c36d0a9b`'s 188/207 (LOAD1 160 -> 161; nothing netted down). The loader.rs sched-attr clause, the impl sidecar's fence paragraph, and the impl TRACK-U row's FENCE sentence all record that true pair now. AMBIENT DRIFT surfaced by the same re-measure: the pkeys union landing (`b0b3b029c`, after the review's measure point) grew the third LOAD one page, so at this lane's merge base the union measures 190 PT_LOAD demand 209 sha256 cba80d2e.. -- the armed span 3888..4096 is OVER by 1 page (`stage_demand_fits` denies the spawn); recorded on all three surfaces + the corr sidecar's fence paragraph, integrator's fence call (the lane's hard rules add no census bytes and the span literals are pinned live by green tests). Evidence: `kernel/logs/corr-w25-sched-attr/elf-remeasure.txt`. |
| F-W25AT-REV-4 | CLOSED | the firstness phrasing now reads "zero call-sites" on the lane doc, the impl sidecar, and the impl TRACK-U row -- the door names do occur mention-level pre-merge (w25-sched-uart.h:61 + W25_SCHED.md); the substance (nrs 314/315 never CALLED) was true all along. |

Defect pins: `defect_F_w25at_rev1_gitignore_residue`,
`defect_F_w25at_rev2_stage_narrative`,
`defect_F_w25at_rev3_union_elf_provenance`,
`defect_F_w25at_rev4_firstness_phrasing` -- all four assert
the FIXED state and flip green on this lane's committed
head. Zero edits to this doc's findings text, zero edits to
`r_rev_w25_sched_attr.rs`, zero defect-assertion edits; the
impl pin file was touched only at its header comment, at
the exact spot F-2 documents (the nonexistent EINVAL-family
narration).
