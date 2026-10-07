# REVIEW -- w25-close-range (rev-w25-close-range)

Hostile independent review of the merged `feat/w25-close-range`
lane: merge `8c36d0a9b` ("Merge branch 'feat/w25-close-range'"),
parents `755ac52c9` (the wave1/integration tip carrying the
merged rev-w25-mempolicy review) + `6e294564c` (the lane's
single impl commit, itself a direct child of merge-base
`2dcf8d5df`). Reviewed tree: `rev/w25-close-range` cut at the
wave1/integration tip `8c36d0a9b` -- the reviewed merge as
landed. Every claim below was re-derived from committed bytes,
the carrier log, a fresh pack rebuild, a fresh strace recount,
and a five-commit union ELF rebuild -- none of the lane's
recorded numbers were trusted.

DISCLOSURE: the dispatched brief file
(`/home/ubuntu/brief_rev_w25_close_range.txt`) was absent on
this box and the parent session refused fetches (403). The
review contract was reconstructed from the merged sibling
`rev-w25-mempolicy` deliverables (identical shape: review doc +
expected-red defect pins + evidence dir + sidecar + lib.rs x3 +
TRACK-U +1 END row + .gitignore negations + paired r01a-host
suite), matching the impl lane's own recorded disclosure for
the same condition.

**VERDICT: REVISE -- 0C/0M/0m/3nn.** The lane's substantive
claims all re-derive clean: the wire is honest (22/22 marks
singleton `ok=1`, the `w25cr_eno` fork honestly disarmed), the
door ledger is exact three ways (`cr=17 op=13 fx=26 ch=2`
matches the call-site recount AND the host strace recount), the
pack is byte-exact deterministic, the guest kernel identity is
honest everywhere (Alpine 6.6.14-0-virt, consistent across all
surfaces and provable from the bzImage's extractable symbol
list on this box), the union ELF measure is byte-exact honest
and the 3888..4096 band holds at demand 207, firstness holds,
the impl's own 8 pins are honest. What fails is again the
narrative surface: the `fok` stage is misdescribed as a kill
on four surfaces while the persona code, the probe's own
record, and the wire all say mark-cloexec; the fence story's
"baseline 184/203" is falsified at the named commit (the real
measure there is 188/207) and the claimed per-segment delta
story is invented; and the evidence record carries smaller
internal slips.

## Re-derived TRUE (the lane's substantive claims all hold)

- **Merge identity + window.** `8c36d0a9b` is a two-parent
  merge of `755ac52c9` + `6e294564c`; the diffstat measures
  exactly the lane's surface: `.gitignore` +6, TRACK-U +1,
  doc +217, `init/src/loader.rs` +1/-1 (one-line clause graft
  on the mega-line -- the arm holds 5_292), lib.rs +21/-1
  (MODS + ROWS + END + cell arm), pin +427, pack.sh +96
  (100755), init.c +729, uart.h +119, linux_leg.rs +61/-0, the
  10 `kernel/logs/w25-close-range/` evidence files, sidecar
  +200. ZERO kernel/src/shared/libveridian/pm bytes.
- **Carrier identity + clean run.** The committed log is
  101,204 lines, sha256
  `1ad013e2b99cd8213ccbe2af18e459224524183d92f583ef6298f83b111ff0ca`
  == `iter1_log_sha256` in its cmd.txt
  (`iter1_terminal_marker=observed`, `marker_misses=0`,
  `exit_status=0`, nested-VMX-KVM-Intel, smp1, m768).
  Teardown `:101204` = `[vmm_smoke] exiting`.
- **All 22 marks present, singleton, `ok=1`, in stage order.**
  `:32949 w25cr ini pid=1 ppid=0 ok=1` -> `:53120 w25cr cnt
  cr=17 op=13 fx=26 ch=2 ok=1` -> `:55697 w25cr all <21 names>
  ok=1`; zero `w25cr fail`, zero `eno`. Census `:101195 w25cr
  done:` all 22 counters =1 + the four ledger fields, strictly
  after the honestly-zero `w25mp done:`/`w25qc done:` tails
  (neither persona booted this run).
- **Door ledger exact, three ways.** Call-site recount in the
  committed init.c: 17 close_range doors / 13 opens / 26
  parent F_GETFD / 2 children -- the wire's `cnt` mark. Host
  strace recount matches door-for-door (the `usf`
  unfinished+resumed pair counts once; the clone sibling's
  wait4 -ECHILD is a wire-tolerated non-issue since the
  verdict travels the pipe).
