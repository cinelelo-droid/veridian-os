# REVIEW w25-madvise (hostile review lane)

Scope: the merged `w25-madvise` chain (the first dedicated
madvise(2) e2e leg: private-anon MADV_DONTNEED zero-fill +
refill + repeated DONTNEED, the WILLNEED/RANDOM/SEQUENTIAL/
NORMAL advisory doors, MADV_FREE with the unspecified
post-state recorded verbatim not asserted, the MAP_SHARED file
leg's DONTNEED (page cache retains the dirty map-writes), the
-EINVAL pair + -ENOMEM refusal door, munmap teardown; census
`w25mad`). Merge point: `7c14079c5` on `wave1/integration`
(parents `91283b8ca` integration / `52cb25d89` lane tip; the
lane authored two commits `30235aace` + `52cb25d89` on
`91283b8ca`). Review tree: `7c14079c5` itself. Review-only: no
`vmm_smoke`, `kernel/src`, `init/src`, `tools`, or impl-pin
edits were made by this lane.

VERDICT: **REVISE -- 0C/0M/0m/3nn**

Three nits, all record-honesty defects in the record surfaces:
a fabricated `map+0x123` call literal in the sidecar's eiu
gloss (committed code is `map + 1`), an "all the `w25**` done:
lines zeroed" foreign-census sweep falsified by `w25rtc`'s
device-ambient nonzero counters and `w25mf`'s u64::MAX
sentinels on the same run, and the `| w25-madvise |` ROWS
admit parked pair-adjacent after `| w25-mremap |` instead of
its sorted slot. Every load-bearing claim re-derived clean:
merge identity + exact 20-file scope, all nineteen sidecar
needle offsets byte-exact, every mark field decode verbatim,
both FNV checksums recomputed from the documented formula,
emit-after-check line by line, the census machinery (22 decls
/ 19 arms x2 sites / dec_field x6 / done print order), the
persona door ledger (11 madvise / 2 mmap / 2 munmap), the pack
script mode + byte-exact init AND cpio reproduction, the
stage_span armed cell + clause re-derived by independent ELF
rebuild on this merged tree, and the host-kernel probe
reproduced on this box (every door's semantics real-kernel-
true).

## Verified (re-derived, not trusted)

1. **Merge identity + scope.** `git rev-list --parents` on
   `7c14079c5` gives parents `91283b8ca` + `52cb25d89`; subject
   `Merge pull request #561 from cinelelo-droid/feat/w25-madvise`.
   The lane-authored window `91283b8ca..52cb25d89` touches zero
   kernel/src/shared/libveridian bytes; the merge-side window
   `91283b8ca..7c14079c5` adds exactly the twenty sanctioned
   files -- the seventeen lane-authored ones (.gitignore,
   TRACK-U, lane doc, loader.rs armed-cell clause, sidecar,
   carrier .log+.cmd.txt, comm-head-only/healed + suite
   base/head snapshots, lib.rs, impl pins, pack script, persona
   .c, door .h, linux_leg.rs) plus the merge's own
   `heal (integrator)` resolution on the three superseded
   sibling pins (r_w25_mremap, r_w25_scm_rights,
   r_rev_w25_scm_rights: armed literal 4068 -> 4069 -- the
   merge message declares them). The lane's only init/src edit
   is the armed-cell mega-clause (comment text + the `limit:`
   literal).
2. **Carrier identity.** `carrier-release.host-smp1-m768.log`:
   100,330 lines, sha256
   `d58b0e95cae437557b87fd6cd7481ffcebf05f39678c2505bcc999f0ff1e6a44`
   == the `.cmd.txt`'s `iter1_log_sha256`; terminal marker
   `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT` is the
   last line (:100330); `marker_misses=0`, `exit_status=0`.
3. **All nineteen sidecar needle offsets byte-exact.** The
   `w25rz` hush preamble (:30306 printk-mute rc=1, :31222
   echo-off n/a, :31993 mounts=4) then the nineteen counted
   `w25mad` marks in wire order: ini :33073 -> map :34329 ->
   fil :35582 -> dnt :36592 -> rfi :37844 -> dn2 :38854 ->
   wil :39885 -> rnd :40899 -> seq :41912 -> nrm :42926 ->
   fre :43940 -> shm :45704 -> sdn :46938 -> eib :47885 ->
   eiu :48833 -> enm :49781 -> unm :50662 -> cnt :51808 ->
   all :54847 -> census `w25mad done:` :100322. Every mark is
   a singleton; zero `w25mad fail ` occurrences (the park door
   never fired).
