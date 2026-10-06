# REVIEW w25-fadvise (hostile review lane)

Scope: the merged `w25-fadvise` chain (the first
posix_fadvise(2)/fadvise64(2) e2e leg: a real scratch file on
the writable rootfs with a 16 KiB pattern write + whole-file
pread64 baseline, the six POSIX_FADV_ whole-file advisory
doors, the ranged offset+len WILLNEED/DONTNEED doors, the
whole-file len-0 DONTNEED, the -EINVAL/-EBADF/-ESPIPE refusal
trio, the O_WRONLY acceptance door, close teardown; census
`w25fa`). Merge point: `a9982b19b` on `wave1/integration`
(parents `901c0cade` integration / `75625510a` lane tip; the
lane authored three commits `3ffd04f2c` + `157b89e55` +
`75625510a` on `54880b850`). Review tree: `a9982b19b` itself.
Review-only: no `vmm_smoke`, `kernel/src`, `init/src`,
`tools`, or impl-pin edits were made by this lane.

VERDICT: **REVISE -- 1C/0M/0m/4nn**

One critical and four nits. The critical: the stage_span
clause's recorded "merged-tip" union-ELF measure is the
LANE-TIP's (sha256 `f95cacf4..` reproduces byte-exact on
`75625510a`, a tree carrying zero `w25pp` census arms), and
the true merged-tip ELF rebuilds to `fa505229..` = 167
PT_LOAD pages = demand 184 -- one slot past the armed
`limit: 4071` (band 3888..4071 = 183 slots), so the belt
`stage >= spec.stage_span.limit` denies the 184th demand
page on the merged tip. The nits: the sidecar's
foreign-census sweep claims every `w25** done:` line zeroed
(falsified by `w25rtc`'s device-ambient counters and `w25mf`'s
u64::MAX sentinels on the same run), the `| w25-fadvise |`
ROWS admit parked pair-adjacent after `| w25-madvise |`
instead of its sorted slot before `| w25-fanotify |`, the
TRACK-U row miscounts "7 tests" (the committed pin file
carries 8 and the sidecar itself records "8 passed"), and the
"six POSIX_FADV_ advisory doors" parenthetical names five
(omitting DONTNEED, the door dnt/wdn actually exercise).
Every load-bearing claim otherwise re-derived clean: merge
identity + exact 17-file scope, all eighteen sidecar needle
offsets byte-exact, every mark field decode verbatim, the
FNV-1a checksum recomputed from the documented formula,
emit-after-check line by line, the census machinery (23
decls / 18 arms x2 sites / dec_field x5 x2 / done print
order), the persona door ledger (12 fadvise / 9 pread), the
pack script mode + byte-exact init AND cpio reproduction,
the base-carried TRACK-U drift disclosure (9 dropped END
rows, verified), and the host-kernel probe reproduced on
this box (every door's semantics real-kernel-true, including
the uart.h's documented-but-unwired sign-bit len door).

## Verified (re-derived, not trusted)

1. **Merge identity + scope.** `git rev-list --parents` on
   `a9982b19b93102bf3dbb0ad50599eba6d15d3776` gives parents
   `901c0cade` + `75625510a`; subject `Merge pull request
   #567 from cinelelo-droid/feat/w25-fadvise`; merge message
   declares "union: chronological splice x5 files; heal
   (integrator): grafted theirs' fadvise stage_span clause
   onto ours' ppoll superset chain, single mega-line armed
   limit: 4071". The lane-authored window
   `54880b850..75625510a` touches zero
   kernel/src/shared/libveridian bytes; the merge-side window
   `901c0cade..a9982b19b` adds exactly the seventeen
   sanctioned files -- the identical set (.gitignore,
   TRACK-U, lane doc, loader.rs armed-cell clause, sidecar,
   carrier .log+.cmd.txt, comm-head-only/healed + suite
   base/head snapshots, lib.rs, impl pin file, pack script,
   persona .c, door .h, linux_leg.rs). The lane's only
   init/src edit is the armed-cell mega-clause (comment text
   + the `limit:` literal).
2. **Carrier identity.** `carrier-release.host-smp1-m768.log`:
   97,860 lines, sha256
   `93beb959ad94b2039318a7cfd8bbaa4dbd8bfd96fb1f909c4e39f810cd0e1728`
   == the `.cmd.txt`'s `iter1_log_sha256`; terminal marker
   `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT` is the
   last line (:97860); `marker_misses=0`, `exit_status=0`,
   `iter1_terminal_marker=observed`; carrier host record is
   this box's own kernel (`6.8.0-1061-aws`).
3. **All eighteen sidecar needle offsets byte-exact.** The
   `w25rz` hush preamble (:30323 printk-mute rc=1, :31239
   echo-off n/a, :32010 mounts=4) then the eighteen counted
   `w25fa` marks in wire order: ini :33068 -> opn :34161 ->
   rd0 :35606 -> wil :36597 -> rnd :37589 -> seq :38581 ->
   nrm :39573 -> nrs :40564 -> rng :41556 -> dnt :42548 ->
   wdn :43539 -> eib :44465 -> ebf :45369 -> wro :46360 ->
   esp :47286 -> cls :48146 -> cnt :49490 -> all :52375 ->
   census `w25fa done:` :97851. Every mark is a singleton;
   zero `w25fa fail ` occurrences (the park door never fired).
4. **Field decodes.** ini pid=1 ppid=0 (the static /init is
   pid 1); opn fd=3 w=16384; rd0 rd=16384
   ck=f548178a92150383 -- the FNV-1a checksum recomputes
   byte-exact on this session from the persona's documented
   fill `b[i] = (u8)(i*0x9e+0x3d)` (offset
   1469598103934665603, prime 1099511628211, over 16384
   bytes); wil/rnd/seq/nrm/nrs rc=0 pv=1 (the five whole-file
   advisory doors accepted, contents preserved); rng/dnt rc=0
   pv=1 (ranged WILLNEED/DONTNEED over [4096,12288)); wdn
   rc=0 pv=1 (whole-file len-0 DONTNEED); eib rc=-22
   (advice 99), ebf rc=-9 (closed fd), esp rc=-29 (pipe);
   wro fd=4 rc=0 (O_WRONLY accepted); cls u=1; cnt fv=12
   op=3 wr=1 pr=9 cl=5; all-ones aggregate on the done line.
5. **Emit-after-check, line by line.** Every `w25fa <stage>`
   emit block is preceded by its `v_*` verdict computation in
   init.c; every failure path parks through `fail()` (the only
   `w25fa fail ` producer -- emits the stage name after the
   parked verdict and can never alias a counted prefix);
   `w25rz` marks emit under the uncounted prefix so hush can
   never bend a counted census.
6. **Census machinery** (`vmm_smoke/src/linux_leg.rs`):
   `w25fa_dec_field` :11164 (a digit-parse mirror of the
   sibling dec_field helpers); 23 counter decls :13981-14005
   (18 stage + fv/op/wr/pr/cl ledgers); 18 unguarded
   `contains("w25fa <stage> ")` arms at the THR-line drain
   :19039-19087 AND a byte-identical set in the tail-flush
   pending-line mirror :25197-25253; fv/op/wr/pr/cl
   dec_field parses at both sites; `w25fa done:` print :28144
   strictly after `w25mad done:` :28024 in source order
   (chronological append only). The ` op=`/`pr=`/`cl=` ledger
   needles are space-prefixed so they cannot alias the
   `opn=`/`pv=` stage fields.
7. **Persona door inventory.** 12 `w25fa_fadvise(` call sites
   (wil, rnd, seq, nrm, nrs, rng, dnt, wdn, eib, ebf, wro,
   esp) each `n_fv++`; 9 `w25fa_pread(` sites each `n_pr++`;
   3 opens, 1 write, 5 closes; the cnt mark self-checks
   `n_fv == 12 && n_op == 3 && n_wr == 1 && n_pr == 9 &&
   n_cl == 5` at :517-519 before emitting. The uart.h ABI
   binds the real x86_64 constants (pread64=17,
   fadvise64=221; FADV_NORMAL/RANDOM/SEQUENTIAL/WILLNEED/
   DONTNEED/NOREUSE = 0/1/2/3/4/5; EBADF=9 EINVAL=22
   ESPIPE=29).
8. **stage_span armed cell + clause, as committed.** Armed
   cell `base: 3888, limit: 4071`; the lane clause verbatim
   present (166 PT_LOAD (139+16+11) = demand 183, band
   3888..4071, limit 4069->4071, sha `f95cacf4..`). The
   clause's literals exist as committed -- the claim that they
   describe the merged tip is falsified (F-1): the recorded
   sha is byte-exact the LANE-TIP union ELF (rebuilt on
   `75625510a`), and the true merged-tip rebuild gives
   `fa505229..` = 167 PT_LOAD = demand 184 > armed 183.
   Evidence: `stage-span-measure.txt` (three rebuilds).
9. **Pack + persona.** `pack-w25-fadvise-initramfs.sh` git
   index mode 100755; verbatim re-run on this tree emits BOTH
   recorded shas byte-exact: init `a77daa2b80fe...` and cpio
   `35a9ccff56bf...` (init 11,000 B, matching the sidecar's
   initramfs census); gcc rebuild of the persona byte-exact
   (same init sha), `-Wall -Wextra` carrying only the shared
   w25-proc-uart.h unused-helper warnings every lane rides.
   Evidence: `pack-rerun.txt`.
10. **Host-kernel probe.** On this box (Linux
    6.8.0-1061-aws), raw SYS_fadvise64 reproduces every
    claimed door: all six POSIX_FADV_ values rc=0 with
    byte-identical re-reads, ranged WILLNEED/DONTNEED rc=0,
    whole-file len-0 DONTNEED rc=0, advice=99 -> -EINVAL,
    closed fd -> -EBADF, pipe end -> -ESPIPE, O_WRONLY ->
    rc=0 (the ABI carries no FMODE_READ gate), and the
    uart.h's documented-but-unwired "len with sign bit set ->
    -EINVAL" verdict also probes true. Evidence:
    `host-probe.txt`.
11. **Foreign census state.** `w25mad done:` prints an
    honest zero (the sidecar's named example); `w25rtc done:`
    :97799 carries device-ambient nonzeros (idx=32 ird=0
    drd=30 dwr=2 uip=6 bcd=19 sts=5); `w25mf done:` :97803
    prints u64::MAX never-staged sentinels verbatim. 62 of
    the 65 `w25* done:` lines are all-zero. See F-2.
12. **Novelty.** `git grep -l 'w25fa' 54880b850 --
    vmm_smoke/ tools/ kernel/tests/` returns empty; `fadvise`
    at base appears only in unrelated build logs -- first
    fadvise mark in the tree holds.
13. **Bookkeeping.** TRACK-U row `| w25-fadvise |` at file
    END (:1392); lib.rs MODS insert `r_w25_fadvise` sorted
    (:12461), END decl appended (:26192); sidecar
    `w25-fadvise.cmd.txt` present; .gitignore +2 negations;
    `comm-head-only.txt` = 42 lines (36 foreign scope guards
    + 5 union-supersession stage_span pins + the
    ext_cap_rights hatch-miswire exposure -- all three classes
    sanctioned per the sidecar's own classification);
    `comm-healed.txt` = the disclosed needle-contaminated
    `r_w25_madvise::lane_bookkeeping`; suite lists 895/936
    lines match the verbatim tails; all authored files
    ASCII-clean; `successor_admits` holds for both the decl
    and the ledger row. The base-carried TRACK-U drift (9
    committed END rows dropped at `54880b850`) is disclosed
    in the sidecar and verified integrator-owned.

## Findings

### F-W25FA-REV-1 (critical): the stage_span clause records a falsified merged-tip re-measure and the armed band under-covers true demand by one slot

`init/src/loader.rs` tail clause: "FEATURED union ELF
re-measured on this merged tree ... 166 PT_LOAD pages
(139+16+11) = demand 183, band 3888..4071 inside fence
headroom 4071..4096; limit 4069 -> 4071; merged-tip ELF
sha256 f95cacf43e41e2be6dbfdfb59a3d51f4c8285436a7d6fa17816ddf28766253bd".

Re-derived three ways on this session (verbatim RUSTFLAGS,
agent.ld link, `--features w22-virtio-console`,
`stage-span-measure.txt`):

- lane tip `75625510a` rebuilds to sha256 `f95cacf4..` --
  BYTE-EXACT the clause's "merged-tip" sha. That tree carries
  zero `w25pp` census arms (the lane branched pre-ppoll); its
  union is madvise + fadvise = 139+16+11 = 166 pages = demand
  183, and `limit: 4071` is correct FOR THAT TREE.
- merge base `901c0cade` rebuilds to sha256 `a99584b3..` =
  166 pages = demand 183 -- the ppoll-superset chain the
  graft landed on was ALREADY under-provisioned vs its own
  armed `limit: 4069` (181 slots), and its real demand
  happened to equal the lane-tip's count, masking the drift.
- the true merged tip `a9982b19b` rebuilds to sha256
  `fa505229b1cf..` = 140+16+11 = 167 PT_LOAD pages = demand
  184. The armed `limit: 4071` covers 183 slots
  (3888..4071); the belt `stage >= spec.stage_span.limit`
  denies the 184th demand page -- vmm_smoke census
  provisioning refuses at the merged tip. The merge message's
  "grafted theirs' fadvise stage_span clause onto ours' ppoll
  superset chain" carried the lane-frame measure verbatim and
  never re-measured the union it shipped. Same class as
  F-W25UF-REV-1 (critical there too: falsified merged-tip
  re-measure + one-slot under-cover); still armed wrong on
  `origin/wave1/integration` HEAD `487b25b25`.

FIXED state: `limit: 4072` (184 slots; fence headroom
4072..4096 holds) + a clause recording the true merged-tip
measure (167 PT_LOAD pages (140+16+11) = demand 184, sha
`fa505229..`) and honest provenance (grafted, then
re-measured on the union). Pin:
`defect_C_w25fa_rev1_stage_span_under_armed`.

### F-W25FA-REV-2 (nn): "the `[vmm_smoke] w25** done:` lines zeroed" -- falsified by w25rtc and w25mf

`w25-fadvise.cmd.txt` :165-167: "sibling lanes' censuses
print all-zero on this run (the `[vmm_smoke] w25** done:`
lines zeroed; e.g. `w25mad done: ini=0 ...` at :97850)".
The committed carrier carries nonzero sibling censuses:
`w25rtc done:` :97799 (idx=32 drd=30 dwr=2 uip=6 bcd=19
sts=5 -- the rtc leg's ambient probe counters) and `w25mf
done:` :97803 (twenty `18446744073709551615` = u64::MAX
never-ran sentinels + marks=0). 65 `w25* done:` lines total;
all-zero lines number 62 -- exceptions are w25rtc, w25mf,
and this lane's own w25fa. Same over-general claim class as
F-W25SR-REV-3 / F-W25MAD-REV-2 / F-W25IT-REV-5.

FIXED state: the claim scopes to the per-stage persona
censuses or names the exceptions. Pin:
`defect_n_w25fa_rev2_foreign_sweep_ambient`.

### F-W25FA-REV-3 (nn): the `| w25-fadvise |` ROWS admit sits pair-adjacent instead of sorted

lib.rs :13542 parks `| w25-fadvise |` pair-adjacent after
`| w25-madvise |` under a "pair-adjacent" comment -- and
`| w25-madvise |` itself is the F-W25MAD-REV-3 unsorted
admit, so this is the second instance of the anti-pattern.
Sorted order puts `| w25-fadvise |` before `| w25-fanotify |`
(:13494); the lane's own MODS admit `r_w25_fadvise` IS sorted
(:12461), so the two admits disagree. Pair-adjacent is the
rev/corr convention relative to an impl's own row, not a
license for an impl row to glom onto another impl row
(F-W15ED-REV-6 class). Expected-red pin:
`defect_n_w25fa_rev3_rows_unsorted`.

### F-W25FA-REV-4 (nn): the TRACK-U row records "7 tests" against 8 committed pins

TRACK-U :1392 pin cell ends "... stage_span re-aim +
docs/sidecar/bookkeeping; 7 tests |". The committed
`r_w25_fadvise.rs` carries 8 `#[test]` fns, and the lane's
own sidecar records "8 passed; 0 failed" verbatim. FIXED
state: the row records 8. Pin:
`defect_n_w25fa_rev4_tracku_test_count`.

### F-W25FA-REV-5 (nn): "the six POSIX_FADV_ advisory doors" enumerates five

The sidecar VERDICT (:23-26) and the TRACK-U row both read
"the six POSIX_FADV_ advisory doors (WILLNEED/RANDOM/
SEQUENTIAL/NORMAL/NOREUSE)" -- five names for six doors,
omitting DONTNEED, the semantically load-bearing door the
dnt and wdn stages actually exercise (and the doc :11 names
all six correctly). FIXED state: the enumerations name
DONTNEED (or drop "six"). Pin:
`defect_n_w25fa_rev5_six_doors_five_named`.

## Gates

- `vmm_smoke` check: the pin file + lib admits compile inside
  the r01a-host suite (head leg below).
- FEATURED union ELF rebuild x3 (verbatim RUSTFLAGS,
  `--features w22-virtio-console`): lane tip `f95cacf4..` /
  merge base `a99584b3..` / merged tip `fa505229..` -- the
  three-body proof behind F-1. Evidence:
  `stage-span-measure.txt`.
- Paired r01a-host suite (cd /tmp, RUST_MIN_STACK=16777216,
  R01A_HOST_REPO_ROOT=<wt>, per-leg CARGO_TARGET_DIR): base
  (detached `901c0cade` worktree, the merge's integration
  parent) 11466 passed / 884 failed / 19 ignored; head (this
  lane's tree) 11484 passed / 896 failed / 19 ignored.
  Head-only reds (suite-failed-diff.txt, 13): the five
  defect_* pins EXPECTED-RED + eight foreign stage_span
  supersession literals asserting the pre-fadvise armed
  `limit: 4069` / earlier union clauses the reviewed merge's
  4069 -> 4071 re-aim supersedes (ambient committed-delta
  reds). Healed (suite-healed-diff.txt, 1):
  r_rev_w20_pdptr_shadow::zero_unowned_production_bytes --
  the merge's own committed delta. All seventeen green pins
  pass at head. See suite-comm.txt.
- `bash tools/check-abi-freeze.sh`: verbatim tail in
  abi-freeze.txt -- final `PASS: frozen surface identical`
  (the @240cc1078e09 FAIL line is the disclosed pre-existing
  base-walk hiccup this lane did not author).
- `rustfmt --edition 2021` on r_rev_w25_fadvise.rs: clean.
- US-ASCII scan on all authored files: clean.

## Evidence

`kernel/logs/rev-w25-fadvise/`: evidence-slices.log (verbatim
mark slices + census + foreign state), source-audit.log
(persona door sites + census machinery line numbers + the
base-drift row check), pack-rerun.txt (verbatim pack output
+ measured shas), host-probe.txt (the real-kernel door
probe), stage-span-measure.txt (the three-way union ELF
rebuild), sidecar-literals.txt (the falsified literals vs
ground truth), base-failed.txt / base-suite.log /
head-failed.txt / head-suite.log / suite-comm.txt /
suite-failed-diff.txt (the paired suite legs), abi-freeze.txt
(the freeze tail).
## Corrective addendum (corr-w25-fadvise)

Lane `corr/w25-fadvise` (branched off
`origin/wave1/integration` tip `21bf28208` -- the tip
carrying this review's own merge, so no fuse was needed)
closes all five findings; the frozen `defect_*_w25fa_rev*`
pins assert the healed states and hold at this lane's
head. Closures keyed to the FIXED clauses verbatim.

| id | status | closure |
|----|--------|---------|
| F-W25FA-REV-1 | CLOSED | `init/src/loader.rs` mega-line carries the `Re-aim (corr-w25-fadvise, F-W25FA-REV-1 closure)` clause recording the true merged-tip `a9982b19b` union-ELF re-measure (167 PT_LOAD pages (140+16+11) = demand 184, sha256 `fa505229b1cf..`); the integrator had already armed `limit: 4072` at this review's merge (band 3888..4072 = 184 slots, fence headroom 4072..4096 holds); the falsified 4071-era clause stands verbatim as provenance (grafted, then re-measured on the union it shipped) |
| F-W25FA-REV-2 | CLOSED | the sidecar sweep scopes its zero-claim to mark-driven persona counters (62 of 65 `w25* done:` lines) and names both exceptions verbatim in-window: `w25rtc` device-ambient RTC probe counters (`idx=32 drd=30 dwr=2 uip=6 bcd=19 sts=5` at :97799) and `w25mf` u64::MAX never-staged sentinels (:97803), plus this lane's own w25fa |
| F-W25FA-REV-3 | CLOSED | integrator-healed at this review's merge: `| w25-fadvise |` sits at its sorted slot before `| w25-fanotify |` (seat comment "pair-adjacent seat superseded; reseated by integrator"); verified green at base, no lane edit owed |
| F-W25FA-REV-4 | CLOSED | the TRACK-U row records "8 tests" == the committed pin file's 8 `#[test]` fns (the sidecar's own "8 passed" now agrees with the ledger) |
| F-W25FA-REV-5 | CLOSED | both enumerations name all six doors: sidecar VERDICT `(WILLNEED/RANDOM/SEQUENTIAL/NORMAL/DONTNEED/NOREUSE)` and TRACK-U `WILLNEED/RANDOM/SEQUENTIAL/NORMAL/DONTNEED/NOREUSE` -- DONTNEED restored (the drop door the dnt/wdn stages exercise) |

Defect pins:
`defect_C_w25fa_rev1_stage_span_under_armed`,
`defect_n_w25fa_rev2_foreign_sweep_ambient`,
`defect_n_w25fa_rev3_rows_unsorted`,
`defect_n_w25fa_rev4_tracku_test_count`,
`defect_n_w25fa_rev5_six_doors_five_named` -- all five
FIXED states hold at this lane's head (F-3 was
integrator-healed at the review merge and verified green
at base; the other four healed by this lane's edits).