- **Kernel semantics verified against uapi + wire.** nr 436,
  UNSHARE=(1<<1), CLOEXEC=(1<<2) (host close_range.h);
  fd>max_fd and out-of-mask flag words -> -EINVAL; UNSHARE
  copies-then-closes on the private table; CLOEXEC marks;
  the combination is legal and marks (does not kill);
  unconditional since 5.9 (no config gate). The committed
  bzImage's gzip stream (offset 16057, 33,856,000 bytes out)
  carries `__x64_sys_close_range` once -- the lane's
  "extracted symbol list" provenance VERIFIES here.
- **Persona + pack byte-exact deterministic.** gcc rebuild sha
  `c57a6168cddee45bf2d1ea6eb8f88c22772b1a72ca51b5c32d08aa2531c6a7a0`,
  cpio sha `8c12bf8430d7ffc260968f90ff32a146894596bb21bb0e5cf79448e1e380beed`
  -- both byte-exact vs the sidecar's records.
- **Union ELF re-measure, five commits.** dispatch-verbatim
  FEATURED build: a742a967d 189/208 sha `732b61d4..`
  (byte-exact vs rev-w25-mempolicy's recorded parent
  measure); 2dcf8d5df 188/207 sha `bfbd4049..` (byte-exact vs
  the same review's tip measure); 755ac52c9 188/207 sha
  `e51156ab..`; 6e294564c 188/207 sha `5447221a..` -- the
  lane's recorded union sha, BYTE-EXACT; 8c36d0a9b 188/207
  sha `2d84fe5f..`. Armed band `stage_span { 3888, 4096 }`
  = 208 slots; demand 207 HELD.
- **Census machinery honest.** `W25CR_STAGES` packed blob +
  `W25CR_CTRS [AtomicU64;26]` + the shared prefix-scan arm at
  both flush sites (`{site}.find("w25cr ")` +
  `starts_with(name) && next == ' '`) + `w25qc_dec_field`
  reuse (:11582) + loop-driven done print after the mp block.
  Fail-alias is structurally impossible; the `w25xz` hush
  lines carry no `w25cr ` prefix.
- **Firstness verified.** Zero close_range/CLOSE_RANGE/nr-436
  hits at parent 755ac52c9 outside build-log noise --
  corpus-virgin claim holds; disjoint from w25-fd's
  dup2/close legs.
- **Provenance consistent.** Every surface says Alpine
  6.6.14-0-virt, matching the wire uname at :7240 -- the
  F-W25MP-REV-1 class is not repeated.
- **Conflict-marker audit clean; fmt/ASCII clean; the impl's
  8 pins are honest.**

## Findings -- falsified surfaces (all nn class; none touch the
kernel semantics or the wire's honesty)

- **F-W25CR-REV-1 (nn) -- `fok` narrated as a kill on four
  surfaces; the real semantics is mark-cloexec.** The staged
  call `close_range(9,9, UNSHARE|CLOEXEC)` unshares the table
  and marks fd 9 FD_CLOEXEC -- the fd stays OPEN until the
  exec'd instance drops it. Persona comment :368-370 states
  this correctly ("the table is unshared and fd 9 gets marked,
  not closed (F_GETFD = 1 = open + FD_CLOEXEC)"); the probe's
  own record `:44 P fok rc=0 g9=1` shows the mark; the wire
  `w25cr fok rc=0 g9=1` (:43087) and `exc m=0000043f` (:45461,
  fd9 gone only post-exec) prove it. But the authored
  surfaces narrate a kill: doc :67-68 "the legal flag
  combination kills fd 9 (measured rc=0)"; TRACK-U :1477
  "`fok` UNSHARE|CLOEXEC kill"; pin header :21-22 "`fok`
  UNSHARE|CLOEXEC combo kill"; host-probe.log :67 "fok:
  close_range(9,9, UNSHARE|CLOEXEC) -> 0; fd9 dead." -- the
  probe log even contradicts its own :44 record three
  paragraphs apart. FIXED state: no surface describes fok as
  closing/killing fd 9; the mark-cloexec semantics is what
  they must say.
- **F-W25CR-REV-2 (nn) -- the fence story's baseline is
  falsified at the named commit and the delta story is
  invented.** Four surfaces record "clean-tip baseline 184
  PT_LOAD (157+17+10) demand 203" measured at tip `2dcf8d5df`
  plus "grew LOAD1 157 -> 160 and LOAD3 10 -> 11 -> 188":
  `init/src/loader.rs` clause `Re-aim (w25-close-range,
  FEATURED re-measure)`, `kernel/logs/solo-integration/
  w25-close-range.cmd.txt` :118-124, `TRACK-U-NATIVE-USERLAND
  .md` :1477 "vs baseline 184/203", `kernel/logs/
  w25-close-range/host-probe.log` :170-173. The byte-exact
  rebuild at 2dcf8d5df measures **188 PT_LOAD / demand 207**
  (sha `bfbd4049b4d4c2501a48d02836f68bbbf27300367d09d2607d41f5908de6fa0d`
  -- the identical ELF rev-w25-mempolicy recorded there).
  The true delta is ZERO PT_LOAD pages (the census machinery
  absorbed in existing slack; the lane's own union sha
  `5447221a..` reproduces byte-exact at 188/207). 184/203
  never existed in this lane's ancestry: the pre-mempolicy
  tip measured 189/208 and the whole post-mempolicy chain
  measures 188/207 -- the number is grafted from the earlier
  wave era's propagated baseline story (the F-W25FA-REV-1
  graft-attach class). The armed band still HELD; only the
  record is false. FIXED: the baseline reads the re-measured
  188/207 (or carries an honest provenance), and the
  invented "157 -> 160 / 10 -> 11" delta is gone.
- **F-W25CR-REV-3 (nn) -- evidence-record slips in
  host-probe.log + the pack header's coined flag name.**
  host-probe.log :72-73 reads "the CLOEXEC-marked fd8 is gone"
  -- both fd8 and fd9 were marked and both drop from the
  0x43f bitmap; singling out fd8 misstates the witness.
  :163-164 attributes the 2 extra opens to "the exc/usf legs"
  -- the strace shows both opens are the usf leg's f1/f2
  (:137-138); exc contributes zero opens. And
  pack-w25-close-range-initramfs.sh :7 names the refusal
  words "UNMARKED|CLOEXEC|high-bit" -- "UNMARKED" is not a
  flag; the staged words are bit0 (0x1), bit3 (0x8), bit31
  (0x80000000). FIXED: the probe record names both marked
  fds, attributes the opens to usf, and the pack header
  stops coining a flag name.

## Evidence tree

`kernel/logs/rev-w25-close-range/`:

- `elf-remeasure.txt` -- five-commit FEATURED union ELF
  rebuild (a742a967d/2dcf8d5df/755ac52c9/6e294564c/8c36d0a9b)
  with verbatim readelf tables + shas; baseline falsification
  and byte-exact union confirmation.
- `source-audit.log` -- merge window/diffstat recount,
  door-ledger recount three ways, emit discipline, firstness,
  conflict-marker audit, provenance scan, fmt/ASCII, pin
  count.
- `kernel-semantics.txt` -- nr 436 + uapi flags vs
  close_range.h, __close_range semantics per leg, the
  bzImage kallsyms extraction (gzip@16057), wire-vs-kernel
  agreement.
- `evidence-slices.log` -- line-numbered carrier slices
  (uname :7240, marks :32949..:55697, cnt :53120, census
  :101193-195, teardown :101204) + probe/dry-run slices with
  the contradictions marked.
- `pack-rerun.txt` -- init sha c57a6168 + cpio sha 8c12bf84
  byte-exact re-derivation.
- `paired-suite-base.log` / `paired-suite-head.log` /
  `failed-base.txt` / `failed-head.txt` / `headonly-comm.txt`
  / `healed-comm.txt` -- paired r01a-host suite, base =
  detached review base `8c36d0a9b` (the reviewed merge as
  landed) vs head = this review's tip.

## Paired suite comm

Paired `r01a-host` runs (cd /tmp, `RUST_MIN_STACK=16777216`,
`R01A_HOST_REPO_ROOT=<wt>`, per-leg `CARGO_TARGET_DIR`,
`--lib`): base = detached `8c36d0a9b`; head = this review's
tip. Base result: **12126 passed / 1002 failed** (293.62s);
head result: **12135 passed / 1005 failed** (272.67s) -- +9
pass / +3 fail = this review's 12 tests exactly. Head-only
reds (comm -13): exactly the three `defect_*` expected-red
pins (`defect_F_w25cr_rev{1,2,3}_*`) -- NOTHING else; see
`headonly-comm.txt`. Base-only reds (comm -23): NONE -- see
`healed-comm.txt` (empty). The ambient red wall class is
unchanged at both ends. The 9 green re-derivation pins all
pass; the `defect_*` pins assert the FIXED state -- they go
green only when a corr leg lands the heals. Zero impl-pin
reds attributable to this lane.

## Non-defects checked and cleared

- `w25mp done:`/`w25qc done:` all-zero tails -- neither
  persona was booted in this run; the counters honestly read
  zero (same disposition as the sibling review).
- The host probe's `usf` leg runs the mirror direction
  (child closes, parent keeps) vs the guest's parent-calls
  direction -- disclosed in the probe log :75-80; the wire
  and the strace both cover the shared-table semantics. Not
  a finding.
- The dry-run's `mounts=5` vs the guest's `mounts=0` -- the
  -Urn sandbox refuses devtmpfs/sysfs mounts the guest
  accepts; disclosed variance, not a finding.
- The dry-run patches (emit fd dup2'd to 300, `top` bounded
  3..99 vs ~0U) are the recorded host-only adaptations --
  the wire and the unbounded persona are consistent. Not a
  finding.
- `wait4(3) = -1 ECHILD` on the clone sibling -- the sibling
  is not waitable by design; the persona's verdict travels
  the pipe, not wait4. Not a finding.
- The `(extracted symbol list)` provenance claim -- VERIFYING
  on this box (gzip@16057, `__x64_sys_close_range` x1), where
  the sibling review could only mark its variant
  unverifiable-here. Not a finding.
- The `nid` "not-in-range repeat" phrasing -- the stage is a
  repeat close on a dead-but-in-range element; loose but
  defensible naming, not falsified. Not a finding.

## Corrective addendum (corr-w25-close-range)

Written after the findings above; nothing in them was
edited. Lane `corr/w25-close-range` off `wave1/integration`
tip `e6d787b1d` (this review's own merge tip); pin file
`kernel/tests/r01a-host/src/r_corr_w25_close_range.rs`;
corr doc `docs/tracku/CORR_W25_CLOSE_RANGE.md`.

| id | status | closure |
|---|---|---|
| F-W25CR-REV-1 | CLOSED | All four surfaces now narrate mark-not-kill: the lane doc `fok` bullet, the TRACK-U `| w25-close-range |` impl row, the impl pin's `//!` header, and host-probe.log now read UNSHARE|CLOEXEC unshares the table and marks fd 9 FD_CLOEXEC -- fd 9 stays open (wire `g9=1`) until the exec'd instance drops the marked pair (`exc m=0000043f`). The "kills fd 9" / "UNSHARE|CLOEXEC kill" / "combo kill" / "fd9 dead" phrasings are gone. |
| F-W25CR-REV-2 | CLOSED | All four surfaces now record the true clean-tip measure: 188 PT_LOAD (160+17+11) demand 207 at the named tip `2dcf8d5df` (sha256 `bfbd4049..` -- the identical ELF rev-w25-mempolicy recorded), with the union's ZERO PT_LOAD growth (sha256 `5447221a..` byte-exact) standing in place of the invented LOAD1/LOAD3 delta -- loader.rs clause-text inside the `limit: 4096` mega-line (the armed literal itself untouched -- the band was already right), the impl sidecar fence paragraph + an explicit heal note, the TRACK-U impl row, and host-probe.log. Note on the defect pin: `defect_F_w25cr_rev2_baseline_falsified`'s loader.rs re-anchors are unsatisfiable post-fix -- `!loader.contains("184 PT_LOAD")` and `!loader.contains("demand 203")` needle foreign lanes' own honest provenance clauses (the ext-cfgspace union's true 184/203 measure, the w25-aio + w25-perf-event demand-203 records, the corr-w25-perf-event F-7 heal note). The pin stays red at both ends by construction -- integrator-owned (same class as corr-w25-acct's `!leg.contains("w25sh")` re-anchor); the finding's actual surfaces are verified cured and every surviving occurrence is re-derived as foreign in `corr_rev2_true_baseline_healed`. |
| F-W25CR-REV-3 | CLOSED | host-probe.log's post-exec line now names both marked fds -- "the CLOEXEC-marked pair fd8 (cem) and fd9 (fok) is gone" (both drop from `exc m=0000043f`); the 2 extra opens are attributed to the usf leg alone (strace f1=5 f2=6; exc contributes zero opens); the pack header names the real bit-0/bit-3/bit-31 flag words `0x1/0x8/0x80000000` instead of the coined "UNMARKED". |

Defect pins: `kernel/tests/r01a-host/src/r_rev_w25_close_range.rs`
frozen verbatim -- `defect_F_w25cr_rev1_fok_kill_narrative` and
`defect_F_w25cr_rev3_evidence_slips` flip green on the healed
surfaces; `defect_F_w25cr_rev2_baseline_falsified` stays red at
both ends (born-broken loader.rs re-anchors, classified above);
the review file was never touched.

Paired gates in `kernel/logs/corr-w25-close-range/`; verbatim
tails in `kernel/logs/solo-integration/corr-w25-close-range.cmd.txt`.
No carrier re-run was owed: every heal lands on
record/narrative surfaces and the union measure was already
honest (PT_LOAD delta 0 -- the FENCE directive).