4. **Field decodes.** ini pid=1 ppid=0 (the static /init is
   pid 1); map ptr=00007f76f6b73000; fil ck=9dd1080e82d90383
   and rfi ck=b9eb167590f38383 -- both FNV-1a checksums
   recompute byte-exact on this session from the persona's
   documented fill `b[i] = (u8)(i*0x9e+0x3d) ^ salt` (fil
   salt 0x00, rfi salt 0x5a); dnt/dn2 rc=0 z=1 (private-anon
   zero-fill); wil/rnd/seq/nrm rc=0 pv=1 (advisory doors
   accepted, contents preserved); fre rc=0 zp=0 (post-state
   recorded verbatim, not asserted); shm fd=3 w=8192 fs=0
   ptr=00007f76f6b71000 b=1; sdn rc=0 z=0 mb=1 fb=0 (the
   shared page cache retains dirty map-writes); eib/eiu
   rc=-22; enm rc=-12; unm u=2; cnt mv=11 mm=2 um=2; all-ones
   aggregate on the done line.
5. **Emit-after-check, line by line.** Every `w25mad <stage>`
   emit block is preceded by its `v_*` verdict computation in
   init.c; every failure path parks through `fail()` (the only
   `w25mad fail ` producer -- emits the stage name after the
   parked verdict and can never alias a counted prefix);
   `w25rz` marks emit under the uncounted prefix so hush can
   never bend a counted census.
6. **Census machinery** (`vmm_smoke/src/linux_leg.rs`):
   `w25mad_dec_field` :11129 (a digit-parse mirror of
   `w25mr_dec_field`); 22 counter decls :13863-13886 (19 stage
   + mv/mm/um ledgers); 19 unguarded `contains("w25mad <stage>
   ")` arms at the THR-line drain :18777-18834 AND a
   byte-identical set in the tail-flush pending-line mirror
   :24801-24858; mv/mm/um dec_field parses at both sites;
   `w25mad done:` print :27629 strictly after `w25mr done:`
   :27568 in source order (chronological append only). The
   `w25ma`/`w25mad` prefixes do not alias (mount-api's own).
7. **Persona door inventory.** 11 `w25mad_madvise(` call sites
   (dnt :264, dn2 :301, wil :326, rnd :341, seq :356,
   nrm :371, fre :391, sdn :466, eib :505, eiu :516, enm :528)
   each `n_mv++`; 2 mmap (:236, :423) each `n_mm++`; 2 munmap
   (:543, :546) each `n_um++`; the cnt mark self-checks
   `n_mv == 11 && n_mm == 2 && n_um == 2` at :569. The uart.h
   ABI binds the real x86_64 constants (madvise=28, fsync=74;
   mmap=9/munmap=11 inline in the w25mad_sc6/w25_sc2 wrappers;
   MADV_* = 0/1/2/3/4/8; EINVAL=22 ENOMEM=12;
   UNMAPPED_VA=0x700000000000 under the 47-bit TASK_SIZE and
   disjoint from the sibling 0x600000000000 band).
8. **stage_span chain.** Armed cell `base: 3888, limit: 4069`
   on the mega-clause; lane clause verbatim: 164 PT_LOAD
   (137+16+11) = demand 181, band 3888..4069, limit
   4068->4069, sha `86cafc0b...`. Independent rebuild on this
   merged tree reproduces sha `86cafc0bb167b0c53e96ebc4beaece
   1aef02047fb90167535b91bcc79b1426ec` BYTE-EXACT; readelf
   LOADs 0x89000->137 + 0xf3e8->16 + 0xa9c8->11 = 164 pages =
   demand 181 == band capacity; fence headroom 4069..4096
   untouched. Evidence: `stage-span-measure.txt`.
9. **Pack + persona.** `pack-w25-madvise-initramfs.sh` git
   index mode 100755; verbatim re-run on this tree emits BOTH
   recorded shas byte-exact: init `48251ed2edbf...` and cpio
   `6f3a50721617...` -- the persona + toolchain + packer are
   provably the lane's own (contrast F-W25SR-REV-1, where the
   recorded init sha was stale). Evidence: `pack-rerun.txt`.
