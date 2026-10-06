# REVIEW w25-fsync-dir (hostile review lane)

Scope: the merged `w25-fsync-dir` chain (fsync(2)/fdatasync(2)
on directory fds e2e in the guest: mkdir + O_RDONLY|O_DIRECTORY
dirfd + in-dir O_CREAT file + fsync on the DIRECTORY fd with
the create's dirent read back byte-exact via getdents64 ->
rename + fdatasync(dirfd) -> unlink mutation + dirfd fsync +
gone/kept readback -> regular-fd fsync baseline -> the refusal
doors (-EBADF closed dirfd, -EINVAL pipe end, the MS_RDONLY
mount door) -> close/unlink/rmdir teardown; census `w25fsd` +
the fs/fd/dr/rn ledger). Merge point: `70e263bfa` on
`wave1/integration` (parents `21bf28208` integration /
`6d5ef82276` lane tip; the lane authored two commits
`5bf05e0a2` + `6d5ef82276` on `487b25b25`). Review tree:
`70e263bfa` itself. Review-only: no `vmm_smoke`,
`kernel/src`, `init/src`, `tools`, or impl-pin edits were made
by this lane.

VERDICT: **REVISE -- 0C/1M/0m/2nn**

One major and two nits. The major: the lane's headline novelty
claim -- "the FIRST fsync(2)/fdatasync(2) on DIRECTORY fds" --
is falsified by a measured predecessor. `w25-file-mmap`'s
`w dsy` stage opens the parent dir O_RDONLY|O_DIRECTORY and
fsyncs it, emitting the dirfsync's own rc as the counted
census mark `w25fm w dsy rc=` (counted at three arm sites in
linux_leg.rs; TRACK-U `| w25-file-mmap |` documents "directory
fsync `w dsy rc=0` (commits the `fmap.bin` dirent)" -- this
lane's exact mechanism claim, a merge-window precedent). The
lane's novelty paragraph compounds the miss twice: it
attributes `w dsy` to "w24-fileio-persist" (wrong lane -- the
mark prefix is `w25fm`, w25-file-mmap's) and describes it as
"a file-scoped stage ... flushed a regular fd" (wrong
semantics -- `w dsy` IS the directory-fd fsync; `w fsy` is
the regular-fd fsync in the same leg). fdatasync IS genuinely
first (zero hits at merge P1), as are the dirent-delta
readback proofs, the rename/unlink flush chain, and the
refusal taxonomy -- the lane's substance stands; its headline
and prior-art paragraph do not. The nits: the grafted
stage_span clause records "grew the union ELF two pages (first
LOAD 139 -> 141)" where the unioned-upon tip already measured
first LOAD 140 (true growth one page; 139 is the stale fadvise
lane-tip measure), and the TRACK-U row miscounts "7 tests"
(the committed pin file carries 8). Every load-bearing claim
otherwise re-derived clean: merge identity + exact 17-file
scope, all seventeen sidecar needle offsets byte-exact, every
mark field decode verbatim (including the cnt ledger fs=6
fd=2 dr=23 rn=1 recomputed from source), emit-after-check
line by line, the census machinery (19 decls / 15 arms x2
sites / dec_field x4 x2 / done print order), pack byte-exact,
the merged-tip ELF sha reproduced (the F-W25FA-REV-1 critical
class does NOT recur -- the integrator graft re-measured
honestly, armed 4073 covers demand 185 exactly), and the
host-kernel probe reproduced on this box (every door's
semantics real-kernel-true, the ro-mount door verified via
unshare -rm).

## Verified (re-derived, not trusted)

1. **Merge identity + scope.** `git rev-list --parents` on
   `70e263bfa0f7c4d8fe9e968f8e1f4ab0bfb25b74` gives parents
   `21bf28208` + `6d5ef82276`; subject `Merge pull request
   #572 from cinelelo-droid/feat/w25-fsync-dir`. The
   lane-authored window `487b25b25..6d5ef82276` touches zero
   kernel/src/shared/libveridian bytes; the merge-side window
   `21bf28208..70e263bfa` adds exactly the seventeen
   sanctioned files -- the identical set (.gitignore,
   TRACK-U, lane doc, loader.rs armed-cell clause, sidecar,
   carrier .log+.cmd.txt, comm-head-only/healed + suite
   base/head snapshots, lib.rs, impl pin file, pack script,
   persona .c, door .h, linux_leg.rs). The lane's only
   init/src edit is the armed-cell mega-clause (comment text
   + the `limit:` literal).
2. **Carrier identity.** `carrier-release.host-smp1-m768.log`:
   94,338 lines, sha256
   `68b519a51bedb9a2ccd8ebd3579e3bdf4a5463d65f5f90cfea4bfad2581880e7`
   == the `.cmd.txt`'s `iter1_log_sha256`; terminal marker
   `[vmm_smoke] exiting; teardown` is the last line (:94338);
   `marker_misses=0`, `exit_status=0`,
   `iter1_terminal_marker=observed`; carrier host record is
   this box's own kernel (`6.8.0-1061-aws`, nested-VMX-Intel).
3. **All seventeen sidecar needle offsets byte-exact.** The
   `w25rz` hush preamble (:30319 printk-mute rc=1, :31235
   echo-off n/a, :32006 mounts=4) then the fifteen counted
   marks in wire order -- :33086 `ini pid=1 ppid=0 ok=1` ->
   :33990 `mkd rc=0` -> :34893 `dfd fd=3` -> :35962 `crt fd=4
   w=4096` -> :36976 `fsy rc=0 de=1` -> :38100 `rnm rc=0 ne=1
   og=1` -> :39113 `fda rc=0 de=1` -> :40237 `unl rc=0 ug=1
   kp=1` -> :41141 `fil rc=0` -> :42066 `ebf rc=-9` -> :43014
   `eiv rc=-22` -> :44204 `ero mrc=0 frc=0 drc=0` -> :45086
   `cls u=7` -> :46341 `cnt fs=6 fd=2 dr=23 rn=1` -> :48852
   `all` -> `[vmm_smoke] w25fsd done:` :94330 -> teardown
   :94338. Every mark a singleton; zero `w25fsd fail `.
4. **Every field decode verbatim.** The marks carry the
   persona's own computed verdicts -- the refusal doors carry
   their real errnos (rc=-9 EBADF, rc=-22 EINVAL), `ok=1`
   everywhere, and the all-mark is the all-ones aggregate.
   The census done line carries all fifteen stage counts plus
   the fs/fd/dr/rn ledger verbatim.
5. **Emit-after-check, line by line.** Every counted mark is
   emitted after its `v_*` verdict is computed in source
   order (the emit appends `ok=<v>` -- a failed stage prints
   `ok=0` as itself). `fail()` emits `w25fsd fail <stage>`
   and parks; the fail token sits between the prefix and the
   stage name so a fail line can never alias a counted
   `w25fsd <stage> ` mark.
6. **Census machinery.** `w25fsd_dec_field` :11180
   (space-prefixed fields -- " fd=" cannot alias "fda="/"dfd=");
   19 `let mut w25fsd_` decls :14038.. (15 stage counters +
   fs/fd/dr/rn); 15 unguarded `contains("w25fsd <stage> ")`
   arms at BOTH the THR-line drain (:19155..:19201) AND the
   tail-flush pending-line mirror (:25365..:25411) = 30 arm
   sites; the fs/fd/dr/rn dec_field parses at both sites;
   `w25fsd done:` print :28358 strictly after `w25fa done:`
   :28302 in source order.
7. **Persona door ledger.** 6 `w25fsd_fsync(` + 2
   `w25fsd_fdatasync(` call sites == the cnt mark's fs=6 fd=2.
   dr=23 re-derived from source: 11 direct `n_dr++` sites
   (mkdir .d, dirfd open, O_CREAT file open, t2 open, t2
   unlink, zfd open, .ro mkdir, .ro open, teardown
   unlink+rmdir+rmdir) plus 6 `dirent_has` sweeps x2 ops
   (open + getdents64) = 11 + 12 = 23; rn=1 the single rename.
   The persona's own self-check `n_fs == 5 + ro_ran && n_fd ==
   1 + ro_ran && n_dr == 22 + ro_ran && n_rn == 1` reproduces
   the printed fields exactly when the ro door ran (ro_ran=1).
   cls u=7 = rofd close + umount2 + ffd + dfd + unlink fsd.rn
   + rmdir .d + rmdir .ro.
8. **uapi constants.** The uart.h binds the real x86_64
   numbers: lseek=8 fsync=74 fdatasync=75 rename=82 mkdir=83
   rmdir=84 unlink=87 umount2=166 getdents64=217; O_DIRECTORY
   00200000 / O_CREAT 0100 / O_TRUNC 01000 / MS_RDONLY 1 /
   SEEK_SET 0; EBADF=9 EINVAL=22 EROFS=30.
9. **Pack script.** Git index mode 100755; the verbatim
   re-run on this tree reproduces BOTH recorded shas
   byte-exact: init ELF `d171935c..`, initramfs.cpio
   `621254e2..` (evidence: pack-rerun.txt).
10. **Host-kernel probe** (this box, real Linux
    6.8.0-1061-aws): fsync(dirfd O_RDONLY|O_DIRECTORY) rc=0,
    fdatasync(dirfd) rc=0, fsync(regfd) rc=0,
    fsync(closed dirfd) -1 errno=9 (EBADF), fsync(pipe end)
    -1 errno=22 (EINVAL -- the pipe f_op carries no fsync
    door; -ESPIPE is the seek-class refusal, exactly as the
    uart.h comment resolves), and via `unshare -rm` +
    `mount -t ramfs -o ro`: fsync + fdatasync on an MS_RDONLY
    mount's dirfd BOTH rc=0 -- the ero door's frc=0/drc=0
    host-verified (evidence: host-probe.txt).
11. **stage_span.** The armed cell on the merged tree is
    `base: 3888` / `limit: 4073`; this review rebuilt the
    FEATURED union ELF three times with the recorded RUSTFLAGS
    + `--features w22-virtio-console` (evidence:
    stage-span-measure.txt): lane base `487b25b25` -> sha
    `fa505229..` (140+16+11 = 167 pages, demand 184), lane tip
    `6d5ef82276` -> sha `970c9dc8..` (141+16+11 = 168, demand
    185) BYTE-EXACT the clause's recorded lane-tip sha, merged
    tip `70e263bfa` -> sha `6a19e8f4..` (141+16+11 = 168,
    demand 185) BYTE-EXACT the integrator clause's recorded
    merged-tip sha. 3888 + 185 = 4073: the armed band covers
    the true demand exactly. The F-W25FA-REV-1 critical class
    does NOT recur -- the integrator graft re-measured
    honestly this time.
12. **Novelty (narrow sense).** Zero `w25fsd` marks and zero
    `fdatasync` anywhere at merge P1 -- fdatasync, the
    dirent-delta readback proofs, and the refusal taxonomy are
    the lane's true firsts. See F-1 for the falsified part.
13. **Foreign census disclosed honestly.** The sidecar's w25
    family sweep names the all-zero mark-driven censuses
    (named example `w25fa done:` :94329 all-zero) and
    discloses BOTH ambient exceptions verbatim: `w25rtc`
    device counters (:94276) and `w25mf` u64::MAX sentinels
    (:94280) -- the F-W25FA-REV-2 fix held.
14. **Suite records.** `suite-base-487b2-failed.txt` 882
    lines, `suite-head-failed.txt` 921 lines (matching the
    lane's recorded counts), `comm-head-only.txt` 39 (all
    corr/rev-scope + stage_span literal classes),
    `comm-healed.txt` empty; the lane's own module absent from
    the head FAILED set.
15. **Bookkeeping.** TRACK-U `| w25-fsync-dir |` END row;
    lib.rs MODS insert sorted (`r_w25_fsync_dir` after
    `r_w25_fork_exec`) + ROWS insert sorted (`| w25-fsync-dir |`
    after `| w25-fork-exec-rev |`) + END decl with the lane
    comment block; `.gitignore` +2 negations; all authored
    files US-ASCII.

## Findings

### F-W25FSD-REV-1 (major): the headline novelty claim is falsified -- fsync on a directory fd was already the measured object (the `w25fm w dsy` precedent)

The merge subject, PR title, TRACK-U row, doc header, and the
impl pin's own comment all claim "the FIRST fsync(2)/
fdatasync(2) on DIRECTORY fds". The doc's novelty paragraph
(:7-11) reads: "fsync appeared in the tree only as a
file-scoped stage inside w24-fileio-persist (`w dsy` flushed
a regular fd after a write); fsync on a DIRECTORY fd ... was
never the measured object anywhere."

Re-derived at merge P1 `21bf28208`:

- `tools/linux-guest/src/w25-fmmap.c` :305-307 opens the
  parent dir `O_RDONLY|O_DIRECTORY`, calls `fm_fsync(dfd)`,
  and emits the DIRECTORY-fd fsync's own rc as
  `w25fm w dsy rc=` -- a counted census mark (arms at three
  sites in linux_leg.rs; the `dsy=1` tally rides `w25fm
  done:`).
- The w25-fmmap source comment already carries this lane's
  exact mechanism claim verbatim-class: "the name->inode
  dirent for fmap.bin lives in a DIRECTORY block fsync does
  not touch ... the durability chain is only complete when
  the directory's own fsync lands."
- TRACK-U `| w25-file-mmap |` documents it: "fsync rc=0 ->
  directory fsync `w dsy rc=0` (commits the `fmap.bin`
  dirent)".
- The paragraph's attribution is wrong twice: `w dsy` is a
  `w25fm` (w25-file-mmap) mark, not w24-fileio-persist's --
  and `w dsy` IS the directory-fd fsync (the regular-fd
  fsync in that leg is `w fsy`); "flushed a regular fd"
  describes `w fsy`, not `w dsy`.

Genuinely first in this lane: fdatasync(2) (zero hits at
P1), the dirent-delta readback proofs (getdents64 sweeps
asserting create/rename/unlink dirent state), the
-EBADF/-EINVAL/-EROFS refusal taxonomy, and the dedicated
dirfd-flush persona. The lane's substance and all its wire
evidence stand; the "first fsync(2) on DIRECTORY fds"
headline and the prior-art paragraph do not.

FIXED state: the TRACK-U row + the lane doc name the w25fm
`w dsy` precedent honestly (e.g. "fsync on a directory fd
rode w25-file-mmap's `w dsy` stage; the first DEDICATED
dirfd-flush surface + the first fdatasync(2) e2e"). Pin:
`defect_M_w25fsd_rev1_dirfsync_not_first`.

### F-W25FSD-REV-2 (nn): "grew the union ELF two pages (first LOAD 139 -> 141)" -- falsified antecedent

The grafted lane clause in init/src/loader.rs records "the
fifteen w25fsd census arms + the fs/fd/dr/rn ledger parses +
the `w25fsd done` print unioned on top of the w25-fadvise
union tip grew the union ELF two pages (first LOAD 139 ->
141)". TRACK-U `| w25-fsync-dir |` and
docs/tracku/W25_FSYNC_DIR.md :112-113 carry the same
numbers.

Re-derived: the unioned-upon tip is the lane's own base
`487b25b25`, whose union ELF rebuilds byte-exact to sha256
`fa505229..` = first LOAD 0x08c000 = 140 pages (167 PT_LOAD,
demand 184). The true union growth is ONE page (140 -> 141),
not two. "139" is the stale w25-fadvise LANE-TIP measure
(the fadvise union's own lane-tip ELF, sha `f95cacf4..`),
not this lane's base -- the lane diffed its union against
the wrong antecedent.

The armed state is verified true regardless: `limit: 4073`
= base 3888 + demand 185 exactly, and BOTH recorded ELF shas
(lane-tip `970c9dc8..`, merged-tip `6a19e8f4..`) reproduce
byte-exact. A provenance nit, not an arm defect -- the
F-W25FA-REV-1 class of consequence does not apply.

FIXED state: the three surfaces record the true antecedent
(140 -> 141, one page). Pin:
`defect_n_w25fsd_rev2_first_load_overstated`.

### F-W25FSD-REV-3 (nn): the TRACK-U row records "7 tests" against 8 committed pins

TRACK-U `| w25-fsync-dir |` pin cell ends "... bookkeeping;
7 tests |". The committed `r_w25_fsync_dir.rs` carries 8
`#[test]` fns (machinery_intact_at_tip, guest_init_wired,
carrier_log_fsync_dir_proof, census_honest,
stage_span_reaimed, docs_hold_mechanism,
sidecar_holds_invocation, lane_bookkeeping). F-W25FA-REV-4
class, second instance.