10. **Host-kernel probe.** On this box (Linux 6.8.0-1061-aws),
    raw SYS_madvise reproduces every claimed door: unaligned
    `map+1` -> EINVAL, never-mapped `0x700000000000` ->
    ENOMEM, advice=99 -> EINVAL, private-anon DONTNEED ->
    contents zeroed, MAP_SHARED-file DONTNEED -> dirty
    map-writes retained. Real-kernel-true. Evidence:
    `host-probe.txt`.
11. **Foreign census state.** `w25ma done:` :100315 and
    `w25mr done:` :100321 print honest zeros (the sidecar's
    named examples); `w25rtc done:` :100271 carries
    device-ambient nonzeros (idx=32 drd=30 dwr=2 uip=6
    bcd=19 sts=5); `w25mf done:` :100275 prints u64::MAX
    never-staged sentinels verbatim. See F-2.
12. **Bookkeeping.** TRACK-U row `| w25-madvise |` at file
    END; lib.rs MODS insert `r_w25_madvise` sorted (before
    `r_w25_memfd_seal`), END decl appended; sidecar
    `w25-madvise.cmd.txt` present; .gitignore +2 negations;
    `comm-head-only.txt` = the 12-line own + ambient set (3
    own + 8 foreign bookkeeping + 1 mremap stage_span), all
    nine foreign `review_bookkeeping` entries verified
    red-at-base via `suite-base-5594-failed.txt`;
    `comm-healed.txt` empty; all authored files ASCII-clean;
    `successor_admits` holds for both the decl and the ledger
    row. Rustfmt on `r_w25_madvise.rs`: clean.

## Findings

- **F-W25MAD-REV-1 (nn)** -- the sidecar's eiu leg gloss
  (`w25-madvise.cmd.txt` :103) names `madvise(map+0x123, ...)`
  for the unaligned-addr door, but the committed persona calls
  `w25mad_madvise(map + 1, 8192, W25MAD_MADV_DONTNEED)`
  (init.c :515). The door is real -- the host probe earns
  EINVAL from `map+1` -- but the literal in the record is
  fabricated. Expected-red pin:
  `defect_1_w25mad_rev1_eiu_offset_fabricated`.
- **F-W25MAD-REV-2 (nn)** -- the sidecar's foreign-census
  sweep (:172-176) claims "the `[vmm_smoke] w25** done:` lines
  zeroed" on this run. The named examples are honest
  (`w25ma`/`w25mr` all-zero), but `w25rtc done:` :100271
  carries device-ambient nonzero counters (idx=32 drd=30
  dwr=2 uip=6 bcd=19 sts=5) and `w25mf done:` :100275 prints
  u64::MAX never-staged sentinels -- neither disclosed. The
  universal claim does not survive its own log
  (F-W25SR-REV-3 class). Expected-red pin:
  `defect_2_w25mad_rev2_foreign_sweep_ambient`.
- **F-W25MAD-REV-3 (nn)** -- the `| w25-madvise |` ROWS admit
  (lib.rs :13533) sits pair-adjacent after `| w25-mremap |`
  under a "pair-adjacent" comment, but every other impl row is
  at its sorted position -- sorted order puts `| w25-madvise |`
  before `| w25-memfd-seal |`. The lane's own MODS admit
  `r_w25_madvise` IS sorted, so the two admits disagree;
  pair-adjacent is the rev/corr convention relative to an
  impl's own row, not a license for an impl row to glom onto
  a different impl row (F-W15ED-REV-6 class -- that defect's
  corr reseated the admit to sorted position). Expected-red
  pin: `defect_3_w25mad_rev3_rows_unsorted`.

## Gates

- `vmm_smoke` check: the pin file + lib admits compile inside
  the r01a-host suite (head leg below).
- Paired r01a-host suite (cd /tmp, RUST_MIN_STACK=16777216,
  R01A_HOST_REPO_ROOT=<wt>, per-leg CARGO_TARGET_DIR):
  base (detached `91283b8ca` worktree) 11404 passed /
  873 failed / 19 ignored; head (this lane's tree)
  11425 passed / 879 failed / 19 ignored. Head-only reds
  (suite-failed-diff.txt): the three defect_* pins
  EXPECTED-RED, carrier_identity_verbatim (a stale-build
  artifact -- the leg compiled the pin before the
  `iter1_log_sha256=` needle fix landed; the serial re-run
  reports 16 passed / 3 failed = only the defect_*), and
  three foreign supersession literals the merge leaves on
  the cell it supersedes (two of them red in the lane's own
  snapshots too). Healed: one pdptr pin, committed-delta
  only. See suite-comm.txt.
- `bash tools/check-abi-freeze.sh`: verbatim tail in
  abi-freeze.txt -- final `PASS: frozen surface identical`
  (the @240cc1078e09 FAIL line is the disclosed pre-existing
  base-walk hiccup this lane did not author).
- `rustfmt --edition 2021` on r_rev_w25_madvise.rs: clean.
- US-ASCII scan on all authored files: clean.

## Evidence

`kernel/logs/rev-w25-madvise/`: evidence-slices.log (verbatim
mark slices + census + foreign state), source-audit.log
(persona door sites + census machinery line numbers +
stage_span clause text), pack-rerun.txt (verbatim pack output
+ measured shas), host-probe.txt (the real-kernel door
probe), stage-span-measure.txt (the merged-tree union ELF
rebuild), sidecar-literals.txt (the three falsified literals
vs ground truth), base-failed.txt / base-suite.log /
head-failed.txt / head-suite.log / suite-comm.txt /
suite-failed-diff.txt (the paired suite legs), abi-freeze.txt
(the freeze tail).

## Corrective addendum (corr-w25-madvise)

Closed lane-side by `corr/w25-madvise` (PR
`corr-w25-madvise: x3` base `wave1/integration`); the two
sidecar fixes land on the impl sidecar
`kernel/logs/solo-integration/w25-madvise.cmd.txt` at
exactly the flagged sites and the ROWS reseat lands in
`kernel/tests/r01a-host/src/lib.rs` -- the defect pins
assert the FIXED states verbatim and flip green on that
branch. Zero kernel/src, shared, libveridian, vmm_smoke,
init, pm, or tools bytes were touched; this review doc's
findings stand verbatim (this section is append-only).
The lane's own re-derivations reproduce the review's
measurements: the eiu leg in `w25-madvise-init.c` calls
`w25mad_madvise(map + 1, 8192, W25MAD_MADV_DONTNEED)`
verbatim between the eib and eiu emits, the host-kernel
madvise door probe re-compiled and re-run on the corr box
again measures `unaligned(map+1): r=-1 errno=22`, and the
frozen carrier's `w25rtc done:` / `w25mf done:` lines
re-parse to the same ambient counters and -1 sentinels.

| id | status | closure |
|----|--------|---------|
| F-W25MAD-REV-1 | CLOSED | the sidecar eiu bullet now records `madvise(map + 1, 8K, DONTNEED)` with an explicit correction note; the fabricated offset is fully gone |
| F-W25MAD-REV-2 | CLOSED | the foreign-census sweep scopes its zero-claim to mark-driven counters and names `w25rtc`'s device-ambient counters (`idx=32 drd=30 dwr=2 uip=6 bcd=19 sts=5` verbatim) plus `w25mf`'s -1 sentinels in-window |
| F-W25MAD-REV-3 | CLOSED | the `| w25-madvise |` / `| w25-madvise-rev |` ROWS pair reseated to the sorted slot before `| w25-memfd-seal |` under a bracket Re-aim comment; the mremap pair is contiguous again |

Defect pins: `defect_1_w25mad_rev1_eiu_offset_fabricated`,
`defect_2_w25mad_rev2_foreign_sweep_ambient`,
`defect_3_w25mad_rev3_rows_unsorted` in
`kernel/tests/r01a-host/src/r_rev_w25_madvise.rs` -- all
three green on the corr branch (paired base-vs-head suite
comm, verbatim under `kernel/logs/corr-w25-madvise/`).