FIXED state: the row records 8. Pin:
`defect_n_w25fsd_rev3_tracku_test_count`.

## Gates

- `vmm_smoke` check: the pin file + lib admits compile inside
  the r01a-host suite (head leg below).
- FEATURED union ELF rebuild x3 (verbatim RUSTFLAGS,
  `--features w22-virtio-console`): lane base `fa505229..` /
  lane tip `970c9dc8..` / merged tip `6a19e8f4..` -- the
  three-body proof clearing the F-W25FA-REV-1 class and
  grounding F-2. Evidence: stage-span-measure.txt.
- Paired r01a-host suite (cd /tmp, RUST_MIN_STACK=16777216,
  R01A_HOST_REPO_ROOT=<wt>, per-leg CARGO_TARGET_DIR): base
  (detached `21bf28208` worktree, the merge's integration
  parent) vs head (this lane's tree) -- verbatim tails and
  the comm in the rev sidecar; defect_* pins EXPECTED-RED by
  design.
- `bash tools/check-abi-freeze.sh`: verbatim tail in
  abi-freeze.txt -- final `PASS: frozen surface identical`.
- `rustfmt --edition 2021` on r_rev_w25_fsync_dir.rs: clean.
- US-ASCII scan on all authored files: clean.

## Evidence

`kernel/logs/rev-w25-fsync-dir/`:
- `evidence-slices.log` -- the mark chain + hush marks +
  singleton counts + zero fail.
- `source-audit.log` -- merge identity/scope, census
  machinery, persona door sites, the F-1 precedent verbatim
  (w25-fmmap.c :281-310 at P1 + its three census arms), the
  `139 -> 141` carrier surfaces.
- `sidecar-literals.txt` -- all seventeen sidecar needle
  offsets re-derived at their own line numbers.
- `host-probe.txt` -- the fsync/fdatasync door probe on the
  real host kernel, incl. the MS_RDONLY mount door via
  unshare -rm.
- `pack-rerun.txt` -- the verbatim pack re-run reproducing
  both recorded shas byte-exact.
- `stage-span-measure.txt` -- the three-ELF FEATURED rebuild
  (base/lanetip/merged) with per-LOAD page spans.
- `abi-freeze.txt` -- check-abi-freeze verbatim tail.

## Corrective addendum (corr-w25-fsync-dir)

Lane `corr/w25-fsync-dir` (branched off
`origin/wave1/integration` tip `6aa9cb563` -- the tip
carrying this review's own merge, so no fuse was needed)
closes all three findings; the frozen
`defect_*_w25fsd_rev*` pins assert the healed states and
hold at this lane's head. Closures keyed to the FIXED
clauses verbatim.

| id | status | closure |
|----|--------|---------|
| F-W25FSD-REV-1 | CLOSED | the "FIRST fsync(2)/fdatasync(2) on DIRECTORY fds" headline withdrawn: `docs/tracku/W25_FSYNC_DIR.md` title + novelty paragraph, the TRACK-U `| w25-fsync-dir |` row, and the impl sidecar's LANE line now name the **w25fm `w dsy` precedent** verbatim -- w25-file-mmap's `w dsy` stage opens the parent dir O_RDONLY|O_DIRECTORY and fsyncs the dirfd, emitting the counted mark `w25fm w dsy rc=` (three linux_leg census arm sites; TRACK-U `| w25-file-mmap |` records "directory fsync `w dsy rc=0`"); the mis-attribution to w24-fileio-persist and the "file-scoped regular-fd" misread are gone. The lane's true firsts stand named: **fdatasync(2)** (zero hits at base P1), the **dirent-delta getdents64 readback proofs** of create/rename/unlink, and the **refusal taxonomy** (-EBADF closed dirfd, -EINVAL not -ESPIPE on a pipe, -EROFS on the MS_RDONLY mount) |
| F-W25FSD-REV-2 | CLOSED | the `init/src/loader.rs` :2804 mega-line clause amended in place: "grew the union ELF two pages (first LOAD 139 -> 141)" now reads "grew the union ELF one page (first LOAD 140 -> 141; F-W25FSD-REV-2 corr annotation: ...)" -- the recorded two-page/139 antecedent was the stale w25-fadvise LANE-TIP measure while the unioned-upon tip `487b25b25` already measures first LOAD 140 (base ELF sha256 `fa505229b1cf..`); the armed literal `limit: 4074` did not move (it already covers demand 186 post-syncfs) and the `base: 3888` / `Re-aim (w25-fsync-dir union` premises stand; the TRACK-U row and `W25_FSYNC_DIR.md` stage_span note carry the same corrected measure |
| F-W25FSD-REV-3 | CLOSED | the TRACK-U `| w25-fsync-dir |` row's pin cell records "8 tests" == the committed `r_w25_fsync_dir.rs` file's 8 `#[test]` fns (re-counted in-pin) |

Defect pins:
`defect_M_w25fsd_rev1_dirfsync_not_first`,
`defect_n_w25fsd_rev2_first_load_overstated`,
`defect_n_w25fsd_rev3_tracku_test_count` -- all three
FIXED states hold at this lane's head.
